//! Vampire definitions: `M`–`R` shard.

use super::*;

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
            &[R::HostReady, R::OwnAshNotEmpty],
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
        &[
            R::ActorVampire,
            R::HostBloodAtLeast(1),
            R::StrikeNormalDamagePending,
        ],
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
            &[
                R::YourAttemptNeedsIntercept,
                R::AttemptingVampire,
                R::HostBloodAtLeast(1),
            ],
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

/// "Independent: While Parijat is ready, minions must burn the top card of
/// their library to attempt to block wraith or zombie allies." A toll on
/// the attempt: none possible from an empty library;
/// a forced attempt pays it once its card is replaced (ANK 20260317).
pub static PARIJAT: VampireDef = VampireDef {
    name: "Parijat, the Dark Oracle",
    printed: &[own(Stat::WraithZombieBlockToll, 1, &[])],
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

/// "Independent: +1 intercept."
pub static NADIMA: VampireDef = VampireDef {
    name: "Nadima",
    printed: &[own(Stat::Intercept, 1, &[])],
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

/// "Camarilla Prince of Monaco: If Marcellus is ready, political actions
/// cost Nosferatu 1 additional blood. +1 bleed." Any Methuselah's
/// Nosferatu, an action card's or a granted political action: the action's
/// cost, payable as it is announced, paid first as it resolves (as Daria's,
/// rules-qa 42.1).
pub static MARCELLUS: VampireDef = VampireDef {
    name: "Marcellus",
    printed: &[
        own(
            Stat::ActionCost,
            1,
            &[
                R::ThisVampireReady,
                R::IsPolitical,
                R::ActorClan("Nosferatu"),
            ],
        ),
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
        requires: &[R::InOwnInfluencePhase],
        effects: &[Effect::ChooseCircleOnEntry, Effect::DrawCryptOnEntry],
    }],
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
            Effect::InResultingCombat(crate::cards::BlockRider::ManeuverFirstRound),
        ],
    )],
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

/// "Sabbat bishop. Torrance Circle: Mark gets +1 intercept when attempting
/// to block a bleed action. Sterile."
pub static MARK: VampireDef = VampireDef {
    name: "Mark",
    printed: &[own(Stat::Intercept, 1, &[R::IsBleed])],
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

/// "Sabbat: +1 strength."
pub static RICHTER: VampireDef = VampireDef {
    name: "Richter, The Templar of Du Mont",
    printed: &[own(Stat::Strength, 1, &[])],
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

/// "Sabbat: After Paulo enters play during your influence phase, you can
/// move 1 blood from him to a Lasombra in your uncontrolled region." As
/// Erlik's distribution, up to 1.
pub static PAULO_DE_CASTILLE: VampireDef = VampireDef {
    name: "Paulo de Castille",
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[R::InOwnInfluencePhase],
        effects: &[Effect::DistributeToUncontrolled {
            n: 1,
            clan: "Lasombra",
        }],
    }],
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

/// "Anarch: Primogen get +1 vote in referendums called by Maldavis.
/// [MERGED] Baron of Chicago." (Advanced.) Any Methuselah's primogen.
/// Merged: `MALDAVIS_MERGED`.
pub static MALDAVIS: VampireDef = VampireDef {
    name: "Maldavis",
    adv: true,
    printed: &[
        own(
            Stat::Votes,
            1,
            &[
                R::SourceCalledReferendum,
                R::ActorTitleIn(&[TitleClass::Primogen]),
            ],
        ),
        Printed {
            stat: Stat::Votes,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::SourceCalledReferendum,
                R::ActorTitleIn(&[TitleClass::Primogen]),
            ],
        },
    ],
    ..VAMP
};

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

/// "Camarilla: Porphyry gets +2 bleed against a Methuselah who controls a
/// location. Flight [FLIGHT]. Tremere slave." An uncontested location, on
/// a minion too, read live on the bleed's target; Flight generated.
pub static PORPHYRY: VampireDef = VampireDef {
    name: "Porphyry",
    printed: &[own(Stat::Bleed, 2, &[R::TargetSeatControlsLocation])],
    abilities: &[SLAVE_FIGHTS],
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

/// "Camarilla: Navar cannot block older vampires."
pub static NAVAR_MCCLAREN: VampireDef = VampireDef {
    name: "Navar McClaren",
    printed: &[own(Stat::CannotBlock, 1, &[R::OpponentOlder])],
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

/// "Independent: Rosa gets +1 stealth when employing retainers." On her
/// employ actions, whatever employs (a card's employ too).
pub static ROSA_HERNANDEZ: VampireDef = VampireDef {
    name: "Rosa Hernández",
    printed: &[own(Stat::Stealth, 1, &[R::IsEmploy])],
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

/// "Independent: Marie-Pierre can lock after a combat involving another
/// Samedi you control to enter combat with the opposing minion. She cannot
/// block older vampires." Not acting (ANK 20180929); shares the
/// after-resolution window under normal sequencing (ANK 20221202), dropping
/// unused continuations (LSJ 19980109, RTR 20020501).
pub static MARIE_PIERRE: VampireDef = VampireDef {
    name: "Marie-Pierre",
    printed: &[own(Stat::CannotBlock, 1, &[R::OpponentOlder])],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::NoCombatQueued,
            R::OtherOwnClanFoughtLastCombat("Samedi"),
        ],
        &[Effect::LockHost, Effect::MayJoinCombat("Samedi")],
    )],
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

/// "Camarilla: Preston gets +1 bleed when bleeding a Methuselah who
/// controls a ready ally."
pub static PRESTON_VARRICK: VampireDef = VampireDef {
    name: "Preston Varrick",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatControlsReadyAlly])],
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
        target(
            TargetKind::Minion,
            &[R::ActorReady, R::TargetClan("Tremere")],
        ),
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

/// "Sabbat Archbishop of Paris: After a Gehenna event is played, if you have
/// the Edge, you can gain 1 pool. +1 bleed."
pub static MARCEL_DE_BREAU: VampireDef = VampireDef {
    name: "Marcel de Breau",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[R::HasEdge],
        effects: &[Effect::MayGainPool(1)],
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
    printed: &[
        MALDAVIS_BASE.printed[0],
        MALDAVIS.printed[0],
        MALDAVIS.printed[1],
    ],
    abilities: MALDAVIS_BASE.abilities,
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
            &[Window::ActionAfterResolution, Window::ActionQueuedCombat],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Combat cards Nedal plays are not replaced until your next
/// unlock phase."
pub static NEDAL_THE_CARELESS: VampireDef = VampireDef {
    name: "Nedal, The Careless",
    printed: &[own(Stat::CombatCardsHeldUntilUnlock, 1, &[])],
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
        &[Effect::LookAtLibraryTop {
            of: LibraryOf::Own,
            n: 3,
        }],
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
            requires: &[
                R::HostReady,
                R::HostHolds(crate::cards::Holding::Named("Bomb")),
            ],
            effects: &[
                Effect::BurnOneHeld(crate::cards::Holding::Named("Bomb")),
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
                Effect::TargetCounter(MinionCounter::Seduction),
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
    plays_as_title: Some(crate::cards::PlaysAsTitle {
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
            per: Per::Counters(MinionCounter::Research),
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
            Effect::HostCounter(MinionCounter::Research),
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
        requires: &[R::OwnAshNotEmpty],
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
