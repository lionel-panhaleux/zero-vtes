//! Live requirement and Discipline evaluators (`holds`, `holds_for_*`,
//! `has_disciplines`).

use super::query::is_virtue;
use super::{
    ash_ally, became, becomes_weapon, blood_cost, is_discipline, is_equipment_in_play, is_gun,
    is_melee_weapon, is_weapon, library_mode, lookup, mask_capable, mode_redirects_bleed,
    mortal_hire, plain_equipment, played_action_card_at, played_action_card_targets,
    played_tags_require, pool_cost, regular_strike_damage, uses_counters, AbilitySource, AsVampire,
    CardFilter, CostSource, Effect, LibraryOf, MetKey, MinionCounter, Modifier, PlayCtx,
    Requirement, Stat, StrikeKind, Target,
};
use crate::actions::{ActionCtx, ActionState};
use crate::combat::{CombatCtx, Range, Step};
use crate::crypt::{Sect, Title};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Cost, LIBRARY};
use crate::referendum::{RefKind, RefStep, ReferendumCtx};
use crate::state::{CardId, GameState};

/// `seat` controls `n` ready vampires of `clan` or more (a vampire playing
/// as one for its Methuselah counted: Lady Scarlett Churchill).
pub fn controls_ready_clan(st: &GameState, seat: SeatId, clan: &str, n: u8) -> bool {
    st.minions_of(seat)
        .filter(|&m| st.minions[m.index()].ready() && st.meets_clan(m, &[clan], true))
        .count()
        >= n as usize
}

/// The "as a vampire" grant ally or imbued `m` plays mode `mi` of `card`
/// with, if any (`grant_fits`; an imbued's own lasting grant only): a card
/// requiring one of its Disciplines, no action card where it says
/// "non-action"; only that card sees a vampire (rules-qa 73.6). Else a
/// stored card's use (`stored_use_grant`, Shadow Court Satyr).
pub fn plays_card_as_vampire(
    st: &GameState,
    m: MinionId,
    card: u16,
    mi: usize,
) -> Option<AsVampire> {
    let v = &st.minions[m.index()];
    if !v.is_ally() && !v.is_imbued() {
        return None;
    }
    // An imbued's grant is its own lasting one only (Leech; rules-qa
    // round 29).
    let lasting_only = st.minions[m.index()].is_imbued();
    st.as_vampire_grants(m)
        .filter(|g| !lasting_only || st.lasting_grant(m, g))
        .find(|g| grant_fits(st, m, card, mi, g))
        .or_else(|| stored_use_grant(st, m, card, mi))
}

/// Ally `m` plays a hand card as a vampire by a grant it has, not by a
/// stored card's use (Shadow Court Satyr raised by Pressing Flesh).
pub fn plays_hand_card_as_vampire(st: &GameState, m: MinionId, card: u16, mi: usize) -> bool {
    st.as_vampire_grants(m)
        .any(|g| grant_fits(st, m, card, mi, &g))
}

/// The card on ally `m` it may use as if played from hand (Shadow Court
/// Satyr): in combat, once each combat (LSJ 20060502; D32).
pub fn stored_use_source(st: &GameState, m: MinionId) -> Option<crate::state::CardId> {
    let v = &st.minions[m.index()];
    if v.as_vampire_spent || !st.combatants.is_some_and(|c| c.contains(&m)) {
        return None;
    }
    stored_use_card(st, m)
}

/// Ally `m`'s own card whose stored cards it uses (Shadow Court Satyr).
fn stored_use_card(st: &GameState, m: MinionId) -> Option<crate::state::CardId> {
    if !st.minions[m.index()].is_ally() {
        return None;
    }
    (0..st.cards.len())
        .map(|i| crate::state::CardId(i as u32))
        .find(|&id| {
            let c = &st.cards[id.index()];
            c.body == Some(m)
                && c.present()
                && lookup(c.card)
                    .is_some_and(|d| d.modes[0].effects.contains(&Effect::UsesStoredCard))
        })
}

/// The grant of a stored card's use (Shadow Court Satyr): an Independent
/// vampire of capacity 1 with the basic level of the one Discipline of the
/// mode used, none needed (LSJ 20080717); a superior mode or one needing two
/// Disciplines out of reach (advanced rules §5.5; LSJ 20021210-2).
fn stored_use_grant(st: &GameState, m: MinionId, card: u16, mi: usize) -> Option<AsVampire> {
    // The use under way: its grant holds until it resolves.
    let in_use = st.stored_use.0.filter(|&(u, _)| u == m).map(|(_, c)| c);
    let source = match in_use {
        Some(_) => stored_use_card(st, m)?,
        None => stored_use_source(st, m)?,
    };
    let on = &st.cards[source.index()].stored;
    let stored = on.contains(&card) || in_use == Some(card);
    let lib = &LIBRARY[card as usize];
    let tags = lib.modes[library_mode(card, mi)].tags;
    let both = lib.combo || lib.labels.contains(&crate::library::Label::MultiDiscipline);
    let basic = (tags.len() <= 1 || !both)
        && tags
            .iter()
            .all(|t| t.chars().all(|c| c.is_ascii_lowercase()));
    // A card the used one brings in (Pack Alpha's Raven Spy) meets the
    // Discipline it meets (LSJ 20080205-2); a hand card he plays never
    // reaches this (`play_options_in`).
    let associated = !tags.is_empty()
        && tags.iter().all(|t| {
            on.iter().copied().chain(in_use).any(|c| {
                LIBRARY[c as usize]
                    .modes
                    .iter()
                    .any(|md| md.tags.contains(t))
            })
        });
    ((stored || associated) && basic).then_some(AsVampire {
        disciplines: tags,
        capacity: 1,
        non_action: false,
        non_ally: false,
        sect: crate::crypt::Sect::Independent,
        strike_only: false,
        once_per_combat: true,
        combat_only: false,
        once_per_turn: false,
        one_of_combo: false,
    })
}

/// Grant `g` covers mode `mi` of `card` for `m`: a strike, a combat card
/// (a dual card's combat mode only, rules-digest D18), once each combat or
/// turn, a non-action or non-ally card, as it says; one of its Disciplines.
fn grant_fits(st: &GameState, m: MinionId, card: u16, mi: usize, g: &AsVampire) -> bool {
    let tags = LIBRARY[card as usize].modes[library_mode(card, mi)].tags;
    let declares = lookup(card).is_some_and(|d| {
        d.modes[mi]
            .effects
            .iter()
            .any(|e| matches!(e, Effect::DeclareAction(_)))
    });
    let strike = crate::plays::is_strike_mode(card, mi as u8);
    let lib = &LIBRARY[card as usize];
    let as_combat = lib.types.contains(&CardType::Combat)
        && (lib.types.len() == 1
            || lookup(card).is_some_and(|d| d.modes[mi].windows.iter().all(|w| w.is_combat())));
    !(g.strike_only && !strike)
        && !(g.combat_only && !as_combat)
        && !(g.once_per_combat && st.minions[m.index()].as_vampire_spent)
        && !(g.once_per_turn && st.minions[m.index()].as_vampire_turn.0 == Some(st.turn))
        && tags.iter().any(|t| g.disciplines.contains(t))
        && !(g.non_action && declares)
        && !(g.non_ally && lib.types.contains(&CardType::Ally))
}

/// Whether `m` meets the Discipline tags of mode `mi` of `card` (lower
/// case any level, upper superior): every tag for a combo card, else one.
pub fn has_disciplines(st: &GameState, m: MinionId, card: u16, mi: usize) -> bool {
    disciplines_met(st, m, card, mi, true)
}

/// What pays to meet mode `mi`'s Discipline for vampire `m` when nothing
/// else meets it, each with its blood (Amulet of Temporal Perception,
/// Infernal Familiar, Phagian): its player chooses which pays (rules-qa
/// 122.85).
pub fn paid_disciplines(
    st: &GameState,
    m: MinionId,
    card: u16,
    mi: usize,
) -> Vec<(crate::state::GrantPayer, u8)> {
    if disciplines_met(st, m, card, mi, false) || !disciplines_met(st, m, card, mi, true) {
        return Vec::new();
    }
    let mut payers: Vec<(crate::state::GrantPayer, u8)> = Vec::new();
    for t in LIBRARY[card as usize].modes[library_mode(card, mi)].tags {
        for p in st.grant_payers(m, t) {
            if !payers.iter().any(|q| q.0 == p.0) {
                payers.push(p);
            }
        }
    }
    payers
}

/// The least blood a payment meeting mode `mi`'s Discipline for vampire `m`
/// costs, if one is needed (`paid_disciplines`).
pub fn paid_discipline_blood(st: &GameState, m: MinionId, card: u16, mi: usize) -> Option<u8> {
    paid_disciplines(st, m, card, mi)
        .into_iter()
        .map(|(_, b)| b)
        .min()
}

/// Mode `mi` of `card` met by vampire `m` as if it had the basic level of
/// one Discipline the mode requires that it does not have (Reality Mirror):
/// a superior mode never, a combo card's other tags its own.
pub fn met_lending_one_basic(st: &GameState, m: MinionId, card: u16, mi: usize) -> bool {
    if !st.minions[m.index()].is_vampire() {
        return false;
    }
    let lib = &LIBRARY[card as usize];
    let tags: Vec<&str> = lib.modes[library_mode(card, mi)]
        .tags
        .iter()
        .copied()
        .filter(|t| t.len() == 3 && t.chars().all(|c| c.is_ascii_alphabetic()))
        .collect();
    let lendable = |t: &str| t.chars().all(|c| c.is_ascii_lowercase());
    if lib.combo || lib.labels.contains(&crate::library::Label::MultiDiscipline) {
        let missing: Vec<&str> = tags
            .iter()
            .copied()
            .filter(|t| !st.has_discipline(m, t))
            .collect();
        missing.len() == 1 && lendable(missing[0])
    } else {
        tags.iter().any(|t| lendable(t))
    }
}

/// Mode `mi` of `card` met by vampire `m` as if it had `discipline`, at
/// basic (`superior`: either level), every other tag its own (Persistent
/// Echo; LSJ 20051114).
pub fn met_lending(
    st: &GameState,
    m: MinionId,
    card: u16,
    mi: usize,
    discipline: &str,
    superior: bool,
) -> bool {
    if !st.minions[m.index()].is_vampire() {
        return false;
    }
    let tags = LIBRARY[card as usize].modes[library_mode(card, mi)].tags;
    tags.iter().any(|t| t.eq_ignore_ascii_case(discipline))
        && tags.iter().all(|t| {
            if t.eq_ignore_ascii_case(discipline) {
                superior || t.chars().all(|c| c.is_ascii_lowercase())
            } else {
                st.has_discipline(m, t)
            }
        })
}

/// `has_disciplines`, a paid "as if" counted when `paid`.
fn disciplines_met(st: &GameState, m: MinionId, card: u16, mi: usize, paid: bool) -> bool {
    // An ally "as a vampire" meets a grant's basic Discipline, one
    // requirement at a time (The Vozhd of Juiz de Fora, Spectral Servitor;
    // LSJ 20011217; ANK 20180111), within the whole grant (rules-qa 73.6).
    // An imbued's virtues are its own (rulebook "Appendix: Imbued Rules" 1).
    let imbued = st.minions[m.index()].is_imbued();
    let vampire = st.minions[m.index()].is_vampire() || imbued;
    let grant = if st.minions[m.index()].is_vampire() {
        None
    } else {
        plays_card_as_vampire(st, m, card, mi)
    };
    let disc = grant.map_or(&[][..], |g| g.disciplines);
    // A Discipline's tag, or "requires flight" (As the Crow, Patrol).
    let tags: Vec<&&str> = LIBRARY[card as usize].modes[library_mode(card, mi)]
        .tags
        .iter()
        .filter(|t| **t == "FLIGHT" || t.len() == 3 && t.chars().all(|c| c.is_ascii_alphabetic()))
        .collect();
    if tags.is_empty() {
        return true;
    }
    // The acting vampire's grant (Mouthpiece [DOM]), a vampire's borne one:
    // a basic Discipline it does not have, never superior (ANK 20180111,
    // LSJ 19980303).
    // A card on the vampire (Bestow Vigor [for]): as its grant says.
    let lent = |t: &str| {
        vampire
            && t.chars().all(|c| c.is_ascii_lowercase())
            && st.as_vampire_grants(m).any(|g| {
                g.disciplines.contains(&t)
                    && (st.acting == Some(m)
                        || st.minions[m.index()].is_vampire() && grant_fits(st, m, card, mi, &g))
            })
    };
    // Tremere Convocation: a combat card's superior at basic.
    let combat = LIBRARY[card as usize].types.contains(&CardType::Combat);
    let has = |t: &str| {
        // An ally's printed flight too (Herald of Topheth); a trait met once
        // (Vidal Jarbeaux, LSJ 20081120-1).
        if t == "FLIGHT" {
            st.has_discipline(m, t) || st.once_key(m, &[MetKey::Flight]).is_some()
        } else if vampire {
            st.has_discipline(m, t)
                || imbued && t.chars().all(|c| c.is_ascii_lowercase()) && disc.contains(&t)
                || combat
                    && t.chars().all(|c| c.is_ascii_uppercase())
                    && (st.basic_plays_superior_combat(t) || st.blocker_plays_superior_combat(m))
                    && st.has_discipline(m, &t.to_ascii_lowercase())
                || st.plays_chosen_as_superior(m, t)
                || st.lasting_plays_as(m, t)
        } else if t.chars().all(|c| c.is_ascii_uppercase()) {
            disc.contains(&t)
        } else {
            let upper = t.to_ascii_uppercase();
            disc.iter().any(|d| *d == t || *d == upper)
        }
    };
    // A combo card, or a multi-Discipline card's mode (the set of
    // Disciplines used, LSJ 20011204-3): every tag.
    let lib = &LIBRARY[card as usize];
    let multi = lib.labels.contains(&crate::library::Label::MultiDiscipline);
    // A grant plays one requirement, not both of its Disciplines at once
    // (Grey Thorne; ANK 20180731-1).
    if multi && !vampire && tags.len() > 1 {
        return false;
    }
    // An "or" grant meets one requirement of a combo card (Samuel Haight's
    // Hunter's Mark; LSJ 20011217).
    if lib.combo && grant.is_some_and(|g| g.one_of_combo) && tags.len() > 1 {
        return false;
    }
    // A paid "as if" (Amulet of Temporal Perception, Infernal Familiar) is
    // a grant too.
    let grant = |t: &str| {
        lent(t)
            || paid && vampire && !st.grant_payers(m, t).is_empty()
            || st.plays_stored_name(m, card)
    };
    if lib.combo || multi {
        // Grants meet one missing requirement at most, however many (LSJ
        // 20011217, LSJ 20020218).
        let missing: Vec<&&&str> = tags.iter().filter(|t| !has(t)).collect();
        missing.is_empty() || missing.len() == 1 && grant(missing[0])
    } else {
        tags.iter().any(|t| has(t) || grant(t))
    }
}

