//! Slice 2 of the effects framework: the bleed with action modifiers and
//! reactions — the as-announced window, the block loop with stealth and
//! intercept cards (rulebook A/B/C, spec §3.3, "only when needed" per
//! 3.2), wakes in the as-played window (2.4), bounces (Deflection), Archon
//! Investigation, Consign to Oblivion, the employ action and an unlock-phase
//! ability (Homunculus). Windows with a single option are elided, so the
//! scripts below only stop where a real decision exists.

use zvtes::actions::Outcome;
use zvtes::cards::AbilitySource;
use zvtes::cards::Target;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::CardId;
use zvtes::state::{find_card, find_library, CardInPlay, Release};

use crate::common;
use common::*;

fn redirect(mode: u8, actor: MinionId, to: SeatId) -> Choice {
    Choice::Play {
        card: 0,
        mode,
        actor: Some(actor),
        target: Target::Seat(to),
    }
}

/// 3 seats at seat 0's minion phase, turn 4, 6 blood each. Seat 0: A
/// (DOM), P (PRO), O (OBL). Seat 1: B (AUS, basic dom), C (DOM and AUS).
/// Seat 2: D.
struct Table {
    e: Engine,
    a: MinionId,
    p: MinionId,
    o: MinionId,
    b: MinionId,
    c: MinionId,
    d: MinionId,
}

fn table() -> Table {
    let mut e = Engine::bare(3);
    // No printed text: later definitions cannot shift these picks.
    let a = e.add_minion(SeatId(0), find_card("Madison"), 6, false); // DOM
    let p = e.add_minion(SeatId(0), find_card("Crystal Lynn"), 6, false); // PRO
    let o = e.add_minion(SeatId(0), find_card("Monica Giovanni"), 6, false); // AUS FOR OBL
    let b = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 6, false); // AUS, basic dom
    let c = e.add_minion(SeatId(1), find_card("Gelasia Fotiou"), 6, false); // AUS DOM
    let d = e.add_minion(SeatId(2), find_card("Malachi"), 6, false); // AUS DOM FOR
    e.state.turn = 4;
    Table {
        e,
        a,
        p,
        o,
        b,
        c,
        d,
    }
}

// rules-qa 3.2 — stealth only when needed: Earth Control is masked with no
// attempt pending and offered once an attempt has intercept ≥ stealth. An
// attempt short of it goes to its Methuselah (rulebook B.4, rules-qa 82.1);
// with no intercept in hand a new attempt cannot reach the stealth,
// offered all the same (rules-qa 73.8), and the seat's pass is the final
// decline.
#[test]
fn stealth_only_when_needed() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Earth Control"));
    pick(e, bleed(t.p));
    // No attempt yet: Earth Control is not offered, seat 0's window elides.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::DeclareBlock { minion: t.b },
            Choice::DeclareBlock { minion: t.c }
        ]
    );
    pick(e, Choice::DeclareBlock { minion: t.b });
    // Impulse back to seat 0: 0 intercept ≥ 0 stealth, stealth is needed.
    let req = expect(e, SeatId(0), WindowLabel::ActionBlock);
    assert_eq!(plays(&req), vec![play(0, 0, t.p), play(0, 1, t.p)]);
    // +2 stealth, 1 blood. B's attempt is short: seat 1 is offered C's
    // instead, futile at 2 (rules-qa 73.8), or the pass that declines
    // (82.1).
    pick(e, play(0, 1, t.p));
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(
        req.options,
        vec![Choice::Pass, Choice::DeclareBlock { minion: t.c }]
    );
    assert!(!e.block_can_reach(SeatId(1), t.c));
    pick(e, Choice::Pass);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 29);
    assert_eq!(e.state.minions[t.p.index()].blood, 5);
    assert!(e.state.seats[0].has_edge);
}

