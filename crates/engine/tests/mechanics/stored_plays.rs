use crate::common::*;
use zvtes::cards::Target;
use zvtes::copies::CopyId;
use zvtes::decision::{Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library};

fn bare_game(seats: usize) -> Engine {
    let mut e = Engine::bare(seats);
    for s in &mut e.state.seats {
        s.pool = 20;
    }
    e
}

fn ash_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].ash.contains(&find_library(name))
}

fn removed_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].removed.contains(&find_library(name))
}

fn hand_has(e: &Engine, seat: usize, name: &str) -> bool {
    e.state.seats[seat].hand.contains(&find_library(name))
}

fn store_play_index(
    e: &Engine,
    seat: SeatId,
    req: &zvtes::decision::DecisionRequest,
    name: &str,
    mode: u8,
    actor: MinionId,
) -> Option<usize> {
    let lib = find_library(name);
    let hand_len = e.state.seats[seat.index()].hand.len();
    let vhand = e.virtual_hand(seat);
    req.options.iter().position(|o| {
        matches!(
            *o,
            Choice::Play {
                card,
                mode: m,
                actor: Some(a),
                ..
            } if card as usize >= hand_len && vhand[card as usize].0 == lib && m == mode && a == actor
        )
    })
}

/// Persistent Echo lending [mel]/[MEL] for dual-type Madrigal whose mode tags
/// carry non-Discipline type tags ("ACTION MODIFIER", "REACTION").
#[test]
fn persistent_echo_lends_mel_for_dual_card_madrigal() {
    for superior in [false, true] {
        let mut e = bare_game(2);
        let a = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
        e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
        e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
        let echo = in_play_mode(
            &mut e,
            0,
            "Persistent Echo",
            None,
            if superior { 2 } else { 1 },
        );
        e.state.cards[echo.index()]
            .stored
            .push(find_library("Madrigal"));
        hand(&mut e, 0, &["Kine Resources Contested"]);
        pick(&mut e, play(0, 0, a));
        let _ = until(&mut e, SeatId(0), WindowLabel::ReferendumTerms);
        // Seat 1's remainder (2) elides straight into ReferendumPolling.
        pick(&mut e, alloc(0, 2));
        let req = until(&mut e, SeatId(0), WindowLabel::ReferendumPolling);
        assert!(
            store_play_index(&e, SeatId(0), &req, "Madrigal", 0, a).is_none(),
            "[pre] requires own Presence"
        );
        let basic_idx = store_play_index(&e, SeatId(0), &req, "Madrigal", 1, a);
        let sup_idx = store_play_index(&e, SeatId(0), &req, "Madrigal", 2, a);
        assert!(
            basic_idx.is_some(),
            "[mel] Madrigal offered: {:?}",
            req.options
        );
        assert_eq!(sup_idx.is_some(), superior, "[MEL] Madrigal: {superior}");
        e.choose(if superior {
            sup_idx.unwrap()
        } else {
            basic_idx.unwrap()
        });
        let _ = request(&mut e);
        assert!(!e.state.cards[echo.index()].in_play, "Echo burned");
    }
}

/// Inscription lends [tha] for dual-type Burning Touch ("COMBAT" tag), and
/// only its bearer — never another controlled vampire — may burn and use it.
#[test]
fn inscription_lends_tha_for_dual_burning_touch_and_only_to_bearer() {
    // 1. Bearer without [tha] uses inscribed Burning Touch [tha] in combat.
    let mut e = bare_game(2);
    let bearer = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let _other = e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
    let blocker = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(bearer), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Burning Touch"));
    pick(&mut e, bleed(bearer));
    pick(&mut e, block(blocker));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    let idx = store_play_index(&e, SeatId(0), &req, "Burning Touch", 0, bearer)
        .expect("bearer offered Burning Touch [tha] from Inscription");
    assert!(
        store_play_index(&e, SeatId(0), &req, "Burning Touch", 1, bearer).is_none(),
        "[val] not lent by Inscription"
    );
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.cards[ins.index()].in_play, "Inscription burned");
    assert_eq!(blood(&e, blocker), 3, "1 damage from Burning Touch");

    // 2. Another vampire controlled by the same seat cannot use bearer's
    // Inscription.
    let mut e = bare_game(2);
    let bearer = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let other = e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
    let blocker = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(bearer), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Burning Touch"));
    // Keep CombatStrike from eliding on HandStrike alone.
    hand(&mut e, 0, &["Dodge"]);
    pick(&mut e, bleed(other));
    pick(&mut e, block(blocker));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(
        store_play_index(&e, SeatId(0), &req, "Burning Touch", 0, other).is_none(),
        "non-bearer must not use bearer's Inscription: {:?}",
        req.options
    );

    // 3. OR-discipline card (Wall of Filth: [pro] or [tha], Path of Caine) on
    // Inscription for a Sabbat vampire with neither [pro] nor [tha].
    let mut e = bare_game(2);
    let bearer = e.add_minion(SeatId(0), plain("Lasombra", 0), 4, false);
    e.state.minions[bearer.index()].sect_override = Some(zvtes::crypt::Sect::Sabbat);
    e.state.minions[bearer.index()].path_override = Some("Caine");
    e.add_minion(SeatId(0), plain("Lasombra", 1), 4, false);
    let blocker = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(bearer), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Wall of Filth"));
    pick(&mut e, bleed(bearer));
    pick(&mut e, block(blocker));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
    assert!(
        store_play_index(&e, SeatId(0), &req, "Wall of Filth", 0, bearer).is_some(),
        "OR-discipline Wall of Filth [pro]/[tha] offered via Inscription: {:?}",
        req.options
    );
}

