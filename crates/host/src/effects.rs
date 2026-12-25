//! Curated option effects (`zvtes_api::option::Effect`,
//! docs/protocol.md §7): maps engine `Effect`s to kind, amount, and
//! target, with every untold variant listed explicitly by family.

use zvtes::cards::Effect as E;
use zvtes::combat::Range as R;
use zvtes::crypt::CRYPT;
use zvtes_api::ids::{KrcgId, Range, Role, Zone};
use zvtes_api::option::{Effect, EffectKind as K, On, When};

use crate::view::{action_kind, strike};

/// Whom the option's effects name: its target, the card's minion, the
/// minion taking it, the card itself (wire copies, when known).
#[derive(Clone, Copy, Default)]
pub struct Whom {
    pub target: Option<u32>,
    pub host: Option<u32>,
    pub actor: Option<u32>,
    pub card: Option<u32>,
    /// The card played's id: what it puts on its target.
    pub id: Option<KrcgId>,
}

fn of(kind: K) -> Effect {
    Effect::new(kind)
}

fn n(kind: K, n: i32) -> Effect {
    Effect {
        n: Some(n),
        ..of(kind)
    }
}

fn detail(mut e: Effect, d: &str) -> Effect {
    e.detail = Some(d.into());
    e
}

fn cost(mut e: Effect) -> Effect {
    e.cost = true;
    e
}

fn x(mut e: Effect) -> Effect {
    e.x = true;
    e
}

/// Curated effects for a mode or ability, tagging target effects with
/// any clan/kind filter required on the target and reflecting terms costs.
pub fn mode(m: &zvtes::cards::ModeDef, whom: Whom) -> Vec<Effect> {
    use zvtes::cards::{CardFilter, Modifier, Requirement as Q, Terms};
    use zvtes::library::CardType;
    let mut out = curated(m.effects, whom);
    if m.effects
        .contains(&E::Layer(Modifier::FirstChosenDoesNotUnlock))
    {
        out.push(Effect {
            on: Some(On::Target),
            copy: whom.target,
            role: Some(Role::DoesNotUnlock),
            ..of(K::Role)
        });
    }
    let stores_picked = m.effects.contains(&E::StorePickedFromHand)
        || m.effects.contains(&E::StorePickedOnHost)
        || m.effects.contains(&E::SwapPickedWithStored);
    if let Some(terms) = m.terms {
        let extra = match terms {
            Terms::Discard { n: v, .. } if !stores_picked => {
                Some(cost(n(K::Discard, i32::from(v))))
            }
            Terms::DiscardAny { .. } if !stores_picked => Some(cost(x(of(K::Discard)))),
            Terms::VampireToHoldTarget { .. } => Some(detail(of(K::Move), "card_to_vampire")),
            Terms::CombatPlayedAshCard | Terms::ActionCombatPlayedAshCard => Some(Effect {
                to: Some(Zone::Hand),
                ..detail(of(K::Move), "from_ash_heap")
            }),
            _ => None,
        };
        if let Some(f) = extra {
            if f.cost {
                let pos = out.iter().take_while(|e| e.cost).count();
                out.insert(pos, f);
            } else {
                out.push(f);
            }
        }
    }
    let filter = m.target.map_or(&[][..], |t| t.filter);
    let clan = filter.iter().find_map(|r| match r {
        Q::TargetClan(c) => Some(crate::view::snake(c)),
        _ => None,
    });
    let target_tag = filter.iter().find_map(|r| match r {
        Q::TargetCard(CardFilter::Type(CardType::Retainer)) => Some("retainer"),
        Q::TargetAlly => Some("ally"),
        Q::TargetInTorpor => Some("in_torpor"),
        Q::TargetIsHost => Some("host"),
        _ => None,
    });
    for e in out.iter_mut().filter(|e| e.on == Some(On::Target)) {
        e.clan = e.clan.take().or_else(|| clan.clone());
        if e.detail.is_none() {
            if let Some(tag) = target_tag {
                e.detail = Some(tag.into());
            }
        }
    }
    out
}

/// The wire's range.
pub(crate) fn range(r: R) -> Range {
    match r {
        R::Close => Range::Close,
        R::Long => Range::Long,
    }
}

/// The range a maneuver moves to from `r`.
pub(crate) fn away(r: R) -> R {
    match r {
        R::Close => R::Long,
        R::Long => R::Close,
    }
}

/// Each maneuver among `effects` named with the range it moves to; an
/// optional one moves nothing yet.
pub(crate) fn maneuver_to(effects: &mut [Effect], to: R) {
    for e in effects
        .iter_mut()
        .filter(|e| e.kind == K::Maneuver && e.detail.is_none())
    {
        e.range = Some(range(to));
    }
}

/// The effects of `effects`, in order.
pub fn curated(effects: &[E], whom: Whom) -> Vec<Effect> {
    let mut out = Vec::new();
    for e in effects {
        add(e, whom, None, &mut out);
    }
    out
}