// rules-qa 73.8 — every legal block attempt is offered, a futile one
// included: against a hunt (+1 stealth), a 0-intercept vampire whose
// Methuselah holds no card. Its attempt cannot reach the stealth, is made,
// fails as every Methuselah passes, its Methuselah's pass the decline
// (82.1), and the hunt succeeds.
#[test]
fn a_futile_block_attempt_is_offered_and_fails() {
    let mut e = Engine::bare(3);
    let h = e.add_minion(SeatId(0), plain("Brujah", 0), 2, false);
    e.add_minion(SeatId(0), plain("Brujah", 1), 4, false);
    let z = e.add_minion(SeatId(1), plain("Ventrue", 0), 4, false);
    pick(&mut e, action(h, ActionKind::Hunt));
    let req = request(&mut e);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(1), WindowLabel::ActionBlock)
    );
    assert_eq!(req.options, vec![Choice::Pass, block(z)]);
    assert_eq!(e.action().unwrap().stealth(&e.state), 1);
    assert!(!e.block_can_reach(SeatId(1), z));
    e.choose(1);
    // Nobody can add intercept: the pass is the decline, the hunt goes on
    // and nothing else is asked (rules-qa 82.1).
    let req = request(&mut e);
    assert_eq!(
        (req.seat, req.window),
        (SeatId(0), WindowLabel::MinionPhase)
    );
    assert_eq!(e.last_outcome, Some(Outcome::Successful));
    assert_eq!(blood(&e, h), 3);
    assert!(!e.state.minions[z.index()].locked);
}

// Bonding [DOM] is "+1 stealth and +1 bleed": the stealth is the effect's,
// so the mode is not playable while no block attempt matches the current
// stealth — only [dom] is offered before an attempt; once B attempts at 0
// intercept both modes are, and the play beats the attempt.
// Rulings: [TOM 19951109].
#[test]
fn bonding_superior_needs_the_stealth_to_be_needed() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Bonding"));
    pick(e, bleed(t.a));
    let req = expect(e, SeatId(0), WindowLabel::ActionBlock);
    assert_eq!(plays(&req), vec![play(0, 0, t.a)]);
    pick(e, Choice::Pass);
    pick(e, Choice::DeclareBlock { minion: t.b });
    let req = expect(e, SeatId(0), WindowLabel::ActionBlock);
    assert_eq!(plays(&req), vec![play(0, 0, t.a), play(0, 1, t.a)]);
    pick(e, play(0, 1, t.a));
    // Stealth 1, bleed 2; the attempt fails, no other can reach 1
    // intercept (declined).
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 28);
}

// rules-qa 3.2 — "even if stealth is not yet needed": Form of the Cobra
// [PRO] is offered as the action is announced with no attempt pending;
// then an intercept card is offered only while intercept is needed.
#[test]
fn stealth_waived_by_card_text() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0]
        .hand
        .push(find_library("Form of the Cobra"));
    e.state.seats[1].hand.push(find_library("Eyes of Argus"));
    pick(e, bleed(t.p));
    let req = expect(e, SeatId(0), WindowLabel::ActionAsAnnounced);
    assert_eq!(plays(&req), vec![play(0, 1, t.p)]);
    pick(e, play(0, 1, t.p));
    // Stealth 1; both B and C have Auspex, so Eyes of Argus makes 2
    // intercept reachable for either: both attempts are offered.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::DeclareBlock { minion: t.b },
            Choice::DeclareBlock { minion: t.c }
        ]
    );
    pick(e, Choice::DeclareBlock { minion: t.b });
    // Seat 0 has nothing (elided); intercept is needed for B: 1 > 0.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(plays(&req), vec![play(0, 0, t.b)]);
    pick(e, play(0, 0, t.b));
    // 2 ≥ 1 at closure: blocked; combat, both lose 1 blood.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.minions[t.p.index()].blood, 5);
    assert_eq!(e.state.minions[t.b.index()].blood, 5);
    assert!(e.state.minions[t.b.index()].locked);
    assert_eq!(e.state.seats[1].pool, 30);
}

