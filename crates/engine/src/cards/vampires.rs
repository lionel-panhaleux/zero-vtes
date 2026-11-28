//! Printed text of vampires, keyed by printed name like the library
//! `defs`. The crypt data (`crate::crypt`) stays generated; what the text
//! does is written here: plain modifiers read live by
//! `GameState::printed_mod`, and abilities in the card vocabulary (the
//! actor `Host` is the vampire itself). A vampire may land with part of
//! its text — every vampire ends with all of it (rules-qa 13.1) — the rest
//! quoted in `incomplete`.

use super::defs::{MASTER_DISCIPLINE_CARD, NON_CAMARILLA};
use super::{
    bleed, mode_of, target, Actor, BlockRider, CardFilter, Effect, Hook, Lasting, LendsBasic,
    LibraryOf, Limit, MergedLoses, MinionCounter, ModeDef, Per, PlaysAs, Printed, PrintedTo,
    RefEffect, ReferendumDef, Requirement as R, Rider, RiderScope, Stat, StrikeKind, SuperiorWhile,
    TargetKind, TargetSpec, Term, Terms, TitleClass, VampireDef, VoteGrant, Voters, Window,
    CITY_TITLES, VAMP,
};
use crate::combat::Range;
use crate::crypt::{Sect, Title};
use crate::decision::ActionKind;
use crate::library::{CardType, Label};

const fn own(stat: Stat, n: i8, requires: &'static [R]) -> Printed {
    Printed {
        stat,
        n,
        to: PrintedTo::Itself,
        per: Per::One,
        requires,
    }
}

/// An ability with a limit, no target and no terms.
pub(super) const fn ability(
    windows: &'static [Window],
    actor: Actor,
    requires: &'static [R],
    limit: Limit,
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        windows,
        actor,
        requires,
        target: None,
        terms: None,
        waives_needed: false,
        limit: Some(limit),
        effects,
    }
}

/// A printed action ("… as a +1 stealth action"): the vampire's own,
/// declared in the minion phase, its effects resolving on success.
pub(super) const fn printed_action(
    target: Option<TargetSpec>,
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::Host,
        requires: &[],
        target,
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// "… can enter combat with <filter> as a Ⓓ action": another Methuselah's
/// ready minion, the combat part of the action (spec §4.1.2).
pub(super) const fn enter_combat(filter: &'static [R]) -> ModeDef {
    printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter,
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::EnterCombatWithTarget,
        ],
    )
}

/// "… can steal <filter> equipment as a Ⓓ action": moved to the vampire on
/// success, if it could still hold it (like an equip from another minion),
/// directed at the equipment's controller, never its own Methuselah's
/// (rules-qa 90.4).
const fn steal_equipment(filter: &'static [R], effects: &'static [Effect]) -> ModeDef {
    printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter,
        }),
        effects,
    )
}

/// "Gets 1 optional maneuver … each combat" (Abaddon, Saku Pihlajamäki).
pub(super) const MANEUVER_EACH_COMBAT: ModeDef = ability(
    &[Window::CombatDetermineRange],
    Actor::Host,
    &[],
    Limit::PerCombat,
    &[Effect::Maneuver],
);

/// "Gets 1 optional maneuver during the first round of combat" (Antón de
/// Concepción, Federico di Padua): once (rules-digest D7).
pub(super) const MANEUVER_FIRST_ROUND: ModeDef = ability(
    &[Window::CombatDetermineRange],
    Actor::Host,
    &[R::FirstRound],
    Limit::PerCombat,
    &[Effect::Maneuver],
);

/// "Once each combat, … can strike: dodge" (Flávio Gonçalves).
pub(super) const DODGE_EACH_COMBAT: ModeDef = ability(
    &[Window::CombatStrikeDeclaration],
    Actor::Host,
    &[],
    Limit::PerCombat,
    &[Effect::Strike(StrikeKind::Dodge)],
);

pub static ABADDON: VampireDef = VampireDef {
    name: "Abaddon",
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::Press],
        ),
    ],
    ..VAMP
};

/// "During an action, Abraham can discard a card requiring Blood Sorcery
/// [tha] to get +1 intercept or +1 stealth": stealth on his action, intercept
/// on his block attempt, each only when needed (rules-qa 3.2), once each
/// action (rules-qa 6.6).
pub static ABRAHAM_DUSABLE: VampireDef = VampireDef {
    name: "Abraham DuSable",
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Discipline("tha"),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::StealthNeeded],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Discipline("tha"),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Host,
                &[R::InterceptNeeded],
                &[Effect::AddIntercept(1)],
            )
        },
    ],
    ..VAMP
};

/// "Abraham can play cards requiring a Tremere as if he were a Tremere.
/// While he is ready, you get +1 hand size." Cards he plays, played
/// normally (LSJ 20050119), not his Methuselah's (rules-qa 41.1): Outcast
/// Mage, recruited.
pub static ABRAHAM_MELLON: VampireDef = VampireDef {
    name: "Abraham Mellon",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    plays_as: Some(PlaysAs {
        clans: &["Tremere"],
        methuselah: false,
    }),
    ..VAMP
};

/// "Rescuing an older vampire from torpor costs Adelino -2 blood": the
/// action's cost, whoever pays it (PIB 20110918, LSJ 20020304-2); older:
/// of higher capacity (rules-qa 41.14).
pub static ADELINO_DA_SILVA: VampireDef = VampireDef {
    name: "Adelino Da Silva",
    printed: &[own(Stat::RescueDiscount, 2, &[R::OpponentOlder])],
    ..VAMP
};

/// "Adisa can enter combat with an ally or younger vampire as a Ⓓ action. If
/// she successfully hunts, she does not unlock as normal during her next
/// unlock phase." A successful hunt gets its blood, at capacity too
/// (owner, rules-qa 89.26).
pub static ADISA: VampireDef = VampireDef {
    name: "Adisa",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AllyOrYounger,
    ])],
    riders: &[Rider {
        hook: Hook::SuccessfulHunt,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Adrino gets 1 press (mandatory) each combat, only usable to continue
/// combat": he must use it before passing the press step, unless a press to
/// continue already stands — it then waits for a later round (rules-qa
/// 14.1).
pub static ADRINO_MANAUARA: VampireDef = VampireDef {
    name: "Adrino Manauara",
    printed: &[own(Stat::MandatoryContinuePress, 1, &[])],
    ..VAMP
};

pub static AISHA_AZ_ZAHRA: VampireDef = VampireDef {
    name: "Aisha az-Zahra",
    printed: &[own(Stat::Bleed, 1, &[])],
    // A referendum ability: once per referendum, while locked or in torpor
    // (ANK 20220705; advanced rules §3.7.6.4); the Anarchs counted again
    // through the polling (owner, 2026-11-19).
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[
            Effect::HostBurnBlood(1),
            Effect::AddVotesPerReadySect(Sect::Anarch),
        ],
    )],
    ..VAMP
};

/// "If Alabástrom is ready during your turn, you can unlock another ready
/// Gargoyle you control": once that turn (rules-qa 15.2). Flight is a bare
/// trait — no card in the engine pool requires it (rules-qa 16.6).
pub static ALABASTROM: VampireDef = VampireDef {
    name: "Alabástrom",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorReady,
                R::ActorClan("Gargoyle"),
                R::NotHost,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

pub static ALEXA_DRAPER: VampireDef = VampireDef {
    name: "Alexa Draper",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("dom"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Vampires must burn 1 blood to cast votes and ballots against
/// referendums called by Alexander": each vampire casting against his
/// political action's referendum, himself included; a Methuselah's ballots
/// are not a vampire's (rules-qa 41.3).
pub static ALEXANDER_SILVERSON: VampireDef = VampireDef {
    name: "Alexander Silverson",
    printed: &[Printed {
        stat: Stat::VoteAgainstToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "After Alicia performs a successful directed action, you can discard a
/// political action card to lock a younger vampire controlled by (one of)
/// the target Methuselah(s)." Once per action (rules-qa 16.1).
pub static ALICIA_CORTEZ: VampireDef = VampireDef {
    name: "Alicia Cortez",
    abilities: &[ModeDef {
        windows: &[Window::ActionAfterResolution],
        actor: Actor::Host,
        requires: &[R::ActorActing, R::ActionDirected, R::ActionSuccessful],
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            // A locked vampire is a legal target with no effect: kept for
            // the cycling opportunity (rules-qa 16.4).
            filter: &[R::Younger, R::ControlledByDirectedSeat],
        }),
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        waives_needed: false,
        limit: Some(Limit::PerAction),
        effects: &[Effect::LockTarget],
    }],
    ..VAMP
};

/// "Once each turn, Aline can burn 1 blood to unlock after another Anarch
/// you control performs a successful action." In torpor too (LSJ 20011022).
pub static ALINE_GADEKE: VampireDef = VampireDef {
    name: "Aline Gädeke",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OtherActingControlled,
                R::ActingSectIn(&[Sect::Anarch]),
                R::ActionSuccessful,
                R::HostLocked,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static ANDRE_THE_MANIPULATOR: VampireDef = VampireDef {
    name: "André the Manipulator",
    printed: &[own(Stat::HandSize, 2, &[R::ThisVampireReady])],
    ..VAMP
};

pub static ARIANE: VampireDef = VampireDef {
    name: "Ariane",
    printed: &[own(Stat::Stealth, -1, &[R::ActionUndirected])],
    ..VAMP
};

/// "Aniel can burn 1 corruption counter or a card requiring a Discipline
/// from another ready minion as a +1 stealth Ⓓ action that costs 1
/// blood." One printed action on two kinds of target (one NRA identity,
/// `Effect::SameActionAs`): a card, directed at its controller, or a
/// minion with any corruption counters, directed at its controller;
/// undirected on Aniel's own Methuselah's (rulebook "Directed and
/// Undirected Actions": Ⓓ is a reminder).
pub static ANIEL: VampireDef = VampireDef {
    name: "Aniel",
    abilities: &[
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::RequiresDiscipline),
                    R::TargetOnReadyMinion,
                    R::NotHost,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BurnTargetCard,
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetCorrupted, R::ActorReady, R::OtherThanActor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BurnCorruptionFromTarget,
                Effect::SameActionAs(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Equipment cost Anne-Marie -1 pool": equipment she equips, from hand or
/// put on her by another card (Contraband, a search; rules-qa 36.5, 41.13).
pub static ANNE_MARIE_BOURGEOIS: VampireDef = VampireDef {
    name: "Anne-Marie Bourgeois, Inconnu Recruiter",
    printed: &[own(
        Stat::PoolCostOff,
        1,
        &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
    )],
    ..VAMP
};

/// "Apolonia can steal 1 blood from a younger vampire as a Ⓓ action." Any
/// younger vampire, one in torpor or with no blood included (rulebook
/// "Target"); undirected on her own Methuselah's.
pub static APOLONIA_CZARNECKI: VampireDef = VampireDef {
    name: "Apolonia Czarnecki",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealBloodFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "If Ayse is ready, you can use a discard phase action to add 1 blood to
/// her": each use spends one, not once per phase; not offered at capacity
/// (as the blood shuttles of cards in play).
pub static AYSE_DHANIAL: VampireDef = VampireDef {
    name: "Ayse Dhanial",
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Host,
        &[
            R::HostReady,
            R::DiscardPhaseActionLeft,
            R::HostBelowCapacity,
        ],
        &[Effect::SpendDiscardPhaseAction, Effect::AddHostBlood(1)],
    )],
    ..VAMP
};

pub static AZUCENA: VampireDef = VampireDef {
    name: "Azucena",
    printed: &[
        own(
            Stat::Intercept,
            1,
            &[R::OpponentClan("Lasombra"), R::OpponentYounger],
        ),
        own(
            Stat::Intercept,
            -1,
            &[R::OpponentClan("Lasombra"), R::OpponentOlder],
        ),
    ],
    ..VAMP
};

/// "Barachiel can enter combat with a minion as a Ⓓ action."
pub static BARACHIEL: VampireDef = VampireDef {
    name: "Barachiel",
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

pub static BRANIMIRA: VampireDef = VampireDef {
    name: "Branimira",
    printed: &[own(Stat::Intercept, 1, &[R::PoolAtMost(9)])],
    ..VAMP
};

pub static BRET_STRYKER: VampireDef = VampireDef {
    name: "Bret Stryker",
    printed: &[own(Stat::Intercept, -1, &[R::OpponentTitled])],
    ..VAMP
};

pub static CARMELITA_NEILLSON: VampireDef = VampireDef {
    name: "Carmelita Neillson",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    ..VAMP
};

pub static CASTELLAN: VampireDef = VampireDef {
    name: "Castellan",
    printed: &[
        own(Stat::Intercept, 1, &[R::ActionDirected]),
        own(Stat::Intercept, -1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

pub static CATALINA_VEGA: VampireDef = VampireDef {
    name: "Catalina Vega",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "If the referendum of a political action called by Cedrick is canceled
/// or fails, he goes to torpor after resolution."
pub static CEDRICK_CALHOUN: VampireDef = VampireDef {
    name: "Cedrick Calhoun",
    riders: &[Rider {
        hook: Hook::OwnReferendumFailed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::GoToTorpor],
    }],
    ..VAMP
};

/// "Once each combat, Chun Hei can burn 1 blood to get 1 additional strike
/// that does not count against the limit. +1 strength."
pub static CHUN_HEI: VampireDef = VampireDef {
    name: "Chun Hei",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikes {
                n: 1,
                limited: false,
            },
        ],
    )],
    ..VAMP
};

/// "Dafina can enter combat with a minion as a Ⓓ action."
pub static DAFINA_HANGANU: VampireDef = VampireDef {
    name: "Dafina Hanganu",
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Daria can lock to give another Nosferatu +1 stealth. Directed actions
/// cost her +1 blood." The stealth: the acting minion's, when needed
/// (rules-qa 3.2), any Methuselah's; the lock cost makes it once per unlock
/// (advanced rules §1.5.4), in torpor too (LSJ 20011022). The blood: the
/// action's cost — with the action's own blood cost, payable as it is
/// announced; paid first as it resolves, unpaid if it is blocked; unpayable
/// by then, the action fizzles (rules-qa 3.6, 42.1, 42.6).
pub static DARIA: VampireDef = VampireDef {
    name: "Daria",
    abilities: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::Host,
        &[
            R::HostUnlocked,
            R::OtherActingClan("Nosferatu"),
            R::StealthNeeded,
        ],
        &[Effect::LockActor, Effect::AddStealth(1)],
    )],
    printed: &[own(Stat::ActionCost, 1, &[R::ActionDirected])],
    ..VAMP
};

/// "Darius can steal a non-electronic, non-vehicle, non-weapon equipment
/// as a Ⓓ action." No electronic equipment is in the V5 pool.
pub static DARIUS_SHIRAZI: VampireDef = VampireDef {
    name: "Darius Shirazi",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[
                Label::Electronic,
                Label::Vehicle,
                Label::Weapon,
            ])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "In combat, strike cards cost the opposing minion +1 blood or life. +1
/// stealth." A card played in a strike mode (a dodge included) by the
/// minion in combat with her, whether she acts or blocks — never her own;
/// an ally pays in life, its last one too: it burns and the combat ends
/// (rules-qa 41.4, 42.2; ANK 20180928-1). Read live.
pub static DJENEBA: VampireDef = VampireDef {
    name: "Djeneba",
    printed: &[
        Printed {
            stat: Stat::StrikeCardToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Rescuing a vampire from torpor costs Doc Martina -1 blood": the
/// action's cost, whoever pays it (PIB 20110918, LSJ 20020304-2).
pub static DOC_MARTINA: VampireDef = VampireDef {
    name: "Doc Martina",
    printed: &[own(Stat::RescueDiscount, 1, &[])],
    ..VAMP
};

/// "Dominica can search your library for a master archetype card, reveal it
/// and move it to your hand as a +1 stealth action."
pub static DOMINICA: VampireDef = VampireDef {
    name: "Dominica",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Labeled(CardType::Master, Label::Archetype),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

pub static DOWAGER_THE: VampireDef = VampireDef {
    name: "Dowager, The",
    printed: &[own(Stat::Intercept, 1, &[R::ActionDirected])],
    ..VAMP
};

pub static EGIDIA_ARRU: VampireDef = VampireDef {
    name: "Egidia Arrú",
    printed: &[own(Stat::Strength, 1, &[])],
    // "After a minion in combat with Egidia leaves the ready region, their
    // controller burns 1 pool."
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "If you control a locked minion, Elen must bleed with +1 bleed as a Ⓓ
/// action unless she must hunt." Her own action, mandatory while the
/// condition holds; a bleed of another source does not discharge it, and
/// having bled before it attached she is stuck (spec §3.9, ANK 20211009-2).
pub static ELEN_KAMJIAN: VampireDef = VampireDef {
    name: "Elen Kamjian",
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[R::ControlsLockedMinion],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::MandatoryAction,
            bleed(1, false),
        ],
    )],
    ..VAMP
};

/// "As a minion announces an action directed at Evan, flip a coin; if it is
/// tails, the action fails." An action of his controller's own minions is
/// undirected, so it is not flipped (LSJ 20030214-2). Group 6: the group 3
/// card has no text.
pub static EVAN_KLEIN: VampireDef = VampireDef {
    name: "Evan Klein",
    group: Some(6),
    riders: &[Rider {
        hook: Hook::ActionAnnouncedAtTarget,
        scope: RiderScope::Every,
        requires: &[R::ActingOtherController],
        effects: &[Effect::CoinFlipActionFails { toll_pool: 0 }],
    }],
    ..VAMP
};

/// "Minions with any of your corruption counters in combat with Faruq
/// cannot strike: combat ends. +1 strength."
pub static FARUQ_ABD_AL_QADIR: VampireDef = VampireDef {
    name: "Faruq Abd al-Qadir",
    printed: &[
        own(Stat::Strength, 1, &[]),
        Printed {
            stat: Stat::NoCombatEnds,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorCorruptedBySource],
        },
    ],
    ..VAMP
};

pub static FLAVIO_GONCALVES: VampireDef = VampireDef {
    name: "Flávio Gonçalves",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "During an action Gathii performs, you can reveal the top card of your
/// library. If it is a master card, he burns 1 blood; otherwise, he gets +1
/// stealth": once per action (rules-qa 15.1), usable before stealth is
/// needed, the stealth then not gained (ANK 20231031).
pub static GATHII: VampireDef = VampireDef {
    name: "Gathii",
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing],
            &[Effect::RevealTopCard {
                burn: 1,
                stealth: 1,
            }],
        )
    }],
    ..VAMP
};

/// "If Aemilius is ready during your unlock phase, your prey chooses a ready
/// minion they control; the chosen minion takes 1 unpreventable damage": a
/// mandatory unlock-phase effect his controller orders among theirs
/// (rules-qa 7.8), his readiness read then too; the minion chosen as it
/// resolves (rules-qa 41.11).
pub static GNAEUS_AEMILIUS_AUGUSTINUS: VampireDef = VampireDef {
    name: "Gnaeus Aemilius Augustinus",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::PreyChoosesMinionDamaged(1)],
    }],
    ..VAMP
};

/// "The Guardian cannot perform directed actions unless you control a ready
/// unique older Nosferatu. The Guardian can lock after resolution of a
/// successful bleed against you to enter combat with the acting minion."
/// The acting minion acts first in that combat (ANK 20221102); it returns
/// to the after-resolution window. A created vampire is not unique
/// (rules-qa 41.5).
pub static GUARDIAN_THE: VampireDef = VampireDef {
    name: "Guardian, The",
    printed: &[own(
        Stat::NoDirectedActions,
        1,
        &[R::ControlsNoReadyOlderOfClan("Nosferatu")],
    )],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::IsBleed,
            R::DirectedAtYou,
            R::BleedSuccessful,
        ],
        &[Effect::LockActor, Effect::EnterCombatWithActing],
    )],
    ..VAMP
};

pub static GWENLLIAN_ARWYN: VampireDef = VampireDef {
    name: "Gwenllian Arwyn",
    printed: &[own(Stat::Strength, 1, &[])],
    // The minion attempting to block her action, for the rest of the
    // action, stealth needed or not (a reduction: LSJ 20020612); once per
    // action (rules-qa 15.2).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionBlockAttempt],
            Actor::Host,
            &[R::ActorActing, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(-1)],
        )
    }],
    ..VAMP
};

pub static HAFTHOR_THORSTEINSSON: VampireDef = VampireDef {
    name: "Hafthor Thorsteinsson",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// An ally requiring Hecata, or printing Oblivion [obl] (Hel-Blá).
const HECATA_OR_OBLIVION: &[CardFilter] =
    &[CardFilter::Clan("Hecata"), CardFilter::Discipline("obl")];

/// "Hel-Blá can move an ally requiring Hecata or Oblivion [obl] from your
/// ash heap to your ready region, locked with life equal to its starting
/// life as a +1 stealth action that costs 1 blood." Put in play, not
/// recruited: no requirement, X = 0, its inferior version, able to act this
/// turn once unlocked (LSJ 20100204, 20040518-2, 20100302-1; RBK
/// recruit-ally). Offered while the ash heap holds one; named as the
/// action is declared, gone by resolution: no effect (rules-qa 41.6).
pub static HEL_BLA: VampireDef = VampireDef {
    name: "Hel-Blá",
    abilities: &[ModeDef {
        requires: &[R::AshHasAlly(HECATA_OR_OBLIVION)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::AllyFromAshLocked(HECATA_OR_OBLIVION),
            ],
        )
    }],
    ..VAMP
};

pub static HESHA_RUHADZE: VampireDef = VampireDef {
    name: "Hesha Ruhadze",
    group: Some(6),
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::UniqueEquipmentOn,
        requires: &[],
    }],
    ..VAMP
};

/// "Once each turn, if Ilonka is ready after a successful bleed against you,
/// she can look at the acting minion's controller's hand, then she can
/// discard 1 card at random from it": the count, 0 or 1, is chosen after
/// the look.
pub static ILONKA: VampireDef = VampireDef {
    name: "Ilonka",
    abilities: &[ModeDef {
        terms: Some(Terms::Count { min: 0, max: 1 }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::HostReady,
                R::IsBleed,
                R::DirectedAtYou,
                R::BleedSuccessful,
            ],
            &[Effect::ActingControllerDiscardsAtRandom],
        )
    }],
    ..VAMP
};

pub static JASON_SON_NEWBERRY: VampireDef = VampireDef {
    name: "Jason \"Son\" Newberry",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::VotesAgainstBloodHunt, 2, &[]),
    ],
    ..VAMP
};

/// "During your turn, you can burn the Edge to unlock Kalinda": wherever her
/// controller holds the impulse on their turn. G2: `KALINDA_G2`.
pub static KALINDA: VampireDef = VampireDef {
    name: "Kalinda",
    group: Some(6),
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HasEdge, R::HostLocked],
            &[Effect::BurnEdge, Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static KAMILE_PAUKSTYS: VampireDef = VampireDef {
    name: "Kamile Paukstys",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Once each combat, Kasim can discard a political action card before
/// range is determined to get +2 strength that combat. +1 bleed."
pub static KASIM_BAYAR: VampireDef = VampireDef {
    name: "Kasim Bayar",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            &[Effect::StrengthThisCombat(2)],
        )
    }],
    ..VAMP
};

/// "Once each turn, Keegan can unlock after performing a successful action
/// requiring a Gangrel": a fizzled action counts (ANK 20220218); locked,
/// the unlock self-limits like Aline Gädeke's; an action card, a retainer
/// or ally card, or a granted action requiring the clan (rules-qa 41.12).
pub static KEEGAN: VampireDef = VampireDef {
    name: "Keegan",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresClanOrDiscipline("Gangrel", ""),
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static KEVIN_JACKSON: VampireDef = VampireDef {
    name: "Kevin Jackson",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Brujah")]),
        Printed {
            stat: Stat::Strength,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorClan("Brujah")],
        },
    ],
    ..VAMP
};

/// "Animals (allies and retainers) cost Kuyén -1 blood or pool": off
/// whichever the card costs, one recruited or employed in a non-standard
/// way too (Piper; ANK 20210913, LSJ 20090116; rules-qa 41.13).
pub static KUYEN: VampireDef = VampireDef {
    name: "Kuyén",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::PlayedCard(CardFilter::HasLabel(Label::Animal)),
        ],
    )],
    ..VAMP
};

/// "You and Lady Scarlett can play cards requiring a Toreador as if she
/// were a Toreador": her own cards (Scorn of Adonis) and her Methuselah's
/// (Art Museum, Toreador Grand Ball — she may be its locked Toreador),
/// played normally (LSJ 20050119); the card's effects in play do not take
/// her for one — chosen by Toreador Grand Ball, she unlocks as normal (ANK
/// 20220816-2, LSJ 20101013; rules-qa 41.2).
pub static LADY_SCARLETT_CHURCHILL: VampireDef = VampireDef {
    name: "Lady Scarlett Churchill",
    plays_as: Some(PlaysAs {
        clans: &["Toreador"],
        methuselah: true,
    }),
    ..VAMP
};

/// "During a bleed action, Larissa can discard a card requiring Animalism
/// [ani] to get +1 bleed": her own bleed, before resolution (ANK 20231124),
/// once each bleed (rules-qa 6.6).
pub static LARISSA_MOREIRA: VampireDef = VampireDef {
    name: "Larissa Moreira",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("ani"),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Lenelle can exchange a card from your hand for a library card in your
/// ash heap as a +1 stealth action that costs 1 blood." Both cards named as
/// the action is announced (LSJ 20000222, LSJ 20011023); exchanged at
/// resolution if both are still there.
pub static LENELLE: VampireDef = VampireDef {
    name: "Lenelle, Mambo of Birmingham",
    abilities: &[ModeDef {
        requires: &[R::HandHas(CardFilter::Any, 1), R::AshNotEmpty],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::ExchangeHandForAsh(CardFilter::Any),
            ],
        )
    }],
    ..VAMP
};

pub static LENNY_BURKHEAD: VampireDef = VampireDef {
    name: "Lenny Burkhead",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "During your discard phase, you can move an animal retainer from a
/// vampire you control to another vampire you control": once each discard
/// phase (rules-qa 6.6), in torpor too (LSJ 20011022); the retainer and
/// the vampire it goes to both chosen as the ability is used (rules-qa
/// 41.7).
pub static LUCIANO_CARVALHO: VampireDef = VampireDef {
    name: "Luciano Carvalho",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                R::TargetOnVampire,
                R::Controlled,
            ],
        ),
        terms: Some(Terms::VampireToHoldTarget {
            anyone: false,
            ready: false,
        }),
        ..mode_of(&[Window::DiscardPhase], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Allies and retainers requiring a Tzimisce cost Máddji -1 blood or
/// pool": off whichever the card costs, however it is put in play
/// (rules-qa 36.5, 41.13).
pub static MADDJI: VampireDef = VampireDef {
    name: "Máddji, Mistress of Szlachtas",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::PlayedCard(CardFilter::Clan("Tzimisce")),
        ],
    )],
    ..VAMP
};

/// "During a bleed action, Liliana can remove seven cards in your ash heap
/// from the game to get an additional +1 bleed. +1 bleed." On her own
/// bleed, before resolution, once per action (the "during" template,
/// rules-qa 6.6, 15.2, 42.3, as Larissa Moreira); the seven cards are her
/// Methuselah's picks as she uses it, one at a time (there is no order to
/// the ash heap, LSJ 20090710) — burned vampires included. Not the limited
/// bleed bonus (rules-qa 42.7).
pub static MARCHESA_LILIANA: VampireDef = VampireDef {
    name: "Marchesa Liliana",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::AshAtLeast(7)],
            &[Effect::RemoveOwnAshCards(7), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Portia gets +1 stealth when hunting. Whenever her hunt is
/// blocked, she takes 1 environmental damage before range is determined
/// during the first round of the resulting combat." Any hunt, a card's too
/// (D17); preventable, staged and mended with the other pre-range damage
/// (ANK 20170930), no blocker's reduction (environmental).
pub static PORTIA: VampireDef = VampireDef {
    name: "Portia",
    printed: &[own(Stat::Stealth, 1, &[R::IsHunt])],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[R::IsHunt],
        effects: &[Effect::EnvironmentalDamageBeforeRange(1)],
    }],
    ..VAMP
};

/// "If Marialena is blocked, she burns 1 blood before block resolution."
pub static MARIALENA: VampireDef = VampireDef {
    name: "Marialena",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

pub static MARTINA_SRNANKOVA: VampireDef = VampireDef {
    name: "Martina Srnankova",
    printed: &[own(Stat::Intercept, 1, &[R::IsBleed])],
    ..VAMP
};

pub static MASSIMILIANO: VampireDef = VampireDef {
    name: "Massimiliano",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

pub static MICKEY_WHEELER: VampireDef = VampireDef {
    name: "Mickey Wheeler",
    printed: &[own(Stat::Strength, 1, &[R::OpponentOlder])],
    ..VAMP
};

/// "Younger vampires must burn 1 blood to attempt to block Mithras or to
/// cast votes or ballots against a referendum called by him. +2 bleed. +1
/// strength. +2 votes." Tolls on the attempt and on votes against his
/// political action's referendum, read live: a vampire of lower capacity —
/// never an ally, never himself; a Methuselah's ballots are not a vampire's
/// and a blood hunt called on him is not called by him (rules-qa 41.3,
/// 42.4). In torpor too — his leave-torpor action (LSJ 20011022).
pub static MITHRAS: VampireDef = VampireDef {
    name: "Mithras",
    group: Some(6),
    printed: &[
        Printed {
            stat: Stat::BlockToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::OpponentOlder],
        },
        Printed {
            stat: Stat::VoteAgainstToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::OpponentOlder],
        },
        own(Stat::Bleed, 2, &[]),
        own(Stat::Strength, 1, &[]),
        own(Stat::Votes, 2, &[]),
    ],
    ..VAMP
};

pub static MORA_THE_DEATH_SEER: VampireDef = VampireDef {
    name: "Mora, the Death Seer",
    printed: &[own(Stat::Bleed, 1, &[])],
    // Once per discard phase (a phase-framed clause, advanced rules
    // §1.2.1).
    abilities: &[ModeDef {
        terms: Some(Terms::AshCard),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostReady, R::AshNotEmpty],
            &[Effect::AshCardToLibraryBottom],
        )
    }],
    ..VAMP
};

/// "Once each turn, if she is ready, Anja can burn 1 blood after another
/// Hecata you control performs a successful action requiring Hecata or
/// Oblivion [obl] to unlock that Hecata": a fizzled action counts (ANK
/// 20220218); an acting Hecata unlocked since is a legal no-effect target
/// (rules-qa 4.3, 41.12).
pub static MOTHER_ANJA_GIOVANNI: VampireDef = VampireDef {
    name: "\"Mother\" Anja Giovanni",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::HostReady,
                R::OtherActingControlled,
                R::ActingClan("Hecata"),
                R::ActionSuccessful,
                R::ActionRequiresClanOrDiscipline("Hecata", "obl"),
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockActing],
        )
    }],
    ..VAMP
};

/// "Nathaniel can enter combat with a locked vampire as a Ⓓ action." A
/// target unlocked by resolution: successful, no effect (ANK 20210124).
pub static NATHANIEL_BORDRUFF: VampireDef = VampireDef {
    name: "Nathaniel Bordruff",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::TargetLocked,
    ])],
    ..VAMP
};

pub static NESERIAN: VampireDef = VampireDef {
    name: "Neserian",
    printed: &[
        own(Stat::Bleed, -1, &[R::ControlsNoLocation]),
        own(Stat::Votes, 1, &[R::ControlsLocation]),
    ],
    ..VAMP
};

/// "Noluthando inflicts +1 damage with ranged strikes (even at close
/// range)."
pub static NOLUTHANDO: VampireDef = VampireDef {
    name: "Noluthando",
    printed: &[own(Stat::RangedStrikeDamage, 1, &[])],
    ..VAMP
};

pub static NONU_DIS: VampireDef = VampireDef {
    name: "Nonu Dis",
    printed: &[own(Stat::Bleed, 1, &[])],
    // Once per master phase however many master cards are played in it
    // (ANK 20220617). "Follower of Set" is the clan's V5 name, Ministry.
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::ActorReady, R::ActorClan("Ministry")],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady, R::MasterCardPlayed],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

pub static OLUWAFUNMILAYO: VampireDef = VampireDef {
    name: "Oluwafunmilayo",
    printed: &[own(Stat::Intercept, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Once each combat involving a vampire you control, Opikun can burn 1
/// blood to prevent up to 2 non-aggravated damage to that vampire from the
/// opposing minion's strike." Strike damage only: not Carrion Crows' nor
/// Pulled Fangs' (rules-qa 74.1).
pub static OPIKUN: VampireDef = VampireDef {
    name: "Opikun",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::ForOwnCombatant,
        &[R::HostBloodAtLeast(1), R::StrikeNormalDamagePending],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(1),
            Effect::PreventStrike {
                n: 2,
                aggravated: false,
            },
        ],
    )],
    ..VAMP
};

pub static OSKAR_ANASOV: VampireDef = VampireDef {
    name: "Oskar Anasov",
    printed: &[own(Stat::Stealth, 1, &[])],
    // To the vampire of his controller attempting to block, while it needs
    // intercept (rules-qa 3.2), for the rest of the action; in torpor too
    // (LSJ 20011022); "during an action": once per action (rules-qa 15.2).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::YourAttemptNeedsIntercept, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
        )
    }],
    ..VAMP
};

/// "Once each combat, Phaibun can discard a card at random to strike:
/// dodge."
pub static PHAIBUN: VampireDef = VampireDef {
    name: "Phaibun",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HandNotEmpty],
        Limit::PerCombat,
        &[
            Effect::DiscardAtRandom(1),
            Effect::Strike(StrikeKind::Dodge),
        ],
    )],
    ..VAMP
};

pub static QUEEN_ANNE: VampireDef = VampireDef {
    name: "Queen Anne",
    group: Some(6),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Younger,
                    R::ActorSectIn(&[Sect::Camarilla]),
                    R::NotAbstaining,
                ],
            ),
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[
                    R::PollingStep,
                    R::ActorCalledReferendum,
                    R::HostBloodAtLeast(1),
                ],
                &[
                    Effect::HostBurnBlood(1),
                    Effect::Abstain {
                        lock: false,
                        burn: 0,
                    },
                ],
            )
        },
        ModeDef {
            windows: &[Window::ActionAfterResolution],
            actor: Actor::Host,
            // As the acting minion or as the blocker of a leave-torpor
            // action (rules-qa 16.2).
            requires: &[R::ActorDiablerised, R::HostLocked],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[Effect::UnlockActor],
        },
    ],
    ..VAMP
};

/// "Cards requiring Protean [pro] cost Ragnar -1 blood. Ragnar gets +1
/// strength in combat with an ally or younger vampire." Requiring = played
/// using Protean (rules-qa 38.4, 42.5): wherever he pays the card's blood,
/// combat cards included.
pub static RAGNAR_NORDSTROM: VampireDef = VampireDef {
    name: "Ragnar Nordstrom",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("pro")]),
        own(Stat::Strength, 1, &[R::OpponentAllyOrYounger]),
    ],
    ..VAMP
};

/// "Each time you play a location card, you can use up to 1 of Regina's
/// blood to pay some or all of its blood or pool cost": announced with the
/// card like a cost reduction, burned as the cost is paid; a locquipment
/// played as equipment too (LSJ 20080107, LSJ 20080114); in torpor too
/// (LSJ 20011022); a card another puts in play is still played (a search,
/// Contraband: rules-qa 41.13).
pub static REGINA_BLAKE: VampireDef = VampireDef {
    name: "Regina Blake",
    printed: &[own(
        Stat::BloodPaysCost,
        1,
        &[R::PlayedCard(CardFilter::Location)],
    )],
    ..VAMP
};

/// "After Richard successfully bleeds, he can look at the target
/// Methuselah's hand, then he can burn 1 blood to discard 1 card from it."
/// Once per action (rules-qa 16.1).
pub static RICHARD_DE_WORDE: VampireDef = VampireDef {
    name: "Richard de Worde",
    abilities: &[ModeDef {
        terms: Some(Terms::DirectedHandCard),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedSuccessful,
                R::HostBloodAtLeast(1),
                R::DirectedHandNotEmpty,
            ],
            &[Effect::HostBurnBlood(1)],
        )
    }],
    ..VAMP
};

pub static RINALDO_ALBIZZI: VampireDef = VampireDef {
    name: "Rinaldo Albizzi",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Once each turn, if Roger is ready during a combat involving a minion
/// you control, he can discard a card requiring Oblivion [obl] to give that
/// minion 1 maneuver": used as the range is determined (rules-qa 41.9).
const ROGER_MANEUVER: ModeDef = ModeDef {
    terms: Some(Terms::Discard {
        n: 1,
        of: CardFilter::Discipline("obl"),
    }),
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::CombatDetermineRange],
        Actor::ForOwnCombatant,
        &[R::HostReady],
        &[Effect::Maneuver],
    )
};

/// "Cards requiring Hecata and/or Oblivion [obl] cost Roger -1 blood": a
/// card requiring the clan, or played using Oblivion (rules-qa 38.4).
pub static ROGER_DE_CAMDEN: VampireDef = VampireDef {
    name: "Roger de Camden",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::AnyOf(&[
            &[R::PlayedCard(CardFilter::Clan("Hecata"))],
            &[R::PlayedRequiresDiscipline("obl")],
        ])],
    )],
    abilities: &[ROGER_MANEUVER],
    ..VAMP
};

pub static ROSE_ABAWI: VampireDef = VampireDef {
    name: "Rose Abawi",
    printed: &[own(Stat::Bleed, 1, &[R::ControlsVampireNamed("Mithras")])],
    ..VAMP
};

/// "Rowena can prevent 1 non-aggravated damage each round. She can strike:
/// combat ends in combat with a werewolf." A werewolf is an ally of that
/// subtype (advanced rules 5.7.1: the type line only).
pub static ROWENA: VampireDef = VampireDef {
    name: "Rowena",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::NonAggravatedDamagePending],
            Limit::PerRound,
            &[Effect::PreventNonAggravated(1)],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::OpponentSubtype(Label::Werewolf)],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..VAMP
};

pub static ROY: VampireDef = VampireDef {
    name: "Roy",
    printed: &[own(Stat::Strength, 1, &[R::OpponentTitled])],
    // "If Roy is unlocked during your discard phase, lock him": as the phase
    // ends, in torpor too (LSJ 20011022).
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostUnlocked],
        effects: &[Effect::LockActor],
    }],
    ..VAMP
};

/// "Saankaláxt can steal an equipment as a Ⓓ action that costs 1 blood."
/// Not a second vehicle (rules-qa 17.4).
pub static SAANKALAXT: VampireDef = VampireDef {
    name: "Saankaláxt",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sakhar can search your library for an equipment card, reveal it and
/// move it to your hand as a +1 stealth action."
pub static SAKHAR: VampireDef = VampireDef {
    name: "Sakhar",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Type(CardType::Equipment),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

pub static SAKU_PIHLAJAMAKI: VampireDef = VampireDef {
    name: "Saku Pihlajamäki",
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Seraphina can add 2 blood or life to a minion you control as a +1
/// stealth action, not to exceed starting life." A vampire's blood stops at
/// its capacity, an ally's life at its starting life (advanced rules
/// 5.5.2); one in torpor, or Seraphina herself, may be chosen.
pub static SERAPHINA: VampireDef = VampireDef {
    name: "Seraphina",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::Controlled]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BloodToTargetToStart(2),
        ],
    )],
    ..VAMP
};

/// "Minions with 1 or more of your corruption counters must burn 1 blood or
/// life to attempt to block Sergio": a toll on the attempt, in torpor too
/// — his leave-torpor action (LSJ 20011022).
pub static SERGIO_BUENO: VampireDef = VampireDef {
    name: "Sergio Bueno",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorCorruptedBySource],
    }],
    ..VAMP
};

pub static SREELEKHA: VampireDef = VampireDef {
    name: "Sreelekha",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "During your unlock phase, you can move 1 blood or life between Sri and
/// a mortal or mage ally you control, not to exceed their starting life":
/// one move each unlock phase, either way (rules-qa 6.6), in torpor too
/// (LSJ 20011022); the starting-life cap is the ally's — not offered to an
/// ally at its starting life —, Sri's blood above her capacity draining as
/// usual; an ally giving its last life burns (rules-qa 41.8). Mages:
/// Nephandus, Veneficti.
pub static SRI_SANSA: VampireDef = VampireDef {
    name: "Sri Sansa",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::AnyOf(&[
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mortal))],
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mage))],
                    ]),
                    R::TargetAllyHurt,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::AnyOf(&[
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mortal))],
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mage))],
                    ]),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[],
                &[Effect::TargetBloodToHost(1)],
            )
        },
    ],
    ..VAMP
};

/// "Blood hunt referendums called on Styles get +2 votes in favor of the
/// referendum."
pub static STYLES_MARGS: VampireDef = VampireDef {
    name: "Styles Margs",
    printed: &[own(Stat::BloodHuntVotesInFavor, 2, &[])],
    ..VAMP
};

/// "You can unlock Sybren after a referendum called by him passes."
pub static SYBREN_VAN_OOSTEN: VampireDef = VampireDef {
    name: "Sybren van Oosten",
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ReferendumPassed,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

pub static THEO_BELL: VampireDef = VampireDef {
    name: "Theo Bell",
    group: Some(6),
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Once each turn, if he is ready, Tommaso can burn 1 blood before range
/// is determined in a combat involving a wraith or zombie ally you control
/// to end that combat." From out of the combat, his ally the combatant
/// (rules-qa 41.10).
pub static TOMMASO_SFORZA: VampireDef = VampireDef {
    name: "Tommaso Sforza",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::ForOwnCombatant,
        &[
            R::HostReady,
            R::HostBloodAtLeast(1),
            R::AnyOf(&[
                &[R::ActorAllyCard(CardFilter::HasLabel(Label::Wraith))],
                &[R::ActorAllyCard(CardFilter::HasLabel(Label::Zombie))],
            ]),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::EndCombat],
    )],
    ..VAMP
};

/// "If Valerius is Camarilla and not a prince, he can steal the title held
/// by a prince as a Ⓓ action. +1 bleed." The prince loses the title and
/// Valerius gains it (a title he held is lost: one title per vampire), a
/// baron of the same city contesting it, his own Methuselah's too
/// (rules-qa 3.1).
pub static VALERIUS: VampireDef = VampireDef {
    name: "Valerius",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        requires: &[
            R::ActorSectIn(&[Sect::Camarilla]),
            R::ActorTitleNotIn(&[TitleClass::Prince]),
        ],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::NotControlled,
                    R::TargetTitleIn(&[TitleClass::Prince]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetTitle,
            ],
        )
    }],
    ..VAMP
};

pub static VALERIYA_ZINOVIEVA: VampireDef = VampireDef {
    name: "Valeriya Zinovieva",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

pub static WEIRICH_WALDBURG: VampireDef = VampireDef {
    name: "Weirich Waldburg",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::ActorTitleIn(&[TitleClass::Primogen]),
        ],
    }],
    ..VAMP
};

pub static YEWON_ONG: VampireDef = VampireDef {
    name: "Yewon Ong",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("obl"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Independent: While Parijat is ready, minions must burn the top card of
/// their library to attempt to block wraith or zombie allies." A toll on
/// the attempt: none possible from an empty library;
/// a forced attempt pays it once its card is replaced (ANK 20260317).
pub static PARIJAT: VampireDef = VampireDef {
    name: "Parijat, the Dark Oracle",
    printed: &[own(Stat::WraithZombieBlockToll, 1, &[])],
    ..VAMP
};

pub static VAMPIRES: [&VampireDef; 1260] = [
    &JOSEF_VON_BAUREN,
    &GABRIELLE_DI_RIGHETTI,
    &HAROLD_TANNER,
    &GIOTTO_VERDUCCI,
    &LEANDRO,
    &GUSTAPHE_BRUNNELLE,
    &VENERE_CARBONI,
    &NERGAL_ADV,
    &ANNABELLE_TRIABELL,
    &GENEVIEVE,
    &DARK_SELINA,
    &DROZODNY,
    &HARDESTADT,
    &MALABRANCA,
    &IAN_CARFAX,
    &VICTORIA_ASH_G7,
    &ALVARO,
    &AMBROSIO,
    &ANTONIO_DELGADO,
    &FRANCISCO_DOMINGO_DE_POLONIA,
    &GRATIANO,
    &ANGELICA,
    &AYELEA,
    &MARCIANA_GIOVANNI,
    &MONTANO,
    &ROYCE,
    &JOST_WERNER,
    &ZOE,
    &ANKA,
    &LAZAR_DOBRESCU,
    &SPLEEN,
    &KHALIL_RAVANA,
    &RICHTER,
    &APPOLONIUS,
    &APPOLONIUS_ADV,
    &DORKA,
    &GABI,
    &VIRI,
    &ZIZI,
    &AGI,
    &BARRY,
    &JERRY,
    &LARRY,
    &TERRY,
    &TOM,
    &DANYLO,
    &GAVRYLO,
    &PAVLO,
    &VOLO,
    &JACK,
    &MARK,
    &HERMANA_HAMBRIENTA_MAYOR,
    &HERMANA_HAMBRIENTA_MENOR,
    &PARIJAT,
    &ABADDON,
    &ABRAHAM_DUSABLE,
    &ABRAHAM_MELLON,
    &ADELINO_DA_SILVA,
    &ADISA,
    &ADRINO_MANAUARA,
    &ALABASTROM,
    &AISHA_AZ_ZAHRA,
    &ALEXA_DRAPER,
    &ALEXANDER_SILVERSON,
    &ALICIA_CORTEZ,
    &ALINE_GADEKE,
    &ANDRE_THE_MANIPULATOR,
    &ANIEL,
    &ANNE_MARIE_BOURGEOIS,
    &APOLONIA_CZARNECKI,
    &ARIANE,
    &AYSE_DHANIAL,
    &AZUCENA,
    &BARACHIEL,
    &BRANIMIRA,
    &BRET_STRYKER,
    &CARMELITA_NEILLSON,
    &CASTELLAN,
    &CATALINA_VEGA,
    &CEDRICK_CALHOUN,
    &CHUN_HEI,
    &DAFINA_HANGANU,
    &DARIA,
    &DARIUS_SHIRAZI,
    &DJENEBA,
    &DOC_MARTINA,
    &DOMINICA,
    &DOWAGER_THE,
    &EGIDIA_ARRU,
    &ELEN_KAMJIAN,
    &EVAN_KLEIN,
    &FARUQ_ABD_AL_QADIR,
    &FLAVIO_GONCALVES,
    &GATHII,
    &GNAEUS_AEMILIUS_AUGUSTINUS,
    &GUARDIAN_THE,
    &GWENLLIAN_ARWYN,
    &HAFTHOR_THORSTEINSSON,
    &HEL_BLA,
    &HESHA_RUHADZE,
    &ILONKA,
    &JASON_SON_NEWBERRY,
    &KALINDA,
    &KAMILE_PAUKSTYS,
    &KASIM_BAYAR,
    &KEEGAN,
    &KEVIN_JACKSON,
    &KUYEN,
    &LADY_SCARLETT_CHURCHILL,
    &LARISSA_MOREIRA,
    &LENELLE,
    &LENNY_BURKHEAD,
    &LUCIANO_CARVALHO,
    &MADDJI,
    &MARCHESA_LILIANA,
    &MARIALENA,
    &MARTINA_SRNANKOVA,
    &MASSIMILIANO,
    &MICKEY_WHEELER,
    &MITHRAS,
    &MORA_THE_DEATH_SEER,
    &MOTHER_ANJA_GIOVANNI,
    &NATHANIEL_BORDRUFF,
    &NESERIAN,
    &NOLUTHANDO,
    &NONU_DIS,
    &OLUWAFUNMILAYO,
    &OPIKUN,
    &OSKAR_ANASOV,
    &PHAIBUN,
    &QUEEN_ANNE,
    &RAGNAR_NORDSTROM,
    &REGINA_BLAKE,
    &RICHARD_DE_WORDE,
    &RINALDO_ALBIZZI,
    &ROGER_DE_CAMDEN,
    &ROSE_ABAWI,
    &ROWENA,
    &ROY,
    &SAANKALAXT,
    &SAKHAR,
    &SAKU_PIHLAJAMAKI,
    &SERAPHINA,
    &SERGIO_BUENO,
    &SREELEKHA,
    &SRI_SANSA,
    &STYLES_MARGS,
    &SYBREN_VAN_OOSTEN,
    &THEO_BELL,
    &TOMMASO_SFORZA,
    &VALERIUS,
    &VALERIYA_ZINOVIEVA,
    &WEIRICH_WALDBURG,
    &YEWON_ONG,
    &GILBERT_DUANE,
    &HARTMUT_STOVER,
    &INGRID_ROSSLER,
    &MARK_DECKER,
    &STANISLAVA,
    &XAVIAR_ADV,
    &DIANA_IADANZA,
    &FRANCOIS_VILLON,
    &MARCOS_BELEGRAD,
    &MODIUS,
    &SILVIAN_POPESCU,
    &AARADHYA,
    &DAMIAN,
    &KHIN_AYE,
    &REXTON,
    &URESSEG,
    &VENCESLAVA,
    &AELSWITH,
    &AGNIESZKA,
    &DEVORAH,
    &FOTINI_KATSIKARIS,
    &GOSTOSO,
    &JURGEN,
    &OSVALDO_KUHNEMANN,
    &VERRIX,
    &ALGIRDAS,
    &ANOUSHA,
    &CROSSBREAKER,
    &KALYANI,
    &SERHAT_GUNDE,
    &ABDERRAHIM,
    &ANXO_VILELA,
    &ASHUR_UBALLIT,
    &EULOGIO,
    &FRAU_SCHADEL,
    &HULDU,
    &SAKURA,
    &ALONSO_PETRODON,
    &ANARCH_CONVERT,
    &GABRIEL_TREMBLAY,
    &MAILA,
    &BRUNHILDE,
    &ELIMELECH,
    &REGINALD_MOORE,
    &THE_MEDIC,
    &VALKYRIE,
    &ARISHAT,
    &DANIELLE_DIRON,
    &SCOUT_YOUNGWOOD,
    &KAREN_SUADELA,
    &BENJAMIN_ROSE,
    &DMITRA_ILYANOVA,
    &GERALD_WINDHAM,
    &INYANGA,
    &LODIN,
    &MATASUNTHA,
    &NADIMA,
    &RANDALL,
    &FAKIR_AL_SIDI,
    &TJ,
    &GIOVANNI_DEL_GEORGIO,
    &MARY_ANNE_BLAIRE,
    &KARL_SCHREKT,
    &VICTOR_DONALDSON,
    &AKSINYA_DACLAU,
    &THEO_BELL_G2,
    &JULIET_PARR,
    &MISTRESS_FANCHON,
    &BEAST,
    &LORD_TREMERE,
    &NERGAL,
    &THE_CAPUCHIN,
    &JIMMY_DUNN,
    &MALGORZATA,
    &ADANA_DE_SFORZA,
    &ALEXANDRA,
    &FRANCOIS_VILLON_G2,
    &GORATRIX,
    &NEIGHBOR_JOHN,
    &OMAYA,
    &UNMADA,
    &THE_UNNAMED,
    &VICTORIA_ASH,
    &ANSON,
    &LUTZ_VON_HOHENZOLLERN,
    &MARCELLUS,
    &OWAIN_EVANS,
    &RAFAEL_DE_CORAZON,
    &ANNEKE,
    &KEITH_MOODY,
    &BLACKHORSE_TANNER,
    &ANTONIO_D_ERLETTE,
    &TUPDOG,
    &LISETTE_VIZQUEL,
    &WISE_FROG,
    &ARIADNE,
    &JACOB_FERMOR,
    &TABITHA_FISK,
    &TATIANA_ROMANOV,
    &ADONAI,
    &CORNELIUS_OTTAVIO,
    &OZMO,
    &QUIRA,
    &SHEILA_MEZARIN,
    &BABALAWO_ALAFIN,
    &EREBUS,
    &ERLIK,
    &MINA_GROTIUS,
    &NICOMEDES,
    &SOLOMON_BATANEA,
    &ARIKA,
    &LE_DINH_THO,
    &LUCINDE,
    &MARCUS_VITEL,
    &QUEEN_ANNE_G2,
    &THE_BARON,
    &CELESTE_LAMONTAGNE,
    &LUDMIJLA_RAKOCZY,
    &PETRA,
    &RURIK_RAKOCZY,
    &OSRIC_VLADISLAV,
    &PERSEPHONE_TAR_ANIS,
    &DIEGO_GIOVANNI,
    &DON_MICHAEL_ANTONIO_GIOVANNI,
    &THOMASSO_GHIBERTI,
    &DONATELLO_GIOVANNI,
    &ANDRE_LEROUX,
    &BLACK_ANNIS,
    &ENKIDU,
    &NEW_BLOOD,
    &EUGENE,
    &HELENA,
    &IRA_RIVERS,
    &JOAQUIN_MURIETTA,
    &KHALU,
    &ABIKU,
    &CESEWAYO,
    &MASSASSI,
    &TATU_SAWOSA,
    &EDDIE_GAINES,
    &MARTA,
    &MIDGET,
    &PERSIA,
    &ALESSANDRO_GARCIA,
    &LAIKA,
    &XIPE_TOTEC,
    &LUC,
    &THUCIMIA,
    &ASGURESH,
    &ADHIAMBO,
    &TYLER_MCGILL,
    &SAULOT_THE_WANDERER,
    &PAULO_DE_CASTILLE,
    &LEILA_MONROE,
    &MATEUSZ_KAZIMIRSKI,
    &LUCINDE_G7,
    &AIDAN_LYLE,
    &CHARLES_DELMARE,
    &ANTON_DE_CONCEPCION,
    &DUALITY,
    &EMILY_CARSON,
    &FRONDATOR,
    &GEM_GHASTLY,
    &JEREMY_WIX_WYZCHOVSKY,
    &KATELINE_NADASDY,
    &L_EPUISETTE,
    &LUCA_ITALICUS,
    &NIKOLAUS_VERMEULEN_G2,
    &NIKOLAUS_VERMEULEN_G6,
    &SELMA_THE_REPUGNANT,
    &UNA,
    &LADY_VADISLAVA,
    &LORD_LEOPOLD_VALDEMAR,
    &GRIMGROTH,
    &DONAL_OCONNOR_G6,
    &MURAT,
    &BELA,
    &TROIUS,
    &MOLLY_MACDONALD,
    &CAROLINA_VALEZ,
    &RUTOR,
    &VASILY,
    &JOAO_BILE,
    &THOMAS_DE_LUTRIUS,
    &EPIKASTA_RIGATOS,
    &CALEBROS,
    &DR_MORROW,
    &ZANE,
    &MUSTAFA,
    &AIMERY_METHUIN,
    &DR_JULIUS_SUTPHEN,
    &LAZVERINUS,
    &ALEX_CAMILLE,
    &BADR,
    &CARNA,
    &CLAUDIO_SEVERINO,
    &DAN_MURDOCK,
    &DE_SADE,
    &GOLD_PAN_DAN,
    &KYLE_STRATHCONA,
    &MASIKA,
    &QUENTIN,
    &STROHMANN,
    &SELENA,
    &MARTIN_FRANCKEL,
    &MELUSINE_D_ANJOU,
    &MITHRAS_G3,
    &THE_DRACON,
    &VLAD_TEPES,
    &ANDREW_STUART,
    &ORLANDO_ORIUNDUS,
    &KARIF_AL_NUMAIR,
    &GERALD_FITZGERALD,
    &RIGHTEOUS_ENDEAVOR,
    &SUHAILAH,
    &SYNNER_G,
    &PAUL_CORDWOOD,
    &BULSCU,
    &MIMIR,
    &BRUCE_DE_GUY,
    &MALDAVIS,
    &WINTERLICH,
    &NEHEMIAH,
    &BABA_YAGA,
    &APPIUS_CLAUDIUS_CORVUS,
    &ABDELSOBEK,
    &GHEDE,
    &JUNIPER,
    &ONAEDO,
    &SAUL_MEIRA,
    &TEGYRIUS,
    &FEO_RAMOS,
    &SHALMATH,
    &CYBELE,
    &CESAR_HOLFIELD,
    &DONALD_CARGILL,
    &EDWARD_VIGNES,
    &IRIS_BENNETT,
    &KATHERINE_STODDARD,
    &LUBOMIRA_HRADOK,
    &WALKER_GRIMES,
    &SKIDMARK,
    &FRANCISCUS,
    &BOLESLAW_GUTOWSKI,
    &HELENA_ADV,
    &MARIS_STRECK,
    &AISLING_STURBRIDGE,
    &BLYTHE_CANDELERIA,
    &DR_SOLOMON_GREY,
    &GENERAL_PERFIDIO_DIOS,
    &KARSH_ADV,
    &KITE,
    &MARIE_FAUCIGNY,
    &MENELE_ADV,
    &QAWIYYA_EL_GHADUBA,
    &RICHARD_TAUBER,
    &RODOLFO,
    &YAZID_TAMARI_ADV,
    &NEFERTITI_ADV,
    &FIORENZA_SAVONA,
    &OKULOS,
    &LEN_KONOPKA,
    &KISHA_BHIMJI,
    &LUCITA,
    &MARTINO_DELLA_PASSAGLIA,
    &NU_THE_PILLAR,
    &XAVIAR,
    &JESSICA_ADV,
    &DR_OLIVER_GENET,
    &HESHA_RUHADZE_G2,
    &JOE_BOOT_HILL,
    &HANNIBAL_ADV,
    &ANU_DIPTINATPA,
    &ECHO,
    &KESTRELLE_HAYES,
    &CLAUDIO_SEVERINO_BASE,
    &PORPHYRY,
    &VERBRUCH,
    &MITCHELL_THE_HEADHUNTER,
    &REVEREND_ADAMS,
    &YONG_SUN,
    &GENINA,
    &GUILLAUME_GIOVANNI,
    &LAMBACH_ADV,
    &FATIMA_AL_FAQADI,
    &WHITE_LILY,
    &SASCHA_VYKOS,
    &TORI_LONGWOOD,
    &VICTOR_PELLETIER,
    &BALDESAR_ROSSELLINI,
    &ALAN_SOVEREIGN_ADV,
    &BARBARO_LUCCHESE,
    &ANGELO,
    &ANTOINETTE_DUCHAMP,
    &CHANDLER_HUNGERFORD,
    &CHRISTINE_BOSCACCI,
    &EURAYLE_GELASIA_MYLONAS,
    &FERGUS_ALEXANDER,
    &GREENSLEEVES,
    &JULIUS,
    &NAVAR_MCCLAREN,
    &SMUDGE_THE_IGNORED,
    &ANNA_DICTATRIX11_SULJIC,
    &BEATRICE_ORACLE171_TREMBLAY,
    &EARL_SHAKA74_DEAMS,
    &ERICK_SHOPHET125_FRANCO,
    &FRANCOIS_WARDEN_LOEHR,
    &INEZ_NURSE216_VILLAGRANDE,
    &JACK_HANNIBAL137_HARMON,
    &JENNIFER_FLAME61_VIDISANIA,
    &JOHN_COP90_OMALLEY,
    &LEAF_POTTER116_PANKOWSKI,
    &LIZ_TICKET312_THORNTON,
    &LUPE_CABBIE22_DROIN,
    &MAMAN_BOUMBA,
    &MARION_TEACHER193_PERKS,
    &PAUL_SIXOFSWORDS29_MORETON,
    &PEDRO_CORTEZ,
    &PETER_OUTBACK295_ROPHAIL,
    &TRAVIS_TRAVELER72_MILLER,
    &XIAN_DZIDZAT155_QUAN,
    &JENNIE_CASSIE247_ORNE,
    &ISANWAYEN,
    &THE_ARCADIAN,
    &OMME_ENBERBENIGHT,
    &PHERYDIMA,
    &RODERICK_PHILLIPS_MARCH,
    &QUINCY_THE_TRAPPER,
    &BARTHOLOMEW,
    &JULIA_PRIMA,
    &KASSIYM_MALIKHAIR,
    &MARCONIUS,
    &BOSS_CALLIHAN,
    &DALIAH,
    &GENGIS,
    &JAVIER_MONTOYA,
    &JENNA_CROSS,
    &MARGUERITE_FOCCART,
    &PHILIP_VAN_VERMEER_IV,
    &SALVADOR_GARCIA,
    &VICTOR_GERARD,
    &VULTURE,
    &ADRI_THE_SEEKER,
    &ART_MORGAN,
    &ENZO_GIOVANNI_ADV,
    &GLYCON,
    &IAGO_CASTILLE,
    &IMANNA,
    &IVAN_KRENYENKO_ADV,
    &KARMENITA_YORYARI,
    &LUPO_GIOVANNI,
    &MADELEINE_GIOVANNI,
    &REBEKAH,
    &ELIZABETH_DIMITROS,
    &ROSA_HERNANDEZ,
    &DELIZBIETA,
    &LISANDRO_GIOVANNI,
    &AL_ASHRAD,
    &COUNT_JOCALO,
    &BEZ_DUNSIRN,
    &LEGBA,
    &VESTGEIR,
    &ANDY,
    &ASH_HARRISON,
    &CASTIEL,
    &DIRK,
    &JEAN_LISLE,
    &KHURSHID,
    &MARGUERITE_FOCCART_BASE,
    &MICHAELA,
    &NIZZAM_AL_LATIF,
    &ONDINE_BOUDICCA_SINCLAIR,
    &SHEELA_NA_GIG,
    &STEPHEN_BATESON,
    &TOBY,
    &ANGELIQUE,
    &CARMEN,
    &CHALCEDONY,
    &FAIRUZA,
    &HECATE,
    &LIN_JUN,
    &PRESTON_VARRICK,
    &SHAGGYDOG,
    &TARAUTAS,
    &ZUBEIDA,
    &ARIANNE_THE_CONQUEROR,
    &LAECANUS,
    &MAMBO_JEANNE,
    &NURIEL,
    &REVEREND_ADAMS_ADV,
    &SEAN_RYCEK,
    &HAGAR_STONE,
    &JACK_DRAKE,
    &CALVIN_CLEAVER,
    &TOPAZ,
    &MARIE_PIERRE,
    &AISATA_SWANOU,
    &ALAN_SOVEREIGN,
    &ALEJANDRO_AGUIRRE,
    &ALFRED_BENEZRI,
    &ALONZO_GUILLEN,
    &AMELIA_THE_BLOOD_RED_TEARS,
    &ANASTASZ_DI_ZAGREB,
    &ANNABELLE_TRIABELL_G3,
    &ANTONIO_VERADAS,
    &ARRIETTE_SYLLA,
    &BARTH,
    &BATSHEVA_ADV,
    &CASINO_REEDS,
    &CESEWAYO_ADV,
    &COCK_ROBIN,
    &DAVID_MORGAN,
    &EDITH_BLOUNT,
    &EDWARD_NEALLY,
    &ELLISON_HUMBOLDT,
    &ENID_BLOUNT,
    &ERICHTHO,
    &ESAU,
    &FLEURDUMAL,
    &GEMINI,
    &GENGIS_G3,
    &GERARD_RAFIN,
    &GRACIS_NOSTINUS,
    &HORATIO_BALLARD,
    &HROTHULF,
    &ILYANA_RAVIDOVICH,
    &OZZY_HYDE_WHITE,
    &JARA_DRORY,
    &JAROSLAV_PASCEK,
    &JASON_THE_WORLDS_VOICE,
    &JIBADE_EL_BAHRAWI_ADV,
    &JOSHUA_TARNOPOLSKI,
    &JULIO_MARTINEZ,
    &KAMIRI_WA_ITHERERO_ADV,
    &KATARINA_KORNFELD,
    &KHALID,
    &KURT_DENSCH,
    &KYOKO_SHINSEGAWA,
    &LILLE_HAAKE,
    &LUANDA_MAGERE,
    &LUCAS_HALTON,
    &LUCIAN_THE_PERFECT,
    &LUCINA,
    &MADAME_GUIL,
    &MAMADOU_KEITA,
    &MARLENA,
    &MAXWELL,
    &MENELE,
    &NANA_BURUKU,
    &NGOZI_EKWENSU,
    &OLIVER_THRACE,
    &PIETER_VAN_DORN,
    &RACHEL_BRANDYWINE,
    &RUTH_MCGINLEY,
    &SEBASTIEN_GOULET,
    &SIR_RALPH_HAMILTON,
    &SUZANNE_KADIM,
    &TAMMY_WALENSKI,
    &TOBIAS_SMITH,
    &TYLER,
    &UMDAVA,
    &UNDELE,
    &VICTORINE_LAFOURCADE,
    &VIRSTANIA,
    &WILLIAM_BILTMORE,
    &ANTONINO,
    &BRUNHILDE_BASE,
    &KATARINA,
    &LAZARUS_JAMES,
    &LISA_NOBLE,
    &ETIENNE_FAUBERGE,
    &HORROCK,
    &GUILLERMO_ARSUAGA,
    &BECKETT,
    &CRISTOS_MANTIGO,
    &JOHN_PALEOLOGUS,
    &JOSEPH_OGRADY,
    &SUNDOWN,
    &TORVUS_BLOODBEARD,
    &LAZARUS_ADV,
    &FARUQ,
    &JEREMY_MACNEIL_ADV,
    &RYDER,
    &ASSAD_SALHOUM,
    &DANIELLE_DIRON_BASE,
    &RAMONA,
    &RAMONA_ADV,
    &MATTHEW_ROMANS,
    &VELYA_THE_FLAYER,
    &ZAYYAT_THE_SANDSTORM,
    &JUGGLER,
    &ANTARA,
    &CYSCEK,
    &JESSE_MENKS,
    &MARCEL_DE_BREAU,
    &BECKETT_ADV,
    &JAN_PIETERZOON_ADV,
    &AERON,
    &KARSH,
    &JEREMY_TALBOT,
    &MUKHTAR_BEY,
    &SANDRA_WHITE,
    &HECTOR_TRELANE,
    &SARAH_RAINES,
    &LUCITA_ADV,
    &MARCUS_VITEL_ADV,
    &GIANGALEAZZO_THE_TRAITOR,
    &ALFRED_BENEZRI_ADV,
    &THEO_BELL_ADV,
    &GHARSTON_ROLAND,
    &ILIANA,
    &COUNT_GERMAINE,
    &FEROX_THE_ROCK_LORD_ADV,
    &MICHAEL_LUTHER,
    &AMENOPHOBIS,
    &HARRY_REESE,
    &SPIDER,
    &MUHANDIS,
    &BOSS_CALLIHAN_BASE,
    &MALDAVIS_BASE,
    &KAHINA_THE_SORCERESS,
    &CHRISTOPHER_HOUGHTON,
    &HANNA_REDMONDS,
    &JEZEBELLE,
    &SEREN_SUKARDI,
    &TEGYRIUS_ADV,
    &AFIFA_THE_HERALD,
    &ALICIA_BARROWS,
    &HAZIMEL,
    &JACOB_THE_GLITCH,
    &MARTHE_DIZIER,
    &SHAHID,
    &LORD_ASHTON,
    &SMALLPOX_GRIET,
    &SASCHA_VYKOS_ADV,
    &TUSK_ADV,
    &ARDAN_LANE,
    &NEDAL_THE_CARELESS,
    &ADDISON_PAYNE,
    &AISLING_STURBRIDGE_G6,
    &ARIETE,
    &BRUXA_BRANCA,
    &DORINHA,
    &DUROK,
    &EDUARDO,
    &HOPE,
    &KAISER,
    &LUANA_DO_LAGO,
    &MARIA_QUITERIA,
    &MEL,
    &REY,
    &TEREZA_ROSSI,
    &THARMAS,
    &THOMAS_ARTURO,
    &TORQUE,
    &VALERIE_DUVAL,
    &CAIQUE,
    &PADRAIC_CONROY,
    &HELLENE_PANHARD,
    &JULIA_SOWINSKI,
    &GIANNI_DANGELO,
    &KATHERINE_WIESE,
    &O_GRANDE_ARQUITETO,
    &CARTER_VANDERWEYDEN,
    &SAMIRA,
    &O_ENCOURADO,
    &QADIR_AL_ASMAI,
    &SYDNELSON,
    &VRITRA,
    &TUBARAO,
    &KALI,
    &ELIE_SANSARICQ,
    &AL_MUNTATHIR,
    &ALCOAN,
    &ANNAZIR,
    &AZRAEL,
    &BAROQUE,
    &BYZAR,
    &CEDRIC,
    &CHAUNDICE,
    &DARLENE_KILLIAN,
    &DOVEY_EBFWE,
    &EVIL_JENSEN,
    &OBALUAYE,
    &RUSTICUS,
    &TOY,
    &FEDERICO_DI_PADUA,
    &FUSTUK,
    &GROTESQUE,
    &HARLAN_GRAVES,
    &HELEN_FAIRCHILD,
    &HILLANVALE,
    &THE_HORDE,
    &JANET_LANGER,
    &JOSETTE,
    &JOZZ,
    &LA_VIUDA_BLANCA,
    &LANGA,
    &LORD_EPHRAIM_WAINWRIGHT,
    &LYDIA_GRAND_PRAETOR,
    &MATTHEW,
    &MIKAEL_BIRKHOLM,
    &MORDECHAI_BEN_NUN,
    &MORLOCK,
    &MYRNA_GOLDMAN,
    &NAHUM_ENOSH,
    &NITIDAS,
    &NKECHI,
    &ROCIA,
    &SERENNA_THE_WHITE,
    &SILAS,
    &SLAG,
    &SYLVIE_HELGON,
    &TANGINE,
    &TITUS_CAMILLE,
    &TROGLODYTIA,
    &URIEL,
    &VEEJAY_VINOD,
    &VIRGINIE_PRODIGY,
    &XEPER_SULTAN_OF_LEPERS,
    &PORTIA,
    &ALEISTER_CROWLEY,
    &ALEX_WILKINS,
    &ALLANYAN_SERATA,
    &ANKOU_THE,
    &BARON_DIEUDONNE,
    &BERNARD_THE_SCOURGE,
    &BETH_MALCOLM,
    &BETHANY_RAY,
    &BLOODY_MARY,
    &BULSCU_BASE,
    &CARLAK,
    &COUNT_ZAROFF,
    &DON_CARAVELLI,
    &DR_JOHN_DEE,
    &FREDDY_GAGE,
    &GOTSDAM,
    &GRACETIUS,
    &GUSTAV_BREIDENSTEIN,
    &GWYEDD,
    &HERBERT_WESTIN,
    &HIRAM_DEVRIES,
    &JANN_BERGER,
    &JOHAN_WREDE,
    &JOHANNES_CASTELEIN,
    &JOSEPH_DIGIACCOMO,
    &KALILA,
    &KELLER_THIEL,
    &LORD_FIANNA,
    &LYNN_THOMPSON,
    &MACALISTER_MARSHALL,
    &MICTLANTECUHTLI,
    &MIGUEL_CORDOVERA,
    &MONTECALME,
    &PEDRAG_HASEK,
    &PHILIPPE_DE_MARSEILLES,
    &RATHMERE,
    &REINER_STOSCHKA,
    &RUXANDRA,
    &SANTALEOUS,
    &SERGEI_VOSHKOV,
    &SHEVA_CARR,
    &SHILOH_MARIE,
    &TALBOT,
    &THEMISTOCLES,
    &TOMAINE,
    &TRYPHOSA,
    &VIDAL_JARBEAUX,
    &VIKTOR,
    &WILLIAM_THORBECKE,
    &ZELIOS,
    &ARNULF_JORMUNGANDRSSON,
    &BAKR,
    &CHAVI_ORACZKO,
    &DMITRI_BORODIN,
    &DURGA_SYN,
    &FRANCIS_MILLINER,
    &GANESH,
    &GWEN_BRAND,
    &HAFSA_THE_WATCHER,
    &HALIM_BEY,
    &IZHIM_ABD_AZRAEL,
    &JAMAL,
    &JAYAKUMAR,
    &JOHANN_MATHESON,
    &KABEDE_MARU,
    &KIRADIN,
    &LADY_CONSTANCIA,
    // ---- Round 30, continued
    &LIZETTE,
    &LORENZO_DETUONO,
    &LUNA_GIOVANNI,
    &MARCIA_FELICIA_LICINIA,
    &MARGARET_MILLINER,
    &MONTY_COVEN,
    &NAKHTHORHEB,
    &OGWON,
    &PAOLO_SARDENZO,
    &PAPA_LEGBA,
    &PENTWERET,
    &PHAEDYME,
    &PORPHYRION,
    &SAJID_AL_MISBAH,
    &SETERPENRE,
    &SHEMTI,
    &SUNDERVERE,
    &VASILIY_VASILEVICH,
    &VASSILY_TALTOS,
    // ---- Round 31: Third Edition vampires, Morrow the Sage onward
    &MORROW_THE_SAGE,
    &MOWGLI,
    &MUGUR_SABAU,
    &NICKOLAI_THE_SURVIVOR,
    &NOSTOKET,
    &RADU_BISTRI,
    &RAIN,
    &RAPHAEL_CATARARI,
    &REDBONE_MCCRAY,
    &RICO_LOCO,
    &RYSZARD,
    &SCHUYLER,
    &SERVIUS_MARIUS_PUSTULA,
    &SHA_ENNU,
    &TEARS_THE_DARK_PIERROT,
    &TERRIFISTO,
    &URRACA,
    &UTA_KOVACS,
    &YSADOR_THE_FOUL,
    &ARMIN_BRENNER,
    &BELA_KARDOZA,
    &CAROLINE_BISHOPS,
    &CONRAD_ADOULA,
    &COUNT_VLADIMIR_RUSTOVITCH,
    &DARVAG,
    &DESALLE,
    &DOMINIQUE_SANTO_PAULO,
    &DR_JULIUS_SUTPHEN_ADV,
    &DRUSILLA_EUPHEMIA,
    &ERIC_KRESSIDA,
    &FABRIZIA_CONTRERAZ,
    &FATHER_JUAN_CARLOS,
    &GRAVITNIR,
    &HAROLD_ZETTLER,
    &HEKTOR,
    // ---- Round 31: Third Edition vampires, Hukros onward
    &HUKROS,
    &HUMO,
    &ICARUS_THE_MANCHURIAN,
    &ISOUDA_DE_BLAISE,
    &JACQUES_MOLAY,
    &JAGGEDY_ANDY,
    &JANE_SIMS,
    &JOSEPH_CAMBRIDGE,
    &KAI_SIMMONS,
    &KONRAD_FLEISCHER,
    &LADY_ZARA_SLATIKOV,
    &LASZLO_MIRAC,
    &LEO_WASHINGTON,
    &LERNEAN,
    &LORD_AARON_WESLEY_WILKSHIRE,
    &LUCUBRATIO,
    &LUKE_FELLOWS,
    &MARGARITE,
    &MARY_JOHNSON,
    &MELINDA_GALBRAITH_ADV,
    // ---- Round 32: Legacies of Blood vampires, Iniko to Olugbenga
    &INIKO,
    &JACK_DAWSON_ADV,
    &JIBADE_EL_BAHRAWI,
    &JUBAL,
    &KAMIRI_WA_ITHERERO,
    &THE_KIKIYAON,
    &MARIA_STONE_ADV,
    &MASKINI,
    &MATATA,
    &MR_NOIR,
    &MURICIA,
    &NANGILA_WERE,
    &NKULE_GALADIMA,
    &OLUGBENGA,
    // ---- Round 32: Legacies of Blood vampires, Otieno onward
    &OTIENO,
    &PHAGIAN,
    &PREJUDICE,
    &ROSEMARIE,
    &SAYSHILA,
    &SENNADUREK,
    &SHASA_ABU_BADR,
    &UCHENNA,
    &UGADJA,
    &WAMUKOTA,
    &YAVU_MATEBO,
    &YSEULT,
    &ZHARA,
    &ZHENGA,
    &ZYGODAT,
    &AGRU_KABERA,
    &AIMEE_LAROUX,
    &AIYANA_THE_WOLFCATCHER,
    &AL_MUNTAQUIM,
    &AMAVI,
    &ANTOINETTE_DUBOIS,
    &AREN_PRIEST_OF_ESHU,
    &AYO_IGOLI,
    &BATSHEVA,
    &BUPE_KUILA,
    &DELA_EDEN,
    &DEMDEMEH,
    &EZE_THE_DEMON_PRINCE,
    &FALHU_SHIBABA,
    &GANHURU,
    &GENTHA_SHALE,
    &GUALTIERO_GHIBERTI,
    &IBN_KHALDUN,
    &ADRIANNE,
    &ALEXIS_SOROKIN,
    &ALLONZO_MONTOYA,
    &AMARAVATI,
    &AMBROGINO_GIOVANNI_ADV,
    &ANDREAS_THE_BARD_OF_CRETE,
    &ANGUS_THE_UNRULED,
    &ANKH_SEN_SUTEKH,
    &ASTRID_THOMAS,
    &AZANEAL,
    &BASILIA,
    &BASIR,
    &BENEDICT_GIOVANNI,
    &BIANCA,
    &PHILLIPE_RIGAUD,
    &BLACK_CAT,
    &CAGLIOSTRO,
    &CALLIRUS,
    &CARMINE_GIOVANNI,
    &CASSANDRA_MAGUS_PRIME,
    &CRUSHER,
    &DEMOCRITUS,
    &ROXANNE,
    &SABINE_LAFITTE,
    &SEBASTIAN_MARLEY,
    &SONJA_BLUE,
    &SYLVESTER_SIMMS,
    &TATIANA_STEPANOVA,
    &DON_CRUEZ,
    &DOYLE_FINCHER,
    &DR_JEST,
    &DYLAN_ADV,
    &EBANEZER_ROUSH,
    &ELIHU,
    &ELIOTT_SINCLAIR,
    &ETHAN_LOCKE,
    &GILLIAN_KRADER,
    &GRENDEL,
    &GUNTHER,
    &HASINA_KESI,
    &HEATHER_FLORENT,
    &HELENA_CASIMIR,
    &IGO_THE_HUNGRY,
    &JANEY_PICKMAN,
    &JANNI,
    &JAYNE_JONESTOWN,
    &JAZZ_WENTWORTH,
    &JUSTINE,
    &KEMINTIRI_ADV,
    &LAZARUS,
    &LENA_ROWE,
    &TEREZA_ROSTAS,
    &LEON,
    &LORRIE_DUNSIRN,
    &LOUHI,
    &LUCCIA_PACIOLA,
    &LUCIAN,
    &LUCRETIA_CESS_QUEEN,
    &LYDIA_VAN_CUELEN,
    &MAGDELENA_SCHAEFER,
    &MARIEL_LADY_THUNDER,
    &MARTY_LECHTANSI,
    &MASIKA_BASE,
    &MATA_HARI,
    &MAUREEN_DARK_PRIESTESS,
    &MELISSA_BARTON,
    &MERRILL_MOLITOR,
    &MICHAEL_DICARLO,
    &MIRANDA_SANOVA,
    &MITRU_THE_HUNTER,
    &NATASHA_VOLFCHEK,
    &NEFERU,
    &NIK,
    &PARIAH,
    &PATRIZIA_GIOVANNI,
    &PAUL_FORREST,
    &PETANIQUA,
    &PETANIQUA_ADV,
    &PETRU_SIPOS,
    &QUINTON_MCDONNELL,
    &RABBAT,
    &RAFAELE_GIOVANNI,
    &RAKE,
    &RANSAM,
    &REX,
    &TIBERIUS,
    &TURA_VAUGHN,
    &TUSK,
    &ULUGH_BEG,
    &URIAH_WINTER,
    &VALERIUS_MAIOR,
    &VALERIUS_MAIOR_ADV,
    &VARDAR_VARDARIAN,
    &WYNN,
    &ZACK_NORTH,
    &COUNT_GERMAINE_ADV,
    &DANCIN_DANA,
    &TARIQ_THE_SILENT_ADV,
    // Round 34: Black Hand and Camarilla Edition, Goratrix to Ignazio
    &GORATRIX_ADV,
    &GRETA_KIRCHER,
    &GWENDOLYN,
    &HANNIBAL,
    &HARROD,
    &HENRI_LAVENANT,
    &HENRY_TAYLOR,
    &IAN_FORESTAL,
    &IGNAZIO_GIOVANNI,
    // Round 34: Black Hand and Camarilla Edition, the others (Akram onward)
    &AKRAM,
    &AMADEO,
    &ANATOLE,
    &ARISTOTLE_DE_LAURENT,
    &BINDUSARA,
    &BRYAN_VAN_DUESEN,
    &CAILEAN,
    &CALEBOS,
    &CHRISTANIUS_LIONEL,
    &CONSTANZA_VINTI,
    &DAMASKENOS,
    &DOCTOR_STRECK,
    &DOMINIQUE_ADV,
    &DONATIEN,
    &DONAL_OCONNOR_G2,
    &ELISABETTA_ROMANO,
    &ETRIUS,
    &MAKARIOS,
    &MARINO_REYMUNDO_VASQUEZ,
    &MATEUSZ_GRYZBOWSKY,
    &MATTEUS_FLESH_SCULPTOR,
    &MIGUEL_SANTO_DOMINGO,
    &MILLER_DELMARDIGAN,
    &MUAZIZ,
    &NAHIR,
    &NAKOVA,
    &OLGA_TRIMINOV,
    &RADEYAH,
    &RANJAN_RISHI,
    &REBEKKA,
    &REVEREND_BLACKWOOD,
    &ROSA_MARTINEZ,
    &SELA_ADV,
    &SIGRID_BEKKER,
    &SOLDAT,
    &SPIRIDONAS,
    &SZECHENYI_JOLAN,
    &SEBASTIEN_GOULET_ADV,
    &TERESITA,
    &TERRELL_HARDING,
    &VASILIS,
    &VICTORIA,
    &VIRGIL,
    &VOLKER,
    &WATENDA,
    &WILHELM_WALDBURG,
    &YAZID_TAMARI,
    &YITZAK,
    &YONG_SUN_ADV,
    &IMOGEN,
    &JALAN_AAJAV,
    &JAN_PIETERZOON,
    &JAVIER_MONTOYA_BASE,
    &KAZIMIR_SAVOSTIN,
    &KENDRICK,
    &KLAUS_VAN_DER_VEKEN,
    // Round 35: Bloodlines and Final Nights, Blanche Hill to Hadrian Garrick
    &EZMERELDA,
    &FEROX_THE_ROCK_LORD,
    &FIDAI,
    &FIDUS,
    &GABRIN,
    &GASPARE_GIOVANNI,
    &GAEL_PILET,
    &GILLESPI_GIOVANNI,
    &GISELA_HARDEN,
    &GUSTAV_MALLENHOUS,
    &HAAKON_MORTENSEN,
    &HADRIAN_GARRICK,
    &BLANCHE_HILL,
    &CARLOTTA_GIOVANNI,
    &CHAS_GIOVANNI_TELLO,
    &CYNTHIA_INGOLD,
    &CELESTE_THE_VOICE_OF_A_SECRET,
    &DANNY_LARKSHILL,
    &DARIUS_STYX,
    &DEDEFRA,
    &DELILAH_MONROE,
    &EGOTHHA,
    &ENZO_GIOVANNI,
    &ERINYI,
    // Round 35: Bloodlines and Final Nights, Kemintiri to Melek
    &KEMINTIRI,
    &KEPHAMOS,
    &KHAYTALL,
    &KOSTANTIN,
    &KRASSIMIR,
    &LITHRAC,
    &LUMA,
    &MARIANNA,
    &MARY_THE_BLACK,
    &MATTHIAS,
    &MELEK,
    // Round 35: Bloodlines and Final Nights, Aabbt Kindred onward
    &AABBT_KINDRED,
    &AGAITAS,
    &AISHA,
    &AL_ASHRAD_BASE,
    &AMBROGINO_GIOVANNI,
    &AMISA,
    &ANDREA_GIOVANNI,
    &ANGELA_PRESTON,
    &ANISA_MARIANNA_LOPEZ,
    &ANKLA_HOTEP,
    &AUGUSTUS_GIOVANNI,
    &AZIZ_DAMMAR_OF_ISTANBUL,
    &BAJAZET_AL_NASIR,
    &HIGH_PRIEST_ANGRA_MAINYU,
    &HOWLER,
    &HUITZILOPOCHTLI,
    &HUSAMETTIN,
    &INTISAR,
    &IVAN_KRENYENKO,
    &JACK_DAWSON,
    &JALAL_SAYAD,
    &JOAQUINA_AMAYA,
    &JORGE_DE_LA_MUERTE,
    &JULIAN_SANDERS,
    &KALINDA_G2,
    &KANIMANA_BELGHAZI,
    &SYNESIOS,
    &TARIQ_THE_SILENT,
    &TEGYRIUS_G2,
    &THERON,
    &THETMES,
    &THOMAS_STEED,
    &UBLO_SATHA,
    &UNRE,
    &UR_SHULGI,
    &VACLAV_PETALENGRO,
    &WOLF_VALENTINE,
    &YUSUF,
    &ZAHIR,
    &MELISANDE,
    &MIRIAM_BENYONA,
    &MUSE,
    &NATALIA,
    &NEFERTITI,
    &NEHSI,
    &NETTIE_HALE,
    &PARMENIDES,
    &PARNASSUS,
    &POCHTLI,
    &PUGFAR,
    &QADIR_UL_GHANI,
    &QUFUR_AM_HERU,
    &RAFUL_AL_ZARQA,
    &REG_DRISCOLL,
    &REGINA_GIOVANNI,
    &SAMAT_RAMAL_RA,
    &SAQQAF,
    &SARGON,
    &SARRASINE,
    &SAXUM,
    &THE_SIAMESE,
    &SILVIA_GIOVANNI,
    &SPIDER_KILLER,
    &STEFANO_GIOVANNI,
    &SUTEKH,
    // Round 36: the 1994–2000 sets' Sabbat vampires
    &AMELIA,
    &ANGELA_DECKER,
    &ANTON,
    &AURORA_VAN_BRANDE,
    &BASIL,
    &BLAISE,
    &BRONWEN,
    &CICATRIZ,
    &CORINE_MARCON,
    &DOMINIQUE,
    &DRAGOS,
    &DYLAN,
    &ELLEN_FENCE,
    &HUANG_BLOOD_CULTIST,
    &HUGO,
    &IDALIA,
    &JACKO,
    &LAMBACH,
    &LITTLE_TAILOR_OF_PRAGUE,
    &LUTHER,
    &MARCH_HALCYON,
    &MESHENKA,
    &MURIEL_FOUCADE,
    &PETER_BLAINE,
    &RIGBY,
    &SALINGER,
    &SAMANTHA,
    &SARAH_BRANDO,
    &SELA,
    &STRAVINSKY,
    &TALLEY,
    &VASANTASENA,
    &VINCENT_DAY,
    &VIOLET_TREMAIN,
];

/// "Anarch Baron of Miami: During your influence phase, Gilbert can burn 1
/// blood to reveal and remove the top card of your crypt from the game. If
/// it is a Malkavian, a non-titled vampire you control becomes Anarch."
/// (Group 6, a legacy addition for tournament decks.) Once per influence
/// phase (rules-qa 6.6); from torpor too (LSJ 20011022). The vampire made
/// Anarch is picked as it resolves: any non-titled one, in torpor
/// included, himself excluded by his title. G1 ("Camarilla Prince of
/// Miami.") prints no text.
pub static GILBERT_DUANE: VampireDef = VampireDef {
    name: "Gilbert Duane",
    group: Some(6),
    abilities: &[mode_of(
        &[Window::InfluencePhaseOwn],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::RemoveCryptTopAnarch("Malkavian"),
        ],
    )],
    ..VAMP
};

// ---- Reign of Stanislava (25th Anniversary) -------------------------------

/// "Sabbat Archbishop of Berlin: Any vampire casting votes or ballots
/// against a referendum called by Hartmut burns 1 blood once results are
/// tallied. You can burn the Edge during your discard phase to gain 1
/// pool." The burn is no cost: a vampire without blood votes against and
/// burns nothing; Hartmut too if he votes against his own; Methuselah
/// ballots cost nothing (rules-qa 49.2). The Edge burn is his controller's,
/// once per discard phase (rules-qa 6.6), from torpor too (advanced rules:
/// printed abilities stay usable in torpor).
pub static HARTMUT_STOVER: VampireDef = VampireDef {
    name: "Hartmut Stover",
    printed: &[own(Stat::AgainstCastersBurnBlood, 1, &[])],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge],
        &[Effect::BurnEdge, Effect::GainPool(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Geneva: If Ingrid is ready at the start of your
/// influence phase, you get +2 transfers." Read as the phase begins:
/// influenced out during it, she gives none that phase (RTR 20180303).
pub static INGRID_ROSSLER: VampireDef = VampireDef {
    name: "Ingrid Rossler",
    printed: &[own(Stat::Transfers, 2, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla Prince of Milwaukee: Mark gets an additional +1 strength in
/// combat with a werewolf. +1 strength." A werewolf: an ally of the subtype
/// (Double Deuce).
pub static MARK_DECKER: VampireDef = VampireDef {
    name: "Mark Decker",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::Strength, 1, &[R::OpponentSubtype(Label::Werewolf)]),
    ],
    ..VAMP
};

/// "Camarilla Gangrel Inner Circle: Retainers employed by minions opposing
/// Stanislava in combat lose their abilities. Allies cannot block her. +2
/// bleed." The retainers lose their card text for that combat; they stay
/// retainers whose life takes damage (rules-qa 49.3).
pub static STANISLAVA: VampireDef = VampireDef {
    name: "Stanislava",
    printed: &[
        own(Stat::Bleed, 2, &[]),
        own(Stat::AlliesCannotBlock, 1, &[]),
        own(Stat::OpposingRetainersLoseText, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Gangrel Justicar: You can unlock Xaviar after a referendum
/// called by him passes." (Sybren van Oosten's text.) The advanced card:
/// it contests the base Xaviar as the same vampire; merged, both cards'
/// text (`XAVIAR_MERGED`).
pub static XAVIAR_ADV: VampireDef = VampireDef {
    name: "Xaviar",
    adv: true,
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ReferendumPassed,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

// ---- The Endless Dance (30th Anniversary) ---------------------------------

/// "Camarilla Toreador Justicar: During a referendum she calls, Diana can
/// burn 1 blood to cancel a reaction card as it is played (cost is still
/// paid). +1 bleed." The cancel follows the cancel rules: in the as-played
/// window, nothing but wakes (LSJ 20061207); the card is still played (ANK
/// 20190104), replaced normally (LSJ 20080630); a limited effect canceled
/// leaves the limit untouched (LSJ 20030224). Any reaction, in the
/// referendum of her political action (rules-qa 51.8).
pub static DIANA_IADANZA: VampireDef = VampireDef {
    name: "Diana Iadanza",
    printed: &[own(Stat::Bleed, 1, &[])],
    // "During a referendum she calls": once in it (15.2).
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::PlayedCardType(CardType::Reaction),
                R::ActorCalledReferendum,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::CancelPlayed { refund: false },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Paris: If François is ready during your unlock
/// phase, he can burn 2 blood to lock a younger vampire. +1 bleed." Once
/// each unlock phase (rules-qa 6.6).
pub static FRANCOIS_VILLON: VampireDef = VampireDef {
    name: "François Villon",
    group: Some(6),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady, R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Bogota: Methuselahs casting (including controlling
/// a minion casting) votes or ballots against a referendum called by Marcos
/// burn 1 pool once results are tallied." Once each Methuselah, however
/// many of their sources voted against; at the tally, all at once (rules-qa
/// 51.1).
pub static MARCOS_BELEGRAD: VampireDef = VampireDef {
    name: "Marcos Belegrad",
    printed: &[own(Stat::AgainstMethuselahsBurnPool, 1, &[])],
    ..VAMP
};

/// "Camarilla Prince of Gary: During the polling step of any referendum,
/// Modius can discard a master card to get +1 vote." Once a referendum; in
/// torpor too (LSJ 20011022), though a vampire in torpor casts no vote.
pub static MODIUS: VampireDef = VampireDef {
    name: "Modius",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you can move 1 blood from a prince
/// you control to Silvian." Once each unlock phase; in torpor too (LSJ
/// 20011022).
pub static SILVIAN_POPESCU: VampireDef = VampireDef {
    name: "Silvian Popescu",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetTitleIn(&[TitleClass::Prince]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your unlock phase, an archbishop you control can move 1
/// blood from themselves to Tabitha." As Silvian Popescu's: once each
/// unlock phase, in torpor too (no "if ready"); an archbishop only while
/// Sabbat (the title's rule). An owner-added legacy card.
pub static TABITHA_FISK: VampireDef = VampireDef {
    name: "Tabitha Fisk",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetTitleIn(&[TitleClass::Archbishop]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Houston: +1 bleed." Delilah Easton and Isabel de
/// Leon ("Camarilla.") print no text. Owner-added legacy cards.
pub static TATIANA_ROMANOV: VampireDef = VampireDef {
    name: "Tatiana Romanov",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

// ---- Sabbat V5: Path of Power and the Inner Voice ---------------------------

/// "Sabbat cardinal: Aaradhya can unlock after performing a successful
/// political action (even if the referendum failed). +1 bleed." (LSJ
/// 20011022: usable in torpor, though she acts ready.)
pub static AARADHYA: VampireDef = VampireDef {
    name: "Aaradhya, The Callous Tyrant",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ActionSuccessful,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Pittsburgh: While you control a ready cardinal,
/// Damian gets +1 bleed."
pub static DAMIAN: VampireDef = VampireDef {
    name: "Damian",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::ControlsReadyTitledOther(&[TitleClass::Cardinal])],
    )],
    ..VAMP
};

/// "Sabbat priscus: While your predator controls more ready minions than
/// you, you get +1 hand size." In torpor too (LSJ 20011022).
pub static KHIN_AYE: VampireDef = VampireDef {
    name: "Khin Aye",
    printed: &[own(Stat::HandSize, 1, &[R::PredatorMoreReadyMinions])],
    ..VAMP
};

/// "Sabbat Archbishop of Geneva: Allies and vampires with capacity 3 or
/// less cannot block Rexton." In torpor too (LSJ 20011022).
pub static REXTON: VampireDef = VampireDef {
    name: "Rexton \"Savage\" Abernathy",
    printed: &[
        own(Stat::AlliesCannotBlock, 1, &[]),
        own(Stat::SmallVampiresCannotBlock, 3, &[]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Budapest: While your prey has 10 or fewer pool,
/// Üresség gets +1 vote and +1 bleed."
pub static URESSEG: VampireDef = VampireDef {
    name: "Üresség",
    printed: &[
        own(Stat::Votes, 1, &[R::PreyPoolAtMost(10)]),
        own(Stat::Bleed, 1, &[R::PreyPoolAtMost(10)]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Ostrava: Once each turn, after resolution of an
/// action performed by Věnceslava during which your prey burned 1 or more
/// pool, you can gain 1 pool." Not if the referendum's effects ousted her
/// controller (ANK 20220808): the action is over. "Burned": any pool the
/// prey lost, costs paid included (rules-qa 52.4).
pub static VENCESLAVA: VampireDef = VampireDef {
    name: "Věnceslava, The Implacable",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::PreyBurnedPool],
            &[Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

// ---- Sabbat V5: Path of Cathari --------------------------------------------
//
// Coco Thorn, Cyan Sin, Glissando and Ximena print no text ("Sabbat.").

/// "Sabbat cardinal: If Aelswith is blocked, the blocking minion's
/// controller burns 1 pool before block resolution." Applied first of the
/// "if blocked" effects (ANK 20220116); in torpor too (LSJ 20011022).
pub static AELSWITH: VampireDef = VampireDef {
    name: "Aelswith, The Irresistible",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Gdansk: Agnieszka can burn 1 blood to strike:
/// combat ends. +1 bleed."
pub static AGNIESZKA: VampireDef = VampireDef {
    name: "Agnieszka, Tempter of Legions",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
        ],
    )],
    ..VAMP
};

/// "Sabbat: While you have 5 or fewer pool, Devorah gets +1 stealth." In
/// torpor too (LSJ 20011022): her leave-torpor action.
pub static DEVORAH: VampireDef = VampireDef {
    name: "Devorah",
    printed: &[own(Stat::Stealth, 1, &[R::PoolAtMost(5)])],
    ..VAMP
};

/// "Sabbat: After Fotini successfully bleeds (for 1 or more), you get +1
/// hand size until your next discard phase." Until it begins (rules-qa
/// 53.4).
pub static FOTINI_KATSIKARIS: VampireDef = VampireDef {
    name: "Fotini Katsikaris",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HandSizeUntilDiscard(1)],
    }],
    ..VAMP
};

/// "Sabbat: After Gostoso successfully bleeds your prey (for 1 or more),
/// he can gain 1 blood." Once, after that bleed (owner, 2026-10-09).
pub static GOSTOSO: VampireDef = VampireDef {
    name: "Gostoso",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::BleedAgainstPrey, R::BleedSuccessful],
            &[Effect::AddHostBlood(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Mannheim: Minions must burn 1 blood or life to
/// attempt to block Jürgen." In torpor too (LSJ 20011022).
pub static JURGEN: VampireDef = VampireDef {
    name: "Jürgen, The Libertine",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat: Osvaldo gets +1 bleed against a Methuselah controlling a
/// Toreador or Ventrue." In torpor too: controlled (rules-qa 53.8).
pub static OSVALDO_KUHNEMANN: VampireDef = VampireDef {
    name: "Osvaldo Kühnemann",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsClan(&["Toreador", "Ventrue"])],
    )],
    ..VAMP
};

/// "Sabbat bishop: Verrix gets +1 stealth during bleed actions."
pub static VERRIX: VampireDef = VampireDef {
    name: "Verrix, Naughty Boy",
    printed: &[own(Stat::Stealth, 1, &[R::IsBleed])],
    ..VAMP
};

// ---- Sabbat V5: Path of Caine ----------------------------------------------
//
// Berenguela, Grażyna, Hekla, Lawbringer, Loyiso, Przemysław and Surapong
// print no text ("Sabbat.", "Sabbat bishop.").

/// "Sabbat bishop: Strike cards cost opposing younger vampires +1 blood." A
/// strike granted later is paid too (LSJ 20090529); paid as declared (LSJ
/// 20090703).
pub static ALGIRDAS: VampireDef = VampireDef {
    name: "Algirdas, The Solar Prophet",
    printed: &[Printed {
        stat: Stat::StrikeCardToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorVampire, R::OpponentOlder],
    }],
    ..VAMP
};

/// "Sabbat bishop: +1 strength."
pub static ANOUSHA: VampireDef = VampireDef {
    name: "Anousha, The Maniac",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat bishop: Once each round of combat, Crossbreaker can burn 1 blood
/// to make the damage from his hand strikes aggravated that round."
pub static CROSSBREAKER: VampireDef = VampireDef {
    name: "Crossbreaker",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat bishop: Kalyani gets -1 stealth when hunting. +1 strength."
pub static KALYANI: VampireDef = VampireDef {
    name: "Kalyani, Agent of Doom",
    printed: &[
        own(Stat::Stealth, -1, &[R::IsHunt]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Serhat gets 1 optional press each combat."
pub static SERHAT_GUNDE: VampireDef = VampireDef {
    name: "Serhat Gunde, Combat Junkie",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

// ---- Sabbat V5: Path of Death and the Soul ---------------------------------
//
// Aitana, El Monseñor, Nadezhda, Yurena and Zbigniew print no text
// ("Sabbat.").

/// "Sabbat: During an action, Abderrahim can burn 1 blood to give an ally or
/// younger vampire you control +1 stealth. +1 strength." In torpor too (LSJ
/// 20011022); when stealth is needed.
pub static ABDERRAHIM: VampireDef = VampireDef {
    name: "Abderrahim, Death's Hand",
    // "During an action": once in it (6.6).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::OwnActingAllyOrYounger,
                R::StealthNeeded,
            ],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        )
    }],
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat: While you have the Edge, Anxo gets +1 strength."
pub static ANXO_VILELA: VampireDef = VampireDef {
    name: "Anxo Vilela",
    printed: &[own(Stat::Strength, 1, &[R::HasEdge])],
    ..VAMP
};

/// "Sabbat cardinal: While Ashur-uballit is ready, zombies (allies and
/// retainers) you recruit or employ get +1 starting life. +1 bleed." Read
/// as the zombie enters play.
pub static ASHUR_UBALLIT: VampireDef = VampireDef {
    name: "Ashur-uballit, Son of the Abyss",
    printed: &[
        own(Stat::ZombieStartingLife, 1, &[R::ThisVampireReady]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Eulogio can look at and reorder the top 5 cards of your
/// library, and unlock as a +1 stealth action that costs 1 blood." Both at
/// resolution, the blood too: not paid if blocked (rules-qa 55.3).
pub static EULOGIO: VampireDef = VampireDef {
    name: "Eulogio Sánchez de los Reyes",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::ReorderTop { n: 5, unlock: true },
        ],
    )],
    ..VAMP
};

/// "Sabbat: Frau Schädel gets +1 stealth during recruit and employ
/// actions."
pub static FRAU_SCHADEL: VampireDef = VampireDef {
    name: "Frau Schädel",
    printed: &[own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy])],
    ..VAMP
};

/// "Sabbat: Once each combat involving another minion you control, if Huldu
/// is ready, she can burn 1 blood to prevent 1 damage to that minion. +1
/// bleed."
pub static HULDU: VampireDef = VampireDef {
    name: "Huldu, The Desecrator",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::ForOwnCombatant,
        &[
            R::HostReady,
            R::HostOutOfCombat,
            R::HostBloodAtLeast(1),
            R::DamagePending,
        ],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Prevent(1)],
    )],
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: During your turn, Sakura can burn 1 blood to unlock after
/// performing a successful action requiring the Path of Death and the
/// Soul." An action card (or a card's granted action) with the path icon.
pub static SAKURA: VampireDef = VampireDef {
    name: "Sakura, The Merciless",
    // "During your turn": once in it (the "during" template, 6.6).
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OwnTurn,
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresPath("Death and the Soul"),
                R::HostBloodAtLeast(1),
                R::HostLocked,
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

// ---- TWDA unlocks: staples and steps 1-3 -----------------------------------

/// "Anarch: As the convert enters play, you can remove him from the game to
/// make a non-titled vampire you control Anarch and either gain 1 pool or
/// draw 1 card from your crypt." Engine-side, as he is moved out of the
/// uncontrolled region (`Interrupt::AnarchConvert`): before any contest,
/// beside a copy in play too (LSJ 20080526, RTR 20180303); an Anarch
/// already may be made so (PIB 20121031).
pub static ANARCH_CONVERT: VampireDef = VampireDef {
    name: "Anarch Convert",
    ..VAMP
};

/// "Camarilla Nosferatu Justicar: Alonso inflicts 1 unpreventable damage on
/// each anarch controlled by the target of the bleed after bleeding
/// successfully. +1 bleed." Each Anarch vampire of the bled Methuselah, in
/// torpor too.
pub static ALONSO_PETRODON: VampireDef = VampireDef {
    name: "Alonso Petrodon",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DamageBledAnarchs(1)],
    }],
    ..VAMP
};

/// "Camarilla primogen: If Maila is ready during your turn, you can discard
/// a political action card to give a minion you control +1 stealth for the
/// current action." Once each of your turns (ANK 20230122); when stealth is
/// needed (rules-qa 3.2).
pub static MAILA: VampireDef = VampireDef {
    name: "Maila",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::HostReady, R::OwnTurn, R::OwnActing, R::StealthNeeded],
            &[Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Anarch: Once each combat, Gabriel can discard a card requiring an Anarch
/// to get +1 strength that combat. -1 stealth."
pub static GABRIEL_TREMBLAY: VampireDef = VampireDef {
    name: "Gabriel Tremblay",
    printed: &[own(Stat::Stealth, -1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::HasLabel(Label::RequiresAnarch),
        }),
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatUntimed],
            Actor::Host,
            &[],
            &[Effect::StrengthThisCombat(1)],
        )
    }],
    ..VAMP
};

// ---- TWDA unlocks: steps 4-9 -----------------------------------------------
//
// Benedito, a Lanterna, Jacques Rouge and Tara print no text but their
// title.

/// "Sabbat. Black Hand. Seraph: Elimelech strikes with first strike. +1
/// bleed. +1 strength." Black Hand and Seraph are generated traits (Tattoo
/// Signal, Corporal Reservoir read them).
pub static ELIMELECH: VampireDef = VampireDef {
    name: "Elimelech the Twice-Damned",
    printed: &[
        own(Stat::FirstStrike, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Reginald gets +1 strength in combat with a Tremere
/// or Tremere antitribu. He cannot block vampires of those clans or take
/// actions to enter combat with them." Read on the opposing minion's clan,
/// live; his rushes are action cards (he prints none).
pub static REGINALD_MOORE: VampireDef = VampireDef {
    name: "Reginald Moore",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Tremere")]),
        own(Stat::Strength, 1, &[R::OpponentClan("Tremere antitribu")]),
        own(Stat::NoBlockOrRush, 1, &[R::OpponentClan("Tremere")]),
        own(
            Stat::NoBlockOrRush,
            1,
            &[R::OpponentClan("Tremere antitribu")],
        ),
    ],
    ..VAMP
};

/// "Independent: Valkyrie cannot perform directed actions unless Brunhilde
/// is ready. Non-unique. +1 strength." Any Brunhilde in play, any
/// Methuselah's.
pub static VALKYRIE: VampireDef = VampireDef {
    name: "Valkyrie",
    printed: &[
        own(Stat::NoDirectedActions, 1, &[R::NoReadyNamed("Brunhilde")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Anarch: During your turn, you can burn the Edge to add 1 blood to an
/// Anarch you control." Once during the controller's turn (rules-qa 58.7,
/// the "during" template 6.6); any Anarch of
/// theirs, in torpor too, capped at capacity.
pub static THE_MEDIC: VampireDef = VampireDef {
    name: "Medic, The",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::Controlled, R::TargetVampire, R::TargetAnarch],
        }),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HasEdge],
            &[Effect::BurnEdge, Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Anarch Baron of Stockholm: The action to become Anarch costs vampires
/// you control 0 blood. [MERGED] Brunhilde can enter combat with a
/// non-Anarch vampire as a Ⓓ action." Merged: `BRUNHILDE_MERGED`.
pub static BRUNHILDE: VampireDef = VampireDef {
    name: "Brunhilde",
    adv: true,
    printed: &[Printed {
        stat: Stat::BecomeAnarchFree,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "Independent. 1 vote (titled): During the polling step of any
/// referendum, Arishat can burn 1 blood to force a vampire to abstain.
/// Infernal." Once a referendum, while locked or in torpor too (ANK
/// 20220705, LSJ 20011022); her own, prisci's and cast votes and ballots
/// included — those already cast are canceled (LSJ 19971001, LSJ
/// 20100311). Her title survives a sect change (LSJ 20010714); infernal is
/// the crypt card's trait.
pub static ARISHAT: VampireDef = VampireDef {
    name: "Arishat",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::NotAbstaining]),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Abstain {
                    lock: false,
                    burn: 0,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Anarch: During the polling step of any referendum, Danielle can burn 1
/// blood to get +1 vote. [MERGED] Baron of Berlin." Once a referendum,
/// while locked too (ANK 20220705); not a title. Merged:
/// `DANIELLE_DIRON_MERGED`.
pub static DANIELLE_DIRON: VampireDef = VampireDef {
    name: "Danielle Diron",
    adv: true,
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): During your unlock phase, Scout can burn
/// 2 blood to lock an ally or younger vampire controlled by your prey.
/// Reaction cards cost her +1 blood." Once each unlock phase (rules-qa
/// 6.6), in torpor too (no "if ready"); a ready target; a card of two types
/// costs more only played as a reaction (PIB 20150924-2). Her title
/// survives a sect change (LSJ 20010714).
pub static SCOUT_YOUNGWOOD: VampireDef = VampireDef {
    name: "Scout Youngwood",
    printed: &[own(Stat::BloodCostMore, 1, &[R::PlayedAsReaction])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::ControlledByPrey, R::AllyOrYounger, R::ActorReady],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Houston: While Karen is a prince, Gehenna events do
/// not affect her. She gets +1 stealth on undirected actions." Read live on
/// her title. Chosen by an event, she stays unaffected; she takes no action
/// an event provides; she keeps her sect and title through a Fall (LSJ
/// 20100121, LSJ 20081120-2). Not the things events affect around her:
/// allies' intercept, locations on her, her controller's pool for her in
/// torpor (Dragonbound).
pub static KAREN_SUADELA: VampireDef = VampireDef {
    name: "Karen Suadela",
    printed: &[
        own(
            Stat::GehennaImmune,
            1,
            &[R::ActorClaimsTitleIn(&[TitleClass::Prince])],
        ),
        own(Stat::Stealth, 1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

static BENJAMIN_ROSE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::CallerHandSizeForGame(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla Prince of Washington, D.C.: Benjamin can call a referendum to
/// give you +1 hand size until the end of the game as a +1 stealth
/// political action." A granted political action (no card vote, rules-qa
/// 6.2); "you" his controller as it passes; each pass adds 1, kept after he
/// leaves play.
pub static BENJAMIN_ROSE: VampireDef = VampireDef {
    name: "Benjamin Rose",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BENJAMIN_ROSE_REFERENDUM),
        ],
    )],
    ..VAMP
};

static DMITRA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::DistributeBlood {
        points: crate::cards::Points::Fixed(4),
        per_max: 0,
        filter: &[R::TargetVampire, R::ActorReady],
    }],
    effect: RefEffect::BloodToChosenEach,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla Brujah Justicar: Dmitra can call a referendum to distribute 4
/// blood from the blood bank among one or more ready vampires as a +1
/// stealth political action." The 4 picked as terms (rules-qa 3.5), any
/// Methuselah's ready vampires, one picked again as often as wished; at
/// resolution a vampire no longer ready gets nothing, and blood over
/// capacity is lost.
pub static DMITRA_ILYANOVA: VampireDef = VampireDef {
    name: "Dmitra Ilyanova",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&DMITRA_REFERENDUM),
        ],
    )],
    ..VAMP
};

// ---- TWDA unlocks: steps 10-15 ---------------------------------------------
//
// Dr. Allan Woodstock and Graham Gottesman print no text but their sect and
// title.

/// "Independent: +1 intercept."
pub static NADIMA: VampireDef = VampireDef {
    name: "Nadima",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: Allies requiring a Gangrel cost Inyanga 1 fewer
/// blood or pool. +1 intercept." Off whichever the card costs (as Kuyén).
pub static INYANGA: VampireDef = VampireDef {
    name: "Inyanga",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[
                R::PlayedCard(CardFilter::Type(CardType::Ally)),
                R::PlayedCard(CardFilter::Clan("Gangrel")),
            ],
        ),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: After a minion in combat with Matasuntha leaves the ready
/// region, you can gain 1 pool. +2 strength." Optional; even if she leaves
/// in the same event (advanced rules §6.4.4).
pub static MATASUNTHA: VampireDef = VampireDef {
    name: "Matasuntha",
    printed: &[own(Stat::Strength, 2, &[])],
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayGainPool(1)],
    }],
    ..VAMP
};

/// "Camarilla: While Gerald has no title, he gets +1 vote for each ready
/// titled vampire controlled by other Methuselahs. +1 stealth." Counted
/// live, again through the polling once he votes (owner, 2026-11-19).
pub static GERALD_WINDHAM: VampireDef = VampireDef {
    name: "Gerald Windham",
    printed: &[
        Printed {
            stat: Stat::Votes,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::ReadyTitledOfOthers,
            requires: &[R::ActorUntitled],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Chicago: Once each combat, Lodin can prevent 1
/// damage from an opposing minion's strike."
pub static LODIN: VampireDef = VampireDef {
    name: "Lodin (Olaf Holte)",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::StrikeDamagePending],
        Limit::PerCombat,
        &[Effect::PreventStrike {
            n: 1,
            aggravated: true,
        }],
    )],
    ..VAMP
};

/// "Independent. 1 vote (titled): Once each minion phase, Randall can burn 1
/// blood to prevent 1 non-aggravated damage inflicted on any other minion
/// in combat." Out of the combat, any Methuselah's combatant, in torpor too
/// (a printed ability with no "if ready"); one minion phase a turn.
pub static RANDALL: VampireDef = VampireDef {
    name: "Randall",
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::TargetInCombatWithNormalDamage],
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::HostOutOfCombat,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::PreventNonAggravatedOnTarget(1),
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Fakir can burn 3 blood during the polling step of a
/// political action before votes and ballots are cast to have the
/// referendum fail. He gets 1 optional press each combat. +1 bleed. +1
/// strength."
pub static FAKIR_AL_SIDI: VampireDef = VampireDef {
    name: "Fakir al Sidi",
    printed: &[
        own(Stat::CombatPress, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::PollingStep, R::NoVotesCast, R::HostBloodAtLeast(3)],
            &[Effect::HostBurnBlood(3), Effect::FailReferendum],
        )
    }],
    ..VAMP
};

/// "Independent: T.J. may lock and burn 2 blood to cancel a referendum
/// called by a titled Camarilla vampire." In the polling step; the caller
/// read as he uses it.
pub static TJ: VampireDef = VampireDef {
    name: "T.J.",
    abilities: &[mode_of(
        &[Window::Referendum],
        Actor::Host,
        &[
            R::AnyPollingStep,
            R::HostUnlocked,
            R::HostBloodAtLeast(2),
            R::CallerTitledOfSect(Sect::Camarilla),
        ],
        &[
            Effect::LockActor,
            Effect::HostBurnBlood(2),
            Effect::CancelReferendum {
                unlock_acting: false,
                forbid_repeat: false,
            },
        ],
    )],
    ..VAMP
};

/// "Independent: Del Georgio can remove two copies of the same card in your
/// prey's ash heap from the game to hunt with +2 hunt as a +1 stealth
/// action." A hunt action; the card named as it is announced, both copies
/// removed as it resolves (its cost, rules-qa 54.4) — fewer by then, it
/// fizzles.
pub static GIOVANNI_DEL_GEORGIO: VampireDef = VampireDef {
    name: "Giovanni del Georgio",
    abilities: &[ModeDef {
        terms: Some(Terms::PreyAshPair),
        limit: Some(Limit::PerTurn),
        requires: &[R::PreyAshHasPair],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::PreyAshPairHunt(2),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: Mary Anne can add 2 blood to a vampire in
/// your uncontrolled region as a +1 stealth action. While she is ready,
/// Inner Circle members get -2 bleed." Any Methuselah's Inner Circle
/// members, read live.
pub static MARY_ANNE_BLAIRE: VampireDef = VampireDef {
    name: "Mary Anne Blaire",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: -2,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::ActorTitleIn(&[TitleClass::InnerCircle]),
        ],
    }],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Uncontrolled,
            filter: &[],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BloodToUncontrolledTarget(2),
        ],
    )],
    ..VAMP
};

/// "Camarilla. 2 votes (titled): Karl can play cards requiring a justicar
/// as if he were a justicar. +1 intercept." The cards' requirement only;
/// he is no justicar otherwise.
pub static KARL_SCHREKT: VampireDef = VampireDef {
    name: "Karl Schrekt",
    printed: &[
        own(Stat::PlaysAsJusticar, 1, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Atlanta: If a card named /Golconda: Inner Peace/
/// you play is canceled, you can move that card from your ash heap to your
/// library (shuffle afterward)." However canceled (its own 2-pool cancel,
/// Wash); Victor in play, in torpor too; optional.
pub static VICTOR_DONALDSON: VampireDef = VampireDef {
    name: "Victor Donaldson",
    printed: &[own(
        Stat::RecyclesCanceled,
        1,
        &[R::PlayedCard(CardFilter::Named("Golconda: Inner Peace"))],
    )],
    ..VAMP
};

/// "Sabbat: Once each turn during a bleed against you, if Aksinya is ready
/// and unlocked, you may discard a master card from your hand to redirect
/// the bleed to any other Methuselah." After blocks are declined, a failed
/// attempt against stealth included (LSJ 20000507, ANK 20211003), before
/// the "would be successful" plays (LSJ 19980105); a legal bleed target
/// only (PIB 20130711); once in each Methuselah's turn (ANK 20180719-4).
/// The master is discarded as the cost, replaced as Modius' is.
pub static AKSINYA_DACLAU: VampireDef = VampireDef {
    name: "Aksinya Daclau",
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotActingController, R::NotSelf],
        }),
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::Host,
            &[
                R::DirectedAtYou,
                R::IsBleed,
                R::BlocksDeclined,
                R::HostReady,
                R::HostUnlocked,
            ],
            &[Effect::RedirectBleed],
        )
    }],
    ..VAMP
};

// ---- TWDA unlocks: steps 16-20 ---------------------------------------------

/// "Camarilla: Theo may enter combat with any ready minion controlled by
/// another Methuselah as a Ⓓ action. If you control a ready prince or
/// justicar, blood hunts cannot be called on Theo." The G2 card; the
/// prince or justicar another vampire of his Methuselah's, read live.
pub static THEO_BELL_G2: VampireDef = VampireDef {
    name: "Theo Bell",
    group: Some(2),
    printed: &[own(
        Stat::NoBloodHunt,
        1,
        &[R::ControlsReadyTitledOther(&[
            TitleClass::Prince,
            TitleClass::Justicar,
        ])],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: After a referendum called by Juliet
/// passes, you get +2 hand size until your next unlock phase. Juliet gets
/// 1 optional maneuver each combat."
pub static JULIET_PARR: VampireDef = VampireDef {
    name: "Juliet Parr",
    abilities: &[MANEUVER_EACH_COMBAT],
    riders: &[Rider {
        hook: Hook::OwnReferendumPassed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HandSizeUntilUnlock(2)],
    }],
    ..VAMP
};

/// "Camarilla Tremere Inner Circle: Mistress Fanchon can search your
/// library for a minion card, reveal it, and move it to your hand as a +1
/// stealth action. +2 bleed." A minion card: any library card but a master
/// or an event (rules-qa 60.3).
pub static MISTRESS_FANCHON: VampireDef = VampireDef {
    name: "Mistress Fanchon",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::MinionCard,
                shown: true,
            },
        ],
    )],
    ..VAMP
};

/// "Sabbat: Beast cannot play action cards. He cannot have or use equipment
/// or retainers. Beast may enter combat with any ready minion controlled by
/// another Methuselah as a Ⓓ action. +1 strength." No equip or employ
/// action, no strike stealing equipment or retainers (LSJ 20050315, LSJ
/// 20010210).
pub static BEAST: VampireDef = VampireDef {
    name: "Beast, The Leatherface of Detroit",
    printed: &[
        own(Stat::NoActionCards, 1, &[]),
        own(Stat::NoEquipmentOrRetainers, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla: Cards requiring Blood Sorcery [tha] cost Lord Tremere 1
/// fewer blood. During your minion phase, you can lock or unlock another
/// ready Tremere or Tremere antitribu. +2 bleed. +1 intercept." In torpor
/// too (LSJ 20011022); any Methuselah's Tremere; the cards played using
/// [tha] (rules-qa 60.5, D29).
pub static LORD_TREMERE: VampireDef = VampireDef {
    name: "Lord Tremere",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("tha")]),
        own(Stat::Bleed, 2, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    // "During your minion phase": once in it (6.6, rules-qa 58.7) — the
    // lock or the unlock, whichever the vampire's state allows.
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, LORD_TREMERE_TARGET),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase],
            &[Effect::ToggleLockTarget],
        )
    }],
    ..VAMP
};

/// "Another ready Tremere or Tremere antitribu", any Methuselah's.
const LORD_TREMERE_TARGET: &[R] = &[
    R::ActorReady,
    R::NotHost,
    R::AnyOf(&[
        &[R::TargetClan("Tremere")],
        &[R::TargetClan("Tremere antitribu")],
    ]),
];

/// "Independent: Once each turn, Nergal can reduce the cost of a card he
/// plays by 1 blood. Infernal. +2 bleed." His choice of card, announced with
/// it (rules-qa 60.7), once in each Methuselah's turn (ANK 20180719-4),
/// spent as the cost is paid — not by one canceled unpaid (LSJ 20091021-2).
pub static NERGAL: VampireDef = VampireDef {
    name: "Nergal",
    printed: &[
        own(Stat::BloodCostOffOncePerTurn, 1, &[]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Independent: If The Capuchin is burned, move him to his owner's
/// uncontrolled region and you get +3 transfers at the start of your next
/// influence phase. +1 bleed. +2 hand size. +1 intercept." A new vampire,
/// nothing kept, his owner's even if another controlled him, the transfers
/// that controller's (ANK 20200417).
pub static THE_CAPUCHIN: VampireDef = VampireDef {
    name: "Capuchin, The",
    printed: &[
        own(Stat::ToUncontrolledWhenBurned, 3, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::HandSize, 2, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Jimmy Dunn cannot be contested; if a second Jimmy would enter
/// play, burn the first Jimmy in play instead of contesting him." A second
/// can be influenced out by his controller too (RTR 20180303).
pub static JIMMY_DUNN: VampireDef = VampireDef {
    name: "Jimmy Dunn",
    printed: &[own(Stat::NeverContested, 1, &[])],
    ..VAMP
};

/// "Sabbat priscus: Malgorzata may remove a vampire in your uncontrolled
/// region from the game to add 4 blood from the blood bank to another
/// vampire in your uncontrolled region as a +1 stealth action." Both named
/// as the action is announced, the removal at resolution with the blood
/// (either gone by then: nothing).
pub static MALGORZATA: VampireDef = VampireDef {
    name: "Malgorzata",
    abilities: &[ModeDef {
        requires: &[R::UncontrolledAtLeast(2)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Uncontrolled,
                filter: &[],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::RemoveUncontrolledForBlood(4),
            ],
        )
    }],
    ..VAMP
};

/// Call the Great Beast become a vampire: "who can enter combat with a
/// minion as a Ⓓ action and can prevent 1 damage each combat." Any other
/// ready minion; any damage pending on it, once each combat.
pub static GREAT_BEAST: VampireDef = VampireDef {
    name: "Call the Great Beast",
    abilities: &[
        enter_combat(&[R::ActorReady, R::NotHost]),
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
    ],
    ..VAMP
};

// ---- TWDA unlocks, round 2: steps 1-6 --------------------------------------

/// "Camarilla Brujah Inner Circle: Combat cards cost Adana 1 fewer blood.
/// +2 bleed." A card played as a combat card, of several types or not
/// (PIB 20150924-2); blood only — never a "burn blood" effect in a card's
/// text (ANK 20210226).
pub static ADANA_DE_SFORZA: VampireDef = VampireDef {
    name: "Adana de Sforza",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedAsCombat]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla Toreador Inner Circle: Once during your turn, you may lock or
/// unlock another ready Toreador. +2 bleed." At any point of the turn — a
/// political action included (TOM 19960214) —, in torpor too (LSJ
/// 20011022), any Methuselah's Toreador (rules-qa 49.5): the lock or the
/// unlock, whichever its state allows (as Lord Tremere, rules-qa 60.6). A
/// minion attempting to block, locked so, fails its attempt (LSJ
/// 20010702).
pub static ALEXANDRA: VampireDef = VampireDef {
    name: "Alexandra",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::ActorReady, R::NotHost, R::TargetClan("Toreador")],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn],
            &[Effect::ToggleLockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Paris: François may steal up to 2 blood from a
/// younger vampire as a +1 stealth Ⓓ action. +1 bleed." (Group 2; the G6
/// card is another text of the same vampire, rules-qa 60.1.) The amount
/// chosen at resolution, among what the target has (owner, rules-qa 62.4),
/// the excess over his capacity draining.
pub static FRANCOIS_VILLON_G2: VampireDef = VampireDef {
    name: "François Villon",
    group: Some(2),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodUpTo(2),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Goratrix can steal 2 blood as a ranged strike. +1 bleed." Blood
/// or life (ANK 20190701): not damage, dodged like any strike.
pub static GORATRIX: VampireDef = VampireDef {
    name: "Goratrix",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[GORATRIX_STEAL],
    ..VAMP
};

const GORATRIX_STEAL: ModeDef = mode_of(
    &[Window::CombatStrikeDeclaration],
    Actor::Host,
    &[],
    &[Effect::Strike(StrikeKind::StealBlood {
        n: 2,
        ranged: true,
    })],
);

pub static NEIGHBOR_JOHN: VampireDef = VampireDef {
    name: "Neighbor John",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Sabbat: Omaya may prevent one damage each combat." Any damage pending
/// on her, aggravated included, once over the combat (rules-qa 14.2).
pub static OMAYA: VampireDef = VampireDef {
    name: "Omaya",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::DamagePending],
        Limit::PerCombat,
        &[Effect::Prevent(1)],
    )],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: While Unmada is ready, you get +1 discard
/// phase action at the start of your discard phase, and +1 hand size." The
/// action if she is ready as the phase begins (as Sreelekha); the hand size
/// read live.
pub static UNMADA: VampireDef = VampireDef {
    name: "Unmada",
    printed: &[
        own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady]),
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "Independent: The unnamed can burn 1 blood to strike: 2R aggravated
/// damage. After it successfully bleeds, you can gain 2 pool. Infernal."
/// The blood paid as the strike is chosen; the pool once after each
/// successful bleed, after the Edge (LSJ 20100210-2).
pub static THE_UNNAMED: VampireDef = VampireDef {
    name: "unnamed, The",
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: true,
                }),
            ],
        ),
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[R::ActorActing, R::BleedSuccessful],
                &[Effect::GainPool(2)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla primogen: Victoria can lock a younger ready vampire as a +1
/// stealth Ⓓ action." Any Methuselah's, locked or not (a no-op lock kept,
/// rules-qa 57.10).
pub static VICTORIA_ASH: VampireDef = VampireDef {
    name: "Victoria Ash",
    group: Some(2),
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ActorReady, R::Younger],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Camarilla Toreador Prince of Seattle: If Anson is ready during your
/// master phase, you get two master phase actions (instead of one)." Ready
/// as the phase begins; a trifle or an extra action adds to the two, an
/// out-of-turn master spends one of them (rules-qa 3.3).
pub static ANSON: VampireDef = VampireDef {
    name: "Anson",
    printed: &[own(Stat::TwoMasterPhaseActions, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla Malkavian Inner Circle: If Lutz is ready, your prey burns 1
/// pool after the referendum of a political action passes. +2 bleed." Any
/// Methuselah's political action, after all the referendum's effects; not
/// if they oust his controller (ANK 20220808).
pub static LUTZ_VON_HOHENZOLLERN: VampireDef = VampireDef {
    name: "Lutz von Hohenzollern",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::PoliticalReferendumPassed,
        scope: RiderScope::Every,
        requires: &[R::HostReady],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla Prince of Monaco: If Marcellus is ready, political actions
/// cost Nosferatu 1 additional blood. +1 bleed." Any Methuselah's
/// Nosferatu, an action card's or a granted political action: the action's
/// cost, payable as it is announced, paid first as it resolves (as Daria's,
/// rules-qa 42.1).
pub static MARCELLUS: VampireDef = VampireDef {
    name: "Marcellus",
    printed: &[
        Printed {
            stat: Stat::ActionCost,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::IsPolitical,
                R::ActorClan("Nosferatu"),
            ],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: During any Methuselah's unlock phase, if Owain is ready, you may
/// move a blood from the blood bank to a vampire that Methuselah controls."
/// Once each unlock phase, even across a control change (LSJ 20040127),
/// once the active Methuselah's mandatory effects are done (LSJ 20100723:
/// the unlock rotation); any of their vampires, in torpor included, one at
/// capacity a legal no-op (rules-qa 7.2).
pub static OWAIN_EVANS: VampireDef = VampireDef {
    name: "Owain Evans, The Wanderer",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ControlledByActive],
        ),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Host,
            &[R::HostReady],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Toreador Inner Circle: Any vampire contesting Rafael's title
/// must yield during their unlock phase. +2 bleed." Not Rafael himself: he
/// pays or yields as usual.
pub static RAFAEL_DE_CORAZON: VampireDef = VampireDef {
    name: "Rafael de Corazon",
    printed: &[
        own(Stat::RivalsYieldTitle, 1, &[]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla Toreador Justicar: Anneke may attempt to block a vampire
/// controlled by another Methuselah, ignoring the normal prey, predator or
/// target restrictions for blocking actions. +1 bleed." Only who may block:
/// every other restriction stands — Blood Bond, Seduction, her Methuselah's
/// decision not to block (RTR 20020501, LSJ 20041203).
pub static ANNEKE: VampireDef = VampireDef {
    name: "Anneke",
    printed: &[
        own(Stat::BlocksAnyVampire, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Your prey can burn the Edge during your unlock phase to burn 1
/// blood from Keith." His controller's prey's choice, once that unlock
/// phase (rules-qa 6.6), as the impulse reaches them (rules-qa 3.7); with
/// Keith at 0 blood, nothing to burn: not offered.
pub static KEITH_MOODY: VampireDef = VampireDef {
    name: "Keith Moody",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::HostControllersPrey,
        &[R::HostControllerActive, R::HasEdge, R::HostBloodAtLeast(1)],
        &[Effect::BurnEdge, Effect::HostBurnBlood(1)],
    )],
    ..VAMP
};

/// "Sabbat. Black Hand: Once each turn, when you draw a card from your
/// library, you may place that card on the bottom of your library and draw
/// a new card." Any library draw of his controller's — a replacement, a
/// draw-up, a card's draw —, once in each Methuselah's turn (ANK
/// 20180719-4), in torpor too; the new card is drawn, the use spent. Black
/// Hand is a trait (LSJ 20070322), generated.
pub static BLACKHORSE_TANNER: VampireDef = VampireDef {
    name: "Blackhorse Tanner",
    printed: &[own(Stat::RedrawOncePerTurn, 1, &[])],
    ..VAMP
};

/// "Sabbat: While Antonio is ready, you can use 4 transfers to search your
/// library (shuffle afterward) and/or hand for a mage ally he could play.
/// Put that ally in play with life equal to its starting life and pay its
/// cost as normal." In the influence phase, while transfers last; the ally
/// picked at resolution, its cost reductions applying — not those of an
/// action (LSJ 20090920-2) —, put in play, not recruited.
pub static ANTONIO_D_ERLETTE: VampireDef = VampireDef {
    name: "Antonio d'Erlette",
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[R::HostReady],
        &[Effect::SpendTransfers(4), Effect::SearchMageAlly],
    )],
    ..VAMP
};

/// "Sabbat. Tremere antitribu slave: Visceratika [vis] cards cost Tupdog 1
/// less blood. Tupdog may enter combat with any minion as a Ⓓ action.
/// Tupdogs are not unique. After the end of your minion phase, burn Tupdog
/// and move the top card from your crypt to your uncontrolled region.
/// Flight [FLIGHT]." Another Methuselah's minion (rules-qa 17.3). A
/// [vis]/[tha] card by the mode played (rules-qa 115.4); Flight generated
/// (rules-qa 84.37).
pub static TUPDOG: VampireDef = VampireDef {
    name: "Tupdog",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("vis")],
    )],
    abilities: &[
        enter_combat(&[R::NotControlled, R::ActorReady]),
        SLAVE_FIGHTS,
    ],
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnHostCryptTopOut],
    }],
    ..VAMP
};

// ---- Owner's list, round 3 -------------------------------------------------

/// "Sabbat bishop: Lisette gets +1 intercept during diablerie actions."
pub static LISETTE_VIZQUEL: VampireDef = VampireDef {
    name: "Lisette Vizquel",
    printed: &[own(Stat::Intercept, 1, &[R::IsDiablerie])],
    ..VAMP
};

/// "Camarilla: Wise Frog strikes with first strike in combat with a younger
/// vampire. Blood cursed." Read on the opposing vampire, live; an ally or an
/// equal capacity not younger. Blood cursed is a generated trait
/// (`CryptCard::blood_cursed`): Alu (G5), "Independent: Blood cursed.",
/// needs no definition; nor do Cameron and Hester Reed ("Sabbat.").
pub static WISE_FROG: VampireDef = VampireDef {
    name: "Wise Frog",
    printed: &[own(Stat::FirstStrike, 1, &[R::OpponentYounger])],
    ..VAMP
};

// ---- Owner's list, round 4 -------------------------------------------------
//
// Gunnar ("Independent.") prints no text.

/// "Camarilla: Blood hunts cannot be called on Ariadne. +1 hunt." The hunt
/// bonus on her non-standard hunts too (RTR 20030519, RTR 20180511).
pub static ARIADNE: VampireDef = VampireDef {
    name: "Ariadne",
    printed: &[own(Stat::NoBloodHunt, 1, &[]), own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Independent: While Jacob is ready, werewolves you control get +1
/// bleed. Jacob gets an optional press each combat." The werewolves are
/// allies of the subtype (Renegade Garou), read live.
pub static JACOB_FERMOR: VampireDef = VampireDef {
    name: "Jacob Fermor",
    printed: &[
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::ThisVampireReady, R::ActorSubtype(Label::Werewolf)],
        },
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

// ---- Round 7: the next hundred by TWDA importance --------------------------

/// "Sabbat: Adonai can enter combat with any ready Camarilla vampire
/// controlled by another Methuselah as a Ⓓ action. He gets +1 strength
/// when in combat with a Tremere. +1 bleed." A Tremere, not a Tremere
/// antitribu (Reginald Moore names both).
pub static ADONAI: VampireDef = VampireDef {
    name: "Adonai",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Tremere")]),
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::ActorSectIn(&[Sect::Camarilla]),
    ])],
    ..VAMP
};

/// "Camarilla: +1 bleed. Cornelius gets an additional +1 bleed when
/// bleeding a Methuselah who controls a ready non-Camarilla vampire." Ozmo,
/// Quira and Sheila Mezarin print "+1 bleed." as Tatiana Romanov's.
pub static CORNELIUS_OTTAVIO: VampireDef = VampireDef {
    name: "Cornelius Ottavio",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadySect {
                sect: Sect::Camarilla,
                not: true,
            }],
        ),
    ],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static OZMO: VampireDef = VampireDef {
    name: "Ozmo",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static QUIRA: VampireDef = VampireDef {
    name: "Quira, The Bitch Queen",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static SHEILA_MEZARIN: VampireDef = VampireDef {
    name: "Sheila Mezarin",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Laibon: During your unlock phase, if Alafin is ready, you may discard
/// two cards (draw afterward). If the two cards are the same, each other
/// Methuselah's hand size is one card smaller until his or her next unlock
/// phase." The same card: the same name.
pub static BABALAWO_ALAFIN: VampireDef = VampireDef {
    name: "Babalawo Alafin",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 2,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady],
            &[Effect::OthersHandSmallerIfSame(1)],
        )
    }],
    ..VAMP
};

/// "Independent: Wraiths (allies and retainers) cost Erebus 1 fewer blood
/// or pool." Off whichever the card costs (as Kuyén).
pub static EREBUS: VampireDef = VampireDef {
    name: "Erebus",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::PlayedCard(CardFilter::HasLabel(Label::Wraith)),
        ],
    )],
    ..VAMP
};

/// "Sabbat: As Erlik enters play, you can distribute up to 5 blood from him
/// to any of your uncontrolled Harbingers of Skulls. +1 bleed. +1 hand
/// size." Before he enters a contest, not after (LSJ 20080526).
pub static ERLIK: VampireDef = VampireDef {
    name: "Erlik",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::HandSize, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DistributeToUncontrolled {
            n: 5,
            clan: "Harbinger of Skulls",
        }],
    }],
    ..VAMP
};

/// "Laibon: Whenever a vampire controlled by your predator or prey is
/// burned, Mina gains 3 blood. Once each action, she can burn 1 blood to
/// get +1 bleed." The bleed during her bleed, before resolution (ANK
/// 20231124); the blood from torpor too.
pub static MINA_GROTIUS: VampireDef = VampireDef {
    name: "Mina Grotius",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    riders: &[Rider {
        hook: Hook::NeighborVampireBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddHostBlood(3)],
    }],
    ..VAMP
};

/// "Sabbat: During your turn, Nicomedes can burn 1 blood to shuffle your
/// hand into your library (draw up afterward). Black Hand." Once each turn
/// ("during", rules-qa 6.6); the draws are replacements (ANK 20180925-1).
pub static NICOMEDES: VampireDef = VampireDef {
    name: "Nicomedes",
    abilities: &[ability(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OwnTurn, R::HostBloodAtLeast(1)],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::ShuffleHandDrawUp],
    )],
    ..VAMP
};

/// "Laibon: If Solomon is ready, you may spend transfers to move blood from
/// your prey's uncontrolled vampires to your prey's pool at a cost of two
/// transfers for each blood moved." One blood a use.
pub static SOLOMON_BATANEA: VampireDef = VampireDef {
    name: "Solomon Batanea",
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[
            R::HostReady,
            R::PreyUncontrolledHasBlood { transfers: true },
        ],
        &[
            Effect::SpendTransfers(2),
            Effect::PreyUncontrolledBloodToPool(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla Ventrue Inner Circle: If Arika is ready during your prey's
/// unlock phase, your prey chooses which locations he or she keeps in play.
/// For each location he or she controls, your prey burns 1 pool or burns
/// the location. +2 bleed." A mandatory effect the prey orders among their
/// unlock effects: their locations usable before it (ANK 20200629); once,
/// those put in play after it untouched (ANK 20250121).
pub static ARIKA: VampireDef = VampireDef {
    name: "Arika",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Prey,
        requires: &[R::HostReady],
        effects: &[Effect::PreyPaysOrBurnsLocations(1)],
    }],
    ..VAMP
};

/// "Independent: Tho may look at another Methuselah's hand and discard one
/// card from it as a +1 stealth Ⓓ action (that Methuselah draws back up to
/// his or her hand size). Tho gets -1 stealth when hunting. Scarce." The
/// replacement unseen (PIB 20121031).
pub static LE_DINH_THO: VampireDef = VampireDef {
    name: "Le Dinh Tho",
    printed: &[own(Stat::Stealth, -1, &[R::IsHunt])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotSelf],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DiscardFromTargetHand,
        ],
    )],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: Lucinde can enter combat with any ready
/// non-Camarilla vampire controlled by another Methuselah as a Ⓓ action.
/// During your unlock phase, you can burn the Edge to give Lucinde 1 blood
/// from the blood bank."
pub static LUCINDE: VampireDef = VampireDef {
    name: "Lucinde, Alastor",
    group: Some(3),
    abilities: &[
        enter_combat(&[
            R::NotControlled,
            R::ActorReady,
            R::TargetSectNot(Sect::Camarilla),
        ]),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HasEdge],
            &[Effect::BurnEdge, Effect::AddHostBlood(1)],
        ),
    ],
    ..VAMP
};

/// "Camarilla Prince of Washington, D.C.: Marcus can burn a retainer as a +1
/// stealth Ⓓ action. While Marcus is ready and a prince, Sabbat vampires
/// you control get +1 bleed when bleeding a Methuselah who controls a
/// ready Camarilla vampire." Any retainer, directed at its controller.
pub static MARCUS_VITEL: VampireDef = VampireDef {
    name: "Marcus Vitel",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::SourceTitleIn(&[TitleClass::Prince]),
            R::ActorSectIn(&[Sect::Sabbat]),
            R::TargetSeatControlsReadySect {
                sect: Sect::Camarilla,
                not: false,
            },
        ],
    }],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Type(CardType::Retainer))],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Camarilla Prince of London: Anne gets an additional +1 bleed when
/// bleeding a Methuselah who controls a ready Tremere. +1 bleed." The G2
/// card (the G6 one is the V5 Queen Anne).
pub static QUEEN_ANNE_G2: VampireDef = VampireDef {
    name: "Queen Anne",
    group: Some(2),
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Tremere"],
                not: false,
            }],
        ),
    ],
    ..VAMP
};

/// "Independent: The Baron has 2 votes (titled). During your unlock phase,
/// if The Baron is ready, you may look at the hand of each Methuselah who
/// controls a ready Giovanni. +1 bleed." His title is no baron's (PIB
/// 20151116) and stays with him through a sect change (LSJ 20010714).
pub static THE_BARON: VampireDef = VampireDef {
    name: "Baron, The",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::PeekHandsOfReadyClan("Giovanni")],
    )],
    ..VAMP
};

/// "Sabbat: Céleste can strike: combat ends in combat with a werewolf. She
/// gets +1 intercept against Camarilla vampires whose controller controls
/// any Gehenna cards."
pub static CELESTE_LAMONTAGNE: VampireDef = VampireDef {
    name: "Céleste Lamontagne",
    printed: &[own(
        Stat::Intercept,
        1,
        &[
            R::OpponentSectIn(&[Sect::Camarilla]),
            R::OpponentControllerHasGehenna,
        ],
    )],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::OpponentSubtype(Label::Werewolf)],
        &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
    )],
    ..VAMP
};

/// "Sabbat bishop: Cards requiring Animalism [ani] cost Ludmijla -1
/// blood."
pub static LUDMIJLA_RAKOCZY: VampireDef = VampireDef {
    name: "Ludmijla Rakoczy",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("ani")],
    )],
    ..VAMP
};

/// "Camarilla: Damage Petra inflicts on Baali is aggravated. A vampire
/// burns 1 blood after using a press to continue combat with her." Her
/// strikes' damage, and the damage she inflicts otherwise (Twisting the
/// Knife's point: `inflicts_aggravated_on`).
pub static PETRA: VampireDef = VampireDef {
    name: "Petra",
    printed: &[
        own(Stat::AggravatedDamage, 1, &[R::OpponentClan("Baali")]),
        own(Stat::ContinuePressToll, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Rurik gets 1 optional press each combat. While /Ludmijla
/// Rakoczy/ is ready, Rurik gets +1 bleed." Ludmijla any Methuselah's.
pub static RURIK_RAKOCZY: VampireDef = VampireDef {
    name: "Rurik Rakoczy",
    printed: &[own(Stat::Bleed, 1, &[R::ReadyNamed("Ludmijla Rakoczy")])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    ..VAMP
};

/// "Camarilla: Osric can burn a location you control to get +1 stealth for
/// the current action." As often as he has locations, only acting and
/// when stealth is needed (LSJ 20020814, ANK 20221229).
pub static OSRIC_VLADISLAV: VampireDef = VampireDef {
    name: "Osric Vladislav",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::Controlled, R::TargetCard(CardFilter::Location)],
        ),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::ActorActing, R::StealthNeeded],
            &[Effect::BurnTargetCard, Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static PERSEPHONE_TAR_ANIS: VampireDef = VampireDef {
    name: "Persephone Tar-Anis",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Diego can burn a location as a Ⓓ action that costs 2
/// blood." Any location: directed at its controller, undirected at his
/// own.
pub static DIEGO_GIOVANNI: VampireDef = VampireDef {
    name: "Diego Giovanni",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::TargetCard(CardFilter::Location)],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Michael cannot strike: combat ends or
/// press to end combat. He gets +1 strength on any round of combat after
/// the first." His title stays with him through a sect change (LSJ
/// 20010714).
pub static DON_MICHAEL_ANTONIO_GIOVANNI: VampireDef = VampireDef {
    name: "Don Michael Antonio Giovanni",
    printed: &[
        own(Stat::NoCombatEnds, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
        own(Stat::Strength, 1, &[R::NotFirstRound]),
    ],
    ..VAMP
};

/// "Independent: During your unlock phase, you can move 1 blood from a
/// Laibon you control to Thomasso." In torpor too (no "if ready"), as
/// Tabitha Fisk's.
pub static THOMASSO_GHIBERTI: VampireDef = VampireDef {
    name: "Thomasso Ghiberti",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorSectIn(&[Sect::Laibon]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Independent: During your prey's unlock phase, you can choose a vampire
/// controlled by a Methuselah other than your predator. If the chosen
/// vampire attempts to bleed before your next unlock phase, they move 1
/// blood to Donatello." Each attempt, as it is announced (rules-qa 67.3);
/// in torpor too (no "if ready").
pub static DONATELLO_GIOVANNI: VampireDef = VampireDef {
    name: "Donatello Giovanni",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetNotOfPredator],
        ),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Host,
            &[R::ActiveIsPrey],
            &[Effect::MarkBleedToll],
        )
    }],
    ..VAMP
};

/// "Camarilla: If a vampire you control would successfully bleed, you can
/// reduce the bleed amount by 1 to give Andre +2 bleed this turn." In the
/// would-be-successful window (LSJ 20081123), once a bleed — several
/// bleeds a turn —, his own for a net +1 (LSJ 20081124-2); not after a
/// Spying Mission, nor one after his reduction to 0 (PIB 20150612).
pub static ANDRE_LEROUX: VampireDef = VampireDef {
    name: "Andre LeRoux",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionWouldBeSuccessful],
            Actor::Host,
            &[
                R::IsBleed,
                R::OwnActing,
                R::ActingVampire,
                R::ActionNotFailed,
                R::BleedAmountAtLeast(1),
            ],
            &[Effect::ReduceBleed(1), Effect::HostBleedThisTurn(2)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Black Annis can enter combat with any minion controlled by your
/// predator or prey as a Ⓓ action. Other non-hunt actions cost her an
/// additional blood. +1 strength. +1 stealth." The blood paid with the
/// action's cost (as Daria's, rules-qa 42.1); a card's hunt is a hunt
/// (rules-qa 72.5).
pub static BLACK_ANNIS: VampireDef = VampireDef {
    name: "Black Annis",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::Stealth, 1, &[]),
        own(Stat::ActionCost, 1, &[R::OtherNonHuntAction]),
    ],
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Sabbat. Red List: Enkidu can enter combat with any minion as a Ⓓ
/// action. If Enkidu successfully performs an action to employ a retainer,
/// he unlocks at the end of the turn. He cannot have or use equipment. +2
/// strength." No equip action nor strike to steal equipment (LSJ 20050315,
/// LSJ 20010210); a location in play is no equipment (LSJ 20050315). Red
/// List is the crypt card's trait (rulebook "Traits").
pub static ENKIDU: VampireDef = VampireDef {
    name: "Enkidu, The Noah",
    printed: &[
        own(Stat::Strength, 2, &[]),
        own(Stat::NoEquipment, 1, &[]),
        own(Stat::UnlockAfterEmploy, 1, &[]),
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Sabbat: As New Blood enters play during your influence phase, choose
/// any circle and draw 1 card from your crypt. New Blood belongs to the
/// chosen circle. Sterile." The circle chosen among those of the crypt (a
/// circle is no clan nor the Inner Circle title, ANK 20190117-2; rules-qa
/// 67.6, 68.1), then the draw.
pub static NEW_BLOOD: VampireDef = VampireDef {
    name: "New Blood",
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ChooseCircleOnEntry, Effect::DrawCryptOnEntry],
    }],
    ..VAMP
};

/// "Camarilla primogen: Once each combat, Eugene can strike: dodge."
pub static EUGENE: VampireDef = VampireDef {
    name: "Eugene",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "Camarilla: If Helena is locked and ready, she can burn a blood to be
/// able to attempt to block and/or play reaction cards that require Auspex
/// [aus] as if unlocked for the remainder of the action. +1 bleed." Another
/// Methuselah's action.
pub static HELENA: VampireDef = VampireDef {
    name: "Helena",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction, Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::HostLocked,
                R::HostReady,
                R::HostBloodAtLeast(1),
                R::ActingOtherController,
            ],
            &[Effect::HostBurnBlood(1), Effect::HostAsIfUnlockedForAuspex],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Dallas: Ira gets +1 intercept when attempting to
/// block political actions. When Ira plays a card that requires Auspex
/// [aus], you may draw an additional card from your library (discard down
/// to your hand size afterward)." On the play, whatever becomes of its
/// replacement.
pub static IRA_RIVERS: VampireDef = VampireDef {
    name: "Ira Rivers",
    printed: &[
        own(Stat::Intercept, 1, &[R::IsPolitical]),
        own(
            Stat::ExtraDrawOnPlay,
            1,
            &[R::PlayedRequiresDiscipline("aus")],
        ),
    ],
    ..VAMP
};

/// "Camarilla: Joaquin gets an optional additional strike (limited) in the
/// first round of combat. At long range, his strikes with guns are at +1
/// damage." The damage of the gun's kind (RTR 19970630), none on a strike
/// dealing none (RTR 19960221).
pub static JOAQUIN_MURIETTA: VampireDef = VampireDef {
    name: "Joaquin Murietta",
    printed: &[own(Stat::GunDamageAtLong, 1, &[])],
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: true,
        }],
    )],
    ..VAMP
};

/// "Laibon: Khalu may burn 5 blood to cancel a minion card played by your
/// predator or prey as it is played (no cost is paid)." At once, as it is
/// played (LSJ 20061207); still played (ANK 20190104).
pub static KHALU: VampireDef = VampireDef {
    name: "Khalu",
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::HostBloodAtLeast(5),
            R::PlayedCardIsMinionCard,
            R::PlayedByPredatorOrPrey,
        ],
        &[
            Effect::HostBurnBlood(5),
            Effect::CancelPlayed { refund: true },
        ],
    )],
    ..VAMP
};

/// "Laibon: Abiku gets +1 stealth when hunting."
pub static ABIKU: VampireDef = VampireDef {
    name: "Abiku",
    printed: &[own(Stat::Stealth, 1, &[R::IsHunt])],
    ..VAMP
};

/// "Laibon magaji: Once each action, Cesewayo may burn 1 blood to get +1
/// intercept." On his own block attempt, when intercept is needed.
pub static CESEWAYO: VampireDef = VampireDef {
    name: "Cesewayo",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Laibon: Massassi can enter combat with a ready vampire as a Ⓓ action.
/// If that action is successful, she gets an optional maneuver in the first
/// round of the resulting combat."
pub static MASSASSI: VampireDef = VampireDef {
    name: "Massassi",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::NotControlled, R::ActorReady, R::TargetVampire],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(super::BlockRider::ManeuverFirstRound),
        ],
    )],
    ..VAMP
};

/// "Laibon: +1 strength."
pub static TATU_SAWOSA: VampireDef = VampireDef {
    name: "Tatu Sawosa",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Eddie successfully hunts, he does not unlock as normal
/// during his next unlock phase."
pub static EDDIE_GAINES: VampireDef = VampireDef {
    name: "Eddie Gaines",
    riders: &[Rider {
        hook: Hook::SuccessfulHunt,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Sabbat: After Marta diablerizes an older vampire, she can gain 1
/// blood." Never worse to take: gained (rules-qa 53.5's reading).
pub static MARTA: VampireDef = VampireDef {
    name: "Marta",
    printed: &[own(Stat::BloodAfterOlderDiablerie, 1, &[])],
    ..VAMP
};

/// "Sabbat: While Midget is acting or is in combat, animal retainers lose
/// their abilities. Infernal." Any Methuselah's (as Stanislava's retainers
/// lose their text, rules-qa 49.3).
pub static MIDGET: VampireDef = VampireDef {
    name: "Midget",
    printed: &[own(Stat::AnimalRetainersLoseText, 1, &[])],
    ..VAMP
};

/// "Camarilla: Once each action, Persia can burn 1 blood to get +1
/// intercept." As Cesewayo's.
pub static PERSIA: VampireDef = VampireDef {
    name: "Persia, The Beautiful Statue",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Sabbat. Mexico City Circle: Hermanas are not unique. When moved to the
/// ready region in your influence phase, this vampire burns 2 blood or is
/// burned." Its controller's choice, after the excess drained (LSJ
/// 20051126); a vampire it creates is in a circle of one (LSJ 20091012).
pub static HERMANA_HAMBRIENTA_MAYOR: VampireDef = VampireDef {
    name: "Hermana Hambrienta Mayor",
    riders: HERMANA_ENTRY,
    ..VAMP
};

/// As Hermana Hambrienta Mayor (Menor: capacity 2).
pub static HERMANA_HAMBRIENTA_MENOR: VampireDef = VampireDef {
    name: "Hermana Hambrienta Menor",
    riders: HERMANA_ENTRY,
    ..VAMP
};

/// Her controller's influence phase, however she came out in it (RTR
/// 20080809).
const HERMANA_ENTRY: &[Rider] = &[Rider {
    hook: Hook::EntersPlay,
    scope: RiderScope::Every,
    requires: &[R::InOwnInfluencePhase],
    effects: &[Effect::BurnsBloodOrIsBurnedOnEntry(2)],
}];

/// "Sabbat. Torrance Circle: You may lock Jack when you play a Master:
/// location (unique or not) to reduce the cost of that location by 1 pool.
/// +1 strength. Sterile." Announced with the card, in torpor too (LSJ
/// 20011022).
pub static JACK: VampireDef = VampireDef {
    name: "Jack",
    printed: &[
        own(Stat::LockForLocationDiscount, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop. Torrance Circle: Mark gets +1 intercept when attempting
/// to block a bleed action. Sterile."
pub static MARK: VampireDef = VampireDef {
    name: "Mark",
    printed: &[own(Stat::Intercept, 1, &[R::IsBleed])],
    ..VAMP
};

/// "Sabbat: Danylo can search your library for a location, reveal it, and
/// move it to your hand as an action that costs 1 pool (shuffle and
/// discard down afterward). Kiev circle. Sterile." A master location, not
/// an equipment that is a location in play (LSJ 20080114, ANK 20221210).
pub static DANYLO: VampireDef = VampireDef {
    name: "Danylo",
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(1)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::SearchToHand {
                    filter: CardFilter::MasterLocation,
                    shown: true,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Allies and younger vampires get -1 intercept against Gavrylo.
/// Kiev circle. Sterile."
pub static GAVRYLO: VampireDef = VampireDef {
    name: "Gavrylo",
    printed: &[own(Stat::InterceptAgainst, -1, &[R::OpponentAllyOrYounger])],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can move 1 blood from Pavlo to a
/// ready Blood Brother of the Kiev circle. Kiev circle. Sterile." Any
/// Methuselah's.
pub static PAVLO: VampireDef = VampireDef {
    name: "Pavlo",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::ActorReady,
                R::TargetSameCircle { sanguinus: false },
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Volo gets -1 stealth when hunting. Kiev circle. Sterile."
pub static VOLO: VampireDef = VampireDef {
    name: "Volo",
    printed: &[own(Stat::Stealth, -1, &[R::IsHunt])],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Barry gets +1 strength when in combat with an
/// ally or a younger vampire. Sterile."
pub static BARRY: VampireDef = VampireDef {
    name: "Barry",
    printed: &[own(Stat::Strength, 1, &[R::OpponentAllyOrYounger])],
    ..VAMP
};

/// "Sabbat. Chicago Circle: During your master phase, you may move any
/// amount of blood from the Blood Brothers in the Chicago Circle to any
/// other Blood Brothers in this circle. Sterile." His Methuselah's, 1 blood
/// at a time, once each master phase (rules-qa 68.10); in torpor too.
pub static JERRY: VampireDef = VampireDef {
    name: "Jerry",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[],
        &[Effect::CircleBloodMoves { equipment: false }],
    )],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Once each action, Larry can burn 1 blood to get
/// +1 intercept. Sterile." As he attempts to block, while intercept is
/// needed (Oskar Anasov's shape).
pub static LARRY: VampireDef = VampireDef {
    name: "Larry",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::HostAttempting,
                R::YourAttemptNeedsIntercept,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Once each combat, Terry can burn 1 blood to get
/// a press. Sterile." In the press step only (PIB 20150121).
pub static TERRY: VampireDef = VampireDef {
    name: "Terry",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Cards that require Sanguinus [san] cost Tom an
/// additional blood. Sterile."
pub static TOM: VampireDef = VampireDef {
    name: "Tom",
    printed: &[own(
        Stat::BloodCostOff,
        -1,
        &[R::PlayedRequiresDiscipline("san")],
    )],
    ..VAMP
};

/// "Sabbat: Dorka can enter combat with a minion controlled by your
/// predator or prey as a Ⓓ action. Budapest circle. Sterile."
pub static DORKA: VampireDef = VampireDef {
    name: "Dorka",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Sabbat: A minion opposing Gabi cannot strike: dodge during the first
/// round of combat. Budapest circle. Sterile."
pub static GABI: VampireDef = VampireDef {
    name: "Gabi",
    printed: &[own(Stat::OpposingNoDodgeFirstRound, 1, &[])],
    ..VAMP
};

/// "Sabbat: While /Zizi/ is in your ready region, Viri gets +1 strength.
/// Budapest circle. Sterile."
pub static VIRI: VampireDef = VampireDef {
    name: "Viri",
    printed: &[own(Stat::Strength, 1, &[R::OwnReadyNamed("Zizi")])],
    ..VAMP
};

/// "Sabbat: If /Viri/ is in your ready region, Zizi can lock to unlock
/// another Blood Brother of the same circle. Budapest circle. Sterile."
/// Any time she is unlocked, a minion attempting to block unlocked too
/// (LSJ 20010702).
pub static ZIZI: VampireDef = VampireDef {
    name: "Zizi",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetLocked,
                R::TargetSameCircle { sanguinus: false },
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::HostReady, R::HostUnlocked, R::OwnReadyNamed("Viri")],
            &[Effect::LockHost, Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat: Cards requiring Sanguinus [san] cost Ági 1 fewer blood.
/// Budapest circle. Sterile."
pub static AGI: VampireDef = VampireDef {
    name: "Ági",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("san")],
    )],
    ..VAMP
};

// ---- Shadow Play, The Embrace, the Appolonius merge ------------------------
//
// Ignacio, Mustafa Rahman, Ramiro, Carter, Lolita, Mercy, Nicholas Chang,
// Remilliard, Ashlesha, Salbatore Bokkengro, Sasha Miklos, Sennuwy, Vedel
// Esbreno, Zip, Andrei Puxon and Ghivran Dalaal print no text.

/// "Sabbat Archbishop of Pittsburgh: After resolution of any political
/// action, if Alvaro abstained (even in torpor), he can gain 2 blood. +1
/// bleed." No vote or ballot standing, title or not (LSJ 20010526); read
/// after the referendum.
pub static ALVARO: VampireDef = VampireDef {
    name: "Alvaro, The Scion of Angelica",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::BloodIfAbstained, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Monçada cannot block. Actions directed at him cost 1
/// additional pool. If he is ready during your discard phase, you can
/// unlock another ready Lasombra." His own Methuselah's actions at him are
/// undirected, untaxed (LSJ 20030214-2); the pool paid as the action
/// resolves, with its cost.
pub static AMBROSIO: VampireDef = VampireDef {
    name: "Ambrosio Luis Monçada, Plenipotentiary",
    printed: &[
        own(Stat::CannotBlock, 1, &[]),
        own(Stat::DirectedAtCostsPool, 1, &[]),
    ],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::TargetVampire,
                R::Controlled,
                R::ActorReady,
                R::TargetLocked,
                R::TargetClan("Lasombra"),
                R::OtherThanActor,
            ],
        }),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Atlanta: If Antonio performs a political action
/// whose referendum passes, he can unlock during the discard phase." That
/// turn's discard phase.
pub static ANTONIO_DELGADO: VampireDef = VampireDef {
    name: "Antonio Delgado",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorPassedReferendumThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of New York: Once each turn, Francisco can burn 1
/// blood to get +1 bleed for the current action." His own bleed, before
/// resolution (ANK 20231124, LSJ 19970718).
pub static FRANCISCO_DOMINGO_DE_POLONIA: VampireDef = VampireDef {
    name: "Francisco Domingo de Polonia",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Sabbat priscus: Gratiano gets +1 ballot. +1 bleed." Still his ballot
/// with the title lost or changed (LSJ 20040519), cast with his votes on
/// one side (RBK gaining-votes, LSJ 20051113-2).
pub static GRATIANO: VampireDef = VampireDef {
    name: "Gratiano",
    printed: &[own(Stat::Ballots, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: During an action, Angelica can discard X master cards
/// to get +X intercept." Once each action, as she needs intercept — more
/// than she needs allowed (LSJ 20010111) —, the cards discarded at once
/// (LSJ 19981005).
pub static ANGELICA: VampireDef = VampireDef {
    name: "Angelica, The Canonicus",
    abilities: &[ModeDef {
        terms: Some(Terms::DiscardAny {
            of: CardFilter::Type(CardType::Master),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::HostAttempting, R::InterceptNeeded],
            &[Effect::AddInterceptX],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: Ayelea may give you control of a Tremere antitribu
/// until the end of your next turn as a Ⓓ action." Another Methuselah's,
/// as it is (rules-qa 69.3), back at the end of her controller's next turn.
pub static AYELEA: VampireDef = VampireDef {
    name: "Ayelea, The Manipulator",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::TargetVampire,
                R::NotControlled,
                R::TargetClan("Tremere antitribu"),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TakeControlOfTargetUntilNextTurn,
        ],
    )],
    ..VAMP
};

/// "Independent: Bleed actions cost Marciana 1 additional blood. During an
/// action, you can lock her and choose a non-Sabbat vampire to allow that
/// vampire to burn 1 blood to get +1 intercept." Herself too, though she
/// is locked then (LSJ 20100527); the chosen vampire's burn available all
/// the action (LSJ 20100604-2, LSJ 20100611), once (rules-qa 79.2); in
/// torpor too (LSJ 20010813-2).
pub static MARCIANA_GIOVANNI: VampireDef = VampireDef {
    name: "Marciana Giovanni, Investigator",
    printed: &[own(Stat::ActionCost, 1, &[R::IsBleed])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::TargetVampire, R::TargetSectNot(Sect::Sabbat)],
        }),
        limit: Some(Limit::PerAction),
        // Any action: her Methuselah's own or another's.
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostUnlocked],
            &[Effect::LockHost, Effect::TargetBurnsBloodForIntercept],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Cards requiring Obtenebration [obt] cost
/// Montano 1 fewer blood. During an action, he can burn 1 blood to give a
/// minion you control +1 stealth. +1 bleed." Locked or in torpor too (ANK
/// 20220705, LSJ 20100705); the acting minion's stealth, when needed, once
/// in an action (as Abderrahim's).
pub static MONTANO: VampireDef = VampireDef {
    name: "Montano",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("obt")]),
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::OwnActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Sabbat: Royce gets -1 stealth when bleeding."
pub static ROYCE: VampireDef = VampireDef {
    name: "Royce",
    printed: &[own(Stat::Stealth, -1, &[R::IsBleed])],
    ..VAMP
};

/// "Sabbat: +1 stealth."
pub static JOST_WERNER: VampireDef = VampireDef {
    name: "Jost Werner",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Camarilla: Zöe does not get the usual +1 stealth when hunting." The
/// rulebook hunt's +1: a card's hunt has no usual +1, its own stealth
/// stands (Loki's Gift, Week of Nightmares; rules-qa 72.2).
pub static ZOE: VampireDef = VampireDef {
    name: "Zöe",
    printed: &[own(Stat::Stealth, -1, &[R::RulebookHunt])],
    ..VAMP
};

/// "Sabbat: Anka can enter combat with a Lasombra as a Ⓓ action."
pub static ANKA: VampireDef = VampireDef {
    name: "Anka, Priestess of Thorns",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Lasombra"),
    ])],
    ..VAMP
};

/// "Independent: Lázár can move 1 blood from a crypt card in your prey's
/// uncontrolled region to a vampire in your uncontrolled region as a Ⓓ
/// action." Not with none in his controller's (LSJ 19990215); both named
/// as the action is announced (rules-qa default readings), re-checked as it
/// resolves.
pub static LAZAR_DOBRESCU: VampireDef = VampireDef {
    name: "Lázár Dobrescu",
    abilities: &[ModeDef {
        requires: &[
            R::OwnUncontrolledVampire,
            R::PreyUncontrolledHasBlood { transfers: false },
        ],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::TargetPrey, R::NotSelf],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PreySlotToOwnSlot,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: If Spleen is blocked by an older vampire, he burns 1 blood
/// before block resolution." Older: of greater capacity (rulebook).
pub static SPLEEN: VampireDef = VampireDef {
    name: "Spleen, Georgio Gutterpunk",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[R::BlockedByOlder],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Independent: Khalil gets +1 stealth during diablerie actions."
pub static KHALIL_RAVANA: VampireDef = VampireDef {
    name: "Khalil Ravana",
    printed: &[own(Stat::Stealth, 1, &[R::IsDiablerie])],
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static RICHTER: VampireDef = VampireDef {
    name: "Richter, The Templar of Du Mont",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: Appolonius gets one optional press each combat. +1
/// bleed."
pub static APPOLONIUS: VampireDef = VampireDef {
    name: "Appolonius",
    printed: &[own(Stat::CombatPress, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "+1 bleed for each titled vampire controlled by the target Methuselah":
/// in torpor too, read live.
const APPOLONIUS_TITLED_BLEED: Printed = Printed {
    stat: Stat::Bleed,
    n: 1,
    to: PrintedTo::Itself,
    per: Per::TitledOfTarget,
    requires: &[],
};

/// "Anarch: Appolonius gets +1 bleed for each titled vampire controlled by
/// the target Methuselah. [MERGED] Baron of London: Appolonius can enter
/// combat with a minion as a Ⓓ action." Unmerged, the [MERGED] text does
/// nothing (`APPOLONIUS_MERGED`).
pub static APPOLONIUS_ADV: VampireDef = VampireDef {
    name: "Appolonius",
    adv: true,
    printed: &[APPOLONIUS_TITLED_BLEED],
    ..VAMP
};

/// Merged Appolonius (rulebook "Advanced"): the base card's optional press
/// and +1 bleed, the advanced card's titled bleed, its [MERGED] rush and
/// title (Baron of London, `CryptCard::merged_title`); Anarch, the advanced
/// card's sect taking precedence.
pub static APPOLONIUS_MERGED: VampireDef = VampireDef {
    name: "Appolonius",
    adv: true,
    printed: &[
        own(Stat::CombatPress, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        APPOLONIUS_TITLED_BLEED,
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// Merged vampires (rulebook "Advanced"): the base card's text and the
/// advanced card's in full, its [MERGED] clauses with them — the
/// definition `cards::vampire_of` reads for a merged vampire.
pub static MERGED: [&VampireDef; 65] = [
    &APPOLONIUS_MERGED,
    &HELENA_MERGED,
    &XAVIAR_MERGED,
    &CLAUDIO_SEVERINO_MERGED,
    &CESEWAYO_MERGED,
    &BECKETT_MERGED,
    &RAMONA_MERGED,
    &DANIELLE_DIRON_MERGED,
    &BRUNHILDE_MERGED,
    &QUENTIN_KING_III_MERGED,
    &LUCITA_MERGED,
    &MARCUS_VITEL_MERGED,
    &ALFRED_BENEZRI_MERGED,
    &THEO_BELL_MERGED,
    &THEO_BELL_G6_MERGED,
    &BOSS_CALLIHAN_MERGED,
    &MALDAVIS_MERGED,
    &SUNDOWN_MERGED,
    &SASCHA_VYKOS_MERGED,
    &LOUIS_FORTIER_MERGED,
    &GENGIS_MERGED,
    &MARGUERITE_FOCCART_MERGED,
    &KARSH_MERGED,
    &MENELE_MERGED,
    &TEGYRIUS_MERGED,
    &NERGAL_MERGED,
    &REVEREND_ADAMS_MERGED,
    &BULSCU_MERGED,
    &ALAN_SOVEREIGN_MERGED,
    &DR_JULIUS_SUTPHEN_MERGED,
    &MELINDA_GALBRAITH_MERGED,
    &JIBADE_EL_BAHRAWI_MERGED,
    &KAMIRI_WA_ITHERERO_MERGED,
    &BATSHEVA_MERGED,
    &LAZARUS_MERGED,
    &MASIKA_MERGED,
    &MARIA_STONE_MERGED,
    &PETANIQUA_MERGED,
    &TUSK_MERGED,
    &VALERIUS_MAIOR_MERGED,
    &ZACK_NORTH_MERGED,
    &COUNT_GERMAINE_MERGED,
    &DANCIN_DANA_MERGED,
    // Round 34: Black Hand and Camarilla Edition
    &GORATRIX_MERGED,
    &HANNIBAL_MERGED,
    &SEBASTIEN_GOULET_MERGED,
    &YAZID_TAMARI_MERGED,
    &YONG_SUN_MERGED,
    &JAN_PIETERZOON_MERGED,
    &JAVIER_MONTOYA_MERGED,
    // Round 35: Bloodlines and Final Nights
    &FEROX_THE_ROCK_LORD_MERGED,
    &ENZO_GIOVANNI_MERGED,
    &KEMINTIRI_MERGED,
    &AL_ASHRAD_MERGED,
    &AMBROGINO_GIOVANNI_MERGED,
    &IVAN_KRENYENKO_MERGED,
    &JACK_DAWSON_MERGED,
    &TARIQ_MERGED,
    &TEGYRIUS_G2_MERGED,
    &NEFERTITI_MERGED,
    &SARRASINE_MERGED,
    // Round 36: the 1994–2000 sets
    &DOMINIQUE_MERGED,
    &DYLAN_MERGED,
    &LAMBACH_MERGED,
    &SELA_MERGED,
];

// ---- Round 10: the 2025-2026 TWDA decks ------------------------------------
//
// Stavros prints no text ("Sabbat priscus.").

/// "Camarilla primogen: While Annabelle is locked, other Toreador you
/// control get +1 stealth." In torpor too (LSJ 20011022): a locked
/// Annabelle in torpor still gives it.
pub static ANNABELLE_TRIABELL: VampireDef = VampireDef {
    name: "Annabelle Triabell",
    group: Some(6),
    printed: &[Printed {
        stat: Stat::Stealth,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[R::HostLocked, R::ActorClan("Toreador")],
    }],
    ..VAMP
};

/// "Sabbat priscus: Genevieve gets one additional vote during each political
/// action." Cast with her ballot, on the same side (LSJ 20051113-2): her
/// votes and ballot go in one cast.
pub static GENEVIEVE: VampireDef = VampireDef {
    name: "Genevieve",
    printed: &[own(Stat::Votes, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Selina gets +1 stealth during political actions."
pub static DARK_SELINA: VampireDef = VampireDef {
    name: "Dark Selina",
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Sabbat bishop: Drozodny can move a political action card from your ash
/// heap to your hand as a +1 stealth action (discard down afterward)." The
/// card named as the action is declared (LSJ 20010627); a copy still there
/// moves on success.
pub static DROZODNY: VampireDef = VampireDef {
    name: "Drozodny",
    abilities: &[ModeDef {
        requires: &[R::OwnAshHas(CardFilter::Type(CardType::PoliticalAction))],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AshCardOfToHand(CardFilter::Type(CardType::PoliticalAction)),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Ventrue Inner Circle: Any vampire contesting Hardestadt's
/// title must yield during their unlock phase. +1 bleed. +2 strength." Not
/// Hardestadt himself (Rafael de Corazon's shape).
pub static HARDESTADT: VampireDef = VampireDef {
    name: "Hardestadt",
    printed: &[
        own(Stat::RivalsYieldTitle, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Rome: If your prey has more pool than you,
/// Malabranca may move 1 counter from your prey's pool to yours as a +1
/// stealth Ⓓ action." The condition read as the action is declared and
/// again as it resolves (a target filter).
pub static MALABRANCA: VampireDef = VampireDef {
    name: "Malabranca",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::TargetPrey, R::NotSelf, R::TargetPoolMoreThanYours],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealPoolFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla Tremere Justicar: Once each turn after a combat involving Ian
/// ends, he can unlock if the opposing minion is not ready. +1 intercept."
/// Monster's shape, without its blood: after the combat, among the
/// after-combat effects; "each turn": each player's (ANK 20180719-4).
pub static IAN_CARFAX: VampireDef = VampireDef {
    name: "Ian Carfax",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[ability(
        &[Window::ActionAfterCombat],
        Actor::Host,
        &[R::HostCombatOpponentNotReady, R::HostLocked],
        Limit::PerTurn,
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Camarilla: While Victoria is ready, you can discard 1 card during a
/// bleed action to give an acting Assamite +1 bleed. +1 bleed." Before
/// the bleed resolves (ANK 20231124, LSJ 19970718); an acting Banu Haqim
/// (the clan's V5 name), any Methuselah's — the text names no controller;
/// once each action (rules-qa 6.6, Larissa Moreira's shape).
pub static VICTORIA_ASH_G7: VampireDef = VampireDef {
    name: "Victoria Ash",
    group: Some(7),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostReady, R::IsBleed, R::ActingClan("Banu Haqim")],
            &[bleed(1, false)],
        )
    }],
    ..VAMP
};

// ---- Round 11: the 2025-2026 TWDA decks ------------------------------------
//
// Nichodemus ("Camarilla."), Lachlan, Noddist ("Sabbat Archbishop of
// Chicago.") and Jessica G2 ("Sabbat bishop.") print no text.

/// "Camarilla primogen: Gustaphe can enter combat with a minion controlled
/// by your predator or prey as a Ⓓ action."
pub static GUSTAPHE_BRUNNELLE: VampireDef = VampireDef {
    name: "Gustaphe Brunnelle",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Sabbat priscus: If Venere is in torpor during your unlock phase, he
/// may burn 1 blood to move to your ready region."
pub static VENERE_CARBONI: VampireDef = VampireDef {
    name: "Venere Carboni",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostInTorpor, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::HostLeavesTorpor],
    )],
    ..VAMP
};

/// "Independent: While Nergal is acting, reaction cards cost +1 blood.
/// During an action, he can burn 1 blood to get +1 stealth. Infernal."
/// (Advanced.) A card of two types costs more only played as a reaction
/// (PIB 20150924-2). The stealth when needed, once each action (rules-qa
/// 6.6, 79.1).
pub static NERGAL_ADV: VampireDef = VampireDef {
    name: "Nergal",
    adv: true,
    printed: &[Printed {
        stat: Stat::BloodCostMore,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::PlayedAsReaction, R::SourceActing],
    }],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Camarilla Nosferatu Inner Circle: You can use a discard phase action to
/// discard 1 card at random from your predator or prey's hand. +1 bleed. +1
/// stealth." Each discard phase action a use (ANK 20190725); the hand
/// drawn back up. In torpor too (no "if ready").
pub static JOSEF_VON_BAUREN: VampireDef = VampireDef {
    name: "Josef von Bauren",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::Stealth, 1, &[])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::TargetPredatorOrPrey],
        }),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::DiscardPhaseActionLeft],
            &[
                Effect::SpendDiscardPhaseAction,
                Effect::TargetSeatDiscardsAtRandom(1),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Tremere Justicar: Gabrielle can steal 2 blood or life
/// (becoming blood) from a ready minion as a +1 stealth Ⓓ action." An ally
/// left with no life burns; undirected on her own Methuselah's minion.
pub static GABRIELLE_DI_RIGHETTI: VampireDef = VampireDef {
    name: "Gabrielle di Righetti",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::ActorReady]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodFromTarget(2),
        ],
    )],
    ..VAMP
};

/// "Camarilla: The controller of the minion in combat with Harold plays
/// with an open hand." Read as the combat goes.
pub static HAROLD_TANNER: VampireDef = VampireDef {
    name: "Harold Tanner",
    printed: &[own(Stat::OpponentOpenHandInCombat, 1, &[])],
    ..VAMP
};

/// "Independent: During another Methuselah's discard phase, you can discard
/// one card (draw up afterward). Vampires must burn 1 blood to attempt to
/// block Giotto. Infernal." The discard in that phase's rotation, once; the
/// toll an ally does not pay; in torpor too (LSJ 20011022).
pub static GIOTTO_VERDUCCI: VampireDef = VampireDef {
    name: "Giotto Verducci",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorVampire],
    }],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(&[Window::OthersDiscardPhase], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Camarilla Malkavian Inner Circle: During each other Methuselah's unlock
/// phase, if Leandro is ready, that Methuselah chooses either to burn 1
/// pool or to lose all transfers during his or her next influence phase.
/// +2 bleed." A mandatory choice, no default (LSJ 20021210-1); with no
/// transfers, other effects adding blood to uncontrolled vampires stay
/// usable (LSJ 20100527).
pub static LEANDRO: VampireDef = VampireDef {
    name: "Leandro",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Others,
        requires: &[R::HostReady],
        effects: &[Effect::BurnPoolOrNoTransfers(1)],
    }],
    ..VAMP
};

// ---- Round 12: the next 2025-2026 TWDA decks -------------------------------
//
// Readings in rules-qa Batch 74. Omer ("Independent: Blood cursed.") and
// Ermenegildo, The Rake ("Sabbat: Black Hand.") carry generated traits
// only (`CryptCard::blood_cursed`, `CryptCard::black_hand`).

/// "Sabbat: Alessandro gets +1 strength in combat with a Lasombra."
pub static ALESSANDRO_GARCIA: VampireDef = VampireDef {
    name: "Alessandro Garcia",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Lasombra")])],
    ..VAMP
};

/// "Sabbat: Laika can burn 1 blood to strike: 2R damage." The blood paid
/// as the strike is chosen.
pub static LAIKA: VampireDef = VampireDef {
    name: "Laika",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            }),
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Guatemala City: Xipe can steal an ally or
/// retainer as a +1 stealth Ⓓ action that costs 1 blood. +1 strength."
/// Requirements do not apply to a card taken in play (TOM 19960226-1).
pub static XIPE_TOTEC: VampireDef = VampireDef {
    name: "Xipe Totec",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[
        ModeDef {
            requires: &[R::ActorBloodAtLeast(1)],
            ..printed_action(
                target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayBlood(1),
                    Effect::AddStealth(1),
                    Effect::StealTargetAlly,
                ],
            )
        },
        ModeDef {
            requires: &[R::ActorBloodAtLeast(1)],
            ..printed_action(
                target(
                    TargetKind::Card,
                    &[
                        R::TargetCard(CardFilter::Type(CardType::Retainer)),
                        R::NotHost,
                        R::NotControlled,
                        R::ActorMayHoldTarget,
                    ],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayBlood(1),
                    Effect::AddStealth(1),
                    Effect::StealTargetCard,
                ],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat: Luc gets +1 stealth during diablerie actions. He can give you
/// +3 hand size until your next unlock phase as a +1 stealth action."
pub static LUC: VampireDef = VampireDef {
    name: "Luc",
    printed: &[own(Stat::Stealth, 1, &[R::IsDiablerie])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::HandSizeUntilUnlock(3),
        ],
    )],
    ..VAMP
};

/// "Independent. 1 vote (titled): During a bleed action, Thucimia can give
/// you -2 hand size until your next unlock phase to get +1 bleed. Blood
/// cursed. +1 hand size." Once each bleed action (rules-digest D7), before
/// its resolution (ANK 20231124, LSJ 19970718).
pub static THUCIMIA: VampireDef = VampireDef {
    name: "Thucimia",
    printed: &[own(Stat::HandSize, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[Effect::HandSizeUntilUnlock(-2), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Independent: During a combat, Asguresh can cancel a combat card played
/// by the opposing minion as it is played, and its cost is not paid.
/// Scarce." Once each combat (rules-digest D7). A canceled strike is chosen
/// again; a canceled limited effect leaves the limit unspent (LSJ
/// 20100206, LSJ 20030224); its "do not replace until" lapses (LSJ
/// 20011023); a card played from the hand the normal way only (RTR
/// 20001020).
pub static ASGURESH: VampireDef = VampireDef {
    name: "Asguresh",
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[R::PlayedCombatByOpponent],
            &[Effect::CancelPlayed { refund: true }],
        )
    }],
    ..VAMP
};

/// "Laibon: Adhiambo gets +1 stealth during actions to equip with a weapon
/// card from your hand and actions to enter combat with a minion."
pub static ADHIAMBO: VampireDef = VampireDef {
    name: "Adhiambo",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsEquipWeaponFromHand]),
        own(Stat::Stealth, 1, &[R::ActionEntersCombat]),
    ],
    ..VAMP
};

/// "Camarilla: In a referendum, Tyler gets +1 vote after a Methuselah burns
/// the Edge for a vote. He cannot block Nosferatu."
pub static TYLER_MCGILL: VampireDef = VampireDef {
    name: "Tyler McGill",
    printed: &[
        own(Stat::VotesAfterEdgeBurned, 1, &[]),
        own(Stat::CannotBlock, 1, &[R::OpponentClan("Nosferatu")]),
    ],
    ..VAMP
};

/// "Independent: Damage Baali inflict on Saulot is reduced to 0. During your
/// unlock phase, you can move 2 blood from him to a vampire in play or in
/// your uncontrolled region. Scarce. +1 bleed. +1 strength." Once each
/// unlock phase (rules-digest D7), a vampire in torpor too.
pub static SAULOT_THE_WANDERER: VampireDef = VampireDef {
    name: "Saulot, The Wanderer",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
        own(Stat::NoDamageFromOpponent, 1, &[R::OpponentClan("Baali")]),
    ],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire, R::OtherThanActor]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(2)],
                &[Effect::HostBloodToTarget(2)],
            )
        },
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(2)],
                &[Effect::HostBloodToUncontrolledTarget(2)],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat: After Paulo enters play during your influence phase, you can
/// move 1 blood from him to a Lasombra in your uncontrolled region." As
/// Erlik's distribution, up to 1.
pub static PAULO_DE_CASTILLE: VampireDef = VampireDef {
    name: "Paulo de Castille",
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DistributeToUncontrolled {
            n: 1,
            clan: "Lasombra",
        }],
    }],
    ..VAMP
};

/// "Sabbat: Leila can change the sect of an Anarch with no blood to Sabbat
/// as a +1 stealth Ⓓ action." The target re-checked as the action resolves
/// (rules-digest D1).
pub static LEILA_MONROE: VampireDef = VampireDef {
    name: "Leila Monroe",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetAnarch, R::BloodAtMost(0)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::TargetBecomesSect(Sect::Sabbat),
        ],
    )],
    ..VAMP
};

/// "Sabbat: If Mateusz is Sabbat and not Black Hand, he can become Black
/// Hand as a +1 stealth action that costs 1 blood." A trait, not a title,
/// kept if he changes sect (LSJ 20070322, ANK 20180807).
pub static MATEUSZ_KAZIMIRSKI: VampireDef = VampireDef {
    name: "Mateusz Kazimirski, Biker of Blood",
    abilities: &[ModeDef {
        requires: &[
            R::ActorSectIn(&[Sect::Sabbat]),
            R::ActorNotBlackHand,
            R::ActorBloodAtLeast(1),
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(1),
                Effect::AddStealth(1),
                Effect::ActorBecomesBlackHand,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: During your master phase, Lucinde can burn
/// 1 blood to choose a vampire; this turn, Camarilla vampires you control
/// can enter combat with the chosen vampire as a Ⓓ action. +1 bleed." In
/// torpor too (LSJ 20011022); once each master phase (rules-digest D7).
pub static LUCINDE_G7: VampireDef = VampireDef {
    name: "Lucinde, Alastor",
    group: Some(7),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire]),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::ChooseTargetThisTurn],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetChosenByHostThisTurn,
                    R::NotControlled,
                    R::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[R::ActorVampire, R::ActorSectIn(&[Sect::Camarilla])],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
    ],
    ..VAMP
};

// ---- Round 13: the 2019-2024 products, set by set --------------------------

/// "Camarilla: Aidan gets 1 optional press each combat."
pub static AIDAN_LYLE: VampireDef = VampireDef {
    name: "Aidan Lyle",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Charles gets 1 optional press each combat."
pub static CHARLES_DELMARE: VampireDef = VampireDef {
    name: "Charles Delmare",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Chicago: Antón gets 1 optional maneuver during the
/// first round of combat."
pub static ANTON_DE_CONCEPCION: VampireDef = VampireDef {
    name: "Antón de Concepción",
    abilities: &[MANEUVER_FIRST_ROUND],
    ..VAMP
};

/// "Sabbat: After you replace a card requiring Vicissitude [vic] Duality
/// played, you can draw 1 additional card (discard down afterward)."
pub static DUALITY: VampireDef = VampireDef {
    name: "Duality",
    printed: &[own(
        Stat::ExtraDrawOnReplace,
        1,
        &[R::PlayedRequiresDiscipline("vic")],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your discard phase, Emily can burn the Edge
/// to unlock."
pub static EMILY_CARSON: VampireDef = VampireDef {
    name: "Emily Carson",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge, R::HostLocked],
        &[Effect::BurnEdge, Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat bishop: Rescuing a vampire from torpor costs Frondator 1 fewer
/// blood." The action's cost, whoever pays it (PIB 20110918, LSJ
/// 20020304-2).
pub static FRONDATOR: VampireDef = VampireDef {
    name: "Frondator",
    printed: &[own(Stat::RescueDiscount, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: You and Gem can play cards requiring a Ventrue as if
/// she were a Ventrue." Played normally only (LSJ 20050119); for the card's
/// own effects (LSJ 20050526), as Lady Scarlett Churchill.
pub static GEM_GHASTLY: VampireDef = VampireDef {
    name: "Gem Ghastly",
    plays_as: Some(PlaysAs {
        clans: &["Ventrue"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Camarilla: Jeremy can bleed with +1 bleed as a Ⓓ action."
pub static JEREMY_WIX_WYZCHOVSKY: VampireDef = VampireDef {
    name: "Jeremy \"Wix\" Wyzchovsky",
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
    )],
    ..VAMP
};

/// "Camarilla: During the polling step of a political action, Kateline can
/// burn 1 blood to force a non-acting vampire to abstain." Once each
/// referendum, locked or in torpor too (ANK 20220705, LSJ 20100705); the
/// abstention cancels the votes and ballots cast (LSJ 20100311), a
/// priscus's too (LSJ 19971001).
pub static KATELINE_NADASDY: VampireDef = VampireDef {
    name: "Kateline Nadasdy",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::NotAbstaining, R::TargetNotActing],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::PollingStep, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Abstain {
                    lock: false,
                    burn: 0,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: L'Épuisette gets +1 bleed against a Methuselah who controls a
/// ready Toreador."
pub static L_EPUISETTE: VampireDef = VampireDef {
    name: "L'Épuisette",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Toreador"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Philadelphia: Once each round of combat after the
/// first, Luca can strike: 2R damage."
pub static LUCA_ITALICUS: VampireDef = VampireDef {
    name: "Luca Italicus",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::NotFirstRound],
        Limit::PerRound,
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..VAMP
};

/// "Camarilla Prince of Brussels: During your unlock phase, you may move 1
/// blood from Nikolaus to any Nosferatu in your uncontrolled region."
pub static NIKOLAUS_VERMEULEN_G2: VampireDef = VampireDef {
    name: "Nikolaus Vermeulen",
    group: Some(2),
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[R::TargetClan("Nosferatu")]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToUncontrolledTarget(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Brussels: During your influence phase, you can burn
/// the Edge to add 1 blood to a Nosferatu in your uncontrolled region." In
/// torpor too (LSJ 20011022).
pub static NIKOLAUS_VERMEULEN_G6: VampireDef = VampireDef {
    name: "Nikolaus Vermeulen",
    group: Some(6),
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[R::TargetClan("Nosferatu")]),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[R::HasEdge],
            &[Effect::BurnEdge, Effect::BloodToUncontrolledTarget(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Cleveland: Selma gets +1 intercept when attempting
/// to block a Nosferatu vampire."
pub static SELMA_THE_REPUGNANT: VampireDef = VampireDef {
    name: "Selma the Repugnant",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Nosferatu")])],
    ..VAMP
};

/// "Sabbat Archbishop of Dublin: Combat cards requiring Fortitude [for] cost
/// Una 1 fewer blood."
pub static UNA: VampireDef = VampireDef {
    name: "Una",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedAsCombat, R::PlayedRequiresDiscipline("for")],
    )],
    ..VAMP
};

/// "Sabbat priscus: Once each round, Lady Vadislava can burn 1 blood to make
/// the damage from her hand strikes aggravated that round." Before the
/// strikes resolve, after both are chosen too (RTR 19960112).
pub static LADY_VADISLAVA: VampireDef = VampireDef {
    name: "Lady Vadislava",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat priscus: Leopold can strike, ranged: steal 2 blood or life
/// (becoming blood)."
pub static LORD_LEOPOLD_VALDEMAR: VampireDef = VampireDef {
    name: "Lord Leopold Valdemar",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::StealBlood {
            n: 2,
            ranged: true,
        })],
    )],
    ..VAMP
};

/// "Camarilla: While Grimgroth is ready, mage allies cost Tremere you control
/// 2 fewer pool to recruit. +2 bleed." Himself and the other Tremere.
pub static GRIMGROTH: VampireDef = VampireDef {
    name: "Grimgroth",
    printed: &[
        own(
            Stat::PoolCostOff,
            2,
            &[
                R::ThisVampireReady,
                R::PlayedCard(CardFilter::Labeled(CardType::Ally, Label::Mage)),
            ],
        ),
        Printed {
            stat: Stat::PoolCostOff,
            n: 2,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorClan("Tremere"),
                R::PlayedCard(CardFilter::Labeled(CardType::Ally, Label::Mage)),
            ],
        },
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Dublin: During your minion phase, Dónal can burn 1
/// blood to unlock." In torpor too (LSJ 20011022); once in the phase (the
/// "during" template, rules-qa 58.7).
pub static DONAL_OCONNOR_G6: VampireDef = VampireDef {
    name: "Dónal O'Connor",
    group: Some(6),
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Istanbul: Combat cards requiring Serpentis [ser]
/// cost Followers of Set an additional blood when in combat with Murat."
/// The Ministry, the clan's V5 name (rules-digest §1).
pub static MURAT: VampireDef = VampireDef {
    name: "Murat",
    printed: &[Printed {
        stat: Stat::BloodCostMore,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[
            R::ActorClan("Ministry"),
            R::PlayedAsCombat,
            R::PlayedRequiresDiscipline("ser"),
        ],
    }],
    ..VAMP
};

/// "Independent: Bela cannot perform political actions. -1 stealth."
pub static BELA: VampireDef = VampireDef {
    name: "Bela",
    printed: &[
        own(Stat::NoPoliticalActions, 1, &[]),
        own(Stat::Stealth, -1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Geneva: Troius cannot cast votes or ballots against
/// blood hunt referendums. +1 strength."
pub static TROIUS: VampireDef = VampireDef {
    name: "Troius",
    printed: &[
        own(Stat::NoVotesAgainstBloodHunt, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Nosferatu Justicar: Molly gets +1 vote and +1 bleed if your
/// prey controls a non-Camarilla vampire. +1 strength." Read live; one in
/// torpor counts ("controls").
pub static MOLLY_MACDONALD: VampireDef = VampireDef {
    name: "Molly MacDonald",
    printed: &[
        own(
            Stat::Votes,
            1,
            &[R::PreyControlsVampireNotOfSect(Sect::Camarilla)],
        ),
        own(
            Stat::Bleed,
            1,
            &[R::PreyControlsVampireNotOfSect(Sect::Camarilla)],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Montreal: Carolina is immune to damage from allies
/// and retainers." An ally's strikes and the retainers' damage in combat;
/// immune: none lands (LSJ 20010627), inflicted but never successfully
/// (rules-qa 116.138).
pub static CAROLINA_VALEZ: VampireDef = VampireDef {
    name: "Carolina Vález",
    printed: &[
        own(Stat::DamageImmuneFromOpponent, 1, &[R::OpponentAlly]),
        own(Stat::NoRetainerDamage, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Tzimisce get -1 intercept against Rutor."
pub static RUTOR: VampireDef = VampireDef {
    name: "Rutor",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentClan("Tzimisce")],
    )],
    ..VAMP
};

/// "Camarilla Prince of Prague: Contesting a title costs Vasily +1 blood
/// unless you have the Edge."
pub static VASILY: VampireDef = VampireDef {
    name: "Vasily",
    printed: &[own(Stat::TitleContestToll, 1, &[R::NoEdge])],
    ..VAMP
};

/// "Camarilla: While João has no title, he cannot block titled vampires. He
/// gets +1 stealth during actions to put vampires in play." The Embrace,
/// Childe of the Revolution (`Effect::BecomesVampire`).
pub static JOAO_BILE: VampireDef = VampireDef {
    name: "João Bilé",
    printed: &[
        own(Stat::CannotBlock, 1, &[R::ActorUntitled, R::OpponentTitled]),
        own(Stat::Stealth, 1, &[R::ActionPutsVampireInPlay]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Burn 1 pool after Thomas goes to torpor."
pub static THOMAS_DE_LUTRIUS: VampireDef = VampireDef {
    name: "Thomas De Lutrius",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla Prince of New York: You can move an action card Epikasta
/// played from your ash heap to your library after resolution (shuffle
/// afterward)." Her own action's card, bound for the ash heap as the
/// action ends: sent to the library instead.
pub static EPIKASTA_RIGATOS: VampireDef = VampireDef {
    name: "Epikasta Rigatos",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::OwnActionCardToAsh],
            &[Effect::ActionCardToLibraryShuffled],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of New York: If Calebros is the Prince of New York, any
/// older Camarilla vampire controlled by another Methuselah can steal the
/// title from him as a Ⓓ action that Calebros cannot block." The title he
/// holds, read live; an action requiring a Camarilla vampire (LSJ
/// 20080604), directed at his controller.
pub static CALEBROS: VampireDef = VampireDef {
    name: "Calebros, The Martyr",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::OtherMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Camarilla])],
        target: target(
            TargetKind::Minion,
            &[
                R::TargetIsHost,
                R::NotControlled,
                R::Younger,
                R::TargetTitle(Title::Prince("New York")),
            ],
        ),
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetCannotBlock,
            Effect::StealTargetTitle,
        ],
    }],
    ..VAMP
};

/// "Sabbat: Morrow can put 1 graft counter on an ally as a Ⓓ action. An
/// ally with any graft counters gets -1 stealth. Black Hand." Any ally, his
/// controller's too; more counters, no more effect (LSJ 20070306). The -1
/// is his text's: while he is in play, torpor included.
pub static DR_MORROW: VampireDef = VampireDef {
    name: "Dr. Morrow, The Skindoctor",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: -1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::ActorGraftedAlly],
    }],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetAlly]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::GraftOnTarget,
        ],
    )],
    ..VAMP
};

static ZANE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[R::TargetVampire, R::TargetTitleIn(&[TitleClass::Prince])],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::CallerContestsChosenTitle,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla primogen: If Zane is not a prince, he can call a referendum
/// to receive (and contest) the title held by a prince as a +1 stealth
/// political action." The prince chosen as terms, any Methuselah's; not
/// called with no prince to choose (LSJ 20100129). Passed, Zane takes the
/// title and contests it with its holder (his primogen title lost: one
/// title).
pub static ZANE: VampireDef = VampireDef {
    name: "Zane",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[R::ActorTitleNotIn(&[TitleClass::Prince])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&ZANE_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// Mustafa's votes forced to one side by another Methuselah's older
/// Toreador, 1 blood moved to him.
const fn mustafa_force(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        windows: &[Window::Referendum],
        actor: Actor::OtherMethuselahsVampire,
        requires: &[
            R::PollingStep,
            R::ActorNotForcedYet,
            R::ActorClan("Toreador"),
            R::ActorOlderThanHost,
            R::ActorBloodAtLeast(1),
        ],
        target: target(TargetKind::Minion, &[R::TargetIsHost]),
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// "Camarilla Prince of Istanbul: During the polling step of a political
/// action, each older Toreador controlled by another Methuselah can move 1
/// blood from themselves to Mustafa to force him to cast his votes and
/// ballots as that Toreador's controller chooses." The side chosen with the
/// use; a cast of his turned; used again, the last use decides (LSJ
/// 20090304-2). Once each Toreador each polling step (D7), in torpor too
/// (D25); an abstaining Mustafa is not compelled (advanced rules
/// §3.7.6.3).
pub static MUSTAFA: VampireDef = VampireDef {
    name: "Mustafa, The Heir",
    abilities: &[
        mustafa_force(&[Effect::ActorBloodToTarget(1), Effect::CastTargetVotes(true)]),
        mustafa_force(&[
            Effect::ActorBloodToTarget(1),
            Effect::CastTargetVotes(false),
        ]),
    ],
    ..VAMP
};

// ---- Round 14: three sets completed, the TWDA greedy's steps 1-8 -----------

/// "Sabbat: Younger Camarilla vampires get -1 intercept against Aimery."
pub static AIMERY_METHUIN: VampireDef = VampireDef {
    name: "Aimery Methuin",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentYounger, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

const JULIUS_TOLL: Printed = Printed {
    stat: Stat::BlockToll,
    n: 1,
    to: PrintedTo::Opponent,
    per: Per::One,
    requires: &[R::OpponentOlder],
};

/// "Sabbat bishop: Younger vampires must burn 1 blood to attempt to block
/// Julius." Mithras G6's toll (rules-qa 41.3, 42.4).
pub static DR_JULIUS_SUTPHEN: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    printed: &[JULIUS_TOLL],
    ..VAMP
};

/// "Sabbat Archbishop of Houston: +2 strength."
pub static LAZVERINUS: VampireDef = VampireDef {
    name: "Lazverinus, Thrall of Lambach",
    printed: &[own(Stat::Strength, 2, &[])],
    ..VAMP
};

/// "Sabbat: During an action, Alex can burn 1 blood to get +1 intercept."
/// Persia's shape; once each action (rules-qa 6.6, D7).
pub static ALEX_CAMILLE: VampireDef = VampireDef {
    name: "Alex Camille",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Independent: Cards requiring Obtenebration [obt] cost Badr 1 fewer
/// blood." The mode played (rules-qa 38.4).
pub static BADR: VampireDef = VampireDef {
    name: "Badr, Shadow of Granada",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("obt")],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, Carna can burn one of her
/// retainers to gain 2 blood. +1 intercept." Once each unlock phase
/// (rules-qa 6.6); from torpor too (D25).
pub static CARNA: VampireDef = VampireDef {
    name: "Carna, The Princess Witch",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Retainer)),
                R::TargetOnActor,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::BurnTargetCard, Effect::AddHostBlood(2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Claudio is ready, you can use a discard phase action to
/// discard a card requiring Blood Sorcery [tha] to gain 1 pool. [MERGED]
/// Claudio can burn 1 blood to get +1 stealth." (Advanced.) Ayse Dhanial's
/// shape. Unmerged, the [MERGED] text does nothing
/// (`CLAUDIO_SEVERINO_MERGED`).
pub static CLAUDIO_SEVERINO: VampireDef = VampireDef {
    name: "Claudio Severino",
    adv: true,
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::HostReady, R::DiscardPhaseActionLeft],
            &[Effect::SpendDiscardPhaseAction, Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Dan may take an action to allow you to go though your
/// library, find Giant's Blood, and take it into your hand (reshuffle
/// afterwards and discard to your maximum hand size)." Sakhar's search,
/// without stealth.
pub static DAN_MURDOCK: VampireDef = VampireDef {
    name: "Dan Murdock",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::SearchToHand {
                filter: CardFilter::Named("Giant's Blood"),
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Paris: Vampires must burn 1 blood to cast votes
/// and ballots against referendums called by De Sade." Alexander
/// Silverson's toll (rules-qa 41.3); the first cast only (ANK 20221019).
pub static DE_SADE: VampireDef = VampireDef {
    name: "De Sade",
    printed: &[Printed {
        stat: Stat::VoteAgainstToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat: Once each turn after combat involving Dan ends, Dan can burn 1
/// blood to unlock if the opposing minion is not ready." Monster's ability
/// (ANK 20230314); each player's turn (ANK 20180719-4).
pub static GOLD_PAN_DAN: VampireDef = VampireDef {
    name: "Gold Pan Dan",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[R::HostCombatOpponentNotReady, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBloodToUnlock],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: During your unlock phase, you may move 1 blood from
/// Kyle to any other controlled Sabbat vampire." Pavlo's shape; any
/// Methuselah's, "controlled" unaddressed (rules-qa 49.5); a torpid one too
/// (D28).
pub static KYLE_STRATHCONA: VampireDef = VampireDef {
    name: "Kyle Strathcona, Cardinal of Canada",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::NotHost,
                R::ActorSectIn(&[Sect::Sabbat]),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

const MASIKA_INTERCEPT: ModeDef = ModeDef {
    terms: Some(Terms::Discard {
        n: 1,
        of: CardFilter::Type(CardType::PoliticalAction),
    }),
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[R::YourAttemptNeedsIntercept],
        &[Effect::AttemptingIntercept(1)],
    )
};

/// "Camarilla primogen: Once each action, Masika can discard a political
/// action card to give a minion you control +1 intercept. [MERGED] Prince
/// of Lisbon." (Advanced.) London Evening Star's grant, for the action: her
/// controller's minion attempting to block, once it needs intercept (D15).
/// Unmerged, the [MERGED] title does nothing; merged: `MASIKA_MERGED`.
pub static MASIKA: VampireDef = VampireDef {
    name: "Masika",
    adv: true,
    abilities: &[MASIKA_INTERCEPT],
    ..VAMP
};

/// "Sabbat bishop: Once each political action, Quentin may burn 1 blood to
/// force a vampire to abstain (this can cancel that vampire's votes and
/// ballots)." Arishat's, in a political action's referendum only.
pub static QUENTIN: VampireDef = VampireDef {
    name: "Quentin",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::NotAbstaining]),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::PollingStep, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Abstain {
                    lock: false,
                    burn: 0,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Berlin: While Strohmann is acting, reaction cards
/// requiring Auspex [aus] cost 1 additional blood. +1 bleed." Nergal's
/// surcharge, on the [aus] mode played (rules-qa 38.4).
pub static STROHMANN: VampireDef = VampireDef {
    name: "Strohmann",
    printed: &[
        Printed {
            stat: Stat::BloodCostMore,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::PlayedAsReaction,
                R::SourceActing,
                R::PlayedRequiresDiscipline("aus"),
            ],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Damage inflicted on Selena by a werewolf is
/// aggravated." The werewolf's damage, read with her as its opponent.
pub static SELENA: VampireDef = VampireDef {
    name: "Selena",
    printed: &[Printed {
        stat: Stat::AggravatedDamage,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorSubtype(Label::Werewolf)],
    }],
    ..VAMP
};

/// "Camarilla: Martin gets -1 bleed when bleeding a Methuselah who controls
/// neither a ready Tremere nor a ready Tremere antitribu."
pub static MARTIN_FRANCKEL: VampireDef = VampireDef {
    name: "Martin Franckel",
    printed: &[own(
        Stat::Bleed,
        -1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Tremere", "Tremere antitribu"],
            not: true,
        }],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of London: During an action she performs, Mélusine
/// can burn 1 blood to give a younger blocking vampire -2 intercept."
/// Gwenllian Arwyn's shape (rules-qa 15.2); once each action (D7).
pub static MELUSINE_D_ANJOU: VampireDef = VampireDef {
    name: "Mélusine d'Anjou",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionBlockAttempt],
            Actor::Host,
            &[
                R::ActorActing,
                R::AttemptingYoungerVampire,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(-2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Mithras gets +2 votes. Once each action he performs, he can
/// burn 2 blood to cancel a reaction card as it is played by a younger
/// vampire, and its cost is not paid. +2 bleed. +1 strength." (Group 3.)
/// The cancel at once (LSJ 20061207); the card still played (ANK
/// 20190104), replaced normally (LSJ 20080630); a limited effect canceled
/// leaves the limit (LSJ 20030224).
pub static MITHRAS_G3: VampireDef = VampireDef {
    name: "Mithras",
    group: Some(3),
    printed: &[
        own(Stat::Votes, 2, &[]),
        own(Stat::Bleed, 2, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                R::ActorActing,
                R::HostBloodAtLeast(2),
                R::PlayedCardType(CardType::Reaction),
                R::PlayedByYoungerVampire,
            ],
            &[
                Effect::HostBurnBlood(2),
                Effect::CancelPlayed { refund: true },
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Cards requiring Vicissitude [vic] cost The Dracon -1 blood.
/// He inflicts +1 damage or steals 1 additional blood or life with ranged
/// strikes (even at close range). Flight [FLIGHT]. +1 bleed. +2 strength."
/// The added damage inherits the strike's (RTR 19970630); none on a strike
/// dealing none (RTR 19960221). Flight generated (rules-qa 84.37).
pub static THE_DRACON: VampireDef = VampireDef {
    name: "Dracon, The",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("vic")]),
        own(Stat::RangedStrikeDamage, 1, &[]),
        own(Stat::RangedStrikeSteal, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    ..VAMP
};

/// "Independent: Vlad uses and can play cards requiring a title or a sect
/// as if he had that required title or were of that required sect. +1
/// bleed." Treated so for all the card's effects (ANK 20201028: he can
/// Archon himself), its in-play actions requiring them included (PIB
/// 20150306); not for a card not requiring them (PIB 20150304: Powerbase:
/// Madrid), nor one played otherwise than from hand (LSJ 20050119: named
/// plays read no sect or title); no title votes in the referendum (ANK
/// 20231221); a title card's title on him dormant off its sect (ANK
/// 20190211).
pub static VLAD_TEPES: VampireDef = VampireDef {
    name: "Vlad Tepes",
    printed: &[
        own(Stat::MeetsSectAndTitleRequirements, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: As Andrew plays a card requiring Blood Sorcery [tha] (before
/// replacing the card), reveal the top card of your library. If it also
/// requires Blood Sorcery, the card played is canceled and Andrew burns 1
/// blood." Before any other cancel (LSJ 20100728, LSJ 20090213); the card
/// still played (ANK 20190104), its cost paid (RBK cancel-a-card), replaced
/// normally (LSJ 20080630); the revealed card requires every Discipline it
/// prints (LSJ 20011204-3).
pub static ANDREW_STUART: VampireDef = VampireDef {
    name: "Andrew Stuart",
    riders: &[Rider {
        hook: Hook::HostPlaysCard,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::RevealTopCancels {
            disc: "tha",
            burn: 1,
        }],
    }],
    ..VAMP
};

/// "Sabbat bishop: During a referendum, if Orlando is ready, your vampires'
/// votes are doubled when results are tallied, and other multipliers may
/// not be played on your vampires. +1 bleed." Read as it is tallied; the
/// bar is read through the doubling's stat (Hall of Hades' Court [TEM]:
/// `Requirement::MultiplierAllowedOnActing`).
pub static ORLANDO_ORIUNDUS: VampireDef = VampireDef {
    name: "Orlando Oriundus",
    printed: &[
        own(Stat::DoublesControllersVotes, 1, &[R::ThisVampireReady]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: During your turn, you can lock or unlock another ready Black
/// Hand vampire. Black Hand. +1 bleed. +1 strength." Alexandra's toggle,
/// once each turn (rules-qa 6.6); from torpor too (LSJ 20011022); any
/// Methuselah's; a locked blocker's attempt fails, unless woken (LSJ
/// 20010702).
pub static KARIF_AL_NUMAIR: VampireDef = VampireDef {
    name: "Karif al Numair",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::ActorReady,
                R::NotHost,
                R::TargetVampire,
                R::ActorBlackHand,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn],
            &[Effect::ToggleLockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your unlock phase, Gerald can burn 1 blood to make a
/// younger non-titled Sabbat vampire you control Black Hand. Black Hand.
/// Seraph." Once each unlock phase (rules-qa 6.6); Black Hand kept through
/// a sect change (LSJ 20070322, ANK 20180807); Seraph a generated trait
/// (Tattoo Signal reads it).
pub static GERALD_FITZGERALD: VampireDef = VampireDef {
    name: "Gerald FitzGerald",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetVampire,
                R::Younger,
                R::ActorSectIn(&[Sect::Sabbat]),
                R::ActorTitleNotIn(&[TitleClass::Any]),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::TargetBecomesBlackHand],
        )
    }],
    ..VAMP
};

/// "Sabbat priscus: Righteous gets +1 intercept against infernal minions and
/// +1 strength in combat with an infernal minion."
pub static RIGHTEOUS_ENDEAVOR: VampireDef = VampireDef {
    name: "Righteous Endeavor",
    printed: &[
        own(Stat::Intercept, 1, &[R::OpponentInfernal]),
        own(Stat::Strength, 1, &[R::OpponentInfernal]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Cairo: Suhailah gets +1 stealth on each of her
/// actions if your prey has a ready prince or justicar. +1 bleed." Read
/// live.
pub static SUHAILAH: VampireDef = VampireDef {
    name: "Suhailah",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[R::PreyControlsReadyTitled(&[
                TitleClass::Prince,
                TitleClass::Justicar,
            ])],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Synner-G can unlock after successfully equipping with an
/// electronic equipment from your hand." Keegan's shape; a fizzled equip
/// equipped nothing; an equip outside an action too (Pier 13; PIB
/// 20150105-2), in the phase it was made, once for each such equip.
pub static SYNNER_G: VampireDef = VampireDef {
    name: "Synner-G",
    abilities: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionNotFizzled,
                R::IsEquipLabeledFromHand(Label::Electronic),
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                R::EquippedOffActionLabeled(Label::Electronic),
                R::HostLocked,
            ],
            &[
                Effect::SpendOffActionEquip(Label::Electronic),
                Effect::UnlockActor,
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: Once each action, Paul can remove the top card of your
/// crypt from the game to get +1 intercept or +1 stealth." Abraham
/// DuSable's shape: stealth on his action, intercept on his block attempt,
/// each when needed (rules-qa 3.2).
pub static PAUL_CORDWOOD: VampireDef = VampireDef {
    name: "Paul Cordwood",
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::StealthNeeded, R::CryptNotEmpty],
                &[Effect::RemoveCryptTop, Effect::AddStealth(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Host,
                &[R::InterceptNeeded, R::CryptNotEmpty],
                &[Effect::RemoveCryptTop, Effect::AddIntercept(1)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla: Bulscu gets +1 stealth during actions directed at a location
/// or an equipment. +1 strength. [MERGED] Prince of Budapest." (Advanced.)
/// Merged: `BULSCU_MERGED`.
pub static BULSCU: VampireDef = VampireDef {
    name: "Bulscu",
    adv: true,
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[R::DirectedAtCard(&[
                CardFilter::Location,
                CardFilter::Type(CardType::Equipment),
            ])],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Other Methuselahs cannot play master cards targeting
/// Mimir. +1 bleed."
pub static MIMIR: VampireDef = VampireDef {
    name: "Mimir",
    printed: &[
        own(Stat::NoOthersMasterTargeting, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Bruce may burn a blood when he announces a political
/// action to prevent Camarilla vampires from casting votes or ballots in
/// the resulting referendum. +1 bleed."
pub static BRUCE_DE_GUY: VampireDef = VampireDef {
    name: "Bruce de Guy",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[R::ActorActing, R::IsPolitical, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::BarSectVotesInReferendum(Sect::Camarilla),
            ],
        )
    }],
    ..VAMP
};

/// "Anarch: Primogen get +1 vote in referendums called by Maldavis.
/// [MERGED] Baron of Chicago." (Advanced.) Any Methuselah's primogen.
/// Merged: `MALDAVIS_MERGED`.
pub static MALDAVIS: VampireDef = VampireDef {
    name: "Maldavis",
    adv: true,
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::SourceCalledReferendum,
            R::ActorTitleIn(&[TitleClass::Primogen]),
        ],
    }],
    ..VAMP
};

/// "Sabbat: Winterlich can recruit a changeling ally as if he met the
/// requirements of playing that card. While he is ready, changelings cost
/// you 1 fewer pool." Himself and the other minions recruiting or employing
/// one. The pool's changelings require only a clan (Iara: Malkavian).
pub static WINTERLICH: VampireDef = VampireDef {
    name: "Winterlich",
    recruits_as_if: Some(Label::Changeling),
    printed: &[
        own(
            Stat::PoolCostOff,
            1,
            &[R::ThisVampireReady, CHANGELING_PLAYED],
        ),
        Printed {
            stat: Stat::PoolCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::ThisVampireReady, CHANGELING_PLAYED],
        },
    ],
    ..VAMP
};

/// A changeling played (Winterlich).
const CHANGELING_PLAYED: R = R::PlayedCard(CardFilter::HasLabel(Label::Changeling));

/// "Independent. 2 votes (titled): During your unlock phase, you can move
/// up to two cards from your hand to the bottom of your library (draw up
/// afterward). Nehemiah cannot use cards requiring Celerity [cel]. Scarce."
/// Heart of Nizchetus's bottom moves (rules-qa 9.5), the number picked as
/// it is used; a card's [cel] mode only is barred (LSJ 20050322-2); title
/// and scarcity generated (LSJ 20010714, LSJ 20011015).
pub static NEHEMIAH: VampireDef = VampireDef {
    name: "Nehemiah",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Count { min: 1, max: 2 }),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HandNotEmpty],
            &[Effect::HandToBottomX],
        )
    }],
    ..VAMP
};

/// "Independent: Once each turn, Baba Yaga can unlock when she successfully
/// recruits an ally or employs a retainer. Once each round, she can burn 1
/// blood to make the damage from her hand strikes aggravated that round. +1
/// strength. +1 bleed." A recruit or employ by another card counts (PIB
/// 20150105-2: Pack Alpha); each player's turn (ANK 20180719-4); the
/// aggravation before strikes resolve (RTR 19960112), Crossbreaker's.
pub static BABA_YAGA: VampireDef = VampireDef {
    name: "Baba Yaga, the Iron Hag",
    printed: &[own(Stat::Strength, 1, &[]), own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    riders: &[Rider {
        hook: Hook::HostRecruitsOrEmploys,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayUnlock {
            once_each_turn: true,
        }],
    }],
    ..VAMP
};

// ---- Round 15: the 2023-07-01 Promo set, the TWDA greedy's steps 1-8 -------

/// "Sabbat: Black Hand. Seraph. +1 stealth." Black Hand and Seraph are
/// generated traits (LSJ 20070322, ANK 20180807).
pub static APPIUS_CLAUDIUS_CORVUS: VampireDef = VampireDef {
    name: "Appius Claudius Corvus",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: Abdelsobek can unlock a vampire or mummy you control as a
/// +1 stealth action." Himself included (D28); a mummy is an ally
/// (Saatet-ta).
pub static ABDELSOBEK: VampireDef = VampireDef {
    name: "Abdelsobek",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::AnyOf(&[&[R::TargetVampire], &[R::TargetSubtypeIn(&[Label::Mummy])]]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::UnlockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: Ghede can enter combat with a minion as a Ⓓ action. Combat
/// cards requiring Serpentis [ser] cost him 1 fewer blood." The mode played
/// (rules-qa 38.4).
pub static GHEDE: VampireDef = VampireDef {
    name: "Ghede",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedAsCombat, R::PlayedRequiresDiscipline("ser")],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla: Juniper may steal an ally controlled by your predator or prey
/// as a +1 stealth Ⓓ action." Xipe Totec's steal.
pub static JUNIPER: VampireDef = VampireDef {
    name: "Juniper",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::NotControlled,
                R::TargetAlly,
                R::ControlledByPredatorOrPrey,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealTargetAlly,
        ],
    )],
    ..VAMP
};

/// "Laibon: While /Otieno/ is ready, Onaedo gets +1 stealth during diablerie
/// actions." Any Methuselah's Otieno (D11, 73.7), read live.
pub static ONAEDO: VampireDef = VampireDef {
    name: "Onaedo",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::IsDiablerie, R::ReadyNamed("Otieno")],
    )],
    ..VAMP
};

/// "Sabbat: During your discard phase, Saul can burn 1 blood to unlock
/// another ready Black Hand vampire. Black Hand." Once that phase (rules-qa
/// 6.6); any Methuselah's vampire (D11).
pub static SAUL_MEIRA: VampireDef = VampireDef {
    name: "Saul Meira",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::ActorReady,
                R::TargetLocked,
                R::ActorBlackHand,
                R::NotHost,
            ],
        ),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla. 2 votes (titled): While /Victoria Ash/ is in your ready
/// region, Tegyrius gets +2 votes. +1 strength." Viri's shape; his title
/// generated, kept through a sect change (LSJ 20010714). Group 6; G2:
/// `TEGYRIUS_G2`.
pub static TEGYRIUS: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    group: Some(6),
    printed: &[
        own(Stat::Votes, 2, &[R::OwnReadyNamed("Victoria Ash")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: During your unlock phase, older Sabbat vampires controlled by
/// other Methuselahs can burn 1 blood to lock Feo." His controller's unlock
/// phase, once for each such vampire (rules-qa 6.6); one in torpor too
/// (D25), as Mustafa's Toreador.
pub static FEO_RAMOS: VampireDef = VampireDef {
    name: "Feo Ramos",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::OtherMethuselahsVampire,
        &[
            R::HostControllerActive,
            R::HostUnlocked,
            R::ActorSectIn(&[Sect::Sabbat]),
            R::ActorOlderThanHost,
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::LockHost],
    )],
    ..VAMP
};

/// "Independent: Once each turn, Shalmath can unlock. He cannot use cards
/// requiring Celerity [cel]. Scarce." Once in each Methuselah's turn (ANK
/// 20180719-4), whenever he holds the impulse, in torpor too (D25); a
/// card's [cel] mode only is barred (LSJ 20050322-2), Nehemiah's; scarce
/// generated (LSJ 20011015).
pub static SHALMATH: VampireDef = VampireDef {
    name: "Shalmath",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::HostLocked],
        Limit::PerTurn,
        &[Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Independent: If Cybele is unlocked at the start of your master phase,
/// you get +1 master phase action. She can bleed with +2 bleed as a Ⓓ
/// action that costs 1 blood. Infernal." Read as the phase begins;
/// infernal generated.
pub static CYBELE: VampireDef = VampireDef {
    name: "Cybele",
    printed: &[own(Stat::MasterPhaseActionAtStart, 1, &[R::HostUnlocked])],
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                bleed(2, false),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: At the end of your minion phase, if there are any Gehenna
/// events in play and César did not hunt, he burns 1 blood." Read then; any
/// Methuselah's Gehenna event; in torpor too (D25).
pub static CESAR_HOLFIELD: VampireDef = VampireDef {
    name: "César Holfield",
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[R::GehennaInPlay(1), R::HostDidNotHunt],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla: Donald burns 1 blood after a referendum called by your
/// predator passes." After all its effects, an oust included, and still if
/// it ousted that predator (LSJ 20090115-2); in torpor too (D25).
pub static DONALD_CARGILL: VampireDef = VampireDef {
    name: "Donald Cargill",
    riders: &[Rider {
        hook: Hook::PoliticalReferendumPassed,
        scope: RiderScope::Every,
        requires: &[R::ActingByPredator],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla: You may burn a card that requires Dominate [dom] from your
/// hand to cause an action directed at Edward to fail." Not once a block is
/// attempted or made (ANK 20260316, LSJ 20041022); the failed action reached
/// resolution (NRA; ANK 20211015, RTR 20180719), was not blocked (LSJ
/// 20070219) and keeps its after-resolution window (ANK 20221205). The card
/// burned from hand goes to the ash heap and is replaced, as a discard
/// (rules-qa 8.3); in torpor too (D25).
pub static EDWARD_VIGNES: VampireDef = VampireDef {
    name: "Edward Vignes",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("dom"),
        }),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[R::ActionTargetsHost, R::NoBlockAttempt],
            &[Effect::ActionFails],
        )
    }],
    ..VAMP
};

/// "Camarilla: If an older vampire blocks Iris, their controller can look at
/// your hand before block resolution." The blocker's controller, once that
/// block.
pub static IRIS_BENNETT: VampireDef = VampireDef {
    name: "Iris Bennett",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionBlocked],
            Actor::OtherMethuselahsVampire,
            &[R::ActingIsHost, R::ActorHasBlocked, R::ActorOlderThanHost],
            &[Effect::PeekHostControllersHand],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Once during your turn, if Katherine is ready, you may
/// discard a card that requires Auspex [aus] from your hand. Draw back up to
/// your hand size afterward." The discard replaced as any; Black Hand
/// generated.
pub static KATHERINE_STODDARD: VampireDef = VampireDef {
    name: "Katherine Stoddard",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("aus"),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HostReady],
            &[],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: If Lubomira successfully bleeds a Methuselah who
/// controls a ready titled vampire, she does not unlock as normal during her
/// next unlock phase." She, not the bled one (PIB 20110915-1); the bled
/// Methuselah after redirects.
pub static LUBOMIRA_HRADOK: VampireDef = VampireDef {
    name: "Lubomira Hradok",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[R::BledControlsReadyTitled],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Camarilla: Master cards targeting Walker cost you 1 additional pool."
/// His controller's master cards only (LSJ 20081124-1).
pub static WALKER_GRIMES: VampireDef = VampireDef {
    name: "Walker Grimes",
    printed: &[own(Stat::MasterTargetingCostsYou, 1, &[])],
    ..VAMP
};

/// "Sabbat: When Skidmark is acting, you do not replace any cards you play
/// until the end of the action." From the action card announcing it to the
/// end of the action, its combats and after-resolution effects included
/// (Bum's Rush's delay, LSJ 20001120).
pub static SKIDMARK: VampireDef = VampireDef {
    name: "Skidmark",
    printed: &[own(Stat::HoldsReplacementsWhileActing, 1, &[])],
    ..VAMP
};

/// "Camarilla: Franciscus is burned (without going into torpor) if he takes
/// more than 3 damage during a single combat." The damage landed, after
/// prevention (rules-qa 29.3), every round of it.
pub static FRANCISCUS: VampireDef = VampireDef {
    name: "Franciscus",
    printed: &[own(Stat::BurnedOverCombatDamage, 3, &[])],
    ..VAMP
};

/// "Anarch: During an action he performs, Bolesław can burn 1 blood to reveal
/// the top card of your crypt, then shuffle your crypt. If it is a copy of
/// Bolesław, he gets +1 stealth; otherwise, he gets +1 strength." Once each
/// action (D7), in torpor too (LSJ 20011022); usable before stealth is
/// needed, its stealth then lost (ANK 20231031); the strength for the
/// action; not with an empty crypt, nothing to reveal (advanced rules
/// §1.6.5).
pub static BOLESLAW_GUTOWSKI: VampireDef = VampireDef {
    name: "Bolesław Gutowski",
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::HostBloodAtLeast(1), R::CryptNotEmpty],
            &[
                Effect::HostBurnBlood(1),
                Effect::RevealCryptTopForCopy {
                    stealth: 1,
                    strength: 1,
                },
            ],
        )
    }],
    ..VAMP
};

/// Helena's blood costs waived: reaction cards played using Auspex or
/// Dominate, any X too (LSJ 20051117); a "burn n blood" effect is no cost
/// (rules-digest D20).
const HELENA_FREE_REACTIONS: Printed = own(
    Stat::BloodCostOff,
    i8::MAX,
    &[
        R::PlayedAsReaction,
        R::AnyOf(&[
            &[R::PlayedRequiresDiscipline("aus")],
            &[R::PlayedRequiresDiscipline("dom")],
        ]),
    ],
);

/// "Independent: Helena pays no blood costs for reaction cards requiring
/// Auspex [aus] or Dominate [dom]. Infernal. [MERGED] Helena is immune to
/// damage from demons and gets +1 level of Daimoinon [dai] and
/// Obtenebration [obt]." Unmerged, the [MERGED] text does nothing
/// (`HELENA_MERGED`); infernal generated.
pub static HELENA_ADV: VampireDef = VampireDef {
    name: "Helena",
    adv: true,
    printed: &[HELENA_FREE_REACTIONS],
    ..VAMP
};

/// Merged Helena (rulebook "Advanced"): the base card's Auspex play while
/// locked and +1 bleed, the advanced card's free reactions, its [MERGED]
/// immunity to demons' damage (LSJ 20010627: none lands; rules-qa
/// 116.138) and Discipline levels; Independent, the advanced card's sect,
/// an anarch token burned (ANK 20180524).
pub static HELENA_MERGED: VampireDef = VampireDef {
    name: "Helena",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        HELENA_FREE_REACTIONS,
        own(
            Stat::DamageImmuneFromOpponent,
            1,
            &[R::OpponentSubtype(crate::library::Label::Demon)],
        ),
    ],
    abilities: HELENA.abilities,
    levels: &["dai", "obt"],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: Maris can burn a blood to give a blocking
/// minion +1 intercept. She can take a +1 stealth action to allow you to
/// look at and rearrange the top 5 cards of your library." (Group 3, the
/// contrast to "during": owner, 2026-10-17.) Any Methuselah's minion
/// attempting to block, while it needs intercept (rules-qa 3.2); no
/// "during": multiple times each action (LSJ 20020814, rules-qa 79.3);
/// while locked (ANK 20220705), in torpor too (rules-digest D25). Justicar
/// generated.
pub static MARIS_STRECK: VampireDef = VampireDef {
    name: "Maris Streck",
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::AnyAttemptNeedsIntercept, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
        ),
        printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ReorderTop {
                    n: 5,
                    unlock: false,
                },
            ],
        ),
    ],
    ..VAMP
};

// ---- Round 16: the TWDA greedy's steps 1-6, five promo sets ----------------

/// "Camarilla: Younger Tremere cannot block Aisling." Read on the minion
/// attempting, live.
pub static AISLING_STURBRIDGE: VampireDef = VampireDef {
    name: "Aisling Sturbridge",
    group: Some(2),
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentClan("Tremere"), R::OpponentYounger],
    )],
    ..VAMP
};

/// "Camarilla: Blythe gets -1 strength when in combat with a Malkavian."
pub static BLYTHE_CANDELERIA: VampireDef = VampireDef {
    name: "Blythe Candeleria",
    printed: &[own(Stat::Strength, -1, &[R::OpponentClan("Malkavian")])],
    ..VAMP
};

/// "Camarilla: Burn 1 pool as Solomon enters play." Before any contest
/// (LSJ 20080526).
pub static DR_SOLOMON_GREY: VampireDef = VampireDef {
    name: "Dr. Solomon Grey",
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnPool(1)],
    }],
    ..VAMP
};

/// "Sabbat bishop: Perfidio can burn 1 blood to unlock and attempt to block
/// an action directed at a location you control." Multiple times in the
/// action (LSJ 20030605): no "during", no limit (rules-qa 79.3); a forced
/// attempt keeps the blocking restrictions (42.8).
pub static GENERAL_PERFIDIO_DIOS: VampireDef = VampireDef {
    name: "General Perfidio Díos",
    abilities: &[ModeDef {
        waives_needed: true,
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
                R::DirectedAtYourCard(&[CardFilter::Location]),
                R::HostBloodAtLeast(1),
                R::CanAttemptBlock,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::UnlockHost,
                Effect::AttemptBlock,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Karsh can play cards named Blood Hunt from your hand or ash
/// heap as a prince. He gets +3 votes in blood hunt referendums. He cannot
/// block infernal vampires. [MERGED] Imperator (3 votes): +1 intercept."
/// (Advanced.) From the ash heap not replaced; as a prince for that card
/// only, no prince's votes (LSJ 20101013, rules-qa 59.14). Merged:
/// `KARSH_MERGED`.
pub static KARSH_ADV: VampireDef = VampireDef {
    name: "Karsh",
    adv: true,
    printed: &[
        own(
            Stat::PlaysAsPrince,
            1,
            &[R::PlayedCard(CardFilter::Named("Blood Hunt"))],
        ),
        own(
            Stat::PlaysFromOwnAsh,
            1,
            &[R::PlayedCard(CardFilter::Named("Blood Hunt"))],
        ),
        own(Stat::VotesInBloodHunt, 3, &[]),
        own(Stat::CannotBlock, 1, &[R::OpponentInfernal]),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 intercept."
pub static KITE: VampireDef = VampireDef {
    name: "Kite",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Geneva: Once each combat, Marie can burn 1 blood
/// to strike: dodge. Non-weapon equipment cost her -1 blood or pool to
/// equip." A locquipment too (LSJ 20080109).
pub static MARIE_FAUCIGNY: VampireDef = VampireDef {
    name: "Marie Faucigny",
    printed: &[
        own(
            Stat::PoolCostOff,
            1,
            &[R::PlayedCard(CardFilter::EquipmentCardWithout(&[
                Label::Weapon,
            ]))],
        ),
        own(
            Stat::BloodCostOff,
            1,
            &[R::PlayedCard(CardFilter::EquipmentCardWithout(&[
                Label::Weapon,
            ]))],
        ),
    ],
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Strike(StrikeKind::Dodge)],
    )],
    ..VAMP
};

/// "Independent: While Helena is ready, minion cards cost Menele 1 fewer
/// blood. [MERGED] Menele can strike: steal 2 blood or life (becoming
/// blood)." (Advanced.) Any Helena, any Methuselah's. Merged:
/// `MENELE_MERGED`.
pub static MENELE_ADV: VampireDef = VampireDef {
    name: "Menele",
    adv: true,
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[
            R::ReadyNamed("Helena"),
            R::PlayedCard(CardFilter::MinionCard),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Qawiyya can burn 2 blood to unlock during your minion phase.
/// Red List. +2 strength." Once in the phase (ANK 20190207, rules-qa 6.6),
/// in torpor too (D25); Red List generated.
pub static QAWIYYA_EL_GHADUBA: VampireDef = VampireDef {
    name: "Qawiyya el-Ghaduba",
    printed: &[own(Stat::Strength, 2, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Sabbat: Richard gets -1 intercept when attempting to block Lasombra and
/// Tzimisce."
pub static RICHARD_TAUBER: VampireDef = VampireDef {
    name: "Richard Tauber, Ayelea's Puppet",
    printed: &[
        own(Stat::Intercept, -1, &[R::OpponentClan("Lasombra")]),
        own(Stat::Intercept, -1, &[R::OpponentClan("Tzimisce")]),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 bleed."
pub static RODOLFO: VampireDef = VampireDef {
    name: "Rodolfo",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: Yazid gets +1 stealth during directed actions. Black Hand.
/// [MERGED] Anarch." (Advanced.) Black Hand generated; merged:
/// `YAZID_TAMARI_MERGED`.
pub static YAZID_TAMARI_ADV: VampireDef = VampireDef {
    name: "Yazid Tamari",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[R::ActionDirected])],
    ..VAMP
};

/// "Independent: Nefertiti can search your crypt for a card named Aabbt
/// Kindred (shuffle afterward), reveal it and move it to your uncontrolled
/// region as a +1 stealth action. [MERGED] During your minion phase,
/// Nefertiti can unlock." (Advanced.) A crypt holding none: the search
/// finds nothing, a legal no-op (rules-qa 17.4), but not with an empty
/// crypt (rules-qa 78.20). Merged: `NEFERTITI_MERGED`.
pub static NEFERTITI_ADV: VampireDef = VampireDef {
    name: "Nefertiti",
    adv: true,
    abilities: &[NEFERTITI_SEARCH],
    ..VAMP
};

const NEFERTITI_SEARCH: ModeDef = ModeDef {
    requires: &[R::CryptNotEmpty],
    ..printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::CryptNamedToUncontrolled("Aabbt Kindred"),
        ],
    )
};

/// "Camarilla: If you burn the Edge for a vote, you get +1 vote. If you
/// burn a political action card for a vote, you get +1 vote." Her
/// controller's, in torpor too (D25).
pub static FIORENZA_SAVONA: VampireDef = VampireDef {
    name: "Fiorenza Savona",
    printed: &[
        own(Stat::EdgeVoteBonus, 1, &[]),
        own(Stat::BurnVoteBonus, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Once each turn, Okulos can burn 1 blood to draw 1 card
/// (discard down afterward)." Once in each Methuselah's turn (ANK
/// 20180719-4, Shalmath's), in torpor too (D25).
pub static OKULOS: VampireDef = VampireDef {
    name: "Okulos",
    abilities: &[ability(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::DrawThenDiscardDown(1)],
    )],
    ..VAMP
};

/// "Sabbat: If Len is ready at the start of your influence phase, you get
/// +1 transfer. Black Hand." Read as the phase begins; Black Hand
/// generated.
pub static LEN_KONOPKA: VampireDef = VampireDef {
    name: "Len Konopka",
    printed: &[own(Stat::Transfers, 1, &[R::ThisVampireReady])],
    ..VAMP
};

// Round 17 (slice 16ac): twenty promo sets and the TWDA greedy's steps 1-6.

/// "Laibon magaji: Kisha gets -1 stealth on non-hunt actions." A card's
/// hunt is a hunt (rules-qa 72.5); title generated.
pub static KISHA_BHIMJI: VampireDef = VampireDef {
    name: "Kisha Bhimji",
    printed: &[own(Stat::Stealth, -1, &[R::OtherNonHuntAction])],
    ..VAMP
};

/// "Independent: Younger Sabbat vampires get -1 intercept against Lucita."
/// Aimery Methuin's shape, read live on the blocker.
pub static LUCITA: VampireDef = VampireDef {
    name: "Lucita",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentYounger, R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    ..VAMP
};

/// "Independent: Equipment costs Martino 1 fewer blood or pool to equip."
/// Off whichever the card costs, however it is put on him (Contraband, a
/// search; rules-qa 36.5, 41.13).
pub static MARTINO_DELLA_PASSAGLIA: VampireDef = VampireDef {
    name: "Martino della Passaglia",
    printed: &[own(
        Stat::CostOff,
        1,
        &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
    )],
    ..VAMP
};

/// "Independent: During your minion phase, Nu can burn 1 blood to unlock.
/// Nu cannot use cards requiring Celerity [cel]. Scarce." Dónal O'Connor's
/// unlock, once in the phase, inside an action or a referendum's polling
/// too (LSJ 20020309); a card's [cel] mode only is barred (LSJ
/// 20050322-2); scarcity generated (LSJ 20011015).
pub static NU_THE_PILLAR: VampireDef = VampireDef {
    name: "Nu, The Pillar",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

const XAVIAR_PREVENT: ModeDef = ability(
    &[Window::CombatDamagePrevention],
    Actor::Host,
    &[R::DamagePending],
    Limit::PerCombat,
    &[Effect::Prevent(1)],
);

const XAVIAR_STRENGTH: ModeDef = ability(
    &[Window::CombatBeforeRange],
    Actor::Host,
    &[R::HostBloodAtLeast(2)],
    Limit::PerCombat,
    &[Effect::HostBurnBlood(2), Effect::StrengthThisCombat(2)],
);

/// "Independent: Xaviar has 2 votes (titled). He can prevent 1 damage each
/// combat. Once each combat, before range is determined, he may burn 2
/// blood to get +2 strength for the remainder of combat." Omaya's
/// prevention (rules-qa 14.2); votes generated, kept through a sect change
/// (LSJ 20010714).
pub static XAVIAR: VampireDef = VampireDef {
    name: "Xaviar",
    abilities: &[XAVIAR_PREVENT, XAVIAR_STRENGTH],
    ..VAMP
};

/// Merged Xaviar (rulebook "Advanced"): the base card's prevention and
/// strength, the advanced card's unlock after his passed referendum; the
/// advanced card's sect (Camarilla, an anarch token burned: ANK 20180524)
/// and title (Gangrel Justicar) taking precedence over the base's votes.
pub static XAVIAR_MERGED: VampireDef = VampireDef {
    name: "Xaviar",
    adv: true,
    abilities: &[XAVIAR_PREVENT, XAVIAR_STRENGTH, XAVIAR_ADV.abilities[0]],
    ..VAMP
};

/// "Advanced, Sabbat bishop: Jessica gets +1 stealth on political actions.
/// [MERGED] Archbishop of Brussels." Merged with the base card (no text),
/// this definition still reads; the merged title is generated
/// (`CryptCard::merged_title`).
pub static JESSICA_ADV: VampireDef = VampireDef {
    name: "Jessica",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Independent: Allies and retainers requiring Necromancy [nec] or
/// Giovanni cost Oliver 1 fewer blood or pool." Máddji's shape, one
/// reduction even with both; however it is put in play (rules-qa 36.5,
/// 41.13).
pub static DR_OLIVER_GENET: VampireDef = VampireDef {
    name: "Dr. Oliver Genet",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::AnyOf(&[
                &[R::PlayedRequiresDiscipline("nec")],
                &[R::PlayedCard(CardFilter::Clan("Giovanni"))],
            ]),
        ],
    )],
    ..VAMP
};

/// "Independent: Hesha gets +1 stealth when hunting. +1 hunt." (Group 2.)
/// The hunt bonus on non-standard hunts too, the blood from the hunt's
/// target (RTR 20030519, RTR 20180511).
pub static HESHA_RUHADZE_G2: VampireDef = VampireDef {
    name: "Hesha Ruhadze",
    group: Some(2),
    printed: &[own(Stat::Stealth, 1, &[R::IsHunt]), own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Sabbat: Joe can enter combat with a werewolf as a +1 stealth Ⓓ action
/// and gets 1 optional maneuver during that combat. Black Hand. +1
/// strength." Another Methuselah's werewolf (rules-qa 17.3); Black Hand
/// generated.
pub static JOE_BOOT_HILL: VampireDef = VampireDef {
    name: "Joe \"Boot\" Hill",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::NotControlled,
                R::ActorReady,
                R::TargetSubtypeIn(&[Label::Werewolf]),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(super::BlockRider::Maneuver),
        ],
    )],
    ..VAMP
};

/// "Sabbat cardinal: During each Methuselah's minion phase, Hannibal can
/// burn 2 blood to unlock." (Advanced; merged: `HANNIBAL_MERGED`.)
/// Once in each minion phase (the "during" template, rules-qa 58.7), in
/// torpor too (D25): one mode for his controller's phase, one for the
/// others'.
pub static HANNIBAL_ADV: VampireDef = VampireDef {
    name: "Hannibal",
    adv: true,
    abilities: &[HANNIBAL_UNLOCK_OWN, HANNIBAL_UNLOCK_OTHERS],
    ..VAMP
};

const HANNIBAL_UNLOCK_OWN: ModeDef = ModeDef {
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::UnlockHost],
    )
};

const HANNIBAL_UNLOCK_OTHERS: ModeDef = ModeDef {
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OthersMinionPhase, R::HostLocked, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::UnlockHost],
    )
};

/// "Independent: During a bleed action, Anu can burn 1 blood to give the
/// acting minion +1 bleed. Scarce." Any Methuselah's bleeding minion, Anu
/// herself included (ANK 20220502), before resolution (ANK 20231124);
/// once each action (the "during" template, rules-qa 79.1); scarcity
/// generated.
pub static ANU_DIPTINATPA: VampireDef = VampireDef {
    name: "Anu Diptinatpa",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::IsBleed, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Echo gets +1 strength in combat with a Red List minion."
pub static ECHO: VampireDef = VampireDef {
    name: "Echo",
    printed: &[own(Stat::Strength, 1, &[R::OpponentRedList])],
    ..VAMP
};

/// "Sabbat. Black Hand: Kestrelle gets +1 stealth during actions directed
/// at a Methuselah who doesn't control a ready Sabbat vampire." Read live
/// on the action's targets, any of them (PIB 20150526: Vaticination);
/// Black Hand generated.
pub static KESTRELLE_HAYES: VampireDef = VampireDef {
    name: "Kestrelle Hayes",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::TargetSeatControlsNoReadySect(Sect::Sabbat)],
    )],
    ..VAMP
};

const CLAUDIO_TOLL: Printed = Printed {
    stat: Stat::BloodCostMore,
    n: 1,
    to: PrintedTo::Opponent,
    per: Per::One,
    requires: &[R::ActorVampire, R::PlayedAsCombat],
};

const CLAUDIO_NO_GEHENNA: Rider = Rider {
    hook: Hook::UnlockPhase,
    scope: RiderScope::Controller,
    requires: &[R::NoGehennaInPlay],
    effects: &[Effect::BurnPool(1)],
};

/// "Camarilla: Combat cards cost an opposing vampire an additional blood.
/// During your unlock phase, burn 1 pool if there are no Gehenna cards in
/// play." (The base card.) Murat's toll, an ally paying none; the burn in
/// torpor too (D25), read as the phase's riders fire.
pub static CLAUDIO_SEVERINO_BASE: VampireDef = VampireDef {
    name: "Claudio Severino",
    printed: &[CLAUDIO_TOLL],
    riders: &[CLAUDIO_NO_GEHENNA],
    ..VAMP
};

/// Merged Claudio Severino (rulebook "Advanced"): the base card's toll and
/// unlock-phase burn, the advanced card's discard-phase action and its
/// [MERGED] stealth, as often as paid (no "during", rules-qa 79.3).
pub static CLAUDIO_SEVERINO_MERGED: VampireDef = VampireDef {
    name: "Claudio Severino",
    adv: true,
    printed: &[CLAUDIO_TOLL],
    riders: &[CLAUDIO_NO_GEHENNA],
    abilities: &[
        CLAUDIO_SEVERINO.abilities[0],
        mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        ),
    ],
    ..VAMP
};

/// Every slave's ability, a crypt card's or a created one's (rulebook
/// "Slave", rules-qa 62.14): as a vampire of its master clan its
/// controller controls is blocked, it may lock to fight the blocker
/// instead (advanced rules §5.7.2). Its directed-action bar is the
/// minion phase's (`GameState::slave_clan`), none once freed (rules-qa
/// 109.49).
pub(super) const SLAVE_FIGHTS: ModeDef = mode_of(
    &[Window::ActionBlocked],
    Actor::Host,
    &[
        R::HostReady,
        R::HostUnlocked,
        R::ActingOfHostsMasterClan,
        R::NoSlaveInstead,
    ],
    &[Effect::LockHost, Effect::SlaveTakesCombat],
);

/// Spell of Life's mummy: "can enter combat with a minion as a Ⓓ action",
/// another Methuselah's ready one (rules-qa 17.3).
pub static REPRESENTED_RUSH: VampireDef = VampireDef {
    name: "",
    abilities: &[enter_combat(&[R::ActorReady, R::NotHost])],
    ..VAMP
};

/// The slave a card creates (Raw Recruit's Gargoyle, "enslaved to the
/// acting vampire's clan"). Never a crypt card's: `cards::vampire_of`
/// only.
pub static RECRUITED_SLAVE: VampireDef = VampireDef {
    name: "",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Camarilla: Porphyry gets +2 bleed against a Methuselah who controls a
/// location. Flight [FLIGHT]. Tremere slave." An uncontested location, on
/// a minion too, read live on the bleed's target; Flight generated.
pub static PORPHYRY: VampireDef = VampireDef {
    name: "Porphyry",
    printed: &[own(Stat::Bleed, 2, &[R::TargetSeatControlsLocation])],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Camarilla: As Verbruch enters play, you can search your crypt for a
/// Tremere, reveal them, and move them to your uncontrolled region. Flight
/// [FLIGHT]. Tremere slave." Before any contest (LSJ 20080526), the crypt
/// shuffled (Disciple of Lazarus's search); Flight generated.
pub static VERBRUCH: VampireDef = VampireDef {
    name: "Verbruch",
    abilities: &[SLAVE_FIGHTS],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::CryptSearchOnEntry("Tremere")],
    }],
    ..VAMP
};

/// "Sabbat: Rescuing Mitchell from torpor costs +1 blood." Read as the
/// rescue is announced and as it resolves (rules-qa 48.8).
pub static MITCHELL_THE_HEADHUNTER: VampireDef = VampireDef {
    name: "Mitchell, The Headhunter",
    printed: &[own(Stat::RescueCost, 1, &[])],
    ..VAMP
};

/// "Independent: Reverend Adams gets -1 stealth on political actions.
/// Older vampires do not lock for successfully blocking Reverend Adams."
/// Older: of higher capacity; an ally locks.
pub static REVEREND_ADAMS: VampireDef = VampireDef {
    name: "Reverend Adams",
    printed: &[
        own(Stat::Stealth, -1, &[R::IsPolitical]),
        own(Stat::BlockerDoesNotLock, 1, &[R::OpponentOlder]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Yong-Sun may burn the top card of your prey's crypt
/// as a Ⓓ action." To that Methuselah's ash heap; an empty crypt, nothing
/// (a legal no-op, rules-qa 17.4); title generated.
pub static YONG_SUN: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    abilities: &[YONG_SUN_CRYPT_BURN],
    ..VAMP
};

const YONG_SUN_CRYPT_BURN: ModeDef = printed_action(
    Some(TargetSpec {
        kind: TargetKind::Seat,
        filter: &[R::TargetPrey, R::NotSelf],
    }),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::BurnTargetCryptTop {
            only_vampire_with: None,
            pool_if: None,
        },
    ],
);

/// "Independent. Red List: If a blood hunt is successfully called on
/// Genina, she goes to torpor instead of being burned. Genina gets +1
/// stealth on diablerie actions and on undirected actions." One stealth
/// for an undirected diablerie; Red List generated.
pub static GENINA: VampireDef = VampireDef {
    name: "Genina, The Red Poet",
    printed: &[
        own(Stat::TorporInsteadOfBloodHuntBurn, 1, &[]),
        own(
            Stat::Stealth,
            1,
            &[R::AnyOf(&[&[R::IsDiablerie], &[R::ActionUndirected]])],
        ),
    ],
    ..VAMP
};

/// "Independent: While Guillaume is ready, you get +1 hand size for each
/// location you control. He gets +1 stealth during recruit and employ
/// actions." Uncontested locations (LSJ 20080107), on minions too.
pub static GUILLAUME_GIOVANNI: VampireDef = VampireDef {
    name: "Guillaume Giovanni",
    printed: &[
        Printed {
            stat: Stat::HandSize,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::LocationsControlled,
            requires: &[R::ThisVampireReady],
        },
        own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): Lambach can search your library for a
/// card named Eye of Hazimel and equip it at no cost as a +1 stealth
/// action (shuffle afterward). [MERGED] Lambach can unlock after
/// successfully performing an action to put a vampire in play."
/// (Advanced.) An equip action (TOM 19960130), the Eye's requirements
/// applying; votes generated (LSJ 20010714). Merged: `LAMBACH_MERGED`.
pub static LAMBACH_ADV: VampireDef = VampireDef {
    name: "Lambach",
    adv: true,
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchEquipFree(&[CardFilter::Named("Eye of Hazimel")]),
        ],
    )],
    ..VAMP
};

/// "Once each combat, before range is determined, <she> can equip with a
/// weapon from your hand (requirements and cost apply as normal)": Fatima
/// al-Faqadi's and White Lily's. Only in her own combat (ANK 20221021);
/// the weapon named in hand as it is used (LSJ 20100130), from the hand
/// only (LSJ 20050913); not an equip action nor a card she plays (LSJ
/// 20080815, ANK 20201229): reductions keyed to an action do not apply,
/// others do (LSJ 20090115-1, ANK 20230824).
const WEAPON_FROM_HAND: ModeDef = ModeDef {
    terms: Some(Terms::EquipFromHand {
        filter: CardFilter::HasLabel(Label::Weapon),
        blood_share: false,
    }),
    limit: Some(Limit::PerCombat),
    ..mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[],
        &[Effect::EquipNamed],
    )
};

/// "Independent: Once each combat, before range is determined, Fatima can
/// equip with a weapon from your hand (requirements and cost apply as
/// normal). Blood cursed." (`WEAPON_FROM_HAND`); blood cursed generated.
pub static FATIMA_AL_FAQADI: VampireDef = VampireDef {
    name: "Fatima al-Faqadi",
    abilities: &[WEAPON_FROM_HAND],
    ..VAMP
};

/// "Sabbat: Once each combat, before range is determined, White Lily can
/// equip with a weapon from your hand (requirements and cost apply as
/// normal). Black Hand." (`WEAPON_FROM_HAND`); Black Hand generated.
pub static WHITE_LILY: VampireDef = VampireDef {
    name: "White Lily",
    abilities: &[WEAPON_FROM_HAND],
    ..VAMP
};

/// "Sabbat priscus: Once each turn, after a vampire in combat with Sascha
/// goes to torpor, you can get +2 hand size until the end of the turn."
/// However it goes to torpor, Sascha in torpor too (D25), even if he left
/// in the same event (advanced rules §6.4.4); a decline spends nothing;
/// once in each Methuselah's turn (ANK 20180719-4); title generated.
pub static SASCHA_VYKOS: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayHandSizeOncePerTurn(2)],
    }],
    ..VAMP
};

/// "Anarch: After your minion phase ends, lock Tori if she did not perform
/// an action this turn." In torpor too (LSJ 20011022, LSJ 20100902-2); an
/// action announced counts, whatever became of it (rules-qa 32.10).
pub static TORI_LONGWOOD: VampireDef = VampireDef {
    name: "Tori Longwood",
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[R::HostAnnouncedNoAction],
        effects: &[Effect::LockHost],
    }],
    ..VAMP
};

/// "Camarilla: When Victor enters play, you may pay 1 pool to make him a
/// primogen, 2 pool to make him Prince of Paris, or 3 pool to make him
/// Ventrue Justicar. If Victor's title would be contested, he immediately
/// yields instead of contesting." Bought before he enters contest (LSJ
/// 20080526, LSJ 20100902), payable down to 0 pool (a cost); the yield
/// loses the title, whether he or a rival came second.
pub static VICTOR_PELLETIER: VampireDef = VampireDef {
    name: "Victor Pelletier",
    printed: &[own(Stat::YieldsTitleInsteadOfContest, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BuyTitleOnEntry(&[
            (1, Title::Primogen),
            (2, Title::Prince("Paris")),
            (3, Title::Justicar("Ventrue")),
        ])],
    }],
    ..VAMP
};

/// "Independent: Once each turn, if Baldesar is ready, he can reduce the
/// cost of a location or of an equipment you play by 1 blood or pool. +1
/// strength." Announced with the card, spent as it is paid (rules-qa
/// 60.7), a card another card plays included (Contraband, a search:
/// rules-qa 41.13); once in each Methuselah's turn (ANK 20180719-4).
pub static BALDESAR_ROSSELLINI: VampireDef = VampireDef {
    name: "Baldesar Rossellini",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(
            Stat::SeatCostOffOncePerTurn,
            1,
            &[
                R::ThisVampireReady,
                R::AnyOf(&[
                    &[R::PlayedCard(CardFilter::Location)],
                    &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
                ]),
            ],
        ),
    ],
    ..VAMP
};

/// "Advanced, Camarilla: While Alan is ready, you may pay some or all of
/// the pool cost of equipping from any investment cards you control.
/// [MERGED] During your master phase, if Alan is ready, you may move a
/// counter from any investment card to your pool." The counters announced
/// with the equipment, as Ravnos Cache's (`CostSource::Investment`), not
/// lowering its cost as other cards read it (LSJ 20080125). Unmerged, the
/// [MERGED] text does nothing.
pub static ALAN_SOVEREIGN_ADV: VampireDef = VampireDef {
    name: "Alan Sovereign",
    adv: true,
    printed: &[ALAN_INVESTMENTS_PAY],
    ..VAMP
};

const ALAN_INVESTMENTS_PAY: Printed = own(Stat::InvestmentsPayEquip, 1, &[R::ThisVampireReady]);

/// "Independent: Barbaro can change his clan to Tremere antitribu as +1
/// stealth action. He can put 1 taint counter on a minion as a +1 stealth
/// Ⓓ action; if the minion has 2 taint counters, burn them and the minion
/// becomes infernal. Infernal." Two actions, each its own (LSJ 20100909);
/// the change for good, a legal no-op once Tremere antitribu; any minion,
/// his own (undirected, D12) and one in torpor included; infernal
/// generated.
pub static BARBARO_LUCCHESE: VampireDef = VampireDef {
    name: "Barbaro Lucchese",
    abilities: &[
        printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorBecomesClan("Tremere antitribu"),
            ],
        ),
        printed_action(
            Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TaintTarget,
            ],
        ),
    ],
    ..VAMP
};

/// "Independent. Red List: All Blood Brothers may play cards that require
/// Sanguinus [san] as if Angelo were a member of any circle. Angelo can
/// burn a location as a Ⓓ action. He cannot have or use retainers.
/// Sterile." Of the circle of any other Blood Brother playing a card
/// requiring Sanguinus, for that card and its effects, never for a card in
/// play's nor a vampire's ability (LSJ 20101013, LSJ 20050119; the circle
/// requirements' `sanguinus`); his own circle of one otherwise
/// (LSJ 20020609); Diego Giovanni's burn without its cost; no employ (LSJ
/// 20050315); Red List and sterile generated.
pub static ANGELO: VampireDef = VampireDef {
    name: "Angelo",
    printed: &[
        own(Stat::AnyCircleForSanguinus, 1, &[]),
        own(Stat::NoRetainers, 1, &[]),
    ],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Location)],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Action cards and strike cards that require Celerity [cel]
/// cost Antoinette an additional blood." Action cards of every type
/// (rules-qa 60.4); a strike card is one played in a strike mode, a dodge
/// included (42.2), requiring [cel] in the mode played (38.4).
pub static ANTOINETTE_DUCHAMP: VampireDef = VampireDef {
    name: "Antoinette DuChamp",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[
            R::PlayedRequiresDiscipline("cel"),
            R::AnyOf(&[
                &[R::PlayedCard(CardFilter::ActionCard)],
                &[R::PlayedInStrikeMode],
            ]),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Chandler gets +1 intercept when attempting to block other
/// Gangrel."
pub static CHANDLER_HUNGERFORD: VampireDef = VampireDef {
    name: "Chandler Hungerford",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Gangrel")])],
    ..VAMP
};

/// "Sabbat: Christine gets -1 intercept during bleed actions."
pub static CHRISTINE_BOSCACCI: VampireDef = VampireDef {
    name: "Christine Boscacci",
    printed: &[own(Stat::Intercept, -1, &[R::IsBleed])],
    ..VAMP
};

/// "Independent: Eurayle can unlock a minion as an action; that action gets
/// +2 stealth if you control the minion. Scarce." Any minion, herself
/// included; directed at the minion's controller otherwise (PIB 20121210);
/// scarce generated.
pub static EURAYLE_GELASIA_MYLONAS: VampireDef = VampireDef {
    name: "Eurayle Gelasia Mylonas",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealthIfOwnTarget(2),
            Effect::UnlockTarget,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Fergus can enter combat with a locked Sabbat vampire as a Ⓓ
/// action." A target unlocked by resolution: successful, no effect (ANK
/// 20210124); a ready one, as Nathaniel Bordruff's.
pub static FERGUS_ALEXANDER: VampireDef = VampireDef {
    name: "Fergus Alexander",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::TargetLocked,
        R::ActorSectIn(&[Sect::Sabbat]),
    ])],
    ..VAMP
};

/// "Sabbat priscus: If you also control Humo, Greensleeves may burn a blood
/// to give Humo +1 bleed during a bleed action." Once in it, before
/// resolution (ANK 20231124, LSJ 19970718).
pub static GREENSLEEVES: VampireDef = VampireDef {
    name: "Greensleeves",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::OwnActing,
                R::ActingNamed("Humo"),
                R::IsBleed,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Julius goes into torpor, burn him." Once in torpor, its
/// riders fired.
pub static JULIUS: VampireDef = VampireDef {
    name: "Julius",
    printed: &[own(Stat::BurnedAfterTorpor, 1, &[])],
    ..VAMP
};

/// "Camarilla: Navar cannot block older vampires."
pub static NAVAR_MCCLAREN: VampireDef = VampireDef {
    name: "Navar McClaren",
    printed: &[own(Stat::CannotBlock, 1, &[R::OpponentOlder])],
    ..VAMP
};

/// "Camarilla: After Smudge diablerizes an older vampire for the first
/// time, he gets +1 strength." Once, for good.
pub static SMUDGE_THE_IGNORED: VampireDef = VampireDef {
    name: "Smudge the Ignored",
    printed: &[own(Stat::Strength, 1, &[R::DiablerizedOlder])],
    ..VAMP
};

// ---- Round 19: the Imbued (rulebook "Appendix: Imbued Rules") ----

/// "An imbued may leave the incapacitated region and gain a life (not to
/// exceed their starting life) by burning 3 conviction during their unlock
/// phase" (rulebook "Appendix: Imbued Rules" 5): every imbued's.
const RECOVER: ModeDef = mode_of(
    &[Window::UnlockPhaseOwn],
    Actor::Host,
    &[R::HostIncapacitated, R::HostConvictionAtLeast(3)],
    &[Effect::BurnConviction(3), Effect::LeaveIncapacitated],
);

/// Jennie "Cassie247" Orne's grant, every imbued's while she is in play:
/// "any incapacitated imbued may move to the ready region and gain a life
/// … by burning 2 conviction during any Methuselah's unlock phase".
const RECOVER_GRANTED: ModeDef = mode_of(
    &[Window::UnlockPhaseAny],
    Actor::Host,
    &[
        R::HostIncapacitated,
        R::ImbuedRecoveryGranted,
        R::HostConvictionAtLeast(2),
    ],
    &[Effect::BurnConviction(2), Effect::LeaveIncapacitated],
);

/// "Anna may move 2 blood from the blood bank to any vampire as a +1
/// stealth action. During your unlock phase, you may look at the top three
/// cards of your library."
pub static ANNA_DICTATRIX11_SULJIC: VampireDef = VampireDef {
    name: "Anna \"Dictatrix11\" Suljic",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[R::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(2),
            ],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::LibraryAtLeast(1)],
            &[Effect::LookAtLibraryTop(3)],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "During your unlock phase, another ready imbued you control takes 1
/// unpreventable damage. +1 bleed."
pub static BEATRICE_ORACLE171_TREMBLAY: VampireDef = VampireDef {
    name: "Béatrice \"Oracle171\" Tremblay",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::OtherReadyImbuedDamaged(1)],
    }],
    ..VAMP
};

/// "Earl gets +1 stealth on actions other than actions to enter combat.
/// During your unlock phase, if you control more than two ready imbued,
/// Earl burns 1 conviction [1 CONVICTION]." Earl counted among them.
pub static EARL_SHAKA74_DEAMS: VampireDef = VampireDef {
    name: "Earl \"Shaka74\" Deams",
    printed: &[own(Stat::Stealth, 1, &[R::ActionNotEnteringCombat])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostControllerReadyImbuedAtLeast(3)],
        effects: &[Effect::HostBurnsConviction(1)],
    }],
    ..VAMP
};

/// "If Erick successfully enters combat with a monster as an action, he
/// may gain a conviction [1 CONVICTION] from your hand or ash heap (before
/// combat begins)."
pub static ERICK_SHOPHET125_FRANCO: VampireDef = VampireDef {
    name: "Erick \"Shophet125\" Franco",
    abilities: &[
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionEntersCombat,
                R::CombatFromSuccess,
                R::OpponentMonster,
                R::FirstRound,
            ],
            Limit::PerCombat,
            &[Effect::GainConviction { library: false }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Other Methuselahs' actions that target François cost an additional
/// blood or life."
pub static FRANCOIS_WARDEN_LOEHR: VampireDef = VampireDef {
    name: "François \"Warden\" Loehr",
    printed: &[own(Stat::TargetedCostsBlood, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "When Inez enters play, you may search your library (shuffle afterward)
/// or hand for a power that requires innocence and put it on her." Before
/// any contest (LSJ 20080526).
pub static INEZ_NURSE216_VILLAGRANDE: VampireDef = VampireDef {
    name: "Inez \"Nurse216\" Villagrande",
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SearchPowerOnEntry("inn")],
    }],
    ..VAMP
};

/// "Jack gets an optional maneuver on the first round of combat."
pub static JACK_HANNIBAL137_HARMON: VampireDef = VampireDef {
    name: "Jack \"Hannibal137\" Harmon",
    abilities: &[
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::FirstRound],
            Limit::PerCombat,
            &[Effect::Maneuver],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Weapons cost Jennifer 1 less pool or blood. +1 bleed. -1 stealth."
pub static JENNIFER_FLAME61_VIDISANIA: VampireDef = VampireDef {
    name: "Jennifer \"Flame61\" Vidisania",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Weapon))],
        ),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, -1, &[]),
    ],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "John may enter combat with a monster as a Ⓓ action that costs 1
/// conviction [1 CONVICTION]."
pub static JOHN_COP90_OMALLEY: VampireDef = VampireDef {
    name: "John \"Cop90\" O'Malley",
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::NotControlled, R::ActorReady, R::TargetMonster],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayConviction,
                Effect::EnterCombatWithTarget,
            ],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "During your discard phase, Leaf may lock to gain a conviction [1
/// CONVICTION] from your library (shuffle afterward), hand or ash heap."
pub static LEAF_POTTER116_PANKOWSKI: VampireDef = VampireDef {
    name: "Leaf \"Potter116\" Pankowski",
    abilities: &[
        mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostUnlocked],
            &[Effect::LockHost, Effect::GainConviction { library: true }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Liz doesn't gain a conviction [1 CONVICTION] as normal when entering
/// play."
pub static LIZ_TICKET312_THORNTON: VampireDef = VampireDef {
    name: "Liz \"Ticket312\" Thornton",
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::NoEntryConviction],
    }],
    ..VAMP
};

/// "If Lupe has a vehicle, once each action she may burn a conviction [1
/// CONVICTION] to get +1 stealth or +1 intercept." One use for both.
pub static LUPE_CABBIE22_DROIN: VampireDef = VampireDef {
    name: "Lupe \"Cabbie22\" Droin",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActorHolds(super::Holding::Label(Label::Vehicle)),
                R::StealthNeeded,
                R::HostConvictionAtLeast(1),
            ],
            Limit::PerActionCard,
            &[Effect::BurnConviction(1), Effect::AddStealth(1)],
        ),
        ability(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::ActorHolds(super::Holding::Label(Label::Vehicle)),
                R::InterceptNeeded,
                R::HostConvictionAtLeast(1),
            ],
            Limit::PerActionCard,
            &[Effect::BurnConviction(1), Effect::AddIntercept(1)],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "During a referendum, Maman may burn a conviction [1 CONVICTION] to get 3
/// votes against the referendum. You may lock Maman before range is
/// determined in a combat between two monsters to end that combat."
pub static MAMAN_BOUMBA: VampireDef = VampireDef {
    name: "Maman Boumba",
    abilities: &[
        ability(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostConvictionAtLeast(1)],
            Limit::PerReferendum,
            &[Effect::BurnConviction(1), Effect::AddVotesAgainst(3)],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::HostOutOfCombat,
            &[R::HostUnlocked, R::CombatBothMonsters],
            &[Effect::LockHost, Effect::EndCombat],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Marion gets an optional press each combat."
pub static MARION_TEACHER193_PERKS: VampireDef = VampireDef {
    name: "Marion \"Teacher193\" Perks",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "During your influence phase, you may move a counter from your pool to
/// an imbued in your uncontrolled region." Influenced out, usable in that
/// influence phase (RTR 20180303).
pub static PAUL_SIXOFSWORDS29_MORETON: VampireDef = VampireDef {
    name: "Paul \"Sixofswords29\" Moreton",
    abilities: &[
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[R::TargetImbued]),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Host,
                &[],
                &[Effect::PoolToUncontrolledTarget(1)],
            )
        },
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "+1 strength. Pedro cannot maneuver to long range, press to end combat,
/// or end combat as a strike."
pub static PEDRO_CORTEZ: VampireDef = VampireDef {
    name: "Pedro Cortez",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::NoManeuverToLong, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
        own(Stat::NoCombatEnds, 1, &[]),
    ],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "While Peter is in combat with a monster, he may burn a conviction [1
/// CONVICTION] to get a maneuver."
pub static PETER_OUTBACK295_ROPHAIL: VampireDef = VampireDef {
    name: "Peter \"Outback295\" Rophail",
    abilities: &[
        mode_of(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::OpponentMonster, R::HostConvictionAtLeast(1)],
            &[Effect::BurnConviction(1), Effect::Maneuver],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Travis may move 2 blood from the blood bank to an imbued in your
/// uncontrolled region as a +1 stealth action that costs 1 conviction [1
/// CONVICTION]." The conviction named as the action is announced (RTR
/// 20111202).
pub static TRAVIS_TRAVELER72_MILLER: VampireDef = VampireDef {
    name: "Travis \"Traveler72\" Miller",
    abilities: &[
        printed_action(
            target(TargetKind::Uncontrolled, &[R::TargetImbued]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayConviction,
                Effect::BloodToUncontrolledTarget(2),
            ],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "If Xian successfully blocks a monster and is still ready at the end of
/// the action, he may gain a conviction [1 CONVICTION] from your hand or
/// ash heap."
pub static XIAN_DZIDZAT155_QUAN: VampireDef = VampireDef {
    name: "Xian \"DziDzat155\" Quan",
    abilities: &[
        ability(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[R::ActorHasBlocked, R::ActingMonster, R::HostReady],
            Limit::PerAction,
            &[Effect::GainConviction { library: false }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Any incapacitated imbued may move to the ready region and gain a life
/// (not to exceed his or her starting amount) by burning 2 conviction [2
/// CONVICTION] during any Methuselah's unlock phase." Any Methuselah's
/// imbued; a life only, the rulebook's included.
pub static JENNIE_CASSIE247_ORNE: VampireDef = VampireDef {
    name: "Jennie \"Cassie247\" Orne",
    printed: &[own(Stat::GrantsImbuedRecovery, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

// ---- Round 20: the cards players asked for (/admin/unsupported, 2026-10-23) ----
//
// Andrew Emory ("Sabbat bishop."), Dame Hollerton and Randel, The Coward
// ("Sabbat.") print no text; Banjoko's "Sabbat: Black Hand. Seraph." are
// generated traits (LSJ 20070322, ANK 20180807).

/// "Sabbat: If Isanwayen is ready during your master phase, you can lock
/// him to get +1 master phase action. Rescuing him from torpor costs 1
/// additional blood." The rescue read as announced and as it resolves
/// (rules-qa 48.8).
pub static ISANWAYEN: VampireDef = VampireDef {
    name: "Isanwayen",
    printed: &[own(Stat::RescueCost, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::HostUnlocked],
        &[Effect::LockHost, Effect::GainMasterPhaseAction],
    )],
    ..VAMP
};

/// "Sabbat: The Arcadian can bleed with +1 bleed as a +1 stealth Ⓓ action
/// that costs 1 blood."
pub static THE_ARCADIAN: VampireDef = VampireDef {
    name: "Arcadian, The",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                Effect::AddStealth(1),
                bleed(1, false),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: If Bartholomew is unlocked at the beginning of your turn, you
/// gain 1 pool from the blood bank." Read as the turn begins, before the
/// unlock phase unlocks him; in torpor too.
pub static BARTHOLOMEW: VampireDef = VampireDef {
    name: "Bartholomew",
    printed: &[own(Stat::PoolAtTurnStart, 1, &[R::HostUnlocked])],
    ..VAMP
};

/// "Sabbat: Julia can bleed any Methuselah as a Ⓓ action. Once each action,
/// Julia can burn 1 blood to get +1 bleed." The Methuselah chosen as the
/// action is announced; the +1 during her bleed, before resolution (ANK
/// 20231124, LSJ 19970718).
pub static JULIA_PRIMA: VampireDef = VampireDef {
    name: "Julia Prima",
    abilities: &[
        ModeDef {
            target: Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::NotSelf, R::NotPrey],
            }),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[],
                &[Effect::DeclareAction(ActionKind::Bleed)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), bleed(1, false)],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can move 1 blood from Kassiym to
/// any ready Pander." Any Methuselah's.
pub static KASSIYM_MALIKHAIR: VampireDef = VampireDef {
    name: "Kassiym Malikhair",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ActorReady, R::TargetClan("Pander")],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Strasbourg: Cards requiring Mytherceria [myt] cost
/// Marconius 1 less blood. +1 strength." The title generated.
pub static MARCONIUS: VampireDef = VampireDef {
    name: "Marconius",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("myt")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat priscus: Cards that require Mytherceria [myt] cost Omme 1 less
/// blood."
pub static OMME_ENBERBENIGHT: VampireDef = VampireDef {
    name: "Omme Enberbenight",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("myt")],
    )],
    ..VAMP
};

/// "Sabbat bishop: During your discard phase, you may burn a pool to unlock
/// Pherydima." In torpor too (Dónal O'Connor's, LSJ 20011022); once in the
/// phase (a phase window).
pub static PHERYDIMA: VampireDef = VampireDef {
    name: "Pherydima",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::PoolAtLeast(1)],
        &[Effect::PayPool(1), Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Sabbat: While Roderick is ready, your minions get an additional +1
/// stealth on equip actions." Himself too; an equip action as rules-qa
/// 78.28 and 80.44 read it (a take from another minion included).
pub static RODERICK_PHILLIPS_MARCH: VampireDef = VampireDef {
    name: "Roderick Phillips March",
    printed: &[
        own(Stat::Stealth, 1, &[R::ThisVampireReady, R::IsEquipAction]),
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::ThisVampireReady, R::IsEquipAction],
        },
    ],
    ..VAMP
};

/// "Sabbat: Quincy may burn an ally controlled by your predator or prey
/// with two +1 stealth Ⓓ actions." The same action twice, in two different
/// turns (ANK 20170202): the first successful one at an ally recorded, the
/// second burns it; kept while both stay in play.
pub static QUINCY_THE_TRAPPER: VampireDef = VampireDef {
    name: "Quincy, The Trapper",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetAlly, R::ControlledByPredatorOrPrey],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BurnTargetOnSecondAction,
        ],
    )],
    ..VAMP
};

// ---- Round 22: Anthology and Anarch Unbound -------------------------------
//
// Cao Nguyen ("Sabbat."), Desiree Narayan, Irena ("Anarch."), Dhita
// Choudhair, Domenic Giovanni, Dr. Lawrence Mayhew, Shahara al-Rashwa
// ("Independent.") and Flavia ("Independent: Blood cursed.", a crypt
// trait) print no other text. Sarrasine (ADV, "Camarilla Prince of
// Sydney.") prints only [MERGED] text: its base card entered in round 35
// (`SARRASINE_MERGED`). Dancin' Dana and Zack North (ADV, "Anarch.") print
// only [MERGED] text: their base cards entered in round 33
// (`DANCIN_DANA_MERGED`, `ZACK_NORTH_MERGED`).
// Sundown and Louis Fortier (ADV, "Anarch.") merge with their bases:
// `SUNDOWN_MERGED`, `LOUIS_FORTIER_MERGED`.

/// "Anarch: Callihan gets -1 intercept against Sabbat vampires. [MERGED]
/// Baron of New York." The acting minion's sect read live; an ally has none.
/// Merged: `BOSS_CALLIHAN_MERGED`.
pub static BOSS_CALLIHAN: VampireDef = VampireDef {
    name: "Boss Callihan",
    adv: true,
    printed: &[own(
        Stat::Intercept,
        -1,
        &[R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    ..VAMP
};

/// "Anarch: After Daliah enters combat, she can gain 1 blood." Once each
/// combat she is in, as it begins; at capacity a legal no-op (the excess
/// drains).
pub static DALIAH: VampireDef = VampireDef {
    name: "Daliah",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AddHostBlood(1)],
    )],
    ..VAMP
};

/// "Anarch: If Gengis is blocked by a titled vampire, he does not unlock as
/// normal during your next unlock phase. [MERGED] Gengis gets +1 level of
/// Auspex [aus] and Celerity [cel]." The blocker's title read as it blocks;
/// an unlock effect still unlocks him. Merged: `GENGIS_MERGED`.
pub static GENGIS: VampireDef = VampireDef {
    name: "Gengis",
    adv: true,
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[R::BlockerTitleIn(&[TitleClass::Any])],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Anarch: During your minion phase, Javier can burn 1 blood to unlock a
/// younger ready Anarch. [MERGED] Baron of Barcelona." Any Methuselah's
/// Anarch, younger than Javier, not the acting minion; once in the phase,
/// in torpor or locked too (Dónal O'Connor's template); an unlocked one a
/// legal no-op.
pub static JAVIER_MONTOYA: VampireDef = VampireDef {
    name: "Javier Montoya",
    adv: true,
    abilities: &[JAVIER_UNLOCK],
    ..VAMP
};

const JAVIER_UNLOCK: ModeDef = ModeDef {
    target: target(
        TargetKind::Minion,
        &[
            R::TargetVampire,
            R::ActorReady,
            R::TargetAnarch,
            R::YoungerThanHost,
        ],
    ),
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OwnMinionPhase, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockTarget],
    )
};

/// "Anarch: Cards that cost blood cost Jenna 1 additional blood to play.
/// Sterile." Once every reduction is taken off, if blood is left to pay
/// (ANK 20200709: her player orders a reduction first); sterile is the
/// crypt card's trait.
pub static JENNA_CROSS: VampireDef = VampireDef {
    name: "Jenna Cross",
    printed: &[own(Stat::BloodCostMoreIfAny, 1, &[])],
    ..VAMP
};

/// "Anarch: Marguerite gets +1 strength in combat with a titled vampire.
/// [MERGED] +1 strength." Roy's shape, the title read live. Merged:
/// `MARGUERITE_FOCCART_MERGED`.
pub static MARGUERITE_FOCCART: VampireDef = VampireDef {
    name: "Marguerite Foccart",
    adv: true,
    printed: &[own(Stat::Strength, 1, &[R::OpponentTitled])],
    ..VAMP
};

/// "Anarch: You and Philip can play cards requiring a Ventrue as if he
/// were a Ventrue." Lady Scarlett Churchill's shape: his cards and his
/// Methuselah's, played normally; the card's effects in play do not take
/// him for one (LSJ 20050119, LSJ 20101013).
pub static PHILIP_VAN_VERMEER_IV: VampireDef = VampireDef {
    name: "Philip van Vermeer IV",
    plays_as: Some(PlaysAs {
        clans: &["Ventrue"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Anarch: While Salvador is ready, cards requiring an Anarch cost you and
/// Anarchs you control 1 fewer blood or pool." A baron's card included (LSJ
/// 20080603: `Label::RequiresAnarch`); an Anarch's card off its blood or
/// pool, a master card's or a non-Anarch's off the pool ("you"); locked
/// too, never in torpor.
pub static SALVADOR_GARCIA: VampireDef = VampireDef {
    name: "Salvador Garcia",
    printed: &[
        own(Stat::CostOff, 1, SALVADOR_ANARCH_CARD),
        Printed {
            stat: Stat::CostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: SALVADOR_ANARCH_CARD,
        },
        // "Cost you": the pool of a card a non-Anarch of his Methuselah's
        // plays (Vlad Tepes meeting the requirement; rules-qa 105.3).
        Printed {
            stat: Stat::PoolCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorSectIn(&[
                    Sect::Camarilla,
                    Sect::Sabbat,
                    Sect::Independent,
                    Sect::Laibon,
                ]),
                R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
            ],
        },
        own(
            Stat::SeatCostOff,
            1,
            &[
                R::ThisVampireReady,
                R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
            ],
        ),
    ],
    ..VAMP
};

const SALVADOR_ANARCH_CARD: &[R] = &[
    R::ThisVampireReady,
    R::ActorSectIn(&[Sect::Anarch]),
    R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
];

/// "Anarch: You and Victor can play cards requiring a Camarilla vampire as
/// if Victor were a Camarilla vampire. While Victor is a Baron, you and
/// Victor can play cards requiring a Prince as if Victor were a Prince."
/// The card's own requirements, played normally (LSJ 20050119); its effects
/// in play do not take him for one (LSJ 20101013); no prince's votes (ANK
/// 20231221).
pub static VICTOR_GERARD: VampireDef = VampireDef {
    name: "Victor Gerard",
    printed: &[
        own(Stat::PlaysAsCamarilla, 1, &[]),
        own(
            Stat::PlaysAsPrince,
            1,
            &[R::ActorTitleIn(&[TitleClass::Baron])],
        ),
    ],
    ..VAMP
};

/// "Anarch: Once each turn, an Anarch you control can unlock after
/// successfully equipping with a vehicle from your hand." Synner-G's shape
/// for any of his Methuselah's Anarchs, Vulture locked or in torpor too;
/// once in each Methuselah's turn (ANK 20180719-4); an equip outside an
/// action too (Pier 13; PIB 20150105-2), in the phase it was made.
pub static VULTURE: VampireDef = VampireDef {
    name: "Vulture",
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[
                    R::OwnActing,
                    R::ActingSectIn(&[Sect::Anarch]),
                    R::ActionNotFizzled,
                    R::IsEquipLabeledFromHand(Label::Vehicle),
                ],
                &[Effect::UnlockActing],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            target: Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[
                    R::Controlled,
                    R::TargetSect(Sect::Anarch),
                    R::EquippedOffActionLabeled(Label::Vehicle),
                ],
            }),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[],
                &[Effect::UnlockTarget],
            )
        },
    ],
    ..VAMP
};

// ---- Round 23: The Unaligned -----------------------------------------------
//
// C.J., Dr. Sutton Gassaway, Malcolm, Sanjay Chakrabarti ("Independent."),
// Missy Shillingford ("Sabbat Archbishop of Pittsburgh."), Abid bin Haji and
// Enam ("Camarilla: Blood cursed.", a crypt trait) print no other text.

/// "Independent: Adri gets +1 intercept against Followers of Set." The
/// acting minion's clan (Ministry, the V5 name), read live.
pub static ADRI_THE_SEEKER: VampireDef = VampireDef {
    name: "Adri, The Seeker",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Ministry")])],
    ..VAMP
};

/// "Independent: Rosa gets +1 stealth when employing retainers." On her
/// employ actions, whatever employs (a card's employ too).
pub static ROSA_HERNANDEZ: VampireDef = VampireDef {
    name: "Rosa Hernández",
    printed: &[own(Stat::Stealth, 1, &[R::IsEmploy])],
    ..VAMP
};

/// "Independent: Delizbieta gets +1 intercept during actions directed at a
/// Ravnos you control." An action targeting one, in torpor too; not a
/// bleed at her Methuselah.
pub static DELIZBIETA: VampireDef = VampireDef {
    name: "Delizbieta of the Dark Eyes",
    printed: &[own(Stat::Intercept, 1, &[R::DirectedAtYourClan("Ravnos")])],
    ..VAMP
};

/// "Independent: You and Lisandro can play cards requiring a Samedi or a
/// Ventrue antitribu as if he were of that required clan. +1 stealth." Lady
/// Scarlett Churchill's shape with two clans: played normally (LSJ
/// 20050119), never for the card's effects in play (LSJ 20101013).
pub static LISANDRO_GIOVANNI: VampireDef = VampireDef {
    name: "Lisandro Giovanni",
    printed: &[own(Stat::Stealth, 1, &[])],
    plays_as: Some(PlaysAs {
        clans: &["Samedi", "Ventrue antitribu"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Camarilla: During the first round of combat, Al-Ashrad can use strikes
/// requiring Blood Sorcery [tha] that are not usable during the first
/// round. Blood cursed. [MERGED] Banu Haqim Inner Circle: +1 bleed."
/// Played with Blood Sorcery (rules-qa 38.4). Merged: `AL_ASHRAD_MERGED`.
pub static AL_ASHRAD: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    adv: true,
    printed: &[own(Stat::FirstRoundSorceryStrikes, 1, &[])],
    ..VAMP
};

/// "Independent: If Jocalo is ready after your predator or prey uses a
/// discard phase action, you can look at that Methuselah's hand (after the
/// replacement card is drawn, if any). +1 bleed. +1 hand size." Each
/// discard phase action, its event's play included; +1 bleed and hand size
/// in torpor too (no "if ready").
pub static COUNT_JOCALO: VampireDef = VampireDef {
    name: "Count Jocalo",
    printed: &[
        own(Stat::LooksAfterDiscardAction, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::HandSize, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: After Bez leaves the ready region, discard 2 cards at
/// random." Burned or sent to torpor; his controller's hand, then replaced
/// (Ruxandra's discard at once, ANK 20230404).
pub static BEZ_DUNSIRN: VampireDef = VampireDef {
    name: "Bez Dunsirn",
    riders: &[Rider {
        hook: Hook::HostLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(2)],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Port-au-Prince: Followers of Set controlled by
/// other Methuselahs cannot cast votes or ballots in referendums called by
/// Legba." Ministry, the V5 name, read live; their votes of every source.
pub static LEGBA: VampireDef = VampireDef {
    name: "Legba",
    printed: &[Printed {
        stat: Stat::CastsNoVotesInCallersReferendum,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ministry"), R::ActorOfOtherMethuselah],
    }],
    ..VAMP
};

/// "Independent: /Hesha Ruhadze/ cannot block Elizabeth." Any version,
/// any Methuselah's (Aisling Sturbridge's shape).
pub static ELIZABETH_DIMITROS: VampireDef = VampireDef {
    name: "Elizabeth Dimitros",
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentNamed("Hesha Ruhadze")],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Art is ready during your minion phase, you can
/// unlock a werewolf you control." Once in the phase, locked too (Lord
/// Tremere's template); an unlocked one a legal no-op.
pub static ART_MORGAN: VampireDef = VampireDef {
    name: "Art Morgan",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::TargetSubtypeIn(&[Label::Werewolf])],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Independent: During the polling step of any political action, Enzo can
/// burn 1 blood to get +4 votes against the referendum. [MERGED] If a
/// referendum fails, your prey burns 1 pool." Once a referendum, locked
/// too (ANK 20220705). Unmerged, the [MERGED] text does nothing
/// (`ENZO_GIOVANNI_MERGED`).
pub static ENZO_GIOVANNI_ADV: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    adv: true,
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::ActorNotVotingFor, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::AddVotesAgainst(4)],
    )],
    ..VAMP
};

/// "Independent: Glycon can enter combat with a locked minion as a Ⓓ
/// action." Another Methuselah's ready minion; unlocked by the resolution,
/// the action fizzles.
pub static GLYCON: VampireDef = VampireDef {
    name: "Glycon",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetLocked,
    ])],
    ..VAMP
};

/// "Sabbat: +1 intercept."
pub static IAGO_CASTILLE: VampireDef = VampireDef {
    name: "Iago Castille",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Independent. 1 vote (titled): Imanna gets +1 vote in referendums she
/// calls. Blood cursed." The +1 is not her title's.
pub static IMANNA: VampireDef = VampireDef {
    name: "Imanna",
    printed: &[own(Stat::Votes, 1, &[R::SourceCalledReferendum])],
    ..VAMP
};

const IVAN_DISCOUNT: Printed = own(
    Stat::CostOff,
    2,
    &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
);

/// "Independent: Equipment costs Ivan 2 fewer blood or pool to equip. +1
/// bleed. [MERGED] +1 strength." Off whichever the equipment costs (Kuyén's
/// `CostOff`). Merged: `IVAN_KRENYENKO_MERGED`.
pub static IVAN_KRENYENKO_ADV: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    adv: true,
    printed: &[IVAN_DISCOUNT, own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Lisbon: Karmenita can burn an equipment or a
/// location as a Ⓓ action that costs 1 blood." Any Methuselah's, her own
/// undirected; Diego Giovanni's shape.
pub static KARMENITA_YORYARI: VampireDef = VampireDef {
    name: "Karmenita Yoryari",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::AnyOf(&[
                    &[R::TargetCard(CardFilter::Location)],
                    &[R::TargetCard(CardFilter::Type(CardType::Equipment))],
                ])],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(1),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: If Lupo is ready during your unlock phase, another ready
/// Giovanni you control can gain 1 blood." Once each unlock phase (rules-qa
/// 6.6).
pub static LUPO_GIOVANNI: VampireDef = VampireDef {
    name: "Lupo Giovanni",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorReady,
                R::ActorClan("Giovanni"),
                R::NotHost,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Independent: After a minion in combat with Madeleine leaves the ready
/// region, their controller burns 1 pool." Egidia Arrú's rider.
pub static MADELEINE_GIOVANNI: VampireDef = VampireDef {
    name: "Madeleine Giovanni",
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla Prince of Athens: During the polling step of any referendum,
/// Rebekah can discard a card requiring Auspex [aus] to get +2 votes. Blood
/// cursed." Once a referendum (Modius's shape), a blood hunt's too.
pub static REBEKAH: VampireDef = VampireDef {
    name: "Rebekah",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("aus"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(2)],
        )
    }],
    ..VAMP
};

/// "Sabbat priscus: Vestgeir can play a political action card from another
/// Methuselah's ash heap as if it were in your hand; when that card would
/// be burned, instead remove it from the game. +1 bleed." The card stays
/// its owner's, removed to their removed cards (as The Erciyes Fragments',
/// rules-qa 60.19); played from there, not replaced.
pub static VESTGEIR: VampireDef = VampireDef {
    name: "Vestgeir",
    printed: &[
        own(Stat::PlaysPoliticalFromOthersAsh, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

// ---- Round 24: Lost Kindred, Twilight Rebellion, Sword of Caine -----------
//
/// "Sabbat: While Hagar is ready, you get +1 hand size. While he is
/// unlocked, you do not replace cards you play during your turn until he
/// locks or your turn ends. Black Hand." Held cards count against the hand
/// size (ANK 20180318); the longest delay wins (LSJ 20070320-1).
pub static HAGAR_STONE: VampireDef = VampireDef {
    name: "Hagar Stone",
    printed: &[
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
        own(Stat::HoldsReplacementsWhileUnlocked, 1, &[]),
    ],
    ..VAMP
};

/// "Anarch: When you put a younger vampire in play from your uncontrolled
/// region, that vampire may burn a blood to become anarch. +1 strength."
pub static JACK_DRAKE: VampireDef = VampireDef {
    name: "Jack Drake",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::YoungerEntrantsMayTurnAnarch, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Calvin may add a blood to an anarch as a +1 stealth action.
/// Once each turn, an anarch may add a blood to Calvin as a +1 stealth
/// action." Any Methuselah's anarch, once in each player's turn (ANK
/// 20180719-4); directed when it is another Methuselah's Calvin.
pub static CALVIN_CLEAVER: VampireDef = VampireDef {
    name: "Calvin Cleaver",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[R::TargetVampire, R::TargetAnarch]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Anarch])],
            target: target(TargetKind::Minion, &[R::TargetIsHost]),
            terms: None,
            waives_needed: false,
            limit: Some(Limit::PerTurn),
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: When Topaz successfully equips from your hand, you may look
/// at your prey's hand, and Topaz may take an equipment from it instead
/// (discard the original equipment card)."
pub static TOPAZ: VampireDef = VampireDef {
    name: "Topaz",
    printed: &[own(Stat::SwapsEquipmentFromPrey, 1, &[])],
    ..VAMP
};

/// "Independent: Marie-Pierre can lock after a combat involving another
/// Samedi you control to enter combat with the opposing minion. She cannot
/// block older vampires." Not acting (ANK 20180929); the combat's
/// after-combat effects are lost, unlocks kept (LSJ 19980109, RTR 20020501).
pub static MARIE_PIERRE: VampireDef = VampireDef {
    name: "Marie-Pierre",
    printed: &[own(Stat::CannotBlock, 1, &[R::OpponentOlder])],
    riders: &[Rider {
        hook: Hook::OwnClanCombatEnded,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayJoinCombat("Samedi")],
    }],
    ..VAMP
};

// Antoine, The Lost, Clifton Derrik, Louis Fortier, Mister Schwartz
// ("Camarilla."), Lailah ("Sabbat."), Gatjil Munyarryun, Marge Khan, Nails,
// Rashid Stockton ("Sabbat. Black Hand.", a crypt trait) and Handsome Dan
// ("Anarch: Flight.", a crypt Discipline) print no other text.

/// "Camarilla: An older vampire opposing Andy gets one optional press each
/// combat." His opponent's press, read as the combat starts.
pub static ANDY: VampireDef = VampireDef {
    name: "Andy",
    printed: &[Printed {
        stat: Stat::CombatPress,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Once each round, if the range is long, Ash may
/// strike for 1R aggravated damage." Black Hand generated.
pub static ASH_HARRISON: VampireDef = VampireDef {
    name: "Ash Harrison",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::RangeLong],
        Limit::PerRound,
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: true,
        })],
    )],
    ..VAMP
};

/// "Sabbat: If Castiel is in combat and does not have a melee weapon before
/// range is determined, he can equip with a melee weapon from your hand
/// (requirements and cost apply as normal)." `WEAPON_FROM_HAND`'s shape,
/// melee only, as often as he holds none.
pub static CASTIEL: VampireDef = VampireDef {
    name: "Castiel",
    abilities: &[ModeDef {
        terms: Some(Terms::EquipFromHand {
            filter: CardFilter::MeleeWeapon,
            blood_share: false,
        }),
        ..mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[R::ActorWithout(super::Holding::MeleeWeapon)],
            &[Effect::EquipNamed],
        )
    }],
    ..VAMP
};

/// "Camarilla: Titled vampires get +1 intercept when attempting to block
/// Dirk." The blocker's title, read live.
pub static DIRK: VampireDef = VampireDef {
    name: "Dirk",
    printed: &[own(Stat::InterceptAgainst, 1, &[R::OpponentTitled])],
    ..VAMP
};

/// "Independent: Once each round of combat, Jean can burn 1 blood to make
/// the damage from his hand strikes aggravated that round." Crossbreaker's.
pub static JEAN_LISLE: VampireDef = VampireDef {
    name: "Jean Lisle",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat: +2 strength."
pub static KHURSHID: VampireDef = VampireDef {
    name: "Khurshid",
    printed: &[own(Stat::Strength, 2, &[])],
    ..VAMP
};

/// "Camarilla: Marguerite gets +1 intercept vs. political actions." The
/// base card (the advanced one is `MARGUERITE_FOCCART`).
pub static MARGUERITE_FOCCART_BASE: VampireDef = VampireDef {
    name: "Marguerite Foccart",
    printed: &[own(Stat::Intercept, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Sabbat: Once each combat, Michaela can burn 1 blood to cancel a grapple
/// or aim card as it is played by an opposing minion, and its cost is not
/// paid." Sword of the Archangel's cancel, without its clan.
pub static MICHAELA: VampireDef = VampireDef {
    name: "Michaela",
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::PlayedLabeledByOpponent(&[Label::Grapple, Label::Aim]),
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::CancelPlayed { refund: true },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Damage from Nizzam's hand strikes is aggravated. Black Hand."
/// Black Hand generated.
pub static NIZZAM_AL_LATIF: VampireDef = VampireDef {
    name: "Nizzam al-Latif",
    printed: &[own(Stat::AggravatedHandStrikes, 1, &[])],
    ..VAMP
};

/// "Sabbat. Black Hand: While you have the Edge, Ondine gets +1 stealth when
/// bleeding. +1 strength." Black Hand generated.
pub static ONDINE_BOUDICCA_SINCLAIR: VampireDef = VampireDef {
    name: "Ondine \"Boudicca\" Sinclair",
    printed: &[
        own(Stat::Stealth, 1, &[R::HasEdge, R::IsBleed]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: During a bleed action, Sheela Na Gig can lock to give an acting
/// Tremere antitribu you control +1 bleed. Flight. Tremere antitribu
/// slave." Daria's shape; Flight generated.
pub static SHEELA_NA_GIG: VampireDef = VampireDef {
    name: "Sheela Na Gig",
    abilities: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::HostUnlocked,
                R::OtherActingClan("Tremere antitribu"),
                R::OwnActing,
                R::IsBleed,
            ],
            &[Effect::LockActor, bleed(1, false)],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Sabbat: Stephen gets +1 bleed against a Methuselah who controls a ready
/// Tremere. +1 stealth."
pub static STEPHEN_BATESON: VampireDef = VampireDef {
    name: "Stephen Bateson",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Tremere"],
                not: false,
            }],
        ),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: During a bleed action, Toby can burn a blood to give an
/// acting anarch +1 bleed." Anu Diptinatpa's shape: any Methuselah's
/// anarch, once each action.
pub static TOBY: VampireDef = VampireDef {
    name: "Toby",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::IsBleed,
                R::ActingSectIn(&[Sect::Anarch]),
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Sabbat: While Angelique is ready, cards requiring Necromancy [nec] cost
/// Harbingers of Skulls you control 1 fewer blood." Herself included;
/// requiring = played using it (rules-qa 38.4).
pub static ANGELIQUE: VampireDef = VampireDef {
    name: "Angelique",
    printed: &[
        own(
            Stat::BloodCostOff,
            1,
            &[R::ThisVampireReady, R::PlayedRequiresDiscipline("nec")],
        ),
        Printed {
            stat: Stat::BloodCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorClan("Harbinger of Skulls"),
                R::PlayedRequiresDiscipline("nec"),
            ],
        },
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Non-Camarilla vampires you control get +1 stealth
/// on equip actions." Herself included; Black Hand generated.
pub static CARMEN: VampireDef = VampireDef {
    name: "Carmen",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsEquipAction, NON_CAMARILLA]),
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::IsEquipAction, NON_CAMARILLA],
        },
    ],
    ..VAMP
};

/// "Camarilla: Cards requiring a Gargoyle cost Chalcedony 1 fewer blood or
/// pool. Flight. Tremere slave." Flight generated.
pub static CHALCEDONY: VampireDef = VampireDef {
    name: "Chalcedony",
    printed: &[own(
        Stat::CostOff,
        1,
        &[R::PlayedCard(CardFilter::Clan("Gargoyle"))],
    )],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Sabbat: Fairuza may burn 1 blood or life from a minion controlled by
/// your prey as a Ⓓ action. She gets -1 bleed when bleeding a Methuselah
/// who controls a ready minion."
pub static FAIRUZA: VampireDef = VampireDef {
    name: "Fairuza",
    printed: &[own(Stat::Bleed, -1, &[R::TargetSeatControlsReadyMinion])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::ControlledByPrey],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetBurnLife(1),
        ],
    )],
    ..VAMP
};

/// "Sabbat: You can burn the top card of the target Methuselah's library
/// after Hecate bleeds successfully." After resolution, once that action
/// (Gostoso's shape); none with that library empty or its Methuselah
/// ousted (D14, rules-qa 78.20).
pub static HECATE: VampireDef = VampireDef {
    name: "Hecate",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedSuccessful,
                R::BledLibraryNotEmpty,
            ],
            &[Effect::BurnBledLibraryTop(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Jun is in torpor, vampires with Blood Sorcery [tha]
/// controlled by your predator get +1 bleed."
pub static LIN_JUN: VampireDef = VampireDef {
    name: "Lin Jun",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::SourceInTorpor,
            R::ActorOfSourcesPredator,
            R::ActorHasDiscipline("tha"),
        ],
    }],
    ..VAMP
};

/// "Camarilla: Preston gets +1 bleed when bleeding a Methuselah who
/// controls a ready ally."
pub static PRESTON_VARRICK: VampireDef = VampireDef {
    name: "Preston Varrick",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatControlsReadyAlly])],
    ..VAMP
};

/// "Sabbat. Black Hand: Shaggydog gets an optional press on the first round
/// of combat." Black Hand generated.
pub static SHAGGYDOG: VampireDef = VampireDef {
    name: "Shaggydog",
    printed: &[own(Stat::FirstRoundPress, 1, &[])],
    ..VAMP
};

/// "Camarilla: While Tarautas is ready, Blood Doll and Minion Tap cards
/// cost an additional pool." Every Methuselah's.
pub static TARAUTAS: VampireDef = VampireDef {
    name: "Tarautas",
    pool_surcharge: &["Blood Doll", "Minion Tap"],
    ..VAMP
};

/// "Sabbat. Black Hand: Zubeida gets +1 bleed when bleeding a Methuselah
/// who controls no ready vampires with capacity above 6. Scarce. Sterile."
/// Traits generated.
pub static ZUBEIDA: VampireDef = VampireDef {
    name: "Zubeida",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatNoReadyCapacityAbove(6)])],
    ..VAMP
};

/// "Sabbat: On any round after the first, Arianne may strike to end combat
/// and inflict 1 damage on the opposing minion after combat ends."
pub static ARIANNE_THE_CONQUEROR: VampireDef = VampireDef {
    name: "Arianne, The Conqueror",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::NotFirstRound],
        &[
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            Effect::DamageAfterCombat(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Once each combat, Laecanus can press to end combat. Frenzy
/// cards cannot be played on him."
pub static LAECANUS: VampireDef = VampireDef {
    name: "Laecanus",
    printed: &[own(Stat::FrenzyImmune, 1, &[])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[],
        Limit::PerCombat,
        &[Effect::EndPressThisRound],
    )],
    ..VAMP
};

/// "Independent: Minions opposing Jeanne take 2 environmental damage each
/// round during normal strike resolution at close range. +1 bleed."
pub static MAMBO_JEANNE: VampireDef = VampireDef {
    name: "Mambo Jeanne",
    printed: &[
        own(Stat::EnvironmentalClose, 2, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Nuriel gets 1 optional additional strike (limited) during the
/// first round of combat. He inflicts +1 damage with melee weapons."
pub static NURIEL: VampireDef = VampireDef {
    name: "Nuriel",
    printed: &[own(Stat::MeleeDamage, 1, &[])],
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerRound,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: true,
        }],
    )],
    ..VAMP
};

/// "Advanced, Camarilla: During your master phase, you may look at the top
/// X cards of your library, where X is the number of Gehenna cards in play.
/// Older vampires do not lock for successfully blocking Adams."
pub static REVEREND_ADAMS_ADV: VampireDef = VampireDef {
    name: "Reverend Adams",
    adv: true,
    printed: &[own(Stat::BlockerDoesNotLock, 1, &[R::OpponentOlder])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::GehennaInPlay(1), R::LibraryAtLeast(1)],
        &[Effect::LookAtLibraryTopPerGehenna],
    )],
    ..VAMP
};

/// "Camarilla: Once each referendum, Sean may lock or burn a blood to gain
/// 2 votes. He may burn a boon as a +1 stealth Ⓓ action."
pub static SEAN_RYCEK: VampireDef = VampireDef {
    name: "Sean Rycek",
    abilities: &[
        ability(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostUnlocked],
            Limit::PerReferendumCard,
            &[Effect::LockHost, Effect::AddVotes(2)],
        ),
        ability(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            Limit::PerReferendumCard,
            &[Effect::HostBurnBlood(1), Effect::AddVotes(2)],
        ),
        printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::TargetCard(CardFilter::HasLabel(Label::Boon))],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..VAMP
};

// ---- Round 25: Ebony Kingdom, Blood Shadowed Court vampires ----
/// "Laibon: During your master phase, you may draw a card and move a card
/// from your hand to either your ash heap or the top of your library."
/// Once in it (rules-qa 6.6); the move after the draw.
pub static AISATA_SWANOU: VampireDef = VampireDef {
    name: "Aisata Swanou",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady],
        &[Effect::DrawThenHandCardAway],
    )],
    ..VAMP
};

/// "Camarilla: When you play an investment card, add an additional counter
/// to it from the blood bank." In play, an investment card entering play
/// (Secret Horde, Swiss Cut; `Engine::investment_played`).
pub static ALAN_SOVEREIGN: VampireDef = VampireDef {
    name: "Alan Sovereign",
    riders: &[Rider {
        hook: Hook::InvestmentPlayed,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..VAMP
};

/// Merged Alan Sovereign (rulebook "Advanced"): the base card's extra
/// counter, the advanced card's payment, and "[MERGED] During your master
/// phase, if Alan is ready, you may move a counter from any investment card
/// to your pool": once in it (rules-qa 6.6); any Methuselah's, where his
/// payment says "you control".
pub static ALAN_SOVEREIGN_MERGED: VampireDef = VampireDef {
    name: "Alan Sovereign",
    adv: true,
    printed: &[ALAN_INVESTMENTS_PAY],
    riders: ALAN_SOVEREIGN.riders,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::TargetCard(CardFilter::HasLabel(Label::Investment))],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady],
            &[Effect::TargetCardCounterToPool],
        )
    }],
    ..VAMP
};

/// "Sabbat: If Alejandro is ready, he may lock before range is determined
/// in any combat that does not involve him to inflict 1 unpreventable
/// damage on each combatant." Any Methuselah's combat.
pub static ALEJANDRO_AGUIRRE: VampireDef = VampireDef {
    name: "Alejandro Aguirre",
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[R::HostReady, R::HostUnlocked],
        &[Effect::LockHost, Effect::DamageEachCombatantBeforeRange(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Alfred gets -1 strength in combat with an ally."
pub static ALFRED_BENEZRI: VampireDef = VampireDef {
    name: "Alfred Benezri",
    printed: &[own(Stat::Strength, -1, &[R::OpponentAlly])],
    ..VAMP
};

/// "Camarilla: During your unlock phase and your discard phase, if Alonzo
/// is ready, you may burn the Edge to look at another Methuselah's hand."
pub static ALONZO_GUILLEN: VampireDef = VampireDef {
    name: "Alonzo Guillen",
    abilities: &[
        alonzo_look(&[Window::UnlockPhaseOwn]),
        alonzo_look(&[Window::DiscardPhase]),
    ],
    ..VAMP
};

/// Alonzo Guillen: the Edge for another Methuselah's hand.
const fn alonzo_look(windows: &'static [Window]) -> ModeDef {
    ModeDef {
        target: target(TargetKind::Seat, &[R::NotSelf]),
        ..mode_of(
            windows,
            Actor::Host,
            &[R::HostReady, R::HasEdge],
            &[Effect::BurnEdge, Effect::PeekHand],
        )
    }
}

/// "Camarilla: After combat with Amelia, the opposing minion burns 1 blood
/// or life."
pub static AMELIA_THE_BLOOD_RED_TEARS: VampireDef = VampireDef {
    name: "Amelia, The Blood Red Tears",
    printed: &[own(Stat::AfterCombatOpponentBurns, 1, &[])],
    ..VAMP
};

/// "Camarilla Tremere Justicar: If there are any other justicars ready,
/// Anastasz gets 1 fewer vote from his justicar title. Anastasz may steal 1
/// blood as a ranged strike."
pub static ANASTASZ_DI_ZAGREB: VampireDef = VampireDef {
    name: "Anastasz di Zagreb",
    printed: &[own(
        Stat::Votes,
        -1,
        &[R::OtherReadyTitled(&[TitleClass::Justicar])],
    )],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::StealBlood {
            n: 1,
            ranged: true,
        })],
    )],
    ..VAMP
};

/// "Camarilla primogen: Annabelle can give Toreador vampires +1 bleed for
/// the remainder of the turn as a +1 stealth action that costs 1 blood. If
/// that action is successful, Annabelle unlocks." Every Methuselah's
/// Toreador, one arriving later too (LSJ 20030811).
pub static ANNABELLE_TRIABELL_G3: VampireDef = VampireDef {
    name: "Annabelle Triabell",
    group: Some(3),
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::ClanBleedThisTurn("Toreador", 1),
            Effect::UnlockActor,
        ],
    )],
    ..VAMP
};

/// "Sabbat bishop: Antonio gets +1 stealth when equipping with a weapon.
/// During your discard phase, Antonio may burn 1 blood to unlock."
pub static ANTONIO_VERADAS: VampireDef = VampireDef {
    name: "Antonio Veradas",
    printed: &[own(Stat::Stealth, 1, &[R::IsEquipWeaponFromHand])],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Laibon: If Arriette has no Orun, she gets -1 bleed."
pub static ARRIETTE_SYLLA: VampireDef = VampireDef {
    name: "Arriette Sylla",
    printed: &[own(
        Stat::Bleed,
        -1,
        &[R::SourceHoldsNone(super::Holding::Named("Orun"))],
    )],
    ..VAMP
};

/// "Camarilla: Vampires of capacity 3 or less controlled by your prey or
/// predator get -1 stealth when Barth is ready and unlocked."
pub static BARTH: VampireDef = VampireDef {
    name: "Barth",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: -1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::HostUnlocked,
            R::ActorOfSourcesPreyOrPredator,
            R::ActorCapacityAtMost(3),
        ],
    }],
    ..VAMP
};

/// "Advanced, Laibon: Batsheva gets +1 strength in combat with a
/// Malkavian. [MERGED] +1 strength (in addition to her bonus against
/// Malkavian and Tzimisce)." Merged: `BATSHEVA_MERGED`.
pub static BATSHEVA_ADV: VampireDef = VampireDef {
    name: "Batsheva",
    adv: true,
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Malkavian")])],
    ..VAMP
};

/// A move of a count of the acting vampire's blood to an uncontrolled
/// vampire matching `filter`, a printed action (Casino Reeds, Zayyat).
const fn uncontrolled_move(
    filter: &'static [R],
    requires: &'static [R],
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Uncontrolled,
            filter,
        }),
        requires,
        ..printed_action(None, effects)
    }
}

const CASINO_FILTER: &[R] = &[R::Younger, R::TargetClan("Nosferatu")];

/// "Camarilla Prince of Seattle: Casino may move up to 3 blood from himself
/// to a younger Nosferatu in your uncontrolled region as an action. Casino
/// inflicts +1 damage with ranged strikes (even at close range)." The
/// amount named as the action is declared, what he has of it moved as it
/// resolves (D1, rules-qa 111.51): one action a count, 1 to 3, as Zayyat's,
/// and 0, a legal no-op (D14, rules-qa 68.5, 73.3).
pub static CASINO_REEDS: VampireDef = VampireDef {
    name: "Casino Reeds",
    printed: &[own(Stat::RangedStrikeDamage, 1, &[])],
    abilities: &[
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(3)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(3),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// Cesewayo (advanced): "During an action directed at you, Cesewayo may
/// lock an Aye on him to unlock." Once each such action (rules-digest D7).
const CESEWAYO_AYE: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ReactionDuringAction, Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::DirectedAtYou,
            R::HostLocked,
            R::ActorHoldsUnlocked(super::Holding::Named("Aye"), 1),
        ],
        &[
            Effect::LockActorHeld(super::Holding::Named("Aye"), 1),
            Effect::UnlockActor,
        ],
    )
};

/// "Advanced, Laibon magaji: During an action directed at you, Cesewayo may
/// lock an Aye on him to unlock. [MERGED] Cesewayo gets two additional
/// votes." Merged: `CESEWAYO_MERGED`.
pub static CESEWAYO_ADV: VampireDef = VampireDef {
    name: "Cesewayo",
    adv: true,
    abilities: &[CESEWAYO_AYE],
    ..VAMP
};

/// Cesewayo merged: his base card's intercept, the Aye, two more votes.
pub static CESEWAYO_MERGED: VampireDef = VampireDef {
    name: "Cesewayo",
    adv: true,
    printed: &[own(Stat::Votes, 2, &[])],
    abilities: &[CESEWAYO.abilities[0], CESEWAYO_AYE],
    ..VAMP
};

/// "Camarilla Nosferatu Justicar: Once per turn, when Cock Robin
/// successfully performs an action that requires Animalism [ani], he
/// unlocks at the end of the action. +1 strength."
pub static COCK_ROBIN: VampireDef = VampireDef {
    name: "Cock Robin",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::UnlockAfterAniAction, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: David gets +1 intercept when attempting to block a vampire of
/// capacity 2 or less."
pub static DAVID_MORGAN: VampireDef = VampireDef {
    name: "David Morgan, The Scourge",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(2)],
    )],
    ..VAMP
};

/// "Camarilla: If Enid Blount is in your ready region, Edith gets an
/// optional maneuver and an optional press each combat."
pub static EDITH_BLOUNT: VampireDef = VampireDef {
    name: "Edith Blount",
    abilities: &[
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::OwnReadyNamed("Enid Blount")],
            Limit::PerCombat,
            &[Effect::Maneuver],
        ),
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[R::OwnReadyNamed("Enid Blount")],
            Limit::PerCombat,
            &[Effect::OptionalPress],
        ),
    ],
    ..VAMP
};

/// "Sabbat: If Edward is ready, you can use a master phase action to
/// increase your hand size by 1 card for the remainder of the turn. Edward
/// can look at your prey's hand as a +1 stealth Ⓓ action that costs 1
/// blood."
pub static EDWARD_NEALLY: VampireDef = VampireDef {
    name: "Edward Neally",
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady, R::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::HandSizeBonusUntilEndOfTurn(1),
            ],
        ),
        printed_action(
            target(TargetKind::Seat, &[R::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::PeekHand,
            ],
        ),
    ],
    ..VAMP
};

/// Ellison Humboldt: a ready prince's votes and ballots cast as his
/// controller wishes.
const fn ellison_force(favor: bool) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerReferendumCard),
        target: target(
            TargetKind::Minion,
            &[R::TargetTitleIn(&[TitleClass::Prince]), R::ActorReady],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            match favor {
                true => &[Effect::HostBurnBlood(1), Effect::CastTargetVotes(true)],
                false => &[Effect::HostBurnBlood(1), Effect::CastTargetVotes(false)],
            },
        )
    }
}

/// "Camarilla primogen: Princes cannot block Ellison. During a referendum,
/// Ellison may burn a blood to force a ready prince to cast votes and
/// ballots as Ellison's controller wishes. This can change the prince's
/// votes and ballots."
pub static ELLISON_HUMBOLDT: VampireDef = VampireDef {
    name: "Ellison Humboldt",
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentTitleIn(&[TitleClass::Prince])],
    )],
    abilities: &[ellison_force(true), ellison_force(false)],
    ..VAMP
};

/// "Camarilla: If Edith Blount is in your ready region, she may burn a
/// blood to give Enid +1 stealth for the current action."
pub static ENID_BLOUNT: VampireDef = VampireDef {
    name: "Enid Blount",
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            R::ActorActing,
            R::StealthNeeded,
            R::OwnReadyNamed("Edith Blount"),
        ],
        &[Effect::NamedPaysForStealth("Edith Blount")],
    )],
    ..VAMP
};

/// "Camarilla: Actions to recruit or employ mages cost Erichtho 1 less pool
/// or blood." Actions only: not a mage put in play another way, Piper's
/// (LSJ 20090115-1).
pub static ERICHTHO: VampireDef = VampireDef {
    name: "Erichtho",
    printed: &[own(
        Stat::ActionRecruitCostOff,
        1,
        &[R::PlayedCard(CardFilter::HasLabel(Label::Mage))],
    )],
    ..VAMP
};

/// "Camarilla: When Esau declares a bleed action, he may burn 1 blood to
/// flip a coin. If it's heads, Esau gets an additional +1 bleed for that
/// action. +1 bleed."
pub static ESAU: VampireDef = VampireDef {
    name: "Esau",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::CoinFlipBleed(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Miami: If Fleurdumal is blocked, she may burn 1
/// blood before combat to force the opposing minion's controller to play
/// with an open hand during the resulting combat."
pub static FLEURDUMAL: VampireDef = VampireDef {
    name: "Fleurdumal",
    abilities: &[ability(
        &[Window::ActionBlocked],
        Actor::Host,
        &[R::ActorActing, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::BlockerControllerOpenHand],
    )],
    ..VAMP
};

/// "Camarilla: During your unlock phase, if Gemini is ready, you may move a
/// blood from a minion in your prey's uncontrolled region to his or her
/// pool." Its owner's pool, the prey's.
pub static GEMINI: VampireDef = VampireDef {
    name: "Gemini",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[
            R::HostReady,
            R::PreyUncontrolledHasBlood { transfers: false },
        ],
        &[Effect::PreyUncontrolledBloodToPool(1)],
    )],
    ..VAMP
};

/// "Camarilla: Any Brujah controlled by another Methuselah can take a Ⓓ
/// action to unlock Gengis and take control of him until the end of the
/// turn. Gengis cannot block that action." The action requires a Brujah
/// (LSJ 20080604).
pub static GENGIS_G3: VampireDef = VampireDef {
    name: "Gengis",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Brujah")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetCannotBlock,
                Effect::UnlockAndControlTargetUntilEndOfTurn,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, if Gerard is ready, you may look
/// at 1 card at random from your prey's hand."
pub static GERARD_RAFIN: VampireDef = VampireDef {
    name: "Gerard Rafin",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::LookAtRandomPreyHandCard { discard_if: None }],
    )],
    ..VAMP
};

/// "Camarilla Primogen: If a younger vampire attempts to block Gracis and
/// fails, lock that vampire at the end of the action."
pub static GRACIS_NOSTINUS: VampireDef = VampireDef {
    name: "Gracis Nostinus",
    printed: &[own(Stat::LockFailedYoungerBlockers, 1, &[])],
    ..VAMP
};

static HORATIO_BALLARD_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::CallerTitle(Title::Prince("Chicago")),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla: If Horatio doesn't have a title, he can call a referendum to
/// become the Prince of Chicago as a +1 stealth political action." Not
/// once no longer Camarilla (LSJ 20030202, on Maxwell's same text).
pub static HORATIO_BALLARD: VampireDef = VampireDef {
    name: "Horatio Ballard",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[R::ActorUntitled, R::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&HORATIO_BALLARD_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If you control the Edge, Hrothulf can burn it to enter
/// combat with a ready minion controlled by another Methuselah as a Ⓓ
/// action." The Edge burned as it resolves.
pub static HROTHULF: VampireDef = VampireDef {
    name: "Hrothulf",
    abilities: &[ModeDef {
        requires: &[R::HasEdge],
        ..printed_action(
            target(TargetKind::Minion, &[R::NotControlled, R::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnEdge,
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: You get 2 additional votes in any referendum to call a blood
/// hunt on Ilyana. Once each action, Ilyana may burn 1 blood to get +1
/// intercept."
pub static ILYANA_RAVIDOVICH: VampireDef = VampireDef {
    name: "Ilyana Ravidovich",
    printed: &[own(Stat::OwnerVotesInOwnBloodHunt, 2, &[])],
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, roll a 6-sided die. On a 1
/// or 2, Ozzy gets +1 stealth, on a 5 or 6, Ozzy gets -1 bleed and +1
/// strength. This effect lasts until your next unlock phase."
pub static OZZY_HYDE_WHITE: VampireDef = VampireDef {
    name: "J. Oswald \"Ozzy\" Hyde-White",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::UnlockDieRoll(&[
            (1, 2, &[Lasting::Stealth(1)]),
            (5, 6, &[Lasting::Bleed(-1), Lasting::Strength(1)]),
        ])],
    }],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, you may look at 1 card at
/// random from your predator's hand, and Jara may burn 1 blood to exchange
/// that card with a card from your predator's ash heap."
pub static JARA_DRORY: VampireDef = VampireDef {
    name: "Jara Drory",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::LookAtRandomPredatorHandMayExchange],
    )],
    ..VAMP
};

/// "Camarilla Brujah Justicar: Jaroslav inflicts +2 damage with melee
/// weapons. He can inflict 1 damage on each of your prey's Sabbat vampires
/// as a Ⓓ action. +1 intercept."
pub static JAROSLAV_PASCEK: VampireDef = VampireDef {
    name: "Jaroslav Pascek",
    printed: &[own(Stat::MeleeDamage, 2, &[]), own(Stat::Intercept, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Seat, &[R::TargetPrey]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageSeatSectVampires {
                sect: Sect::Sabbat,
                n: 1,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Jason is blocked, the blocking vampire burns 1
/// blood after the resulting combat. Once per action, Jason can burn 1
/// blood to get +1 bleed."
pub static JASON_THE_WORLDS_VOICE: VampireDef = VampireDef {
    name: "Jason, The World's Voice",
    printed: &[own(Stat::BlockerBurnsAfterBlockedCombat, 1, &[])],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// Jibade el-Bahrawi: X Aye for X damage prevented.
const fn jibade(kind: TargetKind, actor: Actor) -> ModeDef {
    ModeDef {
        windows: &[Window::CombatDamagePrevention],
        actor,
        requires: &[R::HostReady, R::HostBloodAtLeast(1)],
        target: Some(TargetSpec {
            kind,
            filter: match kind {
                TargetKind::Card => &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::TargetInCombatWithDamage,
                ],
                _ => &[R::TargetAlly, R::TargetInCombatWithDamage],
            },
        }),
        terms: Some(Terms::XUnlockedHeld(super::Holding::Named("Aye"))),
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::HostBurnBlood(1),
            Effect::LockHostHeldX(super::Holding::Named("Aye")),
            Effect::PreventOnTargetXPlus(0),
        ],
    }
}

/// "Advanced, Laibon: If Jibade is ready, he may burn a blood and lock X Aye
/// on him to prevent X damage to any ally or retainer in combat." Merged:
/// `JIBADE_EL_BAHRAWI_MERGED`.
pub static JIBADE_EL_BAHRAWI_ADV: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    adv: true,
    abilities: &[
        jibade(TargetKind::Minion, Actor::Host),
        jibade(TargetKind::Minion, Actor::HostOutOfCombat),
        jibade(TargetKind::Card, Actor::Host),
        jibade(TargetKind::Card, Actor::HostOutOfCombat),
    ],
    ..VAMP
};

/// "Camarilla: Allies and retainers cost Joshua 1 less pool or blood to
/// recruit or employ. He gets +2 strength in combat with a Sabbat vampire."
pub static JOSHUA_TARNOPOLSKI: VampireDef = VampireDef {
    name: "Joshua Tarnopolski",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::AllyOrRetainer)],
        ),
        own(
            Stat::Strength,
            2,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Sabbat])],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 strength. Julio may burn a blood to get +1 intercept
/// when attempting to block a Camarilla vampire." Each time intercept is
/// needed, several times an action (LSJ 20040617).
pub static JULIO_MARTINEZ: VampireDef = VampireDef {
    name: "Julio Martinez",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
            R::ActingVampire,
            R::ActingSectIn(&[Sect::Camarilla]),
        ],
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Advanced, Laibon: Kamiri can inflict 2 unpreventable damage on a minion
/// as a Ⓓ action. [MERGED] Once each action, Kamiri may burn 1 blood to
/// give an acting Laibon +1 stealth." Unmerged, the [MERGED] text does
/// nothing (`KAMIRI_WA_ITHERERO_MERGED`).
pub static KAMIRI_WA_ITHERERO_ADV: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    adv: true,
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::OtherThanActor]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageTarget(2),
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: If another ready vampire you control is a prince,
/// Katarina gets +1 stealth."
pub static KATARINA_KORNFELD: VampireDef = VampireDef {
    name: "Katarina Kornfeld",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::ControlsReadyTitledOther(&[TitleClass::Prince])],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your master phase, if Khalid is ready, you
/// may use a master phase action and discard a card that requires
/// Obfuscate [obf] from your hand to gain a pool."
pub static KHALID: VampireDef = VampireDef {
    name: "Khalid",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("obf"),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady, R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may look at the top card of
/// your library, and Kurt may burn 1 blood to move that card to the bottom
/// of your library. +1 intercept." Once each unlock phase; the move chosen
/// after the look (`Interrupt::MayBottomLooked`), not offered without the
/// blood; from torpor too (no "if ready").
pub static KURT_DENSCH: VampireDef = VampireDef {
    name: "Kurt Densch",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::LibraryAtLeast(1)],
        &[
            Effect::LookAtLibraryTop(1),
            Effect::MayBottomLookedForBlood(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Kyoko cannot hunt as normal. She may hunt by stealing a
/// blood from another ready vampire as a +1 stealth Ⓓ action." A hunt
/// (rules-qa 72.1), once each turn (RBK), its hunt bonus more blood from
/// the target (RTR 20030519), unsuccessful with none taken (LSJ
/// 20050720-2); a card's hunt (Abactor) stays hers with its own text (LSJ
/// 20090606), and an empty Kyoko must take this one.
pub static KYOKO_SHINSEGAWA: VampireDef = VampireDef {
    name: "Kyoko Shinsegawa",
    printed: &[own(Stat::CannotHunt, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..printed_action(
            target(TargetKind::Minion, &[R::TargetVampire, R::OtherThanActor]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::StealBloodFromTarget(1),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: Lille gets +1 bleed when bleeding a Methuselah who
/// controls a ready Sabbat vampire. During your master phase, you may use
/// a master phase action to discard a card from your hand." The bled
/// Methuselah's, read live; each discard spends a master phase action, the
/// card replaced, from torpor too.
pub static LILLE_HAAKE: VampireDef = VampireDef {
    name: "Lille Haake",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Sabbat,
            not: false,
        }],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction],
        )
    }],
    ..VAMP
};

/// "Laibon: Luanda gets +1 strength for each Orun he has." Cards named
/// Orun on him, read live.
pub static LUANDA_MAGERE: VampireDef = VampireDef {
    name: "Luanda Magere",
    printed: &[Printed {
        stat: Stat::Strength,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::Held(crate::cards::Holding::Named("Orun")),
        requires: &[],
    }],
    ..VAMP
};

/// "Camarilla Prince of Houston: Once each turn, when Lucas blocks an
/// action, he may burn a blood instead of locking for the successful block
/// (before combat occurs)." Once in each Methuselah's turn (ANK
/// 20180719-4), asked as the block succeeds (`Interrupt::MayBurnForBlock`);
/// a locked blocker has no lock to replace.
pub static LUCAS_HALTON: VampireDef = VampireDef {
    name: "Lucas Halton",
    printed: &[own(Stat::MayBurnInsteadOfBlockLock, 1, &[])],
    ..VAMP
};

/// "Laibon: Strikes against Lucian cost an additional blood or life. A
/// minion opposing Lucian may choose not to strike. +3 bleed." Paid as the
/// strike is chosen (LSJ 20090703), a strike card's a cost reductions
/// apply to (LSJ 20070829-1), a granted strike's too (LSJ 20090529); not a
/// strike at a card on him (LSJ 20090528-2); a strike committed earlier
/// is still made (LSJ 20090528-2-2). Read live
/// (`Engine::printed_strike_toll`).
pub static LUCIAN_THE_PERFECT: VampireDef = VampireDef {
    name: "Lucian, the Perfect",
    printed: &[
        Printed {
            stat: Stat::StrikesAgainstToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[],
        },
        own(Stat::Bleed, 3, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Lucina gets +1 strength in combat with a vampire
/// whose capacity is 4 or less. During your unlock phase, if you control
/// the Edge, Lucina gains 1 blood." Capacity read live; the Edge as the
/// gain resolves, ordered among the phase's effects (rules-qa 6.1), from
/// torpor too.
pub static LUCINA: VampireDef = VampireDef {
    name: "Lucina",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(4)],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostControllerHasEdge],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla Toreador Justicar: +1 bleed."
pub static MADAME_GUIL: VampireDef = VampireDef {
    name: "Madame Guil",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

static MAMADOU_KEITA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[R::ActorReady],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::DamageChosen(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Laibon magaji: Mamadou may call a referendum to do 1 unpreventable
/// damage to a ready minion as a +1 stealth political action." Any ready
/// minion, his own and allies too, named in the terms (rules-qa 3.5); no
/// longer ready as it passes, no damage.
pub static MAMADOU_KEITA: VampireDef = VampireDef {
    name: "Mamadou Keita",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&MAMADOU_KEITA_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Marlena does not lock when performing a recruit ally
/// action. She can perform only 1 recruit ally action each turn." Counted
/// as the recruit is announced.
pub static MARLENA: VampireDef = VampireDef {
    name: "Marlena",
    printed: &[own(Stat::RecruitsUnlockedOncePerTurn, 1, &[])],
    ..VAMP
};

/// "Camarilla: Once each turn, Maxwell can burn a blood to get +1 stealth on
/// an action that requires Presence [pre]. If he doesn't have a title, he
/// can call a referendum to become the Prince of Chicago as a +1 stealth
/// political action." The stealth when needed, once in each Methuselah's
/// turn (ANK 20180719-4); the referendum not once no longer Camarilla (LSJ
/// 20030202).
pub static MAXWELL: VampireDef = VampireDef {
    name: "Maxwell",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::ActorActing,
                R::StealthNeeded,
                R::ActionRequiresClanOrDiscipline("", "pre"),
            ],
            Limit::PerTurn,
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::Host,
            &[R::ActorUntitled, R::ActorSectIn(&[Sect::Camarilla])],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&HORATIO_BALLARD_REFERENDUM),
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may move 2 blood from Menele
/// to a younger vampire in your uncontrolled region. +1 bleed." (The base
/// card.) Not offered without the 2 blood, as Nikolaus Vermeulen's; from
/// torpor too.
pub static MENELE: VampireDef = VampireDef {
    name: "Menele",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[R::Younger]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(2)],
            &[Effect::HostBloodToUncontrolledTarget(2)],
        )
    }],
    ..VAMP
};

/// "Laibon: While Nana is ready, you get two master phase actions (instead
/// of one) each master phase and +1 hand size." Anson's two, read as the
/// phase begins (rules-qa 3.3); the hand size live.
pub static NANA_BURUKU: VampireDef = VampireDef {
    name: "Nana Buruku",
    printed: &[
        own(Stat::TwoMasterPhaseActions, 1, &[R::ThisVampireReady]),
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "Laibon magaji: Once each combat, Ngozi may lock an Orun on her to make
/// damage from her hand strikes aggravated for the current round." Before
/// the strikes resolve, after both are chosen too (RTR 19960112).
pub static NGOZI_EKWENSU: VampireDef = VampireDef {
    name: "Ngozi Ekwensu",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::ActorHoldsUnlocked(
            crate::cards::Holding::Named("Orun"),
            1,
        )],
        Limit::PerCombat,
        &[
            Effect::LockActorHeld(crate::cards::Holding::Named("Orun"), 1),
            Effect::AggravatedHands,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Vampires opposing Oliver in combat may not end combat as a
/// strike. Once each action, he may burn a card that requires Blood
/// Sorcery [tha] from your hand to get +1 bleed." Allies may; the card
/// burned from hand goes to the ash heap, replaced (rules-qa 8.3); during
/// his bleed, before resolution (ANK 20231124, LSJ 19970718).
pub static OLIVER_THRACE: VampireDef = VampireDef {
    name: "Oliver Thrace",
    printed: &[Printed {
        stat: Stat::NoCombatEnds,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorVampire],
    }],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Pieter may burn a blood from a ready Tremere as a Ⓓ
/// action." Any ready Tremere, himself too (undirected then).
pub static PIETER_VAN_DORN: VampireDef = VampireDef {
    name: "Pieter van Dorn",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetClan("Tremere")]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetBurnsBlood(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla Prince of Cleveland: If Rachel is ready, at the end of your
/// discard phase, you may place cards you discard during that discard
/// phase in your library (shuffle afterward). +1 bleed." All of them or
/// none, those still in the ash heap, after the discards and redraws (RTR
/// 20030519; `Interrupt::MayReturnDiscards`).
pub static RACHEL_BRANDYWINE: VampireDef = VampireDef {
    name: "Rachel Brandywine",
    printed: &[
        own(Stat::DiscardsToLibrary, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Ruth gets first strike when striking with a gun."
pub static RUTH_MCGINLEY: VampireDef = VampireDef {
    name: "Ruth McGinley",
    printed: &[own(Stat::GunFirstStrike, 1, &[])],
    ..VAMP
};

/// "Sabbat: Allies and retainers cost Sébastien 1 less blood or pool. Once
/// each action, he can burn 1 blood to get +1 bleed." Recruited or employed
/// any way he plays them (ANK 20210913, LSJ 20090116); the bleed during his
/// bleed, before resolution (ANK 20231124, LSJ 19970718).
pub static SEBASTIEN_GOULET: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    printed: &[SEBASTIEN_COST_OFF],
    abilities: &[SEBASTIEN_BLEED],
    ..VAMP
};

const SEBASTIEN_COST_OFF: Printed = own(
    Stat::CostOff,
    1,
    &[R::PlayedCard(CardFilter::AllyOrRetainer)],
);

const SEBASTIEN_BLEED: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )
};

/// "Camarilla: Ralph gets +1 strength in combat with a younger Camarilla
/// vampire. Followers of Set get +1 bleed when bleeding Ralph's
/// controller." The Ministry, any Methuselah's, read against the bleed's
/// target as it resolves; from torpor too.
pub static SIR_RALPH_HAMILTON: VampireDef = VampireDef {
    name: "Sir Ralph Hamilton",
    printed: &[
        own(
            Stat::Strength,
            1,
            &[
                R::OpponentVampire,
                R::OpponentYounger,
                R::OpponentSectIn(&[Sect::Camarilla]),
            ],
        ),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Ministry"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static SUZANNE_KADIM: VampireDef = VampireDef {
    name: "Suzanne Kadim",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Tammy gets 1 optional maneuver each combat."
pub static TAMMY_WALENSKI: VampireDef = VampireDef {
    name: "Tammy Walenski",
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// Tobias Smith's target: another untitled Sabbat vampire of his
/// controller's, capacity 6 or more, read again as it resolves.
const TOBIAS_TARGET: &[R] = &[
    R::TargetVampire,
    R::Controlled,
    R::OtherThanActor,
    R::TargetUntitled,
    R::TargetSect(Sect::Sabbat),
    R::TargetCapacityAtLeast(6),
];

/// "Sabbat: Tobias can give any other non-titled Sabbat vampire you control
/// with capacity 6 or more the title of bishop as an action." Ready or in
/// torpor ("you control"); undirected, his controller's own.
pub static TOBIAS_SMITH: VampireDef = VampireDef {
    name: "Tobias Smith",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, TOBIAS_TARGET),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetGetsTitle(Title::Bishop),
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::Controlled,
                    R::OtherThanActor,
                    R::TargetUntitled,
                    R::TargetSect(Sect::Sabbat),
                    R::TargetCapacityAtLeast(6),
                    R::TargetInTorpor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetGetsTitle(Title::Bishop),
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla primogen: When Tyler diablerizes a vampire, she unlocks and
/// gains a blood from the blood bank. Once per turn, she may burn a blood
/// to get +1 bleed or an additional vote." Any diablerie; one use a turn
/// for either (`Limit::PerTurnCard`), the bleed during her bleed before
/// resolution (ANK 20231124, LSJ 19970718), the vote as she can vote.
pub static TYLER: VampireDef = VampireDef {
    name: "Tyler",
    printed: &[own(Stat::UnlockAndBloodOnDiablerie, 1, &[])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), bleed(1, false)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[R::AnyPollingStep, R::HostReady, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
            )
        },
    ],
    ..VAMP
};

/// "Laibon magaji: You may use a master phase action to search your
/// library or ash heap for an Aye or Orun to place on a ready Laibon." Any
/// Methuselah's Laibon, named as it is used, still ready as it resolves;
/// from torpor too; the card put in play, with no as-played window.
pub static UMDAVA: VampireDef = VampireDef {
    name: "Umdava",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetSect(Sect::Laibon)]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::SearchOntoTarget(&[
                    crate::cards::Holding::Named("Orun"),
                    crate::cards::Holding::Named("Aye"),
                ]),
            ],
        )
    }],
    ..VAMP
};

static UNDELE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseAshCards {
        of: CardFilter::MinionCard,
        n: 2,
    }],
    effect: RefEffect::AshChosenToHand,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Laibon magaji: Undele may call a referendum to move two minion cards
/// from your ash heap to your hand as a +1 stealth political action
/// (discard afterward)." Named by name (LSJ 20100917); not callable
/// without two (LSJ 20100129, ANK 20191228); the hand discarded down.
pub static UNDELE: VampireDef = VampireDef {
    name: "Undele",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&UNDELE_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla Prince of Atlanta: When a vampire of capacity 4 or less is
/// bleeding you, you may burn the Edge to cause the action to fail.
/// Victorine gets an optional press each combat." Before resolution, the
/// bleed's current target; from torpor too.
pub static VICTORINE_LAFOURCADE: VampireDef = VampireDef {
    name: "Victorine Lafourcade",
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::IsBleed,
                R::DirectedAtYou,
                R::HasEdge,
                R::ActingCapacityAtMost(4),
            ],
            &[Effect::BurnEdge, Effect::ActionFails],
        ),
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::OptionalPress],
        ),
    ],
    ..VAMP
};

/// "Camarilla: If Virstania is ready, any ready slave Gargoyle may remove
/// his or her slave status and become an Independent vampire as a +1
/// stealth action, and non-slave Gargoyles can bleed at +1 bleed as a Ⓓ
/// action that costs a blood." Any Methuselah's Gargoyles; the two
/// actions distinct, both in a turn (LSJ 20100909), each requiring a
/// Gargoyle (LSJ 20080604).
pub static VIRSTANIA: VampireDef = VampireDef {
    name: "Virstania, The Great Mother",
    abilities: &[
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[
                R::HostReady,
                R::ActorVampire,
                R::ActorClan("Gargoyle"),
                R::ActorSlave,
            ],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorFreedFromSlavery,
            ],
        },
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[
                R::HostReady,
                R::ActorVampire,
                R::ActorClan("Gargoyle"),
                R::ActorNotSlave,
                R::ActorBloodAtLeast(1),
            ],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                bleed(1, false),
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: Once each action, William can burn 1 blood to get +1
/// stealth. +1 bleed." The stealth when needed, on his own action.
pub static WILLIAM_BILTMORE: VampireDef = VampireDef {
    name: "William Biltmore",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

// ---- Round 26: Gehenna, Anarchs vampires ----
//
// Bothwell, Clarissa Steinburgen, Elena Mendoza Vasquez, Elizabeth
// Westcott, Fahd al-Zawba'a, Gustavo Morales, Hezekiah Rutledge, Jeremiah
// Noble, Lia Milliner, Panagos Levidis, Robin Withers, Scarlet Carson
// O'Toole, Shawnda Dorrit and Sophia Watson print no text but their sect
// and title; Ali Kar's "Blood cursed." is generated
// (`CryptCard::blood_cursed`).

/// "Independent: Antonino gets +1 stealth on undirected actions."
pub static ANTONINO: VampireDef = VampireDef {
    name: "Antonino",
    printed: &[own(Stat::Stealth, 1, &[R::ActionUndirected])],
    ..VAMP
};

/// "Independent: Brunhilde gets +1 bleed when bleeding a Methuselah who
/// controls a ready Ventrue. +1 strength." The base card.
pub static BRUNHILDE_BASE: VampireDef = VampireDef {
    name: "Brunhilde",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Ventrue"],
                not: false,
            }],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Glasgow: Katarina gets +1 bleed when bleeding a
/// Methuselah who controls a ready Ravnos."
pub static KATARINA: VampireDef = VampireDef {
    name: "Katarina",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ravnos"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static LAZARUS_JAMES: VampireDef = VampireDef {
    name: "Lazarus James",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Lisa gets -1 strength on the first round of combat."
pub static LISA_NOBLE: VampireDef = VampireDef {
    name: "Lisa Noble",
    printed: &[own(Stat::Strength, -1, &[R::FirstRound])],
    ..VAMP
};

/// "Independent: Actions directed at Étienne cost 1 additional blood.
/// Damage from Étienne's hand strikes is aggravated in combat with a Baali
/// or Follower of Set." Followers of Set are the Ministry (rules-digest
/// §1); no ally takes such an action but one acting as a vampire (LSJ
/// 20030815).
pub static ETIENNE_FAUBERGE: VampireDef = VampireDef {
    name: "Étienne Fauberge",
    printed: &[
        own(Stat::DirectedCostsBlood, 1, &[]),
        own(Stat::AggravatedHandStrikes, 1, &[R::OpponentClan("Baali")]),
        own(
            Stat::AggravatedHandStrikes,
            1,
            &[R::OpponentClan("Ministry")],
        ),
    ],
    ..VAMP
};

/// "Independent: Protean [pro] cards cost Horrock 1 less blood." A card of
/// Discipline choices counts the one played (PIB 20150924-2).
pub static HORROCK: VampireDef = VampireDef {
    name: "Horrock",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("pro")],
    )],
    ..VAMP
};

/// "Sabbat: A haven played on or by Guillermo costs 1 less blood or pool."
/// In torpor too (LSJ 20011022).
pub static GUILLERMO_ARSUAGA: VampireDef = VampireDef {
    name: "Guillermo Arsuaga",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Haven))],
        ),
        own(
            Stat::CostOffPlayedOn,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Haven))],
        ),
    ],
    ..VAMP
};

/// "Independent: Beckett can allow you to draw 3 cards from your library as
/// a +1 stealth action. Discard down to your hand size afterward."
pub static BECKETT: VampireDef = VampireDef {
    name: "Beckett",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DrawThenDiscardDown(3),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Cristos can search your library for an equipment card and move
/// it to your hand as a +1 stealth action. Discard down to your hand size
/// and shuffle afterward." Not revealed (his text says none); the search
/// may find nothing (rules-qa 111.44).
pub static CRISTOS_MANTIGO: VampireDef = VampireDef {
    name: "Cristos Mantigo",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Type(CardType::Equipment),
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Istanbul: If John is ready during your unlock
/// phase, he can burn 2 blood to burn 1 pool from your prey." Once in it
/// (rules-qa 6.6).
pub static JOHN_PALEOLOGUS: VampireDef = VampireDef {
    name: "John Paleologus",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::PreyBurnsPool(1)],
    )],
    ..VAMP
};

/// "Sabbat: During a referendum, Joseph may burn 1 blood to gain 1 vote. +1
/// strength." Locked too, once each referendum (ANK 20220705).
pub static JOSEPH_OGRADY: VampireDef = VampireDef {
    name: "Joseph O'Grady",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: During a referendum, Sundown can burn 1 blood to gain 1
/// vote." Locked too, once each referendum (ANK 20220705). The base card.
pub static SUNDOWN: VampireDef = VampireDef {
    name: "Sundown",
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Independent: During any Methuselah's minion phase, you may burn the
/// Edge to unlock Torvus. +1 strength."
pub static TORVUS_BLOODBEARD: VampireDef = VampireDef {
    name: "Torvus Bloodbeard",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[
        ability(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HasEdge, R::HostLocked],
            Limit::PerPhaseEach,
            &[Effect::BurnEdge, Effect::UnlockActor],
        ),
        ability(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OthersMinionPhase, R::HasEdge, R::HostLocked],
            Limit::PerPhaseEach,
            &[Effect::BurnEdge, Effect::UnlockActor],
        ),
    ],
    ..VAMP
};

/// "Advanced, Camarilla primogen: Lazarus gets one optional maneuver each
/// combat. [MERGED] Once each combat, Lazarus may burn 1 blood to get one
/// press, only usable to continue combat." Merged: `LAZARUS_MERGED`.
pub static LAZARUS_ADV: VampireDef = VampireDef {
    name: "Lazarus",
    adv: true,
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Camarilla: Faruq may enter combat with any Assamite controlled by
/// another Methuselah as a Ⓓ action. In that combat, Faruq gets +1
/// strength." Assamites are the Banu Haqim (rules-digest §1).
pub static FARUQ: VampireDef = VampireDef {
    name: "Faruq",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::NotControlled, R::TargetClan("Banu Haqim")],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::Strength(1)),
        ],
    )],
    ..VAMP
};

/// "Advanced, Independent: Jeremy can enter combat with a younger vampire
/// controlled by your predator or prey as a Ⓓ action. [MERGED] Anarch
/// Baron of Los Angeles."
pub static JEREMY_MACNEIL_ADV: VampireDef = VampireDef {
    name: "Jeremy MacNeil",
    adv: true,
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::ControlledByPredatorOrPrey,
        R::Younger,
    ])],
    ..VAMP
};

/// "Independent: When Ryder is in combat, before range is chosen on the
/// first round, you may look at the opposing minion's controller's hand.
/// Ryder gets +1 intercept when blocking directed actions."
pub static RYDER: VampireDef = VampireDef {
    name: "Ryder",
    printed: &[own(Stat::Intercept, 1, &[R::ActionDirected])],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::FirstRound],
        &[Effect::PeekOpponentControllersHand],
    )],
    ..VAMP
};

/// "Camarilla: When Assad successfully blocks, he gains 1 blood from the
/// blood bank (before combat begins, if any)."
pub static ASSAD_SALHOUM: VampireDef = VampireDef {
    name: "Assad Salhoum",
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Independent: Danielle has 1 vote (titled). During your unlock phase, if
/// Danielle is ready and has no blood, move 2 blood from the blood bank to
/// her." The base card; the vote generated, kept through a sect change
/// (LSJ 20010714).
pub static DANIELLE_DIRON_BASE: VampireDef = VampireDef {
    name: "Danielle Diron",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady, R::HostBloodAtMost(0)],
        effects: &[Effect::AddHostBlood(2)],
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may move 1 blood from any
/// ready Gangrel you control to Ramona." Once in it (rules-qa 6.6).
pub static RAMONA: VampireDef = VampireDef {
    name: "Ramona",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::ActorReady,
                R::TargetClan("Gangrel"),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Advanced, Camarilla: During your unlock phase, you may move 1 blood
/// from Ramona to any ready Gangrel you control. [MERGED] During your
/// master phase, you may move 1 blood from Ramona to your pool."
pub static RAMONA_ADV: VampireDef = VampireDef {
    name: "Ramona",
    adv: true,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::ActorReady,
                R::TargetClan("Gangrel"),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your unlock phase, Matthew can burn 1 blood to lock a
/// younger non-Independent, non-Anarch vampire controlled by your prey." In
/// torpor too (LSJ 20011022).
pub static MATTHEW_ROMANS: VampireDef = VampireDef {
    name: "Matthew Romans",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::ControlledByPrey,
                R::Younger,
                R::TargetSectNot(Sect::Independent),
                R::TargetSectNot(Sect::Anarch),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: Once each combat, Velya can discard one card requiring
/// Auspex [aus] to get 1 press." In the press step only (PIB 20150121).
pub static VELYA_THE_FLAYER: VampireDef = VampireDef {
    name: "Velya, The Flayer",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("aus"),
        }),
        ..ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::Press],
        )
    }],
    ..VAMP
};

/// "Independent: Zayyat has 2 votes (titled). Zayyat can move up to 3 blood
/// from himself to a younger vampire in your uncontrolled region as a +1
/// stealth action. Once each turn, he can burn 2 blood to get +2 stealth
/// for the current action." Once in each Methuselah's turn (ANK
/// 20180719-4); the votes generated, kept through a sect change (LSJ
/// 20010714). The amount named as the action is declared, what he has of
/// it moved as it resolves (D1, rules-qa 111.51): one action a count, 1 to
/// 3, as Casino Reeds' move, and 0, a legal no-op (D14, rules-qa 68.5).
pub static ZAYYAT_THE_SANDSTORM: VampireDef = VampireDef {
    name: "Zayyat, The Sandstorm",
    abilities: &[
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(3)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(3),
            ],
        ),
        ability(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::ActorActing, R::StealthNeeded, R::HostBloodAtLeast(2)],
            Limit::PerTurn,
            &[Effect::HostBurnBlood(2), Effect::AddStealth(2)],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla: Once each combat, if the range is long, Juggler may burn 1
/// blood to strike: dodge and gain an additional strike (limited). Once
/// each combat, Juggler can burn 1 blood to get a maneuver."
pub static JUGGLER: VampireDef = VampireDef {
    name: "Juggler",
    abilities: &[
        ability(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::RangeLong, R::HostBloodAtLeast(1)],
            Limit::PerCombat,
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::Maneuver],
        ),
    ],
    ..VAMP
};

/// "Independent: Antara gets +1 intercept against Sabbat vampires. He burns
/// 1 blood after any Methuselah plays a Gehenna event. Blood cursed."
/// Blood cursed generated.
pub static ANTARA: VampireDef = VampireDef {
    name: "Antara",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Sabbat: If Cyscek is ready after any Methuselah plays a Gehenna event,
/// you gain the Edge and that Methuselah burns 1 pool. +1 stealth."
pub static CYSCEK: VampireDef = VampireDef {
    name: "Cyscek",
    printed: &[own(Stat::Stealth, 1, &[])],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[R::HostReady],
        effects: &[Effect::GainEdge, Effect::GehennaPlayerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Amsterdam: If you play a Gehenna card and Jesse is
/// ready, he unlocks."
pub static JESSE_MENKS: VampireDef = VampireDef {
    name: "Jesse Menks",
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::UnlockHost],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Paris: If you have the Edge, you gain a pool when
/// any Methuselah plays a Gehenna card. +1 bleed."
pub static MARCEL_DE_BREAU: VampireDef = VampireDef {
    name: "Marcel de Breau",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[R::HasEdge],
        effects: &[Effect::GainPool(1)],
    }],
    ..VAMP
};

/// "Advanced, Independent: While Beckett is ready, you have +X hand size,
/// where X is the number of Gehenna cards in play. If Beckett leaves the
/// ready region, discard your hand." Read live; the hand discarded is
/// replaced (rulebook "Drawing Cards").
pub static BECKETT_ADV: VampireDef = VampireDef {
    name: "Beckett",
    adv: true,
    printed: &[Printed {
        stat: Stat::HandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::GehennaInPlay,
        requires: &[R::ThisVampireReady],
    }],
    riders: &[Rider {
        hook: Hook::HostLeftReady,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DiscardHand],
    }],
    ..VAMP
};

/// "Advanced, Independent: Jan can burn 3 blood to cancel a Gehenna card as
/// it is played. [MERGED] While Jan is Independent or Anarch and there are
/// any Gehenna cards in play, he gets +3 votes." Merged:
/// `JAN_PIETERZOON_MERGED`. As Khalu's: still played, its "do not replace"
/// ended (LSJ 20080630, ANK 20190104).
pub static JAN_PIETERZOON_ADV: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    adv: true,
    abilities: &[JAN_GEHENNA_CANCEL],
    ..VAMP
};

const JAN_GEHENNA_CANCEL: ModeDef = mode_of(
    &[Window::CardAsPlayed],
    Actor::Host,
    &[
        R::HostBloodAtLeast(3),
        R::PlayedCard(CardFilter::HasLabel(Label::Gehenna)),
    ],
    &[
        Effect::HostBurnBlood(3),
        Effect::CancelPlayed { refund: true },
    ],
);

/// "Sabbat Archbishop of London: Minions opposing Aeron in combat take an
/// additional point of damage during strike resolution if the range is
/// close. Once each combat, Aeron may burn a blood for a press."
/// Environmental (RTR 19970630, LSJ 20070328), against a dodge too, not
/// once combat ends first (RTR 19941109, TOM 19951216, PIB 20140324, ANK
/// 20200422); the press in the press step (PIB 20150121).
pub static AERON: VampireDef = VampireDef {
    name: "Aeron",
    printed: &[own(Stat::EnvironmentalClose, 1, &[])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// "Camarilla: Karsh may enter combat with a locked non-Camarilla vampire
/// controlled by another Methuselah as a Ⓓ action. Once each round, he can
/// burn 1 blood to treat aggravated damage as normal damage for the current
/// round." The base card; the target unlocked by resolution, it fizzles
/// (ANK 20210124, LSJ 20070411, LSJ 20090514).
pub static KARSH: VampireDef = VampireDef {
    name: "Karsh",
    abilities: &[
        enter_combat(&[
            R::TargetVampire,
            R::NotControlled,
            R::TargetLocked,
            R::TargetSectNot(Sect::Camarilla),
        ]),
        ability(
            &[Window::CombatUntimed],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            Limit::PerRound,
            &[
                Effect::HostBurnBlood(1),
                Effect::AggravatedAsNormal {
                    lock: None,
                    outside_combat: false,
                },
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla: During your unlock phase, check your pool total. Jeremy
/// gains 1 blood if your pool total is even and burns 1 blood if your pool
/// total is odd."
pub static JEREMY_TALBOT: VampireDef = VampireDef {
    name: "Jeremy Talbot",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BloodByPoolParity { even: 1, odd: 1 }],
    }],
    ..VAMP
};

/// "Camarilla Prince of Cairo: Mukhtar cannot use presses to continue
/// combat. If there are five Gehenna cards in play during your unlock
/// phase, burn Mukhtar." Presses another card gives him count (Trap; LSJ
/// 20040521).
pub static MUKHTAR_BEY: VampireDef = VampireDef {
    name: "Mukhtar Bey",
    printed: &[own(Stat::NoPressToContinue, 1, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::GehennaInPlay(5)],
        effects: &[Effect::BurnHostVampire],
    }],
    ..VAMP
};

/// "Camarilla: If Sandra diablerizes an older vampire, the controller of
/// that vampire burns 1 pool." Read before the victim burns, as Marta's.
pub static SANDRA_WHITE: VampireDef = VampireDef {
    name: "Sandra White",
    printed: &[own(Stat::PoolBurnAfterOlderDiablerie, 1, &[])],
    ..VAMP
};

/// "Independent: On the first round of combat, Hector can use strikes that
/// require Blood Sorcery [tha] that are not usable on the first round. If
/// Hector is sent to torpor or burned in combat, he is burned, and the
/// controller of the opposing minion gains 4 pool." As Al-Ashrad's; a burn
/// by a blood hunt in combat too (LSJ 20091210).
pub static HECTOR_TRELANE: VampireDef = VampireDef {
    name: "Hector Trelane",
    printed: &[
        own(Stat::FirstRoundSorceryStrikes, 1, &[]),
        own(Stat::PoolToOpponentIfBurnedInCombat, 4, &[]),
    ],
    ..VAMP
};

/// "Independent: Sarah gets an optional maneuver and an optional press when
/// in combat with a mage ally."
pub static SARAH_RAINES: VampireDef = VampireDef {
    name: "Sarah Raines",
    printed: &[own(
        Stat::CombatPress,
        1,
        &[R::OpponentSubtype(Label::Mage)],
    )],
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::OpponentSubtype(Label::Mage)],
        Limit::PerCombat,
        &[Effect::Maneuver],
    )],
    ..VAMP
};

/// Beckett merged: his base card's action, his advanced card's hand size
/// and discard.
pub static BECKETT_MERGED: VampireDef = VampireDef {
    name: "Beckett",
    adv: true,
    printed: BECKETT_ADV.printed,
    abilities: BECKETT.abilities,
    riders: BECKETT_ADV.riders,
    ..VAMP
};

/// Ramona merged: both cards' unlock-phase moves, and "[MERGED] During your
/// master phase, you may move 1 blood from Ramona to your pool."
pub static RAMONA_MERGED: VampireDef = VampireDef {
    name: "Ramona",
    adv: true,
    abilities: &[
        RAMONA.abilities[0],
        RAMONA_ADV.abilities[0],
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToPool(1)],
        ),
    ],
    ..VAMP
};

/// Danielle Diron merged: her base card's refill, her advanced card's
/// vote; Baron of Berlin generated.
pub static DANIELLE_DIRON_MERGED: VampireDef = VampireDef {
    name: "Danielle Diron",
    adv: true,
    abilities: DANIELLE_DIRON.abilities,
    riders: DANIELLE_DIRON_BASE.riders,
    ..VAMP
};

/// Brunhilde merged: her base card's bleed and strength, her advanced
/// card's free Anarch action, and "[MERGED] Brunhilde can enter combat with
/// a non-Anarch vampire as a Ⓓ action."
pub static BRUNHILDE_MERGED: VampireDef = VampireDef {
    name: "Brunhilde",
    adv: true,
    printed: &[
        BRUNHILDE_BASE.printed[0],
        BRUNHILDE_BASE.printed[1],
        BRUNHILDE.printed[0],
    ],
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::TargetSectNot(Sect::Anarch),
    ])],
    ..VAMP
};

/// "Advanced, Camarilla. [MERGED] If Quentin is ready during your unlock
/// phase, you may move 1 blood from the blood bank to a ready older
/// vampire. Once each action, Quentin can burn 1 blood to get +1 bleed."
/// The advanced card's text is all [MERGED]: unmerged, nothing. The bleed
/// during a bleed, before resolution (ANK 20231124, LSJ 19970718); any
/// Methuselah's older vampire, once in the phase.
pub static QUENTIN_KING_III_MERGED: VampireDef = VampireDef {
    name: "Quentin King III",
    adv: true,
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[R::TargetVampire, R::ActorReady, R::TargetOlder],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostReady],
                &[Effect::BloodToTarget(1)],
            )
        },
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerAction,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Sabbat: During an action Lucita performs, she can burn 2 blood to
/// cancel a reaction card as it is played by a vampire with capacity 5 or
/// less, and its cost is not paid. [MERGED] Archbishop of Aragon." The
/// canceled card still played (ANK 20190104), its "do not replace" ended
/// (LSJ 20080630); once each action ("during", rules-digest D7); merged:
/// `LUCITA_MERGED`.
pub static LUCITA_ADV: VampireDef = VampireDef {
    name: "Lucita",
    adv: true,
    abilities: &[ability(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::ActorActing,
            R::HostBloodAtLeast(2),
            R::PlayedCard(CardFilter::Type(CardType::Reaction)),
            R::PlayedByVampireCapacityAtMost(5),
        ],
        Limit::PerAction,
        &[
            Effect::HostBurnBlood(2),
            Effect::CancelPlayed { refund: true },
        ],
    )],
    ..VAMP
};

/// Lucita merged: her base card's intercept penalty, her advanced card's
/// cancel; Archbishop of Aragon generated.
pub static LUCITA_MERGED: VampireDef = VampireDef {
    name: "Lucita",
    adv: true,
    printed: LUCITA.printed,
    abilities: LUCITA_ADV.abilities,
    ..VAMP
};

/// "Sabbat: Any Brujah can enter combat with Marcus as a Ⓓ action.
/// [MERGED] While he is ready and Sabbat, Sabbat vampires you control get
/// +1 bleed against a Methuselah who controls a ready Camarilla vampire."
/// Another Methuselah's Brujah; the action requires a Brujah (LSJ
/// 20080604); Marcus ready (rules-qa 17.3). Merged: `MARCUS_VITEL_MERGED`.
pub static MARCUS_VITEL_ADV: VampireDef = VampireDef {
    name: "Marcus Vitel",
    adv: true,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Brujah")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// Marcus Vitel merged: his base card's retainer burn and princely bleed,
/// the Brujah's combat action, and the [MERGED] bleed while he is ready and
/// Sabbat. Sabbat, his base's sect gone with the merge (ANK 20180524).
pub static MARCUS_VITEL_MERGED: VampireDef = VampireDef {
    name: "Marcus Vitel",
    adv: true,
    printed: &[
        MARCUS_VITEL.printed[0],
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::SourceSectIn(&[Sect::Sabbat]),
                R::ActorSectIn(&[Sect::Sabbat]),
                R::TargetSeatControlsReadySect {
                    sect: Sect::Camarilla,
                    not: false,
                },
            ],
        },
    ],
    abilities: &[MARCUS_VITEL.abilities[0], MARCUS_VITEL_ADV.abilities[0]],
    ..VAMP
};

/// "Camarilla Prince of Milan: Any Lasombra can enter combat with
/// Giangaleazzo as a Ⓓ action. If there are any Gehenna events in play
/// during your discard phase, he can burn 1 blood to unlock." Another
/// Methuselah's Lasombra; the action requires a Lasombra (LSJ 20080604),
/// Giangaleazzo ready (rules-qa 17.3); once in the phase.
pub static GIANGALEAZZO_THE_TRAITOR: VampireDef = VampireDef {
    name: "Giangaleazzo, The Traitor",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[R::TargetIsHost, R::NotControlled, R::ActorReady],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::OtherMethuselahsMinion,
                &[R::ActorVampire, R::ActorClan("Lasombra")],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ability(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::GehennaInPlay(1), R::HostLocked, R::HostBloodAtLeast(1)],
            Limit::PerPhaseEach,
            &[Effect::HostBurnBlood(1), Effect::UnlockActor],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: If Alfred is ready, he can lock before range is
/// determined to end combat involving two other Sabbat vampires. [MERGED]
/// Archbishop of Montreal: During the polling step of any referendum, he
/// can burn 1 blood to get +1 vote." Any Methuselah's combat, as Alejandro
/// Aguirre's; merged: `ALFRED_BENEZRI_MERGED`.
pub static ALFRED_BENEZRI_ADV: VampireDef = VampireDef {
    name: "Alfred Benezri",
    adv: true,
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::BothCombatantsSect(Sect::Sabbat),
        ],
        &[Effect::LockHost, Effect::EndCombat],
    )],
    ..VAMP
};

/// Alfred Benezri merged: his base card's strength against allies, the
/// combat's end, and the [MERGED] vote for blood, once a referendum
/// (Danielle Diron's; ANK 20220705); Archbishop of Montreal generated.
pub static ALFRED_BENEZRI_MERGED: VampireDef = VampireDef {
    name: "Alfred Benezri",
    adv: true,
    printed: ALFRED_BENEZRI.printed,
    abilities: &[ALFRED_BENEZRI_ADV.abilities[0], DANIELLE_DIRON.abilities[0]],
    ..VAMP
};

static THEO_BELL_BURN: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnSourceVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Advanced, Independent: +1 strength. If there are any Gehenna cards in
/// play, any justicar or Inner Circle member can call a referendum to burn
/// Theo as a +1 stealth political action. If that referendum is canceled or
/// fails, the acting vampire goes to torpor." Any Methuselah's justicar or
/// Inner Circle member; merged: `THEO_BELL_MERGED`, `THEO_BELL_G6_MERGED`.
pub static THEO_BELL_ADV: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclarePolitical],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[
            R::ActorTitleIn(&[TitleClass::Justicar, TitleClass::InnerCircle]),
            R::GehennaInPlay(1),
        ],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&THEO_BELL_BURN),
            Effect::TorporIfReferendumFails,
        ],
    }],
    ..VAMP
};

/// Theo Bell merged, the G2 base: his base card's combat action and
/// blood hunt shield, the advanced card's strength and referendum.
/// Independent, the base's sect gone with the merge (ANK 20180524).
pub static THEO_BELL_MERGED: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    group: Some(2),
    printed: &[THEO_BELL_G2.printed[0], THEO_BELL_ADV.printed[0]],
    abilities: &[THEO_BELL_G2.abilities[0], THEO_BELL_ADV.abilities[0]],
    ..VAMP
};

/// Theo Bell merged, the G6 base under the G2 advanced card (ANK
/// 20220805-2: the groups bind the crypt, not the merge): the base card's
/// combat action and strength, the advanced card's strength and
/// referendum.
pub static THEO_BELL_G6_MERGED: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    group: Some(6),
    printed: &[THEO_BELL.printed[0], THEO_BELL_ADV.printed[0]],
    abilities: &[THEO_BELL.abilities[0], THEO_BELL_ADV.abilities[0]],
    ..VAMP
};

/// "Sabbat: Gharston cannot perform an action if any minion has already
/// performed an action (successful or not) this turn." Any minion's action
/// announced this turn.
pub static GHARSTON_ROLAND: VampireDef = VampireDef {
    name: "Gharston Roland",
    printed: &[own(Stat::NoActionAfterAnother, 1, &[])],
    ..VAMP
};

/// "Camarilla: Contracts cannot be placed on Iliana." No contract card
/// targets her, Clandestine Contract's combat included.
pub static ILIANA: VampireDef = VampireDef {
    name: "Iliana",
    printed: &[own(Stat::NoContractsOn, 1, &[])],
    ..VAMP
};

/// "Camarilla: Minions opposing Germaine in combat cannot use weapons.
/// Germaine can enter combat with any Toreador controlled by another
/// Methuselah as a Ⓓ action." The weapons' strikes and maneuvers, a strike
/// card using one too, and their passive effects; their riders not
/// (rules-qa 127.17).
pub static COUNT_GERMAINE: VampireDef = VampireDef {
    name: "Count Germaine",
    printed: &[own(Stat::OpponentsNoWeapons, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Toreador"),
    ])],
    ..VAMP
};

/// "Advanced, Independent: Minions opposing Ferox in combat cannot play
/// cards that require Necromancy [nec] or Blood Sorcery [tha]. He cannot
/// commit diablerie. Flight [FLIGHT]. [MERGED] Ferox gets +1 intercept when
/// attempting to block directed actions." Flight generated. Merged:
/// `FEROX_THE_ROCK_LORD_MERGED`.
pub static FEROX_THE_ROCK_LORD_ADV: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    adv: true,
    printed: &[
        Printed {
            stat: Stat::CannotPlay,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::PlayedRequiresDiscipline("nec")],
        },
        Printed {
            stat: Stat::CannotPlay,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::PlayedRequiresDiscipline("tha")],
        },
        own(Stat::CannotDiablerize, 1, &[]),
    ],
    ..VAMP
};

/// Michael Luther: a Camarilla vampire's votes and ballots changed as his
/// controller chooses, for his lock.
const fn michael_force(favor: bool) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerReferendumCard),
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ActorSectIn(&[Sect::Camarilla])],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostUnlocked],
            match favor {
                true => &[Effect::LockHost, Effect::ChangeTargetVotes(true)],
                false => &[Effect::LockHost, Effect::ChangeTargetVotes(false)],
            },
        )
    }
}

/// "Camarilla: You may lock Michael during a referendum to change the votes
/// and ballots of a Camarilla vampire to votes and ballots of your choice.
/// When Michael enters combat, you may draw 1 card. Discard down to your
/// hand size afterward." Once a referendum, unlocked again or not (LSJ
/// 20041207), in torpor too (LSJ 20011022); a change, not a forced cast:
/// a vampire not cast yet is restricted, not compelled (Kindred
/// Manipulation's RTR 19991001; advanced rules §3.7.6.3).
pub static MICHAEL_LUTHER: VampireDef = VampireDef {
    name: "Michael Luther",
    abilities: &[michael_force(true), michael_force(false)],
    riders: &[Rider {
        hook: Hook::HostEntersCombat,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DrawThenDiscardDown(1)],
    }],
    ..VAMP
};

/// "Camarilla primogen: You can draw 1 card (discard down afterward) after
/// resolution of any successful action requiring Serpentis [ser].
/// Amenophobis gets +1 bleed against the Methuselah who has the Edge." Any
/// Methuselah's action; a fizzle too (ANK 20220218); once each action.
pub static AMENOPHOBIS: VampireDef = VampireDef {
    name: "Amenophobis",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatHasEdge])],
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActionSuccessful, R::ActionRequiresDiscipline("ser")],
        Limit::PerAction,
        &[Effect::DrawThenDiscardDown(1)],
    )],
    ..VAMP
};

/// "Sabbat: Damage-dealing strikes Harry makes against non-mortal allies
/// are at +1 damage." Hand, weapon and ranged strikes alike; none on a
/// strike dealing none (RTR 19960221).
pub static HARRY_REESE: VampireDef = VampireDef {
    name: "Harry Reese",
    printed: &[own(Stat::StrikeDamage, 1, &[R::OpponentNonMortalAlly])],
    ..VAMP
};

/// "Sabbat: Spider can steal a weapon as a strike. If Spider is blocked and
/// the blocking minion is still ready at the end of the action, Spider
/// burns 1 blood." As Fast Hands' strike: close range, a weapon there (RTR
/// 19980928).
pub static SPIDER: VampireDef = VampireDef {
    name: "Spider",
    printed: &[own(Stat::BurnsIfBlockerReady, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetWeapon,
                R::TargetOnOpposingCombatant,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::OpposingWeapon],
            &[Effect::Strike(StrikeKind::StealEquipment)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Muhandis must burn 1 blood to attempt to block a vampire.
/// +1 bleed." Paid as the attempt is declared; none, no attempt.
pub static MUHANDIS: VampireDef = VampireDef {
    name: "Muhandis",
    printed: &[
        own(Stat::BlockToll, 1, &[R::OpponentVampire]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Callihan cannot rescue other vampires from torpor." The base
/// card: the rulebook rescue action barred.
pub static BOSS_CALLIHAN_BASE: VampireDef = VampireDef {
    name: "Boss Callihan",
    printed: &[own(Stat::CannotRescue, 1, &[])],
    ..VAMP
};

/// Boss Callihan merged: his base card's bar, his advanced card's
/// intercept penalty; Baron of New York generated.
pub static BOSS_CALLIHAN_MERGED: VampireDef = VampireDef {
    name: "Boss Callihan",
    adv: true,
    printed: &[BOSS_CALLIHAN_BASE.printed[0], BOSS_CALLIHAN.printed[0]],
    ..VAMP
};

/// "Camarilla: Any ready primogen can burn 1 blood from Maldavis as a +1
/// stealth Ⓓ action. Maldavis gets -1 bleed when bleeding a Methuselah who
/// controls a ready primogen." The base card; any Methuselah's primogen
/// (D11), his own controller's undirected (D12).
pub static MALDAVIS_BASE: VampireDef = VampireDef {
    name: "Maldavis",
    printed: &[own(
        Stat::Bleed,
        -1,
        &[R::TargetSeatControlsReadyTitled(&[TitleClass::Primogen])],
    )],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsHost]),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::AnyMethuselahsMinion,
            &[R::ActorVampire, R::ActorTitleIn(&[TitleClass::Primogen])],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
            ],
        )
    }],
    ..VAMP
};

/// Maldavis merged: both cards' text; Baron of Chicago generated.
pub static MALDAVIS_MERGED: VampireDef = VampireDef {
    name: "Maldavis",
    adv: true,
    printed: &[MALDAVIS_BASE.printed[0], MALDAVIS.printed[0]],
    abilities: MALDAVIS_BASE.abilities,
    ..VAMP
};

/// "Advanced, Anarch. [MERGED] Louis gets +1 level of Dominate [dom] and
/// Presence [pre]." Merged with his base card ("Camarilla."): Anarch, the
/// advanced card's sect (ANK 20180524).
pub static LOUIS_FORTIER_MERGED: VampireDef = VampireDef {
    name: "Louis Fortier",
    adv: true,
    levels: &["dom", "pre"],
    ..VAMP
};

/// Marguerite Foccart merged: her base card's intercept against political
/// actions, her advanced card's strength against a titled vampire, and
/// "[MERGED] +1 strength"; Anarch, the advanced card's sect (ANK 20180524).
pub static MARGUERITE_FOCCART_MERGED: VampireDef = VampireDef {
    name: "Marguerite Foccart",
    adv: true,
    printed: &[
        MARGUERITE_FOCCART_BASE.printed[0],
        MARGUERITE_FOCCART.printed[0],
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// Karsh merged: his base card's rush and aggravated damage as normal, his
/// advanced card's text, and "[MERGED] Imperator (3 votes): +1 intercept":
/// the title generated (`CryptCard::merged_title`; ANK 20190407), the
/// intercept his own.
pub static KARSH_MERGED: VampireDef = VampireDef {
    name: "Karsh",
    adv: true,
    printed: &[
        KARSH_ADV.printed[0],
        KARSH_ADV.printed[1],
        KARSH_ADV.printed[2],
        KARSH_ADV.printed[3],
        own(Stat::Intercept, 1, &[]),
    ],
    abilities: KARSH.abilities,
    ..VAMP
};

/// Menele merged: his base card's unlock-phase move and +1 bleed, his
/// advanced card's discount while Helena is ready, and "[MERGED] Menele can
/// strike: steal 2 blood or life (becoming blood)": Goratrix's strike, not
/// ranged; Independent, the advanced card's sect, an anarch token burned
/// (ANK 20180524).
pub static MENELE_MERGED: VampireDef = VampireDef {
    name: "Menele",
    adv: true,
    printed: &[MENELE.printed[0], MENELE_ADV.printed[0]],
    abilities: &[
        MENELE.abilities[0],
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 2,
                ranged: false,
            })],
        ),
    ],
    ..VAMP
};

/// Tegyrius merged: his base card's votes while Victoria Ash is ready and
/// +1 strength, his advanced card's polling votes for Camarilla Banu
/// Haqim; the [MERGED] Justicar title generated (`CryptCard::merged_title`).
pub static TEGYRIUS_MERGED: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    group: Some(6),
    printed: TEGYRIUS.printed,
    abilities: TEGYRIUS_ADV.abilities,
    ..VAMP
};

/// Nergal merged: his base card's discount once each turn and +2 bleed,
/// his advanced card's reaction tax and stealth.
pub static NERGAL_MERGED: VampireDef = VampireDef {
    name: "Nergal",
    adv: true,
    printed: &[NERGAL.printed[0], NERGAL.printed[1], NERGAL_ADV.printed[0]],
    abilities: NERGAL_ADV.abilities,
    ..VAMP
};

/// Reverend Adams merged: his base card's -1 stealth on political actions,
/// his advanced card's master-phase look; the blockers' clause both cards
/// print, once.
pub static REVEREND_ADAMS_MERGED: VampireDef = VampireDef {
    name: "Reverend Adams",
    adv: true,
    printed: REVEREND_ADAMS.printed,
    abilities: REVEREND_ADAMS_ADV.abilities,
    ..VAMP
};

/// Gengis merged: his base card's Brujah takeover, his advanced card's
/// unlock lost to a titled blocker, and its [MERGED] levels of Auspex and
/// Celerity; Anarch, the advanced card's sect (ANK 20180524).
pub static GENGIS_MERGED: VampireDef = VampireDef {
    name: "Gengis",
    adv: true,
    abilities: GENGIS_G3.abilities,
    riders: GENGIS.riders,
    levels: &["aus", "cel"],
    ..VAMP
};

/// Sundown merged: his base card's vote for blood, and "[MERGED] During
/// the polling step of any referendum, Sundown can discard a political
/// action card to force any vampire to abstain (this can cancel that
/// vampire's votes and ballots)." Once a referendum each; as Arishat's,
/// cast votes canceled.
pub static SUNDOWN_MERGED: VampireDef = VampireDef {
    name: "Sundown",
    adv: true,
    abilities: &[
        SUNDOWN.abilities[0],
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire, R::NotAbstaining]),
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Type(CardType::PoliticalAction),
            }),
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[R::AnyPollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }],
            )
        },
    ],
    ..VAMP
};

static KAHINA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::DamageYourCorrupted(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Independent. 1 vote (titled): Kahina can call a referendum to inflict 1
/// damage on each minion who has any of your corruption counters as a +1
/// stealth political action." One damage a minion, however many counters
/// (LSJ 20030820); the vote generated, kept through a sect change (LSJ
/// 20010714).
pub static KAHINA_THE_SORCERESS: VampireDef = VampireDef {
    name: "Kahina the Sorceress",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&KAHINA_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Once each combat, Christopher may burn 1 blood before range
/// is determined to strike with first strike that round. During your
/// unlock, choose a ready minion. Until your next unlock, he gets +2
/// intercept when attempting to block that minion." His first strike any
/// round, each strike of it; the minion any Methuselah's, his own
/// included, chosen as the mandatory unlock effect resolves, in torpor too
/// (no "if ready").
pub static CHRISTOPHER_HOUGHTON: VampireDef = VampireDef {
    name: "Christopher Houghton",
    printed: &[own(Stat::Intercept, 2, &[R::OpponentMarkedForBlocks])],
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::FirstStrikeThisRound],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ChooseBlockMark],
    }],
    ..VAMP
};

/// "Camarilla: An older vampire opposing Hanna gets one optional maneuver
/// or press on the first round of combat." Andy's shape, granted as each
/// combat starts and offered while the opponent is still older (read
/// live); either use, in that round only.
pub static HANNA_REDMONDS: VampireDef = VampireDef {
    name: "Hanna Redmonds",
    printed: &[Printed {
        stat: Stat::FirstRoundManeuverOrPress,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Camarilla: If you don't control a ready prince, Jezebelle gets an
/// additional vote in any referendum to declare a prince called by another
/// vampire." A referendum whose passing gives a prince's title: Praxis
/// Seizure, Horatio Ballard's, Zane's for a prince's title; read live.
pub static JEZEBELLE: VampireDef = VampireDef {
    name: "Jezebelle",
    printed: &[own(
        Stat::Votes,
        1,
        &[
            R::ControlsNoReadyTitled(&[TitleClass::Prince]),
            R::OtherCalledReferendum,
            R::ReferendumGrantsTitle(&[TitleClass::Prince]),
        ],
    )],
    ..VAMP
};

/// "Independent: If in the previous round the range was long and no
/// damage was successfully inflicted on Seren, he can strike: send the
/// opposing vampire to torpor." Coma's strike: close range, a vampire
/// only, wounded (LSJ 20090622-2); environmental damage counts.
pub static SEREN_SUKARDI: VampireDef = VampireDef {
    name: "Seren Sukardi",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[
            R::OpponentVampire,
            R::PreviousRoundLong,
            R::ActorUndamagedLastRound,
        ],
        &[Effect::Strike(StrikeKind::Torpor { skip_unlock: false })],
    )],
    ..VAMP
};

/// "Advanced, Camarilla: While Tegyrius is ready, each Camarilla Assamite
/// can burn 1 blood to get +1 vote during the polling step of any
/// referendum. Blood cursed. [MERGED] Assamite Justicar." Any Methuselah's
/// Camarilla Banu Haqim, Tegyrius too, once each a referendum; the curse
/// and the merged title generated crypt data. Merged: `TEGYRIUS_MERGED`.
pub static TEGYRIUS_ADV: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendumEachUser),
        ..mode_of(
            &[Window::Referendum],
            Actor::AnyMethuselahsMinion,
            &[
                R::AnyPollingStep,
                R::HostReady,
                R::ActorVampire,
                R::ActorSectIn(&[Sect::Camarilla]),
                R::ActorClan("Banu Haqim"),
                R::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

// ---- Afifa, Alicia Barrows, Hazimel, Jacob, Marthe Dizier, Shahid --------

/// "Camarilla: When you put a Gehenna card in play, your prey burns 1
/// pool. If you do not put a Gehenna card in play during your discard
/// phase, a ready vampire you control other than Afifa burns 1 blood, or
/// you burn 1 pool." Read as the discard phase's impulse leaves her
/// controller, in torpor too; their choice, a vampire with no blood none
/// (LSJ 19971212).
pub static AFIFA_THE_HERALD: VampireDef = VampireDef {
    name: "Afifa, The Herald",
    riders: &[
        Rider {
            hook: Hook::GehennaPlayed,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::PreyBurnsPool(1)],
        },
        Rider {
            hook: Hook::DiscardPhase,
            scope: RiderScope::Controller,
            requires: &[R::HostControllerPutNoGehenna],
            effects: &[Effect::OtherVampireBloodOrPool { blood: 1, pool: 1 }],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Mexico City: During your unlock phase, if you have
/// the Edge, you can look at another Methuselah's hand and discard up to 2
/// Gehenna event cards from it." Once each unlock phase, in torpor too;
/// the cards replaced once both are chosen. Title generated.
pub static ALICIA_BARROWS: VampireDef = VampireDef {
    name: "Alicia Barrows",
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[R::NotSelf]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HasEdge],
            &[Effect::DiscardUpToFromTargetHand(
                2,
                CardFilter::Labeled(CardType::Event, Label::Gehenna),
            )],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Non-Ravnos vampires must burn 2 blood to
/// announce an action (if it is not canceled as played) directed at
/// Hazimel or a card or counter on him. +1 bleed." Masked without the
/// blood; his own Methuselah's actions are undirected (LSJ 20030214-2).
/// Votes generated, kept through a sect change (LSJ 20010714).
pub static HAZIMEL: VampireDef = VampireDef {
    name: "Hazimel",
    printed: &[
        own(
            Stat::DirectedAtAnnounceBlood,
            2,
            &[R::OpponentVampire, R::OpponentNotClan("Ravnos")],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Jacob's capacity is increased by 4 while he is controlled. Your
/// predator can use a master phase action to discard a master card to
/// force you to discard your hand. Draw back up to your hand size
/// afterward." In torpor too; the master card discarded with the use.
pub static JACOB_THE_GLITCH: VampireDef = VampireDef {
    name: "Jacob, The Glitch",
    printed: &[own(Stat::Capacity, 4, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::HostControllersPredator,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::DiscardHand],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: When a combat involving Marthe ends, she can burn a
/// blood to move a card she played during that combat from your ash heap
/// to your hand. +1 bleed." A card played, canceled too, not one put in
/// play otherwise (LSJ 20041119, 19980212); between combats too (PIB
/// 20111208); once each combat (LSJ 20040617). Black Hand generated.
pub static MARTHE_DIZIER: VampireDef = VampireDef {
    name: "Marthe Dizier",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::CombatPlayedAshCard),
        ..mode_of(
            &[Window::ActionAfterCombat, Window::ActionQueuedCombat],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: You may lock Shahid during any other Methuselah's unlock
/// phase to increase your hand size by X for the remainder of the turn,
/// where X is the number of ready minions that Methuselah controls." In
/// torpor too (LSJ 20011022); X read as it resolves.
pub static SHAHID: VampireDef = VampireDef {
    name: "Shahid",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Host,
        &[R::NotOwnTurn, R::HostUnlocked],
        &[Effect::LockHost, Effect::HandSizePerActiveReadyMinions],
    )],
    ..VAMP
};

// ---- Round 26: Lord Ashton, Smallpox Griet, Sascha Vykos, Tusk -------------

/// "Independent: Any other Gangrel can search his or her controller's
/// library for an Animalism, Fortitude or Protean Master: Discipline card
/// and move it to himself or herself as a +1 stealth action." Any
/// Methuselah's Gangrel, Lord Ashton in torpor too (rules-digest D25); an
/// action requiring a Gangrel (LSJ 20080604); the card moved by his
/// ability, not played in the normal fashion (rules-qa 119.3), never onto
/// a vampire with that Discipline superior; shuffled after.
pub static LORD_ASHTON: VampireDef = VampireDef {
    name: "Lord Ashton",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorClan("Gangrel"), R::NotHost],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchDisciplineMasterOntoActor(&["Animalism", "Fortitude", "Protean"]),
        ],
    }],
    ..VAMP
};

/// "Sabbat: If Smallpox successfully inflicts hand damage in consecutive
/// rounds of a combat, the opponent gets a pox counter. A minion with any
/// pox counters takes 1 damage during his or her unlock phase. Burn all pox
/// counters when Smallpox leaves the ready region." A counter each time,
/// additional strikes included (PIB 20141210); the damage environmental
/// (RTR 19970630), out of combat, ordered among its controller's unlock
/// effects (rules-qa 7.8).
pub static SMALLPOX_GRIET: VampireDef = VampireDef {
    name: "Smallpox Griet",
    printed: &[own(Stat::PoxOnConsecutiveHandDamage, 1, &[])],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Every,
            requires: &[R::ActivePoxed],
            effects: &[Effect::PoxDamage(1)],
        },
        Rider {
            hook: Hook::HostLeftReady,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnAllPox],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Washington, D.C.: If Sascha is ready, you can draw
/// 1 card after another Methuselah plays a master card. [MERGED] Sabbat
/// cardinal." (Advanced.) Discarding after (ANK 20190606-2); a canceled
/// master too, played as announced; the titles generated. Merged:
/// `SASCHA_VYKOS_MERGED`.
pub static SASCHA_VYKOS_ADV: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    adv: true,
    printed: &[own(Stat::DrawAfterOthersMaster, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// Merged Sascha Vykos (rulebook "Advanced"): the base card's hand size,
/// the advanced card's draw, the cardinal title generated.
pub static SASCHA_VYKOS_MERGED: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    adv: true,
    printed: SASCHA_VYKOS_ADV.printed,
    riders: SASCHA_VYKOS.riders,
    ..VAMP
};

/// "Advanced, Camarilla: During the declaration of Tusk's action, you may
/// burn the top card of your library. If the burned card requires Obfuscate
/// [obf], Tusk gets +1 stealth for the current action. Otherwise, Tusk
/// burns 1 blood." Once, as the action is announced; a card requiring
/// Obfuscate among others counts.
pub static TUSK_ADV: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    adv: true,
    abilities: &[ability(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[R::ActorActing, R::LibraryAtLeast(1)],
        Limit::PerAction,
        &[Effect::BurnTopCardByDiscipline {
            disc: "obf",
            stealth: 1,
            burn: 1,
        }],
    )],
    ..VAMP
};

/// "Camarilla primogen: When stealing blood with a strike that requires
/// Blood Sorcery [tha], Ardan steals an additional blood." A strike card
/// requiring it (a weapon's strike requires none), at any range.
pub static ARDAN_LANE: VampireDef = VampireDef {
    name: "Ardan Lane",
    printed: &[own(
        Stat::StrikeSteal,
        1,
        &[R::PlayedRequiresDiscipline("tha")],
    )],
    ..VAMP
};

/// "Camarilla: Combat cards Nedal plays are not replaced until your next
/// unlock phase."
pub static NEDAL_THE_CARELESS: VampireDef = VampireDef {
    name: "Nedal, The Careless",
    printed: &[own(Stat::CombatCardsHeldUntilUnlock, 1, &[])],
    ..VAMP
};

// ---- Round 27: Secrets of New York, Noites Brasileiras vampires -----------
//
// Caçador de Raposas, Luíza and Marcela print no text but their sect and
// title.

/// "Camarilla primogen: Addison can play cards requiring a prince as if he
/// were a prince." Victor Gerard's reading: the cards he plays only.
pub static ADDISON_PAYNE: VampireDef = VampireDef {
    name: "Addison Payne",
    printed: &[own(Stat::PlaysAsPrince, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: Once each turn, after Aisling performs a successful
/// action, she can discard a card requiring Blood Sorcery [tha] to unlock."
pub static AISLING_STURBRIDGE_G6: VampireDef = VampireDef {
    name: "Aisling Sturbridge",
    group: Some(6),
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::ActionSuccessful],
            &[Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: Aríete can enter combat with a non-Sabbat vampire as a Ⓓ
/// action."
pub static ARIETE: VampireDef = VampireDef {
    name: "Aríete",
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::ActorReady,
        R::TargetSectNot(Sect::Sabbat),
    ])],
    ..VAMP
};

/// "Independent: Once each turn, Bruxa Branca can get +1 intercept for the
/// current action." As she attempts to block, while intercept is needed.
pub static BRUXA_BRANCA: VampireDef = VampireDef {
    name: "Bruxa Branca",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[R::HostAttempting, R::YourAttemptNeedsIntercept],
        Limit::PerTurn,
        &[Effect::AttemptingIntercept(1)],
    )],
    ..VAMP
};

/// "Anarch: Action cards cost Dorinha +1 blood." Action cards are every
/// action card type (rules-qa 60.4).
pub static DORINHA: VampireDef = VampireDef {
    name: "Dorinha, a Confusa",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedCard(CardFilter::ActionCard)],
    )],
    ..VAMP
};

/// "Anarch: Durok gets +1 intercept during actions directed at a card you
/// control." A minion or any other card in play.
pub static DUROK: VampireDef = VampireDef {
    name: "Durok",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::AnyOf(&[
            &[R::DirectedAtYourMinion],
            &[R::DirectedAtYourCard(&[CardFilter::Any])],
        ])],
    )],
    ..VAMP
};

/// "Camarilla primogen: During the polling step of any referendum, if
/// Eduardo is ready, he can discard 1 card at random to get +2 votes." Once
/// a referendum (rules-digest D7).
pub static EDUARDO: VampireDef = VampireDef {
    name: "Eduardo, o Oráculo Mascarado",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostReady, R::HandNotEmpty],
        Limit::PerReferendum,
        &[Effect::DiscardAtRandom(1), Effect::AddVotes(2)],
    )],
    ..VAMP
};

/// "Camarilla: During a bleed action, Hope can burn 1 blood to get +1
/// stealth or +1 bleed." One use a bleed, either way (rules-digest D7,
/// D32).
pub static HOPE: VampireDef = VampireDef {
    name: "Hope",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::HostBloodAtLeast(1),
                R::StealthNeeded,
            ],
            Limit::PerActionCard,
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        ),
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerActionCard,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Camarilla: Once each action, if Kaiser is ready, he can discard a card
/// requiring 1 or more Disciplines to reduce a bleed against you by 1."
pub static KAISER: VampireDef = VampireDef {
    name: "Kaiser",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::RequiresDiscipline,
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostReady, R::IsBleed, R::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Brasília: +1 hand size."
pub static LUANA_DO_LAGO: VampireDef = VampireDef {
    name: "Luana do Lago",
    printed: &[own(Stat::HandSize, 1, &[])],
    ..VAMP
};

/// "Sabbat: Maria gets 1 optional additional strike (limited) each combat."
pub static MARIA_QUITERIA: VampireDef = VampireDef {
    name: "Maria Quitéria",
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[],
        Limit::PerCombat,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: true,
        }],
    )],
    ..VAMP
};

/// "Camarilla Prince of Campina Grande: Mel cannot block vampires with a
/// city title." Read live.
pub static MEL: VampireDef = VampireDef {
    name: "Mel, a Guerreira Vibrante",
    printed: &[own(
        Stat::CannotBlock,
        1,
        &[R::OpponentTitleIn(CITY_TITLES)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Juiz de Fora: +1 strength."
pub static REY: VampireDef = VampireDef {
    name: "Rey, o Mentor",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Curitiba: +1 strength."
pub static TEREZA_ROSSI: VampireDef = VampireDef {
    name: "Tereza Rossi",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Once each combat, Tharmas can burn 1 blood to get 1
/// optional maneuver."
pub static THARMAS: VampireDef = VampireDef {
    name: "Tharmas",
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Maneuver],
    )],
    ..VAMP
};

/// "Camarilla primogen: Thomas can lock a titled vampire controlled by
/// another Methuselah as a +1 stealth Ⓓ action that costs 1 blood." In
/// torpor too, locked or not (rules-qa 57.10).
pub static THOMAS_ARTURO: VampireDef = VampireDef {
    name: "Thomas Arturo",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::NotControlled,
                R::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Anarch Baron of New York: Torque gets 1 optional additional strike
/// (limited) each combat. Titled vampires can enter combat with him as a Ⓓ
/// action." Another Methuselah's, his title read live (Calebros's shape).
pub static TORQUE: VampireDef = VampireDef {
    name: "Torque",
    abilities: &[
        MARIA_QUITERIA.abilities[0],
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::OtherMethuselahsMinion,
            requires: &[R::ActorVampire, R::ActorTitleIn(&[TitleClass::Any])],
            target: target(
                TargetKind::Minion,
                &[R::TargetIsHost, R::NotControlled, R::ActorReady],
            ),
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: Valerie can enter combat with a younger non-Camarilla
/// vampire as a Ⓓ action."
pub static VALERIE_DUVAL: VampireDef = VampireDef {
    name: "Valerie Duval",
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::ActorReady,
        R::Younger,
        R::TargetSectNot(Sect::Camarilla),
    ])],
    ..VAMP
};

/// "Anarch: After Caique enters combat, discard 1 card at random." Every
/// combat, as it begins (Michael Luther's hook).
pub static CAIQUE: VampireDef = VampireDef {
    name: "Caique",
    riders: &[Rider {
        hook: Hook::HostEntersCombat,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(1)],
    }],
    ..VAMP
};

/// "Anarch: If Padraic blocks an older vampire, discard 1 card at random
/// before range is determined during the first round of the resulting
/// combat." As that combat begins, before anything in it.
pub static PADRAIC_CONROY: VampireDef = VampireDef {
    name: "Padraic Conroy",
    riders: &[Rider {
        hook: Hook::HostEntersCombat,
        scope: RiderScope::Controller,
        requires: &[R::BlocksOlder],
        effects: &[Effect::DiscardAtRandom(1)],
    }],
    ..VAMP
};

/// "Camarilla Prince of New York: After a referendum called by Hellene
/// fails, stun her." Held and failed, not canceled; as the action resolves
/// (Cedrick Calhoun's hook).
pub static HELLENE_PANHARD: VampireDef = VampireDef {
    name: "Hellene Panhard",
    riders: &[Rider {
        hook: Hook::OwnReferendumFailed,
        scope: RiderScope::Every,
        requires: &[R::ReferendumFailed],
        effects: &[Effect::StunHost],
    }],
    ..VAMP
};

/// "Camarilla primogen: If Julia successfully bleeds, you get +1 transfer
/// this turn." A bleed for 1 or more, the influence phase following.
pub static JULIA_SOWINSKI: VampireDef = VampireDef {
    name: "Julia Sowinski",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TransfersThisTurn(1)],
    }],
    ..VAMP
};

/// "Camarilla: Once each turn, Gianni can burn 1 blood to give another
/// Camarilla vampire you control +1 intercept." As it attempts to block,
/// while it needs intercept (Oskar Anasov's shape).
pub static GIANNI_DANGELO: VampireDef = VampireDef {
    name: "Gianni D'Angelo",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::YourAttemptNeedsIntercept,
            R::AttemptingNotHost,
            R::AttemptingSectIn(&[Sect::Camarilla]),
            R::HostBloodAtLeast(1),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
    )],
    ..VAMP
};

/// "Camarilla: Once each turn, Katherine can burn 2 blood as she announces
/// a directed action to lock a younger vampire controlled by the target
/// Methuselah. +1 bleed." Alicia Cortez's target, as announced; a locked
/// one kept (rules-qa 57.10).
pub static KATHERINE_WIESE: VampireDef = VampireDef {
    name: "Katherine Wiese",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        windows: &[Window::ActionAsAnnounced],
        actor: Actor::Host,
        requires: &[R::ActorActing, R::ActionDirected, R::HostBloodAtLeast(2)],
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::Younger, R::ControlledByDirectedSeat],
        ),
        terms: None,
        waives_needed: false,
        limit: Some(Limit::PerTurn),
        effects: &[Effect::HostBurnBlood(2), Effect::LockTarget],
    }],
    ..VAMP
};

/// "Sabbat: Once each turn, after O Grande Arquiteto performs a successful
/// directed action, he can put 1 corruption counter on a minion controlled
/// by the target Methuselah." Alicia Cortez's shape.
pub static O_GRANDE_ARQUITETO: VampireDef = VampireDef {
    name: "O Grande Arquiteto",
    abilities: &[ModeDef {
        windows: &[Window::ActionAfterResolution],
        actor: Actor::Host,
        requires: &[R::ActorActing, R::ActionDirected, R::ActionSuccessful],
        target: target(TargetKind::Minion, &[R::ControlledByDirectedSeat]),
        terms: None,
        waives_needed: false,
        limit: Some(Limit::PerTurn),
        effects: &[Effect::CorruptTargetMinion],
    }],
    ..VAMP
};

/// "Camarilla primogen: During referendums he calls, Carter gets +1 vote
/// for each other primogen you control." In torpor too (rules-digest D28).
pub static CARTER_VANDERWEYDEN: VampireDef = VampireDef {
    name: "Carter Vanderweyden",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OtherOwnTitled(TitleClass::Primogen),
        requires: &[R::SourceCalledReferendum],
    }],
    ..VAMP
};

/// "Camarilla primogen: Samira cannot cast votes or ballots against
/// referendums called by a prince." An effective prince (rules-digest
/// §3.15).
pub static SAMIRA: VampireDef = VampireDef {
    name: "Samira",
    printed: &[own(
        Stat::NoVotesAgainst,
        1,
        &[R::CallerTitleIn(&[TitleClass::Prince])],
    )],
    ..VAMP
};

/// "Camarilla primogen: O Encourado can prevent 1 aggravated damage each
/// round." Rowena's shape, aggravated only.
pub static O_ENCOURADO: VampireDef = VampireDef {
    name: "O Encourado",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::AggravatedDamagePending],
        Limit::PerRound,
        &[Effect::PreventAggravated(1)],
    )],
    ..VAMP
};

/// "Camarilla: Once each game, during your unlock phase, Qadir can equip
/// with a weapon card from your hand." Requirements and cost apply
/// (`WEAPON_FROM_HAND`'s terms).
pub static QADIR_AL_ASMAI: VampireDef = VampireDef {
    name: "Qadir al-Asmai",
    abilities: &[ModeDef {
        windows: &[Window::UnlockPhaseOwn],
        limit: Some(Limit::PerGame),
        ..WEAPON_FROM_HAND
    }],
    ..VAMP
};

/// "Camarilla Prince of São João de Meriti: If Sydnelson is ready, he can
/// lock before range is determined to end a combat involving two vampires
/// controlled by other Methuselahs." Alfred Benezri's shape.
pub static SYDNELSON: VampireDef = VampireDef {
    name: "Sydnelson",
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::BothCombatantsOthersVampires,
        ],
        &[Effect::LockHost, Effect::EndCombat],
    )],
    ..VAMP
};

/// "Independent: If a Methuselah controls more locations than you do,
/// Vritra can steal one of those locations as a Ⓓ action that costs 1
/// blood. +1 strength." The count read as announced and as it resolves.
pub static VRITRA: VampireDef = VampireDef {
    name: "Vritra",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::Location),
            R::NotControlled,
            R::CardControllerMoreLocations,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::StealLocation,
        ],
    )],
    ..VAMP
};

/// "Anarch Baron of Recife: During the polling step of any referendum, you
/// can reveal the top card of your crypt, then move it to the bottom; if it
/// is an older vampire, Tubarão gets +1 vote." Once a referendum
/// (rules-digest D7), in torpor too (D25: his votes still not cast).
pub static TUBARAO: VampireDef = VampireDef {
    name: "Tubarão",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::CryptNotEmpty],
        Limit::PerReferendum,
        &[Effect::RevealCryptTopVoteIfOlder],
    )],
    ..VAMP
};

/// "Independent: Once each turn, if Kali is ready, you can discard 1 card at
/// random to reduce the cost of a location card or equipment card you play
/// by 1 pool." Baldesar Rossellini's reduction, announced with the card,
/// the discard paid with the cost.
pub static KALI: VampireDef = VampireDef {
    name: "Kali",
    printed: &[own(
        Stat::SeatPoolOffForRandomDiscard,
        1,
        &[
            R::ThisVampireReady,
            R::AnyOf(&[
                &[R::PlayedCard(CardFilter::Location)],
                &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
            ]),
        ],
    )],
    ..VAMP
};

/// "Anarch: Once each combat, after Elie successfully inflicts any damage
/// on the opposing minion, put 1 corruption counter on that minion." Her
/// strikes' damage landing (rules-digest §3.20), as it lands.
pub static ELIE_SANSARICQ: VampireDef = VampireDef {
    name: "Elie Sansaricq",
    printed: &[own(Stat::CorruptOnDamageOncePerCombat, 1, &[])],
    ..VAMP
};

// ---- Round 28: Heirs to the Blood vampires --------------------------------
//
// Abebe, Angel Chavarria and Brigitte Mandisa ("Independent."), Ariel,
// Black Wallace and Greer Worder ("Sabbat."), Aredhel ("Sabbat. Black
// Hand.") and Frank Weisshadel ("Camarilla.") print no text.

/// "Sabbat: If you control 4 or more True Brujah, burn Al-Muntathir. He
/// cannot use cards requiring Celerity [cel]. Black Hand. Scarce." The
/// count reads every True Brujah its controller controls, in torpor and
/// himself included (D28); the mode played (LSJ 20050322-2, Nehemiah).
pub static AL_MUNTATHIR: VampireDef = VampireDef {
    name: "Al-Muntathir, God's Witness",
    printed: &[
        own(Stat::BurnsWhile, 1, &[R::ControlsOfClan("True Brujah", 4)]),
        own(Stat::CannotPlay, 1, &[R::PlayedRequiresDiscipline("cel")]),
    ],
    ..VAMP
};

/// "Sabbat: If Alcoan is in combat with an ally or younger vampire, you can
/// look at the opposing minion's controller's hand before range is
/// determined during the first round." Ryder's look, once (D7).
pub static ALCOAN: VampireDef = VampireDef {
    name: "Alcoan",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[
            R::FirstRound,
            R::AnyOf(&[&[R::OpponentAlly], &[R::CombatOpponentYounger]]),
        ],
        Limit::PerCombat,
        &[Effect::PeekOpponentControllersHand],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): Annazir can burn a location or steal an
/// equipment as a Ⓓ action. Infernal. +1 bleed." One action of the two
/// kinds, once a turn (ANK 20220615); directed at the card's controller
/// (LSJ 20090324).
pub static ANNAZIR: VampireDef = VampireDef {
    name: "Annazir",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        printed_action(
            target(TargetKind::Card, &[R::TargetCard(CardFilter::Location)]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetCard,
            ],
        ),
        steal_equipment(
            &[
                R::TargetCard(CardFilter::EquipmentWithout(&[])),
                R::NotHost,
                R::NotControlled,
                R::ActorMayHoldTarget,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
                Effect::SameActionAs(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Azrael can move 1 of the blood he would gain from a hunt to
/// another vampire you control instead. He cannot press to end combat."
/// Any hunt, a card's too (D17); to a vampire of his controller's, in
/// torpor too (D28).
pub static AZRAEL: VampireDef = VampireDef {
    name: "Azrael",
    printed: &[
        own(Stat::HuntBloodElsewhere, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Baroque can enter combat with a younger vampire who is not
/// Giovanni or Nosferatu as a Ⓓ action." The clans named so, exactly.
pub static BAROQUE: VampireDef = VampireDef {
    name: "Baroque",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::Younger,
        R::TargetClanNotIn(&["Giovanni", "Nosferatu"]),
    ])],
    ..VAMP
};

/// "Sabbat: If Byzar would be burned, instead put 1 burn counter on him and
/// move him to torpor. If he has 3 burn counters, remove him from the game.
/// +1 stealth." A replacement while controlled (LSJ 20091217, 20100423);
/// a diablerie of him unsuccessful (LSJ 20100228).
pub static BYZAR: VampireDef = VampireDef {
    name: "Byzar",
    printed: &[
        own(Stat::TorporInsteadOfBurn, 3, &[]),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla. Tremere slave: If Cedric successfully blocks a directed
/// action, he may burn 1 blood when the action ends (after combat, if any)
/// to unlock. Flight [FLIGHT]." The blocked action's after-combat window
/// (Gold Pan Dan's); Flight generated.
pub static CEDRIC: VampireDef = VampireDef {
    name: "Cedric",
    abilities: &[
        ability(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[
                R::ActorHasBlocked,
                R::ActionDirected,
                R::HostLocked,
                R::HostBloodAtLeast(1),
            ],
            Limit::PerAction,
            &[Effect::HostBurnBloodToUnlock],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Sabbat: Twice each combat, Chaundice can prevent 2 non-aggravated
/// damage from the opposing minion's strikes that round. Flight [FLIGHT].
/// Tremere antitribu slave." Both uses on one strike (LSJ 20100708);
/// Flight generated.
pub static CHAUNDICE: VampireDef = VampireDef {
    name: "Chaundice",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::StrikeNormalDamagePending],
            Limit::TwicePerCombat,
            &[Effect::PreventStrike {
                n: 2,
                aggravated: false,
            }],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Sabbat: Allies and retainers cost Darlene 1 additional blood.
/// Sterile." Paid with the card's cost (Scout Youngwood's surcharge).
pub static DARLENE_KILLIAN: VampireDef = VampireDef {
    name: "Darlene Killian",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedCard(CardFilter::AllyOrRetainer)],
    )],
    ..VAMP
};

/// "Sabbat: Dovey gets +1 stealth when employing retainers. Black Hand.
/// Sterile."
pub static DOVEY_EBFWE: VampireDef = VampireDef {
    name: "Dovey Ebfwe",
    printed: &[own(Stat::Stealth, 1, &[R::IsEmploy])],
    ..VAMP
};

/// "Independent: Evil Jensen can search your crypt for a vampire and move
/// them to your uncontrolled region as a +1 stealth action that costs 2
/// pool. She must burn 1 blood to attempt to block older vampires." The
/// pool paid as the action resolves (3.6); "older" by capacity, never an
/// ally (D30).
pub static EVIL_JENSEN: VampireDef = VampireDef {
    name: "Evil Jensen",
    printed: &[own(Stat::BlockToll, 1, &[R::OpponentOlder])],
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(2), R::CryptNotEmpty],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayPool(2),
                Effect::CryptClanToUncontrolled {
                    clan: None,
                    blood: 0,
                    younger: false,
                    max_level: None,
                    scarce: false,
                    with: None,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Laibon: Obaluaye gets +1 stealth when hunting. If you control four or
/// more Salubri, burn him. Scarce." Any hunt (D17); the Salubri clan only,
/// himself and torpor included (D28).
pub static OBALUAYE: VampireDef = VampireDef {
    name: "Obaluaye",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsHunt]),
        own(Stat::BurnsWhile, 1, &[R::ControlsOfClan("Salubri", 4)]),
    ],
    ..VAMP
};

/// "Camarilla: Flight [FLIGHT]. Tremere slave." Flight generated.
pub static RUSTICUS: VampireDef = VampireDef {
    name: "Rusticus",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Sabbat: Toy cannot act or block. Toy Chest Test cannot be played on
/// him. Malkavian antitribu slave." His slave's fight is neither an action
/// nor a block (rulebook "Slave").
pub static TOY: VampireDef = VampireDef {
    name: "Toy",
    printed: &[
        own(Stat::CannotAct, 1, &[]),
        own(Stat::CannotBlock, 1, &[]),
        own(
            Stat::UntargetableByCard,
            1,
            &[R::PlayedCard(CardFilter::Named("Toy Chest Test"))],
        ),
    ],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Camarilla: Federico gets 1 optional maneuver during the first round of
/// combat." Antón de Concepción's.
pub static FEDERICO_DI_PADUA: VampireDef = VampireDef {
    name: "Federico di Padua",
    abilities: &[MANEUVER_FIRST_ROUND],
    ..VAMP
};

/// "Sabbat: You can lock Fustuk to unlock a Tremere antitribu. Flight
/// [FLIGHT]. Tremere antitribu slave." Any Methuselah's, in torpor too;
/// from torpor (LSJ 20011022); an unlocked one is no target (rules-qa
/// 48.7: the lock would buy nothing); Flight generated.
pub static FUSTUK: VampireDef = VampireDef {
    name: "Fustuk",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::TargetClan("Tremere antitribu"),
                    R::TargetLocked,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[R::HostUnlocked],
                &[Effect::LockHost, Effect::UnlockTarget],
            )
        },
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Camarilla: As this Grotesque enters play, choose a location you control
/// not chosen for another Grotesque. Remove this Grotesque from the game if
/// you no longer control the location. Flight [FLIGHT]. Tremere slave.
/// Non-unique." Chosen before any contest (LSJ 20080526); none to choose,
/// removed at once (LSJ 20091216); Flight and non-unique generated.
pub static GROTESQUE: VampireDef = VampireDef {
    name: "Grotesque",
    abilities: &[SLAVE_FIGHTS],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BindLocationOnEntry],
    }],
    ..VAMP
};

/// "Independent: If Harlan is diablerized, no blood hunt can be called. He
/// gets -1 intercept during non-bleed actions." Any diablerie of him,
/// Amaranth's too; a card bleed is a bleed.
pub static HARLAN_GRAVES: VampireDef = VampireDef {
    name: "Harlan Graves",
    printed: &[
        own(Stat::NoBloodHuntIfDiablerized, 1, &[]),
        own(Stat::Intercept, -1, &[R::NotBleed]),
    ],
    ..VAMP
};

/// "Sabbat: Helen cannot have or use equipment. Sterile." Enkidu's bar (LSJ
/// 20050315, LSJ 20010210); sterile generated.
pub static HELEN_FAIRCHILD: VampireDef = VampireDef {
    name: "Helen Fairchild",
    printed: &[own(Stat::NoEquipment, 1, &[])],
    ..VAMP
};

/// "Independent: During a bleed action, Hillanvale can burn 1 blood and
/// discard a card requiring Melpominee [mel] to get +1 bleed. She gets -1
/// intercept against non-Independent, non-Anarch vampires." Her own bleed,
/// before it resolves (ANK 20231124, LSJ 19970718), once (rules-qa 6.6).
pub static HILLANVALE: VampireDef = VampireDef {
    name: "Hillanvale",
    printed: &[own(
        Stat::Intercept,
        -1,
        &[
            R::OpponentVampire,
            R::OpponentSectIn(&[Sect::Camarilla, Sect::Sabbat, Sect::Laibon]),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("mel"),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Independent: During a bleed action, The Horde can lock to give another
/// acting infernal minion +1 bleed. Infernal. Non-unique." Any Methuselah's
/// (Toby's), a demon ally included (rules-digest §3.6); from torpor (LSJ
/// 20011022), before the bleed resolves (ANK 20231124); once (D7).
pub static THE_HORDE: VampireDef = VampireDef {
    name: "Horde, The",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostUnlocked, R::OtherActingInfernal, R::IsBleed],
            &[Effect::LockActor, bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Independent: Janet must burn 1 blood to attempt to block." Paid as the
/// attempt is declared; none, no attempt (Muhandis's).
pub static JANET_LANGER: VampireDef = VampireDef {
    name: "Janet Langer",
    printed: &[own(Stat::BlockToll, 1, &[])],
    ..VAMP
};

/// "Independent: Josette can steal a vampire in torpor as a Ⓓ action that
/// costs 2 blood (the stolen vampire stays in torpor)." Graverobbing's
/// target; out of torpor by resolution, it fizzles (ANK 20210124).
pub static JOSETTE: VampireDef = VampireDef {
    name: "Josette",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            super::defs::GRAVEROBBING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::StealTargetVampire,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Jozz can enter combat with a vampire no more than twice his
/// capacity or with an ally as a Ⓓ action. Scarce." His capacity in play,
/// read live; scarce generated (LSJ 20011015).
pub static JOZZ: VampireDef = VampireDef {
    name: "Jozz",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AnyOf(&[
            &[R::TargetAlly],
            &[R::TargetVampire, R::TargetCapacityAtMostActorTimes(2)],
        ]),
    ])],
    ..VAMP
};

/// "Sabbat: La Viuda can draw up to 2 cards as a +1 stealth action (discard
/// down afterward)." The number picked as it resolves, before the draw
/// (Heart of Nizchetus's, rules-qa 11.1).
pub static LA_VIUDA_BLANCA: VampireDef = VampireDef {
    name: "La Viuda Blanca",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DrawUpToThenDiscardDown(2),
        ],
    )],
    ..VAMP
};

/// "Laibon: Langa may enter combat with a vampire controlled by another
/// Methuselah as a Ⓓ action."
pub static LANGA: VampireDef = VampireDef {
    name: "Langa",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
    ])],
    ..VAMP
};

/// "Camarilla: You can search your library for another copy of an action
/// card Ephraim plays after it is played and move that copy to your ash heap
/// (shuffle afterward). If the action succeeds, move the card to your hand."
/// Every action card type (rules-qa 60.4), asked once the card's as-played
/// window passes, a canceled one too (still played, ANK 20190104); a copy
/// milled, any copy of it in the ash heap returns as the action succeeds, a
/// fizzle included (rules-qa 113.25, 56.1).
pub static LORD_EPHRAIM_WAINWRIGHT: VampireDef = VampireDef {
    name: "Lord Ephraim Wainwright",
    printed: &[own(Stat::MillsPlayedActionCopy, 1, &[])],
    ..VAMP
};

/// "Independent. 1 vote (titled): During an action, Lydia can burn 1 blood
/// to get +1 stealth. She cannot use cards requiring Celerity [cel].
/// Scarce." Nergal's stealth, once each action when needed (rules-qa 6.6,
/// 79.1); a card's [cel] mode only is barred (LSJ 20050322-2); title and
/// scarcity generated (LSJ 20010714, LSJ 20011015).
pub static LYDIA_GRAND_PRAETOR: VampireDef = VampireDef {
    name: "Lydia, Grand Praetor",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Independent: If Matthew is ready during your master phase, he can reduce
/// the cost of a master card you play by 1 pool. Scarce." Baldesar
/// Rossellini's reduction, announced with the card (rules-qa 60.7), a master
/// another card plays included (rules-qa 41.13); not in another's master
/// phase.
pub static MATTHEW: VampireDef = VampireDef {
    name: "Matthew",
    printed: &[own(
        Stat::SeatCostOffOncePerTurn,
        1,
        &[
            R::ThisVampireReady,
            R::InOwnMasterPhase,
            R::PlayedCard(CardFilter::Type(CardType::Master)),
        ],
    )],
    ..VAMP
};

/// "Independent: As Mikael chooses a gun strike, he can use the first aim
/// card you find in your library (shuffle afterward). He cannot use cards
/// requiring Celerity [cel]. Scarce. +1 hand size." From the top down (LSJ
/// 20100511), its requirements met (LSJ 20100511), played as if from hand,
/// to his Light Intensifying Goggles too (LSJ 20100209); not after another
/// aim on the strike, a canceled one included (LSJ 20100511). A card's
/// [cel] mode only is barred (LSJ 20050322-2).
pub static MIKAEL_BIRKHOLM: VampireDef = VampireDef {
    name: "Mikael Birkholm",
    printed: &[
        own(Stat::CannotPlay, 1, &[R::PlayedRequiresDiscipline("cel")]),
        own(Stat::HandSize, 1, &[]),
    ],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::NoAimYet, R::StrikingWithGun],
        &[Effect::PlayFirstLibraryAim],
    )],
    ..VAMP
};

/// "Sabbat: +1 intercept."
pub static MORDECHAI_BEN_NUN: VampireDef = VampireDef {
    name: "Mordechai Ben-Nun",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Sabbat: Morlock can strike, ranged: burn a retainer. Black Hand. +1
/// bleed." The opposing minion's retainer, named with the strike (rules-qa
/// 44.9), at either range, through a dodge (rulebook "Dodge"); Black Hand
/// generated (LSJ 20070322).
pub static MORLOCK: VampireDef = VampireDef {
    name: "Morlock",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Retainer)),
                R::TargetOnOpposingCombatant,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::RangedBurnEquipment)],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can look at the top 3 cards of
/// your library. +1 bleed." Once each unlock phase (rules-qa 6.6), in torpor
/// too.
pub static MYRNA_GOLDMAN: VampireDef = VampireDef {
    name: "Myrna Goldman",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::LibraryAtLeast(1)],
        &[Effect::LookAtLibraryTop(3)],
    )],
    ..VAMP
};

/// "Independent: If Nahum is ready during your unlock phase, another ready
/// vampire you control can gain 1 blood. Scarce. +1 bleed." Lupo Giovanni's,
/// once each unlock phase (rules-qa 6.6).
pub static NAHUM_ENOSH: VampireDef = VampireDef {
    name: "Nahum Enosh",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::ActorReady, R::TargetVampire, R::NotHost],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: You can lock Nitidas to get +1 hand size until the end of the
/// turn." Any time he holds the impulse (rules-qa 68.16), in torpor too (LSJ
/// 20011022).
pub static NITIDAS: VampireDef = VampireDef {
    name: "Nitidas",
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::HostUnlocked],
        &[Effect::LockHost, Effect::HandSizeBonusUntilEndOfTurn(1)],
    )],
    ..VAMP
};

/// "Laibon: When Nkechi is in combat, she may burn a blood before range is
/// determined on the first round to allow you to look at the opposing
/// minion's controller's hand." Ryder's look, its blood a cost (rules-digest
/// D3), once each combat.
pub static NKECHI: VampireDef = VampireDef {
    name: "Nkechi",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::FirstRound, R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(1),
            Effect::PeekOpponentControllersHand,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Rocia gets +1 intercept when attempting to block Tremere or
/// Tremere antitribu. She gets an optional press each combat. Flight
/// [FLIGHT]." The acting vampire's clan, read live; Flight generated
/// (rules-qa 84.37).
pub static ROCIA: VampireDef = VampireDef {
    name: "Rocia",
    printed: &[
        own(Stat::Intercept, 1, &[R::OpponentClan("Tremere")]),
        own(Stat::Intercept, 1, &[R::OpponentClan("Tremere antitribu")]),
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Once each turn, if Serenna is ready, she can burn 1 blood
/// to reduce a bleed against you by 2. Scarce." Once in each Methuselah's
/// turn (ANK 20180719-4); scarcity generated (LSJ 20011015).
pub static SERENNA_THE_WHITE: VampireDef = VampireDef {
    name: "Serenna the White",
    abilities: &[ability(
        &[Window::ReactionDuringAction],
        Actor::Host,
        &[
            R::HostReady,
            R::IsBleed,
            R::DirectedAtYou,
            R::HostBloodAtLeast(1),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::ReduceBleed(2)],
    )],
    ..VAMP
};

/// "Sabbat: If Silas is ready during your discard phase, he can burn 1 blood
/// to give you +1 discard phase action." Once each discard phase (rules-qa
/// 6.6), as Powerbase: Los Angeles's grant (rules-qa 28.12).
pub static SILAS: VampireDef = VampireDef {
    name: "Silas",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::GrantDiscardAction],
    )],
    ..VAMP
};

/// "Camarilla: While Slag is ready, Methuselahs playing or discarding cards
/// in a referendum shows you their replacements." Whatever other
/// Methuselahs' replacements put into their hands while the referendum is
/// under way, a draw alternative's included.
pub static SLAG: VampireDef = VampireDef {
    name: "Slag",
    printed: &[own(Stat::ShowsReferendumReplacements, 1, &[])],
    ..VAMP
};

/// "Sabbat: During an action, Sylvie can discard a political action card to
/// get +1 stealth or +1 intercept. Sterile." Abraham DuSable's, each only
/// when needed (rules-qa 3.2), once each action (rules-qa 6.6); sterile
/// generated.
pub static SYLVIE_HELGON: VampireDef = VampireDef {
    name: "Sylvie Helgon",
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Type(CardType::PoliticalAction),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::StealthNeeded],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Type(CardType::PoliticalAction),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Host,
                &[R::InterceptNeeded],
                &[Effect::AddIntercept(1)],
            )
        },
    ],
    ..VAMP
};

/// "Independent: When in combat with a Salubri, Tanginé cannot strike except
/// to dodge or end combat. She may inflict 1 damage on any non-Salubri
/// minion or retainer as a Ⓓ action." The opposing minion's clan, read live;
/// a retainer loses 1 life; one action for either target kind.
pub static TANGINE: VampireDef = VampireDef {
    name: "Tanginé",
    printed: &[own(
        Stat::StrikesOnlyDodgeOrCombatEnds,
        1,
        &[R::OpponentClan("Salubri")],
    )],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::OtherThanActor, R::TargetNotOfClan("Salubri")],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DamageTarget(1),
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[R::TargetCard(CardFilter::Type(CardType::Retainer))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::SameActionAs(0),
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Titus can steal equipment from a minion controlled by your
/// predator or prey as a Ⓓ action. +1 strength." Not a second vehicle
/// (rules-qa 17.4).
pub static TITUS_CAMILLE: VampireDef = VampireDef {
    name: "Titus Camille",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::TargetOnPredatorOrPreyMinion,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: After any Methuselah plays a master card, you may look at
/// that Methuselah's hand (after the replacement card is drawn). +1
/// strength." In torpor too; a canceled master counts (played as
/// announced); a master not replaced at once, the hand without it (ANK
/// 20180512).
pub static TROGLODYTIA: VampireDef = VampireDef {
    name: "Troglodytia",
    printed: &[
        own(Stat::LooksAfterMaster, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: In combat, the controller of the minion opposing Uriel
/// plays with an open hand." Harold Tanner's.
pub static URIEL: VampireDef = VampireDef {
    name: "Uriel",
    printed: &[own(Stat::OpponentOpenHandInCombat, 1, &[])],
    ..VAMP
};

/// "Independent: During an action, Veejay can burn 2 blood to get +1
/// stealth. Scarce." Lydia's, once each action when needed (rules-qa 6.6,
/// 79.1); scarcity generated (LSJ 20011015).
pub static VEEJAY_VINOD: VampireDef = VampireDef {
    name: "Veejay Vinod",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(2), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(2), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: During an action, Virginie can burn 1 blood to get +1
/// bleed." During her bleed, before resolution (ANK 20231124, LSJ
/// 19970718), once each action (rules-qa 6.6).
pub static VIRGINIE_PRODIGY: VampireDef = VampireDef {
    name: "Virginie, Prodigy",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Independent: Xeper gets +1 vote for each ready unique infernal vampire
/// you control. He can steal an ally controlled by another Methuselah as a
/// Ⓓ action. Infernal." Himself counted, read live, again through the
/// polling once he votes (owner, 2026-11-19); not titled, added to a
/// title's (LSJ 20100601).
pub static XEPER_SULTAN_OF_LEPERS: VampireDef = VampireDef {
    name: "Xeper, Sultan of Lepers",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OwnReadyUniqueInfernal,
        requires: &[],
    }],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetAlly,
        ],
    )],
    ..VAMP
};

// ---- Round 29: Keepers of Tradition vampires --------------------------------

/// "Camarilla: Frenzy cards cannot be played on Aleister." A frenzy card
/// played on him: one targeting or affecting him (rules-digest §3.19).
pub static ALEISTER_CROWLEY: VampireDef = VampireDef {
    name: "Aleister Crowley",
    printed: &[own(Stat::FrenzyImmune, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Alex successfully bleeds, the target Methuselah can burn 1
/// additional pool to steal him after resolution." The bleed's target as it
/// resolved, after redirects (rules-qa 50.3); once after the bleed (D8);
/// theirs for good.
pub static ALEX_WILKINS: VampireDef = VampireDef {
    name: "Alex Wilkins",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::BledMethuselah,
        &[
            R::ActorActing,
            R::IsBleed,
            R::BleedSuccessful,
            R::PoolAtLeast(1),
        ],
        Limit::PerAction,
        &[Effect::PayPool(1), Effect::StealHost],
    )],
    ..VAMP
};

/// "Camarilla primogen: +1 strength."
pub static ALLANYAN_SERATA: VampireDef = VampireDef {
    name: "Allanyan Serata",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla: If any vampire successfully hunts while the Ankou is ready
/// and unlocked, the Ankou can burn that vampire as a Ⓓ action that turn
/// (even on another Methuselah's turn)." A hunt getting its blood (rules-qa
/// 89.1), any Methuselah's vampire, the Ankou ready and unlocked then; on
/// another Methuselah's turn, offered as they end their minion phase (Enkil
/// Cog's moment, rules-qa 49.6).
pub static ANKOU_THE: VampireDef = VampireDef {
    name: "Ankou, The",
    riders: &[Rider {
        hook: Hook::VampireHuntsSuccessfully,
        scope: RiderScope::Every,
        requires: &[R::HostReady, R::HostUnlocked],
        effects: &[Effect::MarkHunterForHost],
    }],
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare, Window::OthersMinionPhaseEnd],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::TargetMarkedByHost],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Brussels: During your minion phase, Dieudonne can
/// burn 1 blood to unlock after performing a successful action." Once in
/// the phase (D7); a fizzled action counts (ANK 20220218); his name is no
/// baron's title (PIB 20151116).
pub static BARON_DIEUDONNE: VampireDef = VampireDef {
    name: "Baron Dieudonne",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OwnMinionPhase,
                R::ActorActing,
                R::ActionSuccessful,
                R::HostBloodAtLeast(1),
                R::HostLocked,
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

static BERNARD_HUNT: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            R::TargetVampire,
            R::TargetCapacityAtMost(4),
            R::TargetBloodHuntable,
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BloodHuntChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla: Bernard can call a blood hunt on a vampire with capacity 4
/// or less as a +1 stealth political action." Modifiers and reactions
/// during and after it (LSJ 20081202-2); not usable with no such vampire to
/// choose (LSJ 20100129, ANK 20191228); a blood hunt for the blood-hunt
/// readers, as Veles' Hunt's.
pub static BERNARD_THE_SCOURGE: VampireDef = VampireDef {
    name: "Bernard, the Scourge",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BERNARD_HUNT),
        ],
    )],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static BETH_MALCOLM: VampireDef = VampireDef {
    name: "Beth Malcolm",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Toreador and Toreador antitribu get +1 bleed against you."
/// Any Methuselah's, bleeding her controller as the bleed resolves (Sir
/// Ralph Hamilton's shape); from torpor too (D25).
pub static BETHANY_RAY: VampireDef = VampireDef {
    name: "Bethany Ray",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::AnyOf(&[
                &[R::ActorClan("Toreador")],
                &[R::ActorClan("Toreador antitribu")],
            ]),
            R::TargetIsSourceController,
        ],
    }],
    ..VAMP
};

/// "Camarilla primogen: +1 bleed."
pub static BLOODY_MARY: VampireDef = VampireDef {
    name: "Bloody Mary",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: If you control the Edge, Bulscu can steal a location or an
/// equipment costing 3 or fewer blood or pool as a Ⓓ action." One action of
/// the two kinds (Annazir's); the cost cap on both; another Methuselah's
/// card only (D12, rules-qa 90.4). Merged: `BULSCU_MERGED`.
pub static BULSCU_BASE: VampireDef = VampireDef {
    name: "Bulscu",
    abilities: &[
        ModeDef {
            requires: &[R::HasEdge],
            ..steal_equipment(
                &[
                    R::TargetCard(CardFilter::Location),
                    R::TargetCard(CardFilter::CostAtMost(3)),
                    R::NotControlled,
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::StealLocation,
                ],
            )
        },
        ModeDef {
            requires: &[R::HasEdge],
            ..steal_equipment(
                &[
                    R::TargetCard(CardFilter::EquipmentWithout(&[])),
                    R::TargetCard(CardFilter::CostAtMost(3)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::StealTargetCard,
                    Effect::SameActionAs(0),
                ],
            )
        },
    ],
    ..VAMP
};

/// Bulscu merged: his base card's steal, his advanced card's stealth and
/// strength; "[MERGED] Prince of Budapest" generated
/// (`CryptCard::merged_title`).
pub static BULSCU_MERGED: VampireDef = VampireDef {
    name: "Bulscu",
    adv: true,
    printed: BULSCU.printed,
    abilities: BULSCU_BASE.abilities,
    ..VAMP
};

/// "Camarilla Prince of Prague: Once results of a referendum are tallied,
/// Carlak gains 1 blood for each Methuselah casting no votes in favor and 1
/// or more votes against the referendum. He gets 1 optional press each
/// combat." Any referendum, a blood hunt's too; every source of a
/// Methuselah's counted (Marcos Belegrad's, rules-qa 51.1); from torpor too
/// (D25).
pub static CARLAK: VampireDef = VampireDef {
    name: "Carlak",
    printed: &[
        own(Stat::BloodPerOnlyAgainstMethuselah, 1, &[]),
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: You can burn 1 pool to cancel a blood hunt called on Zaroff
/// and move him to the uncontrolled region." Once the blood hunt passed,
/// before the burn, as Dogs of War's and Gangrel Conspiracy's cancel (LSJ
/// 20081203-2; owner, rules-qa 122.38), as often as one is called on him
/// (RTR 20180511), a political one too; banished (advanced rules §6.4.1).
pub static COUNT_ZAROFF: VampireDef = VampireDef {
    name: "Count Zaroff",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::TargetHuntedToBurn],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Host,
            &[R::PoolAtLeast(1)],
            &[
                Effect::PayPool(1),
                Effect::SaveFromHuntBurn { cancels: true },
                Effect::HostToUncontrolled,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Once each combat involving another vampire you control, Don
/// Caravelli can burn 1 blood to give that vampire 1 press." In the press
/// step (PIB 20150121); his controller's other vampire, not an ally; from
/// torpor too (D25).
pub static DON_CARAVELLI: VampireDef = VampireDef {
    name: "Don Caravelli",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::ForOwnCombatant,
        &[R::HostBloodAtLeast(1), R::ActorVampire, R::NotHost],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// "Camarilla Prince of London: Ventrue in combat with John cannot strike:
/// combat ends. During the polling step of any referendum, he can discard a
/// card requiring Blood Sorcery [tha] to get +2 votes." The clan Ventrue
/// only; Rebekah's shape: once a referendum, locked too (ANK 20220705), a
/// card printing [tha] (rules-qa 15.2).
pub static DR_JOHN_DEE: VampireDef = VampireDef {
    name: "Dr. John Dee",
    printed: &[Printed {
        stat: Stat::NoCombatEnds,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ventrue")],
    }],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Titled vampires get +1 bleed against you." Any Methuselah's,
/// the title read live as the bleed resolves (rules-qa 13.2).
pub static FREDDY_GAGE: VampireDef = VampireDef {
    name: "Freddy Gage",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ActorTitleIn(&[TitleClass::Any]),
            R::TargetIsSourceController,
        ],
    }],
    ..VAMP
};

/// "Camarilla: Gotsdam can burn 1 blood to strike: combat ends. He treats
/// aggravated damage as normal damage in combat. Frenzy cards cannot be
/// played on him." The strike as often as paid; his own controller's
/// frenzy cards too (rules-digest §3.19).
pub static GOTSDAM: VampireDef = VampireDef {
    name: "Gotsdam, The Tired Warrior",
    printed: &[
        own(Stat::AggravatedAsNormal, 1, &[]),
        own(Stat::FrenzyImmune, 1, &[]),
    ],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
        ],
    )],
    ..VAMP
};

/// "Camarilla: While you have the Edge, Gracetius can wake. +1 strength."
/// The wake cards' moments: another's action, its as-played window too,
/// never in combat (ANK 20210817); an option, not an obligation (TOM
/// 19951129); woken for the rest of the action.
pub static GRACETIUS: VampireDef = VampireDef {
    name: "Gracetius",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[mode_of(
        &[Window::Wake, Window::CardAsPlayed],
        Actor::Host,
        &[R::HasEdge, R::HostMayWake],
        &[Effect::Wake],
    )],
    ..VAMP
};

/// "Camarilla Prince of Berlin: Gustav can lock during the polling step of
/// any referendum to get +5 votes. +1 bleed." A blood hunt's too; none in
/// an automatic pass (PIB 20150105, LSJ 19980107).
pub static GUSTAV_BREIDENSTEIN: VampireDef = VampireDef {
    name: "Gustav Breidenstein",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostUnlocked],
        Limit::PerReferendum,
        &[Effect::LockHost, Effect::AddVotes(5)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Lock any younger vampire who attempted and failed
/// to block an undirected action (successful or not) Gwyedd performed,
/// after resolution." Gracis Nostinus's lock, as the after-resolution
/// window opens; an attempt failing while another blocks too.
pub static GWYEDD: VampireDef = VampireDef {
    name: "Gwyedd",
    printed: &[own(
        Stat::LockFailedYoungerBlockersAfterResolution,
        1,
        &[R::ActionUndirected],
    )],
    ..VAMP
};

/// "Camarilla: You can draw 1 card after Herbert performs a successful
/// equip action (discard down afterward)." Any equip action (rules-qa
/// 80.44); a fizzle too (ANK 20220218); once after it.
pub static HERBERT_WESTIN: VampireDef = VampireDef {
    name: "Herbert Westin",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActorActing, R::IsEquipAction, R::ActionSuccessful],
        Limit::PerAction,
        &[Effect::DrawThenDiscardDown(1)],
    )],
    ..VAMP
};

/// "Camarilla: While Hiram is ready, actions to burn a location you control
/// cost 1 additional blood." Any minion's action, his own and his
/// Methuselah's included, a card's or a granted one (a location's own burn
/// action); an action cost as Marcellus's, his readiness read as announced
/// and as it resolves (rules-qa 42.1, 62.7).
pub static HIRAM_DEVRIES: VampireDef = VampireDef {
    name: "Hiram \"Hide\" DeVries",
    printed: &[
        own(
            Stat::ActionCost,
            1,
            &[R::ThisVampireReady, R::BurnsLocationYouControl],
        ),
        Printed {
            stat: Stat::ActionCost,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ThisVampireReady, R::BurnsLocationYouControl],
        },
    ],
    ..VAMP
};

/// "Camarilla Prince of Monaco: Cards requiring Potence [pot] cost Jann 1
/// fewer blood. +1 bleed." Against Lucian's toll only a strike card played
/// as the strike is chosen (LSJ 20090529): one committed at the maneuver
/// pays it as a strike.
pub static JANN_BERGER: VampireDef = VampireDef {
    name: "Jann Berger",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("pot")]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: While Johan is bleeding, any older vampire can burn 1 blood
/// to reduce the bleed amount by 1." Any Methuselah's vampire, his own
/// controller's and a torpid one too, before resolution, as often as paid
/// (rules-qa 79.3).
pub static JOHAN_WREDE: VampireDef = VampireDef {
    name: "Johan Wrede",
    abilities: &[mode_of(
        &[
            Window::ReactionDuringAction,
            Window::ActionDuring,
            Window::ActionWouldBeSuccessful,
        ],
        Actor::AnyMethuselahsVampire,
        &[
            R::IsBleed,
            R::ActingIsHost,
            R::ActorOlderThanHost,
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::ReduceBleed(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Amsterdam: If a political action card Johannes
/// plays or a referendum he calls is canceled, the Methuselah canceling it
/// burns 2 pool." The canceling card's or ability's player; an effect
/// (rules-qa D3); never a blood hunt, no vampire calls it.
pub static JOHANNES_CASTELEIN: VampireDef = VampireDef {
    name: "Johannes Castelein",
    printed: &[own(Stat::CancelerBurnsPool, 2, &[])],
    ..VAMP
};

/// "Camarilla: Unlock Joseph after any Methuselah puts a master location
/// in play." Played or put in play by another card, in torpor too.
pub static JOSEPH_DIGIACCOMO: VampireDef = VampireDef {
    name: "Joseph DiGiaccomo",
    riders: &[Rider {
        hook: Hook::MasterLocationEntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::UnlockHost],
    }],
    ..VAMP
};

/// "Camarilla: Kalila gets +1 stealth during actions directed at a
/// location." Bulscu's shape: an action at another Methuselah's location
/// (a locquipment too); one at her own Methuselah's is undirected (rules-qa
/// 17.2, 20.1), no stealth.
pub static KALILA: VampireDef = VampireDef {
    name: "Kalila",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::DirectedAtCard(&[CardFilter::Location])],
    )],
    ..VAMP
};

/// "Camarilla: If Keller is ready and unlocked, minions burn 1 blood or
/// life after bleeding you successfully." Mandatory, any Methuselah's
/// minion bleeding his controller for 1 or more after redirects (rules-qa
/// 24.4), as the bleed resolves (Alonso Petrodon's timing, rules-qa 57.1);
/// an ally burns life, burned at none.
pub static KELLER_THIEL: VampireDef = VampireDef {
    name: "Keller Thiel",
    riders: &[Rider {
        hook: Hook::BledSuccessfully,
        scope: RiderScope::Every,
        requires: &[R::HostReady, R::HostUnlocked],
        effects: &[Effect::ActingBurnsBloodOrLife(1)],
    }],
    ..VAMP
};

/// "Camarilla: Allies cannot block Lord Fianna. Red List. +1 stealth."
/// Stanislava's bar; Red List generated (`CryptCard::red_list`).
pub static LORD_FIANNA: VampireDef = VampireDef {
    name: "Lord Fianna",
    printed: &[
        own(Stat::AlliesCannotBlock, 1, &[]),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Lynn cannot have a haven (instead any haven that she would
/// receive is burned)." Burned as the step settles, however it came (an
/// equip, Secure Haven put on her, a move): the play itself legal, its cost
/// paid (rules-digest D14, D2).
pub static LYNN_THOMPSON: VampireDef = VampireDef {
    name: "Lynn Thompson",
    printed: &[own(Stat::BurnsHavensReceived, 1, &[])],
    ..VAMP
};

/// "Camarilla: Other Tremere get +1 intercept during actions directed at
/// MacAlister." Any other Tremere (rules-digest D11), in torpor too (D25:
/// no "ready"); an action at a card on him is not directed at him.
pub static MACALISTER_MARSHALL: VampireDef = VampireDef {
    name: "MacAlister Marshall",
    printed: &[Printed {
        stat: Stat::Intercept,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::ActorClan("Tremere"), R::DirectedAtThisVampire],
    }],
    ..VAMP
};

/// "Independent: Mictlantecuhtli is immune to damage from weapons. Each of
/// your other ready vampires gains 1 blood after he commits diablerie
/// (before the blood hunt is called). +1 strength." Immune: none lands,
/// unpreventable or out of combat too (LSJ 20010627) — a weapon's strike
/// and what it adds (TOM 19960225), Talbot's Chainsaw's unlock damage (LSJ
/// 20090304-1); a weapon's damage on its own bearer is environmental (LSJ
/// 19970801). Any diablerie of his, a blocked one's too.
pub static MICTLANTECUHTLI: VampireDef = VampireDef {
    name: "Mictlantecuhtli",
    printed: &[
        own(Stat::WeaponDamageImmune, 1, &[]),
        own(Stat::OwnReadyVampiresGainOnDiablerie, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: During your predator's minion phase, they can burn 1 pool to
/// unlock and take control of Miguel until the end of the minion phase. +1
/// bleed." The predator's use, once in their minion phase, any time in it
/// (rules-digest D7), not an action; Miguel in torpor too (no "ready",
/// D25); back as that minion phase ends.
pub static MIGUEL_CORDOVERA: VampireDef = VampireDef {
    name: "Miguel Cordovera",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::HostControllersPredator,
            &[R::OwnMinionPhase, R::PoolAtLeast(1)],
            &[
                Effect::PayPool(1),
                Effect::UnlockTarget,
                Effect::TakeControlOfTargetUntilMinionPhaseEnd,
            ],
        )
    }],
    ..VAMP
};

static MONTECALME_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseCard(CardFilter::Location)],
    effect: RefEffect::BurnChosenCard,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla Toreador Justicar: Montecalme can call a referendum to burn
/// any location as a +1 stealth political action." Any Methuselah's
/// location, chosen in the terms (undirected, rules-digest D6); not called
/// with none in play (LSJ 20100129). Justicar generated.
pub static MONTECALME: VampireDef = VampireDef {
    name: "Montecalme",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&MONTECALME_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Pedrag cannot commit diablerie." Ferox's bar: no diablerie
/// action, none after a block sends to torpor.
pub static PEDRAG_HASEK: VampireDef = VampireDef {
    name: "Pedrag Hasek",
    printed: &[own(Stat::CannotDiablerize, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: If there are any Gehenna cards in play during your
/// unlock phase, you can remove Philippe from the game to gain 6 pool."
/// Once in that phase (rules-qa 6.6), in torpor too (D25), any
/// Methuselah's Gehenna card, read as used. Primogen generated.
pub static PHILIPPE_DE_MARSEILLES: VampireDef = VampireDef {
    name: "Philippe de Marseilles",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::GehennaInPlay(1)],
        &[Effect::RemoveHostFromGame, Effect::GainPool(6)],
    )],
    ..VAMP
};

/// "Independent: Rathmere gets +1 strength in combat with a Sabbat
/// vampire." The opposing vampire's sect read live; an ally has none.
pub static RATHMERE: VampireDef = VampireDef {
    name: "Rathmere",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    ..VAMP
};

/// "Camarilla: While Reiner is ready, master discipline cards can be played
/// as trifles." Any Methuselah's (rules-digest D11), read as the card
/// resolves; one trifle's action a master phase still (rulebook "Trifle").
pub static REINER_STOSCHKA: VampireDef = VampireDef {
    name: "Reiner Stoschka",
    printed: &[own(
        Stat::MasterDisciplineTrifles,
        1,
        &[R::ThisVampireReady],
    )],
    ..VAMP
};

/// "Camarilla: Ventrue get -1 intercept against Ruxandra. You can use a
/// discard phase action and lock her to discard any number of cards." All
/// discarded, then replaced (LSJ 19981005, ANK 20230404); both in torpor
/// too (LSJ 20011022).
pub static RUXANDRA: VampireDef = VampireDef {
    name: "Ruxandra",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentClan("Ventrue")],
    )],
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Host,
        &[R::HostUnlocked, R::DiscardPhaseActionLeft],
        &[
            Effect::SpendDiscardPhaseAction,
            Effect::LockHost,
            Effect::DiscardUpTo(u8::MAX),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Santaleous gets +1 bleed for each unique hunting ground in
/// play. He can burn 3 blood to cancel a master card as it is played." Any
/// Methuselah's hunting grounds and master cards (rules-digest D11), as
/// often as he pays (ANK 20200420-2), the canceled card's cost paid (LSJ
/// 20090601-2); in torpor too (D25).
pub static SANTALEOUS: VampireDef = VampireDef {
    name: "Santaleous",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::UniqueHuntingGroundsInPlay,
        requires: &[],
    }],
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[R::HostBloodAtLeast(3), R::PlayedCardIsMaster],
        &[
            Effect::HostBurnBlood(3),
            Effect::CancelPlayed { refund: false },
        ],
    )],
    ..VAMP
};

/// "Camarilla: If Sergei blocks, you can look at the acting Methuselah's
/// hand, and he can burn 1 blood to discard 1 action card from it before
/// block resolution. +1 intercept." Each once that block (rules-qa 16.1);
/// an action card of any action type (60.4), the choice showing them
/// (16.3); its replacement unseen (ANK 20211020, PIB 20121031).
pub static SERGEI_VOSHKOV: VampireDef = VampireDef {
    name: "Sergei Voshkov, The Eye",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionBlocked],
                Actor::Host,
                &[R::ActorHasBlocked],
                &[Effect::PeekActingControllersHand],
            )
        },
        ModeDef {
            terms: Some(Terms::ActingHandCard(CardFilter::ActionCard)),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionBlocked],
                Actor::Host,
                &[R::ActorHasBlocked, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla: Sheva gets +1 strength in combat with a Lasombra."
pub static SHEVA_CARR: VampireDef = VampireDef {
    name: "Sheva Carr",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Lasombra")])],
    ..VAMP
};

/// "Independent: Shiloh can enter combat with a younger vampire as a Ⓓ
/// action. If she is ready during your unlock phase, another ready vampire
/// you control takes 1 unpreventable damage." Another Methuselah's younger
/// vampire (rules-digest D30); the damaged one her controller's pick,
/// mandatory, none with no other ready vampire (Béatrice's shape).
pub static SHILOH_MARIE: VampireDef = VampireDef {
    name: "Shiloh Marie, Vengeance",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::Younger,
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::OtherReadyVampireDamaged(1)],
    }],
    ..VAMP
};

/// "Independent: You can discard a master card to have Talbot attempt to
/// enter combat with a minion as a +1 stealth Ⓓ action." The master card
/// the action's cost, discarded as it resolves, none left a fizzle
/// (rules-digest D20; rules-qa 59.1, 117.1); another Methuselah's ready
/// minion (Barachiel's convention).
pub static TALBOT: VampireDef = VampireDef {
    name: "Talbot",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        requires: &[],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[R::NotControlled, R::ActorReady],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Themistocles can burn a location as a Ⓓ action that costs 1
/// blood." Any location, his own Methuselah's undirected (rules-digest
/// D12); the blood paid as the action resolves (D20).
pub static THEMISTOCLES: VampireDef = VampireDef {
    name: "Themistocles",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Location)],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: While Tomaine is ready and your prey controls a
/// ready Sabbat vampire, you prey gets +1 hand size." ("you prey": his
/// controller's prey.) Read live (rules-digest D13). Primogen generated.
pub static TOMAINE: VampireDef = VampireDef {
    name: "Tomaine",
    printed: &[own(
        Stat::PreyHandSize,
        1,
        &[
            R::ThisVampireReady,
            R::TargetSeatControlsReadySect {
                sect: Sect::Sabbat,
                not: false,
            },
        ],
    )],
    ..VAMP
};

const TRYPHOSA_BLEEDS: &[R] = &[R::ThisVampireReady, R::IsBleed, R::ActorClan("Malkavian")];

/// "Camarilla Prince of Rome: While Tryphosa is ready, any Malkavian's
/// bleed actions cost 1 additional blood and get +1 stealth." Any
/// Methuselah's Malkavian, her too (rules-digest D11): the action's cost,
/// payable as announced, paid as it succeeds only (PIB 20121031; rules-qa
/// 42.1). Prince generated.
pub static TRYPHOSA: VampireDef = VampireDef {
    name: "Tryphosa",
    printed: &[
        own(Stat::ActionCost, 1, TRYPHOSA_BLEEDS),
        own(Stat::Stealth, 1, TRYPHOSA_BLEEDS),
        Printed {
            stat: Stat::ActionCost,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: TRYPHOSA_BLEEDS,
        },
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: TRYPHOSA_BLEEDS,
        },
    ],
    ..VAMP
};

/// "Camarilla: Vidal can meet the clan, sect, or non-infernal vampire trait
/// (e.g., Black Hand) requirement to play any card. He can meet a given
/// requirement only once each game. +1 bleed." Spent as the card is
/// played, canceled too (ANK 20200710); for that card's effects only (RTR
/// 20070707, LSJ 20101013); his Methuselah's master cards too (LSJ
/// 20091015); a title brings its sect (LSJ 20050128), never its votes (ANK
/// 20231221); never for a card played by another (LSJ 20050119) nor a burn
/// option (LSJ 20050225). Sabbat paths, slave and circle are traits he
/// meets, "advanced" never; of a requirement's alternatives his player
/// chooses which he meets (`Choice::MeetAs`), a nondescript "X votes"
/// title meeting "titled" once (owner, 2026-11-12; ANK 20211019).
pub static VIDAL_JARBEAUX: VampireDef = VampireDef {
    name: "Vidal Jarbeaux",
    printed: &[
        own(Stat::MeetsRequirementsOncePerGame, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: +1 stealth."
pub static VIKTOR: VampireDef = VampireDef {
    name: "Viktor, The Night General",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: During your discard phase, William can burn 2 blood
/// to unlock a minion you control." Once that phase (rules-digest D7), from
/// torpor too (D25); any minion of his controller's, himself or a torpid
/// one (D28), a locked one only (rules-qa 48.7, as Watchtower: Four Ride
/// Forth's, 89.18). Primogen generated.
pub static WILLIAM_THORBECKE: VampireDef = VampireDef {
    name: "William Thorbecke",
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::Controlled, R::TargetLocked],
        }),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: If Zelios is ready, you can lock him to pay the
/// pool cost of a location with his blood instead. +1 strength." Announced
/// with the card as Jack's lock: ready and unlocked, the whole pool cost
/// left after the reductions paid in his blood, so only with that much
/// (rules-digest D3). Primogen generated.
pub static ZELIOS: VampireDef = VampireDef {
    name: "Zelios",
    printed: &[
        own(
            Stat::LockPaysLocationPoolWithBlood,
            1,
            &[R::ThisVampireReady],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

// ---- Round 30: Lords of the Night vampires ----------------------------------

// Ahmose Chambers, Anjalika Underwood, Belle Equitone, Brian Thompson, Clea
// Auguste d'Holford and Kay Polerno ("Independent.") print no text; Bertrand
// d'Anjou, Evan Rogers ("Independent: Blood cursed.") and Kashan
// ("Independent. 1 vote (titled): Blood cursed.") only generated traits.

/// "Camarilla: If Arnulf attempts to block, the acting minion cannot play
/// action modifier cards requiring Dementation [dem], Dominate [dom],
/// Necromancy [nec] or Presence [pre] until the end of the action." From the
/// attempt, failed or not, to the action's end, Arnulf gone or not (D33).
pub static ARNULF_JORMUNGANDRSSON: VampireDef = VampireDef {
    name: "Arnulf Jormungandrsson",
    riders: &[Rider {
        hook: Hook::HostAttemptsBlock,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ActingNoModifiersRequiring(&[
            "dem", "dom", "nec", "pre",
        ])],
    }],
    ..VAMP
};

/// "Independent: Bakr can enter combat with a minion as a +1 stealth action
/// that costs 1 blood. Blood cursed." Another Methuselah's minion (rules-qa
/// 17.3); the blood the action's cost (D20).
pub static BAKR: VampireDef = VampireDef {
    name: "Bakr",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::NotControlled, R::ActorReady]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: During an action, Chavi can burn 1 blood to get +1
/// stealth. While she is ready, you get +1 hand size. Red List." Once each
/// action, when needed (rules-qa 6.6, 3.2).
pub static CHAVI_ORACZKO: VampireDef = VampireDef {
    name: "Chavi Oraczko",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    abilities: &[STEALTH_FOR_BLOOD],
    ..VAMP
};

/// "During an action, … can burn 1 blood to get +1 stealth" (Chavi
/// Oraczko, Dmitri Borodin).
const STEALTH_FOR_BLOOD: ModeDef = ability(
    &[Window::ActionDuring],
    Actor::Host,
    &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
    Limit::PerAction,
    &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
);

/// "Independent: Once each combat, Dmitri can burn 1 blood to prevent all
/// damage from an opposing minion's strike. During an action, he can burn 1
/// blood to get +1 stealth. Blood cursed." The strike's damage only,
/// aggravated too, not offered without it pending (LSJ 20001114).
pub static DMITRI_BORODIN: VampireDef = VampireDef {
    name: "Dmitri Borodin",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::StrikeDamagePending],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::PreventStrikeDamage],
        ),
        STEALTH_FOR_BLOOD,
    ],
    ..VAMP
};

/// "Independent: Durga Syn can burn 1 blood to strike: steal equipment
/// with first strike. She does not lock for blocking an ally or a vampire
/// with capacity 4 or less." Any equipment, named with the strike, close
/// range (rules-qa 21.1); the capacity read as the block succeeds (D30).
pub static DURGA_SYN: VampireDef = VampireDef {
    name: "Durga Syn",
    printed: &[
        own(Stat::NoLockForBlocking, 1, &[R::OpponentAlly]),
        own(
            Stat::NoLockForBlocking,
            1,
            &[R::OpponentVampire, R::OpponentCapacityAtMost(4)],
        ),
    ],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetOnOpposingCombatant,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::StealEquipment),
                Effect::FirstStrike,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Francis gets +1 strength in combat with a Toreador or
/// Toreador antitribu."
pub static FRANCIS_MILLINER: VampireDef = VampireDef {
    name: "Francis Milliner",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::AnyOf(&[
            &[R::OpponentClan("Toreador")],
            &[R::OpponentClan("Toreador antitribu")],
        ])],
    )],
    ..VAMP
};

/// "Independent: Ganesh gets +1 bleed against a Methuselah who controls a
/// ready Giovanni." The bleed's target as it resolves (rules-qa 50.3); the
/// clan named Giovanni, not Hecata (rules-qa 113.8).
pub static GANESH: VampireDef = VampireDef {
    name: "Ganesh",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Giovanni"],
            not: false,
        }],
    )],
    ..VAMP
};

const FOUNDED: &[R] = &[R::SourceFounderCountersAtLeast(4)];

/// "Independent: If any other Methuselah controls a Gehenna event during
/// your unlock phase, put 1 founder counter on Gwen. While she has 4 or more
/// founder counters, she gets [ANI][AUS][CHI][FOR], +1 bleed and +1
/// capacity." One counter an unlock phase, the condition read as it
/// resolves (rules-qa 6.1), from torpor too (D25).
pub static GWEN_BRAND: VampireDef = VampireDef {
    name: "Gwen Brand",
    printed: &[
        own(Stat::Bleed, 1, FOUNDED),
        own(Stat::Capacity, 1, FOUNDED),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::GehennaOfOthersInPlay(1)],
        effects: &[Effect::HostFounderCounter],
    }],
    superior_while: Some(SuperiorWhile {
        disciplines: &["ani", "aus", "chi", "for"],
        requires: FOUNDED,
    }),
    ..VAMP
};

/// "Camarilla: Camarilla vampires must burn 1 blood to attempt to block
/// Hafsa. Banu Haqim get +1 bleed against you. Blood cursed." Any
/// Methuselah's, the sect and clan read live (D11, D13); never an ally.
pub static HAFSA_THE_WATCHER: VampireDef = VampireDef {
    name: "Hafsa, The Watcher",
    printed: &[
        Printed {
            stat: Stat::BlockToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorSectIn(&[Sect::Camarilla])],
        },
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Banu Haqim"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Independent: While Halim is ready, mummies you control get +1
/// stealth." Mummies by type line (rules-qa 115.1); a standing bonus (3.2).
pub static HALIM_BEY: VampireDef = VampireDef {
    name: "Halim Bey",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[R::ThisVampireReady, R::ActorSubtype(Label::Mummy)],
    }],
    ..VAMP
};

/// "Sabbat: Cards requiring Quietus [qui] cost Izhim 1 fewer blood. Weapons
/// cost him 1 fewer blood or pool. Black Hand. Seraph." The mode played
/// (rules-qa 38.4); Black Hand and Seraph generated (LSJ 20070322).
pub static IZHIM_ABD_AZRAEL: VampireDef = VampireDef {
    name: "Izhim abd Azrael",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("qui")]),
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Weapon))],
        ),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): Jamal gets +1 strength in combat with an
/// ally or a Camarilla vampire. Blood cursed. Red List. +1 bleed." Votes,
/// title, blood curse and Red List generated (LSJ 20010714).
pub static JAMAL: VampireDef = VampireDef {
    name: "Jamal",
    printed: &[
        own(
            Stat::Strength,
            1,
            &[R::AnyOf(&[
                &[R::OpponentAlly],
                &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
            ])],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Jayakumar can steal an equipment as a Ⓓ action that costs 2
/// blood." Another Methuselah's (rules-qa 90.4), one he can hold.
pub static JAYAKUMAR: VampireDef = VampireDef {
    name: "Jayakumar",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(2),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: Cards named Ecstasy, The Jones and XTC-Laced Blood cannot
/// target Johann." A master choosing him targets him (D6); a reaction to
/// his action or a combat card against him aims at him (rules-qa 121.75).
pub static JOHANN_MATHESON: VampireDef = VampireDef {
    name: "Johann Matheson",
    printed: &[own(
        Stat::UntargetableByCard,
        1,
        &[R::AnyOf(&[
            &[R::PlayedCard(CardFilter::Named("Ecstasy"))],
            &[R::PlayedCard(CardFilter::Named("Jones, The"))],
            &[R::PlayedCard(CardFilter::Named("XTC-Laced Blood"))],
        ])],
    )],
    ..VAMP
};

/// "Laibon magaji: Kabede gets +1 intercept during political actions."
pub static KABEDE_MARU: VampireDef = VampireDef {
    name: "Kabede Maru",
    printed: &[own(Stat::Intercept, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Independent: Once each round, Kiradin can burn 1 blood to get 1
/// additional strike (limited)."
pub static KIRADIN: VampireDef = VampireDef {
    name: "Kiradin",
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            },
        ],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): You can burn the Edge and use a discard
/// phase action to discard 1 card at random and draw its replacement from
/// the other library cards in your ash heap." Each discard phase action a
/// use (ANK 20190725), from torpor too (D25); the replacement picked
/// (advanced rules §1.11); votes generated (LSJ 20010714).
pub static LADY_CONSTANCIA: VampireDef = VampireDef {
    name: "Lady Constancia",
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Host,
        &[
            R::HasEdge,
            R::DiscardPhaseActionLeft,
            R::HandNotEmpty,
            R::OwnAshNotEmpty,
        ],
        &[
            Effect::BurnEdge,
            Effect::SpendDiscardPhaseAction,
            Effect::DiscardRandomReplaceFromAsh,
        ],
    )],
    ..VAMP
};

// ---- Round 30: Lords of the Night vampires, continued ----------------------
//
// Lords of the Night. Layla bint-Nadr and Sukainah ("Independent: Blood
// cursed.", a crypt trait, `CryptCard::blood_cursed`), Marla Kenyon, Neel
// Ramanathan, Renenet, Sisocharis and Stephen Milliner ("Independent.")
// print no other text.

/// "Independent: Lizette can prevent 1 damage each combat. During a bleed
/// action, she can burn 1 blood to get +1 bleed." Omaya's prevention, once
/// over the combat (rules-qa 14.2); the bleed during her own bleed, before
/// resolution (ANK 20231124, LSJ 19970718), once (rules-qa 6.6).
pub static LIZETTE: VampireDef = VampireDef {
    name: "Lizette",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerAction,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Independent: If Lorenzo is ready at the end of combat and the opposing
/// minion would not, instead Lorenzo can burn 5 blood to move the opposing
/// minion to your ready region, with 1 life for an ally with no life. Red
/// List." At Amaranth's moment, after the preventions: not after Amaranth
/// resolves (ANK 20210705), the first replacement averting the others (RTR
/// 20010711); taken for good, the combat over (LSJ 20020618). Red List
/// generated.
pub static LORENZO_DETUONO: VampireDef = VampireDef {
    name: "Lorenzo Detuono",
    abilities: &[ability(
        &[Window::CombatGoingToTorpor],
        Actor::Host,
        &[
            R::OpponentGoingDownUnreplaced,
            R::ActorNotGoingDown,
            R::HostBloodAtLeast(5),
        ],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(5),
            Effect::TakeOpponentInsteadOfGoingDown { ally_life: 1 },
        ],
    )],
    ..VAMP
};

/// "Independent. 1 vote (titled): During the polling step of any
/// referendum, Luna can remove X political action cards in any ash heaps
/// from the game to get +X votes." Not the card of the action under way, in
/// limbo (LSJ 20070927), nor Charming Lobby (ANK 20220704); none on a
/// referendum passing automatically (PIB 20150105, LSJ 19980107); locked
/// too, once each referendum (ANK 20220705). The title generated, kept
/// through a sect change (LSJ 20010714).
pub static LUNA_GIOVANNI: VampireDef = VampireDef {
    name: "Luna Giovanni",
    abilities: &[ModeDef {
        terms: Some(Terms::RemoveFromAnyAsh {
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotesX],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Once each combat, Marcia can burn 1
/// blood to strike: dodge." Marie Faucigny's (rules-qa 14.2); the title
/// generated, kept through a sect change (LSJ 20010714).
pub static MARCIA_FELICIA_LICINIA: VampireDef = VampireDef {
    name: "Marcia Felicia Licinia",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Strike(StrikeKind::Dodge)],
    )],
    ..VAMP
};

/// "Independent: While <Francis Milliner> is ready, Margaret gets +1 bleed.
/// Cards requiring Fortitude [for] cost her 1 additional blood." Any
/// Methuselah's Francis (rules-qa 73.7); the cards played using [for]
/// (rules-qa 38.4).
pub static MARGARET_MILLINER: VampireDef = VampireDef {
    name: "Margaret Milliner",
    printed: &[
        own(Stat::Bleed, 1, &[R::ReadyNamed("Francis Milliner")]),
        own(
            Stat::BloodCostMore,
            1,
            &[R::PlayedRequiresDiscipline("for")],
        ),
    ],
    ..VAMP
};

/// Monty Coven at one of Taking the Skin's moments: one title a moment.
const fn monty(
    windows: &'static [Window],
    requires: &'static [R],
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerActionCard),
        ..mode_of(windows, Actor::Host, requires, effects)
    }
}

const MONTY_BURNS: &[Window] = &[Window::ActionAfterResolution, Window::ActionAfterDiablerie];
const MONTY_TITLED: &[R] = &[R::ActorBurnedTitled { min_votes: 0 }];
const MONTY_THREE: &[R] = &[R::ActorBurnedTitled { min_votes: 3 }];
const MONTY_BISHOP: &[Effect] = &[Effect::GainTitle(Title::Bishop)];
const MONTY_PRISCUS: &[Effect] = &[Effect::GainTitle(Title::Priscus)];

/// "Sabbat: After Monty burns a titled vampire, he can become a bishop. If
/// the burned vampire's title was worth 3 or more votes, he can become a
/// priscus instead." As Taking the Skin: Minion's burns: in combat the
/// opponent he burned (LSJ 20090922), by his action, not a referendum's or
/// a side effect's (RTR 19960124), a diablerie before its blood hunt (RTR
/// 19991206); the title read as it burned, its worth `title_votes` (a
/// priscus none: rules-qa 90.8). One title each burn moment.
pub static MONTY_COVEN: VampireDef = VampireDef {
    name: "Monty Coven",
    abilities: &[
        monty(&[Window::CombatEndOfRound], MONTY_TITLED, MONTY_BISHOP),
        monty(&[Window::CombatEndOfRound], MONTY_THREE, MONTY_PRISCUS),
        monty(MONTY_BURNS, MONTY_TITLED, MONTY_BISHOP),
        monty(MONTY_BURNS, MONTY_THREE, MONTY_PRISCUS),
    ],
    ..VAMP
};

/// "Independent: During your minion phase, Nakhthorheb can unlock. Minions
/// with any of your corruption counters cannot block him. +1 strength."
/// Nu's unlock, free (rules-qa 48.7); the bar read at each attempt, a
/// counter after a successful block undoing nothing (LSJ 20071021).
pub static NAKHTHORHEB: VampireDef = VampireDef {
    name: "Nakhthorheb",
    printed: &[
        own(Stat::CannotBeBlockedBy, 1, &[R::OpponentCorruptedBySource]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostLocked],
            &[Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Independent: Any ally or younger vampire who attempts to block Ogwon
/// and fails burns 1 blood or life before action resolution." As Faceless
/// Night's lock (ANK 20171017): once per failed attempt, as the action
/// resolves, a minion failing twice burning twice (rules-qa 121.107,
/// 121.108); a blocked action never does.
pub static OGWON: VampireDef = VampireDef {
    name: "Ogwon",
    printed: &[own(
        Stat::FailedBlockerBurns,
        1,
        &[R::OpponentAllyOrYounger],
    )],
    ..VAMP
};

/// "Independent: As a wraith enters play, Paolo can gain 1 blood. Giovanni
/// get +1 intercept against him." Any Methuselah's wraith, however it
/// enters; Rutor's reading for the intercept.
pub static PAOLO_SARDENZO: VampireDef = VampireDef {
    name: "Paolo Sardenzo",
    printed: &[own(
        Stat::InterceptAgainst,
        1,
        &[R::OpponentClan("Giovanni")],
    )],
    riders: &[Rider {
        hook: Hook::AllyOrRetainerEntersPlay(Label::Wraith),
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayAddHostBlood(1)],
    }],
    ..VAMP
};

/// "Independent: During a bleed action, Legba can burn 1 blood to get +1
/// bleed." Virginie's (ANK 20231124, LSJ 19970718).
pub static PAPA_LEGBA: VampireDef = VampireDef {
    name: "Papa Legba",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Independent: In combat with an ally costing 3 or fewer blood or pool or
/// a vampire with capacity 3 or less, Pentweret can burn 2 blood to strike:
/// steal that minion." Close range, dodged like any strike (rules-digest
/// D23); taken for good, the combat over (LSJ 20020618).
pub static PENTWERET: VampireDef = VampireDef {
    name: "Pentweret",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::OpponentCapacityOrCostAtMost(3), R::HostBloodAtLeast(2)],
        &[
            Effect::HostBurnBlood(2),
            Effect::Strike(StrikeKind::StealOpponent { at_most: 3 }),
        ],
    )],
    ..VAMP
};

/// "Independent: Phaedyme gets +1 stealth when bleeding a Methuselah who
/// controls a ready Camarilla vampire. +1 strength." Read live on the
/// bleed's target.
pub static PHAEDYME: VampireDef = VampireDef {
    name: "Phaedyme",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[
                R::IsBleed,
                R::TargetSeatControlsReadySect {
                    sect: Sect::Camarilla,
                    not: false,
                },
            ],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: As Porphyrion enters play, you can search your library
/// for a card named <Treaty of Laibach>, reveal it, and move it to your
/// hand (shuffle and discard down afterward). +1 stealth." Before any
/// contest (LSJ 20080526); none in the library, the search finds nothing
/// and shuffles (rules-qa 80.9).
pub static PORPHYRION: VampireDef = VampireDef {
    name: "Porphyrion",
    printed: &[own(Stat::Stealth, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SearchLibraryOnEntry {
            filter: CardFilter::Named("Treaty of Laibach"),
            shown: true,
        }],
    }],
    ..VAMP
};

/// "Independent: Cards requiring Quietus [qui] cost Sajid 1 fewer blood. He
/// cannot block older vampires. Blood cursed." Blood cursed generated.
pub static SAJID_AL_MISBAH: VampireDef = VampireDef {
    name: "Sajid al Misbah",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("qui")]),
        own(Stat::CannotBlock, 1, &[R::OpponentOlder]),
    ],
    ..VAMP
};

/// "Independent: As Seterpenre enters play, put up to four master
/// Discipline cards on him from your hand, ash heap and/or library (shuffle
/// afterward). Discipline cards do not affect his capacity." Before any
/// contest (LSJ 20080526); put, not played (rules-digest D2).
pub static SETERPENRE: VampireDef = VampireDef {
    name: "Seterpenre",
    printed: &[own(Stat::DisciplineCardsAddNoCapacity, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DisciplineMastersOnEntry(4)],
    }],
    ..VAMP
};

/// "Independent. 1 vote (titled): While Shemti is ready and unlocked,
/// minions take 1 environmental damage after performing a successful action
/// directed at you (or a card you control)." Environmental (RTR 19970630),
/// ordered by the acting Methuselah among the after-resolution effects (ANK
/// 20180206); the title generated, kept through a sect change (LSJ
/// 20010714).
pub static SHEMTI: VampireDef = VampireDef {
    name: "Shemti",
    printed: &[own(
        Stat::DamagesSuccessfulDirectedActors,
        1,
        &[R::ThisVampireReady, R::HostUnlocked],
    )],
    ..VAMP
};

/// "Independent: After Sundervere is burned, you burn 1 pool. During an
/// action, he can burn 1 blood to get an additional +1 bleed. Red List. +1
/// bleed." Burned ready or in torpor, his controller's pool; the bleed
/// during his own bleed, before resolution (ANK 20231124), once. Red List
/// generated.
pub static SUNDERVERE: VampireDef = VampireDef {
    name: "Sundervere, The Devil Brahmin",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::ControllerBurnsPoolWhenBurned, 1, &[]),
    ],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Independent: Vasiliy can unlock after successfully bleeding your prey.
/// +1 bleed." Once after the bleed (rules-qa 16.1), its target as it
/// resolved (rules-qa 50.3).
pub static VASILIY_VASILEVICH: VampireDef = VampireDef {
    name: "Vasiliy Vasilevich",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedAgainstPrey,
                R::BleedSuccessful,
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        )
    }],
    ..VAMP
};

/// "Independent: Vassily can burn a hunting ground or a card named <Blood
/// Doll> as a Ⓓ action." Any Methuselah's card, the action directed at its
/// controller (rules-qa 17.2, 20.1).
pub static VASSILY_TALTOS: VampireDef = VampireDef {
    name: "Vassily Taltos",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::AnyOf(&[
                &[R::TargetCard(CardFilter::HasLabel(Label::HuntingGround))],
                &[R::TargetCard(CardFilter::Named("Blood Doll"))],
            ])],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

// ---- Round 31: Third Edition vampires, Morrow the Sage onward ---------------

// Patrick, Rodrigo, Smash and Ulrike Rothbart ("Sabbat.") and Xendil Charmer
// ("Sabbat priscus.") print no text.

/// "Sabbat: Once each action, Morrow may burn 2 blood to get +1 stealth."
/// His own action, when needed (rules-qa 3.2).
pub static MORROW_THE_SAGE: VampireDef = VampireDef {
    name: "Morrow the Sage",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(2), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(2), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Sabbat: Mowgli cannot use maneuvers to maneuver to long range and
/// cannot use presses to end combat." Every maneuver source, a card's too.
pub static MOWGLI: VampireDef = VampireDef {
    name: "Mowgli",
    printed: &[
        own(Stat::NoManeuverToLong, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Pittsburgh: Each time Mugur commits diablerie, he
/// gets an additional +1 bleed." For good, any diablerie.
pub static MUGUR_SABAU: VampireDef = VampireDef {
    name: "Mugur Sabau",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::Diableries,
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat: Nickolai may gain 1 level of any Discipline another of your
/// ready vampires has at superior as a +1 stealth action that costs 1
/// blood." The Discipline named as the action is announced, still superior
/// on another ready vampire of his controller's as it resolves, or nothing
/// (rules-digest D1).
pub static NICKOLAI_THE_SURVIVOR: VampireDef = VampireDef {
    name: "Nickolai, The Survivor",
    abilities: &[ModeDef {
        terms: Some(Terms::OtherOwnReadySuperiorDiscipline),
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::GainNamedDiscipline,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Nostoket may inflict 2 damage on a ready minion
/// controlled by your predator or prey as a Ⓓ action." Black Hand generated
/// (LSJ 20070322).
pub static NOSTOKET: VampireDef = VampireDef {
    name: "Nostoket",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::ControlledByPredatorOrPrey, R::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageTarget(2),
        ],
    )],
    ..VAMP
};

/// "Sabbat cardinal: If the card named Purchase Pact is in play during your
/// unlock phase, Radu can gain 1 blood." Any Methuselah's, uncontested;
/// from torpor too.
pub static RADU_BISTRI: VampireDef = VampireDef {
    name: "Radu Bistri",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::NamedInPlay("Purchase Pact")],
        &[Effect::AddHostBlood(1)],
    )],
    ..VAMP
};

/// "Sabbat: Rain gets +1 stealth on actions directed at a Methuselah who
/// controls no ready titled vampires." Read live on any of the action's
/// targets (PIB 20150526).
pub static RAIN: VampireDef = VampireDef {
    name: "Rain",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::TargetSeatControlsNoReadyTitled(&[TitleClass::Any])],
    )],
    ..VAMP
};

/// "Sabbat: If Raphael's blood total is odd, he does not unlock as normal.
/// You may use a master phase action to add a blood to him from your pool or
/// to burn a blood from him. +1 bleed." Parity read as the unlock phase
/// unlocks (LSJ 20060911); from torpor too; the burn at 0 blood a legal
/// no-op (rules-qa 63.16, 17.4).
pub static RAPHAEL_CATARARI: VampireDef = VampireDef {
    name: "Raphael Catarari",
    printed: &[
        own(Stat::DoesNotUnlock, 1, &[R::SourceBloodOdd]),
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::PoolToHostBlood(1)],
        ),
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::HostBurnBlood(1)],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Redbone may enter combat with a younger Camarilla vampire as a
/// Ⓓ action."
pub static REDBONE_MCCRAY: VampireDef = VampireDef {
    name: "Redbone McCray",
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::ActorReady,
        R::Younger,
        R::TargetSect(Sect::Camarilla),
    ])],
    ..VAMP
};

/// "Sabbat. Black Hand: If Rico is ready during your master phase, move a
/// Bomb from your hand or ash heap to him (no cost) or he takes 1 damage.
/// During your unlock phase, if Rico is ready and has a Bomb, burn the Bomb
/// and another ready minion you control takes 2 damage." Each a due of its
/// phase (rules-qa 33.1); the damage environmental (RTR 19970630).
pub static RICO_LOCO: VampireDef = VampireDef {
    name: "Rico Loco",
    riders: &[
        Rider {
            hook: Hook::MasterPhaseStart,
            scope: RiderScope::Controller,
            requires: &[R::HostReady],
            effects: &[Effect::NamedOntoHostElseDamage {
                name: "Bomb",
                damage: 1,
            }],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[R::HostReady, R::HostHolds(super::Holding::Named("Bomb"))],
            effects: &[
                Effect::BurnOneHeld(super::Holding::Named("Bomb")),
                Effect::OtherReadyMinionDamaged(2),
            ],
        },
    ],
    ..VAMP
};

/// "Sabbat bishop: Ryszard cannot block titled vampires."
pub static RYSZARD: VampireDef = VampireDef {
    name: "Ryszard",
    printed: &[own(Stat::CannotBlock, 1, &[R::OpponentTitled])],
    ..VAMP
};

/// "Sabbat: If Schuyler is blocked, your prey can move a library card from
/// their ash heap to the top of their library before block resolution."
pub static SCHUYLER: VampireDef = VampireDef {
    name: "Schuyler",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PreyAshToLibraryTop],
    }],
    ..VAMP
};

/// "Sabbat: Each Methuselah gets +X hand size, where X is the number of
/// ready vampires with capacity above 7 he or she controls." From torpor
/// too.
pub static SERVIUS_MARIUS_PUSTULA: VampireDef = VampireDef {
    name: "Servius Marius Pustula",
    printed: &[Printed {
        stat: Stat::EachMethuselahHandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::TargetReadyVampiresCapacityAbove(7),
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat regent: Vampires with capacity 3 or less cannot block Sha-Ennu.
/// +2 bleed."
pub static SHA_ENNU: VampireDef = VampireDef {
    name: "Sha-Ennu",
    printed: &[
        own(Stat::SmallVampiresCannotBlock, 3, &[]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat: If Tears is blocked when attempting a bleed or political action,
/// he burns 1 blood (before combat begins, if any)."
pub static TEARS_THE_DARK_PIERROT: VampireDef = VampireDef {
    name: "Tears, The Dark Pierrot",
    riders: &[
        Rider {
            hook: Hook::HostBlocked,
            scope: RiderScope::Every,
            requires: &[R::IsBleed],
            effects: &[Effect::HostBurnBlood(1)],
        },
        Rider {
            hook: Hook::HostBlocked,
            scope: RiderScope::Every,
            requires: &[R::IsPolitical],
            effects: &[Effect::HostBurnBlood(1)],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Detroit: During a referendum called by Terrifisto,
/// he can burn 1 blood once results are tallied to inflict 2 damage on a
/// ready vampire who cast votes or ballots against the referendum." Before
/// the referendum's effects (rules-qa 51.1's moment).
pub static TERRIFISTO: VampireDef = VampireDef {
    name: "Terrifisto",
    printed: &[own(Stat::DamagesAgainstVoterForBlood, 2, &[])],
    ..VAMP
};

/// "Sabbat bishop: While you have the Edge, Urraca gets +1 bleed."
pub static URRACA: VampireDef = VampireDef {
    name: "Urraca",
    printed: &[own(Stat::Bleed, 1, &[R::HasEdge])],
    ..VAMP
};

/// "Sabbat: Uta can enter combat with a minion controlled by another
/// Methuselah as a Ⓓ action. Cards that require Blood Sorcery [tha] cost her
/// 1 less blood." The cards played using [tha] (rules-digest D29).
pub static UTA_KOVACS: VampireDef = VampireDef {
    name: "Uta Kovacs",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("tha")],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Sabbat cardinal: Non-infernal, non-demon minions opposing Ysador in
/// combat cannot use maneuvers to maneuver to close range." Every maneuver
/// source, a card's too.
pub static YSADOR_THE_FOUL: VampireDef = VampireDef {
    name: "Ysador the Foul",
    printed: &[own(
        Stat::OpponentsNoManeuverToClose,
        1,
        &[R::OpponentNotInfernal, R::OpponentNotSubtype(Label::Demon)],
    )],
    ..VAMP
};

// Axel Von Anders, Beauregard Krueller, Bill Butler, Charlie Tyne, Droescher
// One-Eye, Esoara and Frère Marc ("Sabbat."), Gabriel de Cambrai ("Sabbat.
// Black Hand.") and Guedado ("Laibon.") print no text.

/// "Sabbat Archbishop of Washington, D.C.: After a referendum called by
/// Armin passes, you can gain 1 pool." After all its effects, an oust and
/// its pool included (LSJ 20090115-2).
pub static ARMIN_BRENNER: VampireDef = VampireDef {
    name: "Armin Brenner",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActorActing, R::IsPolitical, R::ReferendumPassed],
        Limit::PerAction,
        &[Effect::GainPool(1)],
    )],
    ..VAMP
};

/// "Sabbat: During the polling step of any referendum, Bela can burn X
/// blood to get +X votes." X chosen with the use, 0 up to his blood (Awe's
/// X, LSJ 20030502); once each referendum, while locked too (ANK 20220705);
/// none on a referendum passing automatically (PIB 20150105, LSJ 19980107).
pub static BELA_KARDOZA: VampireDef = VampireDef {
    name: "Bela Kardoza",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::ActorBurnsBloodX, Effect::AddVotesX],
        )
    }],
    ..VAMP
};

/// "Sabbat: Caroline cannot block non-Camarilla vampires." Any vampire of
/// another sect, read live; an ally she may block (every sectless crypt
/// card is an imbued).
pub static CAROLINE_BISHOPS: VampireDef = VampireDef {
    name: "Caroline Bishops",
    printed: &[own(
        Stat::CannotBlock,
        1,
        &[
            R::OpponentVampire,
            R::OpponentSectIn(&[Sect::Anarch, Sect::Independent, Sect::Sabbat, Sect::Laibon]),
        ],
    )],
    ..VAMP
};

/// "Sabbat: While Conrad is acting, reaction cards cost younger vampires 1
/// additional blood." Nergal's surcharge on any Methuselah's younger
/// vampires, never an ally; a card of two types costs more only played as
/// a reaction (PIB 20150924-2).
pub static CONRAD_ADOULA: VampireDef = VampireDef {
    name: "Conrad Adoula",
    printed: &[Printed {
        stat: Stat::BloodCostMore,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::PlayedAsReaction,
            R::SourceActing,
            R::ActorYoungerThanSource,
        ],
    }],
    ..VAMP
};

/// "Sabbat: After you replace a combat card Vladimir played, you can draw 1
/// additional card (discard down afterward). He gets +1 strength in combat
/// with a werewolf. Flight [FLIGHT]." A card of two types by the mode
/// played (PIB 20150924-2); a werewolf: an ally of the subtype; Flight
/// generated (rules-qa 84.37).
pub static COUNT_VLADIMIR_RUSTOVITCH: VampireDef = VampireDef {
    name: "Count Vladimir Rustovitch",
    printed: &[
        own(Stat::ExtraDrawOnReplace, 1, &[R::PlayedAsCombat]),
        own(Stat::Strength, 1, &[R::OpponentSubtype(Label::Werewolf)]),
    ],
    ..VAMP
};

/// "Sabbat: Darvag can burn a location as a Ⓓ action. Black Hand." Diego
/// Giovanni's burn without its cost: directed at its controller, undirected
/// at his own (rules-qa 20.1); Black Hand generated (LSJ 20070322).
pub static DARVAG: VampireDef = VampireDef {
    name: "Darvag, The Butcher of Rus",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Location)],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sabbat: During an action, each Sabbat vampire attempting to block
/// DeSalle can burn 1 blood to get +1 intercept. +1 stealth." Any
/// Methuselah's Sabbat vampire, its sect read live, once each action
/// (rules-qa 79.2), while its attempt needs intercept (rules-qa 3.2).
pub static DESALLE: VampireDef = VampireDef {
    name: "DeSalle",
    printed: &[
        own(Stat::Stealth, 1, &[]),
        own(
            Stat::AttemptingBurnsForIntercept,
            1,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Sabbat])],
        ),
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Dominique gets +1 strength in combat with Nosferatu
/// or Nosferatu antitribu." The opposing minion's clan, read live; Black
/// Hand generated.
pub static DOMINIQUE_SANTO_PAULO: VampireDef = VampireDef {
    name: "Dominique Santo Paulo",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Nosferatu")]),
        own(Stat::Strength, 1, &[R::OpponentClan("Nosferatu antitribu")]),
    ],
    ..VAMP
};

const JULIUS_STEALTH: ModeDef = ability(
    &[Window::ActionDuring],
    Actor::Host,
    &[
        R::ActorActing,
        R::ActionDirected,
        R::HostBloodAtLeast(1),
        R::StealthNeeded,
    ],
    Limit::PerAction,
    &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
);

/// "Sabbat: During a directed action, Julius can burn 1 blood to get +1
/// stealth. [MERGED] Archbishop of Atlanta: Julius gets +1 strength in
/// combat with a Camarilla vampire." (Advanced.) His own directed action,
/// when needed (rules-qa 3.2). Unmerged, the [MERGED] text does nothing
/// (`DR_JULIUS_SUTPHEN_MERGED`).
pub static DR_JULIUS_SUTPHEN_ADV: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    adv: true,
    abilities: &[JULIUS_STEALTH],
    ..VAMP
};

/// Merged Julius (rulebook "Advanced"): the base card's toll on younger
/// blockers, the advanced card's stealth, its [MERGED] strength and title
/// (Archbishop of Atlanta, `CryptCard::merged_title`).
pub static DR_JULIUS_SUTPHEN_MERGED: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    adv: true,
    printed: &[
        JULIUS_TOLL,
        own(
            Stat::Strength,
            1,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
        ),
    ],
    abilities: &[JULIUS_STEALTH],
    ..VAMP
};

/// "Sabbat: Drusilla can take control of a ready Ventrue until the end of
/// the turn as a Ⓓ action that costs 2 blood." The Ailing Spirit's control
/// (rules-qa 113.45): another Methuselah's ready Ventrue, removed from the
/// game if its holder is ousted (LSJ 20081105).
pub static DRUSILLA_EUPHEMIA: VampireDef = VampireDef {
    name: "Drusilla Euphemia",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::NotControlled,
                    R::TargetVampire,
                    R::TargetClan("Ventrue"),
                    R::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::TakeControlOfTargetUntilEndOfTurn,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: If Eric is in torpor during any other Methuselah's
/// discard phase, you may burn the Edge to move him to your ready region."
/// Venere Carboni's move, no rescue.
pub static ERIC_KRESSIDA: VampireDef = VampireDef {
    name: "Eric Kressida",
    abilities: &[mode_of(
        &[Window::OthersDiscardPhase],
        Actor::Host,
        &[R::HostInTorpor, R::HasEdge],
        &[Effect::BurnEdge, Effect::HostLeavesTorpor],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Miami: While your prey controls no ready Camarilla
/// vampires, Fabrizia gets -2 votes." Her title's votes netted to none (PIB
/// 20150713), never below 0 (ANK 20251125).
pub static FABRIZIA_CONTRERAZ: VampireDef = VampireDef {
    name: "Fabrizia Contreraz",
    printed: &[own(
        Stat::Votes,
        -2,
        &[R::PreyControlsNoReadySect(Sect::Camarilla)],
    )],
    ..VAMP
};

/// "Sabbat: During a bleed action, Father Juan Carlos can burn 1 blood to
/// get -1 bleed and +1 stealth." His own bleed, while stealth is needed
/// (rules-qa 3.2); the -1 bleed as a reduction: the same total, the bleed
/// floored at 0 before it.
pub static FATHER_JUAN_CARLOS: VampireDef = VampireDef {
    name: "Father Juan Carlos",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsBleed,
            R::HostBloodAtLeast(1),
            R::StealthNeeded,
        ],
        Limit::PerAction,
        &[
            Effect::HostBurnBlood(1),
            Effect::ReduceBleed(1),
            Effect::AddStealth(1),
        ],
    )],
    ..VAMP
};

/// "Sabbat priscus: During the polling step of a political action, if
/// Gravitnir is ready, he can burn 1 blood to force the acting vampire to
/// abstain." Locked too, once each referendum (ANK 20220705); the votes and
/// ballots cast canceled (LSJ 20100311); none on an automatic pass (PIB
/// 20150105, LSJ 19980107).
pub static GRAVITNIR: VampireDef = VampireDef {
    name: "Gravitnir",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostReady, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::ActingAbstains],
    )],
    ..VAMP
};

/// "Sabbat: Giovanni get +1 bleed against you. +1 stealth." Any
/// Methuselah's Giovanni (not Hecata: rules-qa 121.54) bleeding his
/// controller as the bleed resolves (Bethany Ray's shape).
pub static HAROLD_ZETTLER: VampireDef = VampireDef {
    name: "Harold Zettler, Pentex Director",
    printed: &[
        own(Stat::Stealth, 1, &[]),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Giovanni"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Sabbat priscus: Damage from Hektor's hand strikes is aggravated. Baali
/// get +1 bleed against you." Bethany Ray's shape for the Baali.
pub static HEKTOR: VampireDef = VampireDef {
    name: "Hektor",
    printed: &[
        own(Stat::AggravatedHandStrikes, 1, &[]),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Baali"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

// ---- Round 31: Third Edition vampires, Hukros onward ------------------------
//
// Little Willie, Louis de Maisonneuve, Lucy Markowitz, Lula Burch
// ("Sabbat.") and Melinda Galbraith ("Sabbat cardinal.", the base card)
// print no other text.

/// "Sabbat: During your unlock phase, you may move a card from your hand to
/// Hukros face down. You may look at the card at any time. Hukros may play
/// that card as if from your hand." One each unlock phase, as many as he
/// likes in all (LSJ 20070320-2); only by Hukros, never discarded, burned
/// with him; not replaced when played, not counted in the hand size (LSJ
/// 2006-10-10, 2006-10-04).
pub static HUKROS: VampireDef = VampireDef {
    name: "Hukros",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::StorePickedOnHost],
        )
    }],
    ..VAMP
};

/// "Sabbat: If you also control Greensleeves and he is ready, Humo may burn
/// a blood to give Greensleeves +1 stealth once each action." On his
/// action ("he" is Greensleeves, acting so ready), when needed.
pub static HUMO: VampireDef = VampireDef {
    name: "Humo",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::OwnActing,
                R::ActingNamed("Greensleeves"),
                R::HostBloodAtLeast(1),
                R::StealthNeeded,
            ],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: When Icarus bleeds a Methuselah successfully, you may look at
/// that Methuselah's hand." The Methuselah bled, for 1 or more (rules-qa
/// 24.4); the look free, taken.
pub static ICARUS_THE_MANCHURIAN: VampireDef = VampireDef {
    name: "Icarus, The Manchurian",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PeekBledHandIfBearer],
    }],
    ..VAMP
};

/// "Sabbat: You may burn the Edge during your discard phase to unlock
/// Isouda." Offered while she is locked (rules-qa 48.7).
pub static ISOUDA_DE_BLAISE: VampireDef = VampireDef {
    name: "Isouda de Blaise",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge, R::HostLocked],
        &[Effect::BurnEdge, Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: Jacques can enter combat with an ally or younger vampire as a
/// Ⓓ action. +1 strength."
pub static JACQUES_MOLAY: VampireDef = VampireDef {
    name: "Jacques Molay",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AllyOrYounger,
    ])],
    ..VAMP
};

/// "Sabbat: After Andy goes to torpor, discard 2 cards at random (draw up
/// afterward)." As many as his controller has (ANK 20211010).
pub static JAGGEDY_ANDY: VampireDef = VampireDef {
    name: "Jaggedy Andy",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(2)],
    }],
    ..VAMP
};

/// "Sabbat: Non-combat cards cost Jane +1 blood." Of several types, the
/// type it is played as (PIB 20150924-2).
pub static JANE_SIMS: VampireDef = VampireDef {
    name: "Jane Sims",
    printed: &[own(Stat::BloodCostMore, 1, &[R::PlayedNotAsCombat])],
    ..VAMP
};

/// "Sabbat bishop: Joseph gets an additional +1 stealth on political
/// actions."
pub static JOSEPH_CAMBRIDGE: VampireDef = VampireDef {
    name: "Joseph Cambridge",
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

static KAI_SIMMONS_STEAL: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::StealSourceVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Sabbat: Titled Sabbat vampires controlled by other Methuselahs can call
/// a referendum to steal Kai as a +1 stealth political action." To the
/// caller's Methuselah; an action requiring a titled Sabbat vampire (LSJ
/// 20080604).
pub static KAI_SIMMONS: VampireDef = VampireDef {
    name: "Kai Simmons",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclarePolitical],
        actor: Actor::OtherMethuselahsMinion,
        requires: &[
            R::ActorVampire,
            R::ActorSectIn(&[Sect::Sabbat]),
            R::ActorTitleIn(&[TitleClass::Any]),
        ],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&KAI_SIMMONS_STEAL),
        ],
    }],
    ..VAMP
};

/// "Sabbat: Once each round, Konrad may treat 1 aggravated damage as
/// normal. He gets an optional press each combat." In his combat, his
/// prevention step, one point; outside it, once per damaging effect
/// (`Engine::damage_out_of_combat`; owner, rules-qa 122.96).
pub static KONRAD_FLEISCHER: VampireDef = VampireDef {
    name: "Konrad Fleischer",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::AggravatedDamagePending],
        Limit::PerRound,
        &[Effect::AggravatedToNormal(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Zara gets 1 optional press each combat. She can enter
/// combat with a Baali as a Ⓓ action."
pub static LADY_ZARA_SLATIKOV: VampireDef = VampireDef {
    name: "Lady Zara Slatikov",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::TargetClan("Baali"),
    ])],
    ..VAMP
};

/// "Sabbat bishop: When Laszlo calls a referendum, he may choose a younger
/// vampire. That vampire cannot cast votes or ballots in that referendum.
/// +1 bleed." Chosen before any vote, any Methuselah's.
pub static LASZLO_MIRAC: VampireDef = VampireDef {
    name: "Laszlo Mirac",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::Younger, R::NotAbstaining],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::ActorCalledReferendum, R::NoVotesCast],
            &[Effect::Abstain {
                lock: false,
                burn: 0,
            }],
        )
    }],
    ..VAMP
};

/// "Sabbat: An older vampire opposing Leo gets an optional maneuver on the
/// first round of combat." Granted as each combat starts, offered while
/// the opponent is still older (read live, rules-qa 111.46).
pub static LEO_WASHINGTON: VampireDef = VampireDef {
    name: "Leo Washington",
    printed: &[Printed {
        stat: Stat::FirstRoundManeuver,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat cardinal: Once each round, Lernean may burn 1 blood to get an
/// additional strike (limited)."
pub static LERNEAN: VampireDef = VampireDef {
    name: "Lernean",
    abilities: KIRADIN.abilities,
    ..VAMP
};

/// "Sabbat: Frenzy cards played on Aaron cost +1 blood or pool. Black
/// Hand." The frenzy card's player chooses (LSJ 20060831); Black Hand a
/// crypt trait.
pub static LORD_AARON_WESLEY_WILKSHIRE: VampireDef = VampireDef {
    name: "Lord Aaron Wesley Wilkshire",
    printed: &[own(Stat::FrenzyPlayedOnToll, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Brussels: Once each turn, when Lucubratio blocks,
/// he may discard a card that requires Auspex [aus] from your hand instead
/// of locking for the block." Once in each Methuselah's turn (ANK
/// 20180719-4), asked as the block succeeds.
pub static LUCUBRATIO: VampireDef = VampireDef {
    name: "Lucubratio",
    printed: &[own(
        Stat::MayDiscardInsteadOfBlockLock,
        1,
        &[R::HandHas(CardFilter::Discipline("aus"), 1)],
    )],
    ..VAMP
};

/// "Sabbat: If Luke bleeds successfully, he unlocks at the end of the
/// action." For 1 or more (rules-qa 24.4), if still ready then.
pub static LUKE_FELLOWS: VampireDef = VampireDef {
    name: "Luke Fellows",
    printed: &[own(Stat::UnlockAfterSuccessfulBleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: Any Tzimisce can enter combat with Margarite as a Ⓓ action."
/// Another Methuselah's Tzimisce; an action requiring a Tzimisce (LSJ
/// 20080604); Margarite ready (rules-qa 17.3).
pub static MARGARITE: VampireDef = VampireDef {
    name: "Margarite",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Tzimisce")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Older vampires with Presence [pre] can steal Mary as a Ⓓ
/// action." Another Methuselah's vampire, older read live.
pub static MARY_JOHNSON: VampireDef = VampireDef {
    name: "Mary Johnson",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::Younger],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorHasDiscipline("pre")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetVampire,
            ],
        )
    }],
    ..VAMP
};

/// "Advanced, Sabbat bishop: During your unlock phase, Melinda can lock a
/// Sabbat vampire with capacity 6 or less. [MERGED] Sabbat regent: +2
/// bleed." In torpor too (LSJ 20011022); once each unlock phase; any
/// Methuselah's. Merged: `MELINDA_GALBRAITH_MERGED`.
pub static MELINDA_GALBRAITH_ADV: VampireDef = VampireDef {
    name: "Melinda Galbraith",
    adv: true,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetSect(Sect::Sabbat),
                R::TargetCapacityAtMost(6),
            ],
        ),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// Melinda Galbraith merged: the advanced card's lock and the [MERGED]
/// bleed (the base card prints no text); regent generated.
pub static MELINDA_GALBRAITH_MERGED: VampireDef = VampireDef {
    name: "Melinda Galbraith",
    adv: true,
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: MELINDA_GALBRAITH_ADV.abilities,
    ..VAMP
};

// ---- Round 32: Legacies of Blood vampires, Iniko to Olugbenga ---------------
//
// Ismitta, Kamaria, Kamau Jafari, Kenyatta, Lumumba, Meno Ngari and Misrak
// print no text ("Laibon.").

/// "Laibon: +1 stealth."
pub static INIKO: VampireDef = VampireDef {
    name: "Iniko, The Black Lion",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: Jack can burn 1 blood to get 1 additional strike
/// (limited), only usable to strike with the a weapon he used this round.
/// He gets first strike in combat with a werewolf." A weapon he used this
/// round, still on him: struck with, dodged or not, or used otherwise
/// (Bundi's prevention; owner, rules-qa 124.122); the strike declinable;
/// once a round by the "(limited)" (rules-qa 121.82). Merged:
/// `JACK_DAWSON_MERGED`.
pub static JACK_DAWSON_ADV: VampireDef = VampireDef {
    name: "Jack Dawson",
    adv: true,
    printed: &[own(
        Stat::FirstStrike,
        1,
        &[R::OpponentSubtype(Label::Werewolf)],
    )],
    abilities: &[mode_of(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::UsedWeaponThisRound],
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikeWithUsedWeapon,
        ],
    )],
    ..VAMP
};

/// "Laibon: Jibade gets +1 stealth when recruiting, employing, or taking an
/// action to put a vampire in play. Allies and retainers cost him 1 less
/// blood or pool." A card's recruit too: The Summoning [PRE] (LSJ
/// 20091207); the actions the Sterile trait bars (João Bilé's).
pub static JIBADE_EL_BAHRAWI: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]),
        own(Stat::Stealth, 1, &[R::ActionPutsVampireInPlay]),
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::AllyOrRetainer)],
        ),
    ],
    ..VAMP
};

/// Merged Jibade (rulebook "Advanced"): the base card's stealth and
/// discount, the advanced card's Aye shield; Laibon either way.
pub static JIBADE_EL_BAHRAWI_MERGED: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    adv: true,
    printed: JIBADE_EL_BAHRAWI.printed,
    abilities: JIBADE_EL_BAHRAWI_ADV.abilities,
    ..VAMP
};

/// "Laibon: Jubal gets +1 intercept when attempting to block a Ministry."
/// The acting vampire's clan, read live.
pub static JUBAL: VampireDef = VampireDef {
    name: "Jubal",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Ministry")])],
    ..VAMP
};

/// "Laibon: Younger vampires must burn 1 blood to attempt to block Kamiri.
/// If an ally blocks Kamiri and combat occurs, burn the ally at the end of
/// the action." Mithras's toll (rules-qa 41.3, 42.4); the ally burned by
/// the rule, not by Kamiri (ANK 20181022).
pub static KAMIRI_WA_ITHERERO: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    printed: &[JULIUS_TOLL, own(Stat::AllyBlockerBurnsAtActionEnd, 1, &[])],
    ..VAMP
};

/// Merged Kamiri (rulebook "Advanced"): the base card's toll and ally
/// burn, the advanced card's damage action and its [MERGED] stealth: any
/// Methuselah's acting Laibon, himself too, when stealth is needed
/// (rules-qa 3.2), in torpor too.
pub static KAMIRI_WA_ITHERERO_MERGED: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    adv: true,
    printed: KAMIRI_WA_ITHERERO.printed,
    abilities: &[
        KAMIRI_WA_ITHERERO_ADV.abilities[0],
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring, Window::ReactionDuringAction],
                Actor::Host,
                &[
                    R::HostBloodAtLeast(1),
                    R::ActingSectIn(&[Sect::Laibon]),
                    R::StealthNeeded,
                ],
                &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
            )
        },
    ],
    ..VAMP
};

/// "Laibon: Once each combat, The Kikiyaon may burn a blood to get a
/// maneuver. Flight [FLIGHT]." Tharmas's; Flight generated (rules-qa
/// 84.37).
pub static THE_KIKIYAON: VampireDef = VampireDef {
    name: "Kikiyaon, The",
    abilities: THARMAS.abilities,
    ..VAMP
};

/// "Advanced, Sabbat: -1 strength. Sterile. [MERGED] Maria doesn't suffer
/// -1 strength from her special text, and she has superior Spiritus
/// [SPI]." Sterile generated; unmerged, the [MERGED] text does nothing
/// (rules-qa 111.19); merged: `MARIA_STONE_MERGED`.
pub static MARIA_STONE_ADV: VampireDef = VampireDef {
    name: "Maria Stone",
    adv: true,
    printed: &[own(Stat::Strength, -1, &[])],
    ..VAMP
};

/// "Laibon: If Maskini attempts an unsuccessful action, or attempts to
/// block but is not successful, he burns 1 blood at the end of that
/// action." Once an action, however many attempts failed.
pub static MASKINI: VampireDef = VampireDef {
    name: "Maskini",
    printed: &[own(Stat::BurnsAfterUnsuccessfulAttempt, 1, &[])],
    ..VAMP
};

/// "Laibon: Matata gets an optional press each combat. +1 strength."
pub static MATATA: VampireDef = VampireDef {
    name: "Matata",
    printed: &[own(Stat::CombatPress, 1, &[]), own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: After Mr. Noir is burned in combat, you gain 2 pool.
/// Scarce." Burned while in combat, whatever burns him (Hector Trelane's
/// reading); scarcity generated (LSJ 20011015).
pub static MR_NOIR: VampireDef = VampireDef {
    name: "Mr. Noir",
    printed: &[own(Stat::ControllerGainsPoolIfBurnedInCombat, 2, &[])],
    ..VAMP
};

/// "Sabbat: During your unlock phase, a Gangrel antitribu you control may
/// burn 1 blood to become a sterile Ahrimane and gain 1 level of Spiritus
/// [spi]. +1 strength. Sterile." As Tabitha Fisk's: once each unlock
/// phase, in torpor too; the change for good (Barbaro Lucchese's clan).
pub static MURICIA: VampireDef = VampireDef {
    name: "Muricia",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetVampire,
                R::TargetClan("Gangrel antitribu"),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[
                Effect::TargetBurnsBlood(1),
                Effect::TargetBecomesClan("Ahrimane"),
                Effect::TargetBecomesSterile,
                Effect::TargetGainsLevel("spi"),
            ],
        )
    }],
    ..VAMP
};

/// "Laibon: Nangila may enter combat with a minion controlled by another
/// Methuselah as a Ⓓ action. While Nangila is ready, your hand size is one
/// card larger."
pub static NANGILA_WERE: VampireDef = VampireDef {
    name: "Nangila Were",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Laibon magaji: Lasombra cannot cast votes or ballots in referendums
/// called by Nkule. While he is ready, if you burn the Edge for a vote, you
/// gain an additional 2 votes." Legba's bar, any Methuselah's Lasombra
/// (the text names none); Fiorenza Savona's Edge bonus.
pub static NKULE_GALADIMA: VampireDef = VampireDef {
    name: "Nkule Galadima",
    printed: &[
        Printed {
            stat: Stat::CastsNoVotesInCallersReferendum,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorClan("Lasombra")],
        },
        own(Stat::EdgeVoteBonus, 2, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "Laibon magaji: If you are contesting a vampire, you can use the blood
/// on that vampire or on Olugbenga as pool to pay for that contest. He gets
/// +1 intercept during bleed actions." A vampire's contest each unlock
/// phase, unit by unit, from either, he ready or torpid (no "if ready");
/// contested, his text is suspended.
pub static OLUGBENGA: VampireDef = VampireDef {
    name: "Olugbenga",
    printed: &[
        own(Stat::ContestPaidWithBlood, 1, &[]),
        own(Stat::Intercept, 1, &[R::IsBleed]),
    ],
    ..VAMP
};

// ---- Round 32: Legacies of Blood vampires, Otieno onward --------------------

// Panya, The Wicked, Sanjo and Urenna Bunu ("Laibon."), Sobayifa, Tsunda and
// Ubende ("Laibon magaji.") print no text.

/// "Laibon: Otieno gets +1 bleed against a Methuselah who controls a ready
/// Guruhi." The bleed's target as it resolves, read live.
pub static OTIENO: VampireDef = VampireDef {
    name: "Otieno",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Guruhi"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat: Any vampire you control may play cards that require Necromancy
/// [nec] at the basic level, with the cost increased by 1 blood." A grant
/// of play, not the Discipline (Amulet's LSJ 19980303), to his controller's
/// vampires, never an ally (D16); torpid too (D25); the +1 part of the cost,
/// paid with it (`PlayCtx::grant_surcharge`); beside another grant its
/// player picks (rules-qa 122.85).
pub static PHAGIAN: VampireDef = VampireDef {
    name: "Phagian",
    lends_basic: Some(LendsBasic {
        discipline: "nec",
        surcharge: 1,
    }),
    ..VAMP
};

/// "Independent: Once each action, Prejudice may remove an ally or retainer
/// in your prey's ash heap from the game to get +2 bleed for the current
/// action. Scarce." His own bleed, before resolution (ANK 20180514, ANK
/// 20231124, LSJ 19970718); the card removed as used, a cost (D20); scarce
/// generated (LSJ 20011015).
pub static PREJUDICE: VampireDef = VampireDef {
    name: "Prejudice",
    abilities: &[ModeDef {
        terms: Some(Terms::RemoveFromPreyAsh {
            of: CardFilter::AllyOrRetainer,
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[bleed(2, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Combat cards that do not require Fortitude [for] cost
/// Rosemarie +1 blood." The mode played (rules-qa 38.4), a card of two
/// types by the type played (PIB 20150924-2).
pub static ROSEMARIE: VampireDef = VampireDef {
    name: "Rosemarie",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedAsCombat, R::PlayedRequiresNone(&["for"])],
    )],
    ..VAMP
};

/// "Independent: If Sayshila is ready during the polling step of any
/// referendum, she can lock to give another titled vampire you control +2
/// votes. Minions in combat with her cannot press to continue combat." Once
/// each referendum, none passing automatically (PIB 20150105, LSJ
/// 19980107); the votes the target's, as Emissary's; the press bar on the
/// presses her opponent uses: a press a card provides (Frenzy, Trap) still
/// continues combat (LSJ 20040521, Mukhtar Bey's).
pub static SAYSHILA: VampireDef = VampireDef {
    name: "Sayshila",
    printed: &[Printed {
        stat: Stat::NoPressToContinue,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::TargetVampire,
                R::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostReady, R::HostUnlocked],
            &[Effect::LockHost, Effect::TargetGainsVotes(2)],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Whenever a Methuselah loses the Edge when it is not
/// your turn, Sennadurek unlocks, and you may look at that Methuselah's
/// hand. Scarce." Every loss (`Engine::lose_edge`), his own controller's
/// too, an oust's included; in torpor too (D25); the look unasked (a look is
/// never worse, Troglodytia's). Black Hand and scarce generated (LSJ
/// 20070322, LSJ 20011015).
pub static SENNADUREK: VampireDef = VampireDef {
    name: "Sennadurek",
    riders: &[Rider {
        hook: Hook::MethuselahLosesEdge,
        scope: RiderScope::Others,
        requires: &[],
        effects: &[Effect::UnlockHost, Effect::PeekEdgeLoserHand],
    }],
    ..VAMP
};

/// "Laibon: Shasa gets +1 bleed when bleeding with an action card that
/// requires Presence [pre]." The mode played (rules-qa 38.4); a granted
/// action is no action card.
pub static SHASA_ABU_BADR: VampireDef = VampireDef {
    name: "Shasa Abu Badr",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::ActionCardRequiresDiscipline("pre")],
    )],
    ..VAMP
};

/// "Laibon magaji: During your master phase, Uchenna may burn a blood to
/// burn a card from your hand. Draw up to your hand size afterward." Once in
/// it (rules-qa 6.6), in torpor too (D25); the card to the ash heap and
/// replaced, as Edward Vignes' (rules-qa 8.3). The title generated.
pub static UCHENNA: VampireDef = VampireDef {
    name: "Uchenna",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1)],
        )
    }],
    ..VAMP
};

const UGADJA_FILTER: &[R] = &[R::Younger, R::TargetSect(Sect::Laibon)];

/// "Laibon magaji: Ugadja may move up to 2 blood from himself to a younger
/// Laibon in your uncontrolled region as a +1 stealth action." The amount
/// named as the action is declared, what he has of it moved as it resolves
/// (D1, rules-qa 111.51): one action a count, as Zayyat's, 0 included (D14,
/// rules-qa 68.5). The title generated.
pub static UGADJA: VampireDef = VampireDef {
    name: "Ugadja",
    abilities: &[
        uncontrolled_move(
            UGADJA_FILTER,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            UGADJA_FILTER,
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            UGADJA_FILTER,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Laibon: If another Laibon you control is blocked while equipping,
/// recruiting, or employing, you can lock Wamukota before block resolution
/// to lock the blocking minion and have that Laibon continue the action as
/// if unblocked. +1 bleed." From torpor too (LSJ 20011022); modifiers,
/// reactions and declines standing (RTR 19941109, ANK 20190116); not for a
/// Laibon the block sent to torpor (rules-qa 93.5).
pub static WAMUKOTA: VampireDef = VampireDef {
    name: "Wamukota",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionBlocked],
        Actor::Host,
        &[
            R::HostUnlocked,
            R::OtherActingControlled,
            R::ActingSectIn(&[Sect::Laibon]),
            R::AnyOf(&[&[R::IsEquipAction], &[R::IsRecruitOrEmploy]]),
            R::NotContinued,
            R::ActingReady,
        ],
        &[
            Effect::LockHost,
            Effect::LockBlocker,
            Effect::ContinueUnblocked,
        ],
    )],
    ..VAMP
};

/// "Independent: While ready, Yavu may burn 2 blood to cause an ally or
/// younger vampire's action to fail as it is announced. If he does so, Yavu
/// moves to the uncontrolled region (after breaking any temporary control
/// effects on him). Scarce." Any Methuselah's action; the failed action
/// reached resolution, not blocked (Yoruba Shrine's ANK 20211015, LSJ
/// 20070219); to his permanent controller's uncontrolled region with his
/// blood and cards (`Engine::banish_home`, ANK 20200408-2). Scarce
/// generated (LSJ 20011015).
pub static YAVU_MATEBO: VampireDef = VampireDef {
    name: "Yavu Matebo",
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(2), R::ActingAllyOrYounger],
        &[
            Effect::HostBurnBlood(2),
            Effect::ActionFails,
            Effect::HostToUncontrolled,
        ],
    )],
    ..VAMP
};

/// "Sabbat: After you replace a card requiring Melpominee [mel] Yseult
/// played, you can draw 1 additional card. She cannot block vampires with
/// capacity 5 or more." The mode played (rules-qa 38.4), a canceled card
/// too; capacity read live (D30).
pub static YSEULT: VampireDef = VampireDef {
    name: "Yseult",
    printed: &[
        own(
            Stat::ExtraDrawOnReplace,
            1,
            &[R::PlayedRequiresDiscipline("mel")],
        ),
        own(
            Stat::CannotBlock,
            1,
            &[R::OpponentVampire, R::OpponentCapacityAtLeast(5)],
        ),
    ],
    ..VAMP
};

/// "Laibon: The leave torpor action costs Zhara 1 less blood." Her own
/// action, not a rescue.
pub static ZHARA: VampireDef = VampireDef {
    name: "Zhara",
    printed: &[own(Stat::LeaveTorporDiscount, 1, &[])],
    ..VAMP
};

/// "Laibon: As Zhenga announces a recruit or employ action, she can burn X
/// blood. If the action is successful, she can recruit and employ up to X
/// additional allies and retainers from your hand (requirements and cost
/// apply as normal)." X burned as announced, whatever follows; the cards one
/// at a time in her player's order, replaced after the last (LSJ 20070707,
/// LSJ 20060530-1), not played in the normal way (LSJ 20060530-2); never
/// with Piper, no action (LSJ 20090115-1, ANK 20170309).
pub static ZHENGA: VampireDef = VampireDef {
    name: "Zhenga",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[R::ActorActing, R::IsRecruitOrEmploy],
            &[Effect::ActorBurnsBloodX, Effect::HiresOnSuccessX],
        )
    }],
    ..VAMP
};

/// "Sabbat: When Zygodat successfully bleeds a Methuselah, she may burn the
/// top two cards of that Methuselah's library." After resolution, once that
/// action (Hecate's shape); fewer with fewer there.
pub static ZYGODAT: VampireDef = VampireDef {
    name: "Zygodat",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedSuccessful,
                R::BledLibraryNotEmpty,
            ],
            &[Effect::BurnBledLibraryTop(2)],
        )
    }],
    ..VAMP
};

// Dolie, Hasani and Honorine Ateba print no text ("Laibon.").

/// "Laibon: +1 bleed."
pub static AGRU_KABERA: VampireDef = VampireDef {
    name: "Agru Kabera",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: You can burn 1 pool and use 4 transfers to give Aimee +1
/// level of Melpominee [mel]. She cannot play reaction cards." In the
/// influence phase, as often as paid (rules-digest D7), from torpor too
/// (D25); a use at superior a legal no-op (D14); the level hers while she
/// is in play (Nickolai's `GainNamedDiscipline`). A card with two types is
/// barred only played as a reaction (D18).
pub static AIMEE_LAROUX: VampireDef = VampireDef {
    name: "Aimee Laroux",
    printed: &[own(Stat::CannotPlay, 1, &[R::PlayedAsReaction])],
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[R::PoolAtLeast(1)],
        &[
            Effect::SpendTransfers(4),
            Effect::PayPool(1),
            Effect::HostGainsLevel("mel"),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Aiyana gets an optional press each combat when opposing a
/// werewolf, and she can burn a blood each round to prevent all damage a
/// werewolf inflicts on her that round. Sterile." A werewolf an ally of
/// the subtype, any Methuselah's; its strikes this round, the only damage a
/// werewolf of the pool deals (rules-qa 77.23), offered with strike damage
/// pending (Rolling with the Punches, LSJ 20001114). Sterile generated.
pub static AIYANA_THE_WOLFCATCHER: VampireDef = VampireDef {
    name: "Aiyana, The Wolfcatcher",
    printed: &[own(
        Stat::CombatPress,
        1,
        &[R::OpponentSubtype(Label::Werewolf)],
    )],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[
            R::HostBloodAtLeast(1),
            R::OpponentSubtype(Label::Werewolf),
            R::StrikeDamagePending,
        ],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::PreventOpposingStrikesThisRound,
        ],
    )],
    ..VAMP
};

/// "Independent: During your unlock phase, you can burn a Caitiff you
/// control to give Al-Muntaquim +1 bleed until the end of the game. After a
/// Gehenna event is played, he can unlock. He cannot use cards requiring
/// Celerity [cel]. Scarce." Once in the phase, any Caitiff of his
/// controller's, torpid too (D28), the bleed for good and stacking; after
/// any Methuselah's Gehenna event, a canceled one too (rules-qa 111.2), not
/// offered while unlocked (48.7); a card's [cel] mode only barred (LSJ
/// 20050322-2). Scarce generated (LSJ 20011015).
pub static AL_MUNTAQUIM: VampireDef = VampireDef {
    name: "Al-Muntaquim, The Avenger",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::TargetClan("Caitiff")],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[
                Effect::BurnTargetMinion,
                Effect::ActorLasting(Lasting::Bleed(1), crate::state::Expiry::Never),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayUnlock {
            once_each_turn: false,
        }],
    }],
    ..VAMP
};

/// "Laibon: +1 bleed."
pub static AMAVI: VampireDef = VampireDef {
    name: "Amavi",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Toreador and Toreador antitribu cannot block Antoinette.
/// -1 intercept." Any Methuselah's, read on the minion attempting, live.
pub static ANTOINETTE_DUBOIS: VampireDef = VampireDef {
    name: "Antoinette Dubois",
    printed: &[
        own(Stat::CannotBeBlockedBy, 1, &[R::OpponentClan("Toreador")]),
        own(
            Stat::CannotBeBlockedBy,
            1,
            &[R::OpponentClan("Toreador antitribu")],
        ),
        own(Stat::Intercept, -1, &[]),
    ],
    ..VAMP
};

/// "Laibon: Aren gets +1 stealth on political actions. Any vampire casting
/// votes or ballots against a referendum called by Aren burns 1 blood when
/// the results are tallied." Hartmut Stover's burn, no cost (rules-qa
/// 49.2).
pub static AREN_PRIEST_OF_ESHU: VampireDef = VampireDef {
    name: "Aren, Priest of Eshu",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsPolitical]),
        own(Stat::AgainstCastersBurnBlood, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon: Ayo gets an additional vote for each ready titled vampire you
/// control. You may use a discard phase action to move 2 blood from Ayo to
/// a Laibon in your uncontrolled region." Himself counted if titled, read
/// live; each use spends one (Ayse Dhanial's, ANK 20190725), from torpor
/// too (D25), not offered without the 2 blood (Menele's).
pub static AYO_IGOLI: VampireDef = VampireDef {
    name: "Ayo Igoli",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OwnReadyTitled,
        requires: &[],
    }],
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[R::TargetSect(Sect::Laibon)]),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::DiscardPhaseActionLeft, R::HostBloodAtLeast(2)],
            &[
                Effect::SpendDiscardPhaseAction,
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        )
    }],
    ..VAMP
};

/// "Laibon: Batsheva gets +1 strength in combat with a Tzimisce." Merged:
/// `BATSHEVA_MERGED`.
pub static BATSHEVA: VampireDef = VampireDef {
    name: "Batsheva",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Tzimisce")])],
    ..VAMP
};

/// Merged Batsheva (rulebook "Advanced"): the base card's bonus against a
/// Tzimisce, the advanced card's against a Malkavian, and the [MERGED] +1
/// strength.
pub static BATSHEVA_MERGED: VampireDef = VampireDef {
    name: "Batsheva",
    adv: true,
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Tzimisce")]),
        own(Stat::Strength, 1, &[R::OpponentClan("Malkavian")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon: +1 intercept."
pub static BUPE_KUILA: VampireDef = VampireDef {
    name: "Bupe Kuila",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Laibon: +1 strength."
pub static DELA_EDEN: VampireDef = VampireDef {
    name: "Dela Eden",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Demdemeh's retainer become "an animal ally with 1 strength and 1 bleed",
/// its starting life its printed one (LSJ 20051116-1).
static DEMDEMEH_ALLY: crate::state::Represent = crate::state::Represent {
    subtype: Label::Animal,
    life: None,
    strength: 1,
    bleed: 1,
    stealth: 0,
    named: false,
    rush: false,
};

/// "Laibon: If any Gehenna events are in play during your unlock phase,
/// you can move an animal retainer on Demdemeh to your ready region; it
/// becomes an animal ally with 1 strength and 1 bleed, and +1 strength
/// while it has 3 or more life." Once in the phase (D7), any Methuselah's
/// Gehenna event, from torpor too (D25). Its life counters kept, its
/// printed starting life remembered, its text and the effects on it
/// (Tainted Spring's) lost (LSJ 20051116-1, LSJ 20081213-3); moved, not
/// entering play: no entry riders, free to act (Jake Washington's).
pub static DEMDEMEH: VampireDef = VampireDef {
    name: "Demdemeh",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                R::TargetOnActor,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::GehennaInPlay(1)],
            &[Effect::TargetRetainerRepresents {
                of: &DEMDEMEH_ALLY,
                strength_at_life: (3, 1),
            }],
        )
    }],
    ..VAMP
};

/// "Laibon magaji: Eze gets 1 additional vote. Once each turn when Eze
/// successfully performs a non-hunt action, he unlocks after resolving that
/// action." Mandatory, the once spent even if the action unlocked him (LSJ
/// 20051211), each player's turn (ANK 20180719-4); a card hunt is a hunt
/// (D17); unlocked as the action ends (Cock Robin's). The bonus vote
/// counts for Political Struggle and Leadership Vacuum (ANK 20211009).
pub static EZE_THE_DEMON_PRINCE: VampireDef = VampireDef {
    name: "Eze, The Demon Prince",
    printed: &[
        own(Stat::Votes, 1, &[]),
        own(Stat::UnlockAfterNonHuntSuccess, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon magaji: Any Laibon may take a Ⓓ action that costs 1 blood to
/// lock Falhu and cause him not to unlock as normal on his next unlock
/// phase." Any Methuselah's Laibon vampire, Falhu himself included (the
/// text excludes no one); directed only when another Methuselah's Laibon
/// takes it (rules-digest D12); the blood paid as it resolves (rules-qa
/// 42.1).
pub static FALHU_SHIBABA: VampireDef = VampireDef {
    name: "Falhu Shibaba",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Laibon])],
        target: target(TargetKind::Minion, &[R::TargetIsHost]),
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::LockTargetsSkipUnlock,
        ],
    }],
    ..VAMP
};

/// "Laibon: Ganhuru can prevent 1 non-aggravated damage each combat. If
/// Ubende is ready, you gain a pool whenever Ganhuru successfully bleeds
/// your prey." Never aggravated damage, even treated as normal (LSJ
/// 20040812-2, PIB 20130327); any Methuselah's Ubende (D11), read as the
/// bleed succeeds; the prey as resolved, a deflected bleed not (rules-qa
/// 50.3).
pub static GANHURU: VampireDef = VampireDef {
    name: "Ganhuru",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::NonAggravatedDamagePending],
        Limit::PerCombat,
        &[Effect::PreventNonAggravated(1)],
    )],
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[R::ReadyNamed("Ubende"), R::BleedAgainstPrey],
        effects: &[Effect::GainPool(1)],
    }],
    ..VAMP
};

/// "Sabbat: Gentha gets +1 bleed when bleeding a Methuselah who controls a
/// ready Ministry. Sterile." The bleed's target read live (a redirect
/// re-reads it). Sterile generated.
pub static GENTHA_SHALE: VampireDef = VampireDef {
    name: "Gentha Shale",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ministry"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Independent: Once each turn as another Giovanni announces an action or
/// strike requiring Necromancy [nec], Gualtiero can burn 1 blood to give
/// that action +1 stealth, even if stealth is not yet needed, or increase
/// the damage inflicted or blood burned by that action or strike by 1."
/// Any Methuselah's Giovanni (D11), each player's turn (ANK 20180719-4), one
/// use whichever branch (`Limit::PerTurnCard`, rules-qa 62.32); the strike
/// raised in its own kind (TOM 19960225), from out of the combat (Randall's)
/// in the windows after it is chosen. No action requiring Necromancy in
/// the pool inflicts damage or burns blood: that branch is never offered
/// (re-checked each round, add-cards §6).
pub static GUALTIERO_GHIBERTI: VampireDef = VampireDef {
    name: "Gualtiero Ghiberti",
    abilities: &[
        ModeDef {
            waives_needed: true,
            ..ability(
                &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
                Actor::Host,
                &[
                    R::HostBloodAtLeast(1),
                    R::OtherActingClan("Giovanni"),
                    R::ActionRequiresDiscipline("nec"),
                ],
                Limit::PerTurnCard,
                &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetCombatant,
                    R::NotHost,
                    R::TargetClan("Giovanni"),
                    R::TargetStrikeRequiresDiscipline("nec"),
                ],
            ),
            ..ability(
                &[
                    Window::CombatStrikeAnnounced,
                    Window::CombatBeforeResolution,
                ],
                Actor::HostOutOfCombat,
                &[R::HostBloodAtLeast(1)],
                Limit::PerTurnCard,
                &[Effect::HostBurnBlood(1), Effect::TargetStrikeDamagePlus(1)],
            )
        },
    ],
    ..VAMP
};

/// "Independent: During your discard phase, Ibn Khaldun can burn 1 blood to
/// unlock. He cannot use cards requiring Celerity [cel]. Scarce." Once in
/// the phase, from torpor too (D25, Pherydima's), not offered while
/// unlocked (rules-qa 48.7); a card's [cel] mode only barred (LSJ
/// 20050322-2). Scarce generated (LSJ 20011015).
pub static IBN_KHALDUN: VampireDef = VampireDef {
    name: "Ibn Khaldun, Scholar",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockHost],
    )],
    ..VAMP
};

// ---- Round 33: Kindred Most Wanted, Tenth Anniversary, Adrianne onward ------
//
// Agrippina, Aleph, Anastasia Grey, Angel, Badger, Bear Paw ("Camarilla.")
// and Anvil ("Camarilla primogen.") print no text.

/// "Camarilla: +1 bleed."
pub static ADRIANNE: VampireDef = VampireDef {
    name: "Adrianne",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Once each combat, Alexis can strike: dodge. She can steal
/// an equipment as a Ⓓ action. She gets +1 bleed against a Methuselah who
/// controls a ready Toreador. Red List." Another Methuselah's equipment she
/// may hold (D12); the bleed's target as it resolves, read live; Red List
/// generated.
pub static ALEXIS_SOROKIN: VampireDef = VampireDef {
    name: "Alexis Sorokin",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Toreador"],
            not: false,
        }],
    )],
    abilities: &[
        DODGE_EACH_COMBAT,
        steal_equipment(
            &[
                R::TargetCard(CardFilter::EquipmentWithout(&[])),
                R::NotHost,
                R::NotControlled,
                R::ActorMayHoldTarget,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
            ],
        ),
    ],
    ..VAMP
};

/// "Independent: Allonzo gets +1 stealth on actions that require Serpentis
/// [ser]. Allonzo cannot block undirected actions. Scarce. Sterile." An
/// action card's mode or a granted action requiring it (rules-digest
/// §3.12); undirected as the action is, for every Methuselah (LSJ
/// 20080809). Scarce and Sterile generated.
pub static ALLONZO_MONTOYA: VampireDef = VampireDef {
    name: "Allonzo Montoya",
    printed: &[
        own(Stat::Stealth, 1, &[R::ActionRequiresDiscipline("ser")]),
        own(Stat::CannotBlock, 1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

/// "Independent: During the polling step of a political action, Amaravati
/// can burn 2 blood to give each ready Banu Haqim you control +1 vote.
/// Blood cursed." Never in a blood hunt, nor an automatic pass (PIB
/// 20150105); locked or in torpor, once a referendum (ANK 20220705); a
/// Banu Haqim that has cast adds it to its cast. Blood cursed generated.
pub static AMARAVATI: VampireDef = VampireDef {
    name: "Amaravati",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostBloodAtLeast(2)],
        Limit::PerReferendum,
        &[
            Effect::HostBurnBlood(2),
            Effect::GrantVotes(VoteGrant {
                voters: Voters::Clan("Banu Haqim"),
                n: 1,
            }),
        ],
    )],
    ..VAMP
};

/// "Independent: During your unlock phase, Ambrogino can remove seven cards
/// in your ash heap from the game to gain 2 blood. Red List. +1 bleed.
/// [MERGED] +1 stealth." His Methuselah's picks, burned vampires too (LSJ
/// 20090710); in torpor too (D25). Red List generated. Merged:
/// `AMBROGINO_GIOVANNI_MERGED`.
pub static AMBROGINO_GIOVANNI_ADV: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    adv: true,
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::AshAtLeast(7)],
        &[Effect::RemoveOwnAshCards(7), Effect::AddHostBlood(2)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Once each turn, Andreas may burn 1 blood to get +1
/// intercept for the current action." Once in each Methuselah's turn (ANK
/// 20180719-4), on his own attempt while needed (D15), as Persia's.
pub static ANDREAS_THE_BARD_OF_CRETE: VampireDef = VampireDef {
    name: "Andreas, The Bard of Crete",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Camarilla Gangrel Justicar: +1 strength."
pub static ANGUS_THE_UNRULED: VampireDef = VampireDef {
    name: "Angus the Unruled",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: +1 bleed."
pub static ANKH_SEN_SUTEKH: VampireDef = VampireDef {
    name: "Ankh-sen-Sutekh",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: When results are tallied during a referendum, any
/// Tremere who are not abstaining cast votes and ballots with Astrid
/// (unless Astrid abstains)." At the tally (RTR 20001020), any Methuselah's
/// Tremere that cast, in a blood hunt too; one that never cast abstains
/// (RTR 19941006); her votes canceled or never cast, nothing moves (RTR
/// 19960530).
pub static ASTRID_THOMAS: VampireDef = VampireDef {
    name: "Astrid Thomas",
    printed: &[own(Stat::VotesCastWithIt, 1, &[R::OpponentClan("Tremere")])],
    ..VAMP
};

/// "Independent: Actions to put vampires in play cost Azaneal -1 blood or
/// pool. Infernal." The action cards the Sterile trait bars (rules-qa
/// 76.18), whichever the card costs (Kuyén's); no granted action putting a
/// vampire in play costs anything in the pool. Infernal generated.
pub static AZANEAL: VampireDef = VampireDef {
    name: "Azaneal",
    printed: &[own(Stat::CostOff, 1, &[R::PlayedPutsVampireInPlay])],
    ..VAMP
};

/// "Camarilla primogen: Damage from Basilia's hand strikes is aggravated."
pub static BASILIA: VampireDef = VampireDef {
    name: "Basilia",
    printed: &[own(Stat::AggravatedHandStrikes, 1, &[])],
    ..VAMP
};

/// "Independent: Basir gains 1 blood after you use a master phase action to
/// put a master Discipline card on him. He cannot block or play reaction
/// cards. Blood cursed." His controller's play only, after the capacity it
/// adds; in torpor too (D25); a dual card barred only as a reaction (D18).
/// Blood cursed generated.
pub static BASIR: VampireDef = VampireDef {
    name: "Basir",
    printed: &[
        own(Stat::CannotBlock, 1, &[]),
        own(Stat::CannotPlay, 1, &[R::PlayedAsReaction]),
    ],
    riders: &[Rider {
        hook: Hook::MasterDisciplineOnHostByMpa,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Independent: During your unlock phase, any Giovanni older than the
/// oldest ready Giovanni you control can burn 1 blood to steal Benedict.
/// He cannot block undirected actions." His controller's unlock phase,
/// another Methuselah's Giovanni, locked or in torpor too, once each
/// (Feo Ramos's, rules-qa 78.8); for good; undirected as Allonzo's.
pub static BENEDICT_GIOVANNI: VampireDef = VampireDef {
    name: "Benedict Giovanni, Agent",
    printed: &[own(Stat::CannotBlock, 1, &[R::ActionUndirected])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::OtherMethuselahsVampire,
        &[
            R::HostControllerActive,
            R::ActorClan("Giovanni"),
            R::ActorOlderThanHostControllersReadyClan("Giovanni"),
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::StealHost],
    )],
    ..VAMP
};

/// "Camarilla: +1 strength."
pub static BIANCA: VampireDef = VampireDef {
    name: "Bianca",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat. Black Hand: Phillipe cannot block undirected actions. When any
/// older vampires are in torpor that Phillipe may diablerize, he must
/// attempt a diablerie action (unless he must hunt)." Free when he cannot
/// (LSJ 20050514); again after an unlock (ANK 20211010); his own
/// Methuselah's older vampire too. Black Hand generated.
pub static PHILLIPE_RIGAUD: VampireDef = VampireDef {
    name: "Phillipe Rigaud",
    printed: &[
        own(Stat::CannotBlock, 1, &[R::ActionUndirected]),
        own(Stat::MustDiablerizeOlder, 1, &[]),
    ],
    ..VAMP
};

// Black Lotus, Devyn ("Sabbat."), Brazil, Camille Devereux, The Raven,
// Colin Flynn, Courtland Leighton, Demetrius Slater, Didi Meyers
// ("Camarilla."), Cardano ("Camarilla Prince of Boston."), Chester DuBois
// ("Camarilla primogen."), Cristobal Ghiberti, Cristofero Giovanni
// ("Independent.") print no text.

/// "Camarilla: Equipment costs Black Cat 1 less pool (but never less than 0
/// pool)." Anne-Marie Bourgeois's: however it reaches her (rules-qa 36.5,
/// 41.13), read off the equipment on her by any cost reader, live on its
/// bearer (RTR 19941109).
pub static BLACK_CAT: VampireDef = VampireDef {
    name: "Black Cat",
    printed: &[own(
        Stat::PoolCostOff,
        1,
        &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
    )],
    ..VAMP
};

/// "Independent: If Cagliostro is ready at the start of your discard phase,
/// you get +1 discard phase action. If he is blocked and combat occurs, he
/// can put 1 corruption counter on the blocking minion after that combat
/// ends." The action if he is ready as the phase begins (Unmada's); the
/// counter his controller's, once after the block's combat, from torpor too
/// (D25).
pub static CAGLIOSTRO: VampireDef = VampireDef {
    name: "Cagliostro, The Grand Copht",
    printed: &[own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsBlocker]),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[R::ActorActing, R::CombatFromBlock],
            &[Effect::CorruptTargetMinion],
        )
    }],
    ..VAMP
};

/// "Independent: During your unlock phase, Callirus can burn 1 blood to
/// burn one card on him." Once each unlock phase (D7), from torpor too
/// (D25); any card on him, whoever's (D11), never an effect-only stand-in.
pub static CALLIRUS: VampireDef = VampireDef {
    name: "Callirus",
    abilities: &[ModeDef {
        target: target(TargetKind::Card, &[R::TargetOnActor]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::BurnTargetCard],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Wraiths come into play with 1 additional
/// life. Carmine can lock to give any ally +1 stealth." Any Methuselah's
/// wraiths, allies and retainers, however they enter play; the stealth the
/// acting ally's, when needed (Daria's); both in torpor too (LSJ 20011022).
/// The title kept through a sect change (LSJ 20010714) is generated.
pub static CARMINE_GIOVANNI: VampireDef = VampireDef {
    name: "Carmine Giovanni",
    printed: &[own(
        Stat::EntrantLife,
        1,
        &[R::EntrantLabeled(Label::Wraith)],
    )],
    abilities: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::Host,
        &[R::HostUnlocked, R::ActingIsAlly, R::StealthNeeded],
        &[Effect::LockActor, Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Cassandra is ready, your hand size is increased
/// by one. +1 strength." Read live.
pub static CASSANDRA_MAGUS_PRIME: VampireDef = VampireDef {
    name: "Cassandra, Magus Prime",
    printed: &[
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Once each combat, Crusher may dodge as a strike
/// that costs 1 blood. +1 strength." Marie Faucigny's dodge: the blood paid
/// as the strike is chosen.
pub static CRUSHER: VampireDef = VampireDef {
    name: "Crusher",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Strike(StrikeKind::Dodge)],
    )],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: If Democritus is ready, any Methuselah
/// contesting a card with you burns 1 extra pool to avoid yielding that
/// card. +1 bleed." A vampire's, an ally's or a library card's contest,
/// never a title's (RTR 19950509); read as the rival pays.
pub static DEMOCRITUS: VampireDef = VampireDef {
    name: "Democritus",
    printed: &[
        own(Stat::CardContestToll, 1, &[R::ThisVampireReady]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

// Ricki Van Demsi, Roland Bishop, Roland Loussarian, Roman Alexander,
// Roreca Quaid, Rufina Soledad, Sammy, Sarah Cobbler, Thomas Thorne
// ("Camarilla."), Sir Walter Nash ("Camarilla Prince of Chicago."), Sahira
// Siraj ("Independent."), Shane Grimald ("Sabbat.") and Skryta Zyleta
// ("Sabbat. Black Hand.") print no other text.

/// "Camarilla primogen: Roxanne may enter combat with a vampire of capacity
/// below 4 controlled by your predator or prey as a +1 stealth Ⓓ action."
/// Gustaphe Brunnelle's shape; the capacity as her controller reads it,
/// again at resolution.
pub static ROXANNE: VampireDef = VampireDef {
    name: "Roxanne, Rectrix of the 13th Floor",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetCapacityAtMost(3),
                R::ControlledByPredatorOrPrey,
                R::ActorReady,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may move 1 blood from Sabine
/// to any controlled Tremere." Kyle Strathcona's shape: any Methuselah's
/// Tremere, torpid too (rules-qa 77.6, D28), herself a legal no-op; from
/// torpor (LSJ 20011022).
pub static SABINE_LAFITTE: VampireDef = VampireDef {
    name: "Sabine Lafitte",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetClan("Tremere")],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: +1 strength."
pub static SEBASTIAN_MARLEY: VampireDef = VampireDef {
    name: "Sebastian Marley",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Gain 4 pool when Sonja is moved to the ready region in
/// your influence phase. Sonja may remove a vampire's title as a Ⓓ action.
/// She may block as an ally (but remains a vampire in combat). During your
/// prey's discard phase, your predator may burn 1 pool to move Sonja to his
/// or her ready region. If Sonja leaves play, remove her from the game."
/// The pool however she comes out in that phase, before any contest (RTR
/// 20080809, LSJ 20070829-2); blocking as whichever status lets her (LSJ
/// 20050224-1), a vampire for all else (LSJ 20090626, LSJ 20060503); taken
/// from torpor too, for good, once the change happens (Miguel Cordovera's
/// shape); burned, then removed (advanced rules §1.10.1).
pub static SONJA_BLUE: VampireDef = VampireDef {
    name: "Sonja Blue",
    printed: &[
        own(Stat::BlocksAsAlly, 1, &[]),
        own(Stat::RemovedOnLeavingPlay, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[R::InOwnInfluencePhase],
        effects: &[Effect::GainPool(4)],
    }],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::TargetTitleIn(&[TitleClass::Any])],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetLosesTitle,
            ],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
            ..ability(
                &[Window::OthersDiscardPhase, Window::DiscardPhase],
                Actor::HostControllersPredator,
                &[R::HostControllersPreyActive, R::PoolAtLeast(1)],
                Limit::PerTurn,
                &[Effect::PayPool(1), Effect::StealHostToReady],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla primogen: If Sylvester goes into torpor, each Methuselah
/// burns 1 pool." However he goes (Thomas De Lutrius's hook); his
/// controller too, lost together (rules-qa 118.2).
pub static SYLVESTER_SIMMS: VampireDef = VampireDef {
    name: "Sylvester Simms",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::EachMethuselahBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla: You and Tatiana can play cards requiring a Brujah or a
/// Gangrel as if she were of that required clan." Lisandro Giovanni's
/// shape: played normally (LSJ 20050119), never for the card's effects in
/// play (LSJ 20101013).
pub static TATIANA_STEPANOVA: VampireDef = VampireDef {
    name: "Tatiana Stepanova, Alastor",
    plays_as: Some(PlaysAs {
        clans: &["Brujah", "Gangrel"],
        methuselah: true,
    }),
    ..VAMP
};

// ---- Round 33: Kindred Most Wanted, Tenth Anniversary, Dieter Kleist onward -
//
// Dieter Kleist, Dollface, Dorian Strack, Dr. John Casey, Dre, Duck, Felicia
// Mostrom, Gideon Fontaine and Giuliano Vincenzi ("Camarilla."), Emerson
// Bridges ("Camarilla Prince of Washington, DC."), Gilbert Duane G1
// ("Camarilla Prince of Miami.") and Gitane St. Claire ("Camarilla
// primogen.") print no text.

/// "Camarilla Brujah Justicar: Once each combat, Don Cruez may burn 1 blood
/// to get one maneuver." Juggler's, used as the range is determined.
pub static DON_CRUEZ: VampireDef = VampireDef {
    name: "Don Cruez, The Idealist",
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Maneuver],
    )],
    ..VAMP
};

/// "Sabbat: During your discard phase, if any of your prey's ready vampires
/// are not at full capacity, move 1 blood from the blood bank to one of
/// those vampires and 1 blood from the blood bank to Doyle. +1 bleed."
/// Read as the discard phase's impulse leaves his controller (Afifa's), in
/// torpor too; his controller picks the prey's vampire.
pub static DOYLE_FINCHER: VampireDef = VampireDef {
    name: "Doyle Fincher",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PreyBelowCapacityVampireAndHostGainBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla primogen: If Dr. Jest is unlocked at the start of your turn,
/// then during your unlock phase, you may make your prey discard one card
/// at random from his or her hand (and draw back up to his or her hand
/// size afterward)." Unlocked read as the turn begins, before anything
/// unlocks (Bartholomew's, rules-qa 102.4); in torpor too (LSJ 20011022).
pub static DR_JEST: VampireDef = VampireDef {
    name: "Dr. Jest",
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[R::TargetPrey]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostUnlockedAtTurnStart],
            &[Effect::TargetSeatDiscardsAtRandom(1)],
        )
    }],
    ..VAMP
};

/// "Advanced, Sabbat. Red List: Dylan gets +1 stealth when bleeding. +1
/// strength. Infernal." Red List and infernal generated. Merged:
/// `DYLAN_MERGED`.
pub static DYLAN_ADV: VampireDef = VampireDef {
    name: "Dylan",
    adv: true,
    printed: &[
        own(Stat::Stealth, 1, &[R::IsBleed]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Ebanezer may enter combat with a vampire of capacity below 4
/// controlled by your predator or prey as a +2 stealth Ⓓ action." The
/// capacity read live.
pub static EBANEZER_ROUSH: VampireDef = VampireDef {
    name: "Ebanezer Roush",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::ControlledByPredatorOrPrey,
                R::ActorReady,
                R::TargetVampire,
                R::TargetCapacityAtMost(3),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(2),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: Elihu inflicts +2 damage with melee weapons. His strikes
/// with melee weapons cannot be dodged. Infernal." Every strike from a
/// melee weapon, its ranged one too (LSJ 20091006, LSJ 20051220); a dodge
/// is played to no effect (LSJ 20030902-2). Infernal generated.
pub static ELIHU: VampireDef = VampireDef {
    name: "Elihu",
    printed: &[
        own(Stat::MeleeDamage, 2, &[]),
        own(Stat::MeleeWeaponStrikesUndodgeable, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: +1 strength."
pub static ELIOTT_SINCLAIR: VampireDef = VampireDef {
    name: "Eliott Sinclair, Virtuoso Thespian",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Toronto: As a Ⓓ action, Ethan may steal a
/// Discipline master card from another vampire (moving the card to himself)
/// if he does not already possess the superior level of that Discipline."
/// Directed at the card's controller (LSJ 19970224), who becomes Ethan's
/// (LSJ 19990709); never one's own (rules-qa 90.4); a vampire's, in torpor
/// too.
pub static ETHAN_LOCKE: VampireDef = VampireDef {
    name: "Ethan Locke",
    abilities: &[steal_equipment(
        &[
            MASTER_DISCIPLINE_CARD,
            R::TargetOnVampire,
            R::NotHost,
            R::NotControlled,
            R::TargetDisciplineNotSuperiorOnActor,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sabbat: Gillian cannot perform political actions." Bela's (rules-qa
/// 76.25).
pub static GILLIAN_KRADER: VampireDef = VampireDef {
    name: "Gillian Krader",
    printed: &[own(Stat::NoPoliticalActions, 1, &[])],
    ..VAMP
};

// Grendel the Worm-Eaten to Mitru the Hunter, and Tereza Rostas. Hector
// Sosa, Ignatius, Jing Wei, Kallista, Master Sculptor and KoKo
// ("Camarilla."), Jeffrey Mullins and Jesús Alcalá ("Sabbat.") and Marion
// French ("Independent.") print no text.

/// "Camarilla: While Grendel is ready, you may look at the top card of your
/// crypt." A standing look: his controller's view shows the top
/// (`GameState::crypt_top_seen_by`); not in torpor.
pub static GRENDEL: VampireDef = VampireDef {
    name: "Grendel the Worm-Eaten",
    printed: &[own(Stat::SeesOwnCryptTop, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla: During your discard phase, Gunther may burn 1 blood to
/// unlock." Ibn Khaldun's: once in the phase, from torpor too (LSJ
/// 20011022), not offered while unlocked (rules-qa 48.7).
pub static GUNTHER: VampireDef = VampireDef {
    name: "Gunther, Beast Lord",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Camarilla: Burn 1 pool each time Hasina goes into torpor." Thomas De
/// Lutrius's.
pub static HASINA_KESI: VampireDef = VampireDef {
    name: "Hasina Kesi",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla: If you gain pool from the Edge, you may move it to Heather
/// (instead of putting it in your pool)." The unlock phase's Edge pool
/// (`Interrupt::MayMoveEdgePool`), not pool from burning the Edge (LSJ
/// 19980526), in torpor too (LSJ 20011022).
pub static HEATHER_FLORENT: VampireDef = VampireDef {
    name: "Heather Florent, The Opportunist",
    printed: &[own(Stat::EdgePoolToHost, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: +1 bleed."
pub static HELENA_CASIMIR: VampireDef = VampireDef {
    name: "Helena Casimir",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Igo does not get the usual +1 stealth when hunting." Zöe's:
/// the rulebook hunt only, a card's hunt keeps its stealth (PIB
/// 20150820-2).
pub static IGO_THE_HUNGRY: VampireDef = VampireDef {
    name: "Igo the Hungry",
    printed: &[own(Stat::Stealth, -1, &[R::RulebookHunt])],
    ..VAMP
};

/// "Sabbat: Once each round, Janey can burn 1 blood to make the damage from
/// her hand strikes aggravated for the current round." Lady Vadislava's,
/// after both strikes are chosen too (RTR 19960112).
pub static JANEY_PICKMAN: VampireDef = VampireDef {
    name: "Janey Pickman",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Independent: Janni inflicts +1 damage when striking with a weapon. She
/// can enter combat with a Ministry as a Ⓓ action. Blood cursed." Melee or
/// ranged, none on a strike dealing none (RTR 19960221), of the strike's
/// kind (RTR 19970630); another Methuselah's Ministry. Blood cursed
/// generated.
pub static JANNI: VampireDef = VampireDef {
    name: "Janni",
    printed: &[own(Stat::WeaponStrikeDamage, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Ministry"),
    ])],
    ..VAMP
};

/// "Sabbat: Jayne gets +1 stealth during hunt actions and -1 stealth during
/// other actions. During your unlock phase, if he is ready, you can move
/// the card named Society of Leopold (if any) to a ready vampire. Red
/// List." A card's hunt too (rules-qa 72.5); any Methuselah's Society of
/// Leopold to any Methuselah's ready vampire, chosen as used (41.7). Red
/// List generated.
pub static JAYNE_JONESTOWN: VampireDef = VampireDef {
    name: "Jayne Jonestown",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsHunt]),
        own(Stat::Stealth, -1, &[R::OtherNonHuntAction]),
    ],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::TargetCard(CardFilter::Named("Society of Leopold"))],
        ),
        terms: Some(Terms::VampireToHoldTarget {
            anyone: true,
            ready: true,
        }),
        ..mode_of(&[Window::UnlockPhaseOwn], Actor::Host, &[R::HostReady], &[])
    }],
    ..VAMP
};

/// "Camarilla: If the Edge is not controlled, Jazz may give you control of
/// it as a +1 stealth action." Undirected.
pub static JAZZ_WENTWORTH: VampireDef = VampireDef {
    name: "Jazz Wentworth",
    abilities: &[ModeDef {
        requires: &[R::EdgeUncontrolled],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::GainEdge,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: Justine does not lock when she successfully blocks
/// a vampire with a capacity below 4." Durga Syn's, the capacity read as
/// the block succeeds (D30).
pub static JUSTINE: VampireDef = VampireDef {
    name: "Justine, Elder of Dallas",
    printed: &[own(
        Stat::NoLockForBlocking,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(3)],
    )],
    ..VAMP
};

/// "Independent: Red List. +1 stealth. [MERGED] 3 votes (titled): Kemintiri
/// can play minion cards requiring a Camarilla vampire, a Ventrue, and/or a
/// justicar title as if she met that/those requirement(s)." (Advanced.)
/// Red List generated. Unmerged, the [MERGED] text does nothing
/// (`KEMINTIRI_MERGED`).
pub static KEMINTIRI_ADV: VampireDef = VampireDef {
    name: "Kemintiri",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Lazarus may inflict 1R damage as a strike."
const LAZARUS_STRIKE: ModeDef = mode_of(
    &[Window::CombatStrikeDeclaration],
    Actor::Host,
    &[],
    &[Effect::Strike(StrikeKind::Damage {
        n: 1,
        ranged: true,
        aggravated: false,
    })],
);

/// "Camarilla primogen: Lazarus may inflict 1R damage as a strike."
pub static LAZARUS: VampireDef = VampireDef {
    name: "Lazarus",
    abilities: &[LAZARUS_STRIKE],
    ..VAMP
};

/// Merged Lazarus (rulebook "Advanced"): the base card's strike, the
/// advanced card's maneuver and its [MERGED] press, once each combat, in
/// the press step (PIB 20150121), only to continue.
pub static LAZARUS_MERGED: VampireDef = VampireDef {
    name: "Lazarus",
    adv: true,
    abilities: &[
        LAZARUS_STRIKE,
        MANEUVER_EACH_COMBAT,
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::NoContinuePress],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::Press],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Lena cannot receive any title." A title card naming her not
/// played (LSJ 20100129), one gained without a card a no-op: Persona Non
/// Grata's.
pub static LENA_ROWE: VampireDef = VampireDef {
    name: "Lena Rowe",
    printed: &[own(Stat::CannotGainTitle, 1, &[])],
    ..VAMP
};

/// "Independent: Tereza can steal the Edge as a Ⓓ action that costs 2
/// blood." At the Methuselah holding it, never an uncontrolled one (TOM
/// 19951214-2); burned during the action, still hers on success (RTR
/// 19980623, rules-qa 90.7).
pub static TEREZA_ROSTAS: VampireDef = VampireDef {
    name: "Tereza Rostas",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::NotSelf, R::TargetSeatHasEdgeAsDeclared],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::GainEdge,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Gangrel antitribu get -1 intercept when attempting to block
/// Leon." Rutor's: any Methuselah's blocker (D11), whenever the block is
/// attempted (D15).
pub static LEON: VampireDef = VampireDef {
    name: "Leon",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentClan("Gangrel antitribu")],
    )],
    ..VAMP
};

/// "Independent: Lorrie cannot play reaction cards, have equipment or
/// retainers, maneuver to long, or press to end. She gets an additional
/// strike (limited) each round and a press each combat. Non-hunt actions
/// cost her an additional pool. +1 strength. Scarce. Sterile." The strike
/// and the press mandatory (LSJ 20051016, LSJ 20051017), the press only
/// to continue (Adrino's); no equip, employ or steal of either (LSJ
/// 20050315, LSJ 20010210); the pool paid as the action resolves, a card
/// hunt free (rules-qa 72.5, 117.4).
pub static LORRIE_DUNSIRN: VampireDef = VampireDef {
    name: "Lorrie Dunsirn",
    printed: &[
        own(Stat::CannotPlay, 1, &[R::PlayedAsReaction]),
        own(Stat::NoEquipmentOrRetainers, 1, &[]),
        own(Stat::NoManeuverToLong, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
        own(Stat::AdditionalStrikeEachRound, 1, &[]),
        own(Stat::MandatoryContinuePress, 1, &[]),
        own(Stat::ActionPoolCost, 1, &[R::OtherNonHuntAction]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Once each turn, if Louhi is ready, she can burn 1
/// blood to cancel an action card as it is played by a vampire controlled
/// by your predator (the acting minion does not lock)." Any action card
/// (ANK 20200813-2) a vampire plays, never one another card puts in play
/// (RTR 20001020, ANK 20201229); the action not taken, the vampire free to
/// attempt it again (RBK cancel-a-card).
pub static LOUHI: VampireDef = VampireDef {
    name: "Louhi",
    abilities: &[ability(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::ActorReady,
            R::HostBloodAtLeast(1),
            R::PlayedCard(CardFilter::ActionCard),
            R::PlayedByPredatorsVampire,
        ],
        Limit::PerTurn,
        &[
            Effect::HostBurnBlood(1),
            Effect::CancelPlayed { refund: false },
        ],
    )],
    ..VAMP
};

/// "Camarilla: +1 strength."
pub static LUCCIA_PACIOLA: VampireDef = VampireDef {
    name: "Luccia Paciola",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: Lucian may steal equipment as a strike."
/// Durga Syn's strike, free: never an equipment he may not hold (LSJ
/// 19980206: a second Leather Jacket); the stolen card not usable by him
/// this round (`CombatCtx::stolen_this_round`; RBK steal-equipment).
pub static LUCIAN: VampireDef = VampireDef {
    name: "Lucian",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetOnOpposingCombatant,
                R::ActorMayHoldTarget,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::StealEquipment)],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: +1 stealth."
pub static LUCRETIA_CESS_QUEEN: VampireDef = VampireDef {
    name: "Lucretia, Cess Queen",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static LYDIA_VAN_CUELEN: VampireDef = VampireDef {
    name: "Lydia Van Cuelen",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Strike cards that require Blood Sorcery [tha] cost
/// Magdalena an additional blood." Antoinette DuChamp's strike half: a
/// card played in a strike mode using [tha] (rules-qa 38.4, 42.2).
pub static MAGDELENA_SCHAEFER: VampireDef = VampireDef {
    name: "Magdelena Schaefer",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedRequiresDiscipline("tha"), R::PlayedInStrikeMode],
    )],
    ..VAMP
};

/// Maria Stone merged: her base card prints "Sabbat." only; the [MERGED]
/// clause lifts the advanced card's -1 strength and makes her Spiritus
/// superior; Sabbat, sterile (rules-qa 124.268's rule).
pub static MARIA_STONE_MERGED: VampireDef = VampireDef {
    name: "Maria Stone",
    adv: true,
    levels: &["spi"],
    ..VAMP
};

/// "Camarilla: Before range is chosen in a combat that does not involve
/// Mariel, she may lock to end that combat and inflict 1 unpreventable
/// damage on each combatant and any retainers they have after combat
/// ends." Maman Boumba's lock, any Methuselah's combat, from torpor too
/// (LSJ 20011022); the damage just after the combat ends (RTR 19970630),
/// raised by Dam the Heart's River (ANK 20170111).
pub static MARIEL_LADY_THUNDER: VampireDef = VampireDef {
    name: "Mariel, Lady Thunder",
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[R::HostUnlocked],
        &[
            Effect::LockHost,
            Effect::CombatantsDamageAfterCombat(1),
            Effect::EndCombat,
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: Once each combat, Marty may burn 1 blood to get one
/// press." Terry's, in the press step only (PIB 20150121).
pub static MARTY_LECHTANSI: VampireDef = VampireDef {
    name: "Marty Lechtansi",
    abilities: TERRY.abilities,
    ..VAMP
};

/// "During any Methuselah's discard phase, Masika may unlock": once in
/// each (rules-qa 6.6), from torpor too (LSJ 20011022), offered locked only
/// (rules-qa 48.7).
const MASIKA_DISCARD_UNLOCK: ModeDef = mode_of(
    &[Window::DiscardPhase, Window::OthersDiscardPhase],
    Actor::Host,
    &[R::HostLocked],
    &[Effect::UnlockHost],
);

/// "Camarilla primogen: During any Methuselah's discard phase, Masika may
/// unlock. +1 bleed." (The base card.) Her own discard phase or another's
/// (its closing rotation, rules-qa 7.9).
pub static MASIKA_BASE: VampireDef = VampireDef {
    name: "Masika",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[MASIKA_DISCARD_UNLOCK],
    ..VAMP
};

/// Masika merged: her base card's unlock and +1 bleed, her advanced card's
/// discard for intercept; the [MERGED] title, Prince of Lisbon, generated
/// (`CryptCard::merged_title`).
pub static MASIKA_MERGED: VampireDef = VampireDef {
    name: "Masika",
    adv: true,
    printed: MASIKA_BASE.printed,
    abilities: &[MASIKA_DISCARD_UNLOCK, MASIKA_INTERCEPT],
    ..VAMP
};

/// "Independent. 2 votes (titled): You and Mata Hari can play cards
/// requiring a sect and/or clan as if she were of that required sect and/or
/// clan. Red List." Any sect and clan the card prints, for that card only
/// (LSJ 20101013), played normally (LSJ 20050119), never a trait the card
/// acts on (LSJ 20100526, ANK 20220718; LSJ 20110611: no Orun on her); her
/// title then a title of that sect (LSJ 20050526); votes, Red List
/// generated.
pub static MATA_HARI: VampireDef = VampireDef {
    name: "Mata Hari",
    printed: &[own(Stat::PlaysAsAnySectAndClan, 1, &[])],
    ..VAMP
};

/// "Independent. 1 vote (titled): Once each turn, you can gain 1 pool after
/// Maureen performs a successful action requiring a Baali or Daimoinon
/// [dai]. Infernal." Keegan's shape: a fizzled action counts (ANK
/// 20220218); votes, infernal generated.
pub static MAUREEN_DARK_PRIESTESS: VampireDef = VampireDef {
    name: "Maureen, Dark Priestess",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresClanOrDiscipline("Baali", "dai"),
            ],
            &[Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: If any Methuselah burns the Edge for a vote, Melissa gains 1
/// blood." Each Edge burned for a vote, her controller's too, up to her
/// capacity; in torpor too (LSJ 20011022).
pub static MELISSA_BARTON: VampireDef = VampireDef {
    name: "Melissa Barton",
    printed: &[own(Stat::BloodWhenEdgeBurnedForVote, 1, &[])],
    ..VAMP
};

/// "Camarilla: Once each combat, Merrill may treat 1 aggravated damage
/// inflicted on him as normal damage." Konrad Fleischer's point (rules-qa
/// 122.96), once each combat, handled first (LSJ 20030213), Target Vitals'
/// added damage left aggravated (LSJ 20100527); in combat only (LSJ
/// 19981105: "'once each combat', by card text").
pub static MERRILL_MOLITOR: VampireDef = VampireDef {
    name: "Merrill Molitor",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::AggravatedDamagePending],
        Limit::PerCombat,
        &[Effect::AggravatedToNormal(1)],
    )],
    ..VAMP
};

/// "Sabbat: If Michael performs a successful action to enter combat with a
/// minion, he can set the range for the first round of the resulting combat
/// to long." Erick Franco's window; the range then set, others' pre-range
/// effects still playable (RTR 19970630, ANK 20180720).
pub static MICHAEL_DICARLO: VampireDef = VampireDef {
    name: "Michael diCarlo",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[
            R::ActorActing,
            R::ActionEntersCombat,
            R::CombatFromSuccess,
            R::FirstRound,
        ],
        Limit::PerCombat,
        &[Effect::SetRange(Range::Long)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Other Brujah get -1 intercept when attempting to
/// block Miranda." Rutor's; read in torpor too (LSJ 20011022).
pub static MIRANDA_SANOVA: VampireDef = VampireDef {
    name: "Miranda Sanova",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentClan("Brujah")],
    )],
    ..VAMP
};

/// "Sabbat: Cards that require Celerity [cel] cost Mitru 1 less blood."
/// Played using [cel] (rules-qa 38.4, 42.5).
pub static MITRU_THE_HUNTER: VampireDef = VampireDef {
    name: "Mitru the Hunter",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    ..VAMP
};

// Natasha Volfchek to Rex. Normal and Ramiel DuPre ("Camarilla."),
// Monique and Pieter ("Sabbat."), Reverend Djoser Jones ("Independent.")
// print no text.

/// "Camarilla primogen: Natasha gets +1 stealth on political actions. +1
/// bleed." Any political action of hers, a card's included.
pub static NATASHA_VOLFCHEK: VampireDef = VampireDef {
    name: "Natasha Volfchek",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsPolitical]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// Neferu: a vampire with her controller's corruption counter, its votes
/// and ballots changed as her controller chooses, for 1 blood.
const fn neferu_change(favor: bool) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerReferendumCard),
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetHasYourCorruption],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            match favor {
                true => &[Effect::HostBurnBlood(1), Effect::ChangeTargetVotes(true)],
                false => &[Effect::HostBurnBlood(1), Effect::ChangeTargetVotes(false)],
            },
        )
    }
}

/// "Independent. 2 votes (titled): During the polling step of any
/// referendum, Neferu can burn 1 blood to change the votes and ballots of a
/// vampire with any of your corruption counters to votes and ballots of your
/// choice." Michael Luther's shape: once each referendum, locked or in
/// torpor (ANK 20220705); a change compels no vampire that has not cast
/// (ANK 20190731, rules-qa 122.94); votes generated.
pub static NEFERU: VampireDef = VampireDef {
    name: "Neferu",
    abilities: &[neferu_change(true), neferu_change(false)],
    ..VAMP
};

/// "Camarilla: Brujah get +1 intercept when attempting to block Nik." The
/// blocker's clan read live; in torpor too (LSJ 20011022).
pub static NIK: VampireDef = VampireDef {
    name: "Nik",
    printed: &[own(Stat::InterceptAgainst, 1, &[R::OpponentClan("Brujah")])],
    ..VAMP
};

/// "Independent: During your master phase, discard a master card or lock
/// Pariah. Pariah cannot take undirected actions other than hunting. He can
/// enter combat with any minion as a Ⓓ action. +1 strength. Scarce.
/// Sterile." The phase's due his controller's choice, in torpor too (LSJ
/// 20011022); a card's hunt is a hunt (ANK 20180202); no leave-torpor
/// action, undirected (LSJ 20050508); scarce and sterile generated.
pub static PARIAH: VampireDef = VampireDef {
    name: "Pariah",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::NoUndirectedButHunt, 1, &[]),
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DiscardOfElseLockHost(CardFilter::Type(
            CardType::Master,
        ))],
    }],
    ..VAMP
};

/// "Independent: Patrizia can employ a retainer from your ash heap as an
/// action whose cost is increased by 1 blood (requirements and cost apply
/// as normal)." Named as the action is declared (LSJ 20010627); an employ
/// action (TOM 19960130), her printed one, so a later employ from hand is
/// another action (ANK 20180817).
pub static PATRIZIA_GIOVANNI: VampireDef = VampireDef {
    name: "Patrizia Giovanni, Collector of Secrets",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::EmployFromOwnAsh(CardFilter::Type(CardType::Retainer)),
        ],
    )],
    ..VAMP
};

/// "Independent: During a bleed action, Paul can burn 1 blood to give the
/// acting Ravnos you control +1 bleed." Himself acting too; once each
/// action, before resolution (ANK 20231124), locked or in torpor (ANK
/// 20220705).
pub static PAUL_FORREST: VampireDef = VampireDef {
    name: "Paul Forrest, False Prophet",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::IsBleed,
                R::OwnActing,
                R::ActingClan("Ravnos"),
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Once each round of combat after the first, minions in combat
/// with Petaniqua take 2 damage before range is determined. Allies and
/// retainers cost her -1 blood or pool. Infernal. Red List. +1 bleed." The
/// damage environmental (RTR 19970630), prevented and mended with the
/// round's other pre-range damage (ANK 20170930); infernal and Red List
/// generated. Merged: `PETANIQUA_MERGED`.
pub static PETANIQUA: VampireDef = VampireDef {
    name: "Petaniqua",
    printed: &[
        own(Stat::EnvironmentalBeforeRangeAfterFirstRound, 2, &[]),
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::AllyOrRetainer)],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// Petaniqua (advanced): 1 press for 1 blood, once each combat, in the
/// press step (PIB 20150121).
const PETANIQUA_PRESS: ModeDef = ability(
    &[Window::CombatPress],
    Actor::Host,
    &[R::HostBloodAtLeast(1)],
    Limit::PerCombat,
    &[Effect::HostBurnBlood(1), Effect::Press],
);

/// "Advanced, Independent: Once each combat, Petaniqua can burn 1 blood to
/// get 1 press. She can recruit a werewolf ally as if she met the
/// requirements of playing that card. Infernal. Red List. +1 strength."
/// Every requirement of a werewolf she recruits from hand, for that card
/// only (LSJ 20101013), never one another card plays (LSJ 20050119);
/// infernal and Red List generated.
pub static PETANIQUA_ADV: VampireDef = VampireDef {
    name: "Petaniqua",
    adv: true,
    recruits_as_if: Some(Label::Werewolf),
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[PETANIQUA_PRESS],
    ..VAMP
};

/// Merged Petaniqua (rulebook "Advanced"): both cards' text; Independent,
/// the advanced card's sect (ANK 20180524). Neither card prints [MERGED].
pub static PETANIQUA_MERGED: VampireDef = VampireDef {
    name: "Petaniqua",
    adv: true,
    recruits_as_if: Some(Label::Werewolf),
    printed: &[
        PETANIQUA.printed[0],
        PETANIQUA.printed[1],
        PETANIQUA.printed[2],
        PETANIQUA_ADV.printed[0],
    ],
    abilities: &[PETANIQUA_PRESS],
    ..VAMP
};

/// "Independent: Petru can steal 1 blood from a vampire in torpor as a Ⓓ
/// action." Any Methuselah's, his own undirected (Apolonia Czarnecki's);
/// one out of torpor by resolution: no effect.
pub static PETRU_SIPOS: VampireDef = VampireDef {
    name: "Petru Sipos",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::TargetInTorpor]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealBloodFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: +1 strength."
pub static QUINTON_MCDONNELL: VampireDef = VampireDef {
    name: "Quinton McDonnell",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent. Red List: Rabbat may send a vampire to torpor or burn an
/// ally as a strike. If she hunts, you may move 1 of the blood she gains to
/// your pool. She cannot take directed actions or block actions that aren't
/// directed at her or at a card on her." Touch of Oblivion [OBL]'s strike,
/// at close range, the vampire wounded (LSJ 20090622-2); any hunt, the
/// blood to the pool at capacity too (LSJ 20050331); Red List generated.
pub static RABBAT: VampireDef = VampireDef {
    name: "Rabbat, The Sewer Goddess",
    printed: &[
        own(Stat::HuntBloodToPool, 1, &[]),
        own(Stat::NoDirectedActions, 1, &[]),
        own(Stat::CannotBlockUnlessAimedAt, 1, &[]),
    ],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::TorporOrBurn)],
    )],
    ..VAMP
};

/// "Independent: Rafaele can bleed your predator as a Ⓓ action. +1 bleed."
/// Julia Prima's bleed, at the predator only.
pub static RAFAELE_GIOVANNI: VampireDef = VampireDef {
    name: "Rafaele Giovanni",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::TargetPredator, R::NotPrey],
        }),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Atlanta: Rake gets +1 strength in combat with
/// Ventrue." Clan Ventrue, read live.
pub static RAKE: VampireDef = VampireDef {
    name: "Rake",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Ventrue")])],
    ..VAMP
};

/// "Camarilla: Ransam gets +1 strength in combat with a Tremere."
pub static RANSAM: VampireDef = VampireDef {
    name: "Ransam, The Old Man",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Tremere")])],
    ..VAMP
};

/// "Sabbat: Combat cards cost Rex +1 blood." Of several types, the type it
/// is played as (PIB 20150924-2).
pub static REX: VampireDef = VampireDef {
    name: "Rex, The Necronomist",
    printed: &[own(Stat::BloodCostMore, 1, &[R::PlayedAsCombat])],
    ..VAMP
};

// ---- Round 33: Kindred Most Wanted, Tenth Anniversary, Tiberius onward ------
//
// Timothy Crowley ("Camarilla Prince of Dallas."), Uma Hatch, Violette
// Prentiss, Vliam Andor, Yuri, The Talon and Zebulon ("Camarilla.") print
// no text but their sect and title.

/// "Camarilla: If Tiberius is ready during your unlock phase, you may look
/// at the top card in your prey's library." Once in the phase (rules-qa
/// 6.6), ready as he uses it; the prey read then; not offered with the
/// prey's library empty (rules-qa 122.139).
pub static TIBERIUS: VampireDef = VampireDef {
    name: "Tiberius, The Scandalmonger",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::LookedLibraryNotEmpty(LibraryOf::Prey)],
        &[Effect::LookAtPreyLibraryTop(1)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Tura gets +1 intercept when attempting to block
/// other Brujah." The acting minion's clan, read live (Richard Tauber's).
pub static TURA_VAUGHN: VampireDef = VampireDef {
    name: "Tura Vaughn",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Brujah")])],
    ..VAMP
};

/// "Camarilla: While Tusk is ready, you may look at the top card in your
/// library." His controller's view keeps the library's top on top
/// (`GameState::library_top_seen_by`), Grendel's crypt look's twin; not in
/// torpor. Merged: `TUSK_MERGED`.
pub static TUSK: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    printed: &[own(Stat::SeesOwnLibraryTop, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// Merged Tusk (rulebook "Advanced"): the base card's look at the library
/// top while ready, the advanced card's burn of the top card for stealth.
pub static TUSK_MERGED: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    adv: true,
    printed: TUSK.printed,
    abilities: TUSK_ADV.abilities,
    ..VAMP
};

/// "Camarilla Tremere Justicar: If Ulugh is ready during your discard
/// phase, you get an additional discard phase action." Read as the phase
/// begins (Sreelekha's, rules-qa 62.15).
pub static ULUGH_BEG: VampireDef = VampireDef {
    name: "Ulugh Beg, The Watcher",
    printed: &[own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla: If your prey has more pool than you do at the beginning of
/// your unlock phase, he or she takes control of Uriah during your unlock
/// phase." Compared as the phase begins, once he has unlocked, before any
/// unlock-phase effect; for good, his cards with him; in torpor too,
/// staying there (RTR 19941109, LSJ 20011022).
pub static URIAH_WINTER: VampireDef = VampireDef {
    name: "Uriah Winter",
    printed: &[own(
        Stat::DefectsToRicherPrey,
        1,
        &[R::ControllersPreyHasMorePool],
    )],
    ..VAMP
};

/// Valerius Maior's strike: a strike card played by a mode requiring Blood
/// Sorcery (Ardan Lane's reading; a weapon's or a hand strike requires
/// none).
const VALERIUS_MAIOR_STRIKE: Printed = own(
    Stat::StrikeGrantsLikeStrike,
    1,
    &[R::PlayedRequiresDiscipline("tha"), R::PlayedInStrikeMode],
);

/// "Camarilla. Red List: If Valerius strikes with a strike that requires
/// Blood Sorcery [tha], he gains an optional additional strike (limited),
/// only usable to strike with a strike that requires Blood Sorcery.
/// Infernal." After the strike, dodged or not (AK-47's), if no limited
/// additional strike was gained this round; Red List and infernal
/// generated. Merged: `VALERIUS_MAIOR_MERGED`.
pub static VALERIUS_MAIOR: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    printed: &[VALERIUS_MAIOR_STRIKE],
    ..VAMP
};

const VALERIUS_MAIOR_BAR: Rider = Rider {
    hook: Hook::HostAttemptsBlock,
    scope: RiderScope::Every,
    requires: &[],
    effects: &[
        Effect::ActingNoModifiersRequiring(&["chi", "obf"]),
        Effect::ActingNoCombatCardsRequiring(&["chi", "obf"]),
    ],
};

/// "Advanced, Sabbat. Red List: If Valerius attempts to block, the acting
/// minion cannot play action modifier or combat cards that require
/// Chimerstry [chi] or Obfuscate [obf]. Infernal. [MERGED] Independent:
/// Valerius becomes non-infernal and non-Red List as he merges. While
/// merged, his capacity is reduced by 2." From the attempt, failed or not,
/// to the action's end (LSJ 20050607-1, LSJ 20080818; Arnulf's), by the
/// mode played; unmerged, the [MERGED] text does nothing.
pub static VALERIUS_MAIOR_ADV: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    adv: true,
    riders: &[VALERIUS_MAIOR_BAR],
    ..VAMP
};

/// Merged Valerius Maior: the base card's Blood Sorcery strike, the
/// advanced card's block bar; Independent (generated `merged_sect`),
/// neither infernal nor Red List, capacity 7 - 2, the excess draining.
pub static VALERIUS_MAIOR_MERGED: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    adv: true,
    printed: &[VALERIUS_MAIOR_STRIKE, own(Stat::Capacity, -2, &[])],
    riders: &[VALERIUS_MAIOR_BAR],
    merged_loses: MergedLoses {
        infernal: true,
        red_list: true,
    },
    ..VAMP
};

/// "Independent: Ministries get -1 strength in combat with Vardar. Blood
/// cursed." The opposing minion's clan, read live; blood cursed generated.
pub static VARDAR_VARDARIAN: VampireDef = VampireDef {
    name: "Vardar Vardarian",
    printed: &[Printed {
        stat: Stat::Strength,
        n: -1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ministry")],
    }],
    ..VAMP
};

/// "Camarilla primogen: Wynn may enter combat with a vampire controlled by
/// your predator or prey as a +1 stealth Ⓓ action." A ready vampire
/// (rules-qa 17.3).
pub static WYNN: VampireDef = VampireDef {
    name: "Wynn",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::ControlledByPredatorOrPrey,
                R::ActorReady,
                R::TargetVampire,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Camarilla: +1 strength." Merged: `ZACK_NORTH_MERGED`.
pub static ZACK_NORTH: VampireDef = VampireDef {
    name: "Zack North",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Merged Zack North: the base card's +1 strength and the advanced card's
/// "[MERGED] Once each round of combat, Zack can burn 1 blood to make the
/// damage from his hand strikes aggravated that round." (Crossbreaker's;
/// RTR 19960112); Anarch, the advanced card's sect (ANK 20180524).
pub static ZACK_NORTH_MERGED: VampireDef = VampireDef {
    name: "Zack North",
    adv: true,
    printed: ZACK_NORTH.printed,
    abilities: CROSSBREAKER.abilities,
    ..VAMP
};

/// Count Germaine's bleed: a titled vampire neither Independent nor
/// Anarch, torpor included, read live on the bleed's target.
const GERMAINE_TITLED_BLEED: Printed = own(
    Stat::Bleed,
    2,
    &[R::TargetSeatControlsTitledOutside(&[
        Sect::Independent,
        Sect::Anarch,
    ])],
);

/// "Independent: Germaine gets +2 bleed against a Methuselah who controls
/// a titled non-Independent, non-Anarch vampire. Red List. [MERGED]
/// Anarch: Germaine gets 1 optional press each combat." (Advanced.) Red
/// List generated; unmerged, the [MERGED] text does nothing. Merged:
/// `COUNT_GERMAINE_MERGED`.
pub static COUNT_GERMAINE_ADV: VampireDef = VampireDef {
    name: "Count Germaine",
    adv: true,
    printed: &[GERMAINE_TITLED_BLEED],
    ..VAMP
};

/// Merged Count Germaine: the base card's weapons bar and Toreador rush,
/// the advanced card's titled bleed, the [MERGED] optional press; Anarch
/// (generated `merged_sect`).
pub static COUNT_GERMAINE_MERGED: VampireDef = VampireDef {
    name: "Count Germaine",
    adv: true,
    printed: &[
        COUNT_GERMAINE.printed[0],
        GERMAINE_TITLED_BLEED,
        own(Stat::CombatPress, 1, &[]),
    ],
    abilities: COUNT_GERMAINE.abilities,
    ..VAMP
};

/// "Camarilla: +1 strength." Merged: `DANCIN_DANA_MERGED`.
pub static DANCIN_DANA: VampireDef = VampireDef {
    name: "Dancin' Dana",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Merged Dancin' Dana: the base card's +1 strength and the advanced
/// card's "[MERGED] While Dancin' Dana is in combat, you get +1 hand
/// size.", read live; Anarch, the advanced card's sect (ANK 20180524).
pub static DANCIN_DANA_MERGED: VampireDef = VampireDef {
    name: "Dancin' Dana",
    adv: true,
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::HandSize, 1, &[R::HostInCombat]),
    ],
    ..VAMP
};

/// "Sabbat: While Tariq is controlled, he gets -4 capacity. He can strike,
/// ranged: steal 1 blood or life (becoming blood). Black Hand. Red List.
/// [MERGED] Independent: Tariq's capacity is not reduced by his card
/// text." (Advanced.) In play, his capacity 3, the excess drained as he
/// enters (ANK 20190522); 7 uncontrolled. Black Hand and Red List
/// generated. Merged: `TARIQ_MERGED`.
pub static TARIQ_THE_SILENT_ADV: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    adv: true,
    printed: &[own(Stat::Capacity, -4, &[])],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::StealBlood {
            n: 1,
            ranged: true,
        })],
    )],
    ..VAMP
};

// ---- Round 34: Black Hand and Camarilla Edition, Goratrix to Ignazio -------
//
// Ezekiel, Lord of Montreal ("Sabbat: Black Hand."), Greger Anderssen
// ("Camarilla Prince of Stockholm."), Heinrick Schlempt ("Sabbat.") and Ian
// Wallingford ("Sabbat bishop.") print no text but their traits, generated.

/// "Advanced, Camarilla: Goratrix can burn a Tremere antitribu as a Ⓓ
/// action. [MERGED] Once each action, Goratrix may burn 1 blood to get an
/// additional +1 bleed." Any Methuselah's Tremere antitribu, ready or in
/// torpor, his own controller's undirected (D12); the clan re-read at
/// resolution. Unmerged, the [MERGED] text does nothing (`GORATRIX_MERGED`).
pub static GORATRIX_ADV: VampireDef = VampireDef {
    name: "Goratrix",
    adv: true,
    abilities: &[GORATRIX_BURN],
    ..VAMP
};

const GORATRIX_BURN: ModeDef = printed_action(
    target(
        TargetKind::Minion,
        &[R::TargetVampire, R::TargetClan("Tremere antitribu")],
    ),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::BurnTargetMinion,
    ],
);

/// Merged Goratrix: the base card's ranged steal and +1 bleed, the advanced
/// card's burn, the [MERGED] +1 bleed for 1 blood during his own bleed, once
/// each action (Sundervere's); Camarilla, the advanced card's sect, an
/// anarch token burned (ANK 20180524).
pub static GORATRIX_MERGED: VampireDef = VampireDef {
    name: "Goratrix",
    adv: true,
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        GORATRIX_STEAL,
        GORATRIX_BURN,
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerAction,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Once each action, if Greta is ready and you are being bled by
/// an ally or a younger vampire, Greta may burn a blood to reduce the bleed
/// amount by one." Kaiser's frame (rules-qa 112.17): the bleed's current
/// target her controller; younger by capacity as her controller reads it
/// (D30); ready, locked or not (D28).
pub static GRETA_KIRCHER: VampireDef = VampireDef {
    name: "Greta Kircher",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::HostReady,
                R::IsBleed,
                R::DirectedAtYou,
                R::ActingAllyOrYounger,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::ReduceBleed(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Brujah Inner Circle: +2 bleed." Title generated.
pub static GWENDOLYN: VampireDef = VampireDef {
    name: "Gwendolyn",
    printed: &[own(Stat::Bleed, 2, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Hannibal can steal up to 2 blood from a Sabbat vampire
/// as a Ⓓ action." François Villon's steal (rules-qa 62.4: the amount at
/// resolution, among what the target has); any Methuselah's Sabbat vampire
/// but himself, ready or in torpor, his own controller's undirected; the
/// sect re-read at resolution. Merged: `HANNIBAL_MERGED`.
pub static HANNIBAL: VampireDef = VampireDef {
    name: "Hannibal",
    abilities: &[HANNIBAL_STEAL],
    ..VAMP
};

const HANNIBAL_STEAL: ModeDef = printed_action(
    target(
        TargetKind::Minion,
        &[
            R::TargetVampire,
            R::OtherThanActor,
            R::TargetSect(Sect::Sabbat),
        ],
    ),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::StealBloodUpTo(2),
    ],
);

/// Merged Hannibal: the base card's steal, the advanced card's unlocks; no
/// [MERGED] clause.
pub static HANNIBAL_MERGED: VampireDef = VampireDef {
    name: "Hannibal",
    adv: true,
    abilities: &[HANNIBAL_STEAL, HANNIBAL_UNLOCK_OWN, HANNIBAL_UNLOCK_OTHERS],
    ..VAMP
};

/// "Camarilla Nosferatu Inner Circle: During your unlock phase, you may
/// look at a card in your prey's uncontrolled region. +2 bleed." Once in
/// the phase, from torpor too (D25); the card picked by position as the
/// look resolves (The World's a Canvas, rules-qa 107.22), the look private;
/// not offered with the prey's region empty (rules-qa 122.139). Title
/// generated.
pub static HARROD: VampireDef = VampireDef {
    name: "Harrod",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::PreyHasUncontrolled],
        &[Effect::LookAtPreyUncontrolled],
    )],
    ..VAMP
};

/// "Sabbat: While Henri is in combat, you get +1 hand size. Black Hand."
/// Merged Dancin' Dana's (rules-qa 125.59: read live); Black Hand
/// generated.
pub static HENRI_LAVENANT: VampireDef = VampireDef {
    name: "Henri Lavenant",
    printed: &[own(Stat::HandSize, 1, &[R::HostInCombat])],
    ..VAMP
};

/// "Sabbat: After resolution of an action, you can move a combat card Henry
/// played during that action from your ash heap to the top of your
/// library." Any action he played a combat card in, a blocked one after its
/// combats; played as a combat card only (LSJ 20031221), canceled too
/// (Marthe Dizier's record); one card, once after the action (rules-qa
/// 16.1); from torpor too (D25).
pub static HENRY_TAYLOR: VampireDef = VampireDef {
    name: "Henry Taylor",
    abilities: &[ModeDef {
        terms: Some(Terms::ActionCombatPlayedAshCard),
        limit: Some(Limit::PerAction),
        ..mode_of(&[Window::ActionAfterResolution], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Sabbat: Ian may play cards that require a Discipline as though he has
/// the basic level of that Discipline. Each Master: Discipline card placed
/// on him gives him the superior level of that Discipline." A grant, not
/// the Discipline (LSJ 19980303): one requirement of a multi-Discipline card
/// at most, never with another grant (LSJ 20011217, 20020218), chosen over
/// an Infernal Familiar with no counter then (RTR 20020501), met for the
/// cards its card brings in (LSJ 20080205-2); a master: Discipline card on
/// him superior, read live.
pub static IAN_FORESTAL: VampireDef = VampireDef {
    name: "Ian Forestal",
    printed: &[
        own(Stat::PlaysMissingAsBasic, 1, &[]),
        own(Stat::MasterDisciplineSuperior, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Ignazio can enter combat with a vampire with capacity 6 or
/// less controlled by your predator or prey as a Ⓓ action. +1 strength."
/// Black Annis's filter (rules-qa 125.73): a ready vampire, capacity as his
/// controller reads it, re-read at resolution (125.182).
pub static IGNAZIO_GIOVANNI: VampireDef = VampireDef {
    name: "Ignazio Giovanni",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
        R::TargetVampire,
        R::TargetCapacityAtMost(6),
    ])],
    ..VAMP
};

// ---- Round 34: Black Hand and Camarilla Edition, Akram to Etrius -----------

/// "Camarilla primogen: Once each turn after completing combat, if Akram and
/// the opposing minion are still ready, Akram may burn 1 blood to begin
/// another combat with the opposing minion." Pocket Out of Time's new combat
/// (rules-qa 78.40): the first combat's "end and then" effects lost, unlocks
/// kept (LSJ 19980109, RTR 20020501); not with a combat queued (RTR
/// 20020501); each player's turn (ANK 20180719-4). Primogen generated.
pub static AKRAM: VampireDef = VampireDef {
    name: "Akram",
    abilities: &[COMBAT_AGAIN_ONCE_EACH_TURN],
    ..VAMP
};

/// "Once each turn after combat ends, … can burn 1 blood to start a new
/// combat with the opposing minion" (Akram, Jalal Sayad): "They work the
/// same as Psyche!" (ANK 20170905), after any combat of his, an action's
/// or not.
const COMBAT_AGAIN_ONCE_EACH_TURN: ModeDef = ability(
    &[Window::CombatWouldEnd],
    Actor::Host,
    &[
        R::HostInCombat,
        R::BothCombatantsReady,
        R::CombatWouldEnd,
        R::NoCombatQueued,
        R::HostBloodAtLeast(1),
    ],
    Limit::PerTurn,
    &[Effect::HostBurnBlood(1), Effect::QueueCombatWithOpponent],
);

/// "Camarilla primogen: +1 hunt." Every hunt of his, the blood from its
/// target (RTR 20030519, RTR 20180511). Primogen generated.
pub static AMADEO: VampireDef = VampireDef {
    name: "Amadeo",
    printed: &[own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Anatole is ready during your master phase, you may look at
/// the top 5 cards of your library and then shuffle the top 5 cards of your
/// library. +1 intercept." Once each master phase (rules-qa 6.6); fewer than
/// 5, those there are.
pub static ANATOLE: VampireDef = VampireDef {
    name: "Anatole, Prophet of Gehenna",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::LibraryAtLeast(1)],
        &[Effect::LookAtLibraryTop(5), Effect::ShuffleLibraryTop(5)],
    )],
    ..VAMP
};

/// "Sabbat: While Aristotle is ready, each Methuselah gets +1 hand size. +1
/// stealth." Every Methuselah, his own included, read live.
pub static ARISTOTLE_DE_LAURENT: VampireDef = VampireDef {
    name: "Aristotle de Laurent",
    printed: &[
        Printed {
            stat: Stat::EachMethuselahHandSize,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::One,
            requires: &[R::ThisVampireReady],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Bindusara can take an action to allow you to search your
/// library for an Arcane Library, Elder Library or Fragment of the Book of
/// Nod and put that card in play. (Pay cost as normal.) Shuffle your library
/// afterward. +1 bleed." Once each turn, whichever card, its requirements
/// ignored (ANK 20200810); a unique of his player's in play not offered
/// (rules-qa 7.1).
pub static BINDUSARA: VampireDef = VampireDef {
    name: "Bindusara, Historian of the Kindred",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::SearchPutInPlayPaid(&[
                    CardFilter::Named("Arcane Library"),
                    CardFilter::Named("Elder Library"),
                    CardFilter::Named("Fragment of the Book of Nod"),
                ]),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static BRYAN_VAN_DUESEN: VampireDef = VampireDef {
    name: "Bryan Van Duesen",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Detroit: Each round of combat, before range is
/// determined, Cailean can set the range for that round. If he does so, skip
/// the Determine Range step for that round." No other setter that round,
/// other pre-range effects still played (RTR 19970630, ANK 20180720); a
/// range set first prevails. Archbishop generated.
pub static CAILEAN: VampireDef = VampireDef {
    name: "Cailean",
    abilities: &[
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            Limit::PerRound,
            &[Effect::SetRange(Range::Close)],
        ),
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            Limit::PerRound,
            &[Effect::SetRange(Range::Long)],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 strength." Bishop generated.
pub static CALEBOS: VampireDef = VampireDef {
    name: "Calebos",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

// Charice Fontaigne, Daliyah, Dani ("Sabbat." / "Camarilla.") and The
// Colonel ("Sabbat: Black Hand.", generated) print no text.

/// "Sabbat: While Christanius is ready, your hand size is increased by 1."
/// Not in torpor (D25).
pub static CHRISTANIUS_LIONEL: VampireDef = VampireDef {
    name: "Christanius Lionel, The Mad Chronicler",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla Prince of Rome: Constanza gets +2 bleed when bleeding a
/// Methuselah who controls a ready Ventrue." The bled Methuselah as the
/// bleed resolves (rules-qa 50.3), read live. Prince generated.
pub static CONSTANZA_VINTI: VampireDef = VampireDef {
    name: "Constanza Vinti",
    printed: &[own(
        Stat::Bleed,
        2,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ventrue"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla: If Damaskenos becomes the Prince of Cairo, each ready Ministry
/// burns 1 blood. If he becomes the Malkavian Justicar, each ready Ministry
/// burns 2 blood." As he becomes the title's effective holder: gained
/// uncontested, or its contest resolved to him (rules-qa 76.3, rules-digest
/// §3.15); any Methuselah's ready Ministry (D11).
pub static DAMASKENOS: VampireDef = VampireDef {
    name: "Damaskenos, Herald of Leandro",
    riders: &[
        Rider {
            hook: Hook::HostGainsTitle(Title::Prince("Cairo")),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ReadyOfClanBurnBlood {
                clan: "Ministry",
                n: 1,
            }],
        },
        Rider {
            hook: Hook::HostGainsTitle(Title::Justicar("Malkavian")),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ReadyOfClanBurnBlood {
                clan: "Ministry",
                n: 2,
            }],
        },
    ],
    ..VAMP
};

/// "Sabbat: After Doctor Streck successfully bleeds, the target Methuselah
/// discards 1 card at random." For 1 or more, the bled Methuselah after
/// redirects (rules-qa 50.3), the card replaced at once.
pub static DOCTOR_STRECK: VampireDef = VampireDef {
    name: "Doctor Streck",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TargetSeatDiscardsAtRandom(1)],
    }],
    ..VAMP
};

/// "Advanced, Sabbat: During your unlock phase, you may burn a location you
/// control to gain X pool, where X is the cost of that location. [MERGED]
/// Anarch Baron of Paris." X its cost, blood or pool (LSJ 20061207), less
/// Therbold Realty's standing reduction (LSJ 20091124). Merged:
/// `DOMINIQUE_MERGED`.
pub static DOMINIQUE_ADV: VampireDef = VampireDef {
    name: "Dominique",
    adv: true,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::Controlled, R::TargetCard(CardFilter::Location)],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::GainPoolTargetCardCost, Effect::BurnTargetCard],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: As a Ⓓ action, Donatien may bleed any Methuselah who has
/// attempted an unsuccessful bleeding action since your last turn. +1
/// bleed." Blocked or failed, by any minion of that Methuselah's (LSJ
/// 19990427); never his own (LSJ 20030929); the prey through his normal
/// bleed.
pub static DONATIEN: VampireDef = VampireDef {
    name: "Donatien",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[
                R::NotSelf,
                R::NotPrey,
                R::TargetSeatFailedBleedSinceYourLastTurn,
            ],
        }),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Dublin: Any vampire blocking Dónal burns 1 blood
/// (before combat begins, if any)." At once on the block, combat or not; an
/// empty blocker still blocks and burns nothing (TOM 19951215-1, RTR
/// 19960530); an ally burns nothing. The G6 card: `DONAL_OCONNOR_G6`.
pub static DONAL_OCONNOR_G2: VampireDef = VampireDef {
    name: "Dónal O'Connor",
    group: Some(2),
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerBurnsBlood {
            n: 1,
            younger_only: false,
        }],
    }],
    ..VAMP
};

/// "Camarilla primogen: Elisabetta gets +1 bleed when bleeding a Methuselah
/// who controls a ready Ministry." Primogen generated.
pub static ELISABETTA_ROMANO: VampireDef = VampireDef {
    name: "Elisabetta Romano",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ministry"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla Tremere Inner Circle: Etrius may steal up to 3 blood from a
/// Tremere vampire as a +1 stealth Ⓓ action. +2 bleed." Any Methuselah's
/// Tremere, torpid too, never himself; the amount at resolution (rules-qa
/// 62.4).
pub static ETRIUS: VampireDef = VampireDef {
    name: "Etrius",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetClan("Tremere"),
                R::OtherThanActor,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodUpTo(3),
        ],
    )],
    ..VAMP
};

// ---- Round 34: Black Hand and Camarilla Edition, Makarios onward -----------
//
// Laurent de Valois ("Camarilla."), Mariano Pomposo ("Sabbat: Black Hand.",
// the trait generated) and Olivia ("Sabbat bishop.") print no text.

/// "Camarilla: As a Ⓓ action, Makarios can put a seduction counter on a
/// Ventrue or Brujah controlled by your prey. That vampire may burn the
/// seduction counter as an action. Makarios cannot be blocked by a vampire
/// with a seduction counter. +1 bleed." Ventrue and Brujah exactly, the
/// antitribu other clans; torpid too; more counters, no more effect (LSJ
/// 20070306); the burn an action of the seduced vampire's controller while
/// his text is in play; the bar read at each attempt (LSJ 20071021).
pub static MAKARIOS: VampireDef = VampireDef {
    name: "Makarios, The Seducer",
    printed: &[
        own(Stat::CannotBeBlockedBy, 1, &[R::OpponentSeduced]),
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::ControlledByPrey,
                    R::AnyOf(&[&[R::TargetClan("Ventrue")], &[R::TargetClan("Brujah")]]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::SeduceTarget,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::AnyMethuselahsMinion,
            &[R::ActorVampire, R::ActorSeduced],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnActorSeduction,
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Barcelona: +1 bleed."
pub static MARINO_REYMUNDO_VASQUEZ: VampireDef = VampireDef {
    name: "Marino Reymundo Vásquez",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: At long range, Mateusz's strikes inflict 1 less damage. +2
/// strength." The strike's amount, every bonus in, before prevention (LSJ
/// 20040518: "strike for N-1").
pub static MATEUSZ_GRYZBOWSKY: VampireDef = VampireDef {
    name: "Mateusz Gryzbowsky",
    printed: &[
        own(Stat::StrikeDamageLessAtLong, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat priscus: Matteus may burn 1 additional blood to play an action
/// card that requires an archbishop or cardinal. He may burn 1 blood to get
/// +1 intercept against an archbishop, cardinal or regent attempting a
/// political action." Once per card, offered even where he meets the
/// requirement (LSJ 20020223); burned as he plays the card, kept if it is
/// blocked or canceled (LSJ 20090722); the intercept several times an
/// action (ANK 20180307-2).
pub static MATTEUS_FLESH_SCULPTOR: VampireDef = VampireDef {
    name: "Matteus, Flesh Sculptor",
    plays_as_title: Some(super::PlaysAsTitle {
        classes: &[TitleClass::Archbishop, TitleClass::Cardinal],
        blood: 1,
    }),
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
            R::IsPolitical,
            R::ActingVampire,
            R::ActingTitleIn(&[
                TitleClass::Archbishop,
                TitleClass::Cardinal,
                TitleClass::Regent,
            ]),
        ],
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Sabbat: During a bleed action, Miguel can burn 1 blood to give another
/// acting Sabbat vampire you control +1 bleed." Once each action, before
/// resolution (ANK 20231124, LSJ 19970718), locked or in torpor (Paul
/// Forrest, ANK 20220705).
pub static MIGUEL_SANTO_DOMINGO: VampireDef = VampireDef {
    name: "Miguel Santo Domingo",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::IsBleed,
                R::OtherActingControlled,
                R::ActingVampire,
                R::ActingSectIn(&[Sect::Sabbat]),
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: Cards that require Celerity [cel] cost Miller one less
/// blood. +1 strength." Played using [cel] (rules-qa 38.4, 42.5).
pub static MILLER_DELMARDIGAN: VampireDef = VampireDef {
    name: "Miller Delmardigan, Teacher of Bahari",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("cel")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Blood hunts cannot be called on Muaziz. Muaziz gets +1
/// stealth on each of her actions." Not the Blood Hunt card (TOM
/// 19960604).
pub static MUAZIZ: VampireDef = VampireDef {
    name: "Muaziz, Archon of Ulugh Beg",
    printed: &[own(Stat::NoBloodHunt, 1, &[]), own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Sabbat: If Nahir is ready, you can use a master phase action and burn
/// 1 pool to put 1 research counter on her. You get +1 hand size for each
/// research counter on her. +1 bleed." Once per master phase action, the
/// hand size from torpor too (ANK 20191218).
pub static NAHIR: VampireDef = VampireDef {
    name: "Nahir",
    printed: &[
        Printed {
            stat: Stat::HandSize,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::ResearchCounters,
            requires: &[],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::MasterPhaseActionLeft, R::PoolAtLeast(1)],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::PayPool(1),
            Effect::HostResearchCounter,
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Nakova is burned in combat, the opposing minion
/// takes 4 damage (damage not preventable)." In the combat (LSJ 19980427),
/// aggravated under Dawn Operation (LSJ 19980413), none for a burn replaced
/// (LSJ 19980427), after an Amaranth's whole diablerie (LSJ 20020411).
pub static NAKOVA: VampireDef = VampireDef {
    name: "Nakova, Advocate of Golconda",
    printed: &[own(Stat::DamageToOpponentIfBurnedInCombat, 4, &[])],
    ..VAMP
};

/// "Sabbat: Black Hand vampires can steal Olga as a Ⓓ action that costs 1
/// pool." Another Methuselah's vampire with the trait, whatever its sect
/// (LSJ 20070322, ANK 20180807); for good, torpid too (rules-qa 122.122);
/// the pool paid as the action resolves (rules-qa 3.6).
pub static OLGA_TRIMINOV: VampireDef = VampireDef {
    name: "Olga Triminov",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorBlackHand, R::PoolAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::StealTargetVampire,
            ],
        )
    }],
    ..VAMP
};

// Piotr Andreikov and Roger Farnsworth ("Sabbat: Black Hand.", the trait
// generated), Raziya Samater and Regilio, The Seeker of Akhenaten
// ("Camarilla."), Sabrina and Sister Evelyn ("Sabbat.") print no text.

/// "Camarilla: As a Ⓓ action, Radeyah can enter combat with any Ministry
/// controlled by another Methuselah." Janni's shape: another Methuselah's
/// ready Ministry, directed (rules-qa 125.111, D12).
pub static RADEYAH: VampireDef = VampireDef {
    name: "Radeyah",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Ministry"),
    ])],
    ..VAMP
};

/// "Camarilla: Ranjan gets +1 bleed when bleeding a Methuselah who controls
/// a ready Brujah." The clan exactly, read as the bleed resolves.
pub static RANJAN_RISHI: VampireDef = VampireDef {
    name: "Ranjan Rishi, Camarilla Scholar",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Brujah"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla: Rebekka gets +1 stealth on each of her actions. Rebekka gets
/// +1 bleed when bleeding a Methuselah who controls a ready Malkavian."
pub static REBEKKA: VampireDef = VampireDef {
    name: "Rebekka, Chantry Elder of Munich",
    printed: &[
        own(Stat::Stealth, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Malkavian"],
                not: false,
            }],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: Damaging strikes made by Reverend Blackwood that require
/// Blood Sorcery [tha] inflict +1 damage." A strike card played using Blood
/// Sorcery (Ardan Lane's reading; rules-qa 38.4); none on a strike dealing
/// none (RTR 19960221), of the strike's kind (RTR 19970630).
pub static REVEREND_BLACKWOOD: VampireDef = VampireDef {
    name: "Reverend Blackwood",
    printed: &[own(
        Stat::StrikeDamage,
        1,
        &[R::PlayedRequiresDiscipline("tha")],
    )],
    ..VAMP
};

/// "Sabbat bishop: During your unlock phase, if another ready vampire you
/// control is a Regent, Rosa gains 1 blood. +1 bleed." Lucina's shape: the
/// effective title read as the gain resolves (rules-qa 6.1, 109.41), from
/// torpor too (D25).
pub static ROSA_MARTINEZ: VampireDef = VampireDef {
    name: "Rosa Martínez",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::ControlsReadyTitledOther(&[TitleClass::Regent])],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "+1 stealth during actions directed at a Methuselah (or a card they
/// control) controlling a ready bishop."
const SELA_STEALTH: Printed = own(
    Stat::Stealth,
    1,
    &[R::TargetSeatControlsReadyTitled(&[TitleClass::Bishop])],
);

/// "Sabbat Archbishop of Rome: Sela gets +1 stealth during actions directed
/// at a Methuselah (or a card they control) controlling a ready bishop."
/// Any of the action's targets (PIB 20150526, rules-qa 84.14); a bishop,
/// not an archbishop; read live. Merged: `SELA_MERGED`.
pub static SELA_ADV: VampireDef = VampireDef {
    name: "Sela",
    adv: true,
    printed: &[SELA_STEALTH],
    ..VAMP
};

/// "Camarilla: Sigrid gets +1 bleed when bleeding a Methuselah who controls
/// a ready Nosferatu."
pub static SIGRID_BEKKER: VampireDef = VampireDef {
    name: "Sigrid Bekker",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Nosferatu"],
            not: false,
        }],
    )],
    ..VAMP
};

// Thelonius and Tock ("Sabbat."), Wah Chun-Yuen ("Sabbat: Black Hand.",
// the trait generated) print no text.

/// "Sabbat. Black Hand: You may burn the Edge to give any Black Hand
/// vampire an optional manuever." Its controller holding the Edge (PIB
/// 20130306); any Methuselah's Black Hand vampire in a combat (D11), Soldat
/// in it or not, from torpor too (D25); the maneuver for any round of that
/// combat. Black Hand generated.
pub static SOLDAT: VampireDef = VampireDef {
    name: "Soldat",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetCombatant, R::TargetVampire, R::TargetBlackHand],
        ),
        ..mode_of(
            &[Window::CombatBeforeRange, Window::CombatDetermineRange],
            Actor::HostAnyCombat,
            &[R::HasEdge],
            &[Effect::BurnEdge, Effect::TargetCombatManeuver],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Athens: Once each turn, Spiridonas can burn X+2
/// blood to get +X bleed for the current action." His own bleed, after the
/// block attempts too (SFC 19960819), before resolution (Francisco Domingo
/// de Polonia's); once in each player's turn (ANK 20180719-4); X from 0.
pub static SPIRIDONAS: VampireDef = VampireDef {
    name: "Spiridonas",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(2)],
            &[
                Effect::ActorBurnsBloodXPlus(2),
                Effect::BleedModX { limited: false },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: If Jolán performs a successful recruit or employ action,
/// she can unlock during the next discard phase." That turn's (Antonio
/// Delgado's, rules-qa 69.9), once, while locked (48.7); her own action, a
/// fizzled one counting (56.1).
pub static SZECHENYI_JOLAN: VampireDef = VampireDef {
    name: "Szechenyi Jolán, Mother of Horrors",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorHiredByActionThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: Sébastien gets +1 stealth on recruit and employ actions.
/// [MERGED] He can steal an ally or retainer as a +1 stealth Ⓓ action."
/// Unmerged, the stealth only.
pub static SEBASTIEN_GOULET_ADV: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    adv: true,
    printed: &[SEBASTIEN_HIRE_STEALTH],
    ..VAMP
};

/// Merged: both cards' text (rulebook "Advanced"). The steal of another
/// Methuselah's ally or retainer (90.4), its requirements ignored (TOM
/// 19960226-1), Xipe Totec's two modes.
pub static SEBASTIEN_GOULET_MERGED: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    adv: true,
    printed: &[SEBASTIEN_COST_OFF, SEBASTIEN_HIRE_STEALTH],
    abilities: &[
        SEBASTIEN_BLEED,
        printed_action(
            target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetAlly,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
    ],
    ..VAMP
};

const SEBASTIEN_HIRE_STEALTH: Printed = own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]);

/// "Sabbat. Black Hand Seraph: Teresita gets +1 intercept against Camarilla
/// vampires." The acting vampire's sect read live (ANK 20190416). Black
/// Hand and Seraph generated.
pub static TERESITA: VampireDef = VampireDef {
    name: "Teresita, The Godmother",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Sabbat: Terrell can steal 1 blood from a younger vampire as a +1
/// stealth Ⓓ action." Apolonia Czarnecki's, at +1 stealth: any younger
/// vampire, in torpor or empty too (17.4), undirected on his own (D12).
pub static TERRELL_HARDING: VampireDef = VampireDef {
    name: "Terrell Harding",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If Vasilis is ready, all Giovanni get +1 bleed when bleeding
/// a Methuselah who controls a ready Brujah." Any Methuselah's Giovanni
/// (D11), the bleed's target as it resolves (D13).
pub static VASILIS: VampireDef = VampireDef {
    name: "Vasilis, The Traitor of Don Cruez",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::ActorClan("Giovanni"),
            R::TargetSeatControlsReadyClan {
                clans: &["Brujah"],
                not: false,
            },
        ],
    }],
    ..VAMP
};

/// "Camarilla: During your master phase, you may burn the Edge to gain 2
/// pool if Victoria is ready." Once in it, the Edge controlled (PIB
/// 20130306), locked or not (D28); no master phase action (D9).
pub static VICTORIA: VampireDef = VampireDef {
    name: "Victoria",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::HasEdge],
        &[Effect::BurnEdge, Effect::GainPool(2)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Virgil can steal a retainer as a Ⓓ action. He can steal
/// all of the life from a retainer attached to him as a +1 stealth action."
/// Another Methuselah's retainer (90.4), requirements ignored (TOM
/// 19960226-1); his own retainer's life, undirected, the retainer burned;
/// the two actions not cross-restrictive (LSJ 20100909).
pub static VIRGIL: VampireDef = VampireDef {
    name: "Virgil",
    abilities: &[
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::TargetOnActor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetRetainerLife,
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla Prince of Frankfurt: Volker cannot attempt to block
/// primogen." The acting vampire's effective title, read live (Mel's).
pub static VOLKER: VampireDef = VampireDef {
    name: "Volker, The Puppet Prince",
    printed: &[own(
        Stat::CannotBlock,
        1,
        &[R::OpponentTitleIn(&[TitleClass::Primogen])],
    )],
    ..VAMP
};

// Yasmin the Black ("Sabbat. Black Hand.", the trait generated) prints no
// text.

/// "Camarilla: Once each combat, Watenda can cancel the effect of a combat
/// card the opposing minion plays by burning an amount of blood equal to
/// the blood or pool cost of the card. If the card is a strike card, the
/// opposing minion chooses a new strike." The cost as that minion pays it,
/// modifications in (LSJ 20091124), pool in blood (LSJ 20071015-2); the
/// canceled card's own cost still paid; in his own combat only (ANK
/// 20221021), going to torpor too (LSJ 20021007); Asguresh's shape.
pub static WATENDA: VampireDef = VampireDef {
    name: "Watenda",
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[R::PlayedCombatByOpponent, R::HostBloodAtLeastPlayedCost],
            &[
                Effect::HostBurnBloodPlayedCost,
                Effect::CancelPlayed { refund: false },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Berlin: If Wilhelm's title is contested, the cost of
/// contesting is increased by 1 blood for the other vampire(s)." Each rival,
/// any Methuselah's, his own controller's too (rules-qa 3.1); from torpor
/// too (LSJ 20011022); title generated.
pub static WILHELM_WALDBURG: VampireDef = VampireDef {
    name: "Wilhelm Waldburg",
    printed: &[own(Stat::TitleRivalsContestToll, 1, &[])],
    ..VAMP
};

/// "Sabbat: Black Hand. Seraph. +1 bleed." Black Hand and Seraph
/// generated.
pub static YAZID_TAMARI: VampireDef = VampireDef {
    name: "Yazid Tamari",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Yazid Tamari (rulebook "Advanced"): the base card's +1 bleed, the
/// advanced card's +1 stealth on directed actions; Anarch (its [MERGED]
/// clause), Black Hand and Seraph (ANK 20180524).
pub static YAZID_TAMARI_MERGED: VampireDef = VampireDef {
    name: "Yazid Tamari",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, 1, &[R::ActionDirected]),
    ],
    ..VAMP
};

/// "Sabbat: Yitzak may lock a younger vampire as a Ⓓ action. If successful,
/// that vampire does not unlock as normal during his or her next unlock
/// phase." Any Methuselah's, torpid too (no "ready": Falhu, rules-qa
/// 124.81), a locked one a legal no-op lock that still skips (57.10);
/// younger read live (D30).
pub static YITZAK: VampireDef = VampireDef {
    name: "Yitzak",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::LockTargetsSkipUnlock,
        ],
    )],
    ..VAMP
};

const YONG_SUN_ASH_BLEED: Printed = Printed {
    stat: Stat::Bleed,
    n: 1,
    to: PrintedTo::Itself,
    per: Per::VampiresInTargetAsh,
    requires: &[],
};

/// "Advanced, Sabbat cardinal: Yong-Sun gets +X bleed, where X is the number
/// of vampires in the target Methuselah's ash heap." Crypt vampire cards,
/// each copy, imbued not, read live: a redirected bleed counts its new
/// target's; title generated.
pub static YONG_SUN_ADV: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    adv: true,
    printed: &[YONG_SUN_ASH_BLEED],
    ..VAMP
};

/// Merged Yong-Sun (rulebook "Advanced"): the base card's crypt burn, the
/// advanced card's ash bleed.
pub static YONG_SUN_MERGED: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    adv: true,
    printed: &[YONG_SUN_ASH_BLEED],
    abilities: &[YONG_SUN_CRYPT_BURN],
    ..VAMP
};

// Ingram Frizer ("Sabbat. Black Hand.", the trait generated), Itzahk
// Levine ("Camarilla."), Josef and Kurt Strauss ("Sabbat."), Judah
// ("Camarilla primogen.") and Kij Dansky ("Sabbat priscus.") print no text.

/// "Sabbat Archbishop of Miami: Imogen can exchange one random card from the
/// hand of your prey or predator for one library card from that
/// Methuselah's ash heap as a +1 stealth Ⓓ action." The Methuselah and the
/// ash card named as announced (D1; Lenelle's LSJ 20000222), library cards
/// only (LSJ 19990525); the hand card drawn at random as it resolves; the
/// named card gone, or the hand empty, nothing.
pub static IMOGEN: VampireDef = VampireDef {
    name: "Imogen",
    abilities: &[printed_action(
        target(
            TargetKind::Seat,
            &[R::TargetPredatorOrPrey, R::TargetAshHasLibraryCard],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::ExchangeRandomHandForNamedAsh,
        ],
    )],
    ..VAMP
};

/// "Sabbat. Black Hand Seraph: Once each round, Jalan may burn 1 blood to
/// treat aggravated damage as normal. He gets 1 optional press each
/// combat." Karsh's ability, for that round of combat; outside his combat
/// too, once per damaging effect (`Engine::damage_out_of_combat`; Konrad
/// Fleischer's template, owner, rules-qa 122.96); Black Hand and Seraph
/// generated.
pub static JALAN_AAJAV: VampireDef = VampireDef {
    name: "Jalan-Aajav",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::AggravatedAsNormal {
                lock: None,
                outside_combat: true,
            },
        ],
    )],
    ..VAMP
};

const JAN_HAND_SIZE: Printed = own(Stat::EachMethuselahHandSize, -1, &[R::ThisVampireReady]);

/// "Camarilla: While Jan is ready, every Methuselah's hand size is reduced
/// by 1. +1 bleed." His controller's too, read live (D13). Merged:
/// `JAN_PIETERZOON_MERGED`.
pub static JAN_PIETERZOON: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    printed: &[JAN_HAND_SIZE, own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Jan Pieterzoon (rulebook "Advanced"): the base card's hand size
/// and bleed, the advanced card's Gehenna cancel and "[MERGED] While Jan is
/// Independent or Anarch and there are any Gehenna cards in play, he gets
/// +3 votes"; Independent, the advanced card's sect (ANK 20180524).
pub static JAN_PIETERZOON_MERGED: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    adv: true,
    printed: &[
        JAN_HAND_SIZE,
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Votes,
            3,
            &[
                R::SourceSectIn(&[Sect::Independent, Sect::Anarch]),
                R::GehennaInPlay(1),
            ],
        ),
    ],
    abilities: &[JAN_GEHENNA_CANCEL],
    ..VAMP
};

/// "Camarilla Prince of Barcelona: Javier burns 1 less blood when rescuing
/// a vampire in torpor. +1 bleed." The action's cost, whoever pays it (PIB
/// 20110918, LSJ 20020304-2). Merged: `JAVIER_MONTOYA_MERGED`.
pub static JAVIER_MONTOYA_BASE: VampireDef = VampireDef {
    name: "Javier Montoya",
    printed: &[own(Stat::RescueDiscount, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Javier Montoya (rulebook "Advanced"): the base card's rescue
/// discount and bleed, the advanced card's Anarch unlock; "[MERGED] Baron
/// of Barcelona" generated over the base's prince title.
pub static JAVIER_MONTOYA_MERGED: VampireDef = VampireDef {
    name: "Javier Montoya",
    adv: true,
    printed: &[own(Stat::RescueDiscount, 1, &[]), own(Stat::Bleed, 1, &[])],
    abilities: &[JAVIER_UNLOCK],
    ..VAMP
};

/// "Sabbat: If Kazimir blocks, he gets 1 optional press during the
/// resulting combat. Black Hand. Seraph." Only the combat his block began
/// (rules-qa 122.74's "resulting combat"); Black Hand and Seraph generated.
pub static KAZIMIR_SAVOSTIN: VampireDef = VampireDef {
    name: "Kazimir Savostin",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::ActorBlockedThisCombat],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    ..VAMP
};

/// "Sabbat priscus: If Kendrick is ready during your master phase, you may
/// look at a card at random from your prey's hand. If it is a political
/// action card, your prey discards it." Once each master phase, no master
/// phase action spent; the prey draws back up (rules-qa 71.8).
pub static KENDRICK: VampireDef = VampireDef {
    name: "Kendrick",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady],
        &[Effect::LookAtRandomPreyHandCard {
            discard_if: Some(CardFilter::Type(CardType::PoliticalAction)),
        }],
    )],
    ..VAMP
};

/// "Camarilla Prince of Amsterdam: Klaus may cancel the effects of one of
/// your prey's hunting grounds." Each use of a prey's hunting ground's
/// ability, that use spent (rules-qa 126.108); from torpor too (LSJ
/// 20030819).
pub static KLAUS_VAN_DER_VEKEN: VampireDef = VampireDef {
    name: "Klaus van der Veken",
    printed: &[own(Stat::CancelsPreyHuntingGround, 1, &[])],
    ..VAMP
};

// ---- Round 35: Bloodlines and Final Nights, Blanche Hill to Hadrian Garrick
//
// Francesca Giovanni, George Frederick and Gloria Giovanni print no text;
// Harika Guljan ("Independent: Blood cursed.") a crypt trait only.

/// "Independent. 2 votes (titled): If Ezmerelda is ready during your unlock
/// phase, you can remove her from the game to gain 11 pool. +1 bleed."
/// Once in the phase (rules-qa 6.6), ready as used: not from torpor;
/// removed, then 11 pool (Philippe de Marseilles's). Title generated,
/// kept through a sect change (LSJ 20010714).
pub static EZMERELDA: VampireDef = VampireDef {
    name: "Ezmerelda",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::RemoveHostFromGame, Effect::GainPool(11)],
    )],
    ..VAMP
};

/// "Independent: Ferox can enter combat with a Nosferatu controlled by
/// another Methuselah as a Ⓓ action. Younger vampires must burn 1 blood to
/// attempt to block Ferox. Ferox cannot commit diablerie. Flight [FLIGHT]."
/// A ready Nosferatu (rules-qa 17.3); Mithras's toll (41.3, 42.4); Flight
/// generated. Merged: `FEROX_THE_ROCK_LORD_MERGED`.
pub static FEROX_THE_ROCK_LORD: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    printed: &[JULIUS_TOLL, own(Stat::CannotDiablerize, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Nosferatu"),
    ])],
    ..VAMP
};

/// Merged Ferox: the base card's Nosferatu rush, block toll and diablerie
/// bar, the advanced card's sorcery bar, and "[MERGED] Ferox gets +1
/// intercept when attempting to block directed actions."
pub static FEROX_THE_ROCK_LORD_MERGED: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    adv: true,
    printed: &[
        JULIUS_TOLL,
        FEROX_THE_ROCK_LORD_ADV.printed[0],
        FEROX_THE_ROCK_LORD_ADV.printed[1],
        own(Stat::CannotDiablerize, 1, &[]),
        own(Stat::Intercept, 1, &[R::ActionDirected]),
    ],
    abilities: FEROX_THE_ROCK_LORD.abilities,
    ..VAMP
};

/// "Independent: Fida'i do not unlock as normal. During your unlock phase,
/// any ready Banu Haqim you control with capacity 7 or more can burn 1
/// blood to unlock this Fida'i. Blood cursed. Non-unique." Once each unlock
/// phase per copy (rules-qa 6.6), offered while locked; the payer locked
/// or not (D28), its capacity read live (D30); Fida'i in torpor too (D25).
/// Blood cursed and non-unique generated.
pub static FIDAI: VampireDef = VampireDef {
    name: "Fida'i",
    printed: &[own(Stat::DoesNotUnlock, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::ActorReady,
                R::TargetClan("Banu Haqim"),
                R::TargetCapacityAtLeast(7),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostLocked],
            &[Effect::TargetBurnsBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Camarilla Tremere Slave: Fidus gets +1 stealth on undirected actions.
/// -1 strength. Flight [FLIGHT]." A card's undirected action too; slave
/// (rulebook "Slave"); Flight generated.
pub static FIDUS: VampireDef = VampireDef {
    name: "Fidus, The Shrunken Beast",
    printed: &[
        own(Stat::Stealth, 1, &[R::ActionUndirected]),
        own(Stat::Strength, -1, &[]),
    ],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Independent: Cards requiring Chimerstry [chi] cost Gabrin 1 fewer
/// blood. He can lock an ally or a younger vampire as a +1 stealth Ⓓ
/// action." The cards played using [chi] (rules-digest D29); any
/// Methuselah's ally or younger vampire, his own undirected (D12), locked or
/// in torpor too (Thomas Arturo's, rules-qa 112.27).
pub static GABRIN: VampireDef = VampireDef {
    name: "Gabrin",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("chi")],
    )],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::AllyOrYounger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: During your master phase, Gaspare can burn 2 blood to move
/// a vampire from your ash heap to the top of your crypt. +1 strength." No
/// master phase action, no action (LSJ 19970724); once in the phase
/// (rules-qa 6.6), in torpor too (D25); the vampire named as used (D1).
pub static GASPARE_GIOVANNI: VampireDef = VampireDef {
    name: "Gaspare Giovanni",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::OwnAshVampire),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::OwnAshVampire, R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2)],
        )
    }],
    ..VAMP
};

/// "Independent: Gaël can never have more than 1 intercept; any additional
/// intercept she gains is lost." Her own total, every source summed, at
/// most 1 (a joint attempt's partner's intercept still added).
pub static GAEL_PILET: VampireDef = VampireDef {
    name: "Gaël Pilet",
    printed: &[own(Stat::InterceptCap, 1, &[])],
    ..VAMP
};

/// "Independent: Gillespi gets +1 bleed against a Methuselah who controls a
/// ready Camarilla vampire." The bled Methuselah's, read live (Lille
/// Haake's, rules-qa 109.37).
pub static GILLESPI_GIOVANNI: VampireDef = VampireDef {
    name: "Gillespi Giovanni",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Camarilla,
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat priscus: Gisela can burn an uncontrolled minion in your prey's
/// uncontrolled region as a Ⓓ action that costs X blood, where X is the
/// amount of blood on that card, any blood on that card is returned to
/// your prey's pool." The card named by position as announced (D1), only
/// one she can pay for; X read as it resolves, grown unpayable a fizzle,
/// her blood paid as far as it goes (rules-qa 3.6, 117.1); X = 0
/// free (LSJ 20040608); to its owner's ash heap, not burned from play (LSJ
/// 20020208, LSJ 20060306). Priscus generated.
pub static GISELA_HARDEN: VampireDef = VampireDef {
    name: "Gisela Harden, The Winnower",
    abilities: &[ModeDef {
        requires: &[R::PreySlotAffordable],
        ..printed_action(
            target(TargetKind::Seat, &[R::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnNamedSlotForItsBlood,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat priscus: Gustav can remove a bishop's or archbishop's title as a
/// Ⓓ action. +1 bleed." Any Methuselah's bishop or archbishop, his own
/// undirected (D12), read live (re-checked at resolution); Sonja Blue's
/// removal. Priscus generated.
pub static GUSTAV_MALLENHOUS: VampireDef = VampireDef {
    name: "Gustav Mallenhous",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetTitleIn(&[TitleClass::Bishop, TitleClass::Archbishop]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetLosesTitle,
        ],
    )],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can move 1 blood from Haakon to
/// any Gangrel or Gangrel antitribu in your uncontrolled region. Haakon can
/// take an action to move 1 blood from the blood bank to any unlocked
/// vampire." The move once in the phase (rules-qa 6.6), from torpor too
/// (D25); the action at any Methuselah's unlocked vampire but himself,
/// directed at another's (D12), fizzling at one locked by resolution (ANK
/// 20210124).
pub static HAAKON_MORTENSEN: VampireDef = VampireDef {
    name: "Haakon Mortensen",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[R::AnyOf(&[
                    &[R::TargetClan("Gangrel")],
                    &[R::TargetClan("Gangrel antitribu")],
                ])],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToUncontrolledTarget(1)],
            )
        },
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::OtherThanActor, R::TargetUnlocked],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BloodToTarget(1),
            ],
        ),
    ],
    ..VAMP
};

/// "Independent: +1 strength."
pub static HADRIAN_GARRICK: VampireDef = VampireDef {
    name: "Hadrian Garrick",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

// Béatrice L'Angou, Celine Chevalier, Count Ormonde and Doris McMillon print
// no text.

/// "Independent: Once each turn, Blanche can unlock after successfully
/// hunting. Scarce." Any hunt, a card's too, at capacity too (rules-qa
/// 89.26); offered as the action ends, after its combats (Luke Fellows',
/// Eze's moment), once in each Methuselah's turn (ANK 20180719-4); scarce
/// generated (LSJ 20011015).
pub static BLANCHE_HILL: VampireDef = VampireDef {
    name: "Blanche Hill",
    printed: &[own(Stat::MayUnlockAfterSuccessfulHunt, 1, &[])],
    ..VAMP
};

/// "Independent: Carlotta can exchange one card from your hand for one
/// library card in your ash heap as a +1 stealth action that costs 1
/// blood." Lenelle's: both cards named as announced (LSJ 20000222, LSJ
/// 20011023), exchanged at resolution if both are still there.
pub static CARLOTTA_GIOVANNI: VampireDef = VampireDef {
    name: "Carlotta Giovanni",
    abilities: LENELLE.abilities,
    ..VAMP
};

/// "Independent: As Chas announces an action, any other Methuselah can
/// discard one master card as an out-of-turn master to have the action
/// fail. He gets +1 strength in combat with a titled vampire." Any action
/// of his; it fails, not canceled: he stays locked (LSJ 20020111); the
/// master discarded, not played: no Sudden Reversal (LSJ 20010523),
/// replaced at once; it counts as that Methuselah's out-of-turn master
/// (rules-qa 3.3). The title read live.
pub static CHAS_GIOVANNI_TELLO: VampireDef = VampireDef {
    name: "Chas Giovanni Tello",
    printed: &[own(Stat::Strength, 1, &[R::OpponentTitled])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::OtherMethuselahOfHost,
            &[R::ActingIsHost, R::OutOfTurnMasterLeft],
            &[Effect::SpendOutOfTurnMaster, Effect::ActionFails],
        )
    }],
    ..VAMP
};

/// "Sabbat: Cynthia gets +1 strength in combat with a Camarilla vampire.
/// Sterile." The sect read live; sterile generated.
pub static CYNTHIA_INGOLD: VampireDef = VampireDef {
    name: "Cynthia Ingold",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Independent: Céleste gets +1 bleed against Methuselahs who control a
/// ready Toreador. She gets -1 intercept during bleed actions." The bleed's
/// target as it resolves; "during bleed actions": any Methuselah's bleed
/// she attempts to block (Christine Boscacci's).
pub static CELESTE_THE_VOICE_OF_A_SECRET: VampireDef = VampireDef {
    name: "Céleste, The Voice of a Secret",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Toreador"],
                not: false,
            }],
        ),
        own(Stat::Intercept, -1, &[R::IsBleed]),
    ],
    ..VAMP
};

/// "Independent: Danny gets +1 strength in combat with a younger vampire."
/// Capacity read live (D30); an ally is no younger vampire.
pub static DANNY_LARKSHILL: VampireDef = VampireDef {
    name: "Danny Larkshill",
    printed: &[own(Stat::Strength, 1, &[R::OpponentYounger])],
    ..VAMP
};

/// "Independent: Darius can look at 1 random card from another Methuselah's
/// hand as a Ⓓ action; if it is an equipment or retainer card, put it on
/// Darius (ignore requirements and cost)." Never his controller's hand (TOM
/// 19960302); picked at random as it resolves (PIB 20120725); put on, not
/// equipped, its owner's still; one he cannot hold burned without cost to
/// its owner's ash heap (TOM 19950407, RTR 19970425); a retainer at its
/// basic version (RTR); its owner replaces it.
pub static DARIUS_STYX: VampireDef = VampireDef {
    name: "Darius Styx",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotSelf],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::RandomTargetHandCardOntoActor,
        ],
    )],
    ..VAMP
};

/// "Independent: Dedefra gets +1 strength in combat with a Camarilla
/// vampire." The sect read live.
pub static DEDEFRA: VampireDef = VampireDef {
    name: "Dedefra",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Independent: Delilah gets -1 intercept against older vampires." The
/// acting vampire's capacity, live (D30).
pub static DELILAH_MONROE: VampireDef = VampireDef {
    name: "Delilah Monroe",
    printed: &[own(Stat::Intercept, -1, &[R::OpponentOlder])],
    ..VAMP
};

/// "Sabbat: During your unlock phase, if Egothha is ready, your prey burns
/// the top card of his or her library, and if that card is a master card,
/// Egothha gains 1 blood." Mandatory (LSJ 20020325); ready read as it
/// resolves; the prey read then (rules-qa 124.42); by printed type.
pub static EGOTHHA: VampireDef = VampireDef {
    name: "Egothha",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::PreyBurnsLibraryTopHostGainsIf {
            of: CardType::Master,
            blood: 1,
        }],
    }],
    ..VAMP
};

/// Enzo Giovanni's block: Anneke's, during another Methuselah's vampire's
/// political action.
const ENZO_BLOCKS: Printed = own(Stat::BlocksAnyVampire, 1, &[R::IsPolitical]);

/// Enzo Giovanni's intercept: political actions of no prince, justicar or
/// Inner Circle member, the title read live.
const ENZO_INTERCEPT: Printed = own(
    Stat::Intercept,
    1,
    &[
        R::IsPolitical,
        R::OpponentTitleNotIn(&[
            TitleClass::Prince,
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ]),
    ],
);

/// "Independent: Enzo ignores the normal prey or predator restrictions for
/// blocking actions while a vampire controlled by another Methuselah is
/// performing a political action. He gets +1 intercept during political
/// actions not performed by a prince, justicar, or Inner Circle member."
/// Only who may block lifted (RTR 20020501, LSJ 20041203). Merged:
/// `ENZO_GIOVANNI_MERGED`.
pub static ENZO_GIOVANNI: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    printed: &[ENZO_BLOCKS, ENZO_INTERCEPT],
    ..VAMP
};

/// Merged Enzo: the base card's blocks and intercept, the advanced card's
/// polling votes, and "[MERGED] If a referendum fails, your prey burns 1
/// pool.": any referendum held and failed, never one canceled (rules-qa
/// 126.115, 125.79), the prey read then (124.42).
pub static ENZO_GIOVANNI_MERGED: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    adv: true,
    printed: &[ENZO_BLOCKS, ENZO_INTERCEPT],
    abilities: ENZO_GIOVANNI_ADV.abilities,
    riders: &[Rider {
        hook: Hook::AnyReferendumFailed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat: Erinyi gets -1 strength in combat with a Gangrel antitribu.
/// Flight [FLIGHT]." The clan read live; Flight generated.
pub static ERINYI: VampireDef = VampireDef {
    name: "Erinyi",
    printed: &[own(
        Stat::Strength,
        -1,
        &[R::OpponentClan("Gangrel antitribu")],
    )],
    ..VAMP
};

// ---- Round 35: Bloodlines and Final Nights, Kemintiri to Melek --------------
//
// Kervos, Max Lowell ("Sabbat."), Khalil Anvari, Lalitha, Mario Giovanni
// ("Independent.") print no text.

const KEMINTIRI_VS_VENTRUE: [Printed; 2] = [
    own(Stat::Bleed, 1, &[R::TargetSeatControlsClan(&["Ventrue"])]),
    own(
        Stat::Stealth,
        1,
        &[R::IsBleed, R::TargetSeatControlsClan(&["Ventrue"])],
    ),
];

const KEMINTIRI_RUSHES: [ModeDef; 2] = [
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Ventrue")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    },
    printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::NotControlled, R::ActorReady, R::TargetClan("Ventrue")],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    ),
];

/// "Independent: Kemintiri gets +1 bleed and +1 stealth when bleeding a
/// Methuselah who controls a Ventrue. Any Ventrue can enter combat with her
/// as a Ⓓ action. She can enter combat with a Ventrue as a +1 stealth Ⓓ
/// action." A torpid Ventrue counted (rules-qa 53.8), read as the bleed
/// resolves; another Methuselah's ready Ventrue, an action requiring a
/// Ventrue (LSJ 20080604). Merged: `KEMINTIRI_MERGED`.
pub static KEMINTIRI: VampireDef = VampireDef {
    name: "Kemintiri",
    printed: &KEMINTIRI_VS_VENTRUE,
    abilities: &KEMINTIRI_RUSHES,
    ..VAMP
};

/// Merged Kemintiri (rulebook "Advanced"; rules-qa 111.19): the base card's
/// Ventrue bleed, stealth and rushes, the advanced card's +1 stealth and Red
/// List, its [MERGED] 3 votes (`CryptCard::merged_title`) and plays: minion
/// cards she plays only (LSJ 20050721), as Karl Schrekt, Victor Gerard and
/// Gem Ghastly (without her Methuselah).
pub static KEMINTIRI_MERGED: VampireDef = VampireDef {
    name: "Kemintiri",
    adv: true,
    printed: &[
        own(Stat::Stealth, 1, &[]),
        KEMINTIRI_VS_VENTRUE[0],
        KEMINTIRI_VS_VENTRUE[1],
        own(Stat::PlaysAsCamarilla, 1, &[]),
        own(Stat::PlaysAsJusticar, 1, &[]),
    ],
    abilities: &KEMINTIRI_RUSHES,
    plays_as: Some(PlaysAs {
        clans: &["Ventrue"],
        methuselah: false,
    }),
    ..VAMP
};

/// "Independent. 2 votes (titled): +1 bleed." A personal title, kept
/// through a sect change (LSJ 20010714).
pub static KEPHAMOS: VampireDef = VampireDef {
    name: "Kephamos, High Priest of Marrakech",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Kay'tall gets +1 stealth during political actions.
/// Vampires with any corruption counters cannot cast votes or ballots
/// against referendums called by Khay'tall." Any Methuselah's vampire,
/// anyone's counters, read live: a counter gained after casting voids the
/// cast against (PIB 20141026-2).
pub static KHAYTALL: VampireDef = VampireDef {
    name: "Khay'tall, Snake of Eden",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsPolitical]),
        Printed {
            stat: Stat::NoVotesAgainst,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorVampire, R::ActorCorrupted],
        },
    ],
    ..VAMP
};

/// "Independent: Kostantin can steal an equipment as a +1 stealth Ⓓ
/// action." Not a second vehicle (rules-qa 17.4).
pub static KOSTANTIN: VampireDef = VampireDef {
    name: "Kostantin, Baro of the Caravan",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: Once each turn, if Krassimir is blocked, he can unlock and
/// end the action before block resolution. He cannot use cards requiring
/// Celerity [cel]. Scarce." Change of Target's end: reached resolution, NRA
/// (LSJ 20011202-2); each player's turn (ANK 20180719-4); a card's [cel]
/// mode only barred (LSJ 20050322-2). Scarce generated.
pub static KRASSIMIR: VampireDef = VampireDef {
    name: "Krassimir",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::ActionBlocked],
        Actor::Host,
        &[R::ActorActing],
        Limit::PerTurn,
        &[Effect::EndBlockedAction],
    )],
    ..VAMP
};

/// "Camarilla: You get 2 additional votes in referendums to call blood
/// hunts against Lithrac. Lithrac gets +1 stealth when taking an action to
/// enter combat with another minion." Ilyana Ravidovich's and Adhiambo's.
pub static LITHRAC: VampireDef = VampireDef {
    name: "Lithrac",
    printed: &[
        own(Stat::OwnerVotesInOwnBloodHunt, 2, &[]),
        own(Stat::Stealth, 1, &[R::ActionEntersCombat]),
    ],
    ..VAMP
};

/// "Camarilla Tremere Slave: Flight [FLIGHT]." (rules-qa 113.2.)
pub static LUMA: VampireDef = VampireDef {
    name: "Luma, Stone Beauty",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Independent: While Marianna is ready, any other Methuselah controlling
/// a ready Giovanni burns 1 pool during their unlock phase. She gets +1
/// strength in combat with a Giovanni." In each other Methuselah's unlock
/// phase, 1 pool whatever the number, both readies read as it resolves;
/// the clan named Giovanni (rules-qa 121.54).
pub static MARIANNA: VampireDef = VampireDef {
    name: "Marianna",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Giovanni")])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Others,
        requires: &[R::HostReady, R::ActiveControlsReadyClan(&["Giovanni"])],
        effects: &[Effect::BurnPool(1)],
    }],
    ..VAMP
};

/// "Independent: Once each round, Mary can burn 1 blood to make the damage
/// from her hand strikes aggravated that round. Infernal." Lady
/// Vadislava's (RTR 19960112). Infernal generated.
pub static MARY_THE_BLACK: VampireDef = VampireDef {
    name: "Mary the Black",
    abilities: LADY_VADISLAVA.abilities,
    ..VAMP
};

/// "Independent: While Matthias is ready, Baali and Ministries get -1 bleed
/// against you. Scarce. +1 intercept." Any Methuselah's, read as the bleed
/// resolves (Hektor's shape). Scarce generated.
pub static MATTHIAS: VampireDef = VampireDef {
    name: "Matthias",
    printed: &[
        own(Stat::Intercept, 1, &[]),
        Printed {
            stat: Stat::Bleed,
            n: -1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::AnyOf(&[&[R::ActorClan("Baali")], &[R::ActorClan("Ministry")]]),
                R::TargetIsSourceController,
            ],
        },
    ],
    ..VAMP
};

/// "Independent: Once each combat, Melek can strike: dodge. Blood cursed."
/// Blood cursed generated.
pub static MELEK: VampireDef = VampireDef {
    name: "Melek",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

// ---- Round 35: Bloodlines and Final Nights, Aabbt Kindred onward ------------
//
// Abd al-Rashid, Anwar and Badr al-Budur print only "Independent: Blood
// cursed." (generated).

/// "Independent: Aabbt Kindred cannot perform directed actions unless
/// Nefertiti is ready. Aabbt Kindred can prevent 1 damage each combat.
/// Non-unique." Any Methuselah's Nefertiti, a Spell of Life mummy named
/// Nefertiti too (LSJ 20070928-2); Lizette's prevention, once over the
/// combat (rules-qa 14.2). Non-unique generated.
pub static AABBT_KINDRED: VampireDef = VampireDef {
    name: "Aabbt Kindred",
    printed: &[own(
        Stat::NoDirectedActions,
        1,
        &[R::NoReadyNamed("Nefertiti")],
    )],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::DamagePending],
        Limit::PerCombat,
        &[Effect::Prevent(1)],
    )],
    ..VAMP
};

/// "Sabbat: When you play a card, you may draw its replacement from your
/// prey's library instead of your own. Put the card drawn face-up in front
/// of you. It is still considered to be in your hand, to be played or
/// discarded as normal." The played card's own replacement only, drawn
/// as it is played (LSJ 20011202, LSJ 20020718), in torpor too; the card
/// its owner's wherever it goes (RTR 19970425, LSJ 20060921;
/// `GameState::foreign`), face up (`Seat::face_up`).
pub static AGAITAS: VampireDef = VampireDef {
    name: "Agaitas, The Scholar of Antiquities",
    printed: &[own(Stat::ReplacesFromPrey, 1, &[])],
    ..VAMP
};

/// "Independent: Once each turn, Aisha can burn 1 blood to get +1
/// intercept for the current action." Andreas's: once in each Methuselah's
/// turn (ANK 20180719-4), on her own attempt while needed (D15).
pub static AISHA: VampireDef = VampireDef {
    name: "Aisha",
    abilities: ANDREAS_THE_BARD_OF_CRETE.abilities,
    ..VAMP
};

/// "Independent: Al-Ashrad can burn a location requiring a clan as a Ⓓ
/// action that costs 2 blood. Blood cursed. +1 bleed." Diego Giovanni's
/// action, a location printing a clan requirement, any Methuselah's:
/// directed at its controller, undirected at his own (D12). Merged:
/// `AL_ASHRAD_MERGED`.
pub static AL_ASHRAD_BASE: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[AL_ASHRAD_BURN],
    ..VAMP
};

const AL_ASHRAD_BURN: ModeDef = ModeDef {
    requires: &[R::ActorBloodAtLeast(2)],
    ..printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[
                R::TargetCard(CardFilter::Location),
                R::TargetCard(CardFilter::RequiresClan),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(2),
            Effect::BurnTargetCard,
        ],
    )
};

/// Merged Al-Ashrad (rulebook "Advanced"): the base card's location burn
/// and +1 bleed, the advanced card's first-round Blood Sorcery strikes and
/// "[MERGED] Banu Haqim Inner Circle: +1 bleed" (+2 in all); Camarilla,
/// the title generated.
pub static AL_ASHRAD_MERGED: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    adv: true,
    printed: &[
        own(Stat::Bleed, 2, &[]),
        own(Stat::FirstRoundSorceryStrikes, 1, &[]),
    ],
    abilities: &[AL_ASHRAD_BURN],
    ..VAMP
};

/// "Independent. 1 vote (titled): +1 bleed." His title and vote kept
/// through a sect change (LSJ 20010714), generated. Merged:
/// `AMBROGINO_GIOVANNI_MERGED`.
pub static AMBROGINO_GIOVANNI: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Ambrogino Giovanni (rulebook "Advanced": the base card's text
/// still applies, PIB 20130412): both cards' +1 bleed, the unlock-phase
/// trade, the [MERGED] +1 stealth; the base card's vote.
pub static AMBROGINO_GIOVANNI_MERGED: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    adv: true,
    printed: &[own(Stat::Bleed, 2, &[]), own(Stat::Stealth, 1, &[])],
    abilities: AMBROGINO_GIOVANNI_ADV.abilities,
    ..VAMP
};

/// "Independent. 2 votes (titled): Amisa can lock a vampire with capacity
/// 8 or more as a Ⓓ action." Any Methuselah's, in torpor too (no "ready",
/// rules-qa 124.81), its capacity read live (D30); a locked one a legal
/// no-op (57.10); undirected at her own (D12). Title generated (LSJ
/// 20010714).
pub static AMISA: VampireDef = VampireDef {
    name: "Amisa",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetCapacityAtLeast(8)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: Andrea gets +1 stealth during actions requiring
/// Necromancy [nec]." Allonzo Montoya's: an action card's mode or a
/// granted action requiring it.
pub static ANDREA_GIOVANNI: VampireDef = VampireDef {
    name: "Andrea Giovanni",
    printed: &[own(Stat::Stealth, 1, &[R::ActionRequiresDiscipline("nec")])],
    ..VAMP
};

/// "Camarilla: During your influence phase, Angela can lock to unlock
/// another vampire. She must burn 1 blood to attempt to block an older
/// vampire." Once in the phase (D7), from torpor too (LSJ 20011022), the
/// phase she is influenced out in too (RTR 20180303); any Methuselah's
/// vampire, an unlocked one a legal no-op (57.10). The toll: Evil
/// Jensen's (older by capacity, never an ally, D30).
pub static ANGELA_PRESTON: VampireDef = VampireDef {
    name: "Angela Preston",
    printed: &[own(Stat::BlockToll, 1, &[R::OpponentOlder])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::NotHost]),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[R::HostUnlocked],
            &[Effect::LockHost, Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat: Anisa can burn a vampire with a capacity less than 4
/// controlled by your predator or prey as a Ⓓ action that costs 1 pool."
/// Ready or in torpor, the capacity read live (D30); the pool paid as it
/// resolves (D20).
pub static ANISA_MARIANNA_LOPEZ: VampireDef = VampireDef {
    name: "Anisa Marianna Lopez",
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(1)],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::ControlledByPredatorOrPrey,
                    R::TargetCapacityAtMost(3),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::BurnTargetMinion,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Rescuing Ankla from torpor costs 2 fewer blood. He gets 1
/// optional press each combat." Mitchell's rescue cost, signed: read as
/// the rescue is announced and as it resolves (rules-qa 48.8), whoever
/// rescues him, never below 0.
pub static ANKLA_HOTEP: VampireDef = VampireDef {
    name: "Ankla Hotep",
    printed: &[
        own(Stat::RescueCost, -2, &[]),
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): If a vampire you control has been
/// burned since your last turn, Augustus can move that vampire from your
/// ash heap to the ready region (with no blood) as an action that costs 1
/// pool. +1 bleed." Burned from play while controlled (ANK 20210813)
/// since his Methuselah's last turn ended (LSJ 20020429, Ghost-Eater's),
/// named as announced (D1); the pool paid as it resolves (D20). Title
/// generated (LSJ 20010714).
pub static AUGUSTUS_GIOVANNI: VampireDef = VampireDef {
    name: "Augustus Giovanni",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        requires: &[
            R::PoolAtLeast(1),
            R::OwnAshBurnedVampire {
                superior: &[],
                yours_since_last_turn: true,
            },
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::AshVampireToReady,
            ],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Put 1 status counter on Aziz after a
/// vampire opposing him is burned in combat. He gets +1 vote for each
/// status counter on him. Blood cursed. +1 strength." Burned, not sent to
/// torpor nor the burn replaced (Nakova's, LSJ 19980427); Aziz gone in the
/// same event too (advanced rules §6.4.4). Title generated (LSJ 20010714).
pub static AZIZ_DAMMAR_OF_ISTANBUL: VampireDef = VampireDef {
    name: "Aziz, Dammar of Istanbul",
    printed: &[
        Printed {
            stat: Stat::Votes,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::Counters(MinionCounter::Status),
            requires: &[],
        },
        own(Stat::Strength, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::CombatOpponentBurned,
        scope: RiderScope::Every,
        requires: &[R::OpponentVampire],
        effects: &[Effect::HostCounter(MinionCounter::Status)],
    }],
    ..VAMP
};

/// "Independent: Once each combat, Bajazet can burn 1 blood to make the
/// damage from his hand strikes aggravated for the current round. Blood
/// cursed." Crossbreaker's, once over the combat (D32); before the strikes
/// resolve, after both are chosen too (RTR 19960112).
pub static BAJAZET_AL_NASIR: VampireDef = VampireDef {
    name: "Bajazet al-Nasir",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

// Isabel Giovanni ("Independent."), Juanita Santiago ("Sabbat: Sterile.")
// and Kanya Akhtar ("Independent: Blood cursed.") print no more text than
// their generated traits.

/// "Independent: While Angra is ready, your prey gets -1 hand size. During a
/// non-bleed action, he can burn the Edge to get +1 stealth. Infernal."
/// Tomaine's prey hand, read live, not in torpor (D25); the stealth on his
/// own action, when needed (Osric's; D15), any non-bleed action, an action
/// card's too (LSJ 20100527); the Edge his Methuselah's. Infernal
/// generated.
pub static HIGH_PRIEST_ANGRA_MAINYU: VampireDef = VampireDef {
    name: "High Priest Angra Mainyu",
    printed: &[own(Stat::PreyHandSize, -1, &[R::ThisVampireReady])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::ActorActing, R::NotBleed, R::HasEdge, R::StealthNeeded],
            &[Effect::BurnEdge, Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Howler gets 1 optional maneuver each combat. She cannot use
/// weapons. +1 strength. Sterile." She holds and equips weapons, never uses
/// them (LSJ 20100321): their strikes, abilities and passive effects
/// barred, their riders not (rules-qa 127.113, 127.17); a Ghoul Retainer on
/// her uses one (LSJ 20040607). Sterile generated.
pub static HOWLER: VampireDef = VampireDef {
    name: "Howler",
    printed: &[
        own(Stat::CannotUseWeapons, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Independent: If Huitzilopochtli is ready during your master phase, you
/// can burn 1 pool to get +1 master phase action. Infernal. +1 bleed."
/// Once each master phase (D7), ready only; the last pool payable (D3).
/// Infernal generated.
pub static HUITZILOPOCHTLI: VampireDef = VampireDef {
    name: "Huitzilopochtli",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::PoolAtLeast(1)],
        &[Effect::PayPool(1), Effect::GainMasterPhaseAction],
    )],
    ..VAMP
};

const HUSAMETTIN_BURNED: &[R] = &[R::ActorBurnedContracted, R::LibraryAtLeast(1)];
const HUSAMETTIN_SEARCH: &[Effect] = &[Effect::SearchDisciplineMasterOntoHost];

/// "Independent: After Husamettin burns a vampire with a contract on them,
/// you can search your library for a master Discipline card and put it on
/// him (shuffle afterward). Blood cursed." Monty Coven's burns, the contract
/// read as the victim burned; put, not played: one he can take (LSJ
/// 20040730); library only, not offered empty (rules-qa 122.213). Blood
/// cursed generated.
pub static HUSAMETTIN: VampireDef = VampireDef {
    name: "Husamettin",
    abilities: &[
        monty(
            &[Window::CombatEndOfRound],
            HUSAMETTIN_BURNED,
            HUSAMETTIN_SEARCH,
        ),
        monty(MONTY_BURNS, HUSAMETTIN_BURNED, HUSAMETTIN_SEARCH),
    ],
    ..VAMP
};

/// "Independent: If Intisar is ready and you have the Edge during your
/// unlock phase, you can give another Methuselah 1 pool to lock a minion
/// they control." One pool, one minion (LSJ 20010716); the Edge kept; any
/// minion of theirs, a locked one a legal no-op (rules-qa 16.4), in torpor
/// too; once each unlock phase (D7).
pub static INTISAR: VampireDef = VampireDef {
    name: "Intisar",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::NotControlled]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady, R::HasEdge, R::PoolAtLeast(1)],
            &[Effect::GivePoolToTargetController(1), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// Ivan Krenyenko's unlock-phase search.
const IVAN_SEARCH: ModeDef = mode_of(
    &[Window::UnlockPhaseOwn],
    Actor::Host,
    &[R::HostReady, R::LibraryAtLeast(1)],
    &[Effect::SearchLibraryToHand {
        filter: CardFilter::EquipmentWithout(&[Label::Location]),
        shown: true,
    }],
);

/// "Independent: If Ivan is ready during your unlock phase, you can search
/// your library for a non-location equipment card, reveal it and move it to
/// your hand. +1 strength." Once each unlock phase (D7), not with an empty
/// library (rules-qa 122.213). Merged: `IVAN_KRENYENKO_MERGED`.
pub static IVAN_KRENYENKO: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[IVAN_SEARCH],
    ..VAMP
};

/// Merged Ivan Krenyenko (rulebook "Advanced"): the base card's search and
/// +1 strength, the advanced card's discount and +1 bleed, the [MERGED] +1
/// strength (+2 in all).
pub static IVAN_KRENYENKO_MERGED: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    adv: true,
    printed: &[
        IVAN_DISCOUNT,
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    abilities: &[IVAN_SEARCH],
    ..VAMP
};

const JACK_ENTRY: &[Rider] = &[Rider {
    hook: Hook::EntersPlay,
    scope: RiderScope::Every,
    requires: &[],
    effects: &[Effect::EquipFromHandOnEntry(CardFilter::HasLabel(
        Label::Weapon,
    ))],
}];

/// "Independent: When you move Jack from your uncontrolled region to your
/// ready region, you may equip him with a weapon card from your hand (pay
/// the cost to equip as normal)." Out of the uncontrolled region only, not
/// a merge (LSJ 20051223); the weapon's requirements apply (LSJ
/// 20011214); not an equip action (LSJ 20080815); before any contest (LSJ
/// 20080526). Merged: `JACK_DAWSON_MERGED`.
pub static JACK_DAWSON: VampireDef = VampireDef {
    name: "Jack Dawson",
    riders: JACK_ENTRY,
    ..VAMP
};

/// Merged Jack Dawson (rulebook "Advanced"): both cards' text.
pub static JACK_DAWSON_MERGED: VampireDef = VampireDef {
    name: "Jack Dawson",
    adv: true,
    printed: JACK_DAWSON_ADV.printed,
    abilities: JACK_DAWSON_ADV.abilities,
    riders: JACK_ENTRY,
    ..VAMP
};

/// "Independent: Once each turn after combat ends, Jalal can burn 1 blood
/// to start a new combat with the opposing minion. Blood cursed." Akram's
/// (LSJ 19980109, RTR 20020501, ANK 20180719-4). Blood cursed generated.
pub static JALAL_SAYAD: VampireDef = VampireDef {
    name: "Jalal Sayad",
    abilities: &[COMBAT_AGAIN_ONCE_EACH_TURN],
    ..VAMP
};

/// "Independent: Joaquina gets +1 stealth during equip actions."
pub static JOAQUINA_AMAYA: VampireDef = VampireDef {
    name: "Joaquina Amaya",
    printed: &[own(Stat::Stealth, 1, &[R::IsEquipAction])],
    ..VAMP
};

/// "Sabbat: Jorge gets +1 bleed when bleeding a Methuselah who controls a
/// ready Sabbat vampire." The bled Methuselah, read live (D13).
pub static JORGE_DE_LA_MUERTE: VampireDef = VampireDef {
    name: "Jorge De La Muerte, The Agent",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Sabbat,
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat: Julian gets 1 optional press each combat."
pub static JULIAN_SANDERS: VampireDef = VampireDef {
    name: "Julian Sanders",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Independent: Kalinda can bleed with +1 bleed as a +1 stealth Ⓓ action
/// that costs 2 blood. Blood cursed." The Arcadian's bleed at 2 blood (a
/// bleed for every bleed reader); blood cursed generated.
pub static KALINDA_G2: VampireDef = VampireDef {
    name: "Kalinda",
    group: Some(2),
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[R::ActorBloodAtLeast(2)],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::PayBlood(2),
            Effect::AddStealth(1),
            bleed(1, false),
        ],
    )],
    ..VAMP
};

/// "Independent: Kanimana may put a research counter on herself as a +1
/// stealth action that costs 1 blood. While she is ready, your hand size is
/// +X, where X is the number of research counters on her. Scarce." Nahir's
/// counters; undirected; the hand size live, not in torpor (D25). Scarce
/// generated.
pub static KANIMANA_BELGHAZI: VampireDef = VampireDef {
    name: "Kanimana Belghazi",
    printed: &[Printed {
        stat: Stat::HandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::ResearchCounters,
        requires: &[R::ThisVampireReady],
    }],
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::HostResearchCounter,
            ],
        )
    }],
    ..VAMP
};

// Tansu Bekir ("Independent: Blood cursed.") and Vittorio Giovanni
// ("Independent.") print no more text than their generated traits.

/// "Independent. 2 votes (titled): You can burn 1 pool as you play an
/// out-of-turn master card to get +1 master phase action at the start of
/// your next master phase. Synesios cannot use cards requiring Celerity
/// [cel]. Scarce." Announced with the card, paid with its cost; a card
/// canceled as played buys nothing (rules-qa 127.206); never a second
/// out-of-turn master before that phase (ANK 20191004); a card's other
/// mode playable (LSJ 20050322-2). Title and scarce generated.
pub static SYNESIOS: VampireDef = VampireDef {
    name: "Synesios",
    printed: &[
        own(Stat::PoolForNextMasterAction, 1, &[]),
        own(Stat::CannotPlay, 1, &[R::PlayedRequiresDiscipline("cel")]),
    ],
    ..VAMP
};

const TARIQ_RUSH: ModeDef = enter_combat(&[R::NotControlled, R::ActorReady, R::TargetVampire]);

/// "Independent: While Tariq is controlled, he gets -4 capacity. He can
/// enter combat with a vampire as a Ⓓ action. Blood hunts cannot be called
/// on him." His capacity drained as he is controlled, before a merge (ANK
/// 20190522). Merged: `TARIQ_MERGED`.
pub static TARIQ_THE_SILENT: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    printed: &[own(Stat::Capacity, -4, &[]), own(Stat::NoBloodHunt, 1, &[])],
    abilities: &[TARIQ_RUSH],
    ..VAMP
};

/// Merged Tariq (rulebook "Advanced"): the base card's rush and blood hunt
/// bar, the advanced card's strike; "[MERGED] Independent: Tariq's capacity
/// is not reduced by his card text" (the sect generated).
pub static TARIQ_MERGED: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    adv: true,
    printed: &[own(Stat::NoBloodHunt, 1, &[])],
    abilities: &[TARIQ_RUSH, TARIQ_THE_SILENT_ADV.abilities[0]],
    ..VAMP
};

const TEGYRIUS_ALLEGIANCE: ModeDef = mode_of(
    &[Window::ActionDeclare],
    Actor::AnyMethuselahsMinion,
    &[R::HostReady, R::ActorVampire, R::ActorClan("Banu Haqim")],
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::AddStealth(1),
        Effect::ActorCounter(MinionCounter::Allegiance),
    ],
);

/// "Camarilla: If Tegyrius is ready, any Banu Haqim can put 1 allegiance
/// counter on themselves as a +1 stealth action. Any Banu Haqim with any
/// allegiance counters is considered Camarilla. Blood cursed. +1
/// strength." Any Methuselah's Banu Haqim, the action requiring the clan
/// (LSJ 20080604); the counters at work after he leaves (LSJ 20010616) and
/// through a change of sect (ANK 20180626-2), the latest sect override
/// governing (rules-qa 111.54). Blood cursed generated. Merged:
/// `TEGYRIUS_G2_MERGED`.
pub static TEGYRIUS_G2: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    group: Some(2),
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[TEGYRIUS_ALLEGIANCE],
    ..VAMP
};

/// Merged Tegyrius G2 (rulebook "Advanced"): the base card's grant and +1
/// strength, the advanced card's polling votes; the [MERGED] Justicar title
/// generated.
pub static TEGYRIUS_G2_MERGED: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    group: Some(2),
    printed: TEGYRIUS_G2.printed,
    abilities: &[TEGYRIUS_ALLEGIANCE, TEGYRIUS_ADV.abilities[0]],
    ..VAMP
};

/// The clan Theron's derangement counters make a vampire.
pub const DERANGED_CLAN: &str = "Malkavian antitribu";

/// "Sabbat: Theron can put 1 derangement counter on a vampire as a Ⓓ
/// action. If the number of derangement counters equals or exceeds the
/// vampire's capacity, that vampire is considered to be Malkavian
/// antitribu." Any Methuselah's vampire, torpid too; the capacity read live
/// (LSJ 20060209, PIB 20110918; `GameState::settle_counter_clans`), the
/// counters at work after he leaves (LSJ 20060209); a card's clan governs
/// (rules-qa 127.211); the clan only, not the sect.
pub static THERON: VampireDef = VampireDef {
    name: "Theron",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetCounter(MinionCounter::Derangement),
        ],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): Damage from Thetmes's hand strikes is
/// aggravated. Blood cursed." Title and curse generated.
pub static THETMES: VampireDef = VampireDef {
    name: "Thetmes, Caliph of Alamut",
    printed: &[own(Stat::AggravatedHandStrikes, 1, &[])],
    ..VAMP
};

/// "Sabbat: Thomas may search your library for a melee weapon and move it
/// to your hand as a +1 stealth action. Discard down to your hand size and
/// shuffle your library afterward." Cristos Mantigo's: not revealed, may
/// find nothing (rules-qa 111.44).
pub static THOMAS_STEED: VampireDef = VampireDef {
    name: "Thomas Steed, The Angry",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::MeleeWeapon,
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla Tremere Slave: Ublo-Satha may prevent 1 damage each combat.
/// Brujah get +1 bleed when bleeding Ublo-Satha's controller. Flight
/// [FLIGHT]." Lizette's prevention, once over the combat (rules-qa 14.2);
/// any Methuselah's Brujah, read against the bleed's target as it resolves,
/// from torpor too (Sir Ralph's). Slave, Flight generated.
pub static UBLO_SATHA: VampireDef = VampireDef {
    name: "Ublo-Satha",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::ActorClan("Brujah"), R::TargetIsSourceController],
    }],
    abilities: &[
        SLAVE_FIGHTS,
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: If a minion opposing Unre in combat is burned, put a trap
/// counter on her. Unre gets +1 intercept for each trap counter she has. +1
/// bleed." Burned, not sent to torpor nor the burn replaced; she gone in
/// the same event too (advanced rules §6.4.4). Bishop generated.
pub static UNRE: VampireDef = VampireDef {
    name: "Unre, Keeper of Golgotha",
    printed: &[
        Printed {
            stat: Stat::Intercept,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::Counters(MinionCounter::Trap),
            requires: &[],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::CombatOpponentBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostCounter(MinionCounter::Trap)],
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): If Ur-Shulgi is ready during your unlock
/// phase, you can search your library for a card named Tajdid, reveal it,
/// and move it to your hand. Blood cursed. +1 bleed." Once in the phase
/// (D7), ready only, not with an empty library (rules-qa 122.213), may
/// find nothing. Title and curse generated.
pub static UR_SHULGI: VampireDef = VampireDef {
    name: "Ur-Shulgi, The Shepherd",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::LibraryAtLeast(1)],
        &[Effect::SearchLibraryToHand {
            filter: CardFilter::Named("Tajdid"),
            shown: true,
        }],
    )],
    ..VAMP
};

/// "Independent: Vaclav gets +1 intercept against Gangrel." Adri's: the
/// acting minion's clan, read live; not Gangrel antitribu.
pub static VACLAV_PETALENGRO: VampireDef = VampireDef {
    name: "Vaclav Petalengro",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Gangrel")])],
    ..VAMP
};

/// "Sabbat: Wolf gets 1 optional press per combat, only usable to continue
/// combat, when in combat with a Tremere." Once over the combat (D32), the
/// opponent's clan read live; not a Tremere antitribu.
pub static WOLF_VALENTINE: VampireDef = VampireDef {
    name: "Wolf Valentine",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::NoContinuePress, R::OpponentClan("Tremere")],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    ..VAMP
};

/// "Independent: If Yusuf performs a successful action to equip with an
/// equipment requiring an Banu Haqim, he can unlock during the discard
/// phase. Blood cursed." Szechenyi Jolán's: that turn's discard phase,
/// once, while locked; a fizzled action counting (ANK 20220218); the
/// equipment printing the clan requirement.
pub static YUSUF: VampireDef = VampireDef {
    name: "Yusuf, Scribe of Alamut",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[
            R::HostLocked,
            R::ActorEquippedByActionThisTurn(CardFilter::Clan("Banu Haqim")),
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Independent: Zahir can search your library for a contract card, reveal
/// it, and move it to your hand as a +1 stealth action (shuffle and discard
/// down afterward). Blood cursed." Dominica's: the Contract-labelled cards.
pub static ZAHIR: VampireDef = VampireDef {
    name: "Zahir, Hand of the Silsila",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::HasLabel(Label::Contract),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

// Nepata, Paul DiCarlo, The Alpha ("Independent.") and Obsidian
// ("Independent: Flight [FLIGHT].") print no more text than their
// generated traits.

/// "Sabbat: Melisande gets an optional additional strike (limited) on the
/// first round of combat." Joaquin Murietta's: after the first strikes,
/// once in each combat's first round.
pub static MELISANDE: VampireDef = VampireDef {
    name: "Melisande",
    abilities: JOAQUIN_MURIETTA.abilities,
    ..VAMP
};

/// "Independent: Rescuing a vampire from torpor costs Miriam -1 blood.
/// During your unlock phase, you can move 1 blood from her to a ready
/// vampire. Scarce." The rescue's discount, whoever pays (PIB 20110918);
/// once in the phase (D7), from torpor too; any Methuselah's ready
/// vampire, herself a legal no-op. Scarce generated.
pub static MIRIAM_BENYONA: VampireDef = VampireDef {
    name: "Miriam Benyona",
    printed: &[own(Stat::RescueDiscount, 1, &[])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::ActorReady]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: -1 intercept."
pub static MUSE: VampireDef = VampireDef {
    name: "Muse",
    printed: &[own(Stat::Intercept, -1, &[])],
    ..VAMP
};

/// "Independent: +1 bleed."
pub static NATALIA: VampireDef = VampireDef {
    name: "Natalia",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

const NEFERTITI_CORRUPT: ModeDef = ModeDef {
    requires: &[R::ActorBloodAtLeast(1)],
    ..printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::ControlledByPrey],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::CorruptTargetMinion,
        ],
    )
};

/// "Independent: Nefertiti can put 1 corruption counter on a minion
/// controlled by your prey as a +1 stealth Ⓓ action that costs 1 blood. +1
/// bleed." Her controller's counter; any minion of the prey, read as it
/// resolves (rules-qa 124.42); the blood paid as it resolves (D20).
/// Merged: `NEFERTITI_MERGED`.
pub static NEFERTITI: VampireDef = VampireDef {
    name: "Nefertiti",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[NEFERTITI_CORRUPT],
    ..VAMP
};

/// Merged Nefertiti (rulebook "Advanced"): the base card's corruption and
/// +1 bleed, the advanced card's search, its "[MERGED] During your minion
/// phase, Nefertiti can unlock": once, from torpor too, while locked.
pub static NEFERTITI_MERGED: VampireDef = VampireDef {
    name: "Nefertiti",
    adv: true,
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        NEFERTITI_CORRUPT,
        NEFERTITI_SEARCH,
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[R::OwnMinionPhase, R::HostLocked],
                &[Effect::UnlockHost],
            )
        },
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): Nehsi gets 1 optional maneuver each
/// combat." Title generated, kept through a sect change (LSJ 20010714).
pub static NEHSI: VampireDef = VampireDef {
    name: "Nehsi",
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Sabbat: Nettie gets +1 stealth when employing retainers and recruiting
/// allies. Sterile." A card's recruit or employ too (Frau Schädel's).
/// Sterile generated.
pub static NETTIE_HALE: VampireDef = VampireDef {
    name: "Nettie Hale",
    printed: &[own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy])],
    ..VAMP
};

/// "Independent: As Parmenides enters play, your predator takes control of
/// him until your next unlock phase. Blood cursed. +1 strength." Before any
/// contest (LSJ 20010623); back as his giver's unlock phase begins,
/// unlocking as normal (LSJ 20010622); a second one in a turn breaks the
/// predator's hold on the first, his owner burning one of the two and
/// keeping the other (owner 2026-11-20: LSJ 20030304, 20030305 over LSJ
/// 20010623-2); his owner ousted, the predator's for good (LSJ 20021111); a
/// contest breaks the hold (advanced rules §6.4.1). Blood cursed generated.
pub static PARMENIDES: VampireDef = VampireDef {
    name: "Parmenides",
    printed: &[own(Stat::Strength, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ToPredatorUntilYourUnlock],
    }],
    ..VAMP
};

/// "Independent: Blood cursed. +1 strength."
pub static PARNASSUS: VampireDef = VampireDef {
    name: "Parnassus",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Pochtli can move up to two library cards from your ash
/// heap to your library as a +1 stealth action (shuffle afterward)." The
/// cards named as the action is declared (LSJ 20010627), none to two, a
/// name again only for another copy; one gone by resolution skipped; the
/// library shuffled in every case; not offered with an empty ash heap.
pub static POCHTLI: VampireDef = VampireDef {
    name: "Pochtli",
    abilities: &[ModeDef {
        requires: &[R::AshNotEmpty],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::NamedAshCardsToLibraryShuffled(2),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat Tremere antitribu Slave: Pugfar can burn one blood to give a
/// Tremere antitribu you control a press. Flight [FLIGHT]." In the press
/// step (PIB 20150121), as often as he pays (no "once": rules-qa 79.3),
/// from torpor too. Slave, Flight generated.
pub static PUGFAR: VampireDef = VampireDef {
    name: "Pugfar",
    abilities: &[
        SLAVE_FIGHTS,
        mode_of(
            &[Window::CombatPress],
            Actor::ForOwnCombatant,
            &[R::HostBloodAtLeast(1), R::ActorClan("Tremere antitribu")],
            &[Effect::HostBurnBlood(1), Effect::Press],
        ),
    ],
    ..VAMP
};

/// "Independent: Qadir can change his clan to any other clan as a +1
/// stealth action that costs 1 blood. Blood cursed. +1 bleed." The clan
/// named as the action is declared (D1), any but his own; for good, as
/// Barbaro's (rules-qa 84.34), a card's clan override still over it; the
/// blood paid as it resolves. Blood cursed generated.
pub static QADIR_UL_GHANI: VampireDef = VampireDef {
    name: "Qadir ul-Ghani",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::ActorBecomesNamedClan,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: If Qufur is burned from play, you can move him from your
/// ash heap to your uncontrolled region during your next influence phase."
/// Burned from play while controlled (ANK 20210813), any way; his owner's
/// first influence phase after (`GameState::ash_returns`), once, no
/// transfer spent; back as a new card with no counters (LSJ 20040130).
pub static QUFUR_AM_HERU: VampireDef = VampireDef {
    name: "Qufur am-Heru",
    printed: &[own(Stat::ReturnsFromAshNextInfluence, 1, &[])],
    ..VAMP
};

// Rudolfo Giovanni, Sarisha Veliku and Sir Marriot D'Urban ("Independent.")
// print no text.

/// "Independent: Once each action, Raful can burn a blood to get +1
/// stealth. Scarce." When needed (rules-qa 3.2), his own action; scarce
/// generated.
pub static RAFUL_AL_ZARQA: VampireDef = VampireDef {
    name: "Raful al-Zarqa",
    abilities: &[STEALTH_FOR_BLOOD],
    ..VAMP
};

/// "Independent: If Reg performs a successful equip action, you may move
/// the equipment to any ready minion you control. +1 bleed." After
/// resolution (LSJ 20020211), the equipment he got this action, equipped
/// or taken, all of it to one minion able to hold it all (LSJ 20050217,
/// LSJ 20090622); not the Eye of Hazimel nor a location (LSJ 20020211, LSJ
/// 20060221); a move, no equip.
pub static REG_DRISCOLL: VampireDef = VampireDef {
    name: "Reg Driscoll",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorReady,
                R::NotHost,
                R::TargetHoldsActionEquipment,
            ],
        ),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::IsEquipAction,
                R::ActingGotEquipment,
            ],
            &[Effect::ActionEquipmentToTarget],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Allies and retainers cost Regina 1
/// fewer blood or pool." Sébastien Goulet's, however she plays them
/// (rules-qa 36.5, 109.46); the title kept through a sect change (LSJ
/// 20010714), generated.
pub static REGINA_GIOVANNI: VampireDef = VampireDef {
    name: "Regina Giovanni, The Right Hand of Augustus",
    printed: &[SEBASTIEN_COST_OFF],
    ..VAMP
};

/// "Camarilla: Blood hunts cannot be called on Samat." Any blood hunt
/// referendum (rules-qa 64.1, 116.88); not the Blood Hunt card (126.135);
/// "Archon" his name only.
pub static SAMAT_RAMAL_RA: VampireDef = VampireDef {
    name: "Samat Ramal-Ra, Archon",
    printed: &[own(Stat::NoBloodHunt, 1, &[])],
    ..VAMP
};

/// "Independent: Once each turn, you can gain 1 pool after Saqqaf performs
/// a successful action requiring Serpentis [ser]." Maureen's shape: a
/// fizzle counts (ANK 20220218), once in each Methuselah's turn (ANK
/// 20180719-4), "requiring Serpentis" as Amenophobis reads it (125.22).
pub static SAQQAF: VampireDef = VampireDef {
    name: "Saqqaf, Keeper of the Grand Temple of Set",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresDiscipline("ser"),
            ],
            &[Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Independent: After Sargon performs a successful action, you gain the
/// Edge. Infernal. +1 strength." The gain made optional (2023-03-06 Baali
/// and Daughters POD, Black Chantry: "Sargon: Gaining the Edge is now
/// optional."; KRCG's text predates it). After resolution, a political
/// action's after its referendum (LSJ 20011222, ANK 20221028-2); a fizzle
/// too (ANK 20220218). Infernal generated.
pub static SARGON: VampireDef = VampireDef {
    name: "Sargon",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::ActionSuccessful],
            &[Effect::GainEdgeAsPlayed],
        )
    }],
    ..VAMP
};

const SARRASINE_EDGE_MPA: ModeDef = mode_of(
    &[Window::MasterPhase],
    Actor::Host,
    &[R::HostReady, R::HasEdge],
    &[Effect::BurnEdge, Effect::GainMasterPhaseAction],
);

/// "Independent: If Sarrasine is ready during your master phase, you can
/// burn the Edge to get +1 master phase action." Isanwayen's shape, once
/// each master phase (rules-qa 6.6). Merged: `SARRASINE_MERGED`.
pub static SARRASINE: VampireDef = VampireDef {
    name: "Sarrasine",
    abilities: &[SARRASINE_EDGE_MPA],
    ..VAMP
};

/// Merged Sarrasine (rulebook "Advanced"): the base card's Edge for a
/// master phase action, the advanced card's "[MERGED] If Sarrasine is
/// ready during your unlock phase, you can put 1 corruption counter on a
/// minion controlled by your prey." Once each unlock phase, any minion of
/// the prey, no steal following (ANK 20200925, ANK 20211105); Camarilla,
/// an anarch token burned (ANK 20180524).
pub static SARRASINE_MERGED: VampireDef = VampireDef {
    name: "Sarrasine",
    adv: true,
    abilities: &[
        SARRASINE_EDGE_MPA,
        ModeDef {
            target: target(TargetKind::Minion, &[R::ControlledByPrey]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostReady],
                &[Effect::CorruptTargetMinion],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla Tremere Slave: Flight [FLIGHT]." Rusticus's: the slave's
/// fight for its Tremere master (rules-qa 113.2); Flight generated.
pub static SAXUM: VampireDef = VampireDef {
    name: "Saxum, Master of Slaves",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Sabbat: +1 bleed. Sterile." Sterile generated.
pub static THE_SIAMESE: VampireDef = VampireDef {
    name: "Siamese, The",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Silvia gets 1 optional press each combat. +1 strength."
pub static SILVIA_GIOVANNI: VampireDef = VampireDef {
    name: "Silvia Giovanni",
    printed: &[own(Stat::CombatPress, 1, &[]), own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: +1 stealth."
pub static SPIDER_KILLER: VampireDef = VampireDef {
    name: "Spider-Killer",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: During the polling step of a political action, Stefano
/// can burn 1 blood to get +1 vote." Danielle Diron's on political
/// referendums only: once a referendum, locked too (ANK 20220705); never
/// on an automatic pass (PIB 20150105).
pub static STEFANO_GIOVANNI: VampireDef = VampireDef {
    name: "Stefano Giovanni",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): You can gain 1 pool after resolution of
/// any successful action to recruit a mummy ally. During your unlock
/// phase, you can move 1 blood between Sutekh and another Ministry you
/// control. +1 bleed." Any Methuselah's recruit, a fizzle too (ANK
/// 20220218), once each action (Amenophobis's, rules-qa 111.43); one move
/// each unlock phase, either way (Sri Sansa's, 41.8), in torpor too,
/// excess blood draining (125.185); title generated (LSJ 20010714).
pub static SUTEKH: VampireDef = VampireDef {
    name: "Sutekh, The Dark God",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        ability(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActionSuccessful, R::RecruitingSubtype(&[Label::Mummy])],
            Limit::PerAction,
            &[Effect::GainPool(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::NotHost,
                    R::TargetVampire,
                    R::TargetClan("Ministry"),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::NotHost,
                    R::TargetVampire,
                    R::TargetClan("Ministry"),
                    R::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[],
                &[Effect::TargetBloodToHost(1)],
            )
        },
    ],
    ..VAMP
};

// ---- Round 36: the 1994–2000 sets, Aaron Duggan to Zachary -----------------

// Aaron Duggan, Cameron's Toady, Billy, Caliban, Claven, Darrell Boyce,
// Consul, Dodd, Evangeline, Frederick the Weak, Gerard, Guido Lucciano,
// Horatio, Ingrid Russo, Jacob Bragg, Juan Cali, Lolita Houston, Marlene, The
// Infernalist, Nigel the Shunned, Ox, Viceroy of the Hollows, Sadie, Shannon
// Price, the Whisperer, Terrence, Tommy, Vanessa, Victor Revell, Loyalist,
// Victor Tolliver, Wendy Wade, Wren, Yorik and Zachary ("Sabbat.") and Caitlin
// ("Sabbat bishop.", generated) print no other text.

/// "Sabbat bishop: Amelia can enter combat with a vampire with capacity 3
/// or less as a +1 stealth Ⓓ action." Roxanne's on any other Methuselah's
/// ready vampire (rules-qa 17.3), the capacity read again at resolution.
/// Bishop generated.
pub static AMELIA: VampireDef = VampireDef {
    name: "Amelia",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::NotControlled,
                R::ActorReady,
                R::TargetVampire,
                R::TargetCapacityAtMost(3),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Sabbat: After Angela is burned in combat, burn 2 pool." Mr. Noir's
/// reading (rules-qa 124.145): burned while a combatant, whatever burns her;
/// her controller as she burns.
pub static ANGELA_DECKER: VampireDef = VampireDef {
    name: "Angela Decker",
    printed: &[own(Stat::ControllerBurnsPoolIfBurnedInCombat, 2, &[])],
    ..VAMP
};

/// "Sabbat: +1 intercept."
pub static ANTON: VampireDef = VampireDef {
    name: "Anton",
    printed: IAGO_CASTILLE.printed,
    ..VAMP
};

/// "Sabbat: Aurora can strike: 1R damage." Any round, either range, no
/// limit (Laika's without the blood).
pub static AURORA_VAN_BRANDE: VampireDef = VampireDef {
    name: "Aurora Van Brande, Paladin",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..VAMP
};

/// "Sabbat: Older vampires get +1 strength in combat with Basil." The
/// opposing vampire of higher capacity, read live; never an ally.
pub static BASIL: VampireDef = VampireDef {
    name: "Basil",
    printed: &[Printed {
        stat: Stat::Strength,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static BLAISE: VampireDef = VampireDef {
    name: "Blaise",
    printed: CALEBOS.printed,
    ..VAMP
};

/// "Sabbat priscus: Once each combat, Bronwen can strike: dodge." Chosen as
/// the strike (rules-qa 14.2). Priscus generated.
pub static BRONWEN: VampireDef = VampireDef {
    name: "Bronwen",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "Sabbat bishop: If Cicatriz is ready during your discard phase, you get
/// an additional discard phase action." Ulugh Beg's (rules-qa 125.228).
/// Bishop generated.
pub static CICATRIZ: VampireDef = VampireDef {
    name: "Cicatriz",
    printed: ULUGH_BEG.printed,
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static CORINE_MARCON: VampireDef = VampireDef {
    name: "Corine Marcón",
    printed: CALEBOS.printed,
    ..VAMP
};

/// "Sabbat: As a Ⓓ action, Dominique may put a vandal counter on a
/// location. If a location has a number of vandal counters equal to its
/// cost (or 1 vandal counter if it has no cost), burn it." Any Methuselah's
/// location, a locquipment too, her own undirected (Karmenita's); its cost
/// Therbold Realty's reduction counted (rules-qa 126.7), read live while she
/// is in play (LSJ 20001118). Merged: `DOMINIQUE_MERGED`.
pub static DOMINIQUE: VampireDef = VampireDef {
    name: "Dominique",
    printed: &[own(Stat::VandalBurns, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Card, &[R::TargetCard(CardFilter::Location)]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::VandalCounterOnTargetCard,
        ],
    )],
    ..VAMP
};

/// Merged Dominique (rulebook "Advanced"): the base card's vandal action
/// and burn, the advanced card's unlock-phase burn for pool; Anarch Baron of
/// Paris, the [MERGED] title (`CryptCard::merged_title`).
pub static DOMINIQUE_MERGED: VampireDef = VampireDef {
    name: "Dominique",
    adv: true,
    printed: DOMINIQUE.printed,
    abilities: &[DOMINIQUE.abilities[0], DOMINIQUE_ADV.abilities[0]],
    ..VAMP
};

/// "Sabbat: Dragos does not burn blood to pay the cost of combat cards he
/// plays." Helena's waiver on a card played as a combat card (Adana's,
/// rules-qa 62.2), any X; never a "burn blood" effect of the card's text
/// (LSJ 20090107, ANK 20210226).
pub static DRAGOS: VampireDef = VampireDef {
    name: "Dragos",
    printed: &[own(Stat::BloodCostOff, i8::MAX, &[R::PlayedAsCombat])],
    ..VAMP
};

/// "Sabbat: +1 bleed." Merged: `DYLAN_MERGED`.
pub static DYLAN: VampireDef = VampireDef {
    name: "Dylan",
    printed: RODOLFO.printed,
    ..VAMP
};

/// Merged Dylan (rulebook "Advanced"): the base card's +1 bleed, the
/// advanced card's stealth on bleeds and +1 strength; Red List and infernal
/// generated.
pub static DYLAN_MERGED: VampireDef = VampireDef {
    name: "Dylan",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, 1, &[R::IsBleed]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: Ellen can enter combat with any locked minion controlled
/// by your predator or prey as a Ⓓ action." Glycon's on Ebanezer's
/// neighbours, re-checked as it resolves: unlocked by then, a fizzle (ANK
/// 20210124). Bishop generated.
pub static ELLEN_FENCE: VampireDef = VampireDef {
    name: "Ellen Fence, the Tracker",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
        R::TargetLocked,
    ])],
    ..VAMP
};

/// "Sabbat: Any Gangrel antitribu can enter combat with Huang as a Ⓓ
/// action." Margarite's: another Methuselah's Gangrel antitribu, an action
/// requiring one (LSJ 20080604), Huang ready (rules-qa 122.118).
pub static HUANG_BLOOD_CULTIST: VampireDef = VampireDef {
    name: "Huang, Blood Cultist",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Gangrel antitribu")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Hugo gets -1 intercept against Lasombra and Tzimisce." Richard
/// Tauber's (rules-qa 80.2).
pub static HUGO: VampireDef = VampireDef {
    name: "Hugo",
    printed: RICHARD_TAUBER.printed,
    ..VAMP
};

/// "Sabbat: If Idalia performs a successful equip action, she can unlock
/// during the next discard phase." Szechenyi Jolán's: that turn's discard
/// phase, once, while locked (rules-qa 69.9, 48.7); any equip action of
/// hers, a fizzle counting (56.1, 127.233).
pub static IDALIA: VampireDef = VampireDef {
    name: "Idalia, Prophet of Guadalajara",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorEquipActionThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: During the first round of each combat, Jacko gets 1 optional
/// additional strike not counting against the limit." Joaquin Murietta's,
/// unlimited as Chun Hei's.
pub static JACKO: VampireDef = VampireDef {
    name: "Jacko",
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: false,
        }],
    )],
    ..VAMP
};

/// "Once each combat, Lambach can burn 1 blood to make the damage from his
/// hand strikes aggravated for the current round": Bajazet's (RTR 19960112).
const LAMBACH_AGGRAVATES: ModeDef = ability(
    &[Window::CombatUntimed],
    Actor::Host,
    &[R::HostBloodAtLeast(1)],
    Limit::PerCombat,
    &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
);

/// "[MERGED] Lambach can unlock after successfully performing an action to
/// put a vampire in play": Keegan's after-resolution unlock (a fizzle
/// counting, ANK 20220218), on the actions the Sterile trait bars.
const LAMBACH_UNLOCK: ModeDef = mode_of(
    &[Window::ActionAfterResolution],
    Actor::Host,
    &[
        R::ActorActing,
        R::ActionSuccessful,
        R::ActionPutsVampireInPlay,
        R::HostLocked,
    ],
    &[Effect::UnlockActor],
);

/// "Sabbat cardinal: Once each combat, Lambach can burn 1 blood to make the
/// damage from his hand strikes aggravated for the current round. +1
/// strength." Cardinal generated. Merged: `LAMBACH_MERGED`.
pub static LAMBACH: VampireDef = VampireDef {
    name: "Lambach",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[LAMBACH_AGGRAVATES],
    ..VAMP
};

/// Merged Lambach (rulebook "Advanced"): the base card's aggravation and
/// strength, the advanced card's Eye search and its [MERGED] unlock;
/// Independent with 2 votes, the advanced card's (ANK 20180524).
pub static LAMBACH_MERGED: VampireDef = VampireDef {
    name: "Lambach",
    adv: true,
    printed: LAMBACH.printed,
    abilities: &[LAMBACH_ADV.abilities[0], LAMBACH_AGGRAVATES, LAMBACH_UNLOCK],
    ..VAMP
};

/// "Sabbat: Allies and retainers requiring a Tzimisce or Vicissitude [vic]
/// cost the Tailor -1 blood or pool. +1 bleed." Dr. Oliver Genet's shape,
/// one reduction even with both; however it is put in play (ANK 20210913).
pub static LITTLE_TAILOR_OF_PRAGUE: VampireDef = VampireDef {
    name: "Little Tailor of Prague",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[
                R::PlayedCard(CardFilter::AllyOrRetainer),
                R::AnyOf(&[
                    &[R::PlayedCard(CardFilter::Clan("Tzimisce"))],
                    &[R::PlayedRequiresDiscipline("vic")],
                ]),
            ],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Luther gets +1 bleed when bleeding a Methuselah who controls a
/// ready Pander." The bled Methuselah as the bleed resolves (rules-qa 50.3).
pub static LUTHER: VampireDef = VampireDef {
    name: "Luther",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Pander"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat: If March is diablerized, no blood hunt can be called." Harlan
/// Graves's (rules-qa 113.18).
pub static MARCH_HALCYON: VampireDef = VampireDef {
    name: "March Halcyon",
    printed: &[own(Stat::NoBloodHuntIfDiablerized, 1, &[])],
    ..VAMP
};

/// "Sabbat priscus: Cards requiring Vicissitude [vic] cost Meshenka -1
/// blood." The Dracon's. Priscus generated.
pub static MESHENKA: VampireDef = VampireDef {
    name: "Meshenka",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("vic")],
    )],
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static MURIEL_FOUCADE: VampireDef = VampireDef {
    name: "Muriel Foucade",
    printed: CALEBOS.printed,
    ..VAMP
};

/// "Sabbat: Peter gets +1 bleed when bleeding a Methuselah who controls a
/// ready Ventrue." Brunhilde's: the clan named, not Ventrue antitribu.
pub static PETER_BLAINE: VampireDef = VampireDef {
    name: "Peter Blaine",
    printed: &[BRUNHILDE_BASE.printed[0]],
    ..VAMP
};

/// "Sabbat: If Rigby attempts to block a Sabbat vampire and fails, move 1
/// blood from Rigby to one of your predator's bishops who is not at full
/// capacity (if any)." She fails as blocks end without her block, declined
/// or another minion's, before resolution, once an action (LSJ 20001219); a
/// bishop of her controller's predator, torpid too, her controller's pick.
pub static RIGBY: VampireDef = VampireDef {
    name: "Rigby, Crusade Vanguard",
    printed: &[own(Stat::FailedBlockBloodToPredatorsBishop, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Philadelphia: Salinger can enter combat with a
/// Lasombra or Tzimisce as a Ⓓ action. +1 bleed." Anka's, either clan.
/// Archbishop generated.
pub static SALINGER: VampireDef = VampireDef {
    name: "Salinger",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AnyOf(&[&[R::TargetClan("Lasombra")], &[R::TargetClan("Tzimisce")]]),
    ])],
    ..VAMP
};

/// "Sabbat bishop: Damage from Samantha's hand strikes is aggravated. She
/// gets +1 intercept against Lasombra." The acting minion's clan, read live
/// (Adri's). Bishop generated.
pub static SAMANTHA: VampireDef = VampireDef {
    name: "Samantha",
    printed: &[
        own(Stat::AggravatedHandStrikes, 1, &[]),
        own(Stat::Intercept, 1, &[R::OpponentClan("Lasombra")]),
    ],
    ..VAMP
};

/// "Sabbat: Sarah gets -1 stealth during actions directed at a Methuselah
/// (or a card they control) controlling a ready bishop or archbishop."
/// Sela's reading (rules-qa 84.14, 126.170): any of the action's targets,
/// those two titles only, effective and ready, read live.
pub static SARAH_BRANDO: VampireDef = VampireDef {
    name: "Sarah Brando",
    printed: &[own(
        Stat::Stealth,
        -1,
        &[R::TargetSeatControlsReadyTitled(&[
            TitleClass::Bishop,
            TitleClass::Archbishop,
        ])],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Mexico City: Stravinsky gets an additional +1
/// bleed against a Methuselah who controls a younger ready Tzimisce. +1
/// bleed." Queen Anne's: the bled Methuselah as the bleed resolves
/// (rules-qa 50.3), younger than Stravinsky by capacity, read live.
/// Archbishop generated.
pub static STRAVINSKY: VampireDef = VampireDef {
    name: "Stravinsky",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsYoungerReadyClan("Tzimisce")],
        ),
    ],
    ..VAMP
};

/// "After Sela becomes an archbishop, each ready bishop controlled by your
/// prey burns 1 blood": as she becomes the effective holder of one, not one
/// already (LSJ 20031117; rules-digest §3.15).
const SELA_ARCHBISHOP: Rider = Rider {
    hook: Hook::HostBecomesTitled(TitleClass::Archbishop),
    scope: RiderScope::Every,
    requires: &[],
    effects: &[Effect::PreyReadyTitledBurnBlood {
        title: TitleClass::Bishop,
        n: 1,
    }],
};

/// "Sabbat bishop: After Sela becomes an archbishop, each ready bishop
/// controlled by your prey burns 1 blood. +1 bleed." Her base card in play
/// merged makes her one, the advanced card in play merged not (LSJ
/// 20031117); her controller's prey as it resolves, the bishop title only,
/// effective and ready (rules-qa 126.170). Merged: `SELA_MERGED`.
pub static SELA: VampireDef = VampireDef {
    name: "Sela",
    printed: RODOLFO.printed,
    riders: &[SELA_ARCHBISHOP],
    ..VAMP
};

/// Merged Sela (rulebook "Advanced"): the base card's +1 bleed and
/// archbishop rider, the advanced card's stealth; Archbishop of Rome, the
/// advanced card's title (ANK 20180524).
pub static SELA_MERGED: VampireDef = VampireDef {
    name: "Sela",
    adv: true,
    printed: &[SELA_STEALTH, own(Stat::Bleed, 1, &[])],
    riders: &[SELA_ARCHBISHOP],
    ..VAMP
};

/// "Sabbat: Talley gets +1 intercept during actions directed at another
/// minion you control." Durok's: any one of the action's targets (RTR
/// 20080808, RTR 20081119), not Talley himself, a torpid one too.
pub static TALLEY: VampireDef = VampireDef {
    name: "Talley, The Hound",
    printed: &[own(Stat::Intercept, 1, &[R::DirectedAtYourOtherMinion])],
    ..VAMP
};

/// "Sabbat: Vasantasena gets +1 stealth during bleed actions directed at a
/// Methuselah controlling no ready titled vampire. +1 bleed." Rain's on her
/// bleeds (rules-qa 122.151).
pub static VASANTASENA: VampireDef = VampireDef {
    name: "Vasantasena",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[
                R::IsBleed,
                R::TargetSeatControlsNoReadyTitled(&[TitleClass::Any]),
            ],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: If Violet successfully inflicts 2 or more damage with a
/// hand strike to an opposing vampire in combat, that vampire gets -1
/// capacity at the end of combat." One strike's damage left after
/// prevention (rules-qa 116.138), a Bundi's a hand strike (LSJ 20090902);
/// once a combat, as it ends, before a Psyche! combat (LSJ 20020915).
/// Bishop generated.
pub static VIOLET_TREMAIN: VampireDef = VampireDef {
    name: "Violet Tremain",
    printed: &[own(Stat::HandStrikeShrinksCapacity, 2, &[])],
    ..VAMP
};

/// "Sabbat: When you burn the Edge for a vote, you gain an additional
/// vote." Fiorenza Savona's: his controller's, in torpor too (D25).
pub static VINCENT_DAY: VampireDef = VampireDef {
    name: "Vincent Day, Paladin and Paragon",
    printed: &[own(Stat::EdgeVoteBonus, 1, &[])],
    ..VAMP
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypt::CRYPT;

    // Every imbued may leave the incapacitated region (rulebook "Appendix:
    // Imbued Rules" 5), Jennie's way too: both abilities on each.
    #[test]
    fn every_imbued_carries_the_recovery_abilities() {
        for (i, c) in CRYPT.iter().enumerate().filter(|(_, c)| c.imbued) {
            let def = crate::cards::vampire(i as u16).expect(c.name);
            for r in [RECOVER, RECOVER_GRANTED] {
                assert!(def.abilities.contains(&r), "{}", c.name);
            }
        }
    }

    // Every crypt slave fights for its master clan (rulebook "Slave").
    #[test]
    fn every_crypt_slave_fights_for_its_master() {
        for (i, c) in CRYPT.iter().enumerate().filter(|(_, c)| c.slave.is_some()) {
            let def = crate::cards::vampire(i as u16).expect(c.name);
            assert!(def.abilities.contains(&SLAVE_FIGHTS), "{}", c.name);
        }
    }
}