/// Shadow Court Satyr uses dual combat cards with basic Discipline modes
/// (e.g. Form of the Cobra: ["pro", "COMBAT"]).
#[test]
fn shadow_court_satyr_uses_dual_combat_card() {
    let mut e = bare_game(2);
    e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let satyr = e.add_ally(SeatId(0), find_library("Shadow Court Satyr"));
    e.state.minions[satyr.index()].recruited = false;
    let satyr_card = e
        .state
        .cards
        .iter()
        .position(|c| c.body == Some(satyr))
        .expect("satyr card");
    e.state.cards[satyr_card]
        .stored
        .push(find_library("Form of the Cobra"));
    let blocker = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    pick(&mut e, bleed(satyr));
    pick(&mut e, block(blocker));
    let req = until(&mut e, SeatId(0), WindowLabel::CombatStrike);
    assert!(
        store_play_index(&e, SeatId(0), &req, "Form of the Cobra", 0, satyr).is_some(),
        "Satyr should be offered basic [pro] Form of the Cobra: {:?}",
        req.options
    );
}

/// Persistent Echo and Reality Mirror lending a Discipline must not also
/// charge Infernal Familiar (RTR 20020501, LSJ 20100517).
#[test]
fn store_and_mirror_lending_do_not_charge_paid_discipline_grant() {
    // 1. Persistent Echo + Infernal Familiar.
    let mut e = bare_game(2);
    let g = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let fam = in_play(&mut e, 0, "Infernal Familiar", Some(g));
    let echo = in_play_mode(&mut e, 0, "Persistent Echo", None, 1);
    e.state.cards[echo.index()]
        .stored
        .push(find_library("Virtuosa"));
    pick(&mut e, bleed(g));
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Virtuosa", 2, g).expect("Virtuosa [mel]");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(
        e.state.cards[fam.index()].counters,
        0,
        "Infernal Familiar must not gain a counter when Echo lends [mel]"
    );

    // 2. Reality Mirror + Infernal Familiar.
    let mut e = bare_game(2);
    let malk = e.add_minion(SeatId(0), plain("Malkavian antitribu", 0), 4, false);
    e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let blocker = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let fam = in_play(&mut e, 0, "Infernal Familiar", Some(malk));
    hand(&mut e, 0, &["Reality Mirror"]);
    e.state.seats[1].ash.push(find_library("Claws of the Dead"));
    e.state.seats[1].ash.push(find_library("Skin of Night"));
    pick(&mut e, bleed(malk));
    pick(&mut e, block(blocker));
    let _ = until(&mut e, SeatId(0), WindowLabel::CombatBeforeRange);
    pick(&mut e, play(0, 0, malk));
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Claws of the Dead", 0, malk)
        .expect("Claws of the Dead [pro] via Reality Mirror");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(
        e.state.cards[fam.index()].counters,
        0,
        "Infernal Familiar must not gain a counter when Reality Mirror lends [pro]"
    );
}

/// Cards with HandHas(..., 2) (Shattering Crescendo, Persistent Echo) need
/// only 1 matching card in hand when played from a store.
#[test]
fn hand_has_two_cards_playable_from_store_with_one_in_hand() {
    let mut e = bare_game(2);
    let g = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
    let victim = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let echo = in_play_mode(&mut e, 0, "Persistent Echo", None, 1);
    e.state.cards[echo.index()]
        .stored
        .push(find_library("Shattering Crescendo"));
    hand(&mut e, 0, &["Shattering Crescendo"]);
    let req = request(&mut e);
    let lib = find_library("Shattering Crescendo");
    let hand_len = e.state.seats[0].hand.len();
    let vhand = e.virtual_hand(SeatId(0));
    let idx = req
        .options
        .iter()
        .position(|o| {
            matches!(
                *o,
                Choice::Play {
                    card,
                    mode: 2,
                    actor: Some(a),
                    target: Target::Minion(t),
                } if card as usize >= hand_len && vhand[card as usize].0 == lib && a == g && t == victim
            )
        })
        .expect("Shattering Crescendo [mel] playable from Echo with 1 copy in hand");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(blood(&e, victim), 2, "2 damage dealt to victim");
    assert!(!hand_has(&e, 0, "Shattering Crescendo"));
}