// spec §3.3 — an attempt persists until all pass; its Methuselah's
// pass with it short of the stealth is the decline once the table passed
// too, and no other attempt is offered (rules-qa 82.1).
#[test]
fn block_attempt_persists_until_all_pass() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0]
        .hand
        .push(find_library("Form of the Cobra"));
    e.state.seats[1].hand.push(find_library("Eyes of Argus"));
    pick(e, bleed(t.p));
    pick(e, play(0, 1, t.p)); // stealth 1 as announced
    pick(e, Choice::DeclareBlock { minion: t.b });
    // Seat 1 holds Eyes of Argus back and passes at 0 < 1, C offered
    // instead: its decline once the table passes.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&Choice::DeclareBlock { minion: t.c }));
    pick(e, Choice::Pass);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.last_outcome.is_some());
    assert_eq!(e.state.seats[1].pool, 29);
}

// rules-qa 6.6 — intercept gained during a failed attempt stays for the
// rest of the action: B's Enhanced Senses [aus] (+1) falls short of P's
// Earth Control [PRO] (+2); its Methuselah attempts with C instead (48.3),
// then with B again, which reaches 2 with Spirit's Touch [aus] (+1) only
// because the first card's +1 is kept. Two cards: a minion plays the same
// reaction once in an action (ANK 20190104).
#[test]
fn intercept_from_a_failed_attempt_carries_into_a_new_one() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Earth Control"));
    e.state.seats[1].hand.extend([
        find_library("Enhanced Senses"),
        find_library("Spirit's Touch"),
    ]);
    e.state.seats[1].library = vec![find_library("Soak"); 10].into();
    pick(e, bleed(t.p));
    pick(e, Choice::DeclareBlock { minion: t.b });
    // Stealth 2, then +1 intercept.
    pick(e, play(0, 1, t.p));
    pick(e, play(0, 0, t.b));
    // Seat 1 holds Spirit's Touch back and attempts with C instead: B's
    // attempt fails, and B alike is not offered back (rules-qa 48.6). Then
    // something changes (a card into seat 1's library): B may attempt
    // again, its kept +1 and the card in hand reaching 2.
    pick_when(e, Choice::DeclareBlock { minion: t.c });
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(!req.options.contains(&Choice::DeclareBlock { minion: t.b }));
    e.state.seats[1].library.push(find_library("Soak"));
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&Choice::DeclareBlock { minion: t.b }));
    pick(e, Choice::DeclareBlock { minion: t.b });
    pick_when(e, play(0, 0, t.b));
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 30);
    assert!(e.state.minions[t.b.index()].locked);
}

// ANK 20190104 — a minion plays the same action modifier, and the same
// reaction, once in an action, whatever the level: P's second Earth Control
// and B's second Eyes of Argus are never offered, and the block holds at 2
// intercept against 2 stealth.
#[test]
fn a_minion_plays_the_same_modifier_or_reaction_once_in_an_action() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0]
        .hand
        .extend([find_library("Earth Control"), find_library("Earth Control")]);
    e.state.seats[1]
        .hand
        .extend([find_library("Eyes of Argus"), find_library("Eyes of Argus")]);
    pick(e, bleed(t.p));
    pick(e, Choice::DeclareBlock { minion: t.b });
    pick(e, play(0, 1, t.p)); // stealth 2
    pick(e, play(0, 0, t.b)); // +2 intercept
    let (p, b) = (t.p, t.b);
    never_offered_where(
        e,
        SeatId(0),
        WindowLabel::MinionPhase,
        |o| matches!(o, Choice::Play { actor: Some(m), .. } if *m == p || *m == b),
    );
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Blocked));
    assert_eq!(e.state.seats[0].hand, vec![find_library("Earth Control")]);
    assert_eq!(e.state.seats[1].hand, vec![find_library("Eyes of Argus")]);
}

