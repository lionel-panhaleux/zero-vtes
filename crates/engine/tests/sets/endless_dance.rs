//! The Endless Dance (30th Anniversary): the deck's new cards, appended to
//! the generated tables (`ADDED_BATCHES`).
//! Windows with a single option are elided, so the scripts only stop where
//! a real decision exists.

use zvtes::cards::{self, AbilitySource, Effect, Layer, Scope, Target};
use zvtes::crypt::CRYPT;
use zvtes::decision::{ActionKind, Choice, WindowLabel};
use zvtes::decks::Deck;
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};
use zvtes::state::{find_card, find_library, CardId, CardInPlay};

use crate::common;
use common::*;

// ---- Helpers ----------------------------------------------------------------

/// `n` seats at seat 0's minion phase, turn 4, 10 pool each.
fn game(n: usize) -> Engine {
    let mut e = Engine::bare(n);
    for s in &mut e.state.seats {
        s.pool = 10;
    }
    e.state.turn = 4;
    e
}

fn pool(e: &Engine) -> Vec<i32> {
    e.state.seats.iter().map(|s| s.pool).collect()
}

fn use_at(card: CardId, ability: u8, actor: Option<MinionId>, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Card(card),
        ability,
        actor,
        target,
    }
}

fn vampire_ability(m: MinionId, ability: u8, target: Target) -> Choice {
    Choice::UseAbility {
        source: AbilitySource::Vampire(m),
        ability,
        actor: None,
        target,
    }
}

/// A card already in play for `seat`, on `host` if given, with its first
/// mode's layers (no play): its id.
fn in_play(e: &mut Engine, seat: u8, name: &str, host: Option<MinionId>) -> CardId {
    let card = find_library(name);
    e.state
        .cards
        .push(CardInPlay::new(card, SeatId(seat), host, 0));
    let id = CardId(e.state.cards.len() as u32 - 1);
    for effect in cards::lookup(card).expect("definition").modes[0].effects {
        if let Effect::Layer(modifier) = effect {
            e.state.layers.push(Layer {
                scope: Scope::InPlay,
                modifier: *modifier,
                source: id,
            });
        }
    }
    id
}

/// Seat 0: `caller` and a spare; the others' given vampires.
fn table(caller: &str) -> (Engine, MinionId) {
    let mut e = game(3);
    let m = e.add_minion(SeatId(0), find_card(caller), 4, false);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    (e, m)
}

// ---- The deck ----------------------------------------------------------------

// The Endless Dance: the reviewed decklist (the bundle minus its 20 extras),
// 12 crypt and 88 library cards, every card defined — but Kazuki Hanabira
// and Valentina Osako, who print no text.
#[test]
fn the_endless_dance_is_a_complete_anniversary_deck() {
    let deck = Deck::anniversary(1);
    assert_eq!(deck.name, "The Endless Dance (Thirtieth Anniversary)");
    assert_eq!(deck.crypt_cards().len(), 12);
    assert_eq!(deck.library_cards().len(), 88);
    assert_eq!(deck.clan(), "Toreador");
    for c in deck.crypt_cards() {
        let name = CRYPT[c as usize].name;
        let textless = ["Kazuki Hanabira", "Valentina Osako"].contains(&name);
        assert_eq!(cards::vampire(c).is_some(), !textless, "{name}");
    }
    for c in deck.library_cards() {
        assert!(cards::lookup(c).is_some(), "{c}");
    }
}

// ---- Vampires ------------------------------------------------------------------

// "During a referendum she calls, Diana can burn 1 blood to cancel a
// reaction card as it is played (cost is still paid). +1 bleed."
#[test]
fn diana_iadanza_cancels_a_reaction_in_a_referendum_she_calls() {
    let (mut e, diana) = table("Diana Iadanza");
    let z = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Political Stranglehold"]);
    hand(&mut e, 1, &["Delaying Tactics"]);
    pick(&mut e, play(0, 0, diana));
    to_referendum(&mut e);
    let tactics = find_library("Delaying Tactics");
    // Seat 1 plays Delaying Tactics; Diana cancels it.
    pick_when(&mut e, play(0, 0, z));
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    assert!(req
        .options
        .contains(&vampire_ability(diana, 0, Target::None)));
    pick(&mut e, vampire_ability(diana, 0, Target::None));
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    close_polling(&mut e);
    request(&mut e);
    assert_eq!(blood(&e, diana), 3);
    assert!(e.state.seats[1].ash.contains(&tactics));
    assert!(e
        .state
        .once_played
        .contains(&find_library("Political Stranglehold")));
}

// "If François is ready during your unlock phase, he can burn 2 blood to
// lock a younger vampire. +1 bleed."
#[test]
fn francois_villon_locks_a_younger_vampire_in_his_unlock_phase() {
    let (mut e, francois) = table("François Villon");
    let young = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let lock = vampire_ability(francois, 0, Target::Minion(young));
    to_minion_phase(&mut e, SeatId(1));
    to_minion_phase(&mut e, SeatId(2));
    let req = offering(&mut e, lock);
    assert_eq!(req.seat, SeatId(0));
    pick(&mut e, lock);
    request(&mut e);
    assert_eq!(blood(&e, francois), 2);
    assert!(e.state.minions[young.index()].locked);
}