/// Stored intercept reactions (Tourette's Voice on Persistent Echo, Enhanced
/// Senses on Erciyes Fragments) count in `block_can_reach` without falsely
/// triggering the library-replacement infinite reach shortcut.
#[test]
fn stored_intercept_reactions_counted_by_block_can_reach() {
    // 1. Tourette's Voice on Persistent Echo for a vampire without [mel]/[aus].
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let b = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    fill_hand(&mut e, 1);
    e.state.seats[1].library.push(find_library("Blood Doll"));
    let echo = in_play_mode(&mut e, 1, "Persistent Echo", None, 1);
    e.state.cards[echo.index()]
        .stored
        .push(find_library("Tourette's Voice"));
    // +1 stealth action (Computer Hacking is 0 stealth; use Govern [dom] or
    // Art's Traumatic Essence [aus] which is +1 stealth).
    e.state.minions[a.index()].gained_levels = vec!["aus"];
    hand(&mut e, 0, &["Art's Traumatic Essence"]);
    let req = request(&mut e);
    let act_idx = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, mode: 0, actor: Some(m), target: Target::Minion(t) } if m == a && t == b))
        .expect("Art's Traumatic Essence [aus]");
    e.choose(act_idx);
    let _ = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(
        e.block_can_reach(SeatId(1), b),
        "Tourette's Voice on Echo reaches +1 stealth"
    );

    // At +2 stealth, stored Tourette's Voice (+1, not replaced) cannot reach.
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let b = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    fill_hand(&mut e, 1);
    e.state.seats[1].library.push(find_library("Blood Doll"));
    let echo = in_play_mode(&mut e, 1, "Persistent Echo", None, 1);
    e.state.cards[echo.index()]
        .stored
        .push(find_library("Tourette's Voice"));
    e.state.minions[a.index()].gained_levels = vec!["aus"];
    e.state.minions[a.index()].timed.push((
        zvtes::cards::Lasting::Stealth(1),
        zvtes::state::Expiry::EndOfTurn,
        SeatId(0),
    ));
    hand(&mut e, 0, &["Art's Traumatic Essence"]);
    let req = request(&mut e);
    let act_idx = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, mode: 0, actor: Some(m), target: Target::Minion(t) } if m == a && t == b))
        .expect("Art's Traumatic Essence [aus]");
    e.choose(act_idx);
    let _ = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(
        !e.block_can_reach(SeatId(1), b),
        "stored Tourette's Voice is not replaced, so +1 cannot reach +2 stealth"
    );

    // 2. Enhanced Senses on The Erciyes Fragments reaches +1 stealth for [aus].
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    let b = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    e.state.minions[b.index()].gained_levels = vec!["aus"];
    let erciyes = in_play(&mut e, 1, "Erciyes Fragments, The", None);
    e.state.cards[erciyes.index()]
        .stored
        .push(find_library("Enhanced Senses"));
    e.state.cards[erciyes.index()].stored_owner = Some(SeatId(0));
    e.state.minions[a.index()].gained_levels = vec!["aus"];
    hand(&mut e, 0, &["Art's Traumatic Essence"]);
    let req = request(&mut e);
    let act_idx = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, mode: 0, actor: Some(m), target: Target::Minion(t) } if m == a && t == b))
        .expect("Art's Traumatic Essence [aus]");
    e.choose(act_idx);
    let _ = expect(&mut e, SeatId(1), WindowLabel::ActionBlock);
    assert!(
        e.block_can_reach(SeatId(1), b),
        "Enhanced Senses on Erciyes Fragments reaches +1 stealth"
    );
}