// spec §3.3 — only a change of target reopens block attempts: after seat
// 1 declines, its Deflection sends the bleed to seat 2, who may block; seat
// 1 stays out. Deflection rulings: after blocks are declined, to a valid
// target other than the acting controller and oneself.
// Rulings: [ANK 20211003]; [PIB 20130711].
#[test]
fn block_reopen_only_on_bounce() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[1].hand.push(find_library("Deflection"));
    pick(e, bleed(t.a));
    pick(e, Choice::Pass); // seat 1 declines (final)
                           // State C: B (basic dom) and C (superior) may redirect, to seat 2 only.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    assert_eq!(
        plays(&req),
        vec![
            redirect(0, t.b, SeatId(2)),
            redirect(0, t.c, SeatId(2)),
            redirect(1, t.c, SeatId(2))
        ]
    );
    pick(e, redirect(0, t.c, SeatId(2)));
    // Once it resolves: C locked (basic Deflection), 1 blood paid; seat 2
    // is the target and may attempt with D; seat 1 may not.
    let req = expect(e, SeatId(2), WindowLabel::ActionBlock);
    assert!(e.state.minions[t.c.index()].locked);
    assert_eq!(e.state.minions[t.c.index()].blood, 5);
    assert_eq!(
        req.options,
        vec![Choice::Pass, Choice::DeclareBlock { minion: t.d }]
    );
    pick(e, Choice::Pass);
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!((e.state.seats[1].pool, e.state.seats[2].pool), (30, 29));
    assert!(e.state.seats[0].has_edge);
}

#[test]
fn archon_investigation_needs_a_bleed_of_four_and_burns_the_bleeder() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Conditioning"));
    e.state.seats[1]
        .hand
        .push(find_library("Archon Investigation"));
    pick(e, bleed(t.a));
    let req = expect(e, SeatId(0), WindowLabel::ActionBlock);
    assert_eq!(plays(&req), vec![play(0, 0, t.a), play(0, 1, t.a)]);
    pick(e, Choice::Pass);
    pick(e, Choice::Pass); // seat 1 declines; bleed 1: Archon not offered in C
    let req = expect(e, SeatId(0), WindowLabel::ActionBlocksDeclined);
    assert_eq!(plays(&req), vec![play(0, 0, t.a), play(0, 1, t.a)]);
    pick(e, play(0, 1, t.a)); // [DOM] +3: bleed 4, 1 blood
    let archon = Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: Target::None,
    };
    let req = expect(e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    assert_eq!(plays(&req), vec![archon]);
    pick(e, archon);
    // Out of turn: 3 pool paid, the bleeder burned, the action fails.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.a.index()].in_play);
    assert_eq!(e.state.seats[1].pool, 27);
    assert!(!e.state.seats[0].has_edge);
    assert!(e.state.seats[1].out_of_turn.is_some());
    // The bled seat's card failed the action: its hindrance.
    use zvtes::profile::Count;
    assert_eq!(e.profiles[1].get(Count::Hindrances), 1);
}

// [LSJ 20070203] Archon Investigation "is played only after all blocks have
// been declined": the bleed at 4 before blocks (Conditioning [DOM] in the
// acting seat's block window), the bled seat is not offered it while it may
// still block, only once blocks are declined.
#[test]
fn archon_investigation_waits_for_blocks_to_be_declined() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Conditioning"));
    e.state.seats[1]
        .hand
        .push(find_library("Archon Investigation"));
    let archon = Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: Target::None,
    };
    pick(e, bleed(t.a));
    pick(e, play(0, 1, t.a));
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(req.options.contains(&block(t.b)));
    assert!(!req.options.contains(&archon), "blocks not yet declined");
    pick(e, Choice::Pass);
    let req = until(e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    assert!(req.options.contains(&archon));
}