fn add(e: &E, w: Whom, when: Option<When>, out: &mut Vec<Effect>) {
    let i = |v: u8| i32::from(v);
    let on = |mut e: Effect, on: On| {
        e.copy = match on {
            On::Target | On::Uncontrolled => w.target,
            On::Host => w.host,
            On::Actor => w.actor,
            On::Card => w.card,
            _ => None,
        };
        e.on = Some(on);
        e
    };
    let mut push = |mut e: Effect| {
        e.when = e.when.or(when);
        out.push(e);
    };
    match *e {
        E::IfBleedSuccessful(then) => {
            for t in then {
                add(t, w, Some(When::BleedSuccessful), out);
            }
        }
        E::DeclareAction(k) => push(Effect {
            action: Some(action_kind(k)),
            ..of(K::Action)
        }),
        E::SpendTransfers(v) => push(cost(n(K::Transfers, -i(v)))),
        E::GainTransfers(v) => push(n(K::Transfers, i(v))),
        E::PayPool(v) => push(cost(n(K::Pool, -i(v)))),
        E::PayPoolToCardController(v) | E::GivePoolToTargetController(v) => {
            push(cost(detail(n(K::Pool, -i(v)), "to_controller")))
        }
        E::PayPoolX => push(cost(x(n(K::Pool, -1)))),
        E::ReduceBleedForPoolX { .. } => push(x(n(K::Pool, -1))),
        E::BurnPool(v) => push(n(K::Pool, -i(v))),
        E::GainPool(v) | E::GainPoolIfReadyClan { n: v, .. } => push(n(K::Pool, i(v))),
        E::DrawIfReferendumPasses => push(detail(n(K::Draw, 1), "if_passed")),
        E::PoolIfSuccessful(v) => push(Effect {
            when: Some(When::Successful),
            ..n(K::Pool, i(v))
        }),
        E::PayBlood(v) => push(cost(on(n(K::Blood, -i(v)), On::Host))),
        E::PayBloodPerCounter => push(cost(detail(on(of(K::Blood), On::Host), "per_counter"))),
        E::HostBurnBlood(v) => push(on(n(K::Blood, -i(v)), On::Host)),
        E::AddHostBlood(v) => push(on(n(K::Blood, i(v)), On::Host)),
        E::HostBloodToPool(v) => push(detail(on(n(K::Blood, -i(v)), On::Host), "to_pool")),
        E::PoolToHostBlood(v) => push(detail(on(n(K::Blood, i(v)), On::Host), "from_pool")),
        E::BloodToTarget(v) | E::BloodToTargets(v) => push(on(n(K::Blood, i(v)), On::Target)),
        E::BloodToOwnVampires { n: v, .. } => push(detail(n(K::Blood, i(v)), "each_vampire")),
        E::BloodToUncontrolledTarget(v) => push(on(n(K::Blood, i(v)), On::Uncontrolled)),
        E::TargetSeatBurnsPool(v) => push(on(n(K::Pool, -i(v)), On::Target)),
        E::PoolToUncontrolledTarget(v) => push(detail(
            on(n(K::Counters, i(v)), On::Uncontrolled),
            "from_pool",
        )),
        E::BurnConviction(v) => push(cost(detail(on(n(K::Burn, i(v)), On::Host), "conviction"))),
        E::BurnTargetConviction(v) => {
            push(cost(detail(on(n(K::Burn, i(v)), On::Target), "conviction")))
        }
        E::PayConviction => push(cost(detail(on(n(K::Burn, 1), On::Actor), "conviction"))),
        E::TargetBurnsBlood(v) => push(on(n(K::Blood, -i(v)), On::Target)),
        E::TargetCardHostBurnsBlood(v) => {
            push(detail(on(n(K::Blood, -i(v)), On::Target), "target_host"))
        }
        E::ReadyVampiresOfTargetSeatBurnBlood(v) => {
            push(detail(on(n(K::Blood, -i(v)), On::Target), "each_ready_vampire"))
        }
        E::TargetBloodToPool(v) => push(detail(on(n(K::Blood, -i(v)), On::Target), "to_pool")),
        E::PoolToTargetBlood(v) => push(detail(on(n(K::Blood, i(v)), On::Target), "from_pool")),
        E::HostBloodToTarget(v) => push(detail(on(n(K::Blood, i(v)), On::Target), "from_host")),
        E::HostBloodToUncontrolledTarget(v) => {
            push(detail(on(n(K::Blood, i(v)), On::Uncontrolled), "from_host"))
        }
        E::TargetBloodToHost(v) => push(detail(on(n(K::Blood, i(v)), On::Host), "from_target")),
        E::ActorBloodToTarget(v) => push(detail(on(n(K::Blood, i(v)), On::Target), "from_actor")),
        E::GraftOnTarget => push(detail(on(n(K::Counters, 1), On::Target), "graft")),
        E::StealTargetVampire => push(detail(on(of(K::Steal), On::Target), "vampire")),
        E::StealHost | E::StealHostToReady => push(detail(on(of(K::Steal), On::Host), "vampire")),
        E::CastTargetVotes(favor) | E::ChangeTargetVotes(favor) => push(Effect {
            favor: Some(favor),
            ..on(of(K::Votes), On::Target)
        }),
        E::CastChosenVotes(favor) => push(Effect {
            favor: Some(favor),
            ..detail(on(of(K::Votes), On::Chosen), "cast")
        }),
        E::ChangeChosenVotes(favor) => push(Effect {
            favor: Some(favor),
            ..detail(on(of(K::Votes), On::Chosen), "change")
        }),
        E::StealBloodToHostX => push(detail(x(on(n(K::Blood, 1), On::Host)), "from_target")),
        E::StealBloodFromTarget(v) => push(on(n(K::Steal, i(v)), On::Target)),
        E::StealPoolFromTarget(v) => push(detail(on(n(K::Steal, i(v)), On::Target), "pool")),
        E::AshCardOfToHand(_) => push(Effect {
            to: Some(zvtes_api::ids::Zone::Hand),
            ..detail(of(K::Move), "political_from_ash_heap")
        }),
        E::ActionCardToHand => push(Effect {
            to: Some(zvtes_api::ids::Zone::Hand),
            ..detail(of(K::Move), "action_card")
        }),
        E::BloodToActing(v) => push(on(n(K::Blood, i(v)), On::Acting)),
        E::ActingBurnsBlood(v) => push(on(n(K::Blood, -i(v)), On::Acting)),
        E::DamageActing(v) | E::UnpreventableDamageActing(v) => {
            push(on(n(K::Damage, i(v)), On::Acting))
        }
        E::TargetInterceptThisAction(v) => {
            push(on(n(K::Intercept, i32::from(v)), On::Target))
        }
        E::DamageActingAndBlocker(v) => {
            push(detail(on(n(K::Damage, i(v)), On::Acting), "and_blocker"))
        }
        E::DamageActingAndRetainers(v) => {
            push(detail(on(n(K::Damage, i(v)), On::Acting), "and_retainers"))
        }
        E::BloodToChosen(v) | E::HuntingGroundBlood(v) => push(on(n(K::Blood, i(v)), On::Chosen)),
        E::ChosenBurnsBlood(v) => push(on(n(K::Blood, -i(v)), On::Chosen)),
        E::BloodToTargetToStart(_) => push(detail(on(of(K::Blood), On::Target), "to_start")),
        E::BloodPerHostage => push(detail(n(K::Blood, 1), "per_hostage")),
        E::HuntingGroundTwoOldest => push(detail(n(K::Blood, 1), "two_oldest")),
        E::BloodToCard(v) => push(on(n(K::Blood, i(v)), On::Card)),
        E::EatAshAlly { blood, unlock } => push(detail(
            on(n(K::Blood, i(blood)), On::Host),
            if unlock {
                "ash_ally_unlock"
            } else {
                "ash_ally"
            },
        )),
        E::EatAshAllyToTarget(v) => push(detail(on(n(K::Life, i(v)), On::Target), "ash_ally")),
        E::BurnOwnLife(v) => push(on(n(K::Life, -i(v)), On::Host)),
        E::HuntingGroundLife(v) => push(on(n(K::Life, i(v)), On::Chosen)),
        E::TargetBurnLife(v) => push(on(n(K::Life, -i(v)), On::Target)),
        E::CounterToTargetBlood => push(detail(on(n(K::Blood, 1), On::Target), "from_counter")),
        E::CounterToPool | E::TargetCardCounterToPool => {
            push(detail(n(K::Pool, 1), "from_counter"))
        }
        E::CountersToPool => push(detail(of(K::Pool), "all_counters")),
        E::BurnSelf | E::BurnSource => push(on(of(K::Burn), On::Card)),
        E::BurnTargetCard => push(detail(on(of(K::Burn), On::Target), "card")),
        E::BurnAllBoons => push(detail(of(K::Burn), "all_boons")),
        E::BurnTargetMinion | E::StealReplacedByBurnNow(_) => push(on(of(K::Burn), On::Target)),
        E::BurnChosenMinion => push(on(of(K::Burn), On::Chosen)),
        E::BurnChosenCard => push(detail(on(of(K::Burn), On::Chosen), "card")),
        E::TargetLosesTitle => push(detail(on(of(K::Burn), On::Target), "title")),
        E::PlayerBurnsPool(v) | E::BurnOwnPool(v) => push(n(K::Pool, -i(v))),
        E::ActorGainsBlood(v) => push(n(K::Blood, i(v))),
        E::BurnPreyAllyUpToBleed => push(detail(of(K::Burn), "prey_ally")),
        E::ActingBurnsOrFails { n: v, .. } => push(detail(n(K::Fails, i(v)), "unless_blood")),
        E::FollowActing { .. } => push(detail(of(K::Lock), "enters_combat")),
        E::LockOtherAnarch => push(detail(of(K::Lock), "other_anarch")),
        E::BurnHalfPreySlot => push(detail(of(K::Blood), "half_of_prey_slot")),
        E::MergeWithAdvanced => push(detail(of(K::Move), "merge_advanced")),
        E::SplitBloodGain => push(detail(n(K::Blood, 1), "split_gain")),
        E::ClanCoalition(..) => push(detail(n(K::Votes, 1), "coalition")),
        E::ChooseBlindSpot | E::DirectedAtSourceController | E::ChooseCardCircle => {}
        E::AddStealth(v) => push(n(K::Stealth, i(v))),
        E::ReduceStealth(v) => push(n(K::Stealth, -i(v))),
        E::HuntStealthUntilUnlock(v) => push(detail(n(K::Stealth, i(v)), "on_hunts")),
        E::StealthOnNextAction(v) => push(detail(n(K::Stealth, i(v)), "next_action")),
        E::AddIntercept(v) => push(n(K::Intercept, i(v))),
        E::AttemptingIntercept(v) | E::AttemptingVampireIntercept(v) => {
            push(n(K::Intercept, i32::from(v)))
        }
        E::AttemptingInterceptX => push(x(n(K::Intercept, 1))),
        E::Strike(k) | E::CommittedStrike(k) => push(Effect {
            strike: Some(strike(k, None)),
            ..of(K::Strike)
        }),
        E::CommitStrike | E::CommitStrikeOf(_) => push(detail(of(K::Strike), "commit")),
        E::WeaponStrikePlus(v) | E::CommittedWeaponStrikePlus(v) => {
            push(detail(n(K::Damage, i(v)), "weapon_strike"))
        }
        E::DamageTarget(v) | E::UnpreventableDamageTarget(v) | E::DamageTargets(v) => {
            push(on(n(K::Damage, i(v)), On::Target))
        }
        E::AggravatedDamageTarget(v) => {
            push(detail(on(n(K::Damage, i(v)), On::Target), "aggravated"))
        }
        E::DamageOpponentByStrength => push(detail(of(K::Damage), "opponent_strength")),
        E::InflictExtraDamage(v) => push(detail(n(K::Damage, i(v)), "after_prevention")),
        E::EnvironmentalDamage { n: v, .. }
        | E::EnvironmentalDamageThisRound(v)
        | E::EnvironmentalDamageWhileTarget(v) => push(detail(n(K::Damage, i(v)), "environmental")),
        E::StrengthThisRound(v) => push(detail(n(K::Strength, i(v)), "this_round")),
        E::StrengthThisCombat(v) => push(n(K::Strength, i(v))),
        E::StrengthGrowingThisCombat(v) => push(detail(n(K::Strength, i(v)), "growing")),
        E::Prevent(v) => push(n(K::Prevent, i(v))),
        E::PreventGunStrikeAllowance(v) => push(detail(n(K::Prevent, i(v)), "guns")),
        E::PreventMeleeWeaponStrike(v) => push(detail(n(K::Prevent, i(v)), "melee_weapon_strike")),
        E::PreventNonGun(v) => push(detail(n(K::Prevent, i(v)), "not_guns")),
        E::PreventNonAggravated(v) => push(detail(n(K::Prevent, i(v)), "non_aggravated")),
        E::PreventAggravated(v) => push(detail(n(K::Prevent, i(v)), "aggravated")),
        E::PreventXPlus(v) => push(detail(n(K::Prevent, i(v)), "x_plus")),
        E::PreventThisRound(v) => push(detail(n(K::Prevent, i(v)), "this_round")),
        E::PreventEachRound(v) => push(detail(n(K::Prevent, i(v)), "each_round")),
        E::PreventStrikeEachRound(v) => push(detail(n(K::Prevent, i(v)), "strike_each_round")),
        E::StrengthThisCombatPerX(v) => push(detail(n(K::Strength, i(v)), "per_x")),
        E::PreventRetainerDamageThisRound(v) => push(detail(n(K::Prevent, i(v)), "retainers")),
        E::PreventOnTarget(v) => push(on(n(K::Prevent, i(v)), On::Target)),
        E::PreventOnTargetXPlus(v) => push(on(detail(n(K::Prevent, i(v)), "x_plus"), On::Target)),
        E::PreventNonAggravatedOnTarget(v) => push(on(
            detail(n(K::Prevent, i(v)), "non_aggravated"),
            On::Target,
        )),
        E::PreventStrikeDamage | E::PreventOpposingStrikesThisRound => {
            push(detail(of(K::Prevent), "strike_all"))
        }
        E::GuardNextHandOrMeleeStrike(v) => push(detail(n(K::Prevent, i(v)), "strike")),
        E::PreventStrike { n: v, aggravated } => push(detail(
            n(K::Prevent, i(v)),
            if aggravated {
                "strike"
            } else {
                "strike_non_aggravated"
            },
        )),
        E::ImmuneStrikeNonAggravated => push(detail(of(K::Immune), "strike")),
        E::PreventStrikeAggravated => push(detail(of(K::Prevent), "strike")),
        E::ImmuneAggravatedThisRound => push(detail(of(K::Immune), "this_round")),
        E::EndPressEachRoundThisCombat => push(detail(of(K::Press), "each_round")),
        E::ImmuneEffectNonAggravated => push(detail(of(K::Immune), "effects")),
        E::Press | E::OptionalPress => push(of(K::Press)),
        E::ContinuePressForOwnCombatant => push(detail(of(K::Press), "continue")),
        E::Maneuver => push(of(K::Maneuver)),
        // Banked, taken later either way: no range of its own.
        E::OptionalManeuver => push(detail(of(K::Maneuver), "optional")),
        E::SetRange(r) => push(Effect {
            range: Some(range(r)),
            ..of(K::Range)
        }),
        E::EndCombat => push(of(K::EndCombat)),
        E::EnterCombatWithTarget => push(on(of(K::EnterCombat), On::Target)),
        E::PutOnTarget => push(Effect {
            card: w.id,
            to: Some(Zone::InPlay),
            ..on(of(K::Move), On::Target)
        }),
        E::UnlockActor | E::UnlockHost | E::UnlockSelf => push(on(of(K::Unlock), On::Host)),
        E::UnlockTarget => push(on(of(K::Unlock), On::Target)),
        E::UnlockActing => push(on(of(K::Unlock), On::Acting)),
        E::UnlockActingIfSuccessful(_) => push(Effect {
            when: Some(When::Successful),
            ..on(of(K::Unlock), On::Acting)
        }),
        E::HostBurnBloodToUnlock => push(detail(on(of(K::Unlock), On::Host), "burn_blood")),
        E::TargetBurnsBloodToUnlock => push(detail(on(of(K::Unlock), On::Target), "burn_blood")),
        E::LockHost => push(on(of(K::Lock), On::Host)),
        E::LockTarget => push(on(of(K::Lock), On::Target)),
        E::LockPreyVampires(v) => push(on(n(K::Lock, i(v)), On::Prey)),
        E::ActionFails => push(detail(of(K::Fails), "action")),
        E::FailReferendum => push(detail(of(K::Fails), "referendum")),
        E::CancelPlayed { .. } => push(of(K::Cancel)),
        E::TargetLeavesTorpor | E::TargetsLeaveTorpor => {
            push(detail(on(of(K::Move), On::Target), "leaves_torpor"))
        }
        E::TargetLeavesIncapacitated => {
            push(detail(on(of(K::Move), On::Target), "leaves_incapacitated"))
        }
        E::GiveToPrey => push(detail(on(of(K::Move), On::Prey), "give")),
        E::StoreFromPreyAsh => push(detail(on(of(K::Move), On::Prey), "from_ash_heap")),
        E::CryptNamedToUncontrolled(name) => push(Effect {
            card: CRYPT.iter().find(|c| c.name == name).map(|c| c.id),
            to: Some(zvtes_api::ids::Zone::Uncontrolled),
            ..of(K::Move)
        }),
        E::AddVotes(v) => push(n(K::Votes, i(v))),
        E::AddVotesAgainst(v) => push(Effect {
            favor: Some(false),
            ..n(K::Votes, i(v))
        }),
        E::MethuselahVotes { n: v, favor } | E::PlayerVotes { n: v, favor } => push(Effect {
            favor: Some(favor),
            ..n(K::Votes, i(v))
        }),
        E::MethuselahVotesX { per, favor } => push(Effect {
            favor: Some(favor),
            ..x(n(K::Votes, i(per)))
        }),
        E::NonCamarillaVotesMinus(v) => push(detail(n(K::Votes, -i(v)), "non_camarilla")),
        E::TargetVotesPerCounter => push(detail(n(K::Votes, 1), "per_counter")),
        E::TargetVotes(v) => push(on(n(K::Votes, i(v)), On::Target)),
        E::BurnBledLibraryTop(v) => push(detail(n(K::Burn, i(v)), "library_top")),
        E::CallReferendum(_) => push(of(K::Referendum)),
        E::GrantDiscardAction { .. } => push(detail(n(K::Action, 1), "discard_phase")),
        E::SpendMasterPhaseAction => push(cost(detail(n(K::Action, -1), "master_phase"))),
        E::HuntAction => push(of(K::Hunt)),
        E::HandSizeBonusUntilEndOfTurn(v) => push(n(K::HandSize, i(v))),
        E::SearchEquip(_)
        | E::SearchEquipFree(_)
        | E::SearchEquipForTarget
        | E::SearchEquipOntoTarget(_) => push(detail(of(K::Search), "equipment")),
        E::DrawThenBottom => push(detail(of(K::Draw), "then_bottom")),
        E::DrawCryptThenRemove => push(detail(of(K::Draw), "crypt_then_remove")),
        E::DrawCryptBloodIfBlackHand(v) => push(detail(n(K::Draw, i(v)), "crypt_black_hand")),
        E::HandToBottomX => push(Effect {
            to: Some(zvtes_api::ids::Zone::Library),
            ..detail(x(of(K::Move)), "hand_to_bottom")
        }),
        // Vampire ability cost: remove top crypt card.
        E::RemoveCryptTop => push(cost(Effect {
            to: Some(zvtes_api::ids::Zone::Removed),
            ..detail(of(K::Move), "crypt_top")
        })),
        E::DrawThenDiscardDown(v) => push(detail(n(K::Draw, i(v)), "then_discard_down")),
        E::BleedMod { n: v, .. } => push(n(K::Bleed, i(v))),
        E::ReduceBleedX => push(x(n(K::Bleed, -1))),
        E::RemoveCounter(v) => push(on(n(K::Counters, -i(v)), On::Card)),
        E::RemoveCountersX => push(x(on(n(K::Counters, -1), On::Card))),
        E::AddCounter(v) | E::AddCounterIfHeldVampire(v) => push(on(n(K::Counters, i(v)), On::Card)),
        E::AddCountersPerX(v) => push(x(on(n(K::Counters, i(v)), On::Card))),
        E::AddCounterBelow(_) => push(on(n(K::Counters, 1), On::Card)),
        E::PoolToCounterPlusBank { pool, .. } => {
            push(detail(on(n(K::Counters, i(pool)), On::Card), "bank"))
        }
        E::PoolToCounter(v) => push(detail(on(n(K::Counters, i(v)), On::Card), "from_pool")),
        E::PreyPoolToCounter(v) => {
            push(detail(on(n(K::Counters, i(v)), On::Card), "from_prey_pool"))
        }
        E::PayActionWithCountersX => push(cost(x(on(n(K::Counters, -1), On::Card)))),
        E::CounterToTarget(_) => push(on(n(K::Counters, 1), On::Target)),
        E::CountersToUncontrolledTarget => push(on(of(K::Counters), On::Uncontrolled)),
        E::CountersXToUncontrolledTarget => push(x(on(n(K::Counters, 1), On::Uncontrolled))),
        E::ReduceActionBlood(v) => push(detail(n(K::Cost, -i(v)), "blood")),
        E::ReduceActionCost(v) => push(n(K::Cost, -i(v))),
        E::CoagulateFromPicks { prevent: true } => push(x(of(K::Prevent))),
        E::FleshOfMarble { aggravated } => push(detail(
            of(K::Prevent),
            if aggravated {
                "beyond_first"
            } else {
                "beyond_first_non_aggravated"
            },
        )),
        // Costs and prefixes on abilities and plays.
        E::LockSelf => push(cost(on(of(K::Lock), On::Card))),
        E::LockActor => push(cost(on(of(K::Lock), On::Actor))),
        E::LockActorHeld(_, v) | E::LockHostHeld(_, v) => {
            push(cost(detail(n(K::Lock, i(v)), "held")))
        }
        E::LockActorHeldX(_) | E::LockHostHeldX(_) => {
            push(cost(detail(x(of(K::Lock)), "held")))
        }
        E::BurnEdge => push(cost(detail(of(K::Burn), "edge"))),
        E::BurnActorBlood(v) => push(cost(on(n(K::Blood, -i(v)), On::Actor))),
        E::ActorBurnsBloodX => push(cost(x(on(n(K::Blood, -1), On::Actor)))),
        E::ActorBurnsBloodXPlus(v) => {
            push(cost(detail(x(on(n(K::Blood, -i(v)), On::Actor)), "x_plus")))
        }
        E::PayLife(v) => push(cost(on(n(K::Life, -i(v)), On::Host))),
        E::SpendDiscardPhaseAction => push(cost(detail(n(K::Action, -1), "discard_phase"))),
        E::SpendOutOfTurnMaster => push(cost(detail(n(K::Action, -1), "out_of_turn_master"))),
        E::RemoveAllSourceCounters => push(cost(detail(on(of(K::Counters), On::Card), "remove_all"))),
        E::RemoveOwnAshCards(v) => push(cost(Effect {
            to: Some(Zone::Removed),
            ..detail(n(K::Move, i(v)), "from_ash_heap")
        })),
        E::OwnClanBurnsBlood(_) => push(cost(detail(n(K::Blood, -1), "own_clan"))),
        E::ShuffleHostIntoLibrary => push(cost(Effect {
            to: Some(Zone::Library),
            ..on(of(K::Move), On::Host)
        })),
        // Ability and shared effects.
        E::AdditionalStrikes { n: v, .. } => push(detail(n(K::Strike, i(v)), "additional")),
        E::EquipNamed => push(detail(of(K::Move), "equip_from_hand")),
        E::EmployNamed => push(detail(of(K::Move), "employ_from_hand")),
        E::EquipStored(idx) => push(detail(n(K::Move, i(idx)), "equip_stored")),
        E::LookAtLibraryTop { n: v, .. } | E::LookAtBledLibraryTop(v) => {
            push(detail(n(K::Search, i(v)), "library_top"))
        }
        E::LookTopRevealIfNoDisciplineMayPeek => push(detail(n(K::Search, 1), "library_top")),
        E::LookAtRandomPreyHandCard { .. }
        | E::LookAtRandomPredatorHandMayExchange
        | E::PeekHand
        | E::PeekCardControllersHand
        | E::PeekHostControllersHand
        | E::PeekOpponentControllersHand
        | E::PeekActingControllersHand
        | E::PeekHandsOfReadyClan(_) => push(detail(of(K::Search), "peek_hand")),
        E::LookAtPreyUncontrolled => push(detail(of(K::Search), "peek_uncontrolled")),
        E::SearchLibraryToHand { .. } => push(detail(of(K::Search), "library")),
        E::SearchDisciplineMaster { .. } => push(detail(of(K::Search), "discipline_master")),
        E::SearchEmploy { .. } => push(detail(of(K::Search), "employ")),
        E::ReorderTopOfLibrary { n: v, .. } => push(detail(n(K::Move, i(v)), "reorder_library_top")),
        E::RevealTopCard { .. } | E::RevealCryptTopVoteIfOlder => {
            push(detail(of(K::Search), "reveal_top"))
        }
        E::ChooseTargetByAbility => push(detail(on(of(K::Role), On::Target), "chosen_for_card")),
        E::LookAtLibraryTopPerGehenna => push(detail(of(K::Search), "library_top_per_gehenna")),
        E::TargetCounter(_) => push(detail(on(n(K::Counters, 1), On::Target), "counter")),
        E::BurnActorSeduction => push(detail(on(n(K::Counters, -1), On::Actor), "seduction")),
        E::GainTitle(t) => push(detail(of(K::Role), title_detail(t))),
        E::TargetGetsTitle(t) => push(detail(on(of(K::Role), On::Target), title_detail(t))),
        E::AggravatedToNormal(v) | E::AggravatedPointsAsNormal(v) => {
            push(detail(n(K::Prevent, i(v)), "aggravated_to_normal"))
        }
        E::HealAggravatedForBlood(v) => {
            push(detail(on(n(K::Prevent, i(v)), On::Host), "heal_aggravated"))
        }
        E::MendOwnCombatant { aggravated } => push(detail(
            of(K::Prevent),
            if aggravated {
                "mend_aggravated"
            } else {
                "mend_damage"
            },
        )),
        E::AddVotesX => push(x(n(K::Votes, 1))),
        E::GrantVotes(_) => push(detail(of(K::Votes), "grant")),
        E::HostVotes(v) => push(on(n(K::Votes, i(v)), On::Host)),
        E::MethuselahVotesPerReadyClan { favor, .. } => push(Effect {
            favor: Some(favor),
            ..detail(of(K::Votes), "per_ready_clan")
        }),
        E::Abstain { .. } => push(detail(of(K::Votes), "abstain")),
        E::CancelChosenVotes => push(detail(of(K::Cancel), "votes")),
        E::ToggleLockTarget => push(detail(on(of(K::Lock), On::Target), "toggle")),
        E::CorruptTargetMinion => push(on(n(K::Corruption, 1), On::Target)),
        E::TaintTarget => push(detail(on(of(K::Counters), On::Target), "taint")),
        E::ActorBecomesClan(c) => push(Effect {
            clan: Some(crate::view::snake(c)),
            ..detail(on(of(K::Role), On::Actor), "clan")
        }),
        E::TargetBecomesSect(_) => push(detail(on(of(K::Role), On::Target), "sect")),
        E::GainMasterPhaseAction => push(detail(n(K::Action, 1), "master_phase")),
        E::ReduceBleed(v) => push(n(K::Bleed, -i(v))),
        E::BleedModX { .. } => push(x(n(K::Bleed, 1))),
        E::RedirectBleed => push(detail(of(K::Bleed), "redirect")),
        E::HostBleedThisTurn(v) => push(on(n(K::Bleed, i(v)), On::Host)),
        E::AddInterceptX => push(x(n(K::Intercept, 1))),
        E::TargetBurnsBloodForIntercept => {
            push(detail(on(of(K::Intercept), On::Target), "burn_blood"))
        }
        E::StorePickedFromHand => push(Effect {
            to: Some(Zone::Stored),
            ..detail(on(of(K::Move), On::Card), "store_from_hand")
        }),
        E::StorePickedOnHost => push(Effect {
            to: Some(Zone::Stored),
            ..detail(on(of(K::Move), On::Host), "store_from_hand")
        }),
        E::StoreTopCards(v) => push(Effect {
            to: Some(Zone::Stored),
            ..detail(n(K::Move, i(v)), "store_top")
        }),
        E::StoreFromOwnAsh => push(Effect {
            to: Some(Zone::Stored),
            ..detail(of(K::Move), "from_ash_heap")
        }),
        E::SwapPickedWithStored => push(Effect {
            to: Some(Zone::Stored),
            ..detail(of(K::Move), "swap_stored")
        }),
        E::MoveBetweenVampires(_) => push(detail(of(K::Move), "between_vampires")),
        E::ReturnHost { unlocked } => push(detail(
            on(of(K::Move), On::Host),
            if unlocked {
                "return_unlocked"
            } else {
                "return_to_play"
            },
        )),
        E::OutOfPlayHostGainsBlood(v) => push(on(n(K::Blood, i(v)), On::Host)),
        E::CountersToHostBlood(v) => push(detail(on(n(K::Blood, i(v)), On::Host), "from_counter")),
        E::CountersToTargetBloodFed { all } => push(detail(
            on(of(K::Blood), On::Target),
            if all { "all_counters" } else { "from_counter" },
        )),
        E::AddCounterToTargetCard(v) => push(on(n(K::Counters, i(v)), On::Target)),
        E::GiveBloodToOwnAnarch => push(detail(n(K::Blood, 1), "own_anarch")),
        E::GiveBloodToOthers => push(detail(n(K::Blood, 1), "others")),
        E::CircleBloodMoves { .. } => push(detail(of(K::Blood), "circle_move")),
        E::TargetBloodToReadyOfClan { n: v, .. } => {
            push(detail(on(n(K::Blood, -i(v)), On::Target), "to_clan"))
        }
        E::GainConviction { .. } => push(detail(on(n(K::Counters, 1), On::Host), "conviction")),
        E::DamageActingNow(v) | E::UnpreventableDamageActingNow(v) => {
            push(on(n(K::Damage, i(v)), On::Acting))
        }
        E::DamageActingNowPerCounter => {
            push(detail(on(of(K::Damage), On::Acting), "per_counter"))
        }
        E::ActingMinionTakesDamage(v) => push(on(n(K::Damage, i(v)), On::Acting)),
        E::StealTargetAlly => push(detail(on(of(K::Steal), On::Target), "ally")),
        E::StealTargetCard => push(detail(on(of(K::Steal), On::Target), "card")),
        E::StealLocation => push(detail(on(of(K::Steal), On::Card), "location")),
        E::TakeControlOfHost => push(detail(on(of(K::Steal), On::Host), "control")),
        E::UserTakesThisCard => push(detail(on(of(K::Steal), On::Card), "take_control")),
        E::StealPoolFromBoonTarget => push(detail(of(K::Steal), "pool")),
        E::PreyBurnsPool(v) => push(on(n(K::Pool, -i(v)), On::Prey)),
        E::PreyUncontrolledBloodToPool(v) => {
            push(detail(on(n(K::Blood, -i(v)), On::Prey), "uncontrolled_to_pool"))
        }
        E::RemoveTargetForPool => push(detail(on(of(K::Move), On::Target), "remove_for_pool")),
        E::BurnPreyLibraryTop(v) => push(detail(on(n(K::Burn, i(v)), On::Prey), "library_top")),
        E::BurnTopCardByDiscipline { burn: v, .. } => {
            push(detail(n(K::Burn, i(v)), "library_top"))
        }
        E::BurnOwnLocationsForPool => push(detail(of(K::Burn), "own_locations_for_pool")),
        E::BurnCopiesYouControl => push(detail(of(K::Burn), "copies")),
        E::BurnUnlessControllerPays(v) => push(detail(n(K::Burn, i(v)), "unless_pool")),
        E::RemoveActorToBurnTarget => push(on(of(K::Burn), On::Target)),
        E::BurnedCardHostLosesBloodOrLife(v) => {
            push(detail(n(K::Blood, -i(v)), "host_burns"))
        }
        E::RemoveNamedFromPreyAsh { .. } => push(Effect {
            to: Some(Zone::Removed),
            ..detail(on(of(K::Move), On::Prey), "from_ash_heap")
        }),
        E::AshCardToLibraryBottom => push(Effect {
            to: Some(Zone::Library),
            ..detail(of(K::Move), "ash_to_bottom")
        }),
        E::AshToLibraryTop { n: v, .. } => push(Effect {
            to: Some(Zone::Library),
            ..detail(n(K::Move, i(v)), "ash_to_top")
        }),
        E::ActionCardToLibraryShuffled => push(Effect {
            to: Some(Zone::Library),
            ..detail(of(K::Move), "action_card")
        }),
        E::TargetSeatDiscardsAtRandom(v) => {
            push(detail(on(n(K::Discard, i(v)), On::Target), "at_random"))
        }
        E::ActingControllerDiscardsAtRandom => push(detail(x(of(K::Discard)), "at_random")),
        E::DiscardUpToFromTargetHand(v, _) => push(on(n(K::Discard, i(v)), On::Target)),
        E::DiscardRandomReplaceFromAsh => push(detail(of(K::Discard), "replace_from_ash")),
        E::Wake => push(detail(on(of(K::Unlock), On::Host), "wake")),
        E::EndBlockedAction => push(detail(of(K::Fails), "end_blocked_action")),
        E::ContinueAfterResolution => push(detail(of(K::Action), "continue_after_resolution")),
        E::TakeAnyAction | E::ActorTakesAnyAction => push(detail(of(K::Action), "any_action")),
        E::EndPressThisRound => push(detail(of(K::Press), "end")),
        E::TargetCombatManeuver => push(on(of(K::Maneuver), On::Target)),
        E::CloseEachRoundIfBlocked => push(Effect {
            range: Some(Range::Close),
            ..detail(of(K::Range), "each_round")
        }),
        E::AggravatedHands => push(detail(of(K::Strike), "aggravated_hands")),
        E::EnterCombatWithActing | E::YawpCourtCombat => push(of(K::EnterCombat)),
        E::RetainerUsesWeapon { .. } => push(detail(of(K::Strike), "retainer_weapon")),
        E::LoadGunFromStore => push(detail(of(K::Move), "load_gun")),
        E::PlayFirstLibraryAim => push(detail(of(K::Action), "play_library_aim")),
        E::HostLeavesTorpor => push(detail(on(of(K::Move), On::Host), "leaves_torpor")),
        E::ChosenUncontrolledToReady => push(Effect {
            to: Some(Zone::InPlay),
            ..detail(of(K::Move), "uncontrolled_to_ready")
        }),
        E::RaiseNamedAllyFromAsh(_) => push(Effect {
            to: Some(Zone::InPlay),
            ..detail(of(K::Move), "ally_from_ash")
        }),
        E::GhoulFromLibraryTop(_) => push(Effect {
            to: Some(Zone::InPlay),
            ..detail(of(K::Move), "ghoul_from_library")
        }),
        E::BurnCopiesToRepresentUncontrolled { .. } => push(Effect {
            to: Some(Zone::InPlay),
            ..detail(of(K::Move), "represent_uncontrolled")
        }),
        E::UnlockTargetCardBothSkipNext => push(on(of(K::Unlock), On::Target)),
        E::HuntBonusThisAction(v) => push(detail(n(K::Blood, i32::from(v)), "hunt_bonus")),
        E::StrengthThisRoundVotes => push(detail(of(K::Strength), "by_votes")),
        E::ActingBurnsXForStealthThisTurn => push(detail(x(of(K::Stealth)), "burn_blood")),
        E::NamedPaysForStealth(_) => push(detail(of(K::Stealth), "named_pays")),
        E::OthersHandSmallerIfSame(v) => push(detail(n(K::HandSize, -i(v)), "others_smaller")),
        E::DrawThenHandCardAway => push(detail(n(K::Draw, 1), "then_away")),
        E::MarkBleedToll => push(detail(of(K::Bleed), "toll")),
        E::MarkTargetCardThisTurn => push(detail(on(of(K::Role), On::Target), "marked")),
        E::CardChoosesTarget => push(detail(on(of(K::Role), On::Target), "chosen_for_card")),
        E::ChooseTargetForAction => push(detail(on(of(K::Role), On::Target), "action_target")),
        E::BlockRiderBoth(_) => push(detail(of(K::Block), "rider")),
        E::HostSuperiorChosenUntilMaster => {
            push(detail(on(of(K::Role), On::Host), "superior_discipline"))
        }
        E::TargetRetainerRepresents { .. } => {
            push(detail(on(of(K::Role), On::Target), "represents"))
        }
        E::HiresOnSuccessX => push(detail(x(of(K::Move)), "hire")),
        E::ActionEquipmentToTarget => push(detail(on(of(K::Move), On::Target), "equipment")),
        E::GainEdgeAsPlayed => push(detail(of(K::Role), "gain_edge")),
        // Untold by curated effects (docs/protocol.md §7); exhaustive by
        // family (owner, 2026-10-25). Play (card played resolving):
        E::BloodToOwnUncontrolled { .. }
        | E::PutOnActionCard
        | E::FightsBlockerAsAlly { .. }
        | E::HandOffAction
        | E::JoinAsSecond
        | E::RemoveBurningFromGame { .. }
        | E::TargetClanAndSect { .. }
        | E::GainPoolIfTargetScarcePaid { .. }
        | E::FetchHeldOntoTarget(..)
        | E::FrenzyStrikesEachRound { .. }
        | E::GainEdgeOrBurnItForPool(..)
        | E::SearchLibraryToTop(..)
        | E::ShatterAtCopies { .. }
        | E::DiscardNamedFromHand(..)
        | E::RaiseAshAllyWithThis { .. }
        | E::ActingBloodToNewUpTo(..)
        | E::ActingBloodToNew(..)
        | E::BankBloodToNew(..)
        | E::ChooseActorAndPicksUnlock
        | E::PutOnTargetCard
        | E::PutOnActionTargetCard
        | E::PutOnNamedSlot
        | E::HostImmuneToPlayed
        | E::CountersCap(..)
        | E::StrikePlusSourceCounters
        | E::CounterAtRoundEndIfHit
        | E::MayBurnInsteadOfOwnLocation
        | E::UncontrolledToCryptBottom { .. }
        | E::ShowHandButOne { .. }
        | E::ActorClanFromTerms
        | E::MoveToYoungerLockedUnlessUnlockPaid
        | E::PreyBurnsPoolPerNamed { .. }
        | E::ActingControllerBurnsPool(..)
        | E::ActorTakesAggravated { .. }
        | E::AshurTablets
        | E::AutoPassFirstSabbatReferendum
        | E::BankBloodAmongUncontrolled { .. }
        | E::BeastPresses { .. }
        | E::BecomesAlly(..)
        | E::BecomesVampire { .. }
        | E::BloodToEachUncontrolledOfSect(..)
        | E::BloodToTargetFull
        | E::BloodToUncontrolledCircle
        | E::BurnChosenInPlay
        | E::BurnLibraryTop(..)
        | E::BurnOthersLabeledOnTarget(..)
        | E::BurnRangedWeaponsOnTarget { .. }
        | E::ChooseActor
        | E::ChooseOwnOfClan(..)
        | E::ChooseSecondOfClan(..)
        | E::ChooseTarget
        | E::ChooseTermsMinion
        | E::ConvictionOnTarget
        | E::CountersFromActorCapacity { .. }
        | E::CountersFromTargetCapacity
        | E::CryptClanToUncontrolled { .. }
        | E::DrawUpToThenDiscardDown(..)
        | E::GainNamedDiscipline
        | E::HostGainsLevel(..)
        | E::TargetStrikeDamagePlus(..)
        | E::CryptTopToUncontrolled
        | E::DerangeTarget
        | E::DescendActor
        | E::DiscardFromAllHands
        | E::DiscardFromTargetHand
        | E::TargetDiscardsAllOf { .. }
        | E::DiseaseTarget
        | E::DualFormCopy
        | E::EnterWithCounters(..)
        | E::EnterWithCountersPerOwnAnarch
        | E::EnterWithCountersPerOwn { .. }
        | E::EnterWithCountersPerMethuselah
        | E::EntersLocked
        | E::FourthCycle(..)
        | E::FuryEnters
        | E::GainPerUnlockedCircleMember
        | E::GameOfMalkav
        | E::RockPaperScissors(..)
        | E::EachMethuselahDiscardsThenDrawsUp(..)
        | E::GiveBoonPool
        | E::BoonAuction
        | E::GreatBeastAtEleven
        | E::HoldTargetVampire
        | E::If { .. }
        | E::KaymakliNightmares
        | E::LaibonOrCryptDraw(..)
        | E::LastingOnActor
        | E::Layer(..)
        | E::LockPlayedCard
        | E::MergeWithBase
        | E::LockTargetMergeFromCrypt
        | E::OpposingBloodOntoCard { .. }
        | E::AshRetainersOnActor { .. }
        | E::DrainToCardEachRound
        | E::TargetCardToActor
        | E::NextActionFromAsh
        | E::MoveBloodTargetToPoolX
        | E::MoveBloodXToUncontrolledTarget
        | E::NextReferendumPasses
        | E::OwnReadyVampiresBloodToPool
        | E::PetraResonance
        | E::PoolToVampires
        | E::PutInPlay
        | E::RemoveActorFromGame
        | E::TorporInsteadOfBurning
        | E::CancelDiablerie { .. }
        | E::GainHalfBurnedPreyVampireCapacity
        | E::ReadyOfTargetClanBurnBlood(..)
        | E::TargetSeatBurnsEdge
        | E::TargetSeatDiscardsAtRandomBurnsTop { .. }
        | E::AshPickToReady { .. }
        | E::AshEquipmentMovedToActor
        | E::RememberTargetCard
        | E::HostControllerBurnsLibraryTop(..)
        | E::HostControllerBurnsPool(..)
        | E::BurnDiablerist
        | E::RememberBurnedController
        | E::PutOnActor
        | E::BaronOfActorCity
        | E::PutOnActorNow
        | E::PutOnActorNowStacking
        | E::PutOnActorRemembering
        | E::PutOnActorOnlyOne
        | E::CompareCryptTopsWithBlocker { .. }
        | E::PutOnOpponent
        | E::PutOnActingNow
        | E::PutOnAttemptingNow
        | E::RedeemAshVampire
        | E::AshVampireToReady
        | E::DiablerieUndone
        | E::BloodToPickedUncontrolled(..)
        | E::PickedUncontrolledToReady
        | E::SearchLibraryToResearch(..)
        | E::RememberTargetSeatsVotes
        | E::RememberTargetSeat
        | E::TargetClanOverride(..)
        | E::HoldNamedAshVampire
        | E::AuctionAmongOthers
        | E::ContestTargetCard
        | E::NamedHandCardsToCreatedVampires { .. }
        | E::EntryRemoveClanVampireOrBurn { .. }
        | E::HeldVampireToReadyAtCapacity
        | E::LookAtTargetSeatUncontrolled
        | E::BecomeOnOpposing
        | E::KeepsCardType
        | E::ControllerFollowsUser
        | E::MoveSelfToTarget
        | E::BurnHostUnlessUnlockPaid
        | E::RemoveBleedTargetAshCards(..)
        | E::RemovePreyAshToBurnPool { .. }
        | E::RetainerToStartingLife
        | E::RevealCryptTop { .. }
        | E::EachCryptTopPick(..)
        | E::RotschreckEndsCombat
        | E::FrenzyRound
        | E::SearchLibraryToHandOrHavenOnActor(..)
        | E::SearchPutInPlayUpToX { .. }
        | E::TargetCardToChosen(..)
        | E::MoveTargetCounterToChosen(..)
        | E::StolenToReadyForBlood(..)
        | E::StoreFromOwnHand
        | E::PutOnTargetCardStoring(..)
        | E::GiveHold { .. }
        | E::LockTargetsSkipUnlock
        | E::ChooseUncontrolledTarget
        | E::CommandUncontrolled { .. }
        | E::DiscardStoredCopy
        | E::ActorBloodToSourceCardUpTo { .. }
        | E::StoreFromHandX(..)
        | E::Stun
        | E::SudarioRefraction
        | E::TakeBleedForTarget
        | E::TargetControllerBurnsPool(..)
        | E::TargetSeatTakesCard
        | E::ActingSeatTakesCard
        | E::AshPickSeatTakesCard
        | E::UncontrolledSourceBloodToTarget(..)
        | E::UncontrolledSourceBloodToPool(..)
        | E::ShuffleAshIntoLibraryUpTo(..)
        | E::UncontrolledTargetToReadyIfFull
        | E::TakeControlOfTargetCard
        | E::TakeControlOfAllRequiring(..)
        | E::TrainInUncontrolled { .. }
        | E::TrapPresses
        | E::GainPoolByOwnPool { .. }
        | E::GuessSecretNumbers(..)
        | E::AuctionControlOfTarget
        | E::PreyMayTakeFreeEdge
        | E::OldestReadyOfClanControllersGainPool { .. }
        | E::BurnOthersInPlayLabeled(_)
        | E::NamedAshVampireTo { .. }
        | E::BecomesAllyIfTargetBurned(_)
        | E::TargetDiscardsNamed { .. }
        | E::ChoosePicks
        | E::AshMinionCardToHand
        | E::AshMinionCardToPlay
        | E::AshVampireToReadyWithActorBlood
        | E::SearchNamedToHandOrUncontrolled
        | E::LockXPicks
        | E::PicksLoseTitle
        | E::DamagePicks(..)
        | E::PicksLasting(..)
        | E::LockYoungerOfChosenClan { .. }
        | E::TargetCardToOwnersLibraryForCost
        | E::UnlockActorIfClanCapacity { .. }
        | E::LiftBloodCurse(..)
        | E::BlockVoided
        | E::UnlockTargetHostAtDiscard
        | E::RemoveAshPick
        | E::EatAshPick
        | E::AshEquipmentToActor
        | E::TargetSeatYieldsContestedVampire
        | E::DrawThenHandToTop(..)
        | E::SpareNamedAtInfluence(..)
        | E::UnlockTargetAtDiscard
        | E::EnslaveTargetToActingClan
        | E::LockTargets
        | E::UnlockActorIfHuntSuccessful
        | E::ActorBloodToTargetX
        | E::BurnActorRetainers
        | E::EachOtherMayDraw(..)
        | E::DrawAfterOthers { .. }
        | E::StoreOneFromHand(..)
        | E::VampiresPlayStoredAsIf { .. }
        | E::TakeControlOfTargetUntilNextActionEnd { .. }
        | E::LockMinionOfPrey => {}
        // Shared (a play or an in-play ability).
        E::RemoveTargetFromGame
        | E::DamageEachReadyMinionOfTargetSeat(_)
        | E::TargetCannotBlockClanThisTurn(_)
        | E::LockAllAllies
        | E::BurnEdgeForTargetPool(_)
        | E::OwnMinionsCannotBleedThisTurn
        | E::OwnMinionsBleedThisTurn(_)
        | E::OathCounterOnTarget
        | E::ActorBecomesBlackHand
        | E::TargetBecomesClan(..)
        | E::TargetBecomesActingClan
        | E::TargetBecomesSterile
        | E::TargetGainsLevel(..)
        | E::ActorBloodToCapacity
        | E::IfActingUnlockAndFill
        | E::ActorLasting(..)
        | E::ActorLooksAtLibraryTop(..)
        | E::AllySkipsNextUnlock
        | E::GainEdge
        | E::BurnActingHeld(..)
        | E::ActionStealthMinus(..)
        | E::HandStrikeDamageThisAction(..)
        | E::TargetToTorpor
        | E::RevealPreyCryptTopBands(..)
        | E::BurnOwnCorruptionFromTarget(..)
        | E::DiablerizeOpponentInsteadOfTorpor
        | E::TakeLastCombatOpponent { .. }
        | E::CancelableForPoolByAny(..)
        | E::PreyBurnsPoolIfRicher(..)
        | E::VandalCounterOnTargetCard
        | E::BlockerBurnsBlood { .. }
        | E::EachOtherDiscardsAtRandom(..)
        | E::EachOtherLocksYoungerVampire
        | E::StealFromTorpid { .. }
        | E::TorporIfReferendumFails
        | E::BloodByPoolParity { .. }
        | E::BurnHostVampire
        | E::ActorLeavesTorpor
        | E::ActorGainsBloodIfAtLeast { .. }
        | E::EnterWithCountersPerX { .. }
        | E::GehennaPlayerBurnsPool(..)
        | E::BurnRememberedContract
        | E::BurnTargetCryptTop { .. }
        | E::BurnTargetOnSecondAction
        | E::BloodMovesFromActing { .. }
        | E::BloodMovesFromTarget
        | E::PeekEachHandThisTurn
        | E::HandSizeUntilUnlock(..)
        | E::HandSizeThisAction(..)
        | E::LockOwnReadyOfClan(..)
        | E::LockReadyOfClan(..)
        | E::ActiveClanBurnsBloodElseLocked { .. }
        | E::MayBleedAgainThisTurn
        | E::PeekNeighborHands
        | E::PeekBledHand
        | E::SacrificeTarget
        | E::TakeControlOfTargetUntilUnlock
        | E::TakeControlOfTargetUntilEndOfTurn
        | E::TakeControlOfTargetUntilMinionPhaseEnd
        | E::StopControlChange
        | E::SaveFromHuntBurn { .. }
        | E::SaveFromCombatBurn
        | E::TargetLifeIfNone { .. }
        | E::SidelineTargetThisTurn
        | E::SaveFromTorpor
        | E::TargetBecomesBlackHand
        | E::TargetBecomesRedList
        | E::TargetNoLongerRedList
        | E::OwnReadyOfClanBloodToUncontrolledTarget(..)
        | E::DiscardOwnHandReplaced
        | E::TargetRoundStrikeOnce(..)
        // Hidden chosen copy, never told.
        | E::ChooseInPlayCopyOfTarget
        | E::ActorBecomesSect(..)
        | E::TargetLasting(..)
        | E::UnlockChosen
        | E::TargetRetainerBurnsLife(..)
        | E::ReadyVampiresGainBurnedBlood
        | E::UnlockActorAtDiscard => {}
        // Ability (an in-play ability used); the aim it finds is told as
        // played.
        E::BurnOwnLibraryTopBurnSelfIf(..)
        | E::BurnSourceIfBlocked
        | E::ActorBloodToSourceCard(..)
        | E::CountersXToActorBlood
        | E::AshRetainerOntoTarget(..)
        | E::RemoveHostFromGame
        | E::DiscardHand
        | E::HandSizePerActiveReadyMinions
        | E::AtCountersBurnAndGain { .. }
        | E::BleedToRemembered
        | E::BloodToTargetX
        | E::BurnSelfAtCounters(..)
        | E::BurnSelfWithoutCounters
        | E::BurnTargetHostages
        | E::ChooseTargetThisTurn
        | E::ContinuePressEachCombat
        | E::DiscardAtRandom(..)
        | E::MayJoinCombat(..)
        | E::ExchangeForAnarchCard
        | E::FailsIntoCombatWithHost
        | E::FailsIntoCombatWithActor
        | E::FailsIntoCombatWithTarget
        | E::HostAsIfUnlockedForAuspex
        | E::HostBurnLife(..)
        | E::LeaveIncapacitated
        | E::DiscardUpTo(..)
        | E::ClanBleedThisTurn(..)
        | E::PeekBledHandIfBearer
        | E::BearerBloodIfBledPrey(..)
        | E::HunterBloodToCounters { .. }
        | E::SearchOntoHost(..)
        | E::SearchOntoTarget(..)
        | E::ActorFreedFromSlavery
        | E::CoinFlipBleed(..)
        | E::CoinFlipUnblockableOrDamage(..)
        | E::BlockerControllerOpenHand
        | E::UnlockAndControlTargetUntilEndOfTurn
        | E::RandomTargetHandCardOntoActor
        | E::UnlockDieRoll(..)
        | E::DamageSeatSectVampires { .. }
        | E::FailOrFightBond
        | E::LockHeldForUncontrolledBloodX(..)
        | E::LockHeldToUncontrolledX(..)
        | E::LockTargetCard
        | E::LockTargetCardHost
        | E::AshCardOfToLibraryTop(..)
        | E::LookAtTargetLibraryTop(..)
        | E::TakeControlOfSourceUnlessKept
        | E::LookAtTargetLibraryTopBurnOne(..)
        | E::StealFromTargetSeatSlot(..)
        | E::BurnFromTargetSeatSlot(..)
        | E::BurnNamedSlotForItsBlood
        | E::MayBurnLookedMaster(..)
        | E::MayLockToDiscardLooked
        | E::RemoveUncontrolledTarget
        | E::ShuffleSelfIntoLibrary
        | E::MoveChosenBloodX
        | E::HostCannotBlockThisAction
        | E::MayBottomLookedForBlood(..)
        | E::MayCancelCombat
        | E::PayPoolPerOtherEvent
        | E::PredatorTakesControl
        | E::RaiseAllyWhenEmpty(..)
        | E::RemoveCryptTopAnarch(..)
        | E::RemoveBledCryptTop
        | E::RevealCryptTopForCopy { .. }
        | E::RevealOwnHandToAll
        | E::SearchMageAlly
        | E::ShuffleHandDrawUp
        | E::SlaveTakesCombat
        | E::StandInIfBlocked
        | E::StealPoolFromControllerX
        | E::GivePoolToAgainst(..)
        | E::StoredToLibraryTop
        | E::TakeBleedGain
        | E::TargetEntersCombatWithActing
        | E::TargetHostControllerTakesControl
        | E::TargetSeatTakesSourceAlly
        | E::TargetToUncontrolled
        | E::TargetToControllersUncontrolled
        | E::LockOwnCopies
        | E::ShuffleLibraryTop(..)
        | E::ReadyOfClanBurnBlood { .. }
        | E::PreyReadyTitledBurnBlood { .. }
        | E::GainPoolTargetCardCost
        | E::SearchPutInPlayPaid(..)
        | E::HostChosenLevelUntilUnlock
        | E::StoreOneFromHandPaid(..)
        | E::BearerUsesStoredAsIf { .. }
        | E::TargetLosesHuntBlood
        | E::UnlockControlledInfernal
        | E::HostToUncontrolled
        | E::WatchDamagesActing(..)
        | E::HostBurnBloodPlayedCost => {}
        // Action (the action underway).
        E::ActingSkipsNextUnlock
        | E::BurnBledLibraryPerPoolLost
        | E::DamageBlocker(..)
        | E::NoBloodHuntThisAction
        | E::ResolvedModifierToHand(..)
        | E::CorruptMinionOfTargetIfSuccessful
        | E::ActionLayer(..)
        | E::AggravatedHandsThisAction
        | E::AlliesCannotBlock
        | E::AlliesCannotBlockUnless(..)
        | E::AnimalBoostIfSuccessful { .. }
        | E::PutOnRecruitedIfSuccessful { .. }
        | E::StealthIfTargetBurnsBlood { .. }
        | E::AttemptBlock
        | E::JointAttemptBlock
        | E::TorporAfterResolution
        | E::BlockerNotLockedForBlock
        | E::ReduceBleedByActingStealth
        | E::AttemptFails
        | E::AttemptFailsIf(..)
        | E::PreventEachCombatThisAction(..)
        | E::ActingCannotActThisTurn
        | E::PutOnEquippedIfSuccessful
        | E::AshToLibraryTopAfterResolution { .. }
        | E::PointsInterceptThisAction(..)
        | E::PicksCannotBlockOrReact
        | E::AttemptFailsBarSeat
        | E::AttemptingBurnsBlood(..)
        | E::AttemptingToTorpor
        | E::BarSectVotesInReferendum(..)
        | E::BleedPerPick
        | E::BleedPerTargetAshTens
        | E::BleedPerEnslavingReady
        | E::BlockToll(..)
        | E::BlockTollBlood(..)
        | E::BlockerBurnsBloodOrLife(..)
        | E::BurnActingMinion
        | E::BurnForInterceptThisAction
        | E::BurnIfNoBlock(..)
        | E::CancelAction
        | E::CircleIntercept { .. }
        | E::ContinueUnblocked
        | E::DamageAfterResolution { .. }
        | E::BurnActingAfterZeroBleed(..)
        | E::CancelBlockCombat
        | E::UserBurnsLifeIfBlockCombat(..)
        | E::ActingLasting(..)
        | E::AttemptBlockLocked
        | E::CorruptActingMayStealAtCapacity
        | E::BarBlockersClanThisTurn
        | E::BarSameActionForOwnVampires
        | E::ActorTakesBlockedCombat
        | E::ActorBecomesBlocker
        | E::CorruptBlockerMayStealAtCapacity
        | E::BlockedActionSucceedsForBlocker
        | E::DawnOperation { .. }
        | E::AttemptingMayCancel
        | E::DeferReactionReplacement
        | E::DistributeMargin { .. }
        | E::EndActionIfBlocked
        | E::EndBlockedActionLocked
        | E::FailBlockForCorruption
        | E::GainBloodPerMargin
        | E::IfBlocks(..)
        | E::IfAttemptingBlocks(..)
        | E::LockAttempting
        | E::LockBlocker
        | E::LockFoe
        | E::NoGearIntercept
        | E::InterceptReactionToll(..)
        | E::TargetNoReactionsOrPowers
        | E::UnlockAtEndIfBlocks
        | E::BleedBurnsNoPool
        | E::FightActingAtResolution
        | E::LockFailedBlockers
        | E::LockIfNoBlock
        | E::LockPicks
        | E::MayCancelCombatIfBlocked { .. }
        | E::NextReactionCosts(..)
        | E::NoDisciplineCardsThisAction
        | E::ActingNoModifiersRequiring(..)
        | E::ActingNoCombatCardsRequiring(..)
        | E::NoEdgeThisAction
        | E::NoLockForBlock
        | E::NoMoreModifiers
        | E::NoUnlockThisAction
        | E::PactCountersOnActing(..)
        | E::PerfectClarity { .. }
        | E::PicksBurnBlood
        | E::PoolIfAttemptingDoesNotBlock
        | E::PutOnActingIfBlocks
        | E::PutOnActorIfBleedSuccessful
        | E::PutOnActorIfNoBlock
        | E::QueueCombatAfterBlock { .. }
        | E::QueueCombatWithAttempting { .. }
        | E::QueueCombatWithLast
        | E::RedirectBleedToActingPrey
        | E::ReduceBleedPerActingHandCard(..)
        | E::StoreActionCardOnActor
        | E::ActsAsMortalAlly
        | E::CannotBlockThisAction { .. }
        | E::ActingRangeEachRound(..)
        | E::BlockFails
        | E::LockFailedBlockerIfSuccessful
        | E::AllMinionsThisAction { .. }
        | E::ActingVotesThisAction(..)
        | E::YoungerBlockerTollOrFails(..)
        | E::SeatCounterOnLastOpponent { .. }
        | E::EquipActionWeaponNow
        | E::DiscardUpToIfSuccessful(..)
        | E::PlayedCardToHandIfSuccessful
        | E::BledDiscardsFromLibraryTop { .. }
        | E::ReduceBleedToZero
        | E::ReduceStealthToZero
        | E::SmallMonstersCannotBlock { .. }
        | E::SmallNonInfernalCannotBlock(..)
        | E::StealthForNextActions
        | E::StealthPerPick
        | E::StrengthThisAction(..)
        | E::StrikeTollIfBlocks(..)
        | E::TakeOverAction
        | E::TargetAttemptsBlock(..)
        | E::TargetCannotBlock
        | E::TargetGainsActorGain
        | E::TargetNoReactions
        | E::Unblockable
        | E::UnlockActingForActorBlood(..)
        | E::UnlockActorIfSuccessful
        | E::UnlockBlocker
        | E::UnlockForBloodIfSuccessful(..)
        | E::UnlockForCorruption(..)
        | E::UnlockPicksIfSuccessful(..)
        | E::VampireBlockToll(..)
        | E::VampiresCannotBlock
        | E::VeilThins(..)
        | E::WakeTarget
        | E::PoolForInterceptThisAction
        | E::ActionBurnPlus(..)
        | E::YoungerIntercept(..) => {}
        // Combat (the combat underway).
        E::CombatantVampiresToTorporAfterCombat
        | E::ActorBurnsBlood(..)
        | E::OpposingNoAdditionalStrikes
        | E::OpposingStrengthMinus(..)
        | E::OpposingBarredDisciplines(..)
        | E::OpposingWerewolfStrengthMinus(..)
        | E::AdditionalStrikeOnly { .. }
        | E::AdditionalStrikeWithUsedWeapon
        | E::AdditionalStrikesEachRound(..)
        | E::NoEquipmentThisCombat
        | E::AdditionalStrikesX { .. }
        | E::AggravatedHandsThisCombat
        | E::AggravatedStrike
        | E::AimExtraDamage { .. }
        | E::BurnAfterCombat(..)
        | E::OpposingGainsBloodAfterCombat(..)
        | E::ActorToTorporAfterCombat
        | E::AdditionalStrikeWithStrength { .. }
        | E::BurnSelfAtCombatEndIfResolved
        | E::BurnElectronicOnCombatants
        | E::BurnOpponentInsteadOfTorpor
        | E::TorporAfterCombat { .. }
        | E::BurnOpposingAllyOnHit
        | E::CleaveWeapon
        | E::CloseManeuverForBlood(..)
        | E::StrikeSelfDamage { .. }
        | E::CombatEndsAfterStrike { .. }
        | E::StealTargetCardOnHit
        | E::StrikeDamageZero
        | E::OpposingGetsNoStrike
        | E::AdditionalHandStrikesEachRoundX
        | E::ResolutionDamageEachRoundIfClose(..)
        | E::OpponentEntersCombatWithTarget
        | E::PoolIfStrikerBurned(..)
        | E::UnpreventableStrikeDamage
        | E::ContinuePressForBloodThisRound(..)
        | E::UnlockForBloodThisCombat(..)
        | E::OpposingRetainersLoseTextThisCombat
        | E::OpposingNoCloseNorContinue
        | E::AggravatedAsNormalThisCombat
        | E::NamedCardNoEffect { .. }
        | E::OpposingNoStrikeRestOfRound
        | E::IfDodgedSelfDamageAndOpposingPress(..)
        | E::WeaponDamageThisCombat { .. }
        | E::BurnOpposingMeleeWeaponIfItHit
        | E::RoundPressByDamage(..)
        | E::CommitInitialStrike(..)
        | E::OpposingInitialFirstStrike
        | E::HandSizeIfNewRound(..)
        | E::StrikeAlsoDodges
        | E::NoAdditionalStrikesThisRound { .. }
        | E::AimAtTargetRetainer
        | E::CombatManeuver
        | E::ContinueAfterCombat { .. }
        | E::ContinueFreeAfterCombat(..)
        | E::ContinuePressThisRound
        | E::CoordinateAttack { .. }
        | E::DamageAfterCombatIfClose(..)
        | E::PressDamageIfClose { .. }
        | E::LiquefyOnHit(..)
        | E::DistillOnHit(..)
        | E::StrikeDiablerizesNextRound
        | E::DiablerizeOnHit
        | E::GrappleDamage(..)
        | E::DamageOpponentNow(..)
        | E::DiscardChosenX(..)
        | E::DisciplineStrikeDamageThisCombat { .. }
        | E::DrawOutBeast { .. }
        | E::EnvironmentalDamageThisRoundX
        | E::Expiate
        | E::ExtraDrawPerReplacementThisCombat
        | E::FirstStrike
        | E::FirstStrikeThisRound
        | E::LoadGun(..)
        | E::FortitudeProofStrike
        | E::FrenzyImmuneThisCombat
        | E::FrenzyShield
        | E::GainBloodLostByOpponent
        | E::HalveOpposingStrikesThisCombat
        | E::HandSizeThisCombat(..)
        | E::HandStrikeDamageThisCombat(..)
        | E::HandStrikeBonusPerHeld(..)
        | E::AggravatedAsNormal { .. }
        | E::NoFrenzyCancelNorEndPress
        | E::DamageEachCombatantBeforeRange(..)
        | E::DamageOpposingOwnCombatantNow(..)
        | E::ManeuverForBlood(..)
        | E::MayBurnToPreventInitialStrikes(..)
        | E::NeverAggravatedStrike
        | E::NewRound
        | E::NextRoundClose
        | E::NextRoundManeuver
        | E::NullifyOpposingWeapons
        | E::OnlyHandStrikes
        | E::OpponentOpenHandThisCombat
        | E::OpponentToTorporOrBurned
        | E::OpposingBurnsBlood(..)
        | E::OpposingHandStrikerBurns { .. }
        | E::OpposingCelerityMayBurnToPrevent(..)
        | E::OpposingCombatCardsCost(..)
        | E::OpposingControllerBurnsPool(..)
        | E::OpposingImprisoned
        | E::OpposingNoCombatEndsThisRound
        | E::OpposingNoDodgeThisRound
        | E::OpposingNoInitialStrikeThisRound
        | E::OpposingNoManeuverThisRound
        | E::OpposingNoStrikeCardsThisCombat
        | E::OpposingRestraint { .. }
        | E::OpposingStrikeTollThisCombat(..)
        | E::OpposingTakesMoreThisCombat(..)
        | E::OptionalCloseManeuver
        | E::OrgyOfBlood
        | E::PlayCombatFromAsh
        | E::PreRangeDamage(..)
        | E::PressThisRound
        | E::LockHeldToUnlock(..)
        | E::PreventHalfStrike
        | E::PreventNonAggravatedEachRound(..)
        | E::PutOnActorAfterCombat
        | E::PutOnOpponentOnHit { .. }
        | E::PutOnOpposingKeepControl
        | E::PutOnSelfAsStrikeResolves
        | E::QueueCombatWithOpponent
        | E::ReflectsDamageThisCombat
        | E::ResolutionDamageThisRound(..)
        | E::RoundStrike(..)
        | E::SetStrength(..)
        | E::ShieldFromOpposingStrike(..)
        | E::StrikeOnceEachRound(..)
        | E::StunAfterCombatIfClose
        | E::PutOnOpponentAfterCombat { .. }
        | E::PutOnOpponentAtRoundEndIfMore
        | E::UndodgeableStrike
        | E::StunOpponentOnHit
        | E::RetainerDamageWithStrike { .. }
        | E::ReflectsLandedStrikeDamageThisRound { .. }
        | E::RechooseOwnStrike
        | E::UndirectedAction
        | E::EquipActionUnlocksEndOfTurn
        | E::EquipActionUnlocksAtDiscard
        | E::NamedCardOff { .. }
        | E::Trophy
        | E::TrophyBlood(..)
        | E::GainVictimDiscipline
        | E::BloodHuntVotesForDiablerist(..)
        | E::BloodHuntVotesForAnarchs(..)
        | E::BloodHuntFavorOnlyClans(..)
        | E::UndodgeableThisRound
        | E::DamageAfterCombat(..)
        | E::CombatantsDamageAfterCombat(..)
        | E::UnpreventableIfBlackHand
        | E::WeatherDamage { .. }
        | E::StrikingWeaponThisRound { .. }
        | E::BurnOpposingAllyLaterIfHit
        | E::OpposingVampireTorporAtUnlockIfHit
        | E::ActorNoStrikeThisRound
        | E::StrikesNoEffect { .. }
        | E::ShieldFromNextHandStrike(..)
        | E::FirstStrikeNextRound
        | E::AimOnHit(..)
        | E::AimStrikePlus(..)
        | E::OpposingWeaponsHarmlessThisCombat
        | E::StrikeDamageAtMost(..)
        | E::CorruptOpposing { .. }
        | E::AgonyThisCombat { .. }
        | E::InitialFirstStrikeThisRound
        | E::OpposingStrengthMinusThisRound(..)
        | E::UnlockOpponentWithCombatEnds
        | E::TorporAtCombatDamage(..)
        | E::OpposingBurnsOrNoStrikeThisRound(..)
        | E::PlayCombatFromOpposingAsh
        | E::SetNextRoundRange
        | E::PreventableOnlyByStrike(..)
        | E::AdditionalHandStrikes { .. }
        | E::TorporInsteadOfBurn
        | E::ActorToTorpor
        | E::HandHitsSendDownThisRound { .. }
        | E::PressStepDamageEachRound(..)
        | E::OpposingWeaponStrikeHarmless
        | E::BurnChosenFromHandX
        | E::FreeFight
        | E::MayCancelOpposingManeuverEachRound
        | E::InitialStrikeStrengthThisRound(..)
        | E::EquipmentProofStrike
        | E::StrikePlusX
        | E::StrikePlusVsAlly(..)
        | E::AggravatedNextHandOrMeleeStrike
        | E::AggravatedMeleeThisCombat
        | E::StrikePlusNormalX
        | E::ActorDiscardsXAtRandom
        | E::PlayStrikeFromHandAsRanged(..)
        | E::ReflectsHandDamageThisRound
        | E::CombatEndsAsDamageLands
        | E::TargetMandatoryContinuePress
        | E::TargetGainsAfterCombat(..)
        | E::OpposingRegainsLostAfterCombat
        | E::OpposingCardsCostThisRound { .. }
        | E::EquipFirstWeaponFound { .. }
        | E::IllusionaryCombat { .. }
        | E::OpposingControllerDiscardsAtRandomHeld(..)
        | E::OpposingControllerDiscardsChosen => {}
        // Success (the action's success).
        E::RaiseAshMinionRepresented(_)
        | E::TargetBurnsBloodUpTo(..)
        | E::ActingGainsConviction
        | E::ActingVampireTakesDamage(..)
        | E::AllyFromAshLocked(..)
        | E::EmployFromOwnAsh(..)
        | E::AshCardToHandNamed
        | E::AshCardToHandOnSuccess(..)
        | E::AshVampireToUncontrolled
        | E::BleedPoolCap(..)
        | E::BloodHuntIfHuntSuccessful
        | E::BurnCorruptionFromTarget
        | E::BurnPoolAtEndIfNotReady(..)
        | E::CoagulateFromPicks { prevent: false }
        | E::CorruptMinionOfTarget
        | E::CorruptTargetMayStealAtCapacity
        | E::EnterCombatWithRandomPreyMonster
        | E::EquipFirstFound { .. }
        | E::RearrangeEquipment
        | E::RecruiterUnlocksAtEndOfTurn
        | E::ExchangeHandForAsh(_)
        | E::FledglingFromNamedMaster
        | E::GainLiaison
        | E::HeldVampireBecomesGargoyle
        | E::HuntAt(..)
        | E::InResultingCombat(..)
        | E::LockHostSkipNextUnlock(..)
        | E::LockMinionOfTarget
        | E::MoveSourceToTarget
        | E::MoveSourceToActor
        | E::PaidConvictionToTarget
        | E::PreyAshPairHunt(..)
        | E::PreySlotToOwnSlot
        | E::RemoveUncontrolledForBlood(..)
        | E::ReorderTop { .. }
        | E::SearchArchetypeOntoActor
        | E::SearchDisciplineMasterOntoActor(..)
        | E::ActorCounter(..)
        | E::NamedAshCardsToLibraryShuffled(..)
        | E::ActorBecomesNamedClan
        | E::SearchToHand { .. }
        | E::StealBloodUpTo(..)
        | E::StealTargetTitle
        | E::TakeControlOfTargetUntilNextTurn
        | E::TargetActsInCombat
        | E::TargetMethuselahDiscards(..)
        | E::TargetYieldsTitle
        | E::TauntCombat(..)
        | E::UnlockAtEndIfReady
        | E::StealTargetRetainerLife
        | E::ExchangeRandomHandForNamedAsh
        | E::PutOnActorIfHuntSuccessful => {}
        // Vote (the referendum underway).
        E::ActingAbstains
        | E::AddVotesPerReadySect(..)
        | E::AddVotesXLinear { .. }
        | E::BarNonCamarillaVotes
        | E::BarCorruptedVotes
        | E::CorruptTarget
        | E::BarNonSectVotes(..)
        | E::CancelReferendum { .. }
        | E::FailIfTitleRequired
        | E::GrantVotesAll(..)
        | E::NextReferendumPassesIfPasses
        | E::NotPathVotesMinus(..)
        | E::PoisonPill
        | E::PoolForVotesRound { .. }
        | E::TallyPenaltyAgainst(..)
        | E::AbstainPicks
        | E::CoercePicks
        | E::LockVampiresAsTheyVote { .. }
        | E::ActingBloodToActorIfReferendumFails { .. }
        | E::CallerBurnsPoolIfPasses(..)
        | E::TallyPenaltyFavorOthers(..)
        | E::LockTargetAtEndIfReferendumPasses
        | E::TallyBloodAgainst(..)
        | E::TallyBloodBySide { .. }
        | E::FavorAuction { .. }
        | E::PutInPlayIfNarrowPass(..)
        | E::DoubleActingVotes
        | E::TallyBonusForOthers(..)
        | E::BloodForVotesRound { .. }
        | E::GrantForReferendum
        | E::ActorDamagedIfReferendumFails(..)
        | E::CallerBurnsPoolIfFails { .. }
        | E::TargetGainsVotes(..)
        | E::PutOnCallingIfPasses(..)
        | E::EndTargetCardHold => {}
        // Entry (an ally or retainer entering play).
        E::ActsWhenRecruited
        | E::EntryCountersXPlus(..)
        | E::CannotGainLife
        | E::EntryBurnAllyOrRetainer
        | E::EntryRemoveFromAshOrBurn
        | E::EntryRemoveForLife
        | E::EntryStoreFromHand(..)
        | E::UsesStoredCard
        | E::CancelCombatIfBlocked
        | E::FavorIgnoredFromTitled(..)
        | E::CallerBurnsBloodIfReferendumFails(..)
        | E::ChosenControllerVotesPerRedList(..)
        | E::EquipOntoTarget
        | E::EntryRemoveAshCardsOrBurn(..)
        | E::EntryDisciplineMasterFromHandOrBurn
        | E::EntryStoreEquipmentUpTo(..)
        | E::MayRepeatThisTurn
        | E::UnlockRecruiterOnFirst
        | E::RemembersRecruiter
        | E::LinkCounterToTargetSeat
        | E::Version(..) => {}
        // Rider (a rider's hook).
        E::BecomesRetainerOnBy { .. }
        | E::ActingBurnsBloodOrLife(..)
        | E::MarkHunterForHost
        | E::RemoveSelfWithoutCounters
        | E::TorporMassacre
        | E::CountersToVanquisher { .. }
        | E::BurnBodyIfExcessCreated { .. }
        | E::LockChosen
        | E::OtherVampireBloodOrPool { .. }
        | E::PreyBelowCapacityVampireAndHostGainBlood(..)
        | E::ActiveBurnsPoolFixedX
        | E::AddCounterForEnteringClan(..)
        | E::AnarchControllerMayBloodToUncontrolled(..)
        | E::AnarchsBloodOrCamarillaAlliesBurn
        | E::BleedOutcomeCounters
        | E::BlockerControllerBurnsPool(..)
        | E::BurnHostCryptTopOut
        | E::BurnOfCrowdedClan
        | E::BurnPoolOrNoTransfers(..)
        | E::BurnPoolPerHuntingGround
        | E::BurnPoolPerCounter
        | E::BurnPoolUnlessBurnVampire { .. }
        | E::BurnSelfIfActiveControlsReadyCapacityOrTitled(..)
        | E::BurnSelfUnlessPool(..)
        | E::BurnSelfWithoutStored
        | E::CountersToChosenAsBlood
        | E::BurnsBloodOrIsBurnedOnEntry(..)
        | E::BuyTitleOnEntry(..)
        | E::BindLocationOnEntry
        | E::ChooseCircleOnEntry
        | E::ClearCounters
        | E::CoinFlipActionFails { .. }
        | E::ControllerChoosesMinionDamaged(..)
        | E::ControllerChoosesVampireGainsBlood(..)
        | E::BurnHostMinion
        | E::HostDamagesOwnReadyVampire(..)
        | E::ActiveChoosesVampireDamaged(..)
        | E::PreyPoolToController(..)
        | E::LoseVictoryPoints(..)
        | E::ControllerGainsPoolIfPrey(..)
        | E::CountersFromOwnBleed(..)
        | E::CryptSearchOnEntry(..)
        | E::DamageBledAnarchs(..)
        | E::DamageHost(..)
        | E::DamageUnbledThisTurn { .. }
        | E::DistributeToUncontrolled { .. }
        | E::DrawCryptOnEntry
        | E::GoToTorpor
        | E::StunHost
        | E::TransfersThisTurn(..)
        | E::HandSizeUntilDiscard(..)
        | E::HostBloodToBy(..)
        | E::HostBurnsBloodOrBurnedThenMoves(..)
        | E::HostBurnsBloodOrIsBurned(..)
        | E::HostBurnsBloodOrLifeElseTorpor(..)
        | E::HostBurnsBloodOrThisBurns(..)
        | E::ByBurnsBloodOrThisBurns(..)
        | E::HostBurnsConviction(..)
        | E::HostageOnTorpor(..)
        | E::LockOldestOfClan(..)
        | E::LockOrBurnPool(..)
        | E::LockUnlessDiscard
        | E::MayAddCounter
        | E::MayGainPool(..)
        | E::MayHandSizeOncePerTurn(..)
        | E::HostCounter(..)
        | E::MayLockForTorture
        | E::MayLockForDisciplineSearch { .. }
        | E::MayMakeAnarchForCounter
        | E::BurnPoolPerGehennaOrSelf
        | E::ClearChosen
        | E::AnarchMayHealHost
        | E::HostBurnsBloodOrBurnSelf { .. }
        | E::FramesBlocker
        | E::MayBurnForNewCombat
        | E::MayMoveOffBurnedBearer
        | E::MayUnlock { .. }
        | E::HostMayUnlockForBlood(_)
        | E::NoEntryConviction
        | E::OtherReadyImbuedDamaged(..)
        | E::PreyBurnsLibraryTopHostGainsIf { .. }
        | E::OtherReadyVampireDamaged(..)
        | E::OtherReadyMinionDamaged(..)
        | E::NamedOntoHostElseDamage { .. }
        | E::DiscardOfElseLockHost(..)
        | E::BurnOneHeld(..)
        | E::PreyAshToLibraryTop
        | E::PassesToSect(..)
        | E::PoolOrAshCardsPerCounter
        | E::PoolOrBloodPerCounter
        | E::PoolOrRandomCardsPerCounter
        | E::PreyBurnsPoolPerTorpor
        | E::BurnPoolTowardBurnSelf { .. }
        | E::ActionStealthThisTurn { .. }
        | E::DamageTargetCardHost(..)
        | E::UnpreventableDamageTargetCardHost(..)
        | E::TargetCardHostGainsCostAsBlood { .. }
        | E::LookTopTakeToHand { .. }
        | E::RememberAshNamed
        | E::BurnActorConvictions
        | E::MastersFromHandOntoNew(..)
        | E::SearchRecruit
        | E::EnvironmentalDamageBeforeRange(..)
        | E::PreyChoosesMinionDamaged(..)
        | E::ChooseBlockMark
        | E::PreyPaysOrBurnsLocations(..)
        | E::PoxDamage(..)
        | E::BurnAllPox
        | E::Purge { .. }
        | E::RevealTopCancels { .. }
        | E::SearchPowerOnEntry(..)
        | E::DisciplineMastersOnEntry(..)
        | E::SearchLibraryOnEntry { .. }
        | E::EquipFromHandOnEntry(..)
        | E::ToPredatorUntilYourUnlock
        | E::MayAddHostBlood(..)
        | E::SkipNextUnlock
        | E::SoulGemDraw
        | E::TheirControllerBurnsPool(..)
        | E::EachMethuselahBurnsPool(..)
        | E::TortureBurnPool(..)
        | E::UnlockBurnPoolUnlessReady { .. }
        | E::HostGoesToTorpor
        | E::BurnSelfIfControllerBlocks
        | E::ChosenGainsHostVotes
        | E::BlockedCombatRider(..)
        | E::HandSeenByReadyClanControllers(..)
        | E::RetainerDwindlesElseFeeds
        | E::ChooseCardDiscipline(..)
        | E::HostBloodToCapacity
        | E::HostHuntingGroundBlood(..)
        | E::GuessChosenForPool(..)
        | E::PeekEdgeLoserHand => {}
        // Marker (read by name where offered, declared or played).
        E::CountersWhenAwarded(..)
        | E::NoActionModifiersRestOfAction
        | E::ImmuneToHostDamage
        | E::ReturnsHostCardToHand
        | E::AwardBecomesVampire { .. }
        | E::AdditionalStrikeWithSource
        | E::NextReferendumPassesForAll
        | E::ActingVotesInReferendum(..)
        | E::BurnIfDamagePrevented
        | E::BurnIfAllPreventedByCardsRequiring(..)
        | E::OnActingIfBlocked
        | E::MaySecondCopyFromHandOrAsh
        | E::OutOfPlayUntilActionEnd
        | E::DeclaredActionLayer(..)
        | E::BleedChangeCardsCost(..)
        | E::AggravatedAgainstClan(..)
        | E::BarCanceledThisTurn
        | E::BarCanceledForActorThisTurn
        | E::LockCanceledActor
        | E::CanceledFrenzyTargetEndPress
        | E::LongRangeDefaultThisCombat
        | E::OpposingDiscardsAtRandomEachRound(..)
        | E::NextRoundOnlyHandStrikes
        | E::OpposingBarredLabelThisCombat(..)
        | E::StrikeAggravatedAsNormal
        | E::HandMeleeFirstStrikeThisRound
        | E::OpponentChoosesStrikeFirst
        | E::BarCanceledForActorThisAction
        | E::BearerAimStore
        | E::BearerStore(_)
        | E::BearerDamageOncePerCombat(..)
        | E::TransfersToTorporedOpponent
        | E::TorporAtWeaponDamage(..)
        | E::BecomesGun
        | E::NoAmmo
        | E::BecomesOnOpponent
        | E::CostsLessBlood(..)
        | E::BecomesWeapon
        | E::BleedIfTargetHasNoReadyUnlocked(..)
        | E::BurnAfterStrike
        | E::StunsAfterCombat
        | E::BurnAtActionEnd
        | E::BurnAtCombatEnd
        | E::BurnAtInfluencePerPreyReady
        | E::BurnSourceOnDeclare
        | E::BurnSourceOnResolution
        | E::BurnedDamagesBearer { .. }
        | E::IncomingCopyBurns
        | E::CancelShield
        | E::CancelableByDiscardingCombat(..)
        | E::CancelableForBlockerBlood(..)
        | E::CancelableForPool(..)
        | E::CancelableForPoolByTargetController(..)
        | E::CanceledGetsMasterAction
        | E::ClanBlocksItsBurn(..)
        | E::ControllerGivesCard
        | E::ConvictionCost(..)
        | E::CountersClearOnNewBearer
        | E::CountersPerDamage
        | E::CryptForBloodIfBleedSuccessful(..)
        | E::DiscardUnlockIfBleedSuccessful { .. }
        | E::EmployRetainer { .. }
        | E::EquipFromAnyAsh
        | E::Frenzy
        | E::ImbuedStrikesPlusX
        | E::ImmuneNonAggravated
        | E::MandatoryAction
        | E::MovesToOldestUntitled { .. }
        | E::RescueAction
        | E::MovesToSabbatDiablerist
        | E::NoOtherEquipmentBleed
        | E::NotAgainstFlight
        | E::NotTakenByDiablerie
        | E::OpposingBurnsPoolIfOneReadyAfterCombat(..)
        | E::PinnedWhileBearerReady
        | E::PinnedAlways
        | E::BurnedSendsBearerToTorpor
        | E::BurnedLocksBearer
        | E::BurnedChosenBurnsBlood(..)
        | E::RemoveThisCardOnResolution
        | E::PlayableFromStore(..)
        | E::PoolWhenHostLeaves(..)
        | E::PutOnActorIfOpposingNotReadyAfterCombat
        | E::OpposingMayEndBeforeRangeTakingCard
        | E::RechoosesOnControlChange
        | E::RemovedAfterSuccessOrWithoutInfernal
        | E::RemovedOncePlayed
        | E::RepresentsTitle(..)
        | E::RevealTopForCopy { .. }
        | E::SameActionAs(..)
        | E::SearchStore { .. }
        | E::SectInterceptThisAction(..)
        | E::ShuffleSourceIntoLibrary
        | E::CryptVampireToReady { .. }
        | E::SparedByCleave
        | E::StealthForClan { .. }
        | E::StealthForSect { .. }
        | E::StealthForTitled(..)
        | E::StealthIfOwnTarget(..)
        | E::StillYours
        | E::StoredRemovedWhenBurned
        | E::TargetLocksReadyUnlocked
        | E::TitledCannotBlock
        | E::HostOutBloodToOlderUncontrolled
        | E::SpendOffActionEquip(_)
        | E::BlockerControllerDiscardsAtRandomHeld(_)
        | E::DueThisMinionPhase
        | E::UnpreventableStrike
        | E::BlackHandChosenForContract
        | E::ClanSectChosenForContract { .. }
        | E::BurnEdgeIfBlocked
        | E::TrophyCap(..)
        | E::BurnAtInfluence
        | E::BurnsLeavingUncontrolled => {}
    }
}

