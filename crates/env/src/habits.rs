//! Punishing habits for a frozen opponent seat in training
//! (owner, 2026-10-04: "opponents that punish"; DESIGN §11.2): the network
//! plays, and by rule rescues, burns another's card, diablerizes, and keeps
//! a blocker home. Agent behaviour, not an engine mask (rules-qa 17.4
//! untouched); reads only public state.

use zvtes::actions::ActionState;
use zvtes::cards::{self, AbilitySource, Effect, Target, Window};
use zvtes::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use zvtes::game::Engine;
use zvtes::ids::{MinionId, SeatId};

use crate::mech;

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

fn play_mode(
    e: &Engine,
    seat: SeatId,
    card: u8,
    mode: u8,
) -> Option<(i32, &'static cards::ModeDef)> {
    let cid = e.playable_card(seat, card);
    let md = cards::lookup(cid)?.modes.get(mode as usize)?;
    Some((mech::library_play_mode_id(cid, mode), md))
}

fn is_zero_stealth_bleed_mod(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::Play { card, mode, .. } = *o else {
        return false;
    };
    let Some((mid, _)) = play_mode(e, seat, card, mode) else {
        return false;
    };
    let Some(row) = mech::mode_mech().get(mid as usize) else {
        return false;
    };
    row[mech::M_BLEED] > 0.5 && row[mech::M_STEALTH] < 0.5
}

fn is_pure_bleed_reduce(e: &Engine, seat: SeatId, o: &Choice) -> bool {
    let Choice::Play { card, mode, .. } = *o else {
        return false;
    };
    let Some((mid, md)) = play_mode(e, seat, card, mode) else {
        return false;
    };
    let Some(row) = mech::mode_mech().get(mid as usize) else {
        return false;
    };
    md.windows.contains(&Window::ReactionDuringAction)
        && row[mech::M_BLEED_REDUCE] > 0.5
        && row[mech::M_BOUNCE] < 0.5
        && row[mech::M_INTERCEPT] < 0.5
        && row[mech::M_WAKE_UNLOCK] < 0.5
}

fn wake_minion(e: &Engine, seat: SeatId, o: &Choice) -> Option<MinionId> {
    let Choice::Play {
        card,
        mode,
        actor,
        target,
    } = *o
    else {
        return None;
    };
    let (_, md) = play_mode(e, seat, card, mode)?;
    if md.effects.contains(&Effect::Wake) {
        actor
    } else if md.effects.contains(&Effect::WakeTarget) {
        match target {
            Target::Minion(m) => Some(m),
            _ => None,
        }
    } else {
        None
    }
}

fn has_both_polarity_targets(e: &Engine, req: &DecisionRequest) -> bool {
    let st = &e.state;
    let me = req.seat;
    let mut keys: Vec<(i32, bool, bool)> = Vec::new();
    for o in &req.options {
        let (mid, target) = match *o {
            Choice::Play {
                card, mode, target, ..
            } => (
                mech::library_play_mode_id(e.playable_card(me, card), mode),
                target,
            ),
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => (mech::ability_mode_id(st, source, ability), target),
            _ => continue,
        };
        if mid <= 0 {
            continue;
        }
        let (ben, hos) = mech::mode_id_target_polarity(mid);
        if !(ben ^ hos) {
            continue;
        }
        let ts = match target {
            Target::Seat(s) => s,
            Target::Minion(m) => st.minions[m.index()].owner,
            Target::Card(c) => st.card_controller(c),
            Target::Uncontrolled(_) | Target::None => continue,
        };
        let is_self = ts == me;
        let is_opp = ts != me && !st.seats[ts.index()].ousted;
        if let Some(entry) = keys.iter_mut().find(|k| k.0 == mid) {
            entry.1 |= is_self;
            entry.2 |= is_opp;
            if entry.1 && entry.2 {
                return true;
            }
        } else {
            keys.push((mid, is_self, is_opp));
        }
    }
    false
}

fn is_self_dup_slot(e: &Engine, seat: SeatId, slot_idx: u8) -> bool {
    let st = &e.state;
    let Some(slot) = st.seats[seat.index()].uncontrolled.get(slot_idx as usize) else {
        return false;
    };
    slot.card != zvtes::state::CREATED
        && (slot.card as usize) < zvtes::crypt::CRYPT.len()
        && st.controls_copy(seat, slot.card)
}