/// A target-independent requirement for `seat` playing with `actor`, in
/// context; an arm returning `true` is read elsewhere (`Requirement::slots`).
#[allow(clippy::too_many_arguments)]
pub fn holds(
    req: Requirement,
    st: &GameState,
    seat: SeatId,
    actor: Option<MinionId>,
    played: Option<&PlayCtx>,
    action: Option<&ActionCtx>,
    combat: Option<&CombatCtx>,
    referendum: Option<&ReferendumCtx>,
    waives_needed: bool,
) -> bool {
    // An actor out of the combat plays for its Methuselah's combatant
    // (`Actor::OwnOutOfCombat`).
    let side = combat.and_then(|c| {
        actor
            .and_then(|m| c.side_of_minion(m))
            .or_else(|| actor.and(c.side_of(seat)))
    });
    let political = referendum.filter(|r| r.kind == RefKind::Political);
    match req {
        Requirement::TargetSameCircle { .. }
        | Requirement::ActorSlaveOfHostClan
        | Requirement::InitialStrikeIsOrMayBeThis
        | Requirement::TargetLacksActorSuperior
        | Requirement::TargetCirclelessBloodBrother
        | Requirement::TargetUnique
        | Requirement::TargetIsActing
        | Requirement::TargetMarkedThisTurn
        | Requirement::TargetWouldNotContest
        | Requirement::TargetCopyControlledByOther
        | Requirement::TargetIsActionTargetNeedingIntercept
        | Requirement::Controlled
        | Requirement::BloodAtLeast(_)
        | Requirement::NotActingController
        | Requirement::NotSelf
        | Requirement::NotPrey
        | Requirement::HasCastVotes
        | Requirement::NotAbstaining
        | Requirement::NotControlled
        | Requirement::TargetLocked
        | Requirement::TargetVampire
        | Requirement::TargetHasNoCardInPlay
        | Requirement::TargetImbued
        | Requirement::TargetMonster
        | Requirement::TargetConvictionUnplayed
        | Requirement::TargetDiablerieSinceYourLastTurn
        | Requirement::TargetDiablerizedActorClanSinceYourLastTurn
        | Requirement::TargetBurnedYourVampireSinceYourLastTurn
        | Requirement::TargetStolenByAction
        | Requirement::TargetFollowsNoPath
        | Requirement::TargetBledSinceYourLastTurn { .. }
        | Requirement::TargetUntitled
        | Requirement::TargetInfernal
        | Requirement::TargetNotInfernal
        | Requirement::TargetSlaveOfActorClan
        | Requirement::BloodAtMost(_)
        | Requirement::TargetCombatant
        | Requirement::TargetNotOfOpposingController
        | Requirement::TargetNotOfActingController
        | Requirement::TargetCryptNotEmpty
        | Requirement::TargetOnClan(_)
        | Requirement::TargetControlAboutToChange
        | Requirement::TargetHuntedToBurn
        | Requirement::TargetAllyWouldBurn
        | Requirement::TargetGoingToTorpor
        | Requirement::TargetAboutToEnterCombat
        | Requirement::TargetFacesAggravatedStrike
        | Requirement::TargetSeatOusting
        | Requirement::TargetSelf
        | Requirement::TargetLibraryNotEmpty
        | Requirement::TargetSeatLostTitled
        | Requirement::ActiveIsAgainst
        | Requirement::OwnCopiesOutnumberOwnBlackHand
        | Requirement::CardUnlockedAtTurnStart
        | Requirement::NoMasterCardPlayed
        | Requirement::TargetOnTorpidVampire
        | Requirement::EquippedOffActionLabeled(_)
        | Requirement::CanSaveTarget
        | Requirement::BoonTargetActive
        | Requirement::TargetCard(_)
        | Requirement::TargetUsesCounters
        | Requirement::TargetCounterRoom
        | Requirement::TargetCardCountersAtLeast(_)
        | Requirement::TargetOnReadyMinion
        | Requirement::ActorMayHoldTarget
        | Requirement::DirectedAtRemembered
        | Requirement::TargetCorrupted
        | Requirement::TargetOnOpposingCombatant
        | Requirement::TargetOnActing
        | Requirement::TargetAllyCard(_)
        | Requirement::CardControlledByPrey
        | Requirement::CardControllerMoreLocations
        | Requirement::CardControlledByPredatorOrPrey
        | Requirement::CardControllerActive
        | Requirement::TargetSeatContestsWithYou { .. } => true, // target or card predicates
        Requirement::PlayedCardIsMaster => {
            played.is_some_and(|p| LIBRARY[p.card as usize].types.contains(&CardType::Master))
        }
        Requirement::PlayedByOtherSeat => played.is_some_and(|p| p.seat != seat),
        Requirement::PlayedCardIsMinionCard => {
            // Neither a master card nor an event.
            played.is_some_and(|p| {
                let t = LIBRARY[p.card as usize].types;
                !t.contains(&CardType::Master) && !t.contains(&CardType::Event)
            })
        }
        Requirement::PlayedByMonster => {
            played.is_some_and(|p| p.actor.is_some_and(|m| st.is_monster(m)))
        }
        Requirement::PreyHasEdgeOrNoneHas => {
            let prey = st.prey(seat);
            st.seats
                .iter()
                .enumerate()
                .all(|(i, s)| !s.has_edge || SeatId(i as u8) == prey)
        }
        Requirement::PlayedCardRedirectsBleed => {
            played.is_some_and(|p| mode_redirects_bleed(p.card, p.mode))
        }
        Requirement::ActionHuntSucceeded => {
            action.is_some_and(|a| a.is_hunt() && a.hunt_successful)
        }
        Requirement::PlayedByPredatorOrPrey => played.is_some_and(|p| {
            p.seat != seat && (p.seat == st.predator(seat) || p.seat == st.prey(seat))
        }),
        Requirement::PlayedByPredatorsVampire => played.is_some_and(|p| {
            p.seat != seat
                && p.seat == st.predator(seat)
                && p.actor.is_some_and(|m| st.minions[m.index()].is_vampire())
        }),
        Requirement::NotOwnTurn => st.active != seat,
        Requirement::DirectedAtYou => action.is_some_and(|a| a.directed_seats(st).contains(seat)),
        Requirement::IsBleed => action.is_some_and(|a| a.kind == ActionKind::Bleed),
        Requirement::ActingNotYourPredator => action.is_some_and(|a| a.seat != st.predator(seat)),
        Requirement::IsHunt => action.is_some_and(|a| a.is_hunt()),
        Requirement::RulebookHunt => action.is_some_and(|a| a.kind == ActionKind::Hunt),
        Requirement::IsDiablerie => action.is_some_and(|a| a.kind == ActionKind::Diablerie),
        Requirement::ActorNotActing => !action.is_some_and(|a| actor == Some(a.acting)),
        Requirement::IsEmploy => action.is_some_and(|a| a.is_employ_action(st)),
        Requirement::IsRecruitOrEmploy => action.is_some_and(|a| {
            a.kind == ActionKind::Recruit || a.is_employ_action(st) || a.is_search_recruit(st)
        }),
        Requirement::IsEquipLabeledFromHand(label) => action.is_some_and(|a| {
            a.kind == ActionKind::Equip
                && a.card
                    .is_some_and(|p| LIBRARY[p.card as usize].labels.contains(&label))
        }),
        Requirement::EquipFromHand(filters) => action.is_some_and(|a| {
            a.kind == ActionKind::Equip
                && a.card
                    .is_some_and(|p| p.from.is_none() && filters.iter().all(|f| f.matches(p.card)))
        }),
        Requirement::IsEquipWeaponFromHand => {
            action.is_some_and(|a| a.printed_ctx(st, None).equip_weapon)
        }
        Requirement::ActionEntersCombat => {
            action.is_some_and(|a| a.printed_ctx(st, None).enters_combat)
        }
        Requirement::ActionPutsVampireInPlay => {
            action.is_some_and(|a| a.printed_ctx(st, None).puts_vampire_in_play)
        }
        Requirement::ActionRequiresPath(path) => action.is_some_and(|a| {
            let card = a.card.map(|p| p.card).or(match a.source {
                Some(AbilitySource::Card(c)) => Some(st.cards[c.index()].card),
                _ => None,
            });
            card.is_some_and(|c| LIBRARY[c as usize].path == Some(path))
        }),
        Requirement::ActingAllyOf(labels) => action.is_some_and(|a| st.ally_of(a.acting, labels)),
        Requirement::ActingHoldsNone(h) => action.is_some_and(|a| st.holds_count(a.acting, h) == 0),
        Requirement::ActingHolds(h) => action.is_some_and(|a| st.holds_count(a.acting, h) > 0),
        Requirement::FoughtByYoungerActing => action.is_some_and(|a| {
            actor.is_some_and(|m| {
                a.about_to_fight(st, m)
                    && st.minions[m.index()].is_vampire()
                    && st.minions[a.acting.index()].is_vampire()
                    && st.younger_by(a.acting, m, seat)
            })
        }),
        Requirement::BlockingActingAlly => action.is_some_and(|a| {
            a.blocker.is_some() && a.blocker == actor && st.minions[a.acting.index()].is_ally()
        }),
        Requirement::FoughtByActingAlly => action.is_some_and(|a| {
            actor.is_some_and(|m| a.about_to_fight(st, m)) && st.minions[a.acting.index()].is_ally()
        }),
        Requirement::FightsAlly => action.is_some_and(|a| {
            actor == Some(a.acting)
                && a.acting_foe(st)
                    .is_some_and(|f| st.minions[f.index()].is_ally())
        }),
        Requirement::ActorAttempting => {
            action.is_some_and(|a| matches!(a.state, ActionState::Attempt(m) if actor == Some(m)))
        }
        Requirement::AttemptingOfActorsMasterClan => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                Some(m) != actor
                    && st.minions[m.index()].is_vampire()
                    && actor
                        .and_then(|r| st.slave_clan(r))
                        .is_some_and(|k| st.clan_or_creed(m) == Some(k))
            }
            _ => false,
        }),
        Requirement::BlockerAllyOrCapacityAtMost(n) => {
            action.and_then(|a| a.blocker).is_some_and(|b| {
                st.minions[b.index()].is_ally() || st.capacity_by(b, seat).is_some_and(|c| c <= n)
            })
        }
        Requirement::ActionCombatRoundsAtMost(n) => action.is_some_and(|a| a.combat_rounds <= n),
        Requirement::ActorBloodLostThisActionBelow(n) => {
            actor.is_some_and(|m| st.minions[m.index()].blood_lost_action.0 < n)
        }
        Requirement::ActorEndedNoCombatEarly => {
            action.is_some_and(|a| actor.is_none_or(|m| !a.ended_combat_early.contains(&m)))
        }
        // Its own placement as it resolves, not one on a hit or after combat
        // (no such card is played outside combat: LSJ 20080618).
        Requirement::PlayedPutsOnUncontrolledWith(d) => played.is_some_and(|p| {
            lookup(p.card).is_some_and(|def| {
                def.modes[p.mode as usize]
                    .effects
                    .contains(&Effect::PutOnTarget)
            }) && matches!(p.target, Target::Minion(m)
                    if st.minions[m.index()].is_vampire()
                        && st.minions[m.index()].owner != p.seat
                        && st.discipline_level(m, d) > 0)
        }),
        Requirement::DirectedAtCard(filters) => action.is_some_and(|a| {
            a.directed_seat(st).is_some()
                && a.target_card()
                    .is_some_and(|c| filters.iter().any(|f| f.matches(st.cards[c.index()].card)))
        }),
        Requirement::BlockingActingOfSect(sect) => action.is_some_and(|a| {
            a.blocker.is_some()
                && a.blocker == actor
                && st.minions[a.acting.index()].is_vampire()
                && st.sect_of(a.acting) == Some(sect)
        }),
        Requirement::FoughtByActingOfSect(sect) => action.is_some_and(|a| {
            actor.is_some_and(|m| a.about_to_fight(st, m))
                && st.minions[a.acting.index()].is_vampire()
                && st.sect_of(a.acting) == Some(sect)
        }),
        Requirement::TargetOfActingOfSect(sect) => action.is_some_and(|a| {
            actor.is_some_and(|m| a.target_minions().any(|t| t == m))
                && a.directed_seat(st).is_some()
                && st.minions[a.acting.index()].is_vampire()
                && st.sect_of(a.acting) == Some(sect)
        }),
        Requirement::BlockedByVampireOfSect(sect) => action.is_some_and(|a| {
            let opposing = match a.state {
                ActionState::QueuedCombat => a.queued_opponent(a.acting),
                _ => a.blocker,
            };
            actor == Some(a.acting)
                && opposing.is_some_and(|b| {
                    st.minions[b.index()].is_vampire() && st.sect_of(b) == Some(sect)
                })
        }),
        Requirement::TermsChoseActor => {
            political.is_some_and(|r| actor.is_some_and(|m| r.terms.minions.contains(&m)))
        }
        Requirement::BlockingYoungerActing => action.is_some_and(|a| {
            a.blocker.is_some()
                && a.blocker == actor
                && st.minions[a.acting.index()].is_vampire()
                && actor.is_some_and(|m| st.younger_by(a.acting, m, seat))
        }),
        Requirement::ActorAllyOf(labels) => actor.is_some_and(|m| st.ally_of(m, labels)),
        Requirement::AttemptingAllyOf(labels) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                Some(m) != actor && st.minions[m.index()].owner == seat && st.ally_of(m, labels)
            }
            _ => false,
        }),
        Requirement::NoAimYet => combat.is_some_and(|c| {
            actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                let s = &c.sides[i];
                s.aim == 0 && s.chosen && s.strike.is_some() && !s.aim_declined && !s.aim_played
            })
        }),
        Requirement::OwnCombatantOtherCopy => true, // a host predicate
        Requirement::PreyBurnedPool => action.is_some_and(|a| a.prey_burned),
        Requirement::ActingFollowsPath(path) => action.is_some_and(|a| st.follows(a.acting, path)),
        Requirement::NoQueuedCombat => !action.is_some_and(|a| a.queued_combat.is_some()),
        // The target counted as seated: a bleed ousting the prey was
        // against the prey (rules-qa 61.2).
        Requirement::BleedAgainstPrey => action.is_some_and(|a| {
            a.kind == ActionKind::Bleed
                && a.bleed_target
                    .is_some_and(|t| st.prey_counting(a.seat, t) == t)
        }),
        Requirement::BleedSuccessful => action.is_some_and(|a| a.bleed_successful),
        Requirement::BledSeatInGame => action
            .and_then(|a| a.bleed_target)
            .is_some_and(|t| !st.seats[t.index()].ousted),
        Requirement::BledCryptNotEmpty => action
            .and_then(|a| a.bleed_target)
            .is_some_and(|t| !st.seats[t.index()].ousted && !st.seats[t.index()].crypt.is_empty()),
        Requirement::BledLibraryNotEmpty => action.and_then(|a| a.bleed_target).is_some_and(|t| {
            !st.seats[t.index()].ousted && !st.seats[t.index()].library.is_empty()
        }),
        Requirement::BleedAmountAtLeast(n) => action.is_some_and(|a| a.bleed_amount(st) >= n),
        Requirement::BlocksDeclined => action.is_some_and(|a| a.state == ActionState::Declined),
        Requirement::AfterBlocksDeclined => action.is_some_and(|a| {
            matches!(
                a.state,
                ActionState::Declined | ActionState::WouldSucceed | ActionState::AfterResolution
            ) && a.blocker.is_none()
        }),
        Requirement::StealthNeeded => {
            waives_needed
                || action.is_some_and(|a| {
                    matches!(a.state, ActionState::Attempt(_))
                        && a.attempt_intercept(st) >= a.stealth(st)
                })
        }
        Requirement::InterceptNeeded => action.is_some_and(|a| match a.state {
            // A joint attempt's second vampire too (Coterie Tactics).
            ActionState::Attempt(m) => {
                actor.is_some_and(|x| a.attempting(x)) && a.stealth(st) > a.intercept_of(st, m)
            }
            _ => false,
        }),
        Requirement::LockedActor => actor.is_some_and(|m| st.minions[m.index()].locked),
        Requirement::ActorInTorpor => actor.is_some_and(|m| st.minions[m.index()].in_torpor),
        Requirement::ActorSucceededThisTurn => {
            actor.is_some_and(|m| st.minions[m.index()].succeeded_this_turn)
        }
        Requirement::NoOtherOwnAttemptedThisTurn => actor.is_some_and(|m| {
            st.minions_of(st.minions[m.index()].owner)
                .all(|o| o == m || !st.minions[o.index()].attempted_this_turn)
        }),
        Requirement::MasterPhaseActionLeft => st.mpa_left(seat) > 0,
        Requirement::HasEdge => st.seats[seat.index()].has_edge,
        Requirement::NoEdge => !st.seats[seat.index()].has_edge,
        Requirement::EdgeUncontrolled => st.seats.iter().all(|s| !s.has_edge),
        Requirement::HandNotEmpty => !st.seats[seat.index()].hand.is_empty(),
        Requirement::CryptNotEmpty => !st.seats[seat.index()].crypt.is_empty(),
        Requirement::NoCryptEmpty => st.seats.iter().all(|s| s.ousted || !s.crypt.is_empty()),
        Requirement::PredatorAndPreyReadyVampires => {
            let ready = |s: SeatId| {
                st.minions_of(s).any(|m| {
                    let v = &st.minions[m.index()];
                    v.is_vampire() && v.ready()
                })
            };
            st.predator(seat) != st.prey(seat) && ready(st.predator(seat)) && ready(st.prey(seat))
        }
        // Only master cards requiring the clan print it: a vampire playing
        // as one for its Methuselah counts (Lady Scarlett Churchill).
        Requirement::ControlsReadyClan(clan, n) => controls_ready_clan(st, seat, clan, n),
        Requirement::OwnReadyClanWithBlood(clan) => st.minions_of(seat).any(|m| {
            let v = &st.minions[m.index()];
            v.ready() && v.clan() == Some(clan) && v.blood > 0
        }),
        Requirement::TargetIsHost
        | Requirement::TargetChosenByHostThisTurn
        | Requirement::TargetMarkedByHost
        | Requirement::ActorIsHost
        | Requirement::ActorIsChosen
        | Requirement::ActingIsChosen
        | Requirement::HostActing
        | Requirement::ActorChosenForThisAction
        | Requirement::ActorAmongChosen
        | Requirement::ActorOlderThanHost
        | Requirement::ActorOlderThanHostControllersReadyClan(_)
        | Requirement::ActorOlderThanChosen
        | Requirement::StrikingWithItsGun
        | Requirement::StrikingWithSource
        | Requirement::HoldRecipient(_)
        | Requirement::HandHasStoredCopy
        | Requirement::NotPlacedThisRound
        | Requirement::PlayedFrenzyOnYour(_)
        | Requirement::PlayedFrenzyOnHost
        | Requirement::PlayedFrenzyOnActor
        | Requirement::PlayedFrenzy
        | Requirement::PlayedActionTargetsActor
        | Requirement::NotPlayedThisGame
        | Requirement::NotPlayedThisGameBySeat
        | Requirement::NotPlayedByYouLastTurn
        | Requirement::NotPlayedThisTurn
        | Requirement::OnePerMethuselah
        | Requirement::NoCopyInPlay
        | Requirement::NoMoreOnceReferendumFails
        | Requirement::PlayedLabeledByOpponent(_)
        | Requirement::PlayedCombatByOpponent
        | Requirement::HostBloodAtLeastPlayedCost
        | Requirement::WeaponBurnedOpponent
        | Requirement::TargetInCombatWithDamage
        | Requirement::TargetInCombatWithNormalDamage
        | Requirement::TargetOpposingSecond
        | Requirement::TargetStrikeRequiresDiscipline(_)
        | Requirement::TargetWeaponStrikeUsable
        | Requirement::WeaponFreeThisRound
        | Requirement::OneCopyPerTurn
        | Requirement::FewerCopiesUsedThisPhase(_)
        | Requirement::ActiveControlsNonSect(_) => true, // engine-checked
        Requirement::NoOptionalActionThisTurn => !st.optional_action,
        Requirement::AshHasAlly(of) => st.seats[seat.index()].ash.iter().any(|&c| ash_ally(c, of)),
        Requirement::BurnedAllyInAnyAsh => (0..st.seats.len()).any(|i| {
            let s = SeatId(i as u8);
            !st.seats[i].ousted
                && !(st.ash_burned_allies(s).is_empty() && st.ash_burned_imbued(s).is_empty())
        }),
        Requirement::AshPickInAnyAsh(pick) => (0..st.seats.len()).any(|i| {
            let (library, crypt) = st.ash_picks(seat, SeatId(i as u8), pick);
            !library.is_empty() || !crypt.is_empty()
        }),
        Requirement::UniqueVampireInAnyAsh => st.seats.iter().any(|s| {
            !s.ousted
                && s.ash_crypt
                    .iter()
                    .any(|&c| crate::crypt::CRYPT[c as usize].unique && !st.controls_copy(seat, c))
        }),
        Requirement::OwnAshMinionCardBurnedSinceLastTurn => {
            !st.ash_minion_cards_burned_since_last_turn(seat).is_empty()
        }
        Requirement::MinionInAnyAsh => st
            .seats
            .iter()
            .any(|s| !s.ousted && !crate::state::ash_minions(s).is_empty()),
        Requirement::AllyInAnyAsh => st.seats.iter().any(|s| {
            !s.ousted
                && s.ash
                    .iter()
                    .any(|&c| LIBRARY[c as usize].types.contains(&CardType::Ally))
        }),
        Requirement::TargetInTorpor
        | Requirement::TargetIncapacitated
        | Requirement::TargetConvictionAtLeast(_)
        | Requirement::ControlledByPrey
        | Requirement::TargetSectNot(_)
        | Requirement::TargetSect(_)
        | Requirement::TargetRedList
        | Requirement::TargetNotBlackHand
        | Requirement::TargetBlackHand
        | Requirement::TargetNotSeraph
        | Requirement::TargetScarce
        | Requirement::TargetUnmerged
        | Requirement::TargetNotRedList
        | Requirement::TargetNotBlocker
        | Requirement::TargetIsBlocker
        | Requirement::TargetAtActionsEnd
        | Requirement::TargetCastVotes
        | Requirement::TargetNotActing
        | Requirement::TargetCouldTakeAction
        | Requirement::TargetNotAttempting
        | Requirement::TargetCapacityAtLeast(_)
        | Requirement::TargetCapacityAtMost(_)
        | Requirement::TargetCapacityBelowX
        | Requirement::TargetEnteredSinceYourLastTurn
        | Requirement::TargetInfluencedSinceYourLastTurn
        | Requirement::TargetNeverContested
        | Requirement::TargetCapacityAtMostTwiceHeld(_)
        | Requirement::TargetCapacityAtMostActorTimes(_)
        | Requirement::TargetHoldsAtLeast(..)
        | Requirement::NotGehennaImmune
        | Requirement::SameClanAsActor
        | Requirement::SameSectAsActor
        | Requirement::TargetBloodHuntable
        | Requirement::ActorAndTargetSect(_)
        | Requirement::TargetDiscipline(_)
        | Requirement::TargetMithraic
        | Requirement::TargetNotNamed(_)
        | Requirement::TargetAnarch
        | Requirement::TargetHostage => {
            true // target predicates
        }
        Requirement::ActingVampire => {
            action.is_some_and(|a| st.minions[a.acting.index()].is_vampire())
        }
        Requirement::ActingMonster => action.is_some_and(|a| st.is_monster(a.acting)),
        Requirement::ActingImbued => {
            action.is_some_and(|a| st.minions[a.acting.index()].is_imbued())
        }
        Requirement::ActingCapacityAtLeast(n) => action.is_some_and(|a| {
            st.minions[a.acting.index()].is_vampire()
                && st.capacity_by(a.acting, seat).is_some_and(|c| c >= n)
        }),
        Requirement::ActingCapacityAtMost(n) => action.is_some_and(|a| {
            st.minions[a.acting.index()].is_vampire()
                && st.capacity_by(a.acting, seat).is_some_and(|c| c <= n)
        }),
        Requirement::ActionUndirected => action.is_some_and(|a| a.directed_seat(st).is_none()),
        Requirement::ActingClan(c) => {
            action.is_some_and(|a| st.minions[a.acting.index()].clan() == Some(c))
        }
        Requirement::NotFirstActionOfPhase => st.phase_actions >= 2,
        Requirement::PoolAtLeast(n) => st.seats[seat.index()].pool >= n as i32,
        Requirement::OutOfTurnMasterLeft => st.seats[seat.index()].out_of_turn.is_none(),
        Requirement::PoolAtMost(n) => st.seats[seat.index()].pool <= n as i32,
        Requirement::ControlsReadyOnPath(path, n) => {
            st.minions_of(seat)
                .filter(|&m| st.minions[m.index()].ready() && st.follows(m, path))
                .count()
                >= n as usize
        }
        Requirement::ControlsPrinceOf(city) => st
            .minions_of(seat)
            .any(|m| st.title_of(m) == crate::crypt::Title::Prince(city)),
        Requirement::ActorVampire => actor.is_some_and(|m| !st.minions[m.index()].is_ally()),
        Requirement::ActorHasSuperior => actor.is_some_and(|m| {
            crate::state::disciplines()
                .into_iter()
                .any(|d| st.discipline_level(m, d) == 2)
        }),
        // "Changeling allies can burn this location" (Black Forest Base).
        Requirement::ActorSubtype(l) => actor.is_some_and(|m| st.has_subtype(m, l)),
        Requirement::ActorImbued => actor.is_some_and(|m| st.minions[m.index()].is_imbued()),
        Requirement::ActorConvictionAtLeast(n) => {
            actor.is_some_and(|m| st.convictions(m).len() >= n as usize)
        }
        Requirement::HandHas(f, n) => st.hand_picks(seat, f).len() >= n as usize,
        Requirement::HostLocked
        | Requirement::HostDidNotHunt
        | Requirement::HostAnnouncedNoAction
        | Requirement::HostOutOfPlay
        | Requirement::BledControlsReadyTitled
        | Requirement::HostBloodAtLeast(_)
        | Requirement::HostHoldsUnlocked(..)
        | Requirement::HostConvictionAtLeast(_)
        | Requirement::HostIncapacitated
        | Requirement::HostUnlockedAtTurnStart
        | Requirement::ImbuedRecoveryGranted
        | Requirement::HostControllerReadyImbuedAtLeast(_)
        | Requirement::ActionNotEnteringCombat
        | Requirement::HostMayReactLocked
        | Requirement::HostNameUnusedThisAction
        | Requirement::HostInCombat
        | Requirement::HostBloodAtMost(_)
        | Requirement::HostBelowStartingLife
        | Requirement::HostBelowCapacity
        | Requirement::HostControllerPoolAtLeast(_)
        | Requirement::HostInTorpor
        | Requirement::HostControllerActive
        | Requirement::HostControllersPreyActive
        | Requirement::HostControllerPutNoGehenna
        | Requirement::HostControllerHasEdge
        | Requirement::ControlsReadyTitledOther(_)
        | Requirement::OtherReadyTitled(_)
        | Requirement::ActorOfSourcesPreyOrPredator
        | Requirement::OpponentTitleIn(_)
        | Requirement::OpponentTitleNotIn(_)
        | Requirement::CallerTitleIn(_)
        | Requirement::SourceHoldsNone(_)
        | Requirement::PredatorMoreReadyMinions
        | Requirement::PreyPoolAtMost(_)
        | Requirement::PreyControlsVampireNotOfSect(_)
        | Requirement::TargetSeatControlsClan(_)
        | Requirement::TargetFollowsPath(_)
        | Requirement::TargetAllyOf(_)
        | Requirement::TargetAllyNotOf(_)
        | Requirement::TargetOtherCopyControlled
        | Requirement::CountersAtLeast(_)
        | Requirement::CountersAtLeastHostBlood
        | Requirement::CopiesInPlayAtLeast(_)
        | Requirement::CountersWithBleedGainAtLeast(_)
        | Requirement::CountersAtMost(_)
        | Requirement::CardUnlocked
        | Requirement::ReferendumToBurnThisCard
        | Requirement::NotFirstChosen
        | Requirement::NotHuntingGroundFed
        | Requirement::TargetWithout(_)
        | Requirement::TargetTitleIn(_)
        | Requirement::TargetTitleNotIn(_)
        | Requirement::TargetTitle(_)
        | Requirement::TargetTitleContested
        | Requirement::HostOutOfCombat
        | Requirement::OncePerTurn
        | Requirement::TargetClanNotIn(_)
        | Requirement::TargetNotOfClan(_)
        | Requirement::TargetTookBloodFromActor
        | Requirement::TargetHasOathFromActor
        | Requirement::TargetNotSuperior(_)
        | Requirement::OtherThanActor
        | Requirement::TargetOnActor => true, // host / card / target predicates
        Requirement::ActorUnlocked | Requirement::ActorUnlockedToLock => {
            actor.is_some_and(|m| !st.minions[m.index()].locked)
        }
        Requirement::ActorMayUseEquipment => actor.is_some_and(|m| {
            !st.no_equipment(m)
                && !st.bears(m, Modifier::BearerCannotUseEquipment)
                && combat
                    .and_then(|c| c.side_of_minion(m).map(|i| !c.sides[i].equipment_barred()))
                    .unwrap_or(true)
        }),
        Requirement::InflictedMoreThisRound => {
            combat.zip(side).is_some_and(|(c, i)| c.inflicted_more(i))
        }
        Requirement::NotBleed => action.is_some_and(|a| a.kind != ActionKind::Bleed),
        Requirement::ActingYounger => action
            .zip(actor)
            .is_some_and(|(a, m)| st.younger_by(a.acting, m, seat)),
        Requirement::ActingAllyOrYounger => action.zip(actor).is_some_and(|(a, m)| {
            st.minions[a.acting.index()].is_ally() || st.younger_by(a.acting, m, seat)
        }),
        Requirement::RecruitingSubtype(labels) => action.is_some_and(|a| {
            matches!(a.kind, ActionKind::Recruit | ActionKind::Employ)
                && a.card.is_some_and(|p| {
                    labels
                        .iter()
                        .any(|l| LIBRARY[p.card as usize].labels.contains(l))
                })
        }),
        Requirement::HostAttempting
        | Requirement::AttemptingNotHost
        | Requirement::HostMayReact
        | Requirement::ActingIsBy
        | Requirement::BleedAgainstHostController => true, // engine-checked
        // The type as played for a card of several (rules-digest D18).
        Requirement::PlayedCardType(t) => {
            played.is_some_and(|p| st.played_as(p.actor, p.card, p.mode) == Some(t))
        }
        Requirement::PlayedNotCardType(t) => {
            played.is_some_and(|p| st.played_as(p.actor, p.card, p.mode) != Some(t))
        }
        Requirement::PlayedCard(f) => played.is_some_and(|p| f.matches(p.card)),
        Requirement::PlayedByMinionWithout(h) => played
            .and_then(|p| p.actor)
            .is_some_and(|m| st.holds_count(m, h) == 0),
        Requirement::PlayedRequiresNone(ds) => played.is_some_and(|p| {
            !LIBRARY[p.card as usize].modes[library_mode(p.card, p.mode as usize)]
                .tags
                .iter()
                .any(|t| ds.iter().any(|d| t.eq_ignore_ascii_case(d)))
        }),
        // Thin-Blooded Seer's actor (its printed reading: `printed_holds`).
        Requirement::ActorCapacityAtMost(n) => {
            actor.is_some_and(|m| st.capacity_of(m).is_some_and(|c| c <= n))
        }
        Requirement::PlayedByOtherMinion => {
            played.is_some_and(|p| p.actor.is_some() && p.actor != actor)
        }
        Requirement::PlayedRequiresAnyDiscipline => played.is_some_and(|p| {
            LIBRARY[p.card as usize].modes[library_mode(p.card, p.mode as usize)]
                .tags
                .iter()
                .any(|t| is_discipline(t))
        }),
        Requirement::PlayedRequiresAnyDisciplineOrVirtue => played.is_some_and(|p| {
            LIBRARY[p.card as usize].modes[library_mode(p.card, p.mode as usize)]
                .tags
                .iter()
                .any(|t| is_discipline(t) || is_virtue(t))
        }),
        Requirement::PlayedRequiresDiscipline(d) => played.is_some_and(|p| {
            LIBRARY[p.card as usize].modes[library_mode(p.card, p.mode as usize)]
                .tags
                .iter()
                .any(|t| t.eq_ignore_ascii_case(d))
        }),
        Requirement::OpponentWithout(h) => combat
            .zip(side)
            .is_some_and(|(c, i)| !st.holds_a(c.sides[1 - i].minion, h)),
        // Set's Call: still blocked (LSJ 20090901).
        Requirement::ActionBlocked => action.is_some_and(|a| {
            a.outcome == Some(crate::actions::Outcome::Blocked) || a.entrant_to.is_some()
        }),
        Requirement::BlockerVampireOfActingClan => action.is_some_and(|a| {
            let clan = st.minions[a.acting.index()].clan();
            a.blocker.is_some_and(|b| {
                let v = &st.minions[b.index()];
                v.is_vampire() && clan.is_some() && v.clan() == clan
            })
        }),
        Requirement::ActorMayBlockActing => actor.zip(action).is_some_and(|(m, a)| {
            let directed = a.directed_seat(st).is_some();
            !st.cannot_block(m, a.acting, directed)
        }),
        Requirement::ActorCouldPlayBlockersReactions => actor.zip(action).is_some_and(|(m, a)| {
            let Some(b) = a.blocker else { return false };
            a.reactions_by
                .iter()
                .filter(|&&(r, ..)| r == b)
                .all(|&(_, card, mode)| {
                    let clans = LIBRARY[card as usize].clans;
                    (clans.is_empty()
                        || st.minions[m.index()]
                            .clan()
                            .is_some_and(|c| clans.contains(&c)))
                        && has_disciplines(st, m, card, mode as usize)
                })
        }),
        Requirement::ActionUnsuccessful => action.is_some_and(|a| {
            matches!(
                a.outcome,
                Some(crate::actions::Outcome::Blocked | crate::actions::Outcome::Failed)
            )
        }),
        Requirement::NoWatchDamageThisAction => action.is_some_and(|a| !a.watch_damaged),
        Requirement::NoCombatQueued => {
            combat.is_none_or(|c| {
                !c.psyche && c.coordinate.is_none() && c.redirect.is_none() && c.illusion.is_none()
            }) && action.is_none_or(|a| a.queued_combat.is_none())
        }
        Requirement::NoSuperiorVeilThisTurn => !st.veil_superior,
        Requirement::OpposingWeapon => combat.zip(actor).is_some_and(|(c, m)| {
            c.opponent_of(m).is_some_and(|o| {
                st.equipment_on(o)
                    .into_iter()
                    .any(|w| is_weapon(st.cards[w.index()].card))
            })
        }),
        Requirement::ManeuverToClose => combat.is_none_or(|c| {
            c.step != crate::combat::Step::DetermineRange || c.range == Range::Long
        }),
        Requirement::ManeuverToLong => combat.is_none_or(|c| {
            c.step != crate::combat::Step::DetermineRange || c.range == Range::Close
        }),
        Requirement::InitialStrike => combat.is_some_and(|c| c.pair == 0),
        Requirement::StrikeDamagePending => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[i].strike_damage.total() > 0),
        Requirement::StrikeNormalDamagePending => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[i].strike_damage.normal > 0),
        Requirement::StrikeAggravatedDamagePending => combat.zip(side).is_some_and(|(c, i)| {
            c.sides[i]
                .strike_damage
                .aggravated
                .min(c.sides[i].pending.aggravated)
                > 0
        }),
        Requirement::ChoosesStrikeFirst => {
            combat.zip(side).is_some_and(|(c, i)| c.chooses_first(i))
        }
        Requirement::EffectNormalDamagePending => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[i].pending.normal > c.sides[i].strike_damage.normal),
        Requirement::ActorAllyCard(f) => actor.is_some_and(|m| {
            matches!(st.minions[m.index()].kind, crate::state::MinionKind::Ally { card, .. }
                if f.matches(card))
        }),
        Requirement::PlayedActionCardTargetsYou => {
            played.is_some_and(|p| played_action_card_targets(st, seat, p))
        }
        Requirement::PlayedActionCardAtYour(label) => {
            played.is_none_or(|p| played_action_card_at(st, seat, label, p))
        }
        Requirement::NoReactionPlayed => action.is_some_and(|a| !a.reaction_played),
        Requirement::OwnAshNotEmpty => !st.seats[seat.index()].ash.is_empty(),
        Requirement::OwnAshHas(f) => st.seats[seat.index()].ash.iter().any(|&c| f.matches(c)),
        Requirement::ContestsACard => st
            .contested_groups()
            .into_iter()
            .flatten()
            .any(|i| st.contest_owner(i) == seat),
        Requirement::PreyAshNotEmpty => !st.seats[st.prey(seat).index()].ash.is_empty(),
        Requirement::PreyAshAnyNotEmpty => {
            let ps = &st.seats[st.prey(seat).index()];
            !ps.ash.is_empty() || !ps.ash_crypt.is_empty()
        }
        Requirement::NoGreatBeastControlled => !st.minions_of(seat).any(|m| {
            matches!(
                st.minions[m.index()].kind,
                crate::state::MinionKind::GreatBeast { .. }
            )
        }),
        Requirement::UncontrolledAtLeast(n) => {
            st.seats[seat.index()].uncontrolled.len() >= n as usize
        }
        Requirement::ActorInfernal => actor.is_some_and(|m| st.is_infernal(m)),
        Requirement::ActorSeraph => actor.is_some_and(|m| st.is_seraph(m)),
        // Meat Hook: the bearer's opponent with Potence, read live.
        Requirement::ActorHasDiscipline(d) => actor.is_some_and(|m| st.has_discipline(m, d)),
        Requirement::IsEquipAction => action.is_some_and(|a| a.is_equip_action(st)),
        Requirement::ActingGotEquipment => {
            action.is_some_and(|a| !a.gotten_equipment(st).is_empty())
        }
        Requirement::LastCombatantsReady => {
            action.and_then(|a| a.last_combat).is_some_and(|pair| {
                actor.is_none_or(|m| pair.contains(&m))
                    && pair
                        .iter()
                        .all(|&m| st.minions[m.index()].ready() && !st.barred_from_new_combat(m))
                    && !st.sworn_apart(pair[0], pair[1])
            })
        }
        Requirement::OtherOwnClanFoughtLastCombat(clan) => {
            action.and_then(|a| a.last_combat).is_some_and(|pair| {
                actor.is_some_and(|h| {
                    (0..2).any(|i| {
                        let m = pair[i];
                        let o = pair[1 - i];
                        m != h
                            && st.minions[m.index()].owner == seat
                            && st.minions[m.index()].clan() == Some(clan)
                            && st.minions[o.index()].ready()
                            && !st.barred_from_new_combat(h)
                            && !st.barred_from_new_combat(o)
                            && !st.sworn_apart(h, o)
                    })
                })
            })
        }
        Requirement::NotPlayedThisAction(name) => {
            action.is_none_or(|a| !a.played.iter().any(|&(_, n)| n == name))
        }
        Requirement::ActorNotPlayedThisAction(name) => {
            action.is_none_or(|a| !a.played.iter().any(|&(m, n)| n == name && Some(m) == actor))
        }
        Requirement::PreyAshHasPair => {
            let ash = &st.seats[st.prey(seat).index()].ash;
            ash.iter()
                .any(|c| ash.iter().filter(|&x| x == c).count() >= 2)
        }
        Requirement::ControlsReadyTitled(classes) => st.minions_of(seat).any(|m| {
            st.minions[m.index()].ready() && classes.iter().any(|c| c.matches(st.title_of(m)))
        }),
        Requirement::ControlsReadySectCapacityAtLeast(sect, n) => st.minions_of(seat).any(|m| {
            st.minions[m.index()].ready()
                && st.sect_of(m) == Some(sect)
                && st.capacity_by(m, seat).is_some_and(|c| c >= n)
        }),
        Requirement::ControlsReadyOfSect(sect, n) => {
            st.minions_of(seat)
                .filter(|&m| st.minions[m.index()].ready() && st.sect_of(m) == Some(sect))
                .count()
                >= n as usize
        }
        Requirement::ControlsReadySect(sects) => st.minions_of(seat).any(|m| {
            let v = &st.minions[m.index()];
            v.ready() && st.sect_of(m).is_some_and(|s| sects.contains(&s))
        }),
        Requirement::RangeClose => combat.is_some_and(|c| c.range == Range::Close),
        Requirement::RangeLong => combat.is_some_and(|c| c.range == Range::Long),
        Requirement::FirstRound => combat.is_some_and(|c| c.round == 1),
        Requirement::StrikingWithGun => combat.is_some_and(|c| {
            actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                c.sides[i].strike_source.is_some_and(|w| {
                    is_gun(st.cards[w.index()].card) && st.cards[w.index()].host == actor
                })
            })
        }),
        Requirement::StrikingWithUnloadedGun => combat.is_some_and(|c| {
            actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                c.sides[i].strike_source.is_some_and(|w| {
                    let card = st.cards[w.index()].card;
                    is_gun(card)
                        && !lookup(card).is_some_and(|d| {
                            d.modes.iter().any(|m| m.effects.contains(&Effect::NoAmmo))
                        })
                        && st.cards[w.index()].host == actor
                        && !c.ammo.iter().any(|&(g, _)| g == w)
                })
            })
        }),
        Requirement::StrikingWeaponUsedBefore => combat.is_some_and(|c| {
            actor.and_then(|m| c.side_of_minion(m)).is_some_and(|i| {
                c.sides[i]
                    .strike_source
                    .is_some_and(|w| c.weapon_uses.iter().filter(|&&u| u == w).count() >= 2)
            })
        }),
        Requirement::StrikingWithMeleeWeapon => combat.is_some_and(|c| {
            side.is_some_and(|i| {
                c.sides[i].strike_source.is_some_and(|w| {
                    // Rowan Ring's torpor strike too: a legal no-op, offered
                    // (rules-digest D14).
                    is_melee_weapon(st.cards[w.index()].card) && st.cards[w.index()].host == actor
                })
            })
        }),
        Requirement::ActorChosenForContractOnOpponent => combat.is_some_and(|c| {
            side.is_some_and(|i| {
                let (me, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
                (0..st.cards.len()).any(|k| {
                    let card = &st.cards[k];
                    card.present()
                        && card.host == Some(foe)
                        && crate::library::LIBRARY[card.card as usize]
                            .labels
                            .contains(&crate::library::Label::Contract)
                        && st.chosen_for_contract(crate::state::CardId(k as u32), me)
                })
            })
        }),
        Requirement::OpponentInflictedThisRound { damage, aggravated } => combat.is_some_and(|c| {
            side.is_some_and(|i| {
                c.sides[i].struck_round >= damage
                    || c.sides[i].struck_round_aggravated >= aggravated
            })
        }),
        Requirement::ActorActingInCombat => combat
            .zip(action)
            .zip(actor)
            .is_some_and(|((c, a), m)| c.acting_in(a) == m),
        Requirement::StrikeInflictsAtLeast(n) => combat.zip(actor).is_some_and(|(c, m)| {
            c.side_of_minion(m).is_some_and(|i| {
                let o = &c.sides[1 - i];
                o.pending.total().min(o.strike_damage.total())
                    + o.unpreventable
                    + o.unpreventable_aggravated
                    >= n
            })
        }),
        Requirement::ActorMoreBloodThanOpponent => combat.zip(actor).is_some_and(|(c, m)| {
            c.opponent_of(m)
                .is_some_and(|o| st.minions[m.index()].blood > st.minions[o.index()].blood)
        }),
        Requirement::OpponentIsActing => combat.is_some_and(|c| {
            actor
                .and_then(|m| c.side_of_minion(m))
                .is_some_and(|i| action.is_some_and(|a| c.sides[1 - i].minion == a.acting))
        }),
        Requirement::UsedWeaponThisRound => combat.is_some_and(|c| {
            actor
                .and_then(|m| c.side_of_minion(m))
                .is_some_and(|i| c.sides[i].used_weapon(st).is_some())
        }),
        Requirement::ActorSeduced => {
            actor.is_some_and(|m| st.minions[m.index()].counter(MinionCounter::Seduction) > 0)
        }
        Requirement::ActorDamagedThisRound => combat.is_some_and(|c| {
            actor
                .and_then(|m| c.side_of_minion(m))
                .is_some_and(|i| c.sides[i].damaged_round)
        }),
        Requirement::NotFirstRound => combat.is_some_and(|c| c.round > 1),
        Requirement::PreviousRoundLong => combat.is_some_and(|c| c.round > 1 && !c.prev_close),
        Requirement::ActorUndamagedLastRound => combat.is_some_and(|c| {
            actor
                .and_then(|m| c.side_of_minion(m))
                .is_some_and(|i| c.sides[i].damage_last_round == 0)
        }),
        // A combatant removed from the game as the combat ends is not ready
        // then (Illusions of the Kindred's vampire: LSJ 20031008).
        Requirement::BothCombatantsReady => combat.is_some_and(|c| {
            c.both_ready(st) && c.sides.iter().all(|s| !c.remove_at_end.contains(&s.minion))
        }),
        Requirement::BothCombatantsOthersVampires => combat.is_some_and(|c| {
            c.sides.iter().all(|s| {
                let v = &st.minions[s.minion.index()];
                v.is_vampire() && v.owner != seat
            })
        }),
        Requirement::BothCombatantsSect(sect) => combat.is_some_and(|c| {
            c.sides.iter().all(|s| {
                st.minions[s.minion.index()].is_vampire() && st.sect_of(s.minion) == Some(sect)
            })
        }),
        Requirement::SectCombatWithYours(sect) => combat.is_some_and(|c| {
            let of =
                |m: MinionId| st.minions[m.index()].is_vampire() && st.sect_of(m) == Some(sect);
            let (a, b) = (c.sides[0].minion, c.sides[1].minion);
            of(a)
                && of(b)
                && (st.minions[a.index()].owner == seat || st.minions[b.index()].owner == seat)
        }),
        Requirement::AnarchCardInAshAndHand => {
            let s = &st.seats[seat.index()];
            !s.hand.is_empty()
                && s.ash.iter().any(|&c| {
                    LIBRARY[c as usize]
                        .labels
                        .contains(&crate::library::Label::RequiresAnarch)
                })
        }
        Requirement::CombatWouldEnd => combat.is_some_and(|c| c.would_end() && !c.end_fixed),
        Requirement::ActorReady => actor.is_some_and(|m| st.minions[m.index()].ready()),
        // The prevention half of a card needs damage to prevent; a mode
        // with another window (Indomitability [FOR]'s press) is unaffected
        // outside the prevention step.
        Requirement::OpponentGoingToTorpor => combat
            .zip(side)
            .is_some_and(|(c, i)| crate::combat::going_to_torpor(st, c, 1 - i)),
        Requirement::ActorGoingToTorpor => combat
            .zip(side)
            .is_some_and(|(c, i)| crate::combat::going_to_torpor(st, c, i)),
        Requirement::ActorNotGoingDown => combat
            .zip(side)
            .is_some_and(|(c, i)| !crate::combat::going_down(st, c, i)),
        Requirement::ActorBeingBurned => combat.zip(side).is_some_and(|(c, i)| {
            crate::combat::going_down(st, c, i) && !crate::combat::going_to_torpor(st, c, i)
        }),
        Requirement::OwnCombatantDamagePending { aggravated } => combat.is_some_and(|c| {
            c.side_of(seat).is_some_and(|i| {
                if aggravated {
                    crate::combat::destruction_pending(st, c, i)
                } else {
                    c.sides[i].pending.normal > 0
                }
            })
        }),
        Requirement::InflictedThisRound => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[i].inflicted_round > 0),
        Requirement::OpponentJustLostToDamage => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[1 - i].just_lost == 1),
        Requirement::ActorBlockedThisCombat => {
            combat.is_some_and(|c| c.blocker.is_some() && c.blocker == actor)
        }
        Requirement::OpposingStrikingWithRangedWeapon => combat.zip(side).is_some_and(|(c, i)| {
            let o = &c.sides[1 - i];
            o.strike.is_some_and(|k| k.ranged())
                && o.strike_source
                    .is_some_and(|w| is_weapon(st.cards[w.index()].card))
        }),
        Requirement::DamagePending => combat.zip(side).is_some_and(|(c, i)| match c.step {
            Step::Prevent(p) => p == i && c.sides[i].pending.total() > 0,
            _ => true,
        }),
        Requirement::NonAggravatedDamagePending => {
            combat.zip(side).is_some_and(|(c, i)| match c.step {
                Step::Prevent(p) => p == i && c.sides[i].pending.normal > 0,
                _ => true,
            })
        }
        Requirement::AggravatedDamagePending => {
            combat.zip(side).is_some_and(|(c, i)| match c.step {
                Step::Prevent(p) => p == i && c.sides[i].pending.aggravated > 0,
                _ => true,
            })
        }
        Requirement::GunStrikeDamagePending => {
            combat.zip(side).is_some_and(|(c, i)| match c.step {
                Step::Prevent(p) => {
                    p == i && c.sides[i].pending.gun + c.sides[i].pending.gun_aggravated > 0
                }
                _ => true,
            })
        }
        Requirement::MeleeWeaponStrikeDamagePending => {
            combat.zip(side).is_some_and(|(c, i)| match c.step {
                Step::Prevent(p) => {
                    let s = &c.sides[i];
                    p == i
                        && c.sides[1 - i].melee_struck
                        && s.strike_damage.total().min(s.pending.total()) > 0
                }
                _ => false,
            })
        }
        Requirement::NonGunDamagePending => combat.zip(side).is_some_and(|(c, i)| match c.step {
            Step::Prevent(p) => {
                let d = c.sides[i].pending;
                p == i && d.total() > d.gun + d.gun_aggravated
            }
            _ => true,
        }),
        // Card and host predicates.
        Requirement::SourceHeldWhenBlocking
        | Requirement::ControllerControlsHost
        | Requirement::HostReady
        | Requirement::ActivePoxed
        | Requirement::ActiveControlsReadyClan(_)
        | Requirement::HostVampire
        | Requirement::HostAlly => true,
        Requirement::NoContinuePress => combat.is_some_and(|c| !c.press_continue),
        Requirement::ContinuePressStands => combat.is_some_and(|c| c.press_continue),
        // A joint block's vampire not picked has blocked too (Coterie
        // Tactics; LSJ 20090309).
        Requirement::ActorHasBlocked => action.is_some_and(|a| {
            a.blocker.is_some() && a.blocker == actor
                || actor.is_some_and(|m| a.joint_blocked.is_some_and(|(j, _)| j == m))
        }),
        Requirement::ActorTitleIn(classes) => actor.is_some_and(|m| {
            let t = st.title_of(m);
            classes.iter().any(|c| c.matches(t)) || st.meets_sect_and_title_requirements(m)
        }),
        Requirement::ActorTitleNotIn(classes) => actor.is_some_and(|m| {
            let t = st.title_of(m);
            !classes.iter().any(|c| c.matches(t))
        }),
        // An ally playing a card "as a vampire" is read so by that card
        // only (`plays_card_as_vampire`, the play's listing).
        Requirement::ActorSectIn(sects) => actor.is_some_and(|m| {
            st.sect_of(m).is_some_and(|s| sects.contains(&s))
                || st.meets_sect_and_title_requirements(m)
        }),
        Requirement::ActorCapacityAtLeast(n) => {
            actor.is_some_and(|m| st.capacity_by(m, seat).is_some_and(|c| c >= n))
        }
        Requirement::IsPolitical => action.is_some_and(|a| a.kind == ActionKind::Political),
        Requirement::NotPolitical => action.is_some_and(|a| a.kind != ActionKind::Political),
        Requirement::PollingStep => political.is_some_and(|r| r.step == RefStep::Polling),
        Requirement::ControlsNoReadyClan(clan) => !st
            .minions_of(seat)
            .any(|m| st.minions[m.index()].ready() && st.minions[m.index()].clan() == Some(clan)),
        Requirement::ActorNotForcedYet => {
            political.is_some_and(|r| actor.is_some_and(|m| !r.forcers.contains(&m)))
        }
        Requirement::AnyPollingStep => referendum.is_some_and(|r| r.step == RefStep::Polling),
        Requirement::ActorActing => action.zip(actor).is_some_and(|(a, m)| a.acting == m),
        Requirement::GehennaInPlay(n) => st.gehenna_in_play() >= n as usize,
        Requirement::NamedInPlay(name) => st.named_in_play(name),
        Requirement::NoneNamedInPlay(name) => !st.named_in_play(name),
        Requirement::TargetSeatControlsNoReadyTitled(_)
        | Requirement::SourceBloodOdd
        | Requirement::HostHolds(_)
        | Requirement::ActorYoungerThanSource
        | Requirement::PreyControlsNoReadySect(_) => true,
        Requirement::GehennaOfOthersInPlay(n) => st.gehenna_of_others(seat) >= n as usize,
        Requirement::NoGehennaInPlay => st.gehenna_in_play() == 0,
        Requirement::RescuedFromTorpor => action.is_some_and(|a| {
            a.is_rescue() && a.outcome == Some(crate::actions::Outcome::Successful)
        }),
        Requirement::ActionSuccessful => action.is_some_and(|a| {
            matches!(
                a.outcome,
                Some(crate::actions::Outcome::Successful | crate::actions::Outcome::Fizzled)
            )
        }),
        Requirement::ActionNotFizzled => {
            action.is_some_and(|a| a.outcome == Some(crate::actions::Outcome::Successful))
        }
        Requirement::ActionHadCombat => action.is_some_and(|a| a.last_combat.is_some()),
        Requirement::ActionDuringOrHadCombat => action
            .is_some_and(|a| a.state != ActionState::AfterResolution || a.last_combat.is_some()),
        Requirement::ActionCostBlood => action.is_some_and(|a| a.blood_cost > 0),
        Requirement::ActionDirected => action.is_some_and(|a| a.directed_seat(st).is_some()),
        Requirement::ActorDiablerised => action
            .zip(actor)
            .is_some_and(|(a, m)| a.diablerist == Some(m)),
        Requirement::ActingOtherController => action.is_some_and(|a| a.seat != seat),
        Requirement::OtherActingControlled => {
            action.is_some_and(|a| a.seat == seat && actor != Some(a.acting))
        }
        Requirement::OwnActing => action.is_some_and(|a| a.seat == seat),
        Requirement::ActionRequiresAnarch => action.is_some_and(|a| a.requires_anarch(st)),
        Requirement::NoSlaveInstead => action.is_some_and(|a| {
            a.seat == seat
                && a.slave.is_none()
                && !a.continued
                && matches!(a.state, crate::actions::ActionState::Blocked(_))
        }),
        Requirement::CallerTitledOfSect(sect) => {
            referendum.and_then(|r| r.calling).is_some_and(|m| {
                st.sect_of(m) == Some(sect) && st.title_of(m) != crate::crypt::Title::None
            })
        }
        Requirement::MaskCapable => match (action, actor) {
            (Some(a), Some(m)) => mask_capable(st, a, m),
            _ => false,
        },
        Requirement::NoReadyBlackHand => !(0..st.minions.len()).any(|i| {
            let m = MinionId(i as u32);
            st.minions[i].ready() && st.is_black_hand(m)
        }),
        Requirement::BlackHandVampireInPlay => (0..st.minions.len()).any(|i| {
            let v = &st.minions[i];
            v.in_play && v.is_vampire() && st.is_black_hand(MinionId(i as u32))
        }),
        Requirement::NoActionUnderway => {
            action.is_none() && combat.is_none() && referendum.is_none()
        }
        Requirement::ActionUnderway => action.is_some(),
        Requirement::ControlsReadyVampires(n) => {
            st.minions_of(seat)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && v.is_vampire()
                })
                .count()
                >= n as usize
        }
        Requirement::ControlsReadyImbued => st
            .minions_of(seat)
            .any(|m| st.minions[m.index()].ready() && st.minions[m.index()].is_imbued()),
        Requirement::ReadyImbuedInPlay => st.ready_imbued_in_play(),
        Requirement::ActingSectIn(sects) => {
            action.is_some_and(|a| st.sect_of(a.acting).is_some_and(|s| sects.contains(&s)))
        }
        Requirement::ActingNamed(n) => {
            action.is_some_and(|a| st.minions[a.acting.index()].name() == n)
        }
        Requirement::ActingTitleIn(classes) => action.is_some_and(|a| {
            let t = st.title_of(a.acting);
            classes.iter().any(|c| c.matches(t))
        }),
        Requirement::ControlsCardWith(reqs) => (0..st.cards.len()).any(|i| {
            let id = crate::state::CardId(i as u32);
            st.cards[i].present()
                && st.card_controller(id) == seat
                && reqs
                    .iter()
                    .all(|&r| holds_for_card_target(r, st, seat, actor, id))
        }),
        Requirement::ActingUntitled => {
            action.is_some_and(|a| st.title_of(a.acting) == crate::crypt::Title::None)
        }
        Requirement::ActingSectNot(sect) => {
            action.is_some_and(|a| st.sect_of(a.acting) != Some(sect))
        }
        Requirement::ActingLacksDiscipline(d) => {
            action.is_some_and(|a| st.discipline_level(a.acting, d) == 0)
        }
        Requirement::ActingHasDiscipline(d) => {
            action.is_some_and(|a| st.discipline_level(a.acting, d) > 0)
        }
        Requirement::ActingLacksSuperior(d) => {
            action.is_some_and(|a| st.discipline_level(a.acting, d) < 2)
        }
        Requirement::ActingNotClan(c) => {
            action.is_some_and(|a| st.minions[a.acting.index()].clan() != Some(c))
        }
        Requirement::ActingNotAllyOf(labels) => {
            action.is_some_and(|a| !st.ally_of(a.acting, labels))
        }
        Requirement::HuntWouldSucceed => action.is_some_and(|a| {
            a.is_hunt() && st.hunt_gains(a.acting) && st.hunt_amount(a.acting, a.hunt_base()) > 0
        }),
        Requirement::ActorChosenForContractOnActing => action.zip(actor).is_some_and(|(a, m)| {
            (0..st.cards.len()).any(|k| {
                let card = &st.cards[k];
                card.present()
                    && card.host == Some(a.acting)
                    && crate::library::LIBRARY[card.card as usize]
                        .labels
                        .contains(&crate::library::Label::Contract)
                    && st.chosen_for_contract(crate::state::CardId(k as u32), m)
            })
        }),
        Requirement::DirectedHandNotEmpty => action
            .and_then(|a| a.directed_seat(st))
            .is_some_and(|t| !st.seats[t.index()].hand.is_empty()),
        // Target predicates (`holds_for_minion`).
        Requirement::ControlledByDirectedSeat
        | Requirement::TargetHoldsActionEquipment
        | Requirement::CardBecameRetainer
        | Requirement::DirectedSeatHuntedSinceYourLastTurn
        | Requirement::NotHost
        | Requirement::OtherThanPlayer
        | Requirement::TargetFoughtPlayer
        | Requirement::YoungerThanPlayer
        | Requirement::SameSectAsPlayer
        | Requirement::SameClanAsPlayer
        | Requirement::ActionCardToAsh
        | Requirement::DirectedAtCardItIsOn
        | Requirement::YoungerThanHost
        | Requirement::NotOlderThanPlayer
        | Requirement::TargetClan(_)
        | Requirement::PredatorsPredator
        | Requirement::TargetPrey
        | Requirement::TargetPredator
        | Requirement::TargetPoolMoreThanYours
        | Requirement::TargetPredatorOrPrey
        | Requirement::TargetSeatFailedBleedSinceYourLastTurn
        | Requirement::TargetAshAtLeast(_)
        | Requirement::TargetAshHasLibraryCard
        | Requirement::TargetHasUncontrolled
        | Requirement::TargetSeatHasEdgeAsDeclared => true,
        // Still the predator once the action ousted them (Donald Cargill,
        // LSJ 20090115-2).
        Requirement::ActingByPredator => {
            action.is_some_and(|a| a.seat == st.predator_keeping(seat, a.seat) && a.seat != seat)
        }
        Requirement::MoreThanTwoLeft => st.living() > 2,
        Requirement::TargetSubtypeNotIn(_)
        | Requirement::TargetUniqueMinion
        | Requirement::TargetSlave
        | Requirement::MayBeLocked => true,
        Requirement::ActorBloodAtLeast(n) => {
            actor.is_some_and(|m| st.minions[m.index()].blood >= n)
        }
        // The kinds an ally takes (rulebook "Allies"), the card's own
        // requirements read: no blood cost, clan, Discipline, sect, title
        // or vampire.
        Requirement::ActionAllyCouldTake => action.is_some_and(|a| {
            use crate::decision::ActionKind as K;
            let kind = matches!(
                a.kind,
                K::Bleed | K::Equip | K::EquipFrom | K::Recruit | K::Employ | K::Card | K::BurnCard
            );
            kind && a.source.is_none()
                && a.card.is_none_or(|p| {
                    let lib = &LIBRARY[p.card as usize];
                    let tags = lib.modes[library_mode(p.card, p.mode as usize)].tags;
                    matches!(
                        lib.blood_cost,
                        crate::library::Cost::None | crate::library::Cost::Fixed(0)
                    ) && lib.clans.is_empty()
                        && !tags.iter().any(|t| is_discipline(t))
                        && !lib.types.contains(&CardType::PoliticalAction)
                        && lookup(p.card).is_none_or(|d| {
                            d.modes[p.mode as usize].effects.iter().all(|e| {
                                !matches!(e, Effect::HuntAction | Effect::DeclareAction(K::Hunt))
                            }) && !d.modes[p.mode as usize].requires.iter().any(|r| {
                                matches!(
                                    r,
                                    Requirement::ActorVampire
                                        | Requirement::ActorSectIn(_)
                                        | Requirement::ActorTitleIn(_)
                                )
                            })
                        })
                })
        }),
        // Never outside an action (a reaction; rules-qa 122.1).
        Requirement::NotActingMethuselah => action
            .map(|a| a.seat)
            .or(st.acting.map(|m| st.minions[m.index()].owner))
            .is_some_and(|s| s != seat),
        Requirement::DirectedAtActor => action.zip(actor).is_some_and(|(a, m)| {
            a.directed_seat(st).is_some() && a.target_minions().any(|t| t == m)
        }),
        // An equal capacity passes; an ally is never older (D30).
        Requirement::ActingNotOlder => action
            .zip(actor)
            .is_some_and(|(a, m)| !st.younger_by(m, a.acting, seat)),
        Requirement::ControlsNoReadyVampireNotOfSect(sect) => !st.minions_of(seat).any(|m| {
            st.minions[m.index()].ready()
                && st.minions[m.index()].is_vampire()
                && st.sect_of(m) != Some(sect)
        }),
        Requirement::PlayedRedirectsBleedToYou => played.is_some_and(|p| {
            lookup(p.card)
                .and_then(|d| d.modes.get(p.mode as usize))
                .is_some_and(|m| {
                    m.effects.iter().any(|e| match e {
                        Effect::RedirectBleed => p.target == Target::Seat(seat),
                        Effect::RedirectBleedToActingPrey => {
                            action.is_some_and(|a| st.prey(a.seat) == seat)
                        }
                        _ => false,
                    })
                })
        }),
        Requirement::PlayedByNotOfSect(sect) => played
            .and_then(|p| p.actor)
            .is_some_and(|m| st.sect_of(m) != Some(sect)),
        Requirement::OpponentWithoutFlight => combat.is_some_and(|c| {
            c.side_of(seat)
                .is_some_and(|i| st.discipline_level(c.sides[1 - i].minion, "flight") == 0)
        }),
        Requirement::ActorInflictedInLastCombat => action.zip(actor).is_some_and(|(a, m)| {
            st.minions[m.index()].ready() && a.last_combat_inflicted.contains(&m)
        }),
        Requirement::BlockerNotOlder => action.is_some_and(|a| {
            a.blocked_by
                .last()
                .is_some_and(|&b| !st.younger_by(a.acting, b, seat))
        }),
        Requirement::ActorBloodAtMost(n) => actor.is_some_and(|m| st.minions[m.index()].blood <= n),
        Requirement::AttemptingNotAllyOf(labels) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => !st.ally_of(m, labels),
            _ => false,
        }),
        Requirement::DirectedAtActorOrItsCard => action.zip(actor).is_some_and(|(a, m)| {
            a.directed_seat(st).is_some()
                && (a.target_minions().any(|t| t == m)
                    || matches!(a.target, Target::Card(c) if st.cards[c.index()].host == Some(m)))
        }),
        Requirement::PlayedNotByActing => {
            played.is_some_and(|p| action.is_none_or(|a| p.actor != Some(a.acting)))
        }
        Requirement::PlayedByLacksDiscipline(d) => played
            .and_then(|p| p.actor)
            .is_some_and(|m| st.discipline_level(m, d) == 0),
        // Orlando Oriundus's bar: his controller's vampires, while he is
        // ready (the doubling's stat, read live).
        Requirement::MultiplierAllowedOnActing => political.is_some_and(|r| {
            r.calling.is_some_and(|c| {
                let owner = st.minions[c.index()].owner;
                !r.doubled.contains(&c)
                    && !st.minions_of(owner).any(|m| {
                        st.printed_mod(
                            m,
                            Stat::DoublesControllersVotes,
                            crate::state::PrintedCtx::default(),
                        ) > 0
                    })
            })
        }),
        Requirement::CanAttemptBlock
        | Requirement::CanAttemptBlockAnyone
        | Requirement::CanAttemptBlockLocked
        | Requirement::ActionWeaponEquippable
        | Requirement::PoliticalCardToAsh => true, // engine-checked
        Requirement::IsWeaponEquip => action.is_some_and(|a| {
            let weapon = |c: u16| {
                LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Weapon)
            };
            a.printed_ctx(st, None).equip_weapon
                || a.kind == crate::decision::ActionKind::EquipFrom
                    && a.taken.iter().any(|&c| weapon(st.cards[c.index()].card))
        }),
        Requirement::BleedTargetPoolAtMost(n) => action
            .and_then(|a| a.bleed_target)
            .is_some_and(|t| st.seats[t.index()].pool <= n as i32),
        Requirement::BleedTargetControlsReadySect(sect) => {
            action.and_then(|a| a.bleed_target).is_some_and(|t| {
                st.minions_of(t).any(|v| {
                    let x = &st.minions[v.index()];
                    x.ready() && x.is_vampire() && st.sect_of(v) == Some(sect)
                })
            })
        }
        Requirement::AttemptingSectIn(sects) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.sect_of(m).is_some_and(|s| sects.contains(&s)),
            _ => false,
        }),
        Requirement::AnyAttemptNeedsIntercept => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => a.stealth(st) > a.intercept_of(st, m),
            _ => false,
        }),
        Requirement::ActionRequiresDiscipline(disc) => {
            action.is_some_and(|a| a.requires_discipline(st, disc))
        }
        Requirement::ActionBurnsBloodOrInflictsDamage => action.is_some_and(|a| {
            a.mode_effects(st).iter().any(|e| match e {
                Effect::TargetBurnsBlood(_)
                | Effect::DamageTarget(_)
                | Effect::UnpreventableDamageTarget(_)
                | Effect::AggravatedDamageTarget(_) => true,
                Effect::TargetBurnLife(_) => a
                    .target_minion()
                    .is_some_and(|m| st.minions[m.index()].is_vampire()),
                _ => false,
            })
        }),
        Requirement::ActionRequiresClanOrDiscipline(clan, disc) => action.is_some_and(|a| {
            let from_card = a
                .card
                .is_some_and(|p| LIBRARY[p.card as usize].clans.contains(&clan));
            let from_source = a.source.zip(a.ability).is_some_and(|(src, ab)| {
                src.mode(st, ab).requires.iter().any(|r| match r {
                    Requirement::ActorClan(c) => *c == clan,
                    _ => false,
                })
            });
            from_card || from_source || a.requires_discipline(st, disc)
        }),
        Requirement::NoVampireNamedButInCrypt(name) => {
            !st.minions_of(seat)
                .any(|m| st.minions[m.index()].name() == name)
                && st.seats[seat.index()]
                    .crypt
                    .iter()
                    .any(|&c| crate::crypt::CRYPT[c as usize].name == name)
        }
        Requirement::HostCombatOpponentNotReady
        | Requirement::HostCombatOpposingVampireNotReady
        | Requirement::HostUsedDisciplines(_) => true, // engine-checked
        Requirement::DirectedAtYourOtherOfSect(sect) => action.is_some_and(|a| {
            a.directed_seat(st).is_some()
                && a.target_minions().any(|m| {
                    st.minions[m.index()].owner == seat
                        && Some(m) != actor
                        && st.sect_of(m) == Some(sect)
                })
        }),
        Requirement::DirectedAtYourReadyClan(clan) => action.is_some_and(|a| {
            a.directed_seat(st).is_some()
                && a.target_minions().any(|m| {
                    let v = &st.minions[m.index()];
                    v.owner == seat && v.ready() && v.clan() == Some(clan)
                })
        }),
        Requirement::TermsChoseYourReadyClan(clan) => political.is_some_and(|r| {
            r.terms.minions.iter().any(|&m| {
                let v = &st.minions[m.index()];
                v.owner == seat && v.ready() && v.clan() == Some(clan)
            })
        }),
        // Charming Lobby, whatever it called (LSJ 20090430).
        Requirement::OwnActionCardToAsh => action.is_some_and(|a| {
            a.seat == seat
                && (a.lobby.is_some()
                    || a.card.is_some() && !a.card_entered_play && !a.card_returned)
        }),
        Requirement::OwnActionCardCosts(kind) => action.is_some_and(|a| {
            a.seat == seat
                && a.card.is_some_and(|p| {
                    let blood = blood_cost(st, p.card, p.x);
                    let pool = pool_cost(st, seat, p.card, Target::Minion(a.acting));
                    match kind {
                        CostSource::Line => {
                            blood > a.blood_reduction && st.minions[a.acting.index()].is_vampire()
                        }
                        CostSource::Cache => a.kind == crate::decision::ActionKind::Equip,
                        CostSource::SunsetStrip => mortal_hire(p.card) && (blood > 0 || pool > 0),
                        CostSource::LockPool(_) => pool > a.cost_reduction as i32,
                        CostSource::Hackerspace => {
                            a.kind == crate::decision::ActionKind::Equip
                                && st.sect_of(a.acting) == Some(Sect::Anarch)
                        }
                        CostSource::BearerEquip => a.kind == crate::decision::ActionKind::Equip,
                        _ => blood > 0 || pool > 0,
                    }
                })
        }),
        Requirement::PlainEquipFromHandOncePerTurn => action.is_some_and(|a| {
            a.kind == crate::decision::ActionKind::Equip
                && a.card.is_some_and(|p| plain_equipment(p.card))
                && !st
                    .turn_uses
                    .contains(&(AbilitySource::Vampire(a.acting), u8::MAX - 1))
        }),
        Requirement::AttemptingAllyOrYounger => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                st.minions[m.index()].is_ally() || st.younger_by(m, a.acting, seat)
            }
            _ => false,
        }),
        Requirement::AttemptingYoungerVampire => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                st.minions[m.index()].is_vampire() && st.younger_by(m, a.acting, seat)
            }
            _ => false,
        }),
        Requirement::AttemptingCapacityAtLeast(n) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.capacity_by(m, seat).is_some_and(|c| c >= n),
            _ => false,
        }),
        Requirement::ActorNotClan(c) => {
            actor.is_some_and(|m| st.minions[m.index()].clan() != Some(c))
        }
        Requirement::ActorNotBlackHand => actor.is_some_and(|m| !st.is_black_hand(m)),
        Requirement::ActingBlackHand => action.is_some_and(|a| st.is_black_hand(a.acting)),
        Requirement::ActingNotBlackHand => action.is_some_and(|a| !st.is_black_hand(a.acting)),
        Requirement::ActingNotSeraph => action.is_some_and(|a| !st.is_seraph(a.acting)),
        Requirement::AttemptingBlackHand => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.is_black_hand(m),
            _ => false,
        }),
        Requirement::ActorBlackHand => actor.is_some_and(|m| st.is_black_hand(m)),
        Requirement::ControlsReadyBlackHand => st
            .minions_of(seat)
            .any(|m| st.minions[m.index()].ready() && st.is_black_hand(m)),
        Requirement::ControlsReadySeraph => st
            .minions_of(seat)
            .any(|m| st.minions[m.index()].ready() && st.is_seraph(m)),
        Requirement::OwnMinionInCombat => {
            combat.is_some_and(|cb| cb.sides.iter().any(|s| s.seat == seat))
        }
        Requirement::AttemptingClan(c) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.clan_or_creed(m) == Some(c),
            _ => false,
        }),
        // Any minion's: in combat the opponent burned it (LSJ 20090922); by
        // the action, not a referendum's or a side effect's (RTR 19960124).
        Requirement::ActorBurnedMinion => actor.is_some_and(|m| {
            combat.is_some_and(|c| c.burned_minions.iter().any(|&(b, _)| b == m))
                || action.is_some_and(|a| {
                    a.acting == m && !a.burned_owners.is_empty() && a.diablerist != Some(m)
                })
        }),
        Requirement::ActorBurnedTitled { min_votes } => actor.is_some_and(|m| {
            let worth = |t: Title| t != Title::None && crate::state::title_votes(t) >= min_votes;
            combat.is_some_and(|c| c.burned_titles.iter().any(|&(b, t)| b == m && worth(t)))
                || action.is_some_and(|a| {
                    a.acting == m
                        && a.diablerist != Some(m)
                        && a.burned_owners.iter().any(|&(_, t, _)| worth(t))
                })
        }),
        Requirement::ActorBurnedContracted => actor.is_some_and(|m| {
            combat.is_some_and(|c| c.burned_contracted.contains(&m))
                || action.is_some_and(|a| {
                    a.acting == m && a.diablerist != Some(m) && a.burned_contracted
                })
        }),
        Requirement::ActorBurnedPreyMinion => actor.is_some_and(|m| {
            let prey = st.prey(st.minions[m.index()].owner);
            combat.is_some_and(|c| c.burned_minions.contains(&(m, prey)))
                || action.is_some_and(|a| {
                    a.acting == m && a.burned_owners.iter().any(|&(s, _, _)| s == prey)
                })
        }),
        Requirement::AttemptingVampire => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.minions[m.index()].is_vampire(),
            _ => false,
        }),
        Requirement::AttemptingAlly => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => st.minions[m.index()].is_ally(),
            _ => false,
        }),
        Requirement::BledAtLeast(n) => action.is_some_and(|a| a.bleed_resolved && a.bled >= n),
        Requirement::IsRecruit => action.is_some_and(|a| a.kind == ActionKind::Recruit),
        // "Not usable by a vampire with more than 0 intercept" (Legwork).
        Requirement::NotVampireWithInterceptAbove(n) => actor.is_some_and(|m| {
            !st.minions[m.index()].is_vampire()
                || action.is_some_and(|a| a.own_intercept(st, m) <= n as i32)
        }),
        Requirement::AttemptingVampireWithout(d) => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                st.minions[m.index()].is_vampire() && st.discipline_level(m, d) == 0
            }
            _ => false,
        }),
        Requirement::YourAttemptNeedsIntercept => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                st.minions[m.index()].owner == seat && a.stealth(st) > a.intercept_of(st, m)
            }
            _ => false,
        }),
        Requirement::OthersAttemptNeedsIntercept => action.is_some_and(|a| match a.state {
            ActionState::Attempt(m) => {
                st.minions[m.index()].owner != seat && a.stealth(st) > a.intercept_of(st, m)
            }
            _ => false,
        }),
        Requirement::OtherActingClan(c) => action.is_some_and(|a| {
            actor != Some(a.acting) && st.minions[a.acting.index()].clan() == Some(c)
        }),
        Requirement::OtherActingInfernal => action.is_some_and(|a| {
            actor != Some(a.acting)
                && (st.is_infernal(a.acting) || st.unlocks_as_infernal(a.acting))
        }),
        // Host predicate (`holds_for_host`).
        Requirement::HostUnlocked => true,
        Requirement::OwnTurn => st.active == seat,
        Requirement::ActorMustHunt => actor.is_some_and(|m| st.must_hunt(m)),
        Requirement::DiscardPhaseActionLeft => st.seats[seat.index()].dpa > 0,
        Requirement::NoActionAnnouncedThisTurn => !st.seats[seat.index()].acted_this_turn,
        Requirement::MasterCardPlayed => st.seats[seat.index()].master_played,
        Requirement::LibraryAtLeast(n) => st.seats[seat.index()].library.len() >= n as usize,
        Requirement::LookedLibraryNotEmpty(of) => {
            let held = |s: SeatId| !st.seats[s.index()].library.is_empty();
            match of {
                LibraryOf::Own => held(seat),
                LibraryOf::Prey => held(st.prey(seat)),
                LibraryOf::Active => held(st.active),
                LibraryOf::Any => st.clockwise_from(seat).into_iter().any(held),
            }
        }
        Requirement::AshAtLeast(n) => {
            let s = &st.seats[seat.index()];
            s.ash.len() + s.ash_crypt.len() >= n as usize
        }
        Requirement::ActorCalledReferendum => {
            political.is_some() && action.zip(actor).is_some_and(|(a, m)| a.acting == m)
        }
        Requirement::NoVotesCast => referendum.is_some_and(|r| !r.any_cast()),
        Requirement::ReferendumPassed => action.is_some_and(|a| a.referendum_passed),
        // Held and failed, never canceled (Political Backlash; LSJ
        // 20001019).
        Requirement::ReferendumFailed => action.is_some_and(|a| a.referendum_failed),
        Requirement::Younger
        | Requirement::TargetOlder
        | Requirement::AllyOrYounger
        | Requirement::TargetAllyOrCapacityAtMost(_)
        | Requirement::TargetControllerPoolAtMost(_)
        | Requirement::TargetEnteredSinceYourLastMinionPhase
        | Requirement::TargetEnteredInYourLastInfluencePhase
        | Requirement::ActionTargetsHost
        | Requirement::TargetWeapon => true, // target and card predicates
        Requirement::PlayedByVampireCapacityAtMost(n) => {
            played.and_then(|p| p.actor).is_some_and(|m| {
                st.minions[m.index()].is_vampire()
                    && st.capacity_by(m, seat).is_some_and(|c| c <= n)
            })
        }
        Requirement::PlayedByAllyOrCapacityAtMost(n) => {
            played.and_then(|p| p.actor).is_some_and(|m| {
                st.minions[m.index()].is_ally() || st.capacity_by(m, seat).is_some_and(|c| c <= n)
            })
        }
        Requirement::NoOlderReadyUntitled { clan, sect } => actor.is_some_and(|a| {
            st.older_ready_untitled(clan, sect, a, seat)
                .next()
                .is_none()
        }),
        Requirement::PlayedByYoungerVampire => played
            .and_then(|p| p.actor)
            .zip(actor)
            .is_some_and(|(m, a)| st.minions[m.index()].is_vampire() && st.younger_by(m, a, seat)),
        Requirement::OwnAshVampire => !st.seats[seat.index()].ash_crypt.is_empty(),
        Requirement::OwnAshBurnedVampire {
            superior,
            yours_since_last_turn,
        } => !st
            .ash_burned_vampires(seat, superior, yours_since_last_turn)
            .is_empty(),
        // The end-of-round window of the round it burned in: an ally out of
        // play, the opposing side's.
        Requirement::OpposingAllyBurned => combat.zip(side).is_some_and(|(c, i)| {
            let o = &st.minions[c.sides[1 - i].minion.index()];
            o.is_ally() && !o.in_play
        }),
        Requirement::OpposingVampireBurned => combat
            .zip(side)
            .is_some_and(|(c, i)| c.sides[1 - i].burned_blood.is_some()),
        Requirement::ActorBurnedVampireByAction => actor.is_some_and(|m| {
            action.is_some_and(|a| {
                a.acting == m
                    && a.diablerist != Some(m)
                    && a.burned_owners.iter().any(|&(_, _, k)| k.is_some())
            })
        }),
        Requirement::ActorBurnedPreyVampire => actor.is_some_and(|m| {
            let prey = st.prey(st.minions[m.index()].owner);
            match (combat, side) {
                (Some(c), Some(i)) => {
                    let o = &c.sides[1 - i];
                    c.sides[i].minion == m
                        && o.burned_capacity.is_some()
                        && st.minions[o.minion.index()].owner == prey
                }
                _ => action.is_some_and(|a| {
                    a.acting == m
                        && a.burned_owners
                            .iter()
                            .any(|&(s, _, k)| s == prey && k.is_some())
                }),
            }
        }),
        Requirement::BeingDiablerized => st.burn_wait.0.as_ref().is_some_and(|a| {
            matches!(
                a.queue[0].1,
                crate::control::BurnThen::DiablerieAction { .. }
                    | crate::control::BurnThen::TorporBlock { .. }
                    | crate::control::BurnThen::CombatDiablerie { .. }
            )
        }),
        Requirement::DirectedAtYourMinion => action.is_some_and(|a| {
            a.directed_seats(st).contains(seat)
                && a.target_minions()
                    .any(|m| st.minions[m.index()].owner == seat)
        }),
        Requirement::DirectedAtYourCard(filters) => action.is_some_and(|a| {
            a.target_card().is_some_and(|c| {
                st.card_controller(c) == seat
                    && filters.iter().any(|f| f.matches(st.cards[c.index()].card))
            })
        }),
        Requirement::DirectedAtYourAlly => action.is_some_and(|a| {
            a.directed_seat(st) == Some(seat)
                && a.target_minion().is_some_and(|m| {
                    st.minions[m.index()].owner == seat && st.minions[m.index()].is_ally()
                })
        }),
        Requirement::ActingByPredatorOrPrey => {
            action.is_some_and(|a| a.seat == st.predator(seat) || a.seat == st.prey(seat))
        }
        Requirement::OthersMinionPhase
        | Requirement::PlayedStrikeByOpponent
        | Requirement::PlayedStrikeOrGrappleByOpponent
        | Requirement::PlayedByOpposingMinion
        | Requirement::PlayedRestrictsStrikesByOpponent
        | Requirement::PlayedAimFrenzyGrappleByOpponent
        | Requirement::BlockedByOlder
        | Requirement::BlocksOlder
        | Requirement::InOwnInfluencePhase
        | Requirement::OwnMinionPhase
        | Requirement::ControlledByPredator
        | Requirement::ControlledByActive
        | Requirement::CardLocked => true, // engine / card / target predicates
        Requirement::NotInCombat => combat.is_none(),
        Requirement::ActorInCombat => combat
            .zip(actor)
            .is_some_and(|(c, m)| c.side_of_minion(m).is_some()),
        Requirement::NotContinued => action.is_some_and(|a| !a.continued),
        Requirement::ActingReady => action.is_some_and(|a| st.minions[a.acting.index()].ready()),
        Requirement::NotInDamageResolution => combat.is_none_or(|c| {
            !matches!(
                c.step,
                crate::combat::Step::Prevent(_)
                    | crate::combat::Step::Allocate { .. }
                    | crate::combat::Step::AllocateSource { .. }
            )
        }),
        Requirement::ActorNotBlocking => action.is_none_or(|a| {
            a.blocker != actor && !matches!(a.state, ActionState::Attempt(m) if Some(m) == actor)
        }),
        Requirement::LifeAtLeast(_)
        | Requirement::ChosenInPlay
        | Requirement::ChosenCardInPlay
        | Requirement::DirectedAtChosenCardYouControl
        | Requirement::HostInterceptWouldBeNeeded
        | Requirement::ChosenCardBearerNotYours
        | Requirement::TargetAlly
        | Requirement::TargetOnVampire
        | Requirement::TargetOnAlly
        | Requirement::TargetOnOwnMinion
        | Requirement::TargetCardPlayedByOther
        | Requirement::SuperiorVersion
        | Requirement::BasicVersion
        | Requirement::TargetAllyHurt
        | Requirement::TargetTakesContracts
        | Requirement::TargetHasYourCorruption
        | Requirement::TargetOtherCopy
        | Requirement::TargetUnlocked
        | Requirement::TargetBelowCapacity => true, // card / target predicates
        Requirement::RecruitingTzimisceGhoul => action.is_some_and(|a| {
            a.kind == ActionKind::Recruit
                && a.card.is_some_and(|p| {
                    let c = &LIBRARY[p.card as usize];
                    c.labels.contains(&crate::library::Label::Ghoul)
                        && c.clans.contains(&"Tzimisce")
                })
        }),
        Requirement::NoBlockAttempt => action.is_some_and(|a| {
            matches!(
                a.state,
                ActionState::AsAnnounced | ActionState::Open | ActionState::Declined
            )
        }),
        // Non-derivative hunting grounds the other Methuselahs control
        // (Poacher's Hunting Ground's X), read live.
        Requirement::OthersHuntingGroundsAtLeast(n) => {
            let count = st
                .cards
                .iter()
                .enumerate()
                .filter(|&(j, c)| {
                    let l = LIBRARY[c.card as usize].labels;
                    c.present()
                        && l.contains(&crate::library::Label::HuntingGround)
                        && !l.contains(&crate::library::Label::Derivative)
                        && st.card_controller(CardId(j as u32)) != seat
                })
                .count();
            count >= n as usize
        }
        Requirement::FewerCopiesThanReadyOfClan(_) | Requirement::InMasterPhase => true, // engine-checked
        Requirement::ActiveIsPrey => st.active != seat && st.active == st.prey(seat),
        Requirement::ActionNotFailed => action.is_some_and(|a| !a.failed),
        Requirement::PlayedNotOutOfTurn => {
            played.is_some_and(|p| lookup(p.card).is_none_or(|d| !d.out_of_turn))
        }
        // The last block's minion (the blocker field clears with its combat).
        Requirement::BlockerNotReady => action
            .and_then(|a| a.blocked_by.last().copied())
            .is_some_and(|b| !st.minions[b.index()].ready()),
        Requirement::NoCombatEndsStrike => combat.is_none_or(|c| {
            !c.sides
                .iter()
                .any(|s| matches!(s.strike, Some(StrikeKind::CombatEnds { .. })))
        }),
        Requirement::OtherNonHuntAction => true, // printed predicate
        Requirement::NoSlaveTookCombat => action.is_some_and(|a| a.slave.is_none()),
        Requirement::ActorStayedReady => action.is_some_and(|a| !a.actor_torpored),
        Requirement::SameCircleAsActing => {
            matches!((actor, action), (Some(m), Some(a)) if st.same_circle_for_play(m, a.acting))
        }
        Requirement::ControlsOtherReadyUnlockedSameCircle => actor.is_some_and(|m| {
            st.minions_of(seat).any(|o| {
                let v = &st.minions[o.index()];
                v.ready() && !v.locked && st.same_circle_for_play(m, o)
            })
        }),
        Requirement::ActorGainedBlood => actor.is_some_and(|m| st.blood_gained(m) > 0),
        Requirement::ActorUnprintedCircle => actor.is_some_and(|m| {
            let v = &st.minions[m.index()];
            v.clan() == Some("Blood Brother")
                && v.crypt_card()
                    .is_some_and(|c| crate::crypt::CRYPT[c as usize].circle.is_none())
        }),
        Requirement::SameCircleAsOwnCombatant { sanguinus } => match (actor, combat) {
            (Some(m), Some(c)) => c.side_of(seat).is_some_and(|i| {
                let o = c.sides[i].minion;
                if sanguinus {
                    st.same_circle_for_play(m, o)
                } else {
                    st.same_circle(m, o)
                }
            }),
            _ => false,
        },
        // Read against the card (`Engine::ability_options`).
        Requirement::ActorOfByCircle
        | Requirement::ActorIsBysMaster
        | Requirement::ActingIsHost
        | Requirement::HostNotInvolved
        | Requirement::ActingOfHostsMasterClan
        | Requirement::OwnActingAllyOrYounger
        | Requirement::HostMayWake => true,
        Requirement::BoonableBleed => action.is_some_and(|a| {
            a.kind == ActionKind::Bleed
                && a.bleed_target.is_some_and(|t| t != seat)
                && st.minions[a.acting.index()].owner != seat
                && a.bleed_payer.is_none()
                && a.bleed_amount(st) >= 1
        }),
        Requirement::BleedAtYouUnboonedForOne => action.is_some_and(|a| {
            a.kind == ActionKind::Bleed
                && a.bleed_target == Some(seat)
                && a.bleed_payer.is_none()
                && a.bleed_amount(st) >= 1
        }),
        Requirement::OwnCombatantsOpponentReady => combat.is_some_and(|c| {
            c.side_of(seat)
                .is_some_and(|i| st.minions[c.sides[1 - i].minion.index()].ready())
        }),
        Requirement::CombatFromBlock => action.is_some_and(|a| {
            !a.blocked_by.is_empty() && !a.resolved && (combat.is_some() || a.last_combat.is_some())
        }),
        Requirement::CombatFromSuccess => {
            combat.is_some() && action.is_some_and(|a| a.blocked_by.is_empty())
        }
        Requirement::TargetNotOfPredator => true, // target predicate
        Requirement::ActorNotSterile => actor.is_none_or(|m| !st.is_sterile(m)),
        Requirement::PreySlotAffordable => actor.is_some_and(|m| {
            let prey = st.prey(seat);
            let blood = st.minions[m.index()].blood;
            prey != seat
                && st.seats[prey.index()]
                    .uncontrolled
                    .iter()
                    .any(|u| u.counters <= blood)
        }),
        Requirement::PreyHasUncontrolled => {
            let prey = st.prey(seat);
            prey != seat && !st.seats[prey.index()].uncontrolled.is_empty()
        }
        Requirement::PreyUncontrolledHasBlood { transfers } => {
            let prey = st.prey(seat);
            prey != seat
                && st.seats[prey.index()]
                    .uncontrolled
                    .iter()
                    .enumerate()
                    .any(|(i, u)| {
                        u.counters > 0 && !(transfers && st.slot_transfers_barred(prey, i))
                    })
        }
        Requirement::BleedTargetAshAtLeast(n) => action.is_some_and(|a| {
            a.kind == ActionKind::Bleed
                && a.directed_seat(st).is_some_and(|t| {
                    let s = &st.seats[t.index()];
                    s.ash.len() + s.ash_crypt.len() >= n as usize
                })
        }),
        Requirement::TargetOnLockedMinion
        | Requirement::TargetOnAllyOrYounger
        | Requirement::TargetOnMinionNotOfSect(_)
        | Requirement::TargetOnPredatorOrPreyMinion
        | Requirement::TargetCardNot(_)
        | Requirement::TargetCardWithout(_)
        | Requirement::TargetDisciplineNotSuperiorOnActor
        | Requirement::TargetOnSameCircle { .. }
        | Requirement::TargetWeaponSeizable { .. } => true, // card-target predicates
        Requirement::OpponentSubtype(l) => combat
            .zip(side)
            .is_some_and(|(c, i)| st.ally_of(c.sides[1 - i].minion, &[l])),
        Requirement::OpponentVampire => combat
            .zip(side)
            .is_some_and(|(c, i)| !st.minions[c.sides[1 - i].minion.index()].is_ally()),
        Requirement::OpponentMonster => combat
            .zip(side)
            .is_some_and(|(c, i)| st.is_monster(c.sides[1 - i].minion)),
        Requirement::OpponentNotInfernal => combat
            .zip(side)
            .is_some_and(|(c, i)| !st.is_infernal(c.sides[1 - i].minion)),
        // A token ally costs nothing; a retainer is no combatant.
        Requirement::OpponentCapacityOrCostAtMost(n) => combat.zip(side).is_some_and(|(c, i)| {
            st.capacity_or_cost_by(c.sides[1 - i].minion, seat)
                .unwrap_or(0)
                <= n
        }),
        Requirement::OpponentGoingDownUnreplaced => combat.zip(side).is_some_and(|(c, i)| {
            let o = &c.sides[1 - i];
            crate::combat::going_down(st, c, 1 - i)
                && !o.burn_instead_of_torpor
                && !o.diablerized_instead_of_torpor
                && o.taken_instead.is_none()
                && !c.diablerie.is_some_and(|(_, v)| v == o.minion)
        }),
        Requirement::OpponentCapacityAtMost(n) => combat.zip(side).is_some_and(|(c, i)| {
            let o = c.sides[1 - i].minion;
            !st.minions[o.index()].is_vampire() || st.capacity_by(o, seat).is_some_and(|k| k <= n)
        }),
        Requirement::CombatMonsterVsMortal => combat.is_some_and(|c| {
            let [a, b] = [c.sides[0].minion, c.sides[1].minion];
            (st.is_monster(a) && st.is_mortal(b)) || (st.is_mortal(a) && st.is_monster(b))
        }),
        Requirement::CombatBothMonsters => {
            combat.is_some_and(|c| c.sides.iter().all(|s| st.is_monster(s.minion)))
        }
        Requirement::ActorMonster => actor.is_some_and(|m| st.is_monster(m)),
        Requirement::ActorHolds(h) => actor.is_some_and(|m| st.holds_a(m, h)),
        Requirement::PlayedTargetsActor => played
            .zip(actor)
            .is_some_and(|(p, a)| p.target == Target::Minion(a)),
        // A Corruption action too (LSJ 20070222-1).
        Requirement::PlayedTakesControlOfActor => played.zip(actor).is_some_and(|(p, a)| {
            p.target == Target::Minion(a)
                && lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .iter()
                        .any(|e| e.takes_control() || *e == Effect::CorruptTargetMayStealAtCapacity)
                })
        }),
        Requirement::ActionTargetsImbued => action.is_some_and(|a| {
            matches!(a.target, Target::Minion(t) if st.minions[t.index()].is_imbued())
                || a.torpor_target
                    .is_some_and(|t| st.minions[t.index()].is_imbued())
        }),
        Requirement::OpponentLacksDiscipline(d) => combat
            .zip(side)
            .is_some_and(|(c, i)| st.discipline_level(c.sides[1 - i].minion, d) == 0),
        Requirement::OpponentAlly => combat
            .zip(side)
            .is_some_and(|(c, i)| st.minions[c.sides[1 - i].minion.index()].is_ally()),
        Requirement::OpponentNotSubtype(l) => combat
            .zip(side)
            .is_some_and(|(c, i)| !st.ally_of(c.sides[1 - i].minion, &[l])),
        Requirement::OpponentSectIn(sects) => combat
            .zip(side)
            .is_some_and(|(c, i)| st.sect_in(c.sides[1 - i].minion, sects)),
        Requirement::OpponentClan(k) => combat
            .zip(side)
            .is_some_and(|(c, i)| st.minions[c.sides[1 - i].minion.index()].clan() == Some(k)),
        Requirement::OpponentHoldsNoCard(reqs) => combat.zip(side).is_some_and(|(c, i)| {
            let o = c.sides[1 - i].minion;
            !(0..st.cards.len()).map(|k| CardId(k as u32)).any(|id| {
                let card = &st.cards[id.index()];
                card.present()
                    && card.host == Some(o)
                    && reqs
                        .iter()
                        .all(|&r| holds_for_card_target(r, st, seat, actor, id))
            })
        }),
        Requirement::OpponentNonMortalAlly => combat.zip(side).is_some_and(|(c, i)| {
            let o = c.sides[1 - i].minion;
            st.minions[o.index()].is_ally() && !st.is_mortal(o)
        }),
        Requirement::OpponentVampireNotOlder => combat.zip(side).is_some_and(|(c, i)| {
            let (me, opp) = (c.sides[i].minion, c.sides[1 - i].minion);
            !st.minions[opp.index()].is_ally() && !st.younger_by(me, opp, seat)
        }),
        Requirement::ActingCombatantYourVampire => combat.is_some_and(|c| {
            let v = &st.minions[c.sides[0].minion.index()];
            v.is_vampire() && v.owner == seat
        }),
        Requirement::CombatantFacesAggravatedStrike => combat.is_some_and(|c| {
            (0..2).any(|i| {
                st.minions[c.sides[i].minion.index()].is_vampire()
                    && c.aggravated_strike_on(st, action, i)
            })
        }),
        Requirement::OpponentNotReady => combat
            .zip(side)
            .is_some_and(|(c, i)| !st.minions[c.sides[1 - i].minion.index()].ready()),
        Requirement::OpponentPresent => combat
            .zip(side)
            .is_some_and(|(c, i)| st.minions[c.sides[1 - i].minion.index()].present()),
        Requirement::ActorNotVotingFor => {
            political.zip(actor).is_some_and(|(r, m)| !r.voting_for(m))
        }
        Requirement::ActorWithout(h) => actor.is_some_and(|m| !st.holds_a(m, h)),
        Requirement::ActorHoldsFewer(h, n) => actor.is_some_and(|m| st.holds_count(m, h) < n),
        Requirement::ActorHoldsUnlocked(h, n) => {
            actor.is_some_and(|m| st.holds_unlocked(m, h) >= n)
        }
        Requirement::ActorHoldsAtLeast(h, n) => actor.is_some_and(|m| st.holds_count(m, h) >= n),
        Requirement::VictoryPointsAtLeast(n) => st.seats[seat.index()].half_vps >= 2 * n as u32,
        Requirement::GainedVpThisAction => {
            action.is_some()
                && st.seats[seat.index()].half_vps
                    >= st
                        .action_vps
                        .get(seat.index())
                        .map_or(u32::MAX, |&v| v.saturating_add(2))
        }
        Requirement::ActorClan(c) => actor.and_then(|m| st.minions[m.index()].clan()) == Some(c),
        Requirement::OwnCombatantClan(c) => combat.is_some_and(|cb| {
            cb.side_of(seat)
                .is_some_and(|i| st.minions[cb.sides[i].minion.index()].clan() == Some(c))
        }),
        Requirement::OwnCombatant => combat.is_some_and(|cb| cb.side_of(seat).is_some()),
        Requirement::PreyMinionsWithout(h) => {
            let prey = st.prey(seat);
            st.minions_of(prey).all(|m| !st.holds_a(m, h))
        }
        Requirement::OwnCombatantVampire => combat.is_some_and(|cb| {
            cb.side_of(seat)
                .is_some_and(|i| st.minions[cb.sides[i].minion.index()].is_vampire())
        }),
        Requirement::BlockerAllyOrYounger => action.is_some_and(|a| {
            a.blocked_by.last().is_some_and(|&b| {
                st.minions[b.index()].is_ally() || st.younger_by(b, a.acting, seat)
            })
        }),
        Requirement::ActorRedList => actor.is_some_and(|m| st.is_red_list(m)),
        Requirement::OwnResolvedModifierInAsh(d) => action.zip(actor).is_some_and(|(a, m)| {
            a.resolved_modifier(m, d).is_some_and(|(card, copy)| {
                st.seats[seat.index()]
                    .ash
                    .pairs()
                    .any(|p| p == (card, copy))
            })
        }),
        Requirement::ActionCardInPlayRequiring(d) => action.is_some_and(|a| {
            a.card
                .is_some_and(|p| played_tags_require(p.card, p.mode, d))
                && a.card_in_play(st).is_some()
        }),
        // Any Methuselah the action is directed at (advanced rules §3.1).
        Requirement::TargetSeatHasEdge => action.is_some_and(|a| {
            let at = a.directed_seats(st);
            (0..st.seats.len()).any(|i| at.contains(SeatId(i as u8)) && st.seats[i].has_edge)
        }),
        Requirement::ActingCapacityBelowCounters => true, // rider card predicate
        Requirement::YouControlThisCard
        | Requirement::ActorMayEquipStored(_)
        | Requirement::OthersControlThisCard
        | Requirement::UserIsAgainst
        | Requirement::CardControllersTurn
        | Requirement::TargetCapacityBelowCounters
        | Requirement::TargetBloodAtMostCounters => true, // engine-checked
        Requirement::TargetOnPreyMinion => true,          // card-target predicate
        Requirement::TargetActedSuccessfully | Requirement::SlotWithout(_) => true, // target predicates
        Requirement::EnteredBeforeThisTurn
        | Requirement::EnteredBeforeThisAction
        | Requirement::StoreEmpty
        | Requirement::StoreNotEmpty
        | Requirement::CardMode(_) => true, // card predicate
        Requirement::ControlledByPredatorOrPrey => true, // target predicate
        Requirement::HostClan(_) | Requirement::HostSect(_) | Requirement::HostDiscipline(_) => {
            true
        } // host predicates
        Requirement::ThisVampireReady
        | Requirement::SourceFounderCountersAtLeast(_)
        | Requirement::InOwnMasterPhase
        | Requirement::ActorGraftedAlly
        | Requirement::OpponentNotClan(_)
        | Requirement::OpponentNamed(_)
        | Requirement::ActorOfOtherMethuselah
        | Requirement::DirectedAtYourClan(_)
        | Requirement::DirectedAtYourOtherMinion
        | Requirement::DirectedAtThisVampire
        | Requirement::OpponentInfernal
        | Requirement::OpponentRedList
        | Requirement::TargetSeatControlsNoReadySect(_)
        | Requirement::TargetSeatControlsReadyAlly
        | Requirement::TargetSeatControlsReadyMinion
        | Requirement::TargetSeatNoReadyCapacityAbove(_)
        | Requirement::SourceInTorpor
        | Requirement::ActorOfSourcesPredator
        | Requirement::TargetSeatControlsLocation
        | Requirement::BurnsLocationYouControl
        | Requirement::PreyControlsReadyTitled(_)
        | Requirement::SourceCalledReferendum
        | Requirement::OtherCalledReferendum
        | Requirement::ReferendumGrantsTitle(_)
        | Requirement::OpponentMarkedForBlocks
        | Requirement::ControlsNoReadyTitled(_)
        | Requirement::OpponentControllerHasGehenna
        | Requirement::TargetSeatControlsReadyClan { .. }
        | Requirement::TargetSeatControlsYoungerReadyClan(_)
        | Requirement::OpponentCapacityAtLeast(_)
        | Requirement::ActionCardRequiresDiscipline(_)
        | Requirement::PlayedPutsVampireInPlay
        | Requirement::EntrantLabeled(_)
        | Requirement::TargetSeatControlsReadySect { .. }
        | Requirement::TargetSeatControlsReadyTitled(_)
        | Requirement::TargetSeatControlsTitledOutside(_)
        | Requirement::ControllersPreyHasMorePool
        | Requirement::TargetIsSourceController
        | Requirement::SourceTitleIn(_)
        | Requirement::SourceSectIn(_)
        | Requirement::OpponentYounger
        | Requirement::OpponentOlder
        | Requirement::OpponentAllyOrYounger
        | Requirement::OpponentTitled
        | Requirement::ActorCorruptedBySource
        | Requirement::ActorCorrupted
        | Requirement::OpponentCorruptedBySource
        | Requirement::OpponentSeduced
        | Requirement::ControlsLocation
        | Requirement::ControlsNoLocation
        | Requirement::ControlsVampireNamed(_)
        | Requirement::ControlsNoReadyOlderOfClan(_)
        | Requirement::ControlsOfClan(..)
        | Requirement::NoReadyNamed(_)
        | Requirement::PlayedAsReaction
        | Requirement::PlayedInStrikeMode
        | Requirement::DiablerizedOlder
        | Requirement::SourceActing
        | Requirement::PlayedAsCombat
        | Requirement::PlayedNotAsCombat
        | Requirement::ActorClaimsTitleIn(_) => true, // printed-modifier predicates
        // An actor with no title (Powerbase: Barranquilla's untitled
        // burner); the printed predicate's reading too.
        Requirement::OwnUncontrolledVampire => st.seats[seat.index()]
            .uncontrolled
            .iter()
            .any(|u| u.card == crate::state::CREATED || crate::state::vampire_card(u.card)),
        Requirement::ReadyNamed(name) => st.ready_named(name, None),
        // "If /Viri/ is in your ready region" (Zizi's ability).
        Requirement::OwnReadyNamed(name) => st.ready_named(name, Some(seat)),
        Requirement::ActorHiredByActionThisTurn => {
            actor.is_some_and(|m| st.minions[m.index()].hired_this_turn.0)
        }
        Requirement::ActorEquipActionThisTurn => {
            actor.is_some_and(|m| st.minions[m.index()].equip_action_this_turn.0)
        }
        Requirement::ActorEquippedByActionThisTurn(filter) => actor.is_some_and(|m| {
            st.minions[m.index()]
                .equipped_this_turn
                .0
                .iter()
                .any(|&c| filter.matches(c))
        }),
        Requirement::ActorPassedReferendumThisTurn => {
            actor.is_some_and(|m| st.minions[m.index()].referendum_passed_turn)
        }
        Requirement::ActorUnmergedAdvanced => actor.is_some_and(|m| {
            let v = &st.minions[m.index()];
            v.merged.is_none() && v.vampire().is_some_and(|c| c.adv)
        }),
        Requirement::ActorUntitled => {
            actor.is_none_or(|m| st.title_of(m) == crate::crypt::Title::None)
        }
        Requirement::ActorFollowsNoPath => actor.is_none_or(|m| !st.follows_a_path(m)),
        Requirement::ActorNotRedList => actor.is_none_or(|m| !st.is_red_list(m)),
        Requirement::ActorSlave => actor.is_some_and(|m| st.slave_clan(m).is_some()),
        Requirement::ActorNotSlave => actor.is_some_and(|m| st.slave_clan(m).is_none()),
        Requirement::ActorCanDiablerize => actor.is_some_and(|m| !st.cannot_diablerize(m)),
        Requirement::DiablerieStrikeRound => combat.is_some_and(|c| {
            c.pair == 0
                && actor
                    .and_then(|m| c.side_of_minion(m))
                    .is_some_and(|i| c.sides[i].diablerie_round == Some(c.round))
        }),
        Requirement::CombatOpponentYounger => combat.is_some_and(|c| {
            actor.is_some_and(|m| c.opponent_of(m).is_some_and(|o| st.younger_by(o, m, seat)))
        }),
        Requirement::ActorCryptVampire => actor.is_some_and(|m| {
            matches!(
                st.minions[m.index()].kind,
                crate::state::MinionKind::Vampire(_)
            )
        }),
        Requirement::DiablerizedAboveTwiceDiablerist => action.is_some_and(|a| {
            matches!(a.state, ActionState::AfterDiablerie(..))
                && st.victim_capacity as u16 > 2 * st.diablerist_capacity.0 as u16
        }),
        Requirement::DiablerizedCapacityAtLeast(n) => action.is_some_and(|a| match a.state {
            ActionState::AfterDiablerie(d, _) => Some(d) == actor && st.victim_capacity >= n,
            _ => false,
        }),
        Requirement::ActorUnmergedBase => actor.is_some_and(|m| {
            let v = &st.minions[m.index()];
            v.merged.is_none() && v.vampire().is_some_and(|c| !c.adv)
        }),
        Requirement::DirectedAtOwnClan(clan) => action.is_some_and(|a| {
            a.target_minion().is_some_and(|t| {
                let v = &st.minions[t.index()];
                v.owner == seat && v.clan() == Some(clan) && a.seat != seat
            })
        }),
        Requirement::ActingIsAlly => action.is_some_and(|a| st.minions[a.acting.index()].is_ally()),
        Requirement::ControlsOtherUnlockedAnarch => st
            .ready_unlocked(seat)
            .into_iter()
            .any(|m| Some(m) != actor && st.sect_of(m) == Some(Sect::Anarch)),
        Requirement::HandStrikeInflicted => combat.is_some_and(|c| {
            actor
                .and_then(|m| c.side_of_minion(m))
                .is_some_and(|i| c.sides[i].hand_landed)
        }),
        Requirement::ActorFoughtItsContractsMinion => match (actor, action) {
            (Some(m), Some(a)) => a.last_combat.is_some_and(|pair| {
                pair.contains(&m)
                    && st.minions[m.index()].ready()
                    && pair.iter().any(|&o| {
                        o != m
                            && !st.minions[o.index()].ready()
                            && a.last_contracts.iter().any(|(h, id, chosen)| {
                                *h == o && (chosen.contains(&m) || st.chosen_for_contract(*id, m))
                            })
                    })
            }),
            _ => false,
        },
        Requirement::ControlsLockedMinion => {
            st.minions_of(seat).any(|m| st.minions[m.index()].locked)
        }
        Requirement::ControlsLockedInfernal => st
            .minions_of(seat)
            .any(|m| st.minions[m.index()].locked && st.is_infernal(m)),
        Requirement::BlockCombatRound(n) => action.zip(combat).is_some_and(|(a, c)| {
            let pair = [c.sides[0].minion, c.sides[1].minion];
            c.round == n && pair.contains(&a.acting) && a.blocker.is_some_and(|b| pair.contains(&b))
        }),
        Requirement::BlockerOwn => action.is_some_and(|a| {
            a.blocker.is_some_and(|b| {
                st.minions[b.index()].owner == seat
                    && a.last_combat
                        .is_some_and(|c| c.contains(&b) && c.contains(&a.acting))
            })
        }),
        Requirement::BlockerReadyAfterItsCombat => action.is_some_and(|a| {
            a.blocker.is_some_and(|b| {
                st.minions[b.index()].ready()
                    && a.last_combat
                        .is_some_and(|c| c.contains(&b) && c.contains(&a.acting))
            })
        }),
        Requirement::ActorNotBlocker => action
            .and_then(|a| a.blocker)
            .is_none_or(|b| actor != Some(b)),
        // The minion whose block is about to succeed too (Lesser Boon).
        Requirement::BlockerYours => action
            .and_then(|a| match a.state {
                ActionState::Attempt(m) => Some(m),
                _ => a.blocker,
            })
            .is_some_and(|b| st.minions[b.index()].owner == seat),
        Requirement::BlockerOwnAnarch => action.is_some_and(|a| {
            a.blocker.is_some_and(|b| {
                st.minions[b.index()].owner == seat
                    && st.sect_of(b) == Some(Sect::Anarch)
                    && a.last_combat
                        .is_some_and(|c| c.contains(&b) && c.contains(&a.acting))
            })
        }),
        Requirement::BlockerOlderNonAnarchCrypts => {
            action.and_then(|a| a.blocker).is_some_and(|b| {
                let v = &st.minions[b.index()];
                v.is_vampire()
                    && st.sect_of(b) != Some(Sect::Anarch)
                    && actor.is_some_and(|m| st.younger_by(m, b, seat))
                    && !st.seats[v.owner.index()].crypt.is_empty()
                    && !st.seats[seat.index()].crypt.is_empty()
            })
        }
        Requirement::BlockerTitleIn(classes) => action.and_then(|a| a.blocker).is_some_and(|b| {
            let t = st.title_of(b);
            classes.iter().any(|c| c.matches(t))
        }),
        Requirement::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
            reqs.iter().all(|&r| {
                holds(
                    r,
                    st,
                    seat,
                    actor,
                    played,
                    action,
                    combat,
                    referendum,
                    waives_needed,
                )
            })
        }),
    }
}