fn archon_sequence(t: &mut Table) -> Choice {
    let e = &mut t.e;
    e.state.seats[0].hand.push(find_library("Conditioning"));
    e.state.seats[1]
        .hand
        .push(find_library("Archon Investigation"));
    pick(e, bleed(t.a));
    pick(e, Choice::Pass);
    pick(e, Choice::Pass);
    pick(e, play(0, 1, t.a)); // [DOM] +3: bleed 4
    let archon = Choice::Play {
        card: 0,
        mode: 0,
        actor: None,
        target: Target::None,
    };
    pick(e, archon);
    archon
}

// Tension in the Ranks in play: Archon Investigation burns a ready minion,
// so the bleeder's Methuselah burns 1 pool inside the play's resolution —
// at 1 pool they are ousted there, and the turn passes (no minion phase for
// them); their predator scores.
#[test]
fn archon_investigation_under_tension_in_the_ranks_ousts_the_bleeder_s_methuselah() {
    let mut t = table();
    t.e.state.seats[0].pool = 1;
    t.e.state.cards.push(CardInPlay::new(
        find_library("Tension in the Ranks"),
        SeatId(2),
        None,
        0,
    ));
    archon_sequence(&mut t);
    let e = &mut t.e;
    let req = request(e);
    assert_eq!(req.seat, SeatId(1));
    assert!(e.state.seats[0].ousted);
    assert!(!e.state.minions[t.a.index()].in_play);
    assert_eq!(e.state.seats[2].half_vps, 2);
    assert_eq!(e.state.seats[2].pool, 36);
    assert_eq!(e.state.living(), 2);
}

// Archon Investigation at exactly 3 pool: its player pays down to 0 and is
// ousted by their own out-of-turn play; the active Methuselah's turn goes
// on (the failed action ends, their minion phase resumes) and they score
// the oust as the predator.
#[test]
fn archon_investigation_at_three_pool_ousts_its_player_and_the_turn_goes_on() {
    let mut t = table();
    t.e.state.seats[1].pool = 3;
    archon_sequence(&mut t);
    let e = &mut t.e;
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(!e.state.minions[t.a.index()].in_play);
    assert_eq!(e.state.seats[0].half_vps, 2);
    assert_eq!(e.state.seats[0].pool, 36);
    assert_eq!(e.state.living(), 2);
}

// rules-qa 2.4 — a wake is playable in the as-played window of a card
// played during the action, before that card's effect exists: Eyes of
// Argus wakes B before Consign to Oblivion raises reaction costs.
// Rulings: [TOM 19951129].
#[test]
fn wake_playable_in_as_played_window() {
    let mut t = table();
    let e = &mut t.e;
    e.state.minions[t.b.index()].locked = true;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1]
        .hand
        .extend([find_library("Eyes of Argus"), find_library("Deflection")]);
    pick(e, bleed(t.o));
    let req = expect(e, SeatId(0), WindowLabel::ActionAsAnnounced);
    assert_eq!(plays(&req), vec![play(0, 0, t.o), play(0, 1, t.o)]);
    pick(e, play(0, 0, t.o));
    // Consign's as-played window: seat 1's only play is the wake (B is
    // locked); not the intercept, not Deflection.
    let req = expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    assert_eq!(plays(&req), vec![play(0, 1, t.b)]);
    assert!(e.state.layers.is_empty()); // Consign has not resolved
    pick(e, play(0, 1, t.b));
    // Both settle; state A: B, woken, may attempt to block.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert_eq!(e.state.layers.len(), 1);
    assert!(req.options.contains(&Choice::DeclareBlock { minion: t.b }));
    pick(e, Choice::Pass); // declines
                           // C: Deflection now costs 2 blood; C (6 blood) and woken B may play it.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlocksDeclined);
    assert_eq!(plays(&req).len(), 3);
}

