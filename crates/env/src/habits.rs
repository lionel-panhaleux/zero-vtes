//! Punishing habits for a frozen opponent seat in training
//! (owner, 2026-10-04: "opponents that punish"; DESIGN §11.2): the network
//! plays, and by rule rescues, burns another's card, diablerizes, and keeps
//! a blocker home. Agent behaviour, not an engine mask (rules-qa 17.4
//! untouched); reads only public state.

use zvtes::cards::{AbilitySource, Effect};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};

/// The minion taking the action an option declares, if it is one.
fn actor(o: &Choice) -> Option<MinionId> {
    match *o {
        Choice::TakeAction { minion, .. } => Some(minion),
        Choice::Play { actor, .. } | Choice::UseAbility { actor, .. } => actor,
        _ => None,
    }
}

/// The habits a seat plays with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Set {
    pub rescue: bool,
    pub burn: bool,
    pub diablerie: bool,
    /// The last ready minion kept home (`mask`).
    pub home: bool,
}

impl Set {
    pub const ALL: Set = Set {
        rescue: true,
        burn: true,
        diablerie: true,
        home: true,
    };

    /// From names, comma-separated: `rescue`, `burn`, `diablerie`, `home`.
    pub fn parse(names: &str) -> Result<Set, String> {
        let mut set = Set {
            rescue: false,
            burn: false,
            diablerie: false,
            home: false,
        };
        for name in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            match name {
                "rescue" => set.rescue = true,
                "burn" => set.burn = true,
                "diablerie" => set.diablerie = true,
                "home" => set.home = true,
                _ => return Err(format!("habit {name:?}: rescue, burn, diablerie, home")),
            }
        }
        Ok(set)
    }

    fn has(&self, h: Habit) -> bool {
        match h {
            Habit::Rescue => self.rescue,
            Habit::Burn => self.burn,
            Habit::Diablerie => self.diablerie,
        }
    }
}

/// The plays the habits are about, by any seat's choice (training counts
/// how often the learner makes them when offered).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    /// Rescue one's own vampire from torpor.
    Rescue,
    /// Burn another Methuselah's card as the Ⓓ action it grants.
    Burn,
    /// Diablerize another Methuselah's vampire.
    Diablerie,
}

/// The habit an option of `me`'s is, if any.
pub fn habit(e: &Engine, me: SeatId, o: &Choice) -> Option<Habit> {
    let st = &e.state;
    let owner = |m: MinionId| st.minions[m.index()].owner;
    match *o {
        Choice::TakeAction {
            action: ActionKind::Rescue,
            target: Some(t),
            ..
        } if owner(t) == me => Some(Habit::Rescue),
        Choice::TakeAction {
            action: ActionKind::Diablerie,
            target: Some(t),
            ..
        } if owner(t) != me => Some(Habit::Diablerie),
        Choice::UseAbility {
            source: AbilitySource::Card(card),
            ability,
            actor: Some(_),
            ..
        } if st.card_controller(card) != me
            && AbilitySource::Card(card)
                .mode(st, ability)
                .effects
                .contains(&Effect::DeclareAction(ActionKind::BurnCard)) =>
        {
            Some(Habit::Burn)
        }
        _ => None,
    }
}

/// Option `i` of `req` is a rare high-leverage human action upweighted in BC:
/// diablerie (`Choice::Diablerise` or minion-phase `Habit::Diablerie`), burning
/// an opponent's Ⓓ-burnable card (`Habit::Burn`), or playing a bleed modifier
/// in `ActionBlocksDeclined`.
pub fn is_rare_action(e: &Engine, req: &DecisionRequest, i: usize) -> bool {
    let o = &req.options[i];
    matches!(o, Choice::Diablerise)
        || matches!(habit(e, req.seat, o), Some(Habit::Burn | Habit::Diablerie))
        || (req.window == WindowLabel::ActionBlocksDeclined
            && matches!(o, Choice::Play { .. })
            && e.action()
                .is_some_and(|a| a.seat == req.seat && a.kind == ActionKind::Bleed))
}