/// Evaluate a requirement against a candidate minion target.
pub fn holds_for_minion(
    req: Requirement,
    st: &GameState,
    seat: SeatId,
    referendum: Option<&ReferendumCtx>,
    acting: Option<MinionId>,
    m: MinionId,
    action: Option<&ActionCtx>,
) -> bool {
    let v = &st.minions[m.index()];
    match req {
        Requirement::TargetHoldsActionEquipment => action.is_some_and(|a| {
            let got = a.gotten_equipment(st);
            !got.is_empty()
                && !st.no_equipment_or_retainers(m)
                && got
                    .iter()
                    .all(|&c| st.can_hold(m, st.cards[c.index()].card, &[]))
        }),
        Requirement::ControlledByDirectedSeat => action
            .and_then(|a| a.directed_seat(st))
            .is_some_and(|t| v.owner == t),
        Requirement::DirectedSeatHuntedSinceYourLastTurn => {
            action.and_then(|a| a.directed_seat(st)).is_some_and(|t| {
                st.minions_of(t).any(|o| {
                    st.minions[o.index()]
                        .hunted_turn
                        .is_some_and(|h| h > st.seats[seat.index()].previous_turn)
                })
            })
        }
        Requirement::Controlled => v.owner == seat && v.present(),
        Requirement::NotControlled => v.owner != seat,
        Requirement::TargetSameCircle { sanguinus } => acting.is_some_and(|a| {
            if sanguinus {
                st.same_circle_for_play(a, m)
            } else {
                st.same_circle(a, m)
            }
        }),
        Requirement::TargetLacksActorSuperior => acting.is_some_and(|a| {
            crate::state::disciplines()
                .into_iter()
                .any(|d| st.discipline_level(a, d) == 2 && st.discipline_level(m, d) < 2)
        }),
        Requirement::TargetLocked => v.locked,
        Requirement::TargetVampire => !v.is_ally(),
        Requirement::TargetHasNoCardInPlay => {
            st.cards.iter().all(|c| !c.present() || c.body != Some(m))
        }
        Requirement::TargetImbued => v.is_imbued(),
        Requirement::TargetMonster => st.is_monster(m),
        Requirement::TargetConvictionUnplayed => !v.conviction_played,
        Requirement::TargetFollowsPath(path) => st.follows(m, path),
        Requirement::TargetAllyOf(labels) => st.ally_of(m, labels),
        // An imbued is a mortal ally (rulebook "Appendix: Imbued Rules" 1).
        Requirement::TargetAllyNotOf(labels) if v.is_imbued() => {
            !labels.contains(&crate::library::Label::Mortal)
        }
        Requirement::TargetAllyNotOf(labels) => v.kind.ally_card().is_some_and(|c| {
            !labels
                .iter()
                .any(|l| LIBRARY[c as usize].labels.contains(l))
        }),
        Requirement::TargetOtherCopyControlled => {
            v.owner == seat
                && acting.is_some_and(|a| a != m && st.minions[a.index()].name() == v.name())
        }
        Requirement::TargetCombatant => st.combatants.is_some_and(|p| p.contains(&m)),
        Requirement::TargetIsActionTargetNeedingIntercept => action.is_some_and(|a| {
            a.target == Target::Minion(m)
                && a.state == ActionState::Attempt(m)
                && a.stealth(st) > a.intercept_of(st, m)
        }),
        Requirement::TargetNotOfOpposingController => acting
            .zip(st.combatants)
            .and_then(|(a, p)| {
                p.iter()
                    .copied()
                    .find(|&o| o != a)
                    .filter(|_| p.contains(&a))
            })
            .is_some_and(|o| v.owner != st.minions[o.index()].owner),
        Requirement::TargetHuntedToBurn => st.hunt_burn.as_ref().is_some_and(|h| h.minion == m),
        Requirement::TargetNotOfActingController => {
            action.is_some_and(|a| v.owner != st.minions[a.acting.index()].owner)
        }
        Requirement::TargetAllyWouldBurn => st
            .combat_burn_wait
            .0
            .as_ref()
            .is_some_and(|w| w.queue.first().is_some_and(|&(a, _)| a == m)),
        Requirement::TargetGoingToTorpor => st
            .torpor_wait
            .0
            .as_ref()
            .is_some_and(|w| w.answers.queue.contains(&m)),
        Requirement::TargetControlAboutToChange => st
            .control_change
            .is_some_and(|c| c.minion == m && c.from == seat),
        Requirement::TargetStolenByAction => st
            .control_change
            .is_some_and(|c| c.minion == m && c.from == seat && st.stealing_action(c.to).is_some()),
        Requirement::TargetAboutToEnterCombat => action.is_some_and(|a| {
            let blocked = matches!(a.state, crate::actions::ActionState::Blocked(b)
                if a.acting == m || b == m);
            let fights = |x: MinionId| a.about_to_fight(st, x);
            blocked
                || fights(m)
                || (a.acting == m && a.combat_target(st).is_some_and(fights))
                || (a.acting == m && a.queued_opponent(m).is_some_and(fights))
        }),
        // The strike is read by the play's options (`play_options`), which
        // see the combat; here, without it, a combatant.
        Requirement::TargetFacesAggravatedStrike => st.combatants.is_some_and(|p| p.contains(&m)),
        Requirement::TargetDiablerieSinceYourLastTurn => v
            .diableries
            .0
            .iter()
            .any(|&(t, _)| t > st.seats[seat.index()].previous_turn),
        Requirement::TargetDiablerizedActorClanSinceYourLastTurn => acting
            .and_then(|a| st.minions[a.index()].clan())
            .is_some_and(|k| {
                v.diableries
                    .0
                    .iter()
                    .any(|&(t, c)| t > st.seats[seat.index()].previous_turn && c == Some(k))
            }),
        Requirement::TargetBurnedYourVampireSinceYourLastTurn => v
            .burned_vampires
            .0
            .iter()
            .any(|&(t, s)| t > st.seats[seat.index()].previous_turn && s == seat),
        Requirement::TargetFollowsNoPath => !st.follows_a_path(m),
        Requirement::TargetBledSinceYourLastTurn { min, against_you } => {
            v.bleeds.iter().any(|&(t, bled, n)| {
                t > st.seats[seat.index()].previous_turn
                    && n >= min
                    && (!against_you || bled == seat)
            })
        }
        Requirement::TargetUntitled => st.title_of(m) == crate::crypt::Title::None,
        Requirement::TargetInfernal => st.is_infernal(m),
        Requirement::TargetNotInfernal => !st.is_infernal(m),
        Requirement::TargetSlaveOfActorClan => acting.is_some_and(|a| {
            let clan = st.minions[a.index()].clan();
            clan.is_some() && st.slave_clan(m) == clan
        }),
        Requirement::BloodAtLeast(n) => v.blood >= n,
        Requirement::BloodAtMost(n) => v.blood <= n,
        Requirement::HasCastVotes => referendum.is_some_and(|r| r.has_cast(m)),
        Requirement::NotAbstaining => !referendum.is_some_and(|r| r.abstaining.contains(&m)),
        Requirement::ActorClan(c) => v.clan() == Some(c),
        Requirement::ActorBlackHand => st.is_black_hand(m),
        Requirement::ActorNotBlackHand => !st.is_black_hand(m),
        Requirement::ActorSlave => st.slave_clan(m).is_some(),
        Requirement::TargetActedSuccessfully => st.turn_successes.contains(&m),
        Requirement::NotFirstChosen => {
            referendum.is_none_or(|r| r.terms.term == 0 || r.terms.minions.first() != Some(&m))
        }
        Requirement::ActorTitleNotIn(classes) => !classes.iter().any(|c| c.matches(st.title_of(m))),
        Requirement::ActorReady => v.ready(),
        Requirement::ActorTitleIn(classes) => classes.iter().any(|c| c.matches(st.title_of(m))),
        Requirement::ActorSectIn(sects) => st.sect_of(m).is_some_and(|s| sects.contains(&s)),
        Requirement::NotHuntingGroundFed => !v.hunting_ground_fed,
        Requirement::Younger => acting.is_some_and(|a| st.younger_by(m, a, seat)),
        Requirement::TargetOlder => acting.is_some_and(|a| st.younger_by(a, m, seat)),
        Requirement::TargetAllyHurt => st.ally_body(m).is_some_and(|b| v.blood < b.life),
        Requirement::TargetHasYourCorruption => v.corruption_of(seat) > 0,
        Requirement::TargetTakesContracts => {
            st.printed_mod(m, Stat::NoContractsOn, crate::state::PrintedCtx::default()) == 0
        }
        Requirement::TargetAllyCard(f) if v.is_imbued() => {
            f == CardFilter::HasLabel(crate::library::Label::Mortal)
        }
        Requirement::TargetAllyCard(f) => {
            matches!(v.kind, crate::state::MinionKind::Ally { card, .. } if f.matches(card))
        }
        Requirement::TargetUnlocked => !v.locked,
        Requirement::TargetBelowCapacity => {
            v.is_vampire() && st.capacity_of(m).is_some_and(|c| v.blood < c)
        }
        Requirement::TargetAlly => v.is_ally(),
        Requirement::ControlledByPredator => v.owner == st.predator(seat),
        Requirement::ControlledByActive => v.owner == st.active,
        Requirement::ControlledByPredatorOrPrey => {
            v.owner != seat && (v.owner == st.predator(seat) || v.owner == st.prey(seat))
        }
        Requirement::TargetOtherCopy => {
            acting.is_some_and(|a| a != m && st.minions[a.index()].name() == v.name())
        }
        Requirement::AllyOrYounger => {
            v.is_ally() || acting.is_some_and(|a| st.younger_by(m, a, seat))
        }
        Requirement::TargetControllerPoolAtMost(n) => st.seats[v.owner.index()].pool <= n,
        Requirement::TargetAllyOrCapacityAtMost(n) => {
            v.is_ally() || st.capacity_by(m, seat).is_some_and(|c| c <= n)
        }
        Requirement::TargetEnteredSinceYourLastMinionPhase => {
            v.entered_at > st.seats[seat.index()].minion_phase_end
        }
        Requirement::TargetEnteredInYourLastInfluencePhase => {
            let me = &st.seats[seat.index()];
            v.entered_at > me.minion_phase_end && v.entered_at < me.influence_end
        }
        Requirement::TargetClan(c) => v.clan() == Some(c),
        Requirement::TargetNotOfPredator => {
            v.owner != st.predator(seat) || st.predator(seat) == seat
        }
        // One of the alternatives ("another ready Tremere or Tremere
        // antitribu", Lord Tremere).
        Requirement::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
            reqs.iter()
                .all(|&r| holds_for_minion(r, st, seat, referendum, acting, m, action))
        }),
        // "Of the same clan as this acting vampire" (My Kin Against the
        // World).
        Requirement::SameClanAsActor => {
            acting.is_some_and(|a| v.clan().is_some() && st.minions[a.index()].clan() == v.clan())
        }
        Requirement::ActorAndTargetSect(s) => {
            acting.is_some_and(|a| st.sect_of(a) == Some(s)) && st.sect_of(m) == Some(s)
        }
        Requirement::SameSectAsActor => {
            acting.is_some_and(|a| st.sect_of(a).is_some() && st.sect_of(a) == st.sect_of(m))
        }
        Requirement::TargetBloodHuntable => !st.blood_hunt_barred(m),
        Requirement::TargetWithout(h) => !st.holds_a(m, h),
        Requirement::OtherThanActor => acting != Some(m),
        Requirement::TargetCorrupted => !v.corruption.is_empty(),
        Requirement::TargetNotSuperior(d) => st.discipline_level(m, d) < 2,
        // A hostage cannot be moved to the ready region (Carver's Meat
        // Packing and Storage): no effect can target it to.
        Requirement::TargetInTorpor => v.in_torpor && v.hostage == 0,
        Requirement::TargetIncapacitated => v.incapacitated,
        Requirement::TargetConvictionAtLeast(n) => st.convictions(m).len() >= n as usize,
        Requirement::TargetHostage => v.hostage > 0,
        Requirement::ControlledByPrey => v.owner == st.prey(seat),
        Requirement::TargetClanNotIn(clans) => v.clan().is_some_and(|c| !clans.contains(&c)),
        Requirement::TargetNotOfClan(clan) => v.clan() != Some(clan),
        Requirement::TargetTookBloodFromActor => {
            acting.is_some_and(|a| st.blood_taken.0.iter().any(|&(t, f, _)| t == m && f == a))
        }
        Requirement::TargetHasOathFromActor => acting.is_some_and(|a| v.oaths_from(a) > 0),
        Requirement::TargetSectNot(sect) => v.is_vampire() && st.sect_of(m) != Some(sect),
        Requirement::TargetRedList => st.is_red_list(m),
        Requirement::TargetNotBlackHand => !st.is_black_hand(m),
        Requirement::TargetBlackHand => st.is_black_hand(m),
        Requirement::TargetNotSeraph => !st.is_seraph(m),
        Requirement::TargetScarce => v.vampire().is_some_and(|c| c.scarce),
        Requirement::TargetUnmerged => st.minions[m.index()].merged.is_none(),
        Requirement::TargetNotRedList => !st.is_red_list(m),
        Requirement::TargetNotBlocker => action.and_then(|a| a.blocker) != Some(m),
        Requirement::TargetIsBlocker => action.and_then(|a| a.blocker) == Some(m),
        Requirement::TargetAtActionsEnd => action.is_some_and(|a| {
            let owner = v.owner;
            let directed = a.directed_seats(st);
            if directed.is_empty() {
                owner == st.prey(a.seat) || owner == st.predator(a.seat)
            } else {
                directed.contains(owner)
            }
        }),
        Requirement::TargetCastVotes => st.cast_votes_lately(m) > 0,
        Requirement::TargetNotActing => action.is_none_or(|a| a.acting != m),
        // Checked as chosen (rules-digest D1); a lapse later burns the card.
        Requirement::TargetCouldTakeAction => action.is_some_and(|a| {
            a.card.is_none_or(|p| {
                let clans = LIBRARY[p.card as usize].clans;
                has_disciplines(st, m, p.card, p.mode as usize)
                    && (clans.is_empty() || st.meets_clan(m, clans, false))
            })
        }),
        Requirement::TargetNotAttempting => {
            action.is_none_or(|a| a.state != ActionState::Attempt(m))
        }
        Requirement::TargetCapacityAtLeast(n) => st.capacity_by(m, seat).is_some_and(|c| c >= n),
        Requirement::TargetCapacityAtMost(n) => st.capacity_by(m, seat).is_some_and(|c| c <= n),
        // Before X is announced (the play offered), some X fits.
        Requirement::TargetCapacityBelowX => match action.and_then(|a| a.card) {
            Some(p) => st.capacity_by(m, seat).is_some_and(|c| c < p.x),
            None => true,
        },
        Requirement::TargetEnteredSinceYourLastTurn => {
            v.entered_turn.0 > st.seats[seat.index()].previous_turn
        }
        // Entered between a Methuselah's minion phase end and influence
        // phase end (Legendary Vampire's stamps), since your last turn.
        Requirement::TargetInfluencedSinceYourLastTurn => {
            v.entered_turn.0 > st.seats[seat.index()].previous_turn
                && st
                    .seats
                    .iter()
                    .any(|x| v.entered_at > x.minion_phase_end && v.entered_at < x.influence_end)
        }
        Requirement::TargetNeverContested => !v.was_contested.0,
        Requirement::TargetCapacityAtMostActorTimes(n) => {
            acting.is_some_and(
                |a| match (st.capacity_by(m, seat), st.capacity_by(a, seat)) {
                    (Some(t), Some(own)) => t as u16 <= n as u16 * own as u16,
                    _ => false,
                },
            )
        }
        Requirement::TargetHoldsAtLeast(h, n) => st.holds_count(m, h) >= n,
        Requirement::TargetCapacityAtMostTwiceHeld(h) => acting.is_some_and(|a| {
            st.capacity_or_cost_by(m, seat)
                .is_some_and(|c| c <= 2 * st.holds_unlocked(a, h))
        }),
        Requirement::NotGehennaImmune => !st.gehenna_immune(m),
        Requirement::TargetDiscipline(d) => st.has_discipline(m, d),
        Requirement::TargetMithraic => st.is_mithraic(m),
        Requirement::TargetNotNamed(name) => v.name() != name,
        Requirement::TargetAnarch => st.sect_of(m) == Some(Sect::Anarch),
        Requirement::TargetSect(s) => st.sect_of(m) == Some(s),
        Requirement::EquippedOffActionLabeled(l) => st.equipped_off_action_with(m, l),
        Requirement::TargetTitleIn(classes) => {
            let t = st.title_of(m);
            classes.iter().any(|c| c.matches(t))
        }
        Requirement::TargetTitleNotIn(classes) => {
            let t = st.title_of(m);
            !classes.iter().any(|c| c.matches(t))
        }
        Requirement::TargetIsActing => action.is_some_and(|a| a.acting == m),
        Requirement::TargetTitle(t) => st.title_of(m) == t,
        Requirement::TargetTitleContested => v.title_contested,
        Requirement::TargetSubtypeNotIn(labels) => !st.ally_of(m, labels),
        Requirement::TargetUniqueMinion => st.is_unique_minion(m),
        Requirement::TargetSlave => st.slave_clan(m).is_some(),
        Requirement::BleedTargetPoolAtMost(n) => action
            .and_then(|a| a.bleed_target)
            .is_some_and(|t| st.seats[t.index()].pool <= n as i32),
        Requirement::BleedTargetControlsReadySect(sect) => {
            action.and_then(|a| a.bleed_target).is_some_and(|t| {
                st.minions_of(t).any(|v| {
                    let x = &st.minions[v.index()];
                    x.ready() && x.is_vampire() && st.sect_of(v) == Some(sect)
                })
            })
        }
        _ => true,
    }
}