// "Methuselahs casting (including controlling a minion casting) votes or
// ballots against a referendum called by Marcos burn 1 pool once results
// are tallied": once each Methuselah, however many sources
// (spec §3.7.6).
#[test]
fn marcos_belegrad_burns_1_pool_from_each_methuselah_voting_against() {
    let (mut e, marcos) = table("Marcos Belegrad");
    let ingrid = e.add_minion(SeatId(1), find_card("Ingrid Rossler"), 4, false);
    let mark = e.add_minion(SeatId(2), find_card("Mark Decker"), 4, false);
    e.state.seats[1].has_edge = true;
    hand(&mut e, 0, &["Political Stranglehold"]);
    pick(&mut e, play(0, 0, marcos));
    to_referendum(&mut e);
    pick_when(&mut e, votes(marcos, true));
    pick_when(&mut e, votes(ingrid, false));
    pick_when(&mut e, Choice::CastEdge { favor: false });
    pick_when(&mut e, votes(mark, false));
    close_polling(&mut e);
    request(&mut e);
    assert_eq!(pool(&e), vec![10, 9, 9], "failed 2 to 5: no gain");
}

// [LSJ 20011022] "The ability can be used when in torpor": Modius
// discards a master card for +1 vote in the polling step of any
// referendum.
#[test]
fn modius_discards_a_master_for_a_vote_even_in_torpor() {
    let (mut e, caller) = table("Ingrid Rossler");
    let modius = e.add_minion(SeatId(1), find_card("Modius"), 4, true);
    hand(&mut e, 0, &["Political Stranglehold"]);
    hand(&mut e, 1, &["Zillah's Valley"]);
    pick(&mut e, play(0, 0, caller));
    to_referendum(&mut e);
    pick_when(&mut e, vampire_ability(modius, 0, Target::None));
    // The lone master card to discard: chosen without a decision.
    request(&mut e);
    assert!(e.state.seats[1].hand.is_empty());
    assert!(e.state.seats[1]
        .ash
        .contains(&find_library("Zillah's Valley")));
}

// [LSJ 20011022] "The ability can be used when in torpor": during his
// controller's unlock phase, Silvian takes 1 blood from a prince they
// control.
#[test]
fn silvian_popescu_takes_a_princes_blood_even_in_torpor() {
    let (mut e, francois) = table("François Villon");
    let silvian = e.add_minion(SeatId(0), find_card("Silvian Popescu"), 0, true);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let take = vampire_ability(silvian, 0, Target::Minion(francois));
    to_minion_phase(&mut e, SeatId(1));
    to_minion_phase(&mut e, SeatId(2));
    pick_when(&mut e, take);
    request(&mut e);
    assert_eq!(blood(&e, silvian), 1);
    assert_eq!(blood(&e, francois), 3);
}

// ---- Library ---------------------------------------------------------------------

// [LSJ 20030502] Awe: "X can be zero, but not less than zero": [pre] +X+1
// votes at X = 0, [PRE] +2X+1 at X = 2.
#[test]
fn awe_adds_x_plus_1_votes_and_x_may_be_0() {
    for (mode, x, more) in [(0u8, 0u8, 1u8), (1, 2, 5)] {
        let (mut e, diana) = table("Diana Iadanza");
        e.state.minions[diana.index()].blood = 6;
        hand(&mut e, 0, &["Political Stranglehold", "Awe"]);
        pick(&mut e, play(0, 0, diana));
        to_referendum(&mut e);
        pick_when(&mut e, play(0, mode, diana));
        pick(&mut e, set_x(x));
        request(&mut e);
        let before = e
            .referendum()
            .expect("referendum")
            .votes_of(&e.state, diana);
        assert_eq!(before, 3 + more, "Justicar 3 + Awe");
        assert_eq!(blood(&e, diana), 6 - x);
    }
}

// [RTR 19960530] Business Pressure: "there can be some give and take during
// the resolution of the effect. For example, each Methuselah can choose to
// burn one pool at a time as pool is burned for votes" (RTR 19960530
// superseded, owner 2026-11-11): in turn from its player, one pool at a time,
// burned at once, on a side; the card resolves once all have passed in a row.
// [PRE]: its player gets 3 votes a pool, the others 2. [RTR 20040501] "Cannot
// be used before the terms are set": first offered in the polling step.
#[test]
fn business_pressure_burns_one_pool_at_a_time_until_all_pass() {
    let (mut e, diana) = table("Diana Iadanza");
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    let req = offering(&mut e, pressure);
    assert_eq!(
        req.window,
        WindowLabel::ReferendumPolling,
        "after the terms"
    );
    pick(&mut e, pressure);
    let side = |favor| Choice::CastCardVote { favor };
    // Each pool burned at once: the pools after each choice.
    for (seat, choice, pools) in [
        (0, side(true), [9, 10, 10]),
        (1, side(false), [9, 9, 10]),
        (2, Choice::Pass, [9, 9, 10]),
        (0, Choice::Pass, [9, 9, 10]),
        // Seat 1 answers again.
        (1, side(false), [9, 8, 10]),
        (2, Choice::Pass, [9, 8, 10]),
        (0, side(true), [8, 8, 10]),
        (1, Choice::Pass, [8, 8, 10]),
        (2, Choice::Pass, [8, 8, 10]),
        (0, Choice::Pass, [8, 8, 10]),
    ] {
        let req = expect(&mut e, SeatId(seat), WindowLabel::ReferendumPolling);
        assert!(e.referendum().expect("referendum").pressure.is_some());
        assert!(req.options.contains(&choice), "{seat}: {:?}", req.options);
        pick(&mut e, choice);
        assert_eq!(pool(&e), pools.to_vec());
    }
    request(&mut e);
    let r = e.referendum().expect("referendum");
    assert!(r.pressure.is_none(), "resolved");
    assert_eq!(r.tally(&e.state), (6, 4));
}

