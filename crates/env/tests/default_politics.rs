//! The network seats' default politics (`zvtes_env::politics`): referendum
//! terms by rule, no vote against one's own interest. Random games with the
//! political decks reach the referendums; from their terms on, the caller
//! answers by the rule.

use zvtes::agent::{Agent, RandomLegal};
use zvtes::cards::{RefEffect, Term};
use zvtes::decision::{Choice, WindowLabel};
use zvtes::decks::Deck;
use zvtes::game::{Engine, Step};
use zvtes::ids::{MinionId, SeatId};
use zvtes::library::LIBRARY;
use zvtes::state::CardId;
use zvtes_env::politics::{coalition_mask, coalition_terms_choice, mask, terms_choice};

const POLITICS: &[&str] = &[
    "Parity Shift",
    "Kine Resources Contested",
    "Banishment",
    "Expulsion",
    "Consanguineous Boon",
    "Toreador Justicar",
    "Malkavian Justicar",
    "Archon",
    "Disputed Territory",
    "Revolutionary Council",
];

fn political_decks() -> Vec<Deck> {
    Deck::all()
        .filter(|d| {
            d.library
                .iter()
                .any(|&(c, _)| POLITICS.contains(&LIBRARY[c as usize].name))
        })
        .collect()
}

#[derive(Default)]
struct Seen {
    krc: usize,
    parity: usize,
    removal: usize,
    title: usize,
    boon: usize,
    disputed: usize,
    council: usize,
    votes: usize,
}

/// Vampires of `clan` a Methuselah controls.
fn clan_count(e: &Engine, seat: SeatId, clan: &str) -> usize {
    e.state
        .minions
        .iter()
        .filter(|m| m.present() && m.owner == seat && m.clan() == Some(clan))
        .count()
}