#[test]
fn consign_raises_reaction_costs() {
    let mut t = table();
    let e = &mut t.e;
    e.state.minions[t.b.index()].blood = 1;
    e.state.minions[t.c.index()].blood = 1;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1].hand.push(find_library("Deflection"));
    pick(e, bleed(t.o));
    pick(e, play(0, 0, t.o));
    pick(e, Choice::Pass); // seat 1 declines
                           // Deflection costs 2 blood now; nobody can pay: C elides, bleed lands.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].pool, 29);
    assert_eq!(e.state.seats[1].hand.len(), 1);
}

#[test]
fn as_played_window_wakes_and_cancels_only() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1]
        .hand
        .extend([find_library("Eyes of Argus"), find_library("Conditioning")]);
    pick(e, bleed(t.o));
    pick(e, play(0, 0, t.o));
    // B is unlocked: no wake to play; the intercept mode is not an
    // as-played play; Conditioning is a modifier. The as-played window
    // elides entirely and state A opens on seat 1's attempts.
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(plays(&req).is_empty());
}

// rules-qa 2.4 — a plain unlock reaction is no wake: the as-played window
// admits wakes and cancels only. Forced Vigilance [FOR] for a locked
// superior Fortitude vampire waits for the action's own windows; Eyes of Argus
// wakes B as Consign is played.
#[test]
fn an_unlock_reaction_waits_out_the_as_played_window() {
    let mut t = table();
    let e = &mut t.e;
    let f = e.add_minion(SeatId(1), find_card("Brock Sterling"), 3, false); // FOR
    e.state.minions[t.b.index()].locked = true;
    e.state.minions[f.index()].locked = true;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1].hand.extend([
        find_library("Eyes of Argus"),
        find_library("Forced Vigilance"),
    ]);
    pick(e, bleed(t.o));
    pick(e, play(0, 0, t.o));
    let req = expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    assert_eq!(plays(&req), vec![play(0, 1, t.b)]);
    pick(e, Choice::Pass);
    let req = expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(plays(&req).contains(&play(1, 1, f)), "{:?}", req.options);
}

// rules-qa 110.1 — nothing but wakes and cancels in an as-played window,
// no draw either (owner, 2026-11-06): Eyes of Argus played in Consign's
// window is replaced as that window closes, not as it resolves — still
// held while seat 1 is asked again there (a second wake, for C).
#[test]
fn a_wake_in_an_as_played_window_is_replaced_as_it_closes() {
    let mut t = table();
    let e = &mut t.e;
    e.state.minions[t.b.index()].locked = true;
    e.state.minions[t.c.index()].locked = true;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1]
        .hand
        .extend([find_library("Eyes of Argus"), find_library("Eyes of Argus")]);
    fill_hand(e, 1);
    let villein = find_library("Villein");
    e.state.seats[1].library.push(villein);
    pick(e, bleed(t.o));
    pick(e, play(0, 0, t.o));
    let req = expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, play(0, 1, t.b)));
    let req = expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    assert!(!e.state.seats[1].hand.contains(&villein), "not drawn yet");
    assert_eq!(e.state.seats[1].held[Release::AsPlayedWindow], 1);
    e.choose(index_of(&req, Choice::Pass));
    expect(e, SeatId(1), WindowLabel::ActionBlock);
    assert!(
        e.state.seats[1].hand.contains(&villein),
        "drawn as it closed"
    );
    assert_eq!(e.state.seats[1].held[Release::AsPlayedWindow], 0);
}