/// The slots of `seat`'s uncontrolled region meeting `filter`, read
/// against `chooser` (`Terms::OwnUncontrolled`).
pub fn uncontrolled_picks(
    st: &GameState,
    seat: SeatId,
    chooser: MinionId,
    filter: &[Requirement],
) -> Vec<u8> {
    (0..st.seats[seat.index()].uncontrolled.len())
        .filter(|&i| {
            filter
                .iter()
                .all(|&r| holds_for_uncontrolled(r, st, seat, Some(chooser), i))
        })
        .map(|i| i as u8)
        .collect()
}

/// Evaluate a requirement against the vampire in slot `i` of `seat`'s
/// uncontrolled region (Govern the Unaligned [DOM], Thing).
pub fn holds_for_uncontrolled(
    req: Requirement,
    st: &GameState,
    seat: SeatId,
    acting: Option<MinionId>,
    i: usize,
) -> bool {
    if i >= st.seats[seat.index()].uncontrolled.len() {
        return false;
    }
    let (capacity, clan) = st.slot_vampire(seat, i);
    match req {
        Requirement::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
            reqs.iter()
                .all(|&r| holds_for_uncontrolled(r, st, seat, acting, i))
        }),
        Requirement::Younger => acting
            .and_then(|a| st.capacity_of(a))
            .is_some_and(|c| capacity < c),
        Requirement::TargetClan(c) => clan == c,
        Requirement::TargetSect(s) => st.slot_sect(seat, i) == Some(s),
        Requirement::TargetCirclelessBloodBrother => {
            let slot = st.seats[seat.index()].uncontrolled[i].card;
            slot != crate::state::CREATED
                && clan == "Blood Brother"
                && crate::crypt::CRYPT[slot as usize].circle.is_none()
        }
        // Its printed circle: an uncontrolled New Blood has chosen none.
        Requirement::TargetSameCircle { .. } => acting.is_some_and(|a| {
            let slot = st.seats[seat.index()].uncontrolled[i].card;
            slot != crate::state::CREATED
                && st.minions[a.index()].clan() == Some("Blood Brother")
                && st.minions[a.index()].circle().is_some()
                && crate::crypt::CRYPT[slot as usize].circle == st.minions[a.index()].circle()
        }),
        Requirement::SameClanAsActor => {
            acting.is_some_and(|a| st.minions[a.index()].clan() == Some(clan))
        }
        Requirement::TargetCapacityAtLeast(n) => capacity >= n,
        // Gated where the targets are listed (`uncontrolled_target_qualifies`).
        Requirement::TargetImbued => true,
        // Printed on the card in the uncontrolled region (Unholy
        // Sacrament's "titled Sabbat vampire").
        Requirement::ActorSectIn(sects) => {
            st.slot_sect(seat, i).is_some_and(|s| sects.contains(&s))
        }
        Requirement::TargetTitleIn(classes) => {
            let title = st.slot_title(seat, i);
            classes.iter().any(|c| c.matches(title))
        }
        Requirement::TargetTitle(t) => st.slot_title(seat, i) == t,
        Requirement::ActorNotBlackHand => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card == crate::state::CREATED || !crate::crypt::CRYPT[card as usize].black_hand
        }
        // Printed: a grant holds while controlled (Cadet).
        Requirement::TargetBlackHand => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card != crate::state::CREATED && crate::crypt::CRYPT[card as usize].black_hand
        }
        Requirement::TargetInfernal => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card != crate::state::CREATED && crate::crypt::CRYPT[card as usize].infernal
        }
        Requirement::TargetUnique => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card != crate::state::CREATED && crate::crypt::CRYPT[card as usize].unique
        }
        Requirement::TargetWouldNotContest => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card == crate::state::CREATED || !st.name_in_play(card)
        }
        Requirement::TargetCopyControlledByOther => {
            let card = st.seats[seat.index()].uncontrolled[i].card;
            card != crate::state::CREATED && st.copy_controlled_by_other(card, seat).is_some()
        }
        Requirement::SlotWithout(name) => !st.cards.iter().any(|c| {
            c.in_play && c.on_slot == Some((seat, i as u8)) && LIBRARY[c.card as usize].name == name
        }),
        // Printed on the card, either level (The Call).
        Requirement::TargetDiscipline(d) => {
            let slot = &st.seats[seat.index()].uncontrolled[i];
            match slot.banished {
                Some(ref b) => st.has_discipline(b.minion, d),
                None if slot.card == crate::state::CREATED => false,
                None => crate::crypt::CRYPT[slot.card as usize]
                    .disciplines
                    .iter()
                    .any(|x| x.eq_ignore_ascii_case(d)),
            }
        }
        _ => true,
    }
}