/// Plays `games` random games, answering terms by the rule, and checks
/// the terms when the voting starts and every vote mask.
fn check(seats: usize, games: u64) -> Seen {
    let decks = political_decks();
    let mut seen = Seen::default();
    for g in 0..games {
        let list: Vec<Deck> = (0..seats)
            .map(|s| decks[(g as usize * 3 + s) % decks.len()])
            .collect();
        let mut e = Engine::with_decks(g, &list);
        let mut random = RandomLegal::new(g);
        // The terms in progress: (caller, the seats Parity Shift could take
        // from, the fewest points the caller could give itself).
        let mut terms: Option<(SeatId, Vec<SeatId>, u8)> = None;
        for _ in 0..20_000 {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            // A referendum passing automatically has no polling step (Día
            // de los Muertos): its terms are over with it.
            if e.referendum().is_none() {
                terms = None;
            }
            if req.window == WindowLabel::ReferendumTerms {
                if let Some(i) = terms_choice(&e, &req) {
                    let me = req.seat;
                    let effect = e.referendum().and_then(|r| r.def).map(|d| d.effect);
                    let owner = |m: MinionId| e.state.minions[m.index()].owner;
                    let minions: Vec<MinionId> = req
                        .options
                        .iter()
                        .filter_map(|o| match *o {
                            Choice::ChooseMinion(m) => Some(m),
                            _ => None,
                        })
                        .collect();
                    match (req.options[i], effect) {
                        (Choice::ChooseMinion(m), Some(RefEffect::PutOnChosen { .. })) => {
                            seen.title += 1;
                            if owner(m) != me {
                                assert!(
                                    minions.iter().all(|&x| owner(x) != me),
                                    "game {g}: the title on one's own vampire"
                                );
                            }
                        }
                        (Choice::ChooseClan(c), _) => {
                            seen.boon += 1;
                            let best = req
                                .options
                                .iter()
                                .filter_map(|o| match *o {
                                    Choice::ChooseClan(x) => Some(clan_count(&e, me, x)),
                                    _ => None,
                                })
                                .max()
                                .unwrap_or(0);
                            assert_eq!(clan_count(&e, me, c), best, "game {g}: one's own clan");
                        }
                        _ => {}
                    }
                    let eligible = req
                        .options
                        .iter()
                        .filter_map(|o| match o {
                            Choice::ChooseSeat(s) => Some(*s),
                            _ => None,
                        })
                        .collect::<Vec<_>>();
                    let least = req
                        .options
                        .iter()
                        .filter_map(|o| match *o {
                            Choice::AllocateTo { seat, n } if seat == req.seat => Some(n),
                            _ => None,
                        })
                        .min();
                    let t = terms.get_or_insert((req.seat, vec![], 0));
                    if !eligible.is_empty() {
                        t.1 = eligible;
                    }
                    if let Some(n) = least {
                        t.2 = n;
                    }
                    e.choose(i);
                    continue;
                }
                if let Some(m) = mask(&e, &req) {
                    check_terms_mask(&e, &req, &m, g, &mut seen);
                    let allowed: Vec<usize> = (0..m.len()).filter(|&i| m[i]).collect();
                    let i = allowed[random.decide(&e, &req) % allowed.len()];
                    e.choose(i);
                    continue;
                }
            }
            if req.window == WindowLabel::ReferendumPolling {
                let r = e.referendum().expect("a referendum");
                if let (Some((caller, eligible, least)), Some(def)) = (terms.take(), r.def) {
                    let st = &e.state;
                    let (prey, predator) = (st.prey(caller), st.predator(caller));
                    let given = |s: SeatId| -> u8 {
                        r.terms
                            .alloc
                            .iter()
                            .filter(|(x, _)| *x == s)
                            .map(|(_, n)| n)
                            .sum()
                    };
                    match def.effect {
                        RefEffect::BurnAllocated => {
                            seen.krc += 1;
                            // Two Methuselahs left: the caller must take some.
                            assert_eq!(given(caller), least, "game {g}: the caller burns least");
                            let total: u8 = r.terms.alloc.iter().map(|(_, n)| n).sum();
                            // Among two or more (Kine Resources Contested):
                            // one point left for the predator; among one or
                            // more (Lily Prelude): all to the prey.
                            let spread = def.terms.iter().any(|t| {
                                matches!(t, Term::Allocate { min_seats, .. } if *min_seats >= 2)
                            });
                            if prey != predator {
                                let last = u8::from(spread);
                                assert_eq!(
                                    given(prey),
                                    total - last,
                                    "game {g}: all but the last to the prey"
                                );
                                assert_eq!(
                                    given(predator),
                                    last,
                                    "game {g}: the last to the predator"
                                );
                            }
                        }
                        RefEffect::MoveAllocatedFromChosen => {
                            seen.parity += 1;
                            let chosen = r.terms.chosen.expect("a chosen Methuselah");
                            let first = [prey, predator]
                                .into_iter()
                                .find(|s| eligible.contains(s))
                                .unwrap_or(chosen);
                            assert_eq!(chosen, first, "game {g}: the prey, then the predator");
                            assert_eq!(given(caller), 3, "game {g}: all 3 to the caller");
                        }
                        _ => {}
                    }
                }
                if let Some(mask) = mask(&e, &req) {
                    seen.votes += 1;
                    let me = req.seat;
                    let burned = r.terms.alloc.iter().any(|&(s, n)| s == me && n > 0);
                    let named = r
                        .terms
                        .minions
                        .iter()
                        .any(|&m| e.state.minions[m.index()].owner == me);
                    let effect = r.def.map(|d| d.effect);
                    // Against one's minion banished or expelled, against an
                    // opponent's title (not a hostile attachment).
                    let hostile = e
                        .action()
                        .and_then(|a| a.card.as_ref())
                        .map(|p| p.ash.map_or(p.card, |(_, c)| c))
                        .is_some_and(|c| {
                            matches!(
                                LIBRARY[c as usize].name,
                                "Anathema"
                                    | "Kuta"
                                    | "Persona Non Grata"
                                    | "Warrant"
                                    | "Trumped-Up Charges"
                                    | "Wrath of the Inner Circle"
                            )
                        });
                    let opposed = match effect {
                        Some(RefEffect::Banish | RefEffect::Expel) => named,
                        Some(RefEffect::PutOnChosen { .. }) if hostile => named,
                        Some(RefEffect::PutOnChosen { .. }) => {
                            !named && !r.terms.minions.is_empty()
                        }
                        _ => false,
                    };
                    for (o, &ok) in req.options.iter().zip(&mask) {
                        match *o {
                            Choice::CastVotes { favor, .. } if r.caller == me => {
                                // Caller votes for unless the referendum burns
                                // lethal pool from itself (e.g. 2p KRC at 1
                                // pool, Ancilla Empowerment, Lutz/Treachery).
                                let alloc_burn: i32 = r
                                    .terms
                                    .alloc
                                    .iter()
                                    .filter(|(s, _)| *s == me)
                                    .map(|(_, n)| *n as i32)
                                    .sum();
                                let self_burn = match effect {
                                    Some(
                                        RefEffect::BurnAllocated
                                        | RefEffect::BurnAllocatedChosenDiscardsUpTo(_)
                                        | RefEffect::LockChosenBurnAllocated,
                                    ) => alloc_burn,
                                    Some(RefEffect::BurnPerMinion { of, n, base }) => {
                                        let count = e
                                            .state
                                            .minions_of(me)
                                            .filter(|&m| {
                                                let v = &e.state.minions[m.index()];
                                                match of {
                                                    zvtes::cards::PerMinion::Any => true,
                                                    zvtes::cards::PerMinion::Locked => v.locked,
                                                    zvtes::cards::PerMinion::VampireInTorpor => {
                                                        v.is_vampire() && v.in_torpor
                                                    }
                                                    zvtes::cards::PerMinion::VampireOfClan(c) => {
                                                        v.is_vampire() && v.clan() == Some(c)
                                                    }
                                                }
                                            })
                                            .count()
                                            as i32;
                                        base as i32 + n as i32 * count
                                    }
                                    _ => 0,
                                };
                                let lethal_caller =
                                    self_burn > 0 && self_burn >= e.state.seats[me.index()].pool;
                                assert_eq!(
                                    ok,
                                    favor ^ lethal_caller,
                                    "game {g}: the caller votes for unless lethal self-oust"
                                );
                            }
                            Choice::CastVotes { favor: true, .. }
                                if burned && def_burns(r.def.map(|d| d.effect)) =>
                            {
                                assert!(!ok, "game {g}: no vote for one's own burn")
                            }
                            Choice::CastVotes { favor: true, .. } if opposed => {
                                assert!(!ok, "game {g}: no vote for what hurts one")
                            }
                            Choice::Pass => {
                                let free = req.options.iter().zip(&mask).any(|(o, &m)| {
                                    m && matches!(
                                        o,
                                        Choice::CastVotes { .. } | Choice::CastGrantedVotes { .. }
                                    ) || (m
                                        && r.pressure.is_none()
                                        && matches!(o, Choice::CastCardVote { .. }))
                                });
                                let prior: Vec<bool> = r
                                    .records
                                    .iter()
                                    .filter(|rec| {
                                        !rec.canceled && rec.by_methuselah() && rec.seat == me
                                    })
                                    .map(|rec| rec.favor)
                                    .collect();
                                if ok && free {
                                    let committed_only =
                                        !prior.is_empty() && prior.iter().all(|&f| f == prior[0]);
                                    let (yes, no) = r.tally(&e.state);
                                    let kept_all_favor = req.options.iter().zip(&mask).all(
                                        |(vo, &kept)| match *vo {
                                            Choice::CastVotes { favor, .. }
                                            | Choice::CastCardVote { favor }
                                            | Choice::CastGrantedVotes { favor }
                                            | Choice::CastEdge { favor }
                                            | Choice::BurnForVote { favor, .. } => !kept || favor,
                                            _ => true,
                                        },
                                    );
                                    let non_caller_passing =
                                        me != r.caller && yes > no && kept_all_favor;
                                    assert!(
                                        r.auto_pass
                                            || r.forced_fail
                                            || committed_only
                                            || non_caller_passing,
                                        "game {g}: free votes are cast unless fixed, committed-only, or non-caller already-passing"
                                    );
                                    if committed_only
                                        && !non_caller_passing
                                        && !r.auto_pass
                                        && !r.forced_fail
                                    {
                                        for (vo, &kept) in req.options.iter().zip(&mask) {
                                            if let Choice::CastVotes { favor, .. }
                                            | Choice::CastCardVote { favor }
                                            | Choice::CastGrantedVotes { favor }
                                            | Choice::CastEdge { favor }
                                            | Choice::BurnForVote { favor, .. } = *vo
                                            {
                                                assert_eq!(
                                                    kept,
                                                    favor == prior[0],
                                                    "game {g}: committed fallback polarity"
                                                );
                                            }
                                        }
                                    }
                                } else {
                                    assert_eq!(ok, !free, "game {g}: free votes are cast");
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
            let i = random.decide(&e, &req);
            e.choose(i);
        }
    }
    seen
}

/// The bounds a network caller keeps where the rule leaves it the terms.
fn check_terms_mask(
    e: &Engine,
    req: &zvtes::decision::DecisionRequest,
    m: &[bool],
    g: u64,
    seen: &mut Seen,
) {
    let (st, me) = (&e.state, req.seat);
    let r = e.referendum().expect("a referendum");
    let effect = r.def.expect("a political referendum").effect;
    let owner = |x: MinionId| st.minions[x.index()].owner;
    let neighbour = |s: SeatId| s != me && (s == st.prey(me) || s == st.predator(me));
    let least = req
        .options
        .iter()
        .filter_map(|o| match *o {
            Choice::AllocateTo { n, .. } | Choice::AllocateToCard { n, .. } => Some(n),
            _ => None,
        })
        .min()
        .unwrap_or(0);
    let near = req
        .options
        .iter()
        .any(|o| matches!(*o, Choice::ChooseMinion(x) if neighbour(owner(x))));
    for (o, &ok) in req.options.iter().zip(m) {
        match (effect, *o) {
            (RefEffect::Banish | RefEffect::Expel, Choice::ChooseMinion(x)) => {
                seen.removal += 1;
                let s = owner(x);
                assert_eq!(
                    ok,
                    s != me && (neighbour(s) || !near),
                    "game {g}: a neighbour's minion"
                );
            }
            (RefEffect::ChosenTakesChosenCard, Choice::ChooseCard(c)) => {
                seen.disputed += 1;
                assert_eq!(
                    ok,
                    st.card_controller(CardId(c)) != me,
                    "game {g}: another's location"
                );
            }
            (RefEffect::LockChosenBurnAllocated, Choice::AllocateTo { seat, n }) => {
                seen.council += 1;
                if seat != st.prey(me) {
                    assert_eq!(ok, n == least, "game {g}: points on the prey only");
                }
            }
            (RefEffect::LockChosenBurnAllocated, Choice::AllocateToCard { card, n }) => {
                seen.council += 1;
                if st.card_controller(CardId(card)) == me || n > 1 {
                    assert_eq!(ok, n == least, "game {g}: one point on another's location");
                }
            }
            _ => {}
        }
    }
}

fn def_burns(effect: Option<RefEffect>) -> bool {
    effect == Some(RefEffect::BurnAllocated)
}

#[test]
fn referendums_by_rule_in_random_games() {
    let mut all = Seen::default();
    for seats in [4, 5] {
        let seen = check(seats, 200);
        assert!(seen.krc > 0, "{seats} seats: no Kine Resources Contested");
        assert!(seen.parity > 0, "{seats} seats: no Parity Shift");
        assert!(seen.votes > 0, "{seats} seats: no steered vote");
        all.removal += seen.removal;
        all.title += seen.title;
        all.boon += seen.boon;
        all.disputed += seen.disputed;
        all.council += seen.council;
    }
    assert!(all.removal > 0, "no banishment or expulsion");
    assert!(all.title > 0, "no title");
    assert!(all.boon > 0, "no Consanguineous Boon");
}

#[test]
fn b4_polices_kingmaking_oust_and_offers_pareto_packages() {
    use zvtes::state::{find_card, find_library};
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    let _spare = e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let _p1 = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    let _p3 = e.add_minion(SeatId(3), find_card("Malachi"), 4, false);
    // Seat 0 has 1 VP; ousting prey (seat 1, pool 3) reaches 2 VPs.
    e.state.seats[0].half_vps = 2;
    e.state.seats[1].pool = 3;
    let krc = find_library("Kine Resources Contested");
    e.state.seats[0].hand.push(krc);
    e.state.seats[0].library.extend([krc; 7]);

    let mut saw_pareto = false;
    let mut saw_policed = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if let Some(i) = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::Play { actor: Some(m), .. } if *m == caller))
            {
                e.choose(i);
                continue;
            }
            break;
        }
        if req.window == WindowLabel::ReferendumTerms && req.seat == SeatId(0) {
            assert!(
                coalition_terms_choice(&e, &req).is_none(),
                "KRC allocation is left to policy under coalition politics"
            );
            let m = coalition_mask(&e, &req).expect("Pareto mask on KRC");
            let allowed: Vec<Choice> = req
                .options
                .iter()
                .zip(&m)
                .filter_map(|(&c, &ok)| ok.then_some(c))
                .collect();
            if allowed
                .iter()
                .any(|c| matches!(c, Choice::AllocateTo { seat, .. } if *seat == SeatId(1)))
            {
                saw_pareto = true;
                // KRC caps one seat at 3 (min_seats: 2): allows 0, 2, or 3.
                assert!(allowed.len() <= 3, "Pareto options on prey: {allowed:?}");
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        *c == Choice::AllocateTo {
                            seat: SeatId(1),
                            n: 3,
                        }
                    })
                    .unwrap();
                e.choose(pick);
                continue;
            }
            // Give 0 to self, 1 to predator so KRC burns 3 on prey (oust!).
            let pick = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::AllocateTo { seat, n } if (*seat == SeatId(3) && *n == 1) || (*seat != SeatId(3) && *n == 0)))
                .unwrap_or_else(|| m.iter().position(|&ok| ok).unwrap());
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(2) {
            // Table-aware `mask` supports Seat 0's KRC (hurts Seat 2's prey
            // Seat 3 and predator Seat 1); `coalition_mask` overrides it to
            // police Seat 0's 2-VP kingmaking oust.
            let plain = mask(&e, &req).expect("table-aware mask supports prey/pred harm");
            for (o, &ok) in req.options.iter().zip(&plain) {
                if let Choice::CastVotes { minion, favor } = *o {
                    if minion == s2 {
                        assert_eq!(ok, favor, "non-policing mask supports prey/pred harm");
                    }
                }
            }
            let m = coalition_mask(&e, &req).expect("cross-table seat polices kingmaking oust");
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::CastVotes { minion, favor } = *o {
                    if minion == s2 {
                        assert_eq!(
                            ok, !favor,
                            "cross-table seat must vote against kingmaking oust"
                        );
                        saw_policed = true;
                    }
                }
            }
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| matches!(c, Choice::Pass))
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(saw_pareto, "tested coalition Pareto terms mask");
    assert!(saw_policed, "tested cross-table VP-leader policing");
}