// rules-qa 110.1 — no extra draw in an as-played window either: Ira
// Rivers's draw for an Auspex card she plays, a wake in Consign's window,
// is offered as that window closes, after its replacement.
#[test]
fn an_extra_draw_on_a_wake_waits_out_the_as_played_window() {
    let mut t = table();
    let e = &mut t.e;
    let ira = e.add_minion(SeatId(1), find_card("Ira Rivers"), 4, false);
    e.state.minions[ira.index()].locked = true;
    e.state.minions[t.c.index()].locked = true;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1]
        .hand
        .extend([find_library("Eyes of Argus"), find_library("Eyes of Argus")]);
    fill_hand(e, 1);
    e.state.seats[1].library = vec![find_library("Villein"); 3].into();
    pick(e, bleed(t.o));
    pick(e, play(0, 0, t.o));
    let req = expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    e.choose(index_of(&req, play(0, 1, ira)));
    // Asked again in the window (a wake for C): no draw offered first.
    expect(e, SeatId(1), WindowLabel::CardAsPlayed);
    assert_eq!(e.state.seats[1].held[Release::AsPlayedWindow], 1);
    pick(e, Choice::Pass);
    let req = expect(e, SeatId(1), WindowLabel::Draw);
    assert_eq!(req.options, vec![Choice::Pass, Choice::DrawLibrary]);
    assert_eq!(e.state.seats[1].held[Release::AsPlayedWindow], 0);
}

#[test]
fn consign_superior_defers_reaction_replacement_to_the_end_of_the_action() {
    let mut t = table();
    let e = &mut t.e;
    e.state.seats[0]
        .hand
        .push(find_library("Consign to Oblivion"));
    e.state.seats[1].hand.push(find_library("Deflection"));
    e.state.seats[1].library.push(find_library("Villein"));
    fill_hand(e, 1);
    pick(e, bleed(t.o));
    pick(e, play(0, 1, t.o)); // [OBL]
    pick(e, Choice::Pass); // seat 1 declines
    pick(e, redirect(1, t.c, SeatId(2)));
    // Deflection resolved (2 blood): not replaced yet.
    let req = expect(e, SeatId(2), WindowLabel::ActionBlock);
    assert!(req.options.contains(&Choice::DeclareBlock { minion: t.d }));
    assert_eq!(e.state.minions[t.c.index()].blood, 4);
    assert!(!e.state.seats[1].hand.contains(&find_library("Villein")));
    pick(e, Choice::Pass); // seat 2 declines
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.seats[1].hand.last(), Some(&find_library("Villein")));
    assert!(e.state.layers.is_empty()); // action layers popped
    assert_eq!(e.state.seats[2].pool, 29);
}

#[test]
fn homunculus_employ_then_unlock_ability_and_nra_by_card_name() {
    let mut t = table();
    let e = &mut t.e;
    let homunculus = find_library("Homunculus");
    e.state.seats[0].hand.extend([homunculus, homunculus]);
    let req = expect(e, SeatId(0), WindowLabel::MinionPhase);
    // P (PRO) may employ at either level; A and O (no Protean) may not;
    // the two copies alike, one play for them.
    let employ = |card, mode| play(card, mode, t.p);
    assert_eq!(plays(&req), vec![employ(0, 0), employ(0, 1)]);
    pick(e, employ(0, 1));
    // +1 stealth, undirected, no intercept anywhere: no attempt can reach
    // it (declined); the retainer enters play with 2 life.
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert_eq!(e.state.cards.len(), 1);
    assert_eq!(
        (e.state.cards[0].host, e.state.cards[0].counters),
        (Some(t.p), 2)
    );
    assert!(e.state.minions[t.p.index()].locked);
    // NRA: even unlocked, P cannot employ a second Homunculus this turn.
    e.state.minions[t.p.index()].locked = false;
    let req = expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(plays(&req).is_empty());
    e.state.minions[t.p.index()].locked = true;
    pick(e, Choice::Pass); // minion phase; influence elides
    pick(e, Choice::Pass); // discard phase
                           // Seat 1's unlock phase: seat 0 may burn 1 blood from P to unlock it.
    let req = expect(e, SeatId(0), WindowLabel::UnlockAbilities);
    assert_eq!(
        req.options,
        vec![
            Choice::Pass,
            Choice::UseAbility {
                source: AbilitySource::Card(CardId(0)),
                ability: 0,
                actor: None,
                target: Target::None
            }
        ]
    );
    pick(
        e,
        Choice::UseAbility {
            source: AbilitySource::Card(CardId(0)),
            ability: 0,
            actor: None,
            target: Target::None,
        },
    );
    let _ = request(e);
    assert!(!e.state.minions[t.p.index()].locked);
    assert_eq!(e.state.minions[t.p.index()].blood, 5);
}