fn mode_adds_uncontrolled_blood(md: &cards::ModeDef) -> bool {
    md.effects.iter().any(|ef| {
        matches!(
            ef,
            Effect::BloodToUncontrolledTarget(_)
                | Effect::PoolToUncontrolledTarget(_)
                | Effect::HostBloodToUncontrolledTarget(_)
                | Effect::MoveBloodXToUncontrolledTarget
                | Effect::CountersToUncontrolledTarget
                | Effect::CountersXToUncontrolledTarget
                | Effect::LockHeldForUncontrolledBloodX(_)
                | Effect::LockHeldToUncontrolledX(_)
                | Effect::OwnReadyOfClanBloodToUncontrolledTarget(_)
        )
    })
}

fn ability_unc_invest_is_paid(md: &cards::ModeDef) -> bool {
    md.effects.iter().any(|ef| {
        matches!(
            ef,
            Effect::PoolToUncontrolledTarget(_)
                | Effect::HostBloodToUncontrolledTarget(_)
                | Effect::DeclareAction(_)
                | Effect::LockActor
                | Effect::LockHost
                | Effect::BurnSelf
                | Effect::BurnPool(_)
        )
    })
}

fn has_dup_only_uncontrolled_investment(e: &Engine, req: &DecisionRequest) -> bool {
    let st = &e.state;
    let me = req.seat;
    if req.window == WindowLabel::InfluenceTransfers {
        let mut saw_dup = false;
        let mut saw_fresh = false;
        for o in &req.options {
            if let Choice::Transfer { slot } = *o {
                if is_self_dup_slot(e, me, slot) {
                    saw_dup = true;
                } else {
                    saw_fresh = true;
                }
            }
        }
        if saw_dup && !saw_fresh {
            return true;
        }
    }
    let mut keys: Vec<(u32, bool, bool)> = Vec::new();
    for o in &req.options {
        let (key, slot) = match *o {
            Choice::Play {
                card,
                mode,
                target: Target::Uncontrolled(slot),
                ..
            } => {
                let Some((_, md)) = play_mode(e, me, card, mode) else {
                    continue;
                };
                if !mode_adds_uncontrolled_blood(md) {
                    continue;
                }
                ((u32::from(card) << 8) | u32::from(mode), slot)
            }
            Choice::UseAbility {
                source,
                ability,
                target: Target::Uncontrolled(slot),
                ..
            } => {
                let md = source.mode(st, ability);
                if !mode_adds_uncontrolled_blood(md) || !ability_unc_invest_is_paid(md) {
                    continue;
                }
                let src_id = match source {
                    AbilitySource::Card(c) => (1u32 << 24) | (c.0 << 8) | u32::from(ability),
                    AbilitySource::Vampire(m) => (2u32 << 24) | (m.0 << 8) | u32::from(ability),
                };
                (src_id, slot)
            }
            _ => continue,
        };
        let dup = is_self_dup_slot(e, me, slot);
        if let Some(entry) = keys.iter_mut().find(|k| k.0 == key) {
            entry.1 |= dup;
            entry.2 |= !dup;
        } else {
            keys.push((key, dup, !dup));
        }
    }
    keys.iter()
        .any(|&(_, saw_dup, saw_fresh)| saw_dup && !saw_fresh)
}