#[test]
fn business_pressure_respects_margin_budget_and_pool_floor() {
    use zvtes::state::{find_card, find_library};

    // Reach Business Pressure's PoolForVotesRound after Seat 0 calls
    // `vote_card` with Modius (Prince, [PRE], 2 votes).
    let setup = |vote_card: &str,
                 seat1_vamp: (&str, u8),
                 seat1_pool: i32,
                 cast_before_pressure: bool|
     -> (Engine, zvtes::decision::DecisionRequest) {
        let mut e = Engine::bare(4);
        let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false);
        let _spare = e.add_minion(SeatId(0), find_card("Aunt Linda"), 4, false);
        e.add_minion(SeatId(1), find_card(seat1_vamp.0), seat1_vamp.1, false);
        e.add_minion(SeatId(2), find_card("Ayse Dhanial"), 4, false);
        e.add_minion(SeatId(3), find_card("Madison"), 6, false);
        e.state.seats[1].pool = seat1_pool;
        let vote = find_library(vote_card);
        let bp = find_library("Business Pressure");
        e.state.seats[0].hand.extend([vote, bp]);
        e.state.seats[0].library.extend([vote; 7]);
        let mut played_bp = false;
        loop {
            let req = match e.run() {
                Step::Over(_) => panic!("game ended before Business Pressure"),
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::Play { card, actor: Some(m), .. }
                            if *m == modius && e.playable_card(SeatId(0), *card) == vote)
                    })
                    .expect("political action offered");
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumTerms {
                let pick = terms_choice(&e, &req).unwrap_or(0);
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if e.referendum().is_some_and(|r| r.pressure.is_some()) {
                    return (e, req);
                }
                if req.seat == SeatId(0) && !played_bp {
                    if cast_before_pressure {
                        if let Some(v) = req
                            .options
                            .iter()
                            .position(|c| matches!(c, Choice::CastVotes { favor: true, .. }))
                        {
                            e.choose(v);
                            continue;
                        }
                    }
                    if let Some(p) = req.options.iter().position(|c| {
                        matches!(c, Choice::Play { card, mode: 1, .. }
                            if e.playable_card(SeatId(0), *card) == bp)
                    }) {
                        played_bp = true;
                        e.choose(p);
                        continue;
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
    };

    // 1. Political Stranglehold already passing (2-0, no opponent votes):
    // caller (Seat 0), positive-stake Seat 1, and neutral Seats 2/3 all pass.
    let (mut e, mut req) = setup("Political Stranglehold", ("Alonso Petrodon", 10), 15, true);
    for expected_seat in [SeatId(0), SeatId(1), SeatId(2), SeatId(3)] {
        assert_eq!(req.seat, expected_seat);
        let pass_only = vec![true, false, false];
        assert_eq!(
            mask(&e, &req),
            Some(pass_only.clone()),
            "seat {expected_seat:?} must pass on already-passing Political Stranglehold"
        );
        assert_eq!(coalition_mask(&e, &req), Some(pass_only.clone()));
        let mut view = e.clone();
        view.state = e.state.legal_view(req.seat);
        assert_eq!(
            mask(&view, &req),
            Some(pass_only),
            "pressure mask must read only public state"
        );
        e.choose(0);
        match e.run() {
            Step::Decision(r) => req = r,
            Step::Over(_) => panic!("game ended early"),
        }
    }
    assert!(
        e.referendum().is_none_or(|r| r.pressure.is_none()),
        "Business Pressure ends after all 4 seats pass"
    );

    // 2. KRC (3 on prey Seat 1 with uncast Alonso 3 votes): Seat 0 casts Modius
    // (2) + plays Business Pressure before Seat 1 casts -> Seat 0 is behind
    // (2+1 card vote = 3 <= 3) so may burn 1 pool (rate 3 -> 5+1=6 > 3); once
    // ahead, Seat 0 passes; Seat 1 (budget 2 on 3-pool KRC) may burn, and both
    // stop cleanly within budget instead of looping.
    let (mut e, mut req) = setup(
        "Kine Resources Contested",
        ("Alonso Petrodon", 10),
        15,
        true,
    );
    assert_eq!(req.seat, SeatId(0));
    assert_eq!(
        mask(&e, &req),
        Some(vec![true, true, false]),
        "caller behind projected uncast votes may burn for"
    );
    // Seat 0 burns 1 pool (+3 votes -> 5 for + 1 card vote vs 3 uncast).
    e.choose(1);
    let mut burns = [0u32; 4];
    burns[0] = 1;
    loop {
        match e.run() {
            Step::Decision(r) => req = r,
            Step::Over(_) => panic!("game ended during KRC pressure"),
        }
        if e.referendum().is_none_or(|r| r.pressure.is_none()) {
            break;
        }
        let m = mask(&e, &req).expect("pressure always masked");
        assert!(m[0], "Pass is always allowed in Business Pressure");
        // Pick the non-Pass option whenever allowed to stress-test termination.
        let pick = m
            .iter()
            .enumerate()
            .skip(1)
            .find_map(|(i, &ok)| ok.then_some(i))
            .unwrap_or(0);
        if pick != 0 {
            burns[req.seat.index()] += 1;
        }
        e.choose(pick);
    }
    assert!(
        burns[0] <= 2 && burns[1] <= 2 && burns[2] == 0 && burns[3] == 0,
        "bidding war must respect pool-value budget: {burns:?}"
    );
    assert!(
        e.state.seats.iter().all(|s| !s.ousted),
        "no seat self-ousts"
    );

    // 3. Lethal KRC defense (Seat 1 pool 3, KRC burns 3) vs self-oust guard at
    // pool 1: Seat 1 can burn down to 1 pool, then must pass at pool 1.
    let (mut e, req) = setup("Kine Resources Contested", ("Aunt Linda", 4), 3, true);
    // Seat 0 leads 3-0 (2 cast + 1 card vote) and passes.
    assert_eq!(req.seat, SeatId(0));
    assert_eq!(mask(&e, &req), Some(vec![true, false, false]));
    e.choose(0);
    let Step::Decision(req) = e.run() else {
        panic!("expected Seat 1 decision");
    };
    assert_eq!(req.seat, SeatId(1));
    // Seat 1 needs 3 votes (2 pools) from 3 pool -> 1 pool left -> allowed.
    assert_eq!(
        mask(&e, &req),
        Some(vec![true, false, true]),
        "lethal KRC defense allows burning down to 1 pool"
    );
    e.choose(2);
    let mut saw_second_burn = false;
    for _ in 0..4 {
        let Step::Decision(r) = e.run() else {
            panic!("expected decision");
        };
        if r.seat == SeatId(1) {
            assert_eq!(mask(&e, &r), Some(vec![true, false, true]));
            e.choose(2);
            saw_second_burn = true;
            break;
        }
        e.choose(0);
    }
    assert!(saw_second_burn, "Seat 1 reached second burn down to 1 pool");
    // At 1 pool, burning self-ousts with 0 votes (LSJ 20081105): must pass.
    loop {
        let Step::Decision(r) = e.run() else {
            panic!("expected decision");
        };
        if r.seat == SeatId(0) {
            e.choose(1);
            continue;
        }
        if r.seat == SeatId(1) {
            assert_eq!(e.state.seats[1].pool, 1);
            assert_eq!(
                mask(&e, &r),
                Some(vec![true, false, false]),
                "pool 1 must always pass and never self-oust"
            );
            break;
        }
        e.choose(0);
    }

    // 4. Unaffordable deficit: Seat 1 has 2 pool facing 6-0 (needs 3 pools > 1
    // affordable) -> passes immediately.
    let (mut e, _) = setup("Kine Resources Contested", ("Aunt Linda", 4), 2, true);
    e.choose(1);
    let Step::Decision(r) = e.run() else {
        panic!("expected Seat 1");
    };
    assert_eq!(r.seat, SeatId(1));
    assert_eq!(
        mask(&e, &r),
        Some(vec![true, false, false]),
        "unaffordable deficit must pass instead of burning pool pointlessly"
    );

    // 5. Allied uncast free votes: Seat 0 plays Business Pressure before
    // casting Modius (2+1 uncast) on Political Stranglehold; untitled cap-8
    // Seat 1 (0 own votes, +3 stake) sees ally_free > 0 and passes.
    let (mut e, req) = setup("Political Stranglehold", ("Abaddon", 8), 15, false);
    assert_eq!(req.seat, SeatId(0));
    assert_eq!(mask(&e, &req), Some(vec![true, false, false]));
    e.choose(0);
    let Step::Decision(r) = e.run() else {
        panic!("expected Seat 1");
    };
    assert_eq!(r.seat, SeatId(1));
    assert_eq!(
        mask(&e, &r),
        Some(vec![true, false, false]),
        "0-vote ally must pass when caller's uncast free votes decide the vote"
    );
}

#[test]
fn b41_polices_2vp_leader_krc_and_overrides_small_kingmaking_bribes() {
    use zvtes::state::{find_card, find_library};
    // 1. 2-VP leader (Seat 0) calls KRC burning prey (Seat 1, pool 10)
    //    with stake(caller) == 0; Seat 2 (Anneke, 3 votes) must police.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Malachi"), 4, false);
    e.state.seats[0].half_vps = 4; // 2-VP leader
    e.state.seats[1].pool = 10;
    let krc = find_library("Kine Resources Contested");
    e.state.seats[0].hand.push(krc);
    e.state.seats[0].library.extend([krc; 7]);
    let mut policed_leader = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if let Some(i) = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::Play { actor: Some(m), .. } if *m == caller))
            {
                e.choose(i);
                continue;
            }
            break;
        }
        if req.window == WindowLabel::ReferendumTerms && req.seat == SeatId(0) {
            // Splash check: Seat 2 (3 votes) is disallowed 1-point splash.
            if req
                .options
                .iter()
                .any(|c| matches!(c, Choice::AllocateTo { seat, n: 1 } if *seat == SeatId(2)))
            {
                let m = coalition_mask(&e, &req).expect("coalition mask");
                let splash_idx = req
                    .options
                    .iter()
                    .position(|c| {
                        *c == Choice::AllocateTo {
                            seat: SeatId(2),
                            n: 1,
                        }
                    })
                    .unwrap();
                assert!(
                    !m[splash_idx],
                    "must not splash 1 point onto voting cross-table seat"
                );
            }
            let pick = terms_choice(&e, &req).unwrap_or(0);
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(2) {
            let m = coalition_mask(&e, &req).expect("2-VP leader KRC must be policed");
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::CastVotes { minion, favor } = *o {
                    if minion == s2 {
                        assert_eq!(ok, !favor, "cross-table seat must oppose 2-VP leader KRC");
                        policed_leader = true;
                    }
                }
            }
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| matches!(c, Choice::Pass))
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(policed_leader, "verified 2-VP leader KRC policing");

    // 2. Contested Parity Shift surfaces 2-1 bribe onto voting Seat 2,
    //    and on a kingmaking oust (Seat 1 pool 3, Seat 0 has 1 VP),
    //    Seat 2's policing overrides the +1 pool bribe.
    let mut e = Engine::bare(4);
    let modius = e.add_minion(SeatId(0), find_card("Modius"), 8, false); // 2 votes
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false); // 3 votes (contested!)
    e.add_minion(SeatId(3), find_card("Malachi"), 4, false);
    e.state.seats[0].half_vps = 2; // 1 VP -> ousting Seat 1 gives 2 VPs (kingmaking)
    e.state.seats[0].pool = 2;
    e.state.seats[1].pool = 3; // more pool than caller -> eligible for Parity Shift
    let ps = find_library("Parity Shift");
    e.state.seats[0].hand.push(ps);
    e.state.seats[0].library.extend([ps; 7]);
    let mut saw_bribe_option = false;
    let mut saw_bribe_overridden = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if let Some(i) = req
                .options
                .iter()
                .position(|c| matches!(c, Choice::Play { actor: Some(m), .. } if *m == modius))
            {
                e.choose(i);
                continue;
            }
            break;
        }
        if req.window == WindowLabel::ReferendumTerms && req.seat == SeatId(0) {
            assert!(
                coalition_terms_choice(&e, &req).is_none(),
                "contested Parity Shift leaves target and 2-1 bribe allocation to policy"
            );
            let m = coalition_mask(&e, &req).expect("coalition mask on Parity Shift");
            if let Some(i) = req
                .options
                .iter()
                .position(|c| *c == Choice::ChooseSeat(SeatId(1)))
            {
                assert!(m[i]);
                e.choose(i);
                continue;
            }
            if let Some(i) = req.options.iter().position(|c| {
                *c == Choice::AllocateTo {
                    seat: SeatId(0),
                    n: 2,
                }
            }) {
                assert!(m[i], "2-1 bribe allows caller taking 2");
                e.choose(i);
                continue;
            }
            if let Some(i) = req.options.iter().position(|c| {
                *c == Choice::AllocateTo {
                    seat: SeatId(2),
                    n: 1,
                }
            }) {
                assert!(m[i], "2-1 bribe allows 1 pool to voting ally Seat 2");
                saw_bribe_option = true;
                e.choose(i);
                continue;
            }
            let first = m.iter().position(|&ok| ok).unwrap_or(0);
            e.choose(first);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(2) {
            let m = coalition_mask(&e, &req).expect("kingmaking oust overrides +1 bribe");
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::CastVotes { minion, favor } = *o {
                    if minion == s2 {
                        assert_eq!(
                            ok, !favor,
                            "Seat 2 must oppose kingmaking oust despite +1 bribe"
                        );
                        saw_bribe_overridden = true;
                    }
                }
            }
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| matches!(c, Choice::Pass))
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(saw_bribe_option, "verified 2-1 Parity Shift bribe option");
    assert!(
        saw_bribe_overridden,
        "verified policing overrides small kingmaking bribe"
    );
}