/// Plain own-minion rescue during own turn of an unlocked 0-blood
/// `HostHuntsToTorpor` vampire with no rescue blood-gain discount:
/// `settle_hunts_to_torpor` immediately re-torpors it when the action ends.
pub fn is_futile_torpor_rescue(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::TakeAction {
        minion,
        action: ActionKind::Rescue,
        target: Some(t),
    } = *o
    else {
        return false;
    };
    let st = &e.state;
    let v = &st.minions[t.index()];
    st.active == seat
        && v.owner == seat
        && v.blood == 0
        && !v.locked
        && st.hunts_to_torpor(t).is_some()
        && st.rescue_discount(minion, t).1 == 0
}

/// The option the habits take in the minion phase, the first that applies:
/// rescue, burn, diablerie (`None`: the network chooses, within `mask`).
pub fn choice(e: &Engine, req: &DecisionRequest, set: Set) -> Option<usize> {
    if req.window != WindowLabel::MinionPhase {
        return None;
    }
    let (st, me) = (&e.state, req.seat);
    let allowed = mask(e, req, set);
    let ok = |i: usize| allowed.as_ref().is_none_or(|m| m[i]);
    let find = |h: Habit, ok: &dyn Fn(usize) -> bool| {
        let on = set.has(h);
        (0..req.options.len()).find(|&i| on && ok(i) && habit(e, me, &req.options[i]) == Some(h))
    };
    // A rescue by a minion that can pay it alone, kept home or not.
    let rescue = find(Habit::Rescue, &|i| {
        matches!(req.options[i], Choice::TakeAction { minion, .. }
            if st.minions[minion.index()].blood >= 2)
            && !is_futile_torpor_rescue(e, me, &req.options[i])
    });
    rescue
        .or_else(|| find(Habit::Burn, &ok))
        .or_else(|| find(Habit::Diablerie, &ok))
}