/// Evaluate a requirement against a candidate seat target.
pub fn holds_for_seat(
    req: Requirement,
    st: &GameState,
    seat: SeatId,
    action: Option<&ActionCtx>,
    t: SeatId,
) -> bool {
    if st.seats[t.index()].ousted {
        return false;
    }
    match req {
        Requirement::NotActingController => action.is_some_and(|a| a.seat != t),
        Requirement::NotSelf => t != seat,
        Requirement::TargetSelf => t == seat,
        Requirement::TargetLibraryNotEmpty => !st.seats[t.index()].library.is_empty(),
        Requirement::TargetCryptNotEmpty => !st.seats[t.index()].crypt.is_empty(),
        Requirement::TargetSeatFailedBleedSinceYourLastTurn => st.seats[t.index()]
            .failed_bleed_turn
            .0
            .is_some_and(|turn| turn > st.seats[seat.index()].previous_turn),
        Requirement::NotPrey => t != st.prey(seat),
        Requirement::PredatorsPredator => t == st.predator(st.predator(seat)),
        Requirement::TargetPrey => t == st.prey(seat),
        Requirement::TargetSeatHasEdge => st.seats[t.index()].has_edge,
        Requirement::TargetPredator => t == st.predator(seat) && t != seat,
        Requirement::TargetPredatorOrPrey => t == st.prey(seat) || t == st.predator(seat),
        Requirement::TargetPoolMoreThanYours => {
            st.seats[t.index()].pool > st.seats[seat.index()].pool
        }
        Requirement::TargetSeatOusting => st.seats[t.index()].oust_pending,
        Requirement::TargetSeatLostTitled => st.titled_left.iter().any(|&(s, _)| s == t),
        Requirement::CanSaveTarget => st.seats[seat.index()].pool > 1 - st.seats[t.index()].pool,
        Requirement::TargetAshAtLeast(n) => {
            let s = &st.seats[t.index()];
            s.ash.len() + s.ash_crypt.len() >= n as usize
        }
        Requirement::TargetAshHasLibraryCard => !st.seats[t.index()].ash.is_empty(),
        Requirement::TargetHasUncontrolled => !st.seats[t.index()].uncontrolled.is_empty(),
        Requirement::TargetSeatHasEdgeAsDeclared => st.seats[t.index()].has_edge,
        Requirement::TargetSeatContestsWithYou { vampire_only } => {
            t != seat && st.contested_with(seat, t, vampire_only)
        }
        _ => true,
    }
}