fn assert_cast_side(
    e: &Engine,
    req: &zvtes::decision::DecisionRequest,
    m: Option<Vec<bool>>,
    minion: MinionId,
    expected: Option<bool>,
    label: &str,
) {
    // Also check legal_view parity (politics must read public state only).
    let mut view = e.clone();
    view.state = e.state.legal_view(req.seat);
    assert_eq!(
        mask(&view, req),
        mask(e, req),
        "{label}: mask must read only public state"
    );
    assert_eq!(
        coalition_mask(&view, req),
        coalition_mask(e, req),
        "{label}: coalition_mask must read only public state"
    );
    match expected {
        None => assert!(m.is_none(), "{label}: expected None, got {m:?}"),
        Some(want_favor) => {
            let m = m.unwrap_or_else(|| panic!("{label}: expected Some({want_favor})"));
            let mut found = false;
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::CastVotes { minion: id, favor } = *o {
                    if id == minion {
                        assert_eq!(ok, favor == want_favor, "{label}: cast side mismatch");
                        found = true;
                    }
                }
            }
            assert!(found, "{label}: expected CastVotes option for {minion:?}");
        }
    }
}

/// Runs a 4-seat political action played by `actor` on Seat 0 to the polling
/// window, using `pick_term` for terms, and returns `(Engine, DecisionRequest)`
/// for each polled seat visited until polling ends.
fn poll_referendum(
    mut e: Engine,
    actor: MinionId,
    card_name: &str,
    mut pick_term: impl FnMut(&Engine, &zvtes::decision::DecisionRequest) -> usize,
    mut on_poll: impl FnMut(&Engine, &zvtes::decision::DecisionRequest),
) {
    use zvtes::state::find_library;
    let card = find_library(card_name);
    e.state.seats[0].hand.push(card);
    e.state.seats[0].library.extend([card; 7]);
    let mut started = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if started {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                        if *m == actor && e.playable_card(SeatId(0), *p) == card)
                })
                .unwrap_or_else(|| panic!("expected {card_name} play option"));
            started = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumTerms {
            let i = pick_term(&e, &req);
            e.choose(i);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling {
            on_poll(&e, &req);
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
}

#[test]
fn table_aware_prey_bloat_and_cross_table_prey_harm() {
    use zvtes::state::find_card;

    // 1. Consanguineous Boon (Malkavian): Seat 2 gains +1 while prey Seat 3
    //    gains +3 -> 4*1 - 3*3 = -5 <= -3 -> Seat 2 opposes prey bloat.
    let run_boon =
        |seat2_vamps: &[&str], seat3_vamps: &[&str], expect_s2: Option<bool>, label: &str| {
            let mut e = Engine::bare(4);
            let caller = e.add_minion(SeatId(0), find_card("Maris Streck"), 9, false);
            e.add_minion(SeatId(0), find_card("Madison"), 6, false);
            e.add_minion(SeatId(1), find_card("Anneke"), 10, false);
            let s2 = e.add_minion(SeatId(2), find_card("Alonso Petrodon"), 10, false);
            for &v in seat2_vamps {
                e.add_minion(SeatId(2), find_card(v), 4, false);
            }
            for &v in seat3_vamps {
                e.add_minion(SeatId(3), find_card(v), 4, false);
            }
            let mut saw_s2 = false;
            poll_referendum(
                e,
                caller,
                "Consanguineous Boon",
                |_, req| {
                    req.options
                        .iter()
                        .position(|c| matches!(c, Choice::ChooseClan("Malkavian")))
                        .expect("Malkavian clan option")
                },
                |e, req| {
                    if req.seat == SeatId(2) && !saw_s2 {
                        saw_s2 = true;
                        assert_cast_side(e, req, mask(e, req), s2, expect_s2, label);
                        assert_cast_side(e, req, coalition_mask(e, req), s2, expect_s2, label);
                    }
                },
            );
            assert!(saw_s2, "{label}: Seat 2 polled");
        };
    run_boon(
        &["Ashley"],
        &["Colette", "Evan Klein", "Andi Liu"],
        Some(false),
        "boon +1 self vs +3 prey opposes prey bloat",
    );
    run_boon(
        &["Ashley"],
        &["Colette", "Evan Klein"],
        None,
        "boon +1 self vs +2 prey stays open",
    );
    run_boon(
        &["Ashley", "Abraham Mellon"],
        &["Colette", "Evan Klein"],
        None,
        "boon symmetric +2 self vs +2 prey stays open",
    );
    run_boon(
        &["Ashley", "Abraham Mellon", "Alexander Silverson"],
        &["Colette"],
        Some(true),
        "boon +3 self vs +1 prey supports",
    );

    // 2. Cross-table Banishment on Seat 3's vampire (Seat 2's prey): Seat 2
    //    (0 own stake, prey_st = -1) supports; Seat 1 (neither neighbor) stays
    //    open (`None`).
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    let s3_victim = e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    let mut seen = [false; 4];
    poll_referendum(
        e,
        caller,
        "Banishment",
        |_, req| {
            req.options
                .iter()
                .position(|c| *c == Choice::ChooseMinion(s3_victim))
                .expect("Seat 3 minion target")
        },
        |e, req| {
            let idx = req.seat.index();
            if seen[idx] {
                return;
            }
            seen[idx] = true;
            match req.seat {
                SeatId(0) => assert_cast_side(e, req, mask(e, req), caller, Some(true), "caller"),
                SeatId(1) => assert_cast_side(e, req, mask(e, req), s1, None, "bystander"),
                SeatId(2) => {
                    assert_cast_side(e, req, mask(e, req), s2, Some(true), "prey harm support");
                    assert_cast_side(
                        e,
                        req,
                        coalition_mask(e, req),
                        s2,
                        Some(true),
                        "prey harm support (coalition, 0 VP caller)",
                    );
                }
                SeatId(3) => {
                    assert_cast_side(e, req, mask(e, req), s3_victim, Some(false), "target")
                }
                _ => {}
            }
        },
    );
    assert!(
        seen[0] && seen[1] && seen[2] && seen[3],
        "all 4 seats polled"
    );
}

#[test]
fn blood_hunt_referendum_opposes_own_diablerist_and_supports_neighbors() {
    use zvtes::decision::ActionKind;
    use zvtes::state::find_card;

    let mut e = Engine::bare(4);
    let diablerist = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let victim = e.add_minion(SeatId(1), find_card("Alexa Draper"), 0, true);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    let s3 = e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    let mut started = false;
    let mut seen = [false; 4];
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if started {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    *c == Choice::TakeAction {
                        minion: diablerist,
                        action: ActionKind::Diablerie,
                        target: Some(victim),
                    }
                })
                .expect("diablerie action offered");
            started = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::BloodHuntPolling {
            let idx = req.seat.index();
            if !seen[idx] {
                seen[idx] = true;
                // Seat 0 is r.caller AND the diablerist's owner: must OPPOSE.
                // Seat 3 (diablerist is prey) & Seat 1 (diablerist is pred):
                // both SUPPORT. Seat 2 (cross-table): stays None.
                match req.seat {
                    SeatId(0) => {
                        assert_cast_side(
                            &e,
                            &req,
                            mask(&e, &req),
                            diablerist,
                            Some(false),
                            "blood hunt owner opposes despite r.caller",
                        );
                        assert_cast_side(
                            &e,
                            &req,
                            coalition_mask(&e, &req),
                            diablerist,
                            Some(false),
                            "blood hunt owner opposes (coalition)",
                        );
                    }
                    SeatId(1) => assert_cast_side(
                        &e,
                        &req,
                        mask(&e, &req),
                        s1,
                        Some(true),
                        "blood hunt predator-of-s1 supports",
                    ),
                    SeatId(2) => assert_cast_side(
                        &e,
                        &req,
                        mask(&e, &req),
                        s2,
                        None,
                        "blood hunt cross-table seat stays open",
                    ),
                    SeatId(3) => assert_cast_side(
                        &e,
                        &req,
                        mask(&e, &req),
                        s3,
                        Some(true),
                        "blood hunt prey-of-s3 supports",
                    ),
                    _ => {}
                }
            }
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(
        seen[0] && seen[1] && seen[2] && seen[3],
        "all 4 seats polled in BloodHuntPolling: {seen:?}"
    );
}

#[test]
fn audited_ref_effects_and_legal_view_parity() {
    use zvtes::state::find_card;

    // 1. Ancilla Empowerment (BurnPerMinion):
    //    - Seat 2 has 1 minion (stake -1), prey Seat 3 has 3 minions (stake -3)
    //      -> prey_st < my < 0 -> stays open (None, never forced favor=true).
    //    - Seat 1 has 2 minions (stake -2), prey Seat 2 has 1 minion (stake -1)
    //      -> my <= prey_st < 0 -> opposes (Some(false)).
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.add_minion(SeatId(3), find_card("Colette"), 4, false);
    e.add_minion(SeatId(3), find_card("Ashley"), 4, false);
    let mut saw = [false; 4];
    poll_referendum(
        e,
        caller,
        "Ancilla Empowerment",
        |_, _| 0,
        |e, req| {
            let idx = req.seat.index();
            if saw[idx] {
                return;
            }
            saw[idx] = true;
            match req.seat {
                SeatId(1) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(false),
                    "Ancilla Empowerment: my -2 vs prey -1 opposes",
                ),
                SeatId(2) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s2,
                    None,
                    "Ancilla Empowerment: my -1 vs prey -3 stays open",
                ),
                _ => {}
            }
        },
    );
    assert!(saw[1] && saw[2], "Ancilla Empowerment polled seats 1 & 2");

    // 2. Praxis Seizure: Athens (PutOnCaller title): caller supports; every
    //    opponent opposes via is_opponent_title.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Donny Kowalczyk"), 4, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    let mut saw_title = [false; 3];
    poll_referendum(
        e,
        caller,
        "Praxis Seizure: Athens",
        |_, _| 0,
        |e, req| match req.seat {
            SeatId(1) if !saw_title[1] => {
                saw_title[1] = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(false),
                    "Praxis Seizure opponent opposes",
                );
            }
            SeatId(2) if !saw_title[2] => {
                saw_title[2] = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s2,
                    Some(false),
                    "Praxis Seizure cross-table opponent opposes",
                );
            }
            _ => {}
        },
    );
    assert!(
        saw_title[1] && saw_title[2],
        "Praxis Seizure polled opponents"
    );

    // 3. Anarch Salon (AnarchSalon): Seat 2 without an Anarch whose prey
    //    Seat 3 controls an Anarch opposes (+1 prey bloat, 0 self).
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Atiena"), 6, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Brandon Grime"), 5, false);
    let mut saw_anarch = false;
    poll_referendum(
        e,
        caller,
        "Anarch Salon",
        |_, _| 0,
        |e, req| {
            if req.seat == SeatId(2) && !saw_anarch {
                saw_anarch = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s2,
                    Some(false),
                    "Anarch Salon: non-Anarch opposes prey's +1 bloat",
                );
            }
        },
    );
    assert!(saw_anarch, "Anarch Salon polled Seat 2");

    // 4. Anathema (hostile PutOnChosen { loses_title: false }): caller's
    //    terms_choice does not pick its own vampire, mask excludes caller's
    //    vampires, target Seat 3 opposes, and target's predator Seat 2
    //    supports (while cross-table Seat 1 stays None).
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    let s2 = e.add_minion(SeatId(2), find_card("Stanislava"), 11, false);
    let s3_target = e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    let mut checked_terms = false;
    let mut saw_anathema = [false; 4];
    poll_referendum(
        e,
        caller,
        "Anathema",
        |e, req| {
            checked_terms = true;
            assert!(
                terms_choice(e, req).is_none(),
                "hostile PutOnChosen must not auto-pick caller's own vampire"
            );
            let m = mask(e, req).expect("hostile PutOnChosen terms mask");
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::ChooseMinion(id) = *o {
                    if e.state.minions[id.index()].owner == SeatId(0) {
                        assert!(!ok, "Anathema terms mask must exclude caller's own minion");
                    }
                }
            }
            req.options
                .iter()
                .position(|c| *c == Choice::ChooseMinion(s3_target))
                .expect("Seat 3 target offered")
        },
        |e, req| {
            let idx = req.seat.index();
            if saw_anathema[idx] {
                return;
            }
            saw_anathema[idx] = true;
            match req.seat {
                SeatId(1) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    None,
                    "Anathema cross-table seat stays open",
                ),
                SeatId(2) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s2,
                    Some(true),
                    "Anathema target's predator supports",
                ),
                SeatId(3) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s3_target,
                    Some(false),
                    "Anathema target opposes",
                ),
                _ => {}
            }
        },
    );
    assert!(checked_terms && saw_anathema[1] && saw_anathema[2] && saw_anathema[3]);

    // 5. Cold War (ChosenBurnsPoolCardBurned) targeting a location in
    //    r.terms.cards: location controller Seat 3 opposes, predator Seat 2
    //    supports, and Seat 3 at 1 pool is not miscounted as a kingmaking oust.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Hartmut Stover"), 10, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    let s3 = e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.state.seats[0].half_vps = 2;
    e.state.seats[3].pool = 1;
    let loc_id = e.state.cards.len() as u32;
    e.state.cards.push(zvtes::state::CardInPlay::entering(
        zvtes::state::find_library("Barrens, The"),
        zvtes::copies::CopyId::NONE,
        SeatId(3),
        None,
        0,
    ));
    let mut saw_cw = [false; 4];
    poll_referendum(
        e,
        caller,
        "Cold War",
        |_, req| {
            req.options
                .iter()
                .position(|c| *c == Choice::ChooseCard(loc_id))
                .expect("Seat 3 location offered for Cold War")
        },
        |e, req| {
            let idx = req.seat.index();
            if saw_cw[idx] {
                return;
            }
            saw_cw[idx] = true;
            match req.seat {
                SeatId(2) => {
                    assert_cast_side(
                        e,
                        req,
                        mask(e, req),
                        s2,
                        Some(true),
                        "Cold War location burn on prey supported",
                    );
                    assert_cast_side(
                        e,
                        req,
                        coalition_mask(e, req),
                        s2,
                        Some(true),
                        "Cold War location burn does not trigger kingmaking_oust",
                    );
                }
                SeatId(3) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s3,
                    Some(false),
                    "Cold War location controller opposes",
                ),
                _ => {}
            }
        },
    );
    assert!(saw_cw[2] && saw_cw[3], "Cold War polled seats 2 & 3");
}