// [LSJ 20081105] [RTR 19960530] Burning the last pool in Business Pressure:
// the caller ousting aborts the referendum without tallying or resolving its
// effects; a non-caller ousting gets no votes for that pool (and ends the
// game immediately when only one survivor remains).
#[test]
fn business_pressure_ousts_abort_caller_referendum_and_grant_no_votes() {
    let side = |favor| Choice::CastCardVote { favor };
    // 1. Caller self-ousts mid-Business Pressure with votes in favor: the
    // referendum is aborted without resolving Kine Resources Contested.
    let (mut e, diana) = table("Diana Iadanza");
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    e.state.seats[0].pool = 2;
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    offering(&mut e, pressure);
    pick(&mut e, pressure);
    pick(&mut e, side(true)); // seat 0: pool 2 -> 1, +3 votes
    pick(&mut e, side(true)); // seat 1: pool 10 -> 9, +2 votes
    pick(&mut e, Choice::Pass); // seat 2 passes
    pick(&mut e, side(true)); // seat 0: pool 1 -> 0, ousted!
    assert!(e.state.seats[0].ousted);
    assert!(e.referendum().is_none());
    assert!(e.action().is_none());
    assert_eq!(e.state.active, SeatId(1), "turn passed to prey");
    // Seat 2 (predator of seat 0) got +6 pool; KRC did not resolve on seat 1.
    assert_eq!(pool(&e), vec![0, 9, 16]);

    // 2. Non-caller burns their last pool in a 3p game: ousted, no votes
    // added for the ousting pool (LSJ 20081105), referendum continues.
    let (mut e, diana) = table("Diana Iadanza");
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    e.state.seats[1].pool = 1;
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    offering(&mut e, pressure);
    pick(&mut e, pressure);
    pick(&mut e, Choice::Pass); // seat 0 passes
    pick(&mut e, side(true)); // seat 1: pool 1 -> 0, ousted, no votes
    assert!(e.state.seats[1].ousted);
    assert_eq!(e.referendum().expect("referendum").tally(&e.state), (0, 0));

    // 3. Non-caller burns their last pool in a 2p game: game ends immediately.
    let mut e = game(2);
    let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 6, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.state.seats[1].pool = 1;
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    offering(&mut e, pressure);
    pick(&mut e, pressure);
    pick(&mut e, Choice::Pass); // seat 0 passes
    let req = expect(&mut e, SeatId(1), WindowLabel::ReferendumPolling);
    e.choose(index_of(&req, side(true)));
    assert!(
        matches!(e.run(), zvtes::game::Step::Over(_)),
        "game ends immediately with one survivor"
    );
    assert!(e.referendum().is_none());

    // 4. Non-caller deferred oust (Life Boon declined) in Business Pressure
    // prunes the ousted seat from pressure and polling even with Vox Senis.
    let (mut e, diana) = table("Diana Iadanza");
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    in_play(&mut e, 0, "Vox Senis", None);
    e.state.seats[1].pool = 1;
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    hand(&mut e, 2, &["Life Boon"]);
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    offering(&mut e, pressure);
    pick(&mut e, pressure);
    pick(&mut e, Choice::Pass); // seat 0 passes
    pick(&mut e, side(true)); // seat 1: last pool -> deferred for seat 2's Life Boon
    let boon = expect(&mut e, SeatId(2), WindowLabel::ResolutionChoice);
    e.choose(index_of(&boon, Choice::Pass));
    let next = request(&mut e);
    assert!(e.state.seats[1].ousted);
    assert_ne!(next.seat, SeatId(1), "ousted seat never polled: {next:?}");
    for _ in 0..20 {
        let req = request(&mut e);
        assert_ne!(req.seat, SeatId(1), "ousted seat never polled: {req:?}");
        if req.window == WindowLabel::MinionPhase {
            break;
        }
        e.choose(index_of(&req, Choice::Pass));
    }
    assert!(e.referendum().is_none());
}