/// Evaluate a requirement against a candidate card target of `actor`'s
/// action.
pub fn holds_for_card_target(
    req: Requirement,
    st: &GameState,
    seat: SeatId,
    actor: Option<MinionId>,
    id: CardId,
) -> bool {
    let c = &st.cards[id.index()];
    match req {
        Requirement::NotControlled => st.card_controller(id) != seat,
        Requirement::Controlled => st.card_controller(id) == seat,
        Requirement::NotHost => actor.is_none() || c.host != actor,
        // A stand-in is no card on it: its card is in the ash heap, display
        // only (rules-qa 21.1; Callirus).
        Requirement::TargetOnActor => actor.is_some() && c.host == actor && !c.effect_only,
        // Its cost as modified in play, reductions on playing aside (ANK
        // 20181215, LSJ 20080125, LSJ 20040701).
        Requirement::TargetWeaponSeizable {
            pool_above,
            damage_above,
        } => {
            let target = c.host.map_or(Target::None, Target::Minion);
            is_weapon(c.card)
                && (pool_cost(st, st.card_controller(id), c.card, target) > pool_above as i32
                    || regular_strike_damage(c.card)
                        .is_some_and(|(n, aggravated)| aggravated || n > damage_above))
        }
        // A card that became another has no type nor label, still a card
        // (Enhanced Coagulant).
        Requirement::TargetCard(f) if f != CardFilter::Any && became(c.card, c.mode) => false,
        // A location in play is no equipment (Living Manse; rules-qa 17.4);
        // a card that became a weapon is (Weighted Walking Stick, Zip Gun).
        Requirement::TargetCard(CardFilter::Type(CardType::Equipment)) => {
            is_equipment_in_play(c.card) || becomes_weapon(c.card)
        }
        // An equipment's cost read with its bearer's reductions (Ivan
        // Krenyenko: RTR 19941109).
        Requirement::TargetCard(CardFilter::CostAtMost(n)) => {
            match c.host.filter(|_| is_equipment_in_play(c.card)) {
                Some(h) => {
                    let fixed = |k: Cost| match k {
                        Cost::Fixed(k) => Some(k),
                        Cost::None => Some(0),
                        Cost::X => None,
                    };
                    let lib = &LIBRARY[c.card as usize];
                    let (Some(pool), Some(mut blood)) =
                        (fixed(lib.pool_cost), fixed(lib.blood_cost))
                    else {
                        return false;
                    };
                    let mut pool = pool as i32;
                    st.printed_cost_off(h, c.card, c.mode)
                        .apply(&mut pool, &mut blood);
                    // A locquipment's standing reduction (Therbold Realty).
                    if st.card_in_play_matches(id, CardFilter::Location) {
                        let off = st.location_discount(st.card_controller(id));
                        pool = (pool - off as i32).max(0);
                        blood = blood.saturating_sub(off);
                    }
                    pool <= n as i32 && blood <= n
                }
                // A location's standing reduction, of its blood or pool cost
                // (Therbold Realty; LSJ 20080107, LSJ 20091124).
                None if st.card_in_play_matches(id, CardFilter::Location) => {
                    let lib = &LIBRARY[c.card as usize];
                    let off = st.location_discount(st.card_controller(id)) as i32;
                    match (lib.pool_cost, lib.blood_cost) {
                        (Cost::X, _) | (_, Cost::X) => false,
                        (p, b) => {
                            let k = |k: Cost| match k {
                                Cost::Fixed(k) => k as i32,
                                _ => 0,
                            };
                            (k(p) - off).max(0) <= n as i32 && (k(b) - off).max(0) <= n as i32
                        }
                    }
                }
                None => CardFilter::CostAtMost(n).matches(c.card),
            }
        }
        Requirement::TargetCard(f) => st.card_in_play_matches(id, f),
        Requirement::TargetCardWithout(name) => !st
            .cards
            .iter()
            .any(|o| o.present() && o.on_card == Some(id) && LIBRARY[o.card as usize].name == name),
        Requirement::TargetUsesCounters => uses_counters(c.card),
        Requirement::TargetCounterRoom => st.counter_room(id) > 0,
        Requirement::TargetCardCountersAtLeast(n) => c.counters >= n,
        Requirement::TargetWeapon => is_weapon(c.card),
        Requirement::TargetOnReadyMinion => c.host.is_some_and(|h| st.minions[h.index()].ready()),
        Requirement::TargetOnVampire => c.host.is_some_and(|h| !st.minions[h.index()].is_ally()),
        Requirement::TargetOnClan(clan) => c
            .host
            .is_some_and(|h| st.minions[h.index()].clan() == Some(clan)),
        Requirement::TargetOnAlly => c.host.is_some_and(|h| st.minions[h.index()].is_ally()),
        Requirement::TargetOnTorpidVampire => c.host.is_some_and(|h| {
            let v = &st.minions[h.index()];
            v.is_vampire() && v.in_torpor
        }),
        Requirement::TargetOnOwnMinion => {
            c.host.is_some_and(|h| st.minions[h.index()].owner == seat)
        }
        Requirement::TargetCardPlayedByOther => c.owner != seat,
        Requirement::TargetOnPreyMinion => c
            .host
            .is_some_and(|h| st.minions[h.index()].owner == st.prey(seat)),
        Requirement::CardControlledByPrey => st.card_controller(id) == st.prey(seat),
        Requirement::CardControllerMoreLocations => {
            st.locations_controlled(st.card_controller(id)) > st.locations_controlled(seat)
        }
        Requirement::CardControlledByPredatorOrPrey => {
            let c = st.card_controller(id);
            c == st.prey(seat) || c == st.predator(seat)
        }
        Requirement::ActorMayHoldTarget => {
            actor.is_some_and(|m| st.can_hold(m, c.card, &[])) && !st.pinned(id)
        }
        // Unlocked, and not a card of that name (Powerbase: Savannah).
        Requirement::TargetUnlocked => !c.locked,
        Requirement::TargetLocked => c.locked,
        Requirement::TargetNotNamed(n) => LIBRARY[c.card as usize].name != n,
        // A card on a locked non-anarch minion of the predator or prey
        // (Smear Campaign).
        Requirement::TargetOnLockedMinion => c.host.is_some_and(|h| st.minions[h.index()].locked),
        Requirement::TargetMarkedThisTurn => st.marked_cards.0.iter().any(|&(by, m, turn)| {
            m == id
                && turn == st.turn
                && st.cards[by.index()].present()
                && st.card_controller(by) == seat
        }),
        Requirement::TargetOnAllyOrYounger => c.host.is_some_and(|h| {
            st.minions[h.index()].is_ally() || actor.is_some_and(|a| st.younger_by(h, a, seat))
        }),
        Requirement::TargetOnMinionNotOfSect(sect) => {
            c.host.is_some_and(|h| st.sect_of(h) != Some(sect))
        }
        Requirement::TargetOnPredatorOrPreyMinion => c.host.is_some_and(|h| {
            let o = st.minions[h.index()].owner;
            o != seat && (o == st.predator(seat) || o == st.prey(seat))
        }),
        Requirement::TargetCardNot(f) => {
            !holds_for_card_target(Requirement::TargetCard(f), st, seat, actor, id)
        }
        Requirement::TargetDisciplineNotSuperiorOnActor => st
            .card_discipline(id)
            .zip(actor)
            .is_some_and(|(d, a)| st.discipline_level(a, d) < 2),
        Requirement::TargetOnSameCircle { sanguinus } => c.host.zip(actor).is_some_and(|(h, a)| {
            if sanguinus {
                st.same_circle_for_play(a, h)
            } else {
                st.same_circle(a, h)
            }
        }),
        // Equipment or retainer (Donnybrook [obf]).
        Requirement::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
            reqs.iter()
                .all(|&r| holds_for_card_target(r, st, seat, actor, id))
        }),
        _ => true,
    }
}