#[test]
fn unmasked_referendum_locks_committed_seat_polarity_while_keeping_pass() {
    use zvtes::state::{find_card, find_library};

    let banishment = find_library("Banishment");
    let protected_district = find_library("Protected District");
    for first_favor in [true, false] {
        let mut e = Engine::bare(4);
        let caller = e.add_minion(SeatId(0), find_card("Arika"), 10, false);
        let v1 = e.add_minion(SeatId(1), find_card("Anneke"), 10, false);
        let v2 = e.add_minion(SeatId(1), find_card("Chrysanthemum"), 5, false);
        let s3_target = e.add_minion(SeatId(3), find_card("Modius"), 8, false);
        e.state.seats[0].hand.push(banishment);
        e.state.seats[0].library.extend([banishment; 7]);
        e.state.seats[1].has_edge = true;
        e.state.seats[1].hand.push(protected_district);

        let mut started = false;
        let mut s1_voted = false;
        let mut checked_after_vote = false;
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if started {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                            if *m == caller && e.playable_card(SeatId(0), *p) == banishment)
                    })
                    .expect("Banishment offered");
                started = true;
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumTerms {
                let pick = req
                    .options
                    .iter()
                    .position(|c| *c == Choice::ChooseMinion(s3_target))
                    .expect("Seat 3 target offered");
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(1) {
                if !s1_voted {
                    // Seat 1 is neutral (my=prey=pred=0): unmasked first.
                    assert_eq!(mask(&e, &req), None);
                    assert_eq!(coalition_mask(&e, &req), None);
                    let pick = req
                        .options
                        .iter()
                        .position(|c| {
                            *c == Choice::CastVotes {
                                minion: v1,
                                favor: first_favor,
                            }
                        })
                        .expect("v1 vote offered");
                    s1_voted = true;
                    e.choose(pick);
                    continue;
                }
                if !checked_after_vote {
                    checked_after_vote = true;
                    let mut view = e.clone();
                    view.state = e.state.legal_view(SeatId(1));
                    for (label, got, got_view) in [
                        ("mask", mask(&e, &req), mask(&view, &req)),
                        (
                            "coalition_mask",
                            coalition_mask(&e, &req),
                            coalition_mask(&view, &req),
                        ),
                    ] {
                        assert_eq!(got, got_view, "{label} legal_view parity");
                        let m = got.unwrap_or_else(|| panic!("{label}: expected Some after vote"));
                        let (mut saw_v2_same, mut saw_v2_opp, mut saw_edge_opp, mut saw_pass) =
                            (false, false, false, false);
                        let mut saw_pd = false;
                        for (o, &kept) in req.options.iter().zip(&m) {
                            match *o {
                                Choice::CastVotes { minion, favor } if minion == v2 => {
                                    assert_eq!(kept, favor == first_favor, "{label} v2");
                                    if favor == first_favor {
                                        saw_v2_same = true;
                                    } else {
                                        saw_v2_opp = true;
                                    }
                                }
                                Choice::CastEdge { favor } => {
                                    assert_eq!(kept, favor == first_favor, "{label} edge");
                                    if favor != first_favor {
                                        saw_edge_opp = true;
                                    }
                                }
                                Choice::Play { card, .. }
                                    if e.playable_card(SeatId(1), card) == protected_district =>
                                {
                                    // Against-only vote card: withheld if FOR.
                                    assert_eq!(kept, !first_favor, "{label} Protected District");
                                    saw_pd = true;
                                }
                                Choice::Pass => {
                                    assert!(kept, "{label} must keep Pass open");
                                    saw_pass = true;
                                }
                                _ => {}
                            }
                        }
                        assert!(
                            saw_v2_same && saw_v2_opp && saw_edge_opp && saw_pass && saw_pd,
                            "{label}: missing expected options ({saw_v2_same}, {saw_v2_opp}, {saw_edge_opp}, {saw_pass}, {saw_pd})"
                        );
                    }
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(checked_after_vote, "first_favor={first_favor} checked");
    }
}

#[test]
fn lethal_self_burn_opposes_even_when_prey_burns_more() {
    use zvtes::state::find_card;

    // Ancilla Empowerment: Seat 2 has 2 minions (burns 2) while prey Seat 3
    // has 4 minions (burns 4). Non-lethal (pool 10) stays open (`None`);
    // lethal (pool 2) must oppose (`Some(false)`).
    for (s2_pool, expect) in [(10, None), (2, Some(false))] {
        let mut e = Engine::bare(4);
        let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
        e.add_minion(SeatId(0), find_card("Madison"), 6, false);
        e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
        let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
        e.add_minion(SeatId(2), find_card("Donny Kowalczyk"), 4, false);
        e.add_minion(SeatId(3), find_card("Modius"), 8, false);
        e.add_minion(SeatId(3), find_card("Colette"), 4, false);
        e.add_minion(SeatId(3), find_card("Ashley"), 4, false);
        e.add_minion(SeatId(3), find_card("Malachi"), 4, false);
        e.state.seats[2].pool = s2_pool;
        let mut saw_s2 = false;
        poll_referendum(
            e,
            caller,
            "Ancilla Empowerment",
            |_, _| 0,
            |e, req| {
                if req.seat == SeatId(2) && !saw_s2 {
                    saw_s2 = true;
                    let label = format!("Ancilla Empowerment pool={s2_pool}");
                    assert_cast_side(e, req, mask(e, req), s2, expect, &label);
                    assert_cast_side(e, req, coalition_mask(e, req), s2, expect, &label);
                }
            },
        );
        assert!(saw_s2, "pool={s2_pool}: Seat 2 polled");
    }

    // Reckless Agitation (6 pool allocated among others): Seat 1 burns 2 at
    // pool 2 (lethal) while prey Seat 2 burns 4 -> Seat 1 must oppose.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Atiena"), 6, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.state.seats[1].pool = 2;
    let mut saw_s1 = false;
    poll_referendum(
        e,
        caller,
        "Reckless Agitation",
        |_, req| {
            req.options
                .iter()
                .position(|c| {
                    matches!(
                        *c,
                        Choice::AllocateTo {
                            seat: SeatId(1),
                            n: 2,
                        } | Choice::AllocateTo {
                            seat: SeatId(2),
                            n: 4,
                        } | Choice::AllocateTo {
                            seat: SeatId(3),
                            n: 0,
                        }
                    )
                })
                .unwrap_or(0)
        },
        |e, req| {
            if req.seat == SeatId(1) && !saw_s1 {
                saw_s1 = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(false),
                    "lethal Reckless Agitation opposes despite prey burning 4",
                );
                assert_cast_side(
                    e,
                    req,
                    coalition_mask(e, req),
                    s1,
                    Some(false),
                    "lethal Reckless Agitation opposes (coalition)",
                );
            }
        },
    );
    assert!(saw_s1, "Seat 1 polled on Reckless Agitation");
}