// [rules-qa 49.6] [RTR 19960530] An off-turn caller (Enkil Cog) ousting
// mid-referendum — via Ferraille or a deferred Life Boon declined during
// Business Pressure — aborts the referendum and resumes the active seat's
// minion phase.
#[test]
fn off_turn_caller_oust_mid_referendum_aborts_and_resumes_minion_phase() {
    for via_boon in [false, true] {
        let mut e = game(3);
        let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 6, false);
        e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
        e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
        let cog = in_play(&mut e, 0, "Enkil Cog", Some(diana));
        let ferraille = in_play(&mut e, 0, "Ferraille", None);
        e.state.active = SeatId(1);
        e.state.seats[0].pool = 1;
        hand(
            &mut e,
            0,
            &["Kine Resources Contested", "Business Pressure"],
        );
        if via_boon {
            hand(&mut e, 2, &["Life Boon"]);
        }
        // Seat 1 declares end of minion phase -> Enkil Cog offers an action.
        pick(&mut e, Choice::Pass);
        pick(&mut e, use_at(cog, 0, None, Target::None));
        pick(&mut e, play(0, 0, diana));
        if via_boon {
            let pressure = play(0, 1, diana);
            offering(&mut e, pressure);
            pick(&mut e, pressure);
            pick(&mut e, Choice::CastCardVote { favor: true });
            let boon = expect(&mut e, SeatId(2), WindowLabel::ResolutionChoice);
            e.choose(index_of(&boon, Choice::Pass));
        } else {
            let buy = use_at(ferraille, 0, None, Target::None);
            offering(&mut e, buy);
            pick(&mut e, buy);
        }
        let req = expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
        assert!(e.state.seats[0].ousted);
        assert!(e.referendum().is_none(), "{req:?}");
        assert!(e.action().is_none(), "{req:?}");
        assert_eq!(e.state.active, SeatId(1));
        assert_eq!(pool(&e), vec![0, 10, 16]);
    }

    // Active Methuselah (not the off-turn Enkil Cog caller) burns their last
    // pool in Business Pressure: turn ends immediately, aborting the action.
    let mut e = game(3);
    let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 6, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(diana));
    e.state.active = SeatId(1);
    e.state.seats[1].pool = 1;
    hand(
        &mut e,
        0,
        &["Kine Resources Contested", "Business Pressure"],
    );
    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(&mut e, play(0, 0, diana));
    let pressure = play(0, 1, diana);
    offering(&mut e, pressure);
    pick(&mut e, pressure);
    pick(&mut e, Choice::Pass); // seat 0 passes
    pick(&mut e, Choice::CastCardVote { favor: true }); // seat 1 (active): 1 -> 0
    let req = expect(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(e.referendum().is_none(), "{req:?}");
    assert!(e.action().is_none(), "{req:?}");
    assert_eq!(e.state.active, SeatId(2));
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Kine Resources Contested")));
}

// [ANK 20251125] [ANK 20251220] [LSJ 20050221-2] "A vampire can have net
// negative votes, but net negative votes do not subtract from the total when
// votes are tallied": Camarilla Conclave's -1 vote to each non-Camarilla
// vampire reaches Hartmut's 2 votes already cast. Unique, a "during" ability:
// once each political action, the votes or the stealth (ANK 20251125).
#[test]
fn camarilla_conclave_takes_votes_from_non_camarilla_vampires_once_an_action() {
    let (mut e, diana) = table("Diana Iadanza");
    let hartmut = e.add_minion(SeatId(1), find_card("Hartmut Stover"), 4, false);
    let conclave = in_play(&mut e, 0, "Camarilla Conclave", None);
    e.state.cards[conclave.index()].counters = 4;
    hand(&mut e, 0, &["Political Stranglehold"]);
    pick(&mut e, play(0, 0, diana));
    to_referendum(&mut e);
    pick_when(&mut e, votes(hartmut, false));
    pick_when(&mut e, use_at(conclave, 1, None, Target::None));
    request(&mut e);
    assert_eq!(e.referendum().expect("referendum").tally(&e.state), (0, 1));
    assert_eq!(e.state.cards[conclave.index()].counters, 3);
    never_offered_where(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        |o| matches!(o, Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == conclave),
    );

    // Its last counter used: burned.
    let (mut e, diana) = table("Diana Iadanza");
    let conclave = in_play(&mut e, 0, "Camarilla Conclave", None);
    e.state.cards[conclave.index()].counters = 1;
    hand(&mut e, 0, &["Political Stranglehold"]);
    pick(&mut e, play(0, 0, diana));
    to_referendum(&mut e);
    pick_when(&mut e, use_at(conclave, 1, None, Target::None));
    request(&mut e);
    assert!(
        !e.state.cards[conclave.index()].in_play,
        "no counters: burned"
    );
}

// Camarilla Conclave's "during a political action … or its polling step":
// a political action called with no card (Anarch Revolt's "call a
// referendum to burn this card"), yes; a referendum of no political action
// (a diablerie's blood hunt), no (owner, 2026-10-07; ANK 20251125).
#[test]
fn camarilla_conclave_needs_a_political_action_not_a_card() {
    let (mut e, diana) = table("Diana Iadanza");
    let hartmut = e.add_minion(SeatId(1), find_card("Hartmut Stover"), 4, false);
    let revolt = in_play(&mut e, 1, "Anarch Revolt", None);
    let conclave = in_play(&mut e, 0, "Camarilla Conclave", None);
    e.state.cards[conclave.index()].counters = 4;
    let minus = use_at(conclave, 1, None, Target::None);
    pick(&mut e, use_at(revolt, 0, Some(diana), Target::None));
    to_referendum(&mut e);
    pick_when(&mut e, votes(hartmut, false));
    pick_when(&mut e, minus);
    request(&mut e);
    assert_eq!(e.referendum().expect("referendum").tally(&e.state), (0, 1));

    // A blood hunt: never offered.
    let (mut e, diana) = table("Diana Iadanza");
    let victim = e.add_minion(SeatId(1), plain("Brujah", 1), 2, true);
    e.add_minion(SeatId(1), plain("Brujah", 2), 4, false);
    let conclave = in_play(&mut e, 0, "Camarilla Conclave", None);
    e.state.cards[conclave.index()].counters = 4;
    pick(
        &mut e,
        Choice::TakeAction {
            minion: diana,
            action: ActionKind::Diablerie,
            target: Some(victim),
        },
    );
    let mut hunted = false;
    for _ in 0..40 {
        let req = request(&mut e);
        if req.window == WindowLabel::BloodHuntPolling {
            hunted = true;
            assert!(
                !req.options.iter().any(|o| matches!(o,
                    Choice::UseAbility { source: AbilitySource::Card(c), .. } if *c == conclave)),
                "no political action"
            );
        }
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            break;
        }
        e.choose(fallback(&req));
    }
    assert!(hunted, "a blood hunt was called");
}