/// The options the habits leave to the network in the minion phase: once
/// another minion acted, the last ready unlocked one only hunts or rescues
/// (`None`: no opinion).
pub fn mask(e: &Engine, req: &DecisionRequest, set: Set) -> Option<Vec<bool>> {
    if !set.home || req.window != WindowLabel::MinionPhase {
        return None;
    }
    let (st, me) = (&e.state, req.seat);
    let ready = st.ready_unlocked(me);
    let acted = st.minions_of(me).any(|m| {
        let v = &st.minions[m.index()];
        v.locked && !v.in_torpor && !v.incapacitated
    });
    let [last] = ready[..] else { return None };
    if !acted {
        return None;
    }
    let mask: Vec<bool> = req
        .options
        .iter()
        .map(|o| {
            actor(o) != Some(last)
                || matches!(
                    o,
                    Choice::TakeAction {
                        action: ActionKind::Hunt | ActionKind::Rescue,
                        ..
                    }
                )
        })
        .collect();
    (mask.iter().any(|&b| b) && mask.iter().any(|&b| !b)).then_some(mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::decks::Deck;
    use zvtes::game::Step;
    use zvtes::rng::Rng;

    #[test]
    fn rare_action_tags_diablerie_burn_and_declined_bleed_mods() {
        // Real precons hit minion-phase diablerie, opponent-card burn, and
        // `ActionBlocksDeclined` bleed modifiers.
        let decks = [
            Deck::precon(8),
            Deck::precon(2),
            Deck::precon(3),
            Deck::precon(9),
        ];
        let (mut saw_diab_act, mut saw_diab_choice, mut saw_burn, mut saw_bleed_mod) =
            (false, false, false, false);
        for seed in 0u64..80 {
            let mut e = Engine::with_decks(seed, &decks);
            let mut rng = Rng::new(seed ^ 0x55AA);
            while let Step::Decision(req) = e.run() {
                for (i, o) in req.options.iter().enumerate() {
                    let rare = is_rare_action(&e, &req, i);
                    match o {
                        Choice::Diablerise => {
                            assert!(rare);
                            saw_diab_choice = true;
                        }
                        Choice::TakeAction {
                            action: ActionKind::Diablerie,
                            target: Some(t),
                            ..
                        } if e.state.minions[t.index()].owner != req.seat => {
                            assert!(rare);
                            saw_diab_act = true;
                        }
                        Choice::TakeAction {
                            action: ActionKind::Bleed,
                            ..
                        }
                        | Choice::Pass => assert!(!rare),
                        Choice::Play { .. }
                            if req.window == WindowLabel::ActionBlocksDeclined
                                && e.action().is_some_and(|a| {
                                    a.seat == req.seat && a.kind == ActionKind::Bleed
                                }) =>
                        {
                            assert!(rare);
                            saw_bleed_mod = true;
                        }
                        _ if habit(&e, req.seat, o) == Some(Habit::Burn) => {
                            assert!(rare);
                            saw_burn = true;
                        }
                        _ => {}
                    }
                }
                if saw_diab_act && saw_diab_choice && saw_burn && saw_bleed_mod {
                    return;
                }
                let pick = rng.below(req.options.len());
                e.choose(pick);
                if e.decisions > 4_000 {
                    break;
                }
            }
        }
        assert!(
            saw_diab_act && saw_burn && saw_bleed_mod,
            "diab_act={saw_diab_act} diab_choice={saw_diab_choice} burn={saw_burn} bleed_mod={saw_bleed_mod}"
        );
    }

    #[test]
    fn rescue_habit_skips_futile_zero_blood_hunts_to_torpor_only() {
        use zvtes::cards::{Layer, Modifier, Scope};
        use zvtes::copies::CopyId;
        use zvtes::state::{find_card, find_library, CardId, CardInPlay};

        let mut e = Engine::bare(2);
        let rescuer = e.add_minion(SeatId(0), find_card("Arika"), 6, false);
        let victim = e.add_minion(SeatId(0), find_card("Anson"), 0, true);
        let pf = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Pulled Fangs"),
            CopyId::NONE,
            SeatId(1),
            Some(victim),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::HostHuntsToTorpor { lock: false },
            source: pf,
        });
        let req = DecisionRequest {
            seat: SeatId(0),
            window: WindowLabel::MinionPhase,
            options: vec![
                Choice::TakeAction {
                    minion: rescuer,
                    action: ActionKind::Rescue,
                    target: Some(victim),
                },
                Choice::Pass,
            ],
        };
        assert_eq!(choice(&e, &req, Set::ALL), None);
        let mut view = e.clone();
        view.state = e.state.legal_view(SeatId(0));
        assert_eq!(choice(&view, &req, Set::ALL), None);

        // Locked victim stays ready until unlock phase: not futile.
        e.state.minions[victim.index()].locked = true;
        assert_eq!(choice(&e, &req, Set::ALL), Some(0));
        e.state.minions[victim.index()].locked = false;

        // Rescue with >= 1 blood on victim: not futile.
        e.state.minions[victim.index()].blood = 1;
        assert_eq!(choice(&e, &req, Set::ALL), Some(0));
        e.state.minions[victim.index()].blood = 0;

        // Out-of-turn rescue: active seat is not owner, stays ready.
        e.state.active = SeatId(1);
        assert_eq!(choice(&e, &req, Set::ALL), Some(0));
        e.state.active = SeatId(0);

        // Saulot's Healing Touch (gain 1): victim enters with 1 blood.
        let sht = CardId(e.state.cards.len() as u32);
        e.state.cards.push(CardInPlay::entering(
            find_library("Saulot's Healing Touch"),
            CopyId::NONE,
            SeatId(0),
            Some(rescuer),
            0,
        ));
        e.state.layers.push(Layer {
            scope: Scope::InPlay,
            modifier: Modifier::RescueDiscount {
                not_clan: Some("Tremere"),
                n: 2,
                gain: 1,
            },
            source: sht,
        });
        assert_eq!(choice(&e, &req, Set::ALL), Some(0));
    }
}