#[test]
fn non_caller_not_forced_to_overvote_or_wake_when_already_passing() {
    use zvtes::state::{find_card, find_library};

    let banishment = find_library("Banishment");
    let otqv = find_library("On the Qui Vive");

    // Seat 0 calls Banishment on Seat 3 (prey of Seat 2, so Seat 2 favors).
    // Seat 2 holds Anneke (3 votes), a locked vampire, and On the Qui Vive.
    let run = |caller_vamp: (&str, u8),
               s3_edge: bool,
               s3_priscus: bool,
               expect_pass_allowed: bool,
               label: &str| {
        let mut e = Engine::bare(4);
        let caller = e.add_minion(SeatId(0), find_card(caller_vamp.0), caller_vamp.1, false);
        e.add_minion(SeatId(0), find_card("Madison"), 6, false);
        // Untitled neutral Seat 1 (0 votes); Seat 3 Modius gives 2 opp votes.
        e.add_minion(SeatId(1), find_card("Evan Klein"), 4, false);
        let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
        let s2_locked = e.add_minion(SeatId(2), find_card("Ashley"), 3, false);
        e.state.minions[s2_locked.index()].locked = true;
        // Younger target for Banishment plus Modius (2 votes) as Seat 3 voter.
        let s3_target = e.add_minion(SeatId(3), find_card("Colette"), 5, false);
        e.add_minion(SeatId(3), find_card("Modius"), 8, false);
        if s3_priscus {
            e.add_minion(SeatId(3), find_card("Khin Aye"), 7, false); // Priscus (+3 block)
        }
        e.state.seats[0].hand.push(banishment);
        e.state.seats[0].library.extend([banishment; 7]);
        e.state.seats[2].hand.push(otqv);
        e.state.seats[3].has_edge = s3_edge;

        let mut started = false;
        let mut caller_cast = false;
        let mut checked_s2 = false;
        loop {
            let req = match e.run() {
                Step::Over(_) => break,
                Step::Decision(r) => r,
            };
            if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
                if started {
                    break;
                }
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                            if *m == caller && e.playable_card(SeatId(0), *p) == banishment)
                    })
                    .expect("Banishment offered");
                started = true;
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumTerms {
                let pick = req
                    .options
                    .iter()
                    .position(|c| *c == Choice::ChooseMinion(s3_target))
                    .expect("Seat 3 target offered");
                e.choose(pick);
                continue;
            }
            if req.window == WindowLabel::ReferendumPolling {
                if req.seat == SeatId(0) && !caller_cast {
                    // Caller casts vampire votes only (no card vote) so exact
                    // tally equals caller's vampire votes.
                    let pick = req
                        .options
                        .iter()
                        .position(|c| {
                            *c == Choice::CastVotes {
                                minion: caller,
                                favor: true,
                            }
                        })
                        .expect("caller vote offered");
                    caller_cast = true;
                    e.choose(pick);
                    continue;
                }
                if req.seat == SeatId(2) && !checked_s2 {
                    checked_s2 = true;
                    let mut view = e.clone();
                    view.state = e.state.legal_view(SeatId(2));
                    for (name, got, got_view) in [
                        ("mask", mask(&e, &req), mask(&view, &req)),
                        (
                            "coalition_mask",
                            coalition_mask(&e, &req),
                            coalition_mask(&view, &req),
                        ),
                    ] {
                        assert_eq!(got, got_view, "{label} ({name}): legal_view parity");
                        let m = got.unwrap_or_else(|| panic!("{label} ({name}): expected Some"));
                        let pass_i = req
                            .options
                            .iter()
                            .position(|c| *c == Choice::Pass)
                            .expect("Pass offered");
                        assert_eq!(
                            m[pass_i], expect_pass_allowed,
                            "{label} ({name}): Pass allowed mismatch"
                        );
                        let wake_i = req
                            .options
                            .iter()
                            .position(|c| {
                                matches!(c, Choice::Play { card, .. }
                                    if e.playable_card(SeatId(2), *card) == otqv)
                            })
                            .expect("On the Qui Vive offered");
                        assert!(m[wake_i], "{label} ({name}): OtQV stays legal");
                        for (o, &kept) in req.options.iter().zip(&m) {
                            if let Choice::CastVotes { minion, favor } = *o {
                                if minion == s2 {
                                    assert_eq!(kept, favor, "{label} ({name}): polarity");
                                }
                            }
                        }
                    }
                    break;
                }
            }
            let pass = req
                .options
                .iter()
                .position(|c| *c == Choice::Pass)
                .unwrap_or(0);
            e.choose(pass);
        }
        assert!(checked_s2, "{label}: Seat 2 polled");
    };

    // Modius (2 votes) vs Seat 3 Modius (2 votes): 2 > 2 is false -> must vote.
    run(
        ("Modius", 8),
        false,
        false,
        false,
        "2-0 vs 2 uncast opp forces non-caller free vote",
    );
    // Anneke/Alonso (3 votes) vs Seat 3 Modius (2 votes): 3 > 2 -> Pass open!
    run(
        ("Alonso Petrodon", 10),
        false,
        false,
        true,
        "3-0 vs 2 uncast opp keeps Pass open (no over-vote / OtQV inflation)",
    );
    // Same 3-0, but Seat 3 also holds Edge (2 + 1 = 3 uncast) -> must vote.
    run(
        ("Alonso Petrodon", 10),
        true,
        false,
        false,
        "3-0 vs 2+Edge=3 uncast opp forces non-caller free vote",
    );
    // Arika (4 votes) vs Seat 3 Modius + Edge (3 uncast): 4 > 3 -> Pass open!
    run(
        ("Arika", 11),
        true,
        false,
        true,
        "4-0 vs 2+Edge=3 uncast opp keeps Pass open",
    );
    // Arika (4 votes) vs Seat 3 Modius (2) + Priscus (+3 block = 5): must vote.
    run(
        ("Arika", 11),
        false,
        true,
        false,
        "4-0 vs 2+Priscus(3)=5 uncast opp forces non-caller free vote",
    );

    // Caller with a second uncast titled vampire is STILL forced to cast even
    // at 3-0 vs 0 uncast opposition (preserves Voter Captivation margin).
    let mut e = Engine::bare(4);
    let c1 = e.add_minion(SeatId(0), find_card("Alonso Petrodon"), 10, false);
    let c2 = e.add_minion(SeatId(0), find_card("Anneke"), 10, false);
    let s3_target = e.add_minion(SeatId(3), find_card("Donny Kowalczyk"), 4, false);
    e.state.seats[0].hand.push(banishment);
    e.state.seats[0].library.extend([banishment; 7]);
    let mut started = false;
    let mut cast_c1 = false;
    let mut checked_caller = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if started {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                        if *m == c1 && e.playable_card(SeatId(0), *p) == banishment)
                })
                .expect("Banishment offered");
            started = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumTerms {
            let pick = req
                .options
                .iter()
                .position(|c| *c == Choice::ChooseMinion(s3_target))
                .expect("target offered");
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(0) {
            if !cast_c1 {
                let pick = req
                    .options
                    .iter()
                    .position(|c| {
                        *c == Choice::CastVotes {
                            minion: c1,
                            favor: true,
                        }
                    })
                    .expect("c1 vote");
                cast_c1 = true;
                e.choose(pick);
                continue;
            }
            checked_caller = true;
            let m = mask(&e, &req).expect("caller mask");
            let pass_i = req.options.iter().position(|c| *c == Choice::Pass).unwrap();
            let c2_i = req
                .options
                .iter()
                .position(|c| {
                    *c == Choice::CastVotes {
                        minion: c2,
                        favor: true,
                    }
                })
                .unwrap();
            assert!(!m[pass_i], "caller still casts remaining free votes");
            assert!(m[c2_i]);
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(checked_caller, "checked caller second free vote");
}

#[test]
fn three_player_predator_never_forced_to_support_1vp_prey_vote() {
    use zvtes::state::{find_card, find_library};

    let banishment = find_library("Banishment");
    let iron_fist = find_library("Camarilla's Iron Fist");

    // 3-player table: Seat 0 (caller = Seat 2's prey = Seat 1's predator).
    // Here Seat 0 calls Banishment on Seat 1 (Seat 2's predator); Seat 2 is
    // Seat 0's PREDATOR (so Seat 0 is Seat 2's prey).
    for (caller_half_vps, expect_plain, expect_coalition, label) in [
        (
            2,
            None,
            Some(false),
            "3p 1-VP prey Banishment: plain leaves open, coalition opposes",
        ),
        (
            0,
            Some(true),
            Some(true),
            "3p 0-VP prey Banishment: predator still supports",
        ),
    ] {
        let mut e = Engine::bare(3);
        let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
        e.add_minion(SeatId(0), find_card("Madison"), 6, false);
        let s1_target = e.add_minion(SeatId(1), find_card("Modius"), 8, false);
        let s2_pred = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
        e.state.seats[0].half_vps = caller_half_vps;
        let mut saw_pred = false;
        poll_referendum(
            e,
            caller,
            "Banishment",
            |_, req| {
                req.options
                    .iter()
                    .position(|c| *c == Choice::ChooseMinion(s1_target))
                    .expect("Seat 1 target")
            },
            |e, req| {
                if req.seat == SeatId(2) && !saw_pred {
                    saw_pred = true;
                    assert_cast_side(e, req, mask(e, req), s2_pred, expect_plain, label);
                    assert_cast_side(
                        e,
                        req,
                        coalition_mask(e, req),
                        s2_pred,
                        expect_coalition,
                        label,
                    );
                }
            },
        );
        assert!(saw_pred, "{label}: predator polled");
    }

    // 3p 1-VP prey calls Camarilla's Iron Fist bribing predator Seat 2 (+1)
    // and burning Seat 1 (5 pool, non-lethal at pool 10): neither plain nor
    // coalition forces predator to vote FOR its 1-VP snowballing prey.
    let mut e = Engine::bare(3);
    let caller = e.add_minion(SeatId(0), find_card("Alonso Petrodon"), 10, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.add_minion(SeatId(1), find_card("Modius"), 8, false);
    let s2_pred = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.state.seats[0].half_vps = 2;
    e.state.seats[1].pool = 10;
    e.state.seats[0].hand.push(iron_fist);
    e.state.seats[0].library.extend([banishment; 7]);
    let mut started = false;
    let mut saw_bribe = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if started {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                        if *m == caller && e.playable_card(SeatId(0), *p) == iron_fist)
                })
                .expect("Iron Fist offered");
            started = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumTerms {
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(
                        *c,
                        Choice::ChooseSeat(SeatId(2))
                            | Choice::AllocateTo {
                                seat: SeatId(1),
                                n: 4,
                            }
                            | Choice::AllocateTo {
                                seat: SeatId(0),
                                n: 1,
                            }
                    )
                })
                .unwrap_or(0);
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(2) {
            saw_bribe = true;
            assert_cast_side(
                &e,
                &req,
                mask(&e, &req),
                s2_pred,
                None,
                "3p 1-VP prey Iron Fist bribe stays open (plain)",
            );
            assert_cast_side(
                &e,
                &req,
                coalition_mask(&e, &req),
                s2_pred,
                None,
                "3p 1-VP prey Iron Fist bribe stays open (coalition)",
            );
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(saw_bribe, "3p bribe case polled predator");
}