// [ANK 20200525-2] Immortal Grapple "Is still considered played if it is
// canceled as it is played (eg. Charismatic Aura). A second one cannot be
// played in the same round as its card text forbids it." Charismatic
// Aura's blood is burned to cancel the grapple; [ANK 20210226] "The card
// cannot be played if the minion cannot afford to burn the blood."
#[test]
fn charismatic_aura_cancels_a_grapple_which_still_counts_as_played() {
    let (mut e, diana) = table("Diana Iadanza");
    let z = e.add_minion(SeatId(1), vampire_with("POT", 0), 4, false);
    hand(&mut e, 0, &["Charismatic Aura"]);
    hand(&mut e, 1, &["Immortal Grapple", "Immortal Grapple"]);
    let grapple = play(0, 0, z);
    let aura = play(0, 0, diana);
    pick(&mut e, bleed(diana));
    pick(&mut e, block(z));
    pick_when(&mut e, grapple);
    let req = expect(&mut e, SeatId(0), WindowLabel::CardAsPlayed);
    assert!(req.options.contains(&aura));
    pick(&mut e, aura);
    never_offered_until(&mut e, SeatId(0), WindowLabel::MinionPhase, grapple);
    assert_eq!(e.state.seats[1].ash.len(), 1, "one grapple, still played");

    // No blood: no Charismatic Aura.
    let (mut e, diana) = table("Diana Iadanza");
    let z = e.add_minion(SeatId(1), vampire_with("POT", 0), 4, false);
    hand(&mut e, 0, &["Charismatic Aura"]);
    hand(&mut e, 1, &["Immortal Grapple"]);
    pick(&mut e, bleed(diana));
    pick(&mut e, block(z));
    e.state.minions[diana.index()].blood = 0;
    pick_when(&mut e, play(0, 0, z));
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        play(0, 0, diana),
    );
}

// [LSJ 20100129] [ANK 20191228] Confiscation "Cannot be used or played if
// the conditions for the terms of the referendum cannot be met": no
// equipment in play, none; with one, it passes and the equipment moves
// onto the chosen vampire.
#[test]
fn confiscation_moves_an_equipment_to_the_chosen_vampire() {
    let (mut e, francois) = table("François Villon");
    let z = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Confiscation"]);
    let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(plays(&req).is_empty(), "no equipment");
    let magnum = in_play(&mut e, 1, ".44 Magnum", Some(z));
    pick(&mut e, play(0, 0, francois));
    // The lone equipment chosen without a decision; then the vampire.
    pick(&mut e, Choice::ChooseMinion(francois));
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    close_polling(&mut e);
    request(&mut e);
    assert_eq!(e.state.cards[magnum.index()].host, Some(francois));
    assert_eq!(e.state.card_controller(magnum), SeatId(0));
}

// [LSJ 20011214-2] Loup "Can be used even if the stealth is not currently
// needed": +1 stealth to every Toreador; burned after a Toreador's
// successful action; only one a turn.
#[test]
fn loup_gives_toreador_stealth_until_a_successful_action() {
    let mut e = game(3);
    let kazuki = e.add_minion(SeatId(0), find_card("Kazuki Hanabira"), 2, false);
    let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 4, false);
    for s in [1, 2] {
        let m = e.add_minion(SeatId(s), plain("Brujah", s as usize), 4, false);
        e.state.minions[m.index()].locked = true;
    }
    hand(&mut e, 0, &["Loup", "Loup"]);
    pick(&mut e, bleed(kazuki));
    // Offered with no block attempt: stealth not needed.
    pick_when(&mut e, play(0, 0, kazuki));
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    let loup = find_library("Loup");
    assert!(e.state.cards.iter().any(|c| c.card == loup), "put in play");
    assert!(
        !e.state.cards.iter().any(|c| c.in_play && c.card == loup),
        "burned by the success"
    );
    assert!(e.state.seats[0].ash.contains(&loup));
    // Only one a turn.
    pick(&mut e, bleed(diana));
    never_offered_until(
        &mut e,
        SeatId(1),
        WindowLabel::MinionPhase,
        play(0, 0, diana),
    );
}