/// The Erciyes Fragments: allies, retainers, and equipment played from it keep
/// prey as owner and are removed from the game when burned; action cards
/// returned to hand (Tangle Atropos' Hand) go to prey's hand, not removed.
#[test]
fn erciyes_fragments_removes_played_permanents_and_returns_hand_actions() {
    // 1. Ally, Retainer, Equipment played from Erciyes Fragments -> prey's
    // removed when burned.
    for (card_name, kind) in [
        ("Procurer", "ally"),
        ("Ghoul Retainer", "retainer"),
        (".44 Magnum", "equipment"),
    ] {
        let mut e = bare_game(2);
        let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
        e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
        e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
        let erciyes = in_play(&mut e, 0, "Erciyes Fragments, The", None);
        e.state.cards[erciyes.index()]
            .stored
            .push(find_library(card_name));
        e.state.cards[erciyes.index()].stored_owner = Some(SeatId(1));
        let req = request(&mut e);
        let idx = store_play_index(&e, SeatId(0), &req, card_name, 0, a)
            .unwrap_or_else(|| panic!("{card_name} offered from Erciyes"));
        e.choose(idx);
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let cid = e
            .state
            .cards
            .iter()
            .position(|c| c.in_play && c.card == find_library(card_name))
            .expect("permanent entered play");
        assert_eq!(e.state.cards[cid].owner, SeatId(1), "{kind} owner is prey");
        assert_eq!(
            e.state.cards[cid].controller,
            SeatId(0),
            "{kind} controller is player"
        );
        assert!(
            e.state.cards[cid].removed_when_burned,
            "{kind} marked removed_when_burned"
        );
        e.burn_card(zvtes::state::CardId(cid as u32));
        assert!(
            removed_has(&e, 1, card_name),
            "{kind} removed to prey's removed"
        );
        assert!(!ash_has(&e, 0, card_name) && !ash_has(&e, 1, card_name));
    }

    // 1b. Action permanent (Army of Rats) played from Erciyes Fragments keeps
    // prey as owner, Seat 0 as controller, and is removed when burned.
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["ani"];
    e.add_minion(SeatId(0), plain("Gangrel", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let erciyes = in_play(&mut e, 0, "Erciyes Fragments, The", None);
    e.state.cards[erciyes.index()]
        .stored
        .push(find_library("Army of Rats"));
    e.state.cards[erciyes.index()].stored_owner = Some(SeatId(1));
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Army of Rats", 0, a)
        .expect("Army of Rats offered from Erciyes");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let cid = e
        .state
        .cards
        .iter()
        .position(|c| c.in_play && c.card == find_library("Army of Rats"))
        .expect("Army of Rats entered play");
    assert_eq!(e.state.cards[cid].owner, SeatId(1));
    assert_eq!(e.state.cards[cid].controller, SeatId(0));
    assert!(e.state.cards[cid].removed_when_burned);
    e.burn_card(zvtes::state::CardId(cid as u32));
    assert!(removed_has(&e, 1, "Army of Rats"));
    assert!(!ash_has(&e, 0, "Army of Rats") && !ash_has(&e, 1, "Army of Rats"));

    // 1c. Political permanent (Crusade: Atlanta) played by Vestgeir from
    // another Methuselah's ash heap keeps prey as owner and removes on burn.
    let mut e = bare_game(2);
    let v = e.add_minion(SeatId(0), find_card("Vestgeir"), 10, false);
    let sab = e.add_minion(SeatId(0), find_card("Hukros"), 10, false);
    e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    e.state.seats[1].ash.push(find_library("Crusade: Atlanta"));
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Crusade: Atlanta", 0, v)
        .expect("Vestgeir offered prey's Crusade");
    e.choose(idx);
    // Crusade terms elide if only 1 eligible vampire; pick if prompted.
    let req = until(&mut e, SeatId(0), WindowLabel::ReferendumPolling);
    let _ = (sab, req);
    pick(&mut e, votes(v, true));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let cid = e
        .state
        .cards
        .iter()
        .position(|c| c.in_play && c.card == find_library("Crusade: Atlanta"))
        .expect("Crusade entered play");
    assert_eq!(e.state.cards[cid].owner, SeatId(1));
    assert!(e.state.cards[cid].removed_when_burned);
    e.burn_card(zvtes::state::CardId(cid as u32));
    assert!(removed_has(&e, 1, "Crusade: Atlanta"));
    assert!(!ash_has(&e, 0, "Crusade: Atlanta") && !ash_has(&e, 1, "Crusade: Atlanta"));

    // 2. Action card played from Erciyes Fragments and returned to hand by
    // Tangle Atropos' Hand [tem].
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tem"];
    e.add_minion(SeatId(0), plain("Ventrue", 1), 4, false);
    let b = e.add_minion(SeatId(1), plain("Gangrel", 0), 4, false);
    let erciyes = in_play(&mut e, 0, "Erciyes Fragments, The", None);
    e.state.cards[erciyes.index()]
        .stored
        .push(find_library("Computer Hacking"));
    e.state.cards[erciyes.index()].stored_owner = Some(SeatId(1));
    hand(&mut e, 0, &["Tangle Atropos' Hand"]);
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Computer Hacking", 0, a)
        .expect("Computer Hacking from Erciyes");
    e.choose(idx);
    pick(&mut e, block(b));
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionBlock);
    assert!(req.options.contains(&play(0, 1, a)));
    pick(&mut e, play(0, 1, a));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        hand_has(&e, 1, "Computer Hacking"),
        "returned action card goes to prey's hand, not removed"
    );
    assert!(!removed_has(&e, 1, "Computer Hacking"));

    // 5. Lobby action (Charming Lobby) played from Erciyes Fragments routes to
    // owner's `removed`, not actor's `ash` (`a.lobby` in place_action_card).
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), vampire_with("pre", 0), 5, false);
    e.add_minion(SeatId(0), plain("Toreador", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let erciyes = in_play(&mut e, 0, "Erciyes Fragments, The", None);
    e.state.cards[erciyes.index()]
        .stored
        .push(find_library("Charming Lobby"));
    e.state.cards[erciyes.index()].stored_owner = Some(SeatId(1));
    e.state.seats[0]
        .library
        .put(find_library("Kine Resources Contested"), CopyId(701));
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Charming Lobby", 0, a)
        .expect("Charming Lobby offered from Erciyes");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        removed_has(&e, 1, "Charming Lobby"),
        "Charming Lobby from Erciyes goes to owner's removed"
    );
    assert!(!ash_has(&e, 0, "Charming Lobby"));
    assert!(!ash_has(&e, 1, "Charming Lobby"));
}