#[test]
fn political_referendum_passed_riders_lutz_and_treachery() {
    use zvtes::state::{find_card, find_library};

    // 1. Ready Lutz on Seat 0 burns 1 pool from prey Seat 1 on ANY political
    //    referendum passing (even Banishment targeting cross-table Seat 3):
    //    Seat 1 opposes when Lutz is ready, stays open (`None`) when in torpor.
    for (torpor, expect_s1, label) in [
        (
            false,
            Some(false),
            "ready Lutz makes prey oppose Banishment",
        ),
        (true, None, "torpid Lutz does not fire"),
    ] {
        let mut e = Engine::bare(4);
        let lutz = e.add_minion(SeatId(0), find_card("Lutz von Hohenzollern"), 11, torpor);
        let caller = if torpor {
            e.add_minion(SeatId(0), find_card("Stanislava"), 11, false)
        } else {
            e.add_minion(SeatId(0), find_card("Madison"), 6, false);
            lutz
        };
        let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
        e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
        let s3_target = e.add_minion(SeatId(3), find_card("Donny Kowalczyk"), 4, false);
        let mut saw_s1 = false;
        poll_referendum(
            e,
            caller,
            "Banishment",
            |_, req| {
                req.options
                    .iter()
                    .position(|c| *c == Choice::ChooseMinion(s3_target))
                    .expect("Seat 3 target")
            },
            |e, req| {
                if req.seat == SeatId(1) && !saw_s1 {
                    saw_s1 = true;
                    assert_cast_side(e, req, mask(e, req), s1, expect_s1, label);
                    assert_cast_side(e, req, coalition_mask(e, req), s1, expect_s1, label);
                }
            },
        );
        assert!(saw_s1, "{label}: Seat 1 polled");
    }

    // 2. Ready Lutz + KRC (2 on Seat 1, 2 on Seat 3) turns Seat 1's pool=3
    //    into a lethal kingmaking oust (Seat 0 has 1 VP -> reaches 2 VP):
    //    cross-table Seat 2 polices under coalition_mask.
    let mut e = Engine::bare(4);
    let lutz = e.add_minion(SeatId(0), find_card("Lutz von Hohenzollern"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    let s2 = e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.state.seats[0].half_vps = 2;
    e.state.seats[1].pool = 3;
    let mut saw = [false; 4];
    poll_referendum(
        e,
        lutz,
        "Kine Resources Contested",
        |_, req| {
            req.options
                .iter()
                .position(|c| {
                    matches!(
                        *c,
                        Choice::AllocateTo {
                            seat: SeatId(0) | SeatId(2),
                            n: 0,
                        } | Choice::AllocateTo {
                            seat: SeatId(1) | SeatId(3),
                            n: 2,
                        }
                    )
                })
                .unwrap_or(0)
        },
        |e, req| {
            let idx = req.seat.index();
            if saw[idx] {
                return;
            }
            saw[idx] = true;
            match req.seat {
                SeatId(1) => assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(false),
                    "KRC 2 + Lutz 1 at pool 3 is lethal",
                ),
                SeatId(2) => assert_cast_side(
                    e,
                    req,
                    coalition_mask(e, req),
                    s2,
                    Some(false),
                    "KRC 2 + Lutz 1 triggers kingmaking_oust policing on Seat 2",
                ),
                _ => {}
            }
        },
    );
    assert!(saw[1] && saw[2], "KRC + Lutz polled Seats 1 & 2");

    // 3. Ready Lutz on an unaudited RefEffect (Political Flux, NextOustPool):
    //    prey Seat 1 still opposes.
    let mut e = Engine::bare(4);
    let lutz = e.add_minion(SeatId(0), find_card("Lutz von Hohenzollern"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    let mut saw_flux = false;
    poll_referendum(
        e,
        lutz,
        "Political Flux",
        |_, _| 0,
        |e, req| {
            if req.seat == SeatId(1) && !saw_flux {
                saw_flux = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(false),
                    "Lutz on unaudited Political Flux makes prey oppose",
                );
            }
        },
    );
    assert!(saw_flux, "Political Flux + Lutz polled Seat 1");

    // 4. Gain-before-loss offset: Seat 1 at pool 1 gains +2 from Consanguineous
    //    Boon (2 Malkavians) BEFORE Seat 0's Lutz burns 1 (net +1, NOT lethal).
    let mut e = Engine::bare(4);
    let lutz = e.add_minion(SeatId(0), find_card("Lutz von Hohenzollern"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Alonso Petrodon"), 10, false);
    e.add_minion(SeatId(1), find_card("Colette"), 4, false);
    e.add_minion(SeatId(1), find_card("Ashley"), 4, false);
    e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.state.seats[1].pool = 1;
    let mut saw_boon = false;
    poll_referendum(
        e,
        lutz,
        "Consanguineous Boon",
        |_, req| {
            req.options
                .iter()
                .position(|c| matches!(c, Choice::ChooseClan("Malkavian")))
                .expect("Malkavian option")
        },
        |e, req| {
            if req.seat == SeatId(1) && !saw_boon {
                saw_boon = true;
                assert_cast_side(
                    e,
                    req,
                    mask(e, req),
                    s1,
                    Some(true),
                    "Consanguineous Boon +2 offsets Lutz -1 at pool 1 (net +1, not lethal)",
                );
            }
        },
    );
    assert!(saw_boon, "Consanguineous Boon + Lutz polled Seat 1");

    // 4b. ANK 20220808: if base referendum effects oust Lutz's controller
    //     (Seat 0 at pool 2 with 2 minions under Ancilla Empowerment), Lutz
    //     does not fire on prey Seat 1 (0 minions -> untouched, stays open).
    let mut e = Engine::bare(4);
    e.add_minion(SeatId(0), find_card("Lutz von Hohenzollern"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    e.state.seats[0].pool = 2;
    e.state.seats[1].has_edge = true; // lets 0-minion Seat 1 be polled
    let caller = e.add_minion(SeatId(2), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(2), find_card("Anneke"), 10, false);
    e.add_minion(SeatId(3), find_card("Modius"), 8, false);
    e.state.active = SeatId(2);
    let ae = find_library("Ancilla Empowerment");
    e.state.seats[2].hand.push(ae);
    e.state.seats[2].library.extend([ae; 7]);
    let mut started_ank = false;
    let mut checked_ank = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(2) {
            if started_ank {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                        if *m == caller && e.playable_card(SeatId(2), *p) == ae)
                })
                .expect("Ancilla Empowerment offered");
            started_ank = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling && req.seat == SeatId(1) {
            checked_ank = true;
            // Seat 1 has 0 minions (stake 0), prey Seat 2 burns 2, predator
            // Seat 0 burns 2 (ousted -> Lutz skipped): net = +8 -> supports.
            let m = mask(&e, &req).expect("Seat 1 supports when Lutz controller ousts");
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::CastEdge { favor } = *o {
                    assert_eq!(
                        ok, favor,
                        "ANK 20220808: ousted Lutz controller does not burn prey Seat 1"
                    );
                }
            }
            break;
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(checked_ank, "ANK 20220808 Lutz oust skip checked");

    // 5. Treachery (`caller_pool_if_passed = 1`) turns caller's own referendum
    //    lethal at pool 1: caller opposes instead of voting for self-oust.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1 = e.add_minion(SeatId(1), find_card("Modius"), 8, false);
    let s2_target = e.add_minion(SeatId(2), find_card("Donny Kowalczyk"), 4, false);
    e.add_minion(SeatId(3), find_card("Anneke"), 10, false);
    e.state.seats[0].pool = 1;
    let banishment = find_library("Banishment");
    let treachery = find_library("Treachery");
    e.state.seats[0].hand.push(banishment);
    e.state.seats[0].library.extend([banishment; 7]);
    e.state.seats[1].hand.push(treachery);
    let mut started = false;
    let mut played_treachery = false;
    let mut checked_caller = false;
    loop {
        let req = match e.run() {
            Step::Over(_) => break,
            Step::Decision(r) => r,
        };
        if req.window == WindowLabel::MinionPhase && req.seat == SeatId(0) {
            if started {
                break;
            }
            let pick = req
                .options
                .iter()
                .position(|c| {
                    matches!(c, Choice::Play { card: p, actor: Some(m), .. }
                        if *m == caller && e.playable_card(SeatId(0), *p) == banishment)
                })
                .expect("Banishment offered");
            started = true;
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumTerms {
            let pick = req
                .options
                .iter()
                .position(|c| *c == Choice::ChooseMinion(s2_target))
                .expect("target");
            e.choose(pick);
            continue;
        }
        if req.window == WindowLabel::ReferendumPolling {
            if req.seat == SeatId(1) && !played_treachery {
                if let Some(p) = req.options.iter().position(|c| {
                    matches!(c, Choice::Play { card, actor: Some(m), .. }
                        if *m == s1 && e.playable_card(SeatId(1), *card) == treachery)
                }) {
                    played_treachery = true;
                    e.choose(p);
                    continue;
                }
            }
            if req.seat == SeatId(0) && played_treachery && !checked_caller {
                checked_caller = true;
                assert_cast_side(
                    &e,
                    &req,
                    mask(&e, &req),
                    caller,
                    Some(false),
                    "Treachery at pool 1 makes caller oppose lethal self-oust",
                );
                break;
            }
        }
        let pass = req
            .options
            .iter()
            .position(|c| *c == Choice::Pass)
            .unwrap_or(0);
        e.choose(pass);
    }
    assert!(
        played_treachery && checked_caller,
        "Treachery lethal caller checked"
    );
}

#[test]
fn terms_mask_guards_cold_war_and_optional_hostile_siblings() {
    use zvtes::copies::CopyId;
    use zvtes::state::{find_card, find_library, CardInPlay};

    let check_parity = |e: &Engine, req: &zvtes::decision::DecisionRequest, label: &str| {
        let mut view = e.clone();
        view.state = e.state.legal_view(req.seat);
        assert_eq!(mask(&view, req), mask(e, req), "{label}: mask legal_view");
        assert_eq!(
            coalition_mask(&view, req),
            coalition_mask(e, req),
            "{label}: coalition_mask legal_view"
        );
    };

    // 1. Cold War (Cardinal):
    //    (a) First pick forbids self seat and own location; keeps opponents.
    //    (b) Optional second pick forbids own location, keeps Pass & opp loc;
    //        when only own location exists, forces Pass.
    for include_opp_loc in [true, false] {
        let mut e = Engine::bare(4);
        let cardinal = e.add_minion(
            SeatId(0),
            find_card("Aaradhya, The Callous Tyrant"),
            10,
            false,
        );
        e.add_minion(SeatId(0), find_card("Madison"), 6, false);
        e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
        let own_loc = e.state.cards.len() as u32;
        e.state.cards.push(CardInPlay::entering(
            find_library("Barrens, The"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        let opp_loc = if include_opp_loc {
            let id = e.state.cards.len() as u32;
            e.state.cards.push(CardInPlay::entering(
                find_library("Powerbase: Montreal"),
                CopyId::NONE,
                SeatId(1),
                None,
                0,
            ));
            Some(id)
        } else {
            None
        };
        let mut step = 0usize;
        poll_referendum(
            e,
            cardinal,
            "Cold War",
            |e, req| {
                check_parity(e, req, "Cold War");
                let m = mask(e, req).expect("Cold War terms mask");
                assert_eq!(coalition_mask(e, req), Some(m.clone()));
                step += 1;
                if step == 1 {
                    for (o, &ok) in req.options.iter().zip(&m) {
                        match *o {
                            Choice::ChooseSeat(s) => assert_eq!(ok, s != SeatId(0)),
                            Choice::ChooseCard(c) => assert_eq!(ok, c != own_loc),
                            _ => {}
                        }
                    }
                    req.options
                        .iter()
                        .position(|c| *c == Choice::ChooseSeat(SeatId(1)))
                        .expect("Seat 1 offered")
                } else {
                    for (o, &ok) in req.options.iter().zip(&m) {
                        match *o {
                            Choice::Pass => assert!(ok, "optional Cold War pick keeps Pass"),
                            Choice::ChooseCard(c) if c == own_loc => {
                                assert!(!ok, "Cold War must never burn own location")
                            }
                            Choice::ChooseCard(c) if Some(c) == opp_loc => {
                                assert!(ok, "Cold War allows burning opponent location")
                            }
                            _ => {}
                        }
                    }
                    if !include_opp_loc {
                        assert_eq!(
                            m.iter().filter(|&&ok| ok).count(),
                            1,
                            "only Pass allowed when only own location exists"
                        );
                    }
                    req.options.iter().position(|c| *c == Choice::Pass).unwrap()
                }
            },
            |_, _| {},
        );
        assert_eq!(
            step, 2,
            "include_opp_loc={include_opp_loc}: both Cardinal steps visited"
        );
    }

    // 2. The Secret Must Be Kept (Magaji optional 2nd ally/retainer pick):
    //    Pick 1 excludes own retainer; optional Pick 2 (only own retainer left)
    //    forbids own retainer and forces Pass.
    let mut e = Engine::bare(4);
    let magaji = e.add_minion(SeatId(0), find_card("Cesewayo"), 10, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let s1_v = e.add_minion(SeatId(1), find_card("Donny Kowalczyk"), 4, false);
    let own_ret = e.state.cards.len() as u32;
    e.state.cards.push(CardInPlay::entering(
        find_library("Raven Spy"),
        CopyId::NONE,
        SeatId(0),
        Some(magaji),
        0,
    ));
    let opp_ret = e.state.cards.len() as u32;
    e.state.cards.push(CardInPlay::entering(
        find_library("Raven Spy"),
        CopyId::NONE,
        SeatId(1),
        Some(s1_v),
        0,
    ));
    let mut step = 0usize;
    poll_referendum(
        e,
        magaji,
        "Secret Must Be Kept, The",
        |e, req| {
            check_parity(e, req, "Secret Must Be Kept");
            let m = mask(e, req).expect("Secret Must Be Kept mask");
            step += 1;
            if step == 1 {
                for (o, &ok) in req.options.iter().zip(&m) {
                    if let Choice::ChooseCard(c) = *o {
                        assert_eq!(ok, c == opp_ret);
                    }
                }
                req.options
                    .iter()
                    .position(|c| *c == Choice::ChooseCard(opp_ret))
                    .unwrap()
            } else {
                for (o, &ok) in req.options.iter().zip(&m) {
                    match *o {
                        Choice::Pass => assert!(ok),
                        Choice::ChooseCard(c) => assert!(!ok && c == own_ret),
                        _ => {}
                    }
                }
                req.options.iter().position(|c| *c == Choice::Pass).unwrap()
            }
        },
        |_, _| {},
    );
    assert_eq!(step, 2, "Secret Must Be Kept visited both Magaji steps");

    // 3. Neonate Breach (ChooseSeats min:1, optional extra picks): forbids
    //    ChooseSeat(me) on both mandatory pick 1 and optional pick 2.
    let mut e = Engine::bare(4);
    let caller = e.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let mut step = 0usize;
    poll_referendum(
        e,
        caller,
        "Neonate Breach",
        |e, req| {
            check_parity(e, req, "Neonate Breach");
            let m = mask(e, req).expect("Neonate Breach mask");
            step += 1;
            for (o, &ok) in req.options.iter().zip(&m) {
                match *o {
                    Choice::ChooseSeat(s) => assert_eq!(ok, s != SeatId(0)),
                    Choice::Pass => assert!(ok),
                    _ => {}
                }
            }
            if step == 1 {
                req.options
                    .iter()
                    .position(|c| *c == Choice::ChooseSeat(SeatId(1)))
                    .unwrap()
            } else {
                req.options.iter().position(|c| *c == Choice::Pass).unwrap()
            }
        },
        |_, _| {},
    );
    assert_eq!(step, 2, "Neonate Breach visited pick 1 and optional pick 2");

    // 4. Hand Intervention (hostile PutInPlay HandSizeForChosen(-1)): forbids
    //    ChooseSeat(me).
    let mut e = Engine::bare(4);
    let caller = e.add_minion(
        SeatId(0),
        find_card("Aaradhya, The Callous Tyrant"),
        10,
        false,
    );
    e.add_minion(SeatId(0), find_card("Madison"), 6, false);
    let mut checked_hi = false;
    poll_referendum(
        e,
        caller,
        "Hand Intervention",
        |e, req| {
            check_parity(e, req, "Hand Intervention");
            let m = mask(e, req).expect("Hand Intervention mask");
            checked_hi = true;
            for (o, &ok) in req.options.iter().zip(&m) {
                if let Choice::ChooseSeat(s) = *o {
                    assert_eq!(ok, s != SeatId(0));
                }
            }
            req.options
                .iter()
                .position(|c| *c == Choice::ChooseSeat(SeatId(1)))
                .unwrap()
        },
        |_, _| {},
    );
    assert!(checked_hi, "Hand Intervention terms checked");
}