// [LSJ 20010702] [RTR 19941006] [LSJ 19991025] [LSJ 20100527] "If a minion
// who is attempting to block is locked, then that block will fail": The
// Louvre locks the Toreador attempting to block. With the Prince of Paris
// (François), it locks any minion.
#[test]
fn the_louvre_locks_a_toreador_blocker_and_with_paris_any_minion() {
    let (mut e, a) = table("Ingrid Rossler");
    let toreador = e.add_minion(SeatId(1), find_card("Diana Iadanza"), 4, false);
    let louvre = in_play(&mut e, 0, "Louvre, Paris, The", None);
    let lock = use_at(louvre, 0, None, Target::Minion(toreador));
    pick(&mut e, bleed(a));
    pick_when(&mut e, block(toreador));
    pick_when(&mut e, lock);
    until(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(e.state.minions[toreador.index()].locked);
    assert_eq!(e.last_outcome, Some(zvtes::actions::Outcome::Successful));

    // Not a Toreador: only with the Prince of Paris.
    let (mut e, _) = table("Ingrid Rossler");
    let other = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let louvre = in_play(&mut e, 0, "Louvre, Paris, The", None);
    let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(!req
        .options
        .contains(&use_at(louvre, 1, None, Target::Minion(other))));
    e.add_minion(SeatId(0), find_card("François Villon"), 4, false);
    let req = expect(&mut e, SeatId(0), WindowLabel::MinionPhase);
    assert!(req
        .options
        .contains(&use_at(louvre, 1, None, Target::Minion(other))));
}

// [ANK 20210608] The Louvre "Can be used at any time, even between two
// actions, during another Methuselah's turn": seat 1 takes Action 1 with
// Brujah; strictly before Action 2, seat 0 receives PhaseImpulse and locks
// seat 1's Toreador; impulse returns to seat 1's MinionPhase where the
// Toreador can no longer act while seat 1's remaining vampire still can.
#[test]
fn the_louvre_is_used_between_two_actions_of_another_methuselah() {
    let mut e = game(3);
    e.add_minion(SeatId(0), plain("Brujah", 0), 4, false);
    let actor1 = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let toreador = e.add_minion(SeatId(1), find_card("Diana Iadanza"), 4, false);
    let actor3 = e.add_minion(SeatId(1), plain("Brujah", 3), 4, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let louvre = in_play(&mut e, 0, "Louvre, Paris, The", None);
    e.state.active = SeatId(1);
    let lock = use_at(louvre, 0, None, Target::Minion(toreador));
    // Seat 1 takes Action 1 (bleed with actor1); pass through action windows.
    pick(&mut e, bleed(actor1));
    // Strictly between Action 1 and Action 2, seat 0 locks Diana Iadanza.
    let req = until(&mut e, SeatId(0), WindowLabel::PhaseImpulse);
    assert!(e.is_between_actions());
    assert!(req.options.contains(&lock));
    pick(&mut e, lock);
    // Impulse returns to seat 1's MinionPhase; Diana is locked, actor3 acts.
    let req = expect(&mut e, SeatId(1), WindowLabel::MinionPhase);
    assert!(e.state.minions[toreador.index()].locked);
    assert!(!req.options.contains(&bleed(toreador)));
    assert!(req.options.contains(&bleed(actor3)));
}

// "Choose one or more Methuselahs. Successful referendum means each chosen
// Methuselah chooses up to three library cards in their ash heap and
// shuffles them into their library. Remove this card from the game, even
// if the action or the referendum fails or is canceled."
#[test]
fn reinforcements_shuffles_ash_cards_back_and_leaves_the_game() {
    let (mut e, francois) = table("François Villon");
    e.state.seats[0].ash = vec![
        find_library("Awe"),
        find_library("Loup"),
        find_library("Majesty"),
    ]
    .into();
    hand(&mut e, 0, &["Reinforcements"]);
    fill_hand(&mut e, 0);
    pick(&mut e, play(0, 0, francois));
    pick_when(&mut e, Choice::ChooseSeat(SeatId(0)));
    pick_when(&mut e, Choice::Pass);
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    close_polling(&mut e);
    pick_when(&mut e, Choice::FindCard(find_library("Awe")));
    pick_when(&mut e, Choice::FindCard(find_library("Majesty")));
    pick_when(&mut e, Choice::Pass);
    request(&mut e);
    let seat = &e.state.seats[0];
    assert_eq!(seat.ash, vec![find_library("Loup")]);
    assert!(seat.library.contains(&find_library("Awe")));
    assert!(seat.removed.contains(&find_library("Reinforcements")));

    // Canceled as it is played: removed all the same.
    let (mut e, francois) = table("François Villon");
    hand(&mut e, 0, &["Reinforcements"]);
    hand(&mut e, 1, &["Direct Intervention"]);
    pick(&mut e, play(0, 0, francois));
    pick_when(&mut e, master_play(0));
    request(&mut e);
    assert!(e.state.seats[0]
        .removed
        .contains(&find_library("Reinforcements")));
    assert!(!e.state.seats[0]
        .ash
        .contains(&find_library("Reinforcements")));
    let _ = ActionKind::Bleed;
}

// Confiscation against Eye of Hazimel ("while the bearer is ready, this
// equipment cannot be moved or stolen", RTR 19960221): it passes, the Eye
// stays.
#[test]
fn confiscation_cannot_take_eye_of_hazimel_off_a_ready_bearer() {
    let (mut e, francois) = table("François Villon");
    let z = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    hand(&mut e, 0, &["Confiscation"]);
    let eye = in_play(&mut e, 1, "Eye of Hazimel", Some(z));
    pick(&mut e, play(0, 0, francois));
    pick(&mut e, Choice::ChooseMinion(francois));
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    close_polling(&mut e);
    request(&mut e);
    assert_eq!(e.state.cards[eye.index()].host, Some(z));
}

// Mid-action active-seat oust during an off-turn Enkil Cog bleed must still
// flush action-end bookkeeping (`burn_at_end`, `acting`, `action_capacity`,
// `lent_disciplines`), burning Into Thin Air and sibling `BurnAtActionEnd`
// cards instead of leaving them stuck in play.
#[test]
fn enkil_cog_bleed_ousting_active_seat_flushes_into_thin_air_and_siblings() {
    // Into Thin Air played for stealth on an Enkil Cog bleed that ousts the
    // active seat: Into Thin Air burns to seat 0's ash heap, not left in play.
    let mut e = game(3);
    let actor = e.add_minion(SeatId(0), plain("Malkavian", 6), 6, false);
    e.state.minions[actor.index()]
        .gained_levels
        .extend(["obf", "obf"]);
    let blocker = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let seat2_vamp = e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(actor));
    e.state.active = SeatId(1);
    e.state.seats[1].pool = 1;
    hand(&mut e, 0, &["Into Thin Air"]);

    // Seat 1 ends minion phase -> Seat 0 uses Enkil Cog to bleed Seat 1.
    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(&mut e, bleed(actor));
    // Seat 1 attempts to block so stealth is needed -> Into Thin Air.
    pick_when(&mut e, Choice::DeclareBlock { minion: blocker });
    let ita = play(0, 0, actor);
    offering(&mut e, ita);
    pick(&mut e, ita);
    // Block fails, bleed ousts active Seat 1; turn passes to Seat 2.
    let req = expect(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(e.action().is_none(), "{req:?}");
    assert!(e.state.acting.is_none());
    assert!(e.state.action_capacity.is_none());
    assert!(e.state.lent_disciplines.is_empty());
    assert_eq!(e.state.active, SeatId(2));
    assert!(
        e.state
            .cards
            .iter()
            .all(|c| !(c.in_play && c.card == find_library("Into Thin Air"))),
        "Into Thin Air must not remain stuck in play after active-seat oust"
    );
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Into Thin Air")));

    // Seat 2's minion acts and is blocked: Into Thin Air is gone and unusable.
    pick(&mut e, bleed(seat2_vamp));
    assert_eq!(e.state.acting, Some(seat2_vamp));

    // Sibling `BurnAtActionEnd` cards: Masca [str], False Resonance [CHI],
    // Pocket Out of Time [TEM] played during an Enkil Cog bleed ousting active.
    for (card, mode, discs, needs_block) in [
        ("Masca", 1u8, &["str"][..], false),
        ("False Resonance", 1u8, &["chi", "chi"][..], true),
        ("Pocket Out of Time", 2u8, &["tem", "tem"][..], false),
    ] {
        let mut e = game(3);
        let actor = e.add_minion(SeatId(0), plain("Brujah", 6), 6, false);
        e.state.minions[actor.index()]
            .gained_levels
            .extend(discs.iter().copied());
        let blocker = e.add_minion(SeatId(1), plain("Brujah", 1), 4, !needs_block);
        e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
        let cog = in_play(&mut e, 0, "Enkil Cog", Some(actor));
        e.state.active = SeatId(1);
        e.state.seats[1].pool = 1;
        hand(&mut e, 0, &[card]);

        pick(&mut e, Choice::Pass);
        pick(&mut e, use_at(cog, 0, None, Target::None));
        pick(&mut e, bleed(actor));
        if needs_block {
            pick_when(&mut e, Choice::DeclareBlock { minion: blocker });
        }
        let p = play(0, mode, actor);
        offering(&mut e, p);
        pick(&mut e, p);
        expect(&mut e, SeatId(2), WindowLabel::MinionPhase);
        assert!(e.state.seats[1].ousted);
        assert!(e.state.acting.is_none());
        assert!(
            e.state
                .cards
                .iter()
                .all(|c| !(c.in_play && c.card == find_library(card))),
            "{card} must not remain in play after active-seat oust"
        );
        assert!(
            e.state.seats[0].ash.contains(&find_library(card)),
            "{card} should be in seat 0 ash heap"
        );
    }
}

// `INTO_THIN_AIR_BURN` carries `Requirement::ActorActing`: it is not offered
// on a non-acting vampire's card when another vampire acts.
#[test]
fn into_thin_air_burn_requires_actor_acting() {
    let mut e = game(2);
    let bystander = e.add_minion(SeatId(0), plain("Brujah", 6), 6, false);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 6), 6, false);
    let blocker = e.add_minion(SeatId(1), plain("Brujah", 1), 4, false);
    let ita = in_play(&mut e, 0, "Into Thin Air", Some(bystander));
    pick(&mut e, bleed(actor));
    pick_when(&mut e, Choice::DeclareBlock { minion: blocker });
    never_offered_until(
        &mut e,
        SeatId(0),
        WindowLabel::MinionPhase,
        use_at(ita, 0, None, Target::None),
    );
}