/// Evaluate a predicate on the card in play itself (an in-play ability's
/// "lock this card", a rider's counters), within the current action if any.
pub fn holds_for_card(
    req: Requirement,
    st: &GameState,
    id: CardId,
    action: Option<&ActionCtx>,
) -> bool {
    let c = &st.cards[id.index()];
    match req {
        // "This Lasombra" on a card its controller uses (Zaire River
        // Ferry): read on its bearer, which may have changed (RTR 19960112).
        Requirement::HostClan(_)
        | Requirement::HostSect(_)
        | Requirement::HostDiscipline(_)
        | Requirement::HostReady => c.bearer().is_none_or(|h| holds_for_host(req, st, h)),
        Requirement::CardBecameRetainer => c.became.0.is_some(),
        Requirement::ActionTargetsHost => action.is_some_and(|a| {
            a.directed_seat(st).is_some()
                && c.host.is_some_and(|h| a.target_minions().any(|t| t == h))
        }),
        Requirement::DirectedAtCardItIsOn => action.is_some_and(|a| {
            a.directed_seat(st).is_some() && c.on_card.is_some_and(|on| a.target_card() == Some(on))
        }),
        Requirement::CardControllerActive => st.card_controller(id) == st.active,
        Requirement::HostOutOfPlay => c.host.is_some_and(|h| {
            let v = &st.minions[h.index()];
            v.in_play && v.out_of_play && v.is_vampire()
        }),
        // The host in the combat that just ended, its opponent not ready
        // (Monster).
        Requirement::HostCombatOpponentNotReady => {
            let host = c.bearer();
            action.and_then(|a| a.last_combat).is_some_and(|pair| {
                host.is_some_and(|h| pair.contains(&h))
                    && pair
                        .iter()
                        .any(|&o| Some(o) != host && !st.minions[o.index()].ready())
            })
        }
        // A burned vampire is not ready; an ally opponent does not count.
        Requirement::HostCombatOpposingVampireNotReady => {
            let host = c.bearer();
            action.and_then(|a| a.last_combat).is_some_and(|pair| {
                host.is_some_and(|h| pair.contains(&h))
                    && pair.iter().any(|&o| {
                        let v = &st.minions[o.index()];
                        Some(o) != host && v.is_vampire() && !v.ready()
                    })
            })
        }
        Requirement::HostUsedDisciplines(n) => {
            let host = c.bearer();
            action.is_some_and(|a| {
                let mut used: Vec<&str> = a
                    .disciplines_played
                    .iter()
                    .filter(|(m, _)| Some(*m) == host)
                    .map(|(_, d)| *d)
                    .collect();
                used.sort_unstable();
                used.dedup();
                used.len() >= n as usize
            })
        }
        // Emerald Legionnaire: the copies its controller controls in play,
        // against the ready unique vampires of the clan they control.
        Requirement::FewerCopiesThanReadyOfClan(clan) => {
            let controller = st.card_controller(id);
            let copies = st
                .cards
                .iter()
                .enumerate()
                .filter(|&(j, o)| {
                    o.present()
                        && o.card == c.card
                        && st.card_controller(CardId(j as u32)) == controller
                })
                .count();
            let ready = st
                .minions_of(controller)
                .filter(|&m| {
                    let v = &st.minions[m.index()];
                    v.vampire().is_some_and(|c| c.unique) && v.ready() && v.clan() == Some(clan)
                })
                .count();
            copies < ready
        }
        // Phase uses by the copies its controller controls (Split the Veil).
        Requirement::FewerCopiesUsedThisPhase(n) => {
            let controller = st.card_controller(id);
            let used = st
                .cards
                .iter()
                .enumerate()
                .filter(|&(j, o)| {
                    o.card == c.card
                        && st.card_controller(CardId(j as u32)) == controller
                        && st
                            .phase_uses
                            .iter()
                            .any(|(src, _)| *src == AbilitySource::Card(CardId(j as u32)))
                })
                .count();
            used < n as usize
        }
        // The remembered set, its host's controller not counted (LSJ
        // 20100527), all among the action's targets (rules-qa 24.5).
        Requirement::DirectedAtRemembered => {
            let remembered = match c.host {
                Some(h) => c.against.without(st.minions[h.index()].owner),
                None => c.against,
            };
            !remembered.is_empty()
                && action.is_some_and(|a| remembered.is_subset(a.directed_seats(st)))
        }
        // An ally's own card: the ally locks ("this ally can lock to").
        Requirement::ReferendumToBurnThisCard => action.is_some_and(|a| {
            a.kind == crate::decision::ActionKind::Political
                && a.source == Some(AbilitySource::Card(id))
        }),
        Requirement::CardUnlocked => match c.body {
            Some(m) => !st.minions[m.index()].locked,
            None => !c.locked,
        },
        Requirement::CountersAtLeast(n) => c.counters >= n,
        Requirement::CountersAtLeastHostBlood => c
            .host
            .is_some_and(|h| c.counters >= st.minions[h.index()].blood),
        Requirement::CopiesInPlayAtLeast(n) => st.copies_in_play(c.card).len() >= n as usize,
        Requirement::CountersWithBleedGainAtLeast(n) => {
            let gain = action.is_some_and(|a| a.momentum.contains(&(id, true)));
            c.counters + u8::from(gain) >= n
        }
        Requirement::CountersAtMost(n) => c.counters <= n,
        Requirement::BoonTargetActive => c.against.contains(st.active),
        Requirement::EnteredBeforeThisTurn => c.entered < st.turn,
        Requirement::EnteredBeforeThisAction => c.entered_action != st.action_serial,
        Requirement::CardMode(n) => c.mode == n,
        Requirement::StoreEmpty => c.stored.is_empty(),
        Requirement::StoreNotEmpty => !c.stored.is_empty(),
        Requirement::SuperiorVersion => c.mode > 0,
        Requirement::BasicVersion => c.mode == 0,
        Requirement::CardLocked => match c.body {
            Some(m) => st.minions[m.index()].locked,
            None => c.locked,
        },
        Requirement::LifeAtLeast(n) => match c.body {
            Some(m) => st.minions[m.index()].blood >= n,
            None => c.counters >= n,
        },
        Requirement::ControllerControlsHost => c
            .host
            .is_some_and(|h| st.minions[h.index()].owner == c.controller),
        Requirement::ChosenInPlay => c
            .chosen
            .first()
            .is_some_and(|m| st.minions[m.index()].in_play),
        // A card id is never reused: one returned to play is another
        // (LSJ 20040726, ANK 20191031).
        Requirement::ChosenCardInPlay => {
            c.chosen_card.0.is_some_and(|e| st.cards[e.index()].in_play)
        }
        Requirement::DirectedAtChosenCardYouControl => c.chosen_card.0.is_some_and(|e| {
            st.cards[e.index()].in_play
                && st.card_controller(e) == st.card_controller(id)
                && action.is_some_and(|a| a.target == Target::Card(e))
        }),
        Requirement::HostInterceptWouldBeNeeded => c
            .host
            .zip(action)
            .is_some_and(|(h, a)| a.stealth(st) > a.intercept_of(st, h)),
        Requirement::ChosenCardBearerNotYours => c.chosen_card.0.is_some_and(|e| {
            st.cards[e.index()]
                .bearer()
                .is_some_and(|b| st.minions[b.index()].owner != st.card_controller(id))
        }),
        _ => true,
    }
}