// [LSJ 20010817] [PIB 20131013] Archon Investigation "targets the bleeding
// vampire (eg. costs one more against Secure Haven)".
#[test]
fn archon_investigation_costs_one_more_against_a_secure_haven() {
    let mut t = table();
    let e = &mut t.e;
    e.state.cards.push(zvtes::state::CardInPlay::new(
        find_library("Secure Haven"),
        SeatId(0),
        Some(t.a),
        0,
    ));
    e.state.layers.push(zvtes::cards::Layer {
        scope: zvtes::cards::Scope::InPlay,
        modifier: zvtes::cards::Modifier::Haven,
        source: zvtes::state::CardId(e.state.cards.len() as u32 - 1),
    });
    archon_sequence(&mut t);
    let e = &mut t.e;
    expect(e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!e.state.minions[t.a.index()].in_play);
    assert_eq!(e.state.seats[1].pool, 26, "3 + 1");
}

// [ANK 20220210] When the final bleed oust drops the survivor's hand size
// (The Bitter and Sweet Story leaves play), the game ends at once without
// prompting DiscardDown or ActionAfterResolution.
#[test]
fn final_oust_dropping_hand_size_ends_game_without_discard_down() {
    let mut e = Engine::bare(2);
    let actor = e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.state.seats[0].half_vps = 2;
    e.state.seats[1].pool = 1;
    let card = find_library("Bitter and Sweet Story, The");
    let id = zvtes::state::CardId(e.state.cards.len() as u32);
    e.state
        .cards
        .push(zvtes::state::CardInPlay::new(card, SeatId(1), None, 0));
    e.state.layers.push(zvtes::cards::Layer {
        scope: zvtes::cards::Scope::InPlay,
        modifier: zvtes::cards::Modifier::HandSizePerVp(2),
        source: id,
    });
    for _ in 0..9 {
        e.state.seats[0].hand.push(find_library("Blood Doll"));
    }
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));
    pick(
        &mut e,
        Choice::TakeAction {
            minion: actor,
            action: ActionKind::Bleed,
            target: None,
        },
    );
    match e.run() {
        zvtes::game::Step::Over(vps) => assert_eq!(vps, vec![6, 0]),
        zvtes::game::Step::Decision(req) => {
            panic!("unexpected post-game decision: {:?}", req.window)
        }
    }
}

// [ANK 20220210] A master play (Personal Involvement) ousting the sole
// opponent ends the game immediately instead of resuming MasterPhase.
#[test]
fn master_play_ousting_last_opponent_ends_game_immediately() {
    let mut e = Engine::bare(2);
    e.add_minion(SeatId(0), plain("Ventrue", 0), 4, false);
    e.state.seats[0].pool = 4;
    e.state.seats[1].pool = 3;
    e.state.seats[0]
        .hand
        .push(find_library("Personal Involvement"));
    e.state.seats[0].hand.push(find_library("Blood Doll"));
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[1].library.push(find_library("Blood Doll"));
    e.at_master_phase();
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: None,
            target: Target::None,
        },
    );
    // Seat 1 declines to cancel Personal Involvement (burning 2 pool).
    pick(&mut e, Choice::Pass);
    match e.run() {
        zvtes::game::Step::Over(vps) => assert_eq!(vps, vec![4, 0]),
        zvtes::game::Step::Decision(req) => {
            panic!("unexpected post-game decision: {:?}", req.window)
        }
    }
}