// Off-turn political action (Enkil Cog + Kine Resources Contested) ousting the
// active Methuselah must pass the turn cleanly in `after_referendum`.
#[test]
fn off_turn_referendum_ousting_active_seat_passes_turn() {
    let mut e = game(3);
    let diana = e.add_minion(SeatId(0), find_card("Diana Iadanza"), 6, false);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, true);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(diana));
    e.state.active = SeatId(1);
    e.state.seats[1].pool = 2;
    hand(&mut e, 0, &["Kine Resources Contested"]);

    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(&mut e, play(0, 0, diana));
    pick_when(
        &mut e,
        Choice::AllocateTo {
            seat: SeatId(0),
            n: 1,
        },
    );
    pick_when(
        &mut e,
        Choice::AllocateTo {
            seat: SeatId(1),
            n: 2,
        },
    );
    pick_when(&mut e, Choice::CastCardVote { favor: true });
    let req = until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(e.action().is_none(), "{req:?}");
    assert!(e.referendum().is_none());
    assert_eq!(e.state.active, SeatId(2));
    assert!(e.state.seats[0]
        .ash
        .contains(&find_library("Kine Resources Contested")));
}

// Mid-combat active-seat oust (`cut_combat`) must burn combat-scoped cards
// like Trap and release `Release::AfterCombat` held replacements.
#[test]
fn mid_combat_active_seat_oust_burns_trap() {
    let mut e = game(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 6), 6, false);
    e.state.minions[actor.index()].gained_levels.push("pot");
    let blocker = e.add_minion(SeatId(1), plain("Brujah", 1), 1, false);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(actor));
    in_play(&mut e, 0, "Fame", Some(blocker));
    e.state.active = SeatId(1);
    e.state.seats[1].pool = 3;
    hand(&mut e, 0, &["Trap", "Lucky Blow"]);
    e.state.seats[0].library.push(find_library("Blood Doll"));
    e.state.seats[0].library.push(find_library("Blood Doll"));

    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(&mut e, bleed(actor));
    pick_when(&mut e, Choice::DeclareBlock { minion: blocker });
    let trap = play(0, 0, actor);
    offering(&mut e, trap);
    pick(&mut e, trap);
    let blow = play(0, 0, actor);
    pick_when(&mut e, blow);
    // Lucky Blow sends blocker to torpor -> Fame burns 3 -> Seat 1 ousted.
    let req = until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(e.combat().is_none(), "{req:?}");
    assert!(e.action().is_none(), "{req:?}");
    assert_eq!(e.state.active, SeatId(2));
    assert!(
        e.state
            .cards
            .iter()
            .all(|c| !(c.in_play && c.card == find_library("Trap"))),
        "Trap must not remain in play after mid-combat active-seat oust"
    );
    assert!(e.state.seats[0].ash.contains(&find_library("Trap")));
    assert_eq!(
        e.state.seats[0].hand.len(),
        2,
        "Lucky Blow's AfterCombat replacement must draw when combat is cut short"
    );
}