/// Evaluate a host predicate for an in-play ability.
pub fn holds_for_host(req: Requirement, st: &GameState, host: MinionId) -> bool {
    let v = &st.minions[host.index()];
    match req {
        Requirement::ControlsReadyTitledOther(classes) => st.minions_of(v.owner).any(|o| {
            o != host
                && st.minions[o.index()].ready()
                && classes.iter().any(|c| c.matches(st.title_of(o)))
        }),
        Requirement::HostLocked => v.locked,
        Requirement::EquippedOffActionLabeled(l) => st.equipped_off_action_with(host, l),
        Requirement::HostUnlocked => !v.locked,
        Requirement::HostReady => v.ready(),
        Requirement::ActivePoxed => st
            .minions_of(st.active)
            .any(|m| st.minions[m.index()].pox > 0),
        Requirement::ActiveControlsReadyClan(clans) => st.minions_of(st.active).any(|m| {
            let o = &st.minions[m.index()];
            o.ready() && o.is_vampire() && o.clan().is_some_and(|c| clans.contains(&c))
        }),
        Requirement::HostConvictionAtLeast(n) => st.convictions(host).len() >= n as usize,
        Requirement::HostHoldsUnlocked(h, n) => st.holds_unlocked(host, h) >= n,
        Requirement::HostIncapacitated => v.present() && v.incapacitated,
        Requirement::HostUnlockedAtTurnStart => {
            st.vampires_unlocked_at_turn_start.0.contains(&host)
        }
        Requirement::ImbuedRecoveryGranted => (0..st.minions.len()).any(|i| {
            st.minions[i].present()
                && st.printed_mod(
                    MinionId(i as u32),
                    Stat::GrantsImbuedRecovery,
                    crate::state::PrintedCtx::default(),
                ) > 0
        }),
        Requirement::HostControllerReadyImbuedAtLeast(n) => {
            st.minions_of(v.owner)
                .filter(|&o| st.minions[o.index()].is_imbued() && st.minions[o.index()].ready())
                .count()
                >= n as usize
        }
        Requirement::HostVampire => v.is_vampire(),
        Requirement::HostAlly => v.is_ally(),
        Requirement::HostBloodAtLeast(n) => v.blood >= n,
        Requirement::HostBloodAtMost(n) => v.blood <= n,
        Requirement::HostBelowCapacity => st.capacity_of(host).is_some_and(|c| v.blood < c),
        Requirement::HostBelowStartingLife => st.ally_body(host).is_some_and(|b| v.blood < b.life),
        Requirement::HostControllerPoolAtLeast(n) => st.seats[v.owner.index()].pool >= n as i32,
        Requirement::HostInTorpor => v.in_play && v.in_torpor,
        Requirement::HostDidNotHunt => !v.hunted,
        Requirement::HostAnnouncedNoAction => !v.attempted_this_turn,
        Requirement::GehennaInPlay(n) => st.gehenna_in_play() >= n as usize,
        Requirement::NamedInPlay(name) => st.named_in_play(name),
        Requirement::NoneNamedInPlay(name) => !st.named_in_play(name),
        Requirement::HostHolds(h) => st.holds_a(host, h),
        Requirement::GehennaOfOthersInPlay(n) => st.gehenna_of_others(v.owner) >= n as usize,
        Requirement::NoGehennaInPlay => st.gehenna_in_play() == 0,
        Requirement::HostControllerActive => v.in_play && v.owner == st.active,
        Requirement::HostControllersPreyActive => {
            v.in_play && st.active != v.owner && st.active == st.prey(v.owner)
        }
        Requirement::HostControllerPutNoGehenna => !st.seats[v.owner.index()].gehenna_put,
        // Gravebound Drone: another copy of it is the user's combatant.
        Requirement::OwnCombatantOtherCopy => st.combatants.is_some_and(|pair| {
            pair.iter().any(|&m| {
                m != host
                    && st.minions[m.index()].owner == v.owner
                    && st.minions[m.index()].name() == v.name()
            })
        }),
        Requirement::HostClan(c) => v.clan() == Some(c),
        Requirement::HostSect(s) => st.sect_of(host) == Some(s),
        Requirement::HostDiscipline(d) => st.has_discipline(host, d),
        Requirement::HostControllerHasEdge => st.seats[v.owner.index()].has_edge,
        Requirement::ReadyNamed(name) => st.ready_named(name, None),
        _ => true,
    }
}