fn title_detail(t: zvtes::crypt::Title) -> &'static str {
    use zvtes::crypt::Title as T;
    match t {
        T::Primogen => "title_primogen",
        T::Prince(_) => "title_prince",
        T::Baron(_) => "title_baron",
        T::Justicar(_) => "title_justicar",
        T::InnerCircle(_) => "title_inner_circle",
        T::Archbishop(_) => "title_archbishop",
        T::Bishop => "title_bishop",
        T::Cardinal => "title_cardinal",
        T::Priscus => "title_priscus",
        T::Regent => "title_regent",
        T::Magaji => "title_magaji",
        _ => "title",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zvtes::cards::defs::DEFS;
    use zvtes::cards::vampires::VAMPIRES;

    // Every prevention of the definitions is told as one (`Effect::prevents`,
    // the classification the bots and the Fortitude-proof mask read too).
    #[test]
    fn every_prevention_is_told() {
        let modes = DEFS
            .iter()
            .flat_map(|d| d.modes.iter().chain(d.abilities))
            .chain(VAMPIRES.iter().flat_map(|v| v.abilities.iter()));
        let mut seen = 0;
        for m in modes {
            for &e in m.effects.iter().filter(|e| e.prevents()) {
                seen += 1;
                let told = curated(&[e], Whom::default());
                assert!(
                    told.iter().any(|t| t.kind == K::Prevent),
                    "{e:?} not told as a prevention: {told:?}"
                );
            }
        }
        assert!(seen > 20, "{seen}");
    }

    // Twisting the Knife's damage, Mehemet's and Summon the Abyss's blood
    // burns told by their amounts.
    #[test]
    fn extra_damage_and_remote_blood_burns_are_told() {
        let told = |e: E| curated(&[e], Whom::default())[0].clone();
        let t = told(E::InflictExtraDamage(1));
        assert_eq!((t.kind, t.n), (K::Damage, Some(1)));
        for e in [
            E::TargetCardHostBurnsBlood(1),
            E::ReadyVampiresOfTargetSeatBurnBlood(1),
        ] {
            let t = told(e);
            assert_eq!((t.kind, t.n, t.on), (K::Blood, Some(-1), Some(On::Target)));
        }
    }

    // Zayyat's three counts (abilities 0–2, spec §1.5.2) told apart by
    // data: each its own amount of his blood to the uncontrolled vampire.
    #[test]
    fn zayyat_counts_are_told_apart() {
        use zvtes::cards::AbilitySource;
        use zvtes::decision::Choice;
        let mut e = zvtes::game::Engine::bare(2);
        let zayyat = zvtes::state::find_card("Zayyat, The Sandstorm");
        let zy = e.add_minion(zvtes::ids::SeatId(0), zayyat, 6, false);
        let apart: Vec<Vec<zvtes_api::option::Effect>> = (0..3)
            .map(|ability| {
                let c = Choice::UseAbility {
                    source: AbilitySource::Vampire(zy),
                    ability,
                    actor: Some(zy),
                    target: zvtes::cards::Target::Uncontrolled(0),
                };
                crate::describe::ability_apart(&e, &c)
            })
            .collect();
        for (k, a) in apart.iter().enumerate() {
            let moved: Vec<_> = a
                .iter()
                .filter(|t| t.kind == K::Blood && t.on == Some(On::Uncontrolled))
                .map(|t| (t.n, t.detail.as_deref()))
                .collect();
            assert_eq!(moved, [(Some(k as i32 + 1), Some("from_host"))], "{a:?}");
        }
    }

    #[test]
    fn every_ability_emits_non_empty_effects() {
        let mut count = 0;
        let mut missing = Vec::new();
        for d in DEFS.iter() {
            for (i, ab) in d.abilities.iter().enumerate() {
                count += 1;
                if mode(ab, Whom::default()).is_empty() {
                    missing.push(format!("{} ability {i}: {:?}", d.name, ab.effects));
                }
            }
        }
        for v in VAMPIRES.iter() {
            for (i, ab) in v.abilities.iter().enumerate() {
                count += 1;
                if mode(ab, Whom::default()).is_empty() {
                    missing.push(format!("{} ability {i}: {:?}", v.name, ab.effects));
                }
            }
        }
        assert!(count > 1000, "{count}");
        assert!(
            missing.is_empty(),
            "abilities with empty effects:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn multi_ability_same_window_siblings_have_distinct_effects() {
        use zvtes::cards::{Actor, ModeDef, Requirement as R};

        fn mutually_exclusive_or_disjoint(a: &ModeDef, b: &ModeDef) -> bool {
            if matches!(
                (a.actor, b.actor),
                (Actor::Host, Actor::HostOutOfCombat) | (Actor::HostOutOfCombat, Actor::Host)
            ) {
                return true;
            }
            if let (Some(ta), Some(tb)) = (a.target, b.target) {
                if ta.kind != tb.kind {
                    return true;
                }
                let torpor = |cs: &[R]| cs.iter().any(|c| matches!(c, R::TargetInTorpor));
                if torpor(ta.filter) != torpor(tb.filter) {
                    return true;
                }
            }
            let (ra, rb) = (a.requires, b.requires);
            let has_mode = |cs: &[R]| {
                cs.iter().find_map(|c| match c {
                    R::CardMode(m) => Some(*m),
                    _ => None,
                })
            };
            if let (Some(ma), Some(mb)) = (has_mode(ra), has_mode(rb)) {
                if ma != mb {
                    return true;
                }
            }
            let pair = |p: fn(&R) -> bool, q: fn(&R) -> bool| {
                (ra.iter().any(p) && rb.iter().any(q)) || (ra.iter().any(q) && rb.iter().any(p))
            };
            if pair(
                |c| matches!(c, R::HostInCombat),
                |c| matches!(c, R::HostOutOfCombat),
            ) || pair(
                |c| matches!(c, R::OwnMinionPhase),
                |c| matches!(c, R::OthersMinionPhase),
            ) || pair(
                |c| matches!(c, R::CountersAtMost(_)),
                |c| matches!(c, R::CountersAtLeast(_)),
            ) {
                return true;
            }
            let played_type = |cs: &[R]| {
                cs.iter().find_map(|c| match c {
                    R::PlayedCardType(t) => Some(*t),
                    _ => None,
                })
            };
            if played_type(ra).is_some()
                && played_type(rb).is_some()
                && played_type(ra) != played_type(rb)
            {
                return true;
            }
            if ra
                .iter()
                .chain(rb)
                .any(|c| matches!(c, R::PlayedTakesControlOfActor))
            {
                return true;
            }
            let hg_count = |cs: &[R]| {
                cs.iter().find_map(|c| match c {
                    R::OthersHuntingGroundsAtLeast(n) => Some(*n),
                    _ => None,
                })
            };
            if hg_count(ra).is_some() && hg_count(rb).is_some() && hg_count(ra) != hg_count(rb) {
                return true;
            }
            // Identical extra hunting-ground feed gated by a title requirement.
            if a.effects == b.effects
                && a.effects
                    .iter()
                    .any(|e| matches!(e, E::HuntingGroundBlood(_)))
            {
                return true;
            }
            false
        }

        let mut collisions = Vec::new();
        let all = DEFS
            .iter()
            .map(|d| (d.name, d.abilities))
            .chain(VAMPIRES.iter().map(|v| (v.name, v.abilities)));
        for (name, abs) in all {
            if abs.len() < 2 {
                continue;
            }
            let rendered: Vec<_> = abs.iter().map(|m| mode(m, Whom::default())).collect();
            for i in 0..abs.len() {
                for j in (i + 1)..abs.len() {
                    if !abs[i].windows.iter().any(|w| abs[j].windows.contains(w)) {
                        continue;
                    }
                    if mutually_exclusive_or_disjoint(&abs[i], &abs[j]) {
                        continue;
                    }
                    if rendered[i] == rendered[j] {
                        collisions.push(format!(
                            "{name} ({:?}): ability {i} == ability {j} => {:?}",
                            abs[i].windows, rendered[i]
                        ));
                    }
                }
            }
        }
        assert!(
            collisions.is_empty(),
            "same-window ability collisions:\n{}",
            collisions.join("\n")
        );
    }

    #[test]
    fn louvre_abilities_emit_distinct_effects_and_cost_prefixes() {
        let def = DEFS
            .iter()
            .find(|d| d.name == "Louvre, Paris, The")
            .expect("Louvre, Paris, The");
        assert_eq!(def.abilities.len(), 3);
        let effs: Vec<_> = def
            .abilities
            .iter()
            .map(|m| mode(m, Whom::default()))
            .collect();
        for (i, e) in effs[..2].iter().enumerate() {
            assert!(
                e.iter()
                    .any(|x| x.kind == K::Lock && x.on == Some(On::Card) && x.cost),
                "ability {i} missing LockSelf cost: {e:?}"
            );
        }
        assert_ne!(effs[0], effs[1], "abilities 0 and 1 must differ: {effs:?}");
        assert_ne!(effs[0], effs[2], "abilities 0 and 2 must differ: {effs:?}");
        assert_ne!(effs[1], effs[2], "abilities 1 and 2 must differ: {effs:?}");
        assert!(effs.iter().any(|e| {
            e.iter()
                .any(|x| x.kind == K::Lock && x.clan.as_deref() == Some("toreador"))
        }));
    }
}