// Off-turn action ousting active seat: Kindred Spirits regaining its last pool
// clears `oust_held`, and non-bleed Enticement passes the turn cleanly.
#[test]
fn off_turn_kindred_spirits_and_enticement_ousting_active_seat() {
    // Kindred Spirits [DEM] at 1 pool bleeding active Seat 1 at 1 pool.
    let mut e = game(3);
    let actor = e.add_minion(SeatId(0), plain("Malkavian", 6), 6, false);
    e.state.minions[actor.index()]
        .gained_levels
        .extend(["dem", "dem"]);
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, true);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(actor));
    e.state.active = SeatId(1);
    e.state.seats[0].pool = 1;
    e.state.seats[1].pool = 1;
    hand(&mut e, 0, &["Kindred Spirits"]);

    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 1,
            actor: Some(actor),
            target: Target::Seat(SeatId(1)),
        },
    );
    let req = until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(!e.state.seats[0].ousted);
    assert!(e.action().is_none(), "{req:?}");
    assert_eq!(e.state.active, SeatId(2));
    assert_eq!(e.state.seats[0].pool, 8);

    // Off-turn non-bleed Enticement ousting active Seat 1.
    let mut e = game(3);
    let actor = e.add_minion(SeatId(0), plain("Brujah", 6), 6, false);
    e.state.minions[actor.index()].gained_levels.push("ser");
    e.add_minion(SeatId(1), plain("Brujah", 1), 4, true);
    e.add_minion(SeatId(2), plain("Brujah", 2), 4, false);
    let cog = in_play(&mut e, 0, "Enkil Cog", Some(actor));
    e.state.seats[0].has_edge = true;
    e.state.active = SeatId(1);
    e.state.seats[1].pool = 2;
    hand(&mut e, 0, &["Enticement"]);

    pick(&mut e, Choice::Pass);
    pick(&mut e, use_at(cog, 0, None, Target::None));
    pick(
        &mut e,
        Choice::Play {
            card: 0,
            mode: 0,
            actor: Some(actor),
            target: Target::Seat(SeatId(1)),
        },
    );
    let req = until(&mut e, SeatId(2), WindowLabel::MinionPhase);
    assert!(e.state.seats[1].ousted);
    assert!(e.action().is_none(), "{req:?}");
    assert_eq!(e.state.active, SeatId(2));
}