/// Vestgeir playing a political action from another Methuselah's ash heap
/// returns it to its owner's hand on Delaying Tactics (LSJ 20050322).
#[test]
fn vestgeir_political_action_delayed_returns_to_owners_hand() {
    let mut e = bare_game(2);
    let v = e.add_minion(SeatId(0), find_card("Vestgeir"), 10, false);
    e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let r = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.seats[1]
        .ash
        .push(find_library("Kine Resources Contested"));
    hand(&mut e, 1, &["Delaying Tactics"]);
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Kine Resources Contested", 0, v)
        .expect("Vestgeir offered prey's ash political");
    e.choose(idx);
    let _ = until(&mut e, SeatId(0), WindowLabel::ReferendumTerms);
    pick(&mut e, alloc(0, 2));
    let _ = until(&mut e, SeatId(1), WindowLabel::ReferendumPolling);
    pick(&mut e, play(0, 0, r));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        hand_has(&e, 1, "Kine Resources Contested"),
        "delayed political returns to its owner's hand"
    );
    assert!(!hand_has(&e, 0, "Kine Resources Contested"));
}

/// Inscription's use is not a normal play in either order (ANK 20180627-1):
/// normal play first still allows inscribed play, and inscribed action first
/// still allows normal action after unlocking.
#[test]
fn inscription_use_not_blocked_by_normal_play_and_vice_versa() {
    // 1. Modifier: Mirror Walk from hand first, then inscribed Mirror Walk
    // in the same action.
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Tremere", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tha"];
    e.add_minion(SeatId(0), plain("Tremere", 1), 4, false);
    let b = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.minions[b.index()].gained_levels = vec!["aus"];
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(a), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Mirror Walk"));
    hand(&mut e, 0, &["Mirror Walk"]);
    hand(&mut e, 1, &["Enhanced Senses"]);
    pick(&mut e, bleed(a));
    pick(&mut e, block(b));
    // Play Mirror Walk from hand first (+1 stealth).
    pick(&mut e, play(0, 0, a));
    // Blocker boosts intercept (+1) so stealth is needed again.
    pick(&mut e, play(0, 0, b));
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionBlock);
    assert!(
        store_play_index(&e, SeatId(0), &req, "Mirror Walk", 0, a).is_some(),
        "inscribed Mirror Walk must still be offered after hand Mirror Walk: {:?}",
        req.options
    );

    // 2. Action (inscribed first): inscribed Magic of the Smith, Freak Drive
    // unlock, then normal Magic of the Smith from hand is offered in
    // MinionPhase.
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Tremere", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tha", "for"];
    e.add_minion(SeatId(0), plain("Tremere", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(a), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Magic of the Smith"));
    hand(&mut e, 0, &["Magic of the Smith", "Freak Drive"]);
    let req = request(&mut e);
    let idx = store_play_index(&e, SeatId(0), &req, "Magic of the Smith", 0, a)
        .expect("inscribed Magic of the Smith offered");
    e.choose(idx);
    let _ = until(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    pick(&mut e, play(1, 0, a)); // Freak Drive [for] unlocks a
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        req.options.contains(&play(0, 0, a)),
        "normal Magic of the Smith from hand must be offered after inscribed use: {:?}",
        req.options
    );

    // 3. Action (hand first): normal Magic of the Smith, Freak Drive unlock,
    // then inscribed Magic of the Smith is still offered in MinionPhase.
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Tremere", 0), 4, false);
    e.state.minions[a.index()].gained_levels = vec!["tha", "for"];
    e.add_minion(SeatId(0), plain("Tremere", 1), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    let ins = in_play_mode(&mut e, 0, "Inscription", Some(a), 0);
    e.state.cards[ins.index()]
        .stored
        .push(find_library("Magic of the Smith"));
    hand(&mut e, 0, &["Magic of the Smith", "Freak Drive"]);
    pick(&mut e, play(0, 0, a));
    let _ = until(&mut e, SeatId(0), WindowLabel::ActionAfterResolution);
    pick(&mut e, play(0, 0, a)); // Freak Drive [for] unlocks a
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        store_play_index(&e, SeatId(0), &req, "Magic of the Smith", 0, a).is_some(),
        "inscribed Magic of the Smith must still be offered after normal play: {:?}",
        req.options
    );
}

/// Massassi's Honor must stay in play until the handed-off action ends, even
/// when the handed-off action card was the only card stored on it.
#[test]
fn massassis_honor_stays_in_play_until_handed_off_action_ends() {
    let mut e = bare_game(2);
    let a = e.add_minion(SeatId(0), plain("Osebo", 0), 5, false);
    let b = e.add_minion(SeatId(0), plain("Osebo", 1), 5, false);
    let blocker = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    // Second Seat 1 minion stays unlocked so ActionBlock opens on b's
    // handed-off action.
    e.add_minion(SeatId(1), plain("Ventrue", 1), 4, false);
    hand(&mut e, 0, &["Computer Hacking", "Massassi's Honor"]);
    pick(&mut e, play(0, 0, a));
    pick(&mut e, block(blocker));
    let req = expect(&mut e, SeatId(0), WindowLabel::ActionBlocked);
    let honor_opt = req
        .options
        .iter()
        .position(|o| {
            matches!(
                *o,
                Choice::Play {
                    actor: Some(x),
                    target: Target::Minion(t),
                    ..
                } if x == a && t == b
            )
        })
        .expect("Massassi's Honor offered choosing Osebo b");
    e.choose(honor_opt);
    // Combat ends; minion phase elides into b's mandatory handed-off
    // Computer Hacking,
    // opening ActionBlock for defender Seat 1.
    until(&mut e, SeatId(1), WindowLabel::ActionBlock);
    let honor = e
        .state
        .cards
        .iter()
        .position(|c| c.card == find_library("Massassi's Honor"))
        .expect("Massassi's Honor in cards");
    assert!(
        e.state.cards[honor].in_play,
        "Massassi's Honor stays in play during the handed-off action"
    );
    assert!(
        e.action().expect("handed-off action").mandatory,
        "handed-off action remains mandatory"
    );
    until(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(
        !e.state.cards[honor].in_play,
        "Massassi's Honor burned once the handed-off action ended"
    );
}

/// Agaitas: a prey card removed from the game routes to prey's `removed`, and
/// a card played inside an as-played window still offers prey replacement when
/// the window closes (rules-qa 110.1).
#[test]
fn agaitas_removed_prey_card_and_as_played_window_replacement() {
    // 1. Prey card removed on resolution (Summon Soul [NEC]) goes to prey's
    // removed.
    let mut e = bare_game(2);
    let ag = e.add_minion(
        SeatId(0),
        find_card("Agaitas, The Scholar of Antiquities"),
        6,
        false,
    );
    e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    e.state.seats[0].ash.push(find_library("Blood Doll"));
    hand(&mut e, 0, &["Computer Hacking"]);
    fill_hand(&mut e, 0);
    fill_hand(&mut e, 1);
    e.state.seats[0]
        .library
        .put(find_library("Blood Doll"), CopyId(500));
    e.state.seats[1]
        .library
        .put(find_library("Summon Soul"), CopyId(600));
    pick(&mut e, play(0, 0, ag));
    let req = expect(&mut e, SeatId(0), WindowLabel::Draw);
    assert!(req.options.contains(&Choice::ChooseSeat(SeatId(1))));
    pick(&mut e, Choice::ChooseSeat(SeatId(1)));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    e.state.minions[ag.index()].locked = false;
    // Play Summon Soul [NEC] (mode 1) from hand.
    let req = until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let idx = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, mode: 1, actor: Some(m), .. }
                if m == ag && e.state.seats[0].hand[card as usize] == find_library("Summon Soul"))
        })
        .expect("Summon Soul [NEC] offered");
    e.choose(idx);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(
        removed_has(&e, 1, "Summon Soul"),
        "foreign Summon Soul routed to prey's removed"
    );
    assert!(!removed_has(&e, 0, "Summon Soul"));

    // 2. Direct Intervention played in as-played window offers Agaitas prey
    // replacement.
    let mut e = bare_game(2);
    e.add_minion(
        SeatId(0),
        find_card("Agaitas, The Scholar of Antiquities"),
        6,
        false,
    );
    e.add_minion(SeatId(0), plain("Gangrel", 0), 4, false);
    let opp = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    hand(&mut e, 0, &["Direct Intervention"]);
    fill_hand(&mut e, 0);
    hand(&mut e, 1, &["Computer Hacking"]);
    fill_hand(&mut e, 1);
    e.state.seats[0]
        .library
        .put(find_library("Blood Doll"), CopyId(501));
    // Seat 1 has 2 cards: 1 replaces canceled Computer Hacking, 1 remains
    // for Agaitas.
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(601));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(602));
    to_minion_phase(&mut e, SeatId(1));
    pick(&mut e, play(0, 0, opp));
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    let di = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, .. }))
        .expect("Direct Intervention offered");
    e.choose(di);
    let req = until(&mut e, SeatId(0), WindowLabel::Draw);
    assert!(req.options.contains(&Choice::ChooseSeat(SeatId(1))));

    // 3. Two normal-replacement plays held in Release::AsPlayedWindow
    // (Seat 0 cancels Govern with Touch of Clarity, Seat 1 cancels that with
    // Touch of Clarity, Seat 0 cancels that with Direct Intervention): if
    // hand_size drops to 6 after the first prey draw, the second
    // PreyReplacement must re-check prey_replacement_open live and stop at 6.
    let mut e = bare_game(2);
    let ag = e.add_minion(
        SeatId(0),
        find_card("Agaitas, The Scholar of Antiquities"),
        6,
        false,
    );
    let dem0 = e.add_minion(SeatId(0), vampire_with("dem", 0), 4, false);
    let opp = e.add_minion(SeatId(1), vampire_with("dom", 0), 4, false);
    let dem1 = e.add_minion(SeatId(1), vampire_with("dem", 1), 4, false);
    hand(&mut e, 0, &["Touch of Clarity", "Direct Intervention"]);
    fill_hand(&mut e, 0);
    hand(&mut e, 1, &["Govern the Unaligned", "Touch of Clarity"]);
    fill_hand(&mut e, 1);
    e.state.seats[0]
        .library
        .put(find_library("Blood Doll"), CopyId(502));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(603));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(604));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(605));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(606));
    to_minion_phase(&mut e, SeatId(1));
    let req = expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    let gov = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, actor: Some(m), .. } if m == opp))
        .expect("Govern the Unaligned offered");
    e.choose(gov);
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    let toc0 = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, actor: Some(m), .. }
                if m == dem0 && e.state.seats[0].hand[card as usize] == find_library("Touch of Clarity"))
        })
        .expect("Seat 0 Touch of Clarity offered");
    e.choose(toc0);
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    let toc1 = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, actor: Some(m), .. }
                if m == dem1 && e.state.seats[1].hand[card as usize] == find_library("Touch of Clarity"))
        })
        .expect("Seat 1 Touch of Clarity offered");
    e.choose(toc1);
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    let di = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, .. }
                if e.state.seats[0].hand[card as usize] == find_library("Direct Intervention"))
        })
        .expect("Direct Intervention offered on Seat 1's Touch of Clarity");
    e.choose(di);
    // Two AsPlayedWindow replacements held for Seat 0; hand is at 5. After
    // taking the first draw (hand = 6), shrink hand_size to 6 so the second
    // stops at 6.
    let _ = until(&mut e, SeatId(0), WindowLabel::Draw);
    pick(&mut e, Choice::ChooseSeat(SeatId(1)));
    e.state.seats[0].timed.add(
        zvtes::state::TimedStat::HandSize,
        zvtes::state::Expiry::EndOfTurn,
        -1,
    );
    let req = request(&mut e);
    assert_ne!(
        req.window,
        WindowLabel::Draw,
        "second queued PreyReplacement must not offer a draw over hand_size"
    );
    assert_eq!(
        e.state.seats[0].hand.len(),
        6,
        "second queued PreyReplacement must not draw over hand_size"
    );
    assert_eq!(
        e.state.seats[1].library.len(),
        1,
        "prey's 4th card untouched (2 replaced Seat 1's cards, 1 taken by Agaitas)"
    );
    let _ = ag;

    // 4. hand_size drops to 6 BEFORE the as-played window closes with rem = 2
    // (hand = 5, room = 1): capping deferred held[AsPlayedWindow] to
    // room - 1 = 0 must offer Agaitas once, draw to 6, and not leak a hold.
    let mut e = bare_game(2);
    let _ag = e.add_minion(
        SeatId(0),
        find_card("Agaitas, The Scholar of Antiquities"),
        6,
        false,
    );
    let dem0 = e.add_minion(SeatId(0), vampire_with("dem", 0), 4, false);
    let opp = e.add_minion(SeatId(1), vampire_with("dom", 0), 4, false);
    let dem1 = e.add_minion(SeatId(1), vampire_with("dem", 1), 4, false);
    hand(&mut e, 0, &["Touch of Clarity", "Direct Intervention"]);
    fill_hand(&mut e, 0);
    hand(&mut e, 1, &["Govern the Unaligned", "Touch of Clarity"]);
    fill_hand(&mut e, 1);
    e.state.seats[0]
        .library
        .put(find_library("Blood Doll"), CopyId(503));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(607));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(608));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(609));
    e.state.seats[1]
        .library
        .put(find_library("Dodge"), CopyId(610));
    to_minion_phase(&mut e, SeatId(1));
    let req = expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    let gov = req
        .options
        .iter()
        .position(|o| matches!(*o, Choice::Play { card: 0, actor: Some(m), .. } if m == opp))
        .expect("Govern the Unaligned offered");
    e.choose(gov);
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    let toc0 = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, actor: Some(m), .. }
                if m == dem0 && e.state.seats[0].hand[card as usize] == find_library("Touch of Clarity"))
        })
        .expect("Seat 0 Touch of Clarity offered");
    e.choose(toc0);
    let req = expect(&mut e, SeatId(1), WindowLabel::CardAsPlayed);
    let toc1 = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, actor: Some(m), .. }
                if m == dem1 && e.state.seats[1].hand[card as usize] == find_library("Touch of Clarity"))
        })
        .expect("Seat 1 Touch of Clarity offered");
    e.choose(toc1);
    // Shrink hand_size to 6 while still inside CardAsPlayed (before DI).
    e.state.seats[0].timed.add(
        zvtes::state::TimedStat::HandSize,
        zvtes::state::Expiry::EndOfTurn,
        -1,
    );
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    let di = req
        .options
        .iter()
        .position(|o| {
            matches!(*o, Choice::Play { card, .. }
                if e.state.seats[0].hand[card as usize] == find_library("Direct Intervention"))
        })
        .expect("Direct Intervention offered");
    e.choose(di);
    // Window closes with hand = 5, hand_size = 6, rem = 2: Agaitas MUST be
    // offered once, draw to 6, and leave held[AsPlayedWindow] == 0.
    let req = until(&mut e, SeatId(0), WindowLabel::Draw);
    assert!(req.options.contains(&Choice::ChooseSeat(SeatId(1))));
    pick(&mut e, Choice::ChooseSeat(SeatId(1)));
    assert_eq!(e.state.seats[0].hand.len(), 6);
    assert_eq!(
        e.state.seats[0].held[zvtes::state::Release::AsPlayedWindow],
        0,
        "no leaked AsPlayedWindow hold after room-capped prey replacement"
    );
}