/// Option `i` of `req` is a rare high-leverage human decision upweighted in BC
/// (symmetrically across play and pass where diagnostic audits found BC bias).
pub fn is_rare_action(e: &Engine, req: &DecisionRequest, i: usize) -> bool {
    let o = &req.options[i];
    if matches!(o, Choice::Diablerise)
        || matches!(habit(e, req.seat, o), Some(Habit::Burn | Habit::Diablerie))
    {
        return true;
    }
    if req.window == WindowLabel::ActionBlocksDeclined
        && matches!(o, Choice::Play { .. })
        && e.action()
            .is_some_and(|a| a.seat == req.seat && a.kind == ActionKind::Bleed)
    {
        return true;
    }
    // Symmetric premature `Attempt` zero-stealth bleed-modifier decisions.
    if req.window == WindowLabel::ActionBlock
        && e.action().is_some_and(|a| {
            a.seat == req.seat
                && a.kind == ActionKind::Bleed
                && matches!(a.state, ActionState::Attempt(_))
        })
        && req
            .options
            .iter()
            .any(|opt| is_zero_stealth_bleed_mod(e, req.seat, opt))
    {
        return true;
    }
    // Symmetric `Open`/`Attempt` vs. `Declined` pure bleed-reduction decisions.
    if e.action().is_some_and(|a| {
        a.seat != req.seat
            && a.kind == ActionKind::Bleed
            && matches!(
                a.state,
                ActionState::Open | ActionState::Attempt(_) | ActionState::Declined
            )
    }) && req
        .options
        .iter()
        .any(|opt| is_pure_bleed_reduce(e, req.seat, opt))
    {
        return true;
    }
    // Symmetric redundant-wake decisions (non-block/Attempt windows or woken).
    let late_wake_window = matches!(
        req.window,
        WindowLabel::ActionBlocksDeclined
            | WindowLabel::ActionAfterResolution
            | WindowLabel::ReferendumPolling
    ) || (req.window == WindowLabel::ActionBlock
        && e.action()
            .is_some_and(|a| matches!(a.state, ActionState::Attempt(_))));
    if req.options.iter().any(|opt| {
        wake_minion(e, req.seat, opt)
            .is_some_and(|m| late_wake_window || e.action().is_some_and(|a| a.woken.contains(&m)))
    }) {
        return true;
    }
    // Symmetric empty-uncontrolled `DrawCrypt` decisions at `pool >= 5`.
    if req.window == WindowLabel::InfluenceTransfers
        && e.state.seats[req.seat.index()].uncontrolled.is_empty()
        && e.state.seats[req.seat.index()].pool >= 5
        && req
            .options
            .iter()
            .any(|opt| matches!(opt, Choice::DrawCrypt))
    {
        return true;
    }
    // Symmetric `DiscardPhase` Event plays.
    if req.window == WindowLabel::DiscardPhase
        && req.options.iter().any(|opt| match *opt {
            Choice::Play { card, .. } => zvtes::library::LIBRARY
                [e.playable_card(req.seat, card) as usize]
                .types
                .contains(&zvtes::library::CardType::Event),
            _ => false,
        })
    {
        return true;
    }
    // Symmetric dup-only uncontrolled investments (`Transfer` & paid plays).
    if has_dup_only_uncontrolled_investment(e, req) {
        return true;
    }
    // Symmetric `ActionWouldBeSuccessful` vampire-ability decisions.
    if req.window == WindowLabel::ActionWouldBeSuccessful
        && req.options.iter().any(|opt| {
            matches!(
                opt,
                Choice::UseAbility {
                    source: AbilitySource::Vampire(_),
                    ..
                }
            )
        })
    {
        return true;
    }
    // Symmetric unambiguous both-polarity targeted decisions.
    has_both_polarity_targets(e, req)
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
                        } if req.window == WindowLabel::MinionPhase
                            && !has_both_polarity_targets(&e, &req)
                            && !has_dup_only_uncontrolled_investment(&e, &req) =>
                        {
                            assert!(!rare)
                        }
                        Choice::Pass
                            if req.window == WindowLabel::MinionPhase
                                && !has_both_polarity_targets(&e, &req)
                                && !has_dup_only_uncontrolled_investment(&e, &req) =>
                        {
                            assert!(!rare)
                        }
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

    #[test]
    fn symmetric_rare_action_tags_diagnostic_decisions_and_keeps_open_wakes_untagged() {
        use zvtes::state::{find_card, find_library};

        let run_to = |e: &mut Engine, seat: SeatId, win: WindowLabel| loop {
            match e.run() {
                Step::Decision(r) if r.seat == seat && r.window == win => return r,
                Step::Decision(r) => {
                    let p = r
                        .options
                        .iter()
                        .position(|o| *o == Choice::Pass)
                        .unwrap_or(0);
                    e.choose(p);
                }
                Step::Over(_) => panic!("ended before {win:?}"),
            }
        };

        // 1. Empty-unc DrawCrypt at pool >= 5 tags both DrawCrypt and Pass.
        let mut e = Engine::bare(2);
        e.state.seats[0].pool = 8;
        e.state.seats[0].uncontrolled.clear();
        let req_dc = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![Choice::DrawCrypt, Choice::Pass],
        );
        assert!(is_rare_action(&e, &req_dc, 0));
        assert!(is_rare_action(&e, &req_dc, 1));
        e.state.seats[0].pool = 4;
        assert!(!is_rare_action(&e, &req_dc, 0));

        // 2. Real bleed action -> Open wake NOT tagged; already-woken / Attempt
        // wake, Attempt zero-stealth bleed mod, and Open/Attempt/Declined pure
        // bleed reduction ARE tagged symmetrically.
        let mut eb = Engine::bare(2);
        let a = eb.add_minion(SeatId(0), find_card("Stanislava"), 11, false);
        let blk = eb.add_minion(SeatId(1), find_card("Anson"), 8, false);
        eb.state.minions[blk.index()].locked = true;
        let blk2 = eb.add_minion(SeatId(1), find_card("Anneke"), 10, false);
        eb.state.seats[0].hand.push(find_library("Conditioning"));
        eb.state.seats[1].hand.push(find_library("On the Qui Vive"));
        eb.state.seats[1]
            .hand
            .push(find_library("Wake with Evening's Freshness"));
        eb.state.seats[1]
            .hand
            .push(find_library("Telepathic Counter"));
        let req_m = run_to(&mut eb, SeatId(0), WindowLabel::MinionPhase);
        let bleed_i = req_m
            .options
            .iter()
            .position(|o| {
                matches!(
                    *o,
                    Choice::TakeAction {
                        minion,
                        action: ActionKind::Bleed,
                        ..
                    } if minion == a
                )
            })
            .expect("bleed");
        eb.choose(bleed_i);

        // Open window for defender: offers Telepathic Counter -> tagged.
        let req_open = run_to(&mut eb, SeatId(1), WindowLabel::ActionBlock);
        let pass_open = req_open
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .expect("pass");
        assert!(is_rare_action(&eb, &req_open, pass_open));

        // Without Telepathic Counter: plain Open wake is NOT tagged.
        let wake_only_opts: Vec<Choice> = req_open
            .options
            .iter()
            .filter(|o| {
                *o == &Choice::Pass || wake_minion(&eb, SeatId(1), o).is_some_and(|m| m == blk)
            })
            .cloned()
            .collect();
        let req_wake_only =
            DecisionRequest::new(SeatId(1), WindowLabel::ActionBlock, wake_only_opts);
        let pass_w = req_wake_only
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap();
        assert!(!is_rare_action(&eb, &req_wake_only, pass_w));

        // Play first wake on blk -> second wake on already-woken blk IS tagged.
        let wake_i = req_open
            .options
            .iter()
            .position(|o| wake_minion(&eb, SeatId(1), o) == Some(blk))
            .expect("wake blk");
        eb.choose(wake_i);
        let req_woken = run_to(&mut eb, SeatId(1), WindowLabel::ActionBlock);
        let woken_wake_opts: Vec<Choice> = req_woken
            .options
            .iter()
            .filter(|o| {
                *o == &Choice::Pass || wake_minion(&eb, SeatId(1), o).is_some_and(|m| m == blk)
            })
            .cloned()
            .collect();
        let req_double_wake =
            DecisionRequest::new(SeatId(1), WindowLabel::ActionBlock, woken_wake_opts);
        let pass_dw = req_double_wake
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .unwrap();
        assert!(is_rare_action(&eb, &req_double_wake, pass_dw));

        // Declare block with blk2 -> Attempt offers Conditioning.
        let blk_i = req_woken
            .options
            .iter()
            .position(|o| *o == Choice::DeclareBlock { minion: blk2 })
            .expect("declare block");
        eb.choose(blk_i);
        let req_att = run_to(&mut eb, SeatId(0), WindowLabel::ActionBlock);
        let pass_att = req_att
            .options
            .iter()
            .position(|o| *o == Choice::Pass)
            .expect("pass attempt");
        assert!(is_rare_action(&eb, &req_att, pass_att));

        // 3. ActionWouldBeSuccessful vampire ability tags Pass symmetrically.
        let req_ws = DecisionRequest::new(
            SeatId(0),
            WindowLabel::ActionWouldBeSuccessful,
            vec![
                Choice::UseAbility {
                    source: AbilitySource::Vampire(a),
                    ability: 0,
                    actor: Some(a),
                    target: Target::None,
                },
                Choice::Pass,
            ],
        );
        assert!(is_rare_action(&eb, &req_ws, 0));
        assert!(is_rare_action(&eb, &req_ws, 1));

        // 4. Both-polarity targeted master tags both own and opponent targets.
        let mut ep = Engine::bare(2);
        let own_m = ep.add_minion(SeatId(0), find_card("Anson"), 6, false);
        let opp_m = ep.add_minion(SeatId(1), find_card("Madison"), 6, false);
        ep.state.seats[0].hand.push(find_library("Fame"));
        let req_pol = DecisionRequest::new(
            SeatId(0),
            WindowLabel::MasterPhase,
            vec![
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::Minion(own_m),
                },
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::Minion(opp_m),
                },
                Choice::Pass,
            ],
        );
        assert!(is_rare_action(&ep, &req_pol, 1));
        assert!(is_rare_action(&ep, &req_pol, 2));

        // 5. DiscardPhase Event play tags both Play and Pass symmetrically.
        let mut e_ev = Engine::bare(2);
        e_ev.add_minion(SeatId(0), find_card("Anson"), 6, false);
        e_ev.state.seats[0].hand = vec![find_library("Bitter and Sweet Story, The")].into();
        let req_ev = DecisionRequest::new(
            SeatId(0),
            WindowLabel::DiscardPhase,
            vec![
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::None,
                },
                Choice::Pass,
            ],
        );
        assert!(is_rare_action(&e_ev, &req_ev, 0));
        assert!(is_rare_action(&e_ev, &req_ev, 1));
        let req_disc = DecisionRequest::new(
            SeatId(0),
            WindowLabel::DiscardPhase,
            vec![Choice::Discard(0), Choice::Pass],
        );
        assert!(!is_rare_action(&e_ev, &req_disc, 0));

        // 6. Dup-only Transfer and paid uncontrolled plays tag symmetrically;
        //    both-legal offers and free location abilities stay untagged.
        let mut e_dup = Engine::bare(2);
        let anson_id = find_card("Anson");
        let arika_id = find_card("Arika");
        e_dup.add_minion(SeatId(0), anson_id, 6, false);
        e_dup.state.seats[0].uncontrolled = vec![zvtes::state::UncontrolledSlot {
            card: anson_id,
            copy: zvtes::copies::Untracked(zvtes::copies::CopyId::NONE),
            counters: 0,
            banished: None,
        }];
        let req_dup_tx = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![Choice::Transfer { slot: 0 }, Choice::Pass],
        );
        assert!(is_rare_action(&e_dup, &req_dup_tx, 0));
        assert!(is_rare_action(&e_dup, &req_dup_tx, 1));
        e_dup.state.seats[0].hand = vec![find_library("Zillah's Valley")].into();
        let req_dup_play = DecisionRequest::new(
            SeatId(0),
            WindowLabel::MasterPhase,
            vec![
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::Uncontrolled(0),
                },
                Choice::Pass,
            ],
        );
        assert!(is_rare_action(&e_dup, &req_dup_play, 0));
        assert!(is_rare_action(&e_dup, &req_dup_play, 1));
        let free_loc = zvtes::state::CardId(e_dup.state.cards.len() as u32);
        e_dup.state.cards.push(zvtes::state::CardInPlay::entering(
            find_library("Powerbase: Montreal"),
            zvtes::copies::CopyId::NONE,
            SeatId(0),
            None,
            0,
        ));
        let req_free = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![
                Choice::UseAbility {
                    source: AbilitySource::Card(free_loc),
                    ability: 0,
                    actor: None,
                    target: Target::Uncontrolled(0),
                },
                Choice::Pass,
            ],
        );
        assert!(!is_rare_action(&e_dup, &req_free, 0));
        e_dup.state.seats[0]
            .uncontrolled
            .push(zvtes::state::UncontrolledSlot {
                card: arika_id,
                copy: zvtes::copies::Untracked(zvtes::copies::CopyId::NONE),
                counters: 0,
                banished: None,
            });
        let req_both_tx = DecisionRequest::new(
            SeatId(0),
            WindowLabel::InfluenceTransfers,
            vec![
                Choice::Transfer { slot: 0 },
                Choice::Transfer { slot: 1 },
                Choice::Pass,
            ],
        );
        assert!(!is_rare_action(&e_dup, &req_both_tx, 0));
        let req_both_play = DecisionRequest::new(
            SeatId(0),
            WindowLabel::MasterPhase,
            vec![
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::Uncontrolled(0),
                },
                Choice::Play {
                    card: 0,
                    mode: 0,
                    actor: None,
                    target: Target::Uncontrolled(1),
                },
                Choice::Pass,
            ],
        );
        assert!(!is_rare_action(&e_dup, &req_both_play, 0));
    }
}
