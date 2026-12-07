//! Chores: options a player may forget but never should (owner,
//! 2026-10-08: "some things are only 'options' in the sense a human is
//! allowed to forget them, but it's never good to do so"). When one is
//! offered, a network seat does not decline it: passing is masked, the
//! network still choosing among the rest (which chore first, which
//! vampire). Agent behaviour like the default politics (`zvtes_env::politics`),
//! not an engine mask (rules-qa 17.4 untouched): every option stays legal.
//!
//! - The Edge's pool in the unlock phase ("you may gain 1 pool"; declining
//!   it to keep a Parity Shift playable is the super-rare exception the
//!   owner accepted).
//! - A hunting ground's blood to a ready vampire with room for it (free:
//!   no lock, no cost).
//! - The optional effects the rulings call never worse to use, as the
//!   scripted bots take them: Fever Pitch put on its vampire (rules-qa
//!   53.5), Cursed Abattoir's counter (55.6). Forward Momentum's counter
//!   is no option (the engine adds it; only its order with the unlock is
//!   chosen).
//!
//! - Never moving a nightmare counter onto one's own minion when another option
//!   (an opponent minion or `Pass`) is offered (`crate::own_nightmare`; owner,
//!   2026-10-10: "never a good move", moved from nudges into chores during
//!   `d22` nudge retirement).
//!
//! Self-play (`examples/census.rs`, `p7-politics@1800`, 32 games): the
//! network took the Edge's pool 97% of the time, but declined the hunting
//! grounds 26–33%. Reads only public state.

use zvtes::cards::{AbilitySource, Effect, Target};
use zvtes::decision::{Choice, DecisionRequest, WindowLabel};
use zvtes::draws::Interrupt;
use zvtes::game::Engine;

/// `o` is a chore for `req`'s seat.
pub fn is_chore(e: &Engine, req: &DecisionRequest, o: &Choice) -> bool {
    let st = &e.state;
    if req.window == WindowLabel::ResolutionChoice
        && matches!(
            e.interrupt(),
            Some(
                Interrupt::MayPutOn { .. }
                    | Interrupt::MayAddCounter { .. }
                    | Interrupt::MayStoreAim { .. }
            )
        )
    {
        return *o != Choice::Pass;
    }
    match *o {
        Choice::BurnEdge => true,
        Choice::UseAbility {
            source: source @ AbilitySource::Card(_),
            ability,
            target: Target::Minion(m),
            ..
        } => {
            let room = st
                .capacity_of(m)
                .is_some_and(|c| st.minions[m.index()].blood < c);
            room && source
                .mode(st, ability)
                .effects
                .iter()
                .any(|e| matches!(e, Effect::HuntingGroundBlood(_)))
        }
        _ => false,
    }
}

/// The options left once chores are not declined and strictly-dominated
/// `own_nightmare` self-targets are withheld whenever another option is
/// offered (`None`: no opinion).
pub fn mask(e: &Engine, req: &DecisionRequest) -> Option<Vec<bool>> {
    let has_chore = req.options.iter().any(|o| is_chore(e, req, o));
    let has_own_nightmare = req
        .options
        .iter()
        .any(|o| crate::own_nightmare(e, req.seat, o) == Some(true));
    if !has_chore && !has_own_nightmare {
        return None;
    }
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| {
            if has_chore && *o == Choice::Pass {
                return false;
            }
            if has_own_nightmare && crate::own_nightmare(e, req.seat, o) == Some(true) {
                return false;
            }
            true
        })
        .collect();
    (mask.iter().any(|&b| b) && mask.iter().any(|&b| !b)).then_some(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::agent::{Agent, RandomLegal};
    use zvtes::decks::Deck;
    use zvtes::game::Step;

    /// On random games: a mask withholds only `Pass` when a chore is offered
    /// (or own-minion nightmare moves when another option exists); both chores
    /// are met; it reads the legal view.
    #[test]
    fn chores_withhold_only_passing() {
        let (mut edge, mut ground) = (0, 0);
        for seed in 0..60u64 {
            let decks: Vec<Deck> = (0..4)
                .map(|s| Deck::precon(((seed * 3 + s * 5) % 14) as usize))
                .collect();
            let mut e = Engine::with_decks(seed, &decks);
            e.time_limit = 60;
            let mut agents: Vec<RandomLegal> =
                (0..4).map(|s| RandomLegal::new(seed * 10 + s)).collect();
            while let Step::Decision(req) = e.run() {
                if let Some(m) = mask(&e, &req) {
                    let has_chore = req.options.iter().any(|o| is_chore(&e, &req, o));
                    for (o, &kept) in req.options.iter().zip(&m) {
                        let drop_own = crate::own_nightmare(&e, req.seat, o) == Some(true);
                        let want = !(has_chore && *o == Choice::Pass) && !drop_own;
                        assert_eq!(kept, want);
                    }
                    edge += req.options.contains(&Choice::BurnEdge) as u32;
                    ground += req
                        .options
                        .iter()
                        .any(|o| is_chore(&e, &req, o) && *o != Choice::BurnEdge)
                        as u32;
                    let mut view = e.clone();
                    view.state = e.state.legal_view(req.seat);
                    assert_eq!(mask(&view, &req), Some(m));
                }
                let i = agents[req.seat.index()].decide(&e, &req);
                e.choose(i);
            }
        }
        assert!(
            edge > 0 && ground > 0,
            "edge {edge}, hunting grounds {ground}"
        );
    }

    #[test]
    fn chores_withhold_own_nightmare_when_opponent_offered() {
        use zvtes::copies::CopyId;
        use zvtes::ids::SeatId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let m0 = e.add_minion(SeatId(0), find_card("Arika"), 5, false);
        let m1 = e.add_minion(SeatId(1), find_card("Anneke"), 5, false);
        let mut card = CardInPlay::entering(
            find_library("Week of Nightmares"),
            CopyId::NONE,
            SeatId(0),
            None,
            0,
        );
        card.counters = 1;
        let won = CardId(e.state.cards.len() as u32);
        e.state.cards.push(card);
        let opts = vec![
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m0),
            },
            Choice::UseAbility {
                source: AbilitySource::Card(won),
                ability: 1,
                actor: None,
                target: Target::Minion(m1),
            },
            Choice::Pass,
        ];
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: opts,
        };
        assert_eq!(mask(&e, &req), Some(vec![false, true, true]));
        let own_or_pass = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0], Choice::Pass],
        };
        assert_eq!(mask(&e, &own_or_pass), Some(vec![false, true]));
        let own_only = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![req.options[0]],
        };
        assert_eq!(mask(&e, &own_only), None);
    }
}