/// A card stored via `StoreSearch` (`Mokolé Blood`) remembers its owner
/// (`LSJ 20050322`): when another Methuselah takes the equipment and plays a
/// stored card off it, the card goes to its owner's ash heap, not the player's;
/// and an explicit `stored_owner: None` falls back to the equipment's owner.
#[test]
fn played_stored_card_on_stolen_equipment_goes_to_owners_ash_heap() {
    // 1. Go through real `StoreSearch` on Mokolé Blood (never setting
    //    `stored_owner` by hand), move the equipment to Seat 1's Ministry
    //    vampire, and play the stored card off it.
    {
        let mut e = bare_game(2);
        let s0 = e.add_minion(SeatId(0), plain("Ministry", 0), 4, false);
        e.add_minion(SeatId(0), plain("Ministry", 1), 4, false);
        let min1 = e.add_minion(SeatId(1), plain("Ministry", 2), 4, false);
        e.state.minions[min1.index()]
            .gained_levels
            .extend(["ser", "ser"]);
        e.add_minion(SeatId(1), plain("Ministry", 3), 4, false);
        let truth = find_library("Truth of a Thousand Lies");
        e.state.seats[0].library.put(truth, CopyId(901));
        e.state.seats[0]
            .library
            .put(find_library("Blood Doll"), CopyId(902));
        hand(&mut e, 0, &["Mokolé Blood"]);
        fill_hand(&mut e, 0);
        pick(&mut e, play(0, 0, s0));
        pick_when(&mut e, Choice::FindCard(truth));
        until(&mut e, SeatId(0), WindowLabel::MinionPhase);
        let mokole = e
            .state
            .cards
            .iter()
            .enumerate()
            .find_map(|(i, c)| {
                (c.in_play && c.card == find_library("Mokolé Blood"))
                    .then_some(zvtes::state::CardId(i as u32))
            })
            .expect("Mokolé Blood in play");
        assert_eq!(e.state.cards[mokole.index()].stored_owner, Some(SeatId(0)));
        // Move Seat 0's Mokolé Blood onto Seat 1's Ministry vampire.
        e.state.set_host(mokole, min1);
        to_minion_phase(&mut e, SeatId(1));
        pick(&mut e, bleed(min1));
        let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
        let play_truth = req
            .options
            .iter()
            .copied()
            .find(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == min1))
            .expect("Truth of a Thousand Lies offered from Mokolé Blood");
        pick(&mut e, play_truth);
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(
            e.state.seats[0].ash.contains(&truth),
            "stored card goes to its owner's (seat 0's) ash heap"
        );
        assert!(
            !e.state.seats[1].ash.contains(&truth),
            "stored card must not enter seat 1's ash heap"
        );
    }

    // 2. Fallback when `stored_owner` is `None`: `played_card_owner` still
    //    returns the storage card's owner (`c.owner`), not the stealer.
    {
        let mut e = bare_game(2);
        let _s0 = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, true);
        let min1 = e.add_minion(SeatId(1), plain("Ministry", 0), 4, false);
        e.state.minions[min1.index()]
            .gained_levels
            .extend(["ser", "ser"]);
        e.add_minion(SeatId(1), plain("Ministry", 1), 4, false);
        let truth = find_library("Truth of a Thousand Lies");
        let mokole = in_play(&mut e, 0, "Mokolé Blood", Some(min1));
        e.state.cards[mokole.index()].stored.put(truth, CopyId(902));
        assert_eq!(e.state.cards[mokole.index()].stored_owner, None);
        to_minion_phase(&mut e, SeatId(1));
        pick(&mut e, bleed(min1));
        let req = until(&mut e, SeatId(1), WindowLabel::ActionBlock);
        let play_truth = req
            .options
            .iter()
            .copied()
            .find(|o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == min1))
            .expect("Truth of a Thousand Lies offered from Mokolé Blood");
        pick(&mut e, play_truth);
        until(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(e.state.seats[0].ash.contains(&truth));
        assert!(!e.state.seats[1].ash.contains(&truth));
    }
}
