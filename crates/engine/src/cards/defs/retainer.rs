//! Card definitions: `retainer` shard.

use super::*;

/// "Animal with 1 life. Minions in combat with the employer cannot
/// strike: combat ends." Put on after the opposing strike was chosen, that
/// strike has no effect (ANK 20190412).
pub static DOG_PACK: CardDef = CardDef {
    name: "Dog Pack",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::NoCombatEndsAgainstHost),
    ])],
    ..CARD
};

/// "Animal with 1 life. [ani] If the action to employ this retainer is
/// successful, unlock this vampire during the next discard phase. You can
/// lock this retainer to give the employer +1 intercept. [ANI] As above,
/// but unlock this vampire after resolution of this action instead." The
/// intercept goes to the employer's block attempt, when needed.
pub static FERAL_HOUND: CardDef = CardDef {
    name: "Feral Hound",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::UnlockActorAtDiscard,
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::UnlockActor,
        ]),
    ],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[Requirement::CardUnlocked, Requirement::InterceptNeeded],
        &[Effect::LockSelf, Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "Ghoul with 2 life. The employer can lock this retainer to prevent 1
/// damage in combat. You can burn this retainer to have an action directed
/// at a minion you control fail." The failure is not usable while a block
/// is attempted or after one succeeded (ANK 20260316, LSJ 20041022); the
/// failed action reached resolution (NRA) and was not blocked (RTR
/// 20180719, LSJ 20070219).
pub static SZLACHTA_BODYGUARD: CardDef = CardDef {
    name: "Szlachta Bodyguard",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::CardUnlocked, Requirement::DamagePending],
            &[Effect::LockSelf, Effect::Prevent(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[
                Requirement::DirectedAtYourMinion,
                Requirement::NoBlockAttempt,
            ],
            &[Effect::BurnSelf, Effect::ActionFails],
        ),
    ],
    ..CARD
};

/// "Unique mortal with 3 life. Requires an Anarch. If this Anarch is
/// blocked, they can burn 1 life from this retainer before block resolution
/// to lock the blocking minion and continue the action as if unblocked.
/// This retainer inflicts 1R damage on the opposing minion each round of
/// combat during normal strike resolution." The blocker is locked already
/// (LSJ 20080611); modifiers and reactions stand and the declines too (RTR
/// 19941109, ANK 20190116); an Anarch sent to torpor first (Unleash Hell's
/// Fury) cannot continue the action (ANK 20211207).
pub static CRYPTS_SONS: CardDef = CardDef {
    name: "Crypt's Sons",
    modes: &[mode_of(
        &[Window::ActionDeclareEmploy],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Anarch])],
        &[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 3 },
            Effect::Layer(Modifier::RetainerDamage(1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionBlocked],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::ActorReady,
            Requirement::ActorSectIn(&[Sect::Anarch]),
            Requirement::NotContinued,
            Requirement::LifeAtLeast(1),
        ],
        &[Effect::BurnOwnLife(1), Effect::ContinueUnblocked],
    )],
    ..CARD
};

/// "Ghoul with 2 life. The employer can burn this retainer to reduce the
/// cost of a ghoul ally requiring a Tzimisce they recruit by 2 blood or
/// pool." During that recruit action, the cost paid at resolution.
pub static SZLACHTA_ASSISTANT: CardDef = CardDef {
    name: "Szlachta Assistant",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
    ])],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::RecruitingTzimisceGhoul,
        ],
        &[Effect::BurnSelf, Effect::ReduceActionCost(2)],
    )],
    ..CARD
};

/// "Animal with 1 life. [ani] The employer gets +1 intercept. [ANI] As
/// above, and while the employer is in combat, the opposing minion's
/// controller gets -1 hand size." The opponent discards down at once and
/// draws back up as the combat ends — again for each new combat (LSJ
/// 20030530); cards not replaced count against the hand size (ANK
/// 20180318).
pub static RAPTOR: CardDef = CardDef {
    name: "Raptor",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            BEARER_INTERCEPT,
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            BEARER_INTERCEPT,
            Effect::Layer(Modifier::OpponentHandSizeInCombat(1)),
        ]),
    ],
    ..CARD
};

/// "Animal with 1 life. [ani] While the employer is in combat, the opposing
/// minion's controller plays with an open hand. [ANI] As above, but Owl
/// Companion has 2 life."
pub static OWL_COMPANION: CardDef = CardDef {
    name: "Owl Companion",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::OpponentOpenHandInCombat),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::OpponentOpenHandInCombat),
        ]),
    ],
    ..CARD
};

/// An employ retainer mode: the retainer enters play on the acting minion
/// with the life of its `EmployRetainer`, its layers giving the employer
/// what its text says.
const fn employ(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        windows: &[Window::ActionDeclareEmploy],
        actor: Actor::ActingCandidate,
        requires: &[],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// "Unique mortal with 1 life. The employer gets +1 intercept."
pub static MR_WINTHROP: CardDef = CardDef {
    name: "Mr. Winthrop",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        BEARER_INTERCEPT,
    ])],
    ..CARD
};

/// "Animal with 1 life. [ani] Murder of Crows inflicts 1R damage on the
/// opposing minion each round of combat during normal strike resolution.
/// [ANI] As above, but Murder of Crows has 2 life." Environmental damage,
/// the retainer its source (ANK 20180612): inflicted against a dodge, not
/// once a combat ends strike ended the combat (RTR 19941109, TOM
/// 19951216), and not again for additional strikes (RTR 19941109).
pub static MURDER_OF_CROWS: CardDef = CardDef {
    name: "Murder of Crows",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::RetainerDamage(1)),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerDamage(1)),
        ]),
    ],
    ..CARD
};

/// "Animal with 1 life. [ani] The employer gets +1 intercept. [ANI] As
/// above, but Raven Spy has 2 life." The Discipline level used to employ it
/// decides its version, for as long as it is in play (RTR 19941109, ANK
/// 20180612).
pub static RAVEN_SPY: CardDef = CardDef {
    name: "Raven Spy",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            BEARER_INTERCEPT,
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            BEARER_INTERCEPT,
        ]),
    ],
    ..CARD
};

/// "Ghoul with 2 life. The employer gets +1 intercept." Employed by a
/// Tzimisce (the card's clan requirement).
pub static REVENANT: CardDef = CardDef {
    name: "Revenant",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        BEARER_INTERCEPT,
    ])],
    ..CARD
};

/// "Retainer with 1 life. [pro] During any Methuselah's unlock phase, the
/// employer can burn 1 blood to unlock. [PRO] As above, but Homunculus has 2
/// life."
pub static HOMUNCULUS: CardDef = CardDef {
    name: "Homunculus",
    modes: &[
        mode_of(
            &[Window::ActionDeclareEmploy],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Employ),
                Effect::EmployRetainer { life: 1 },
            ],
        ),
        mode_of(
            &[Window::ActionDeclareEmploy],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Employ),
                Effect::EmployRetainer { life: 2 },
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Host,
        &[Requirement::HostLocked, Requirement::HostBloodAtLeast(1)],
        &[Effect::HostBurnBloodToUnlock],
    )],
    ..CARD
};

/// "Animal with 2 life. [ani] This retainer inflicts 1 damage on the
/// opposing minion each round of combat during normal strike resolution at
/// close range. [ANI] As above, and the employer gets 1 optional press each
/// combat." (1 blood; Path of Caine.) Environmental, the retainer its
/// source (ANK 20180612); inflicted against a dodge, not after a combat
/// ends strike (RTR 19941109).
pub static DREAD_MASTIFF: CardDef = CardDef {
    name: "Dread Mastiff",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
            Effect::Layer(Modifier::HostCombatPress(1)),
        ]),
    ],
    ..CARD
};

/// "Ghoul with 3 life. The employer can enter combat with a minion as a Ⓓ
/// action." (1 pool; Path of Caine.)
pub static TWISTED_BLOODHOUND: CardDef = CardDef {
    name: "Twisted Bloodhound",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 3 },
    ])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::NotControlled, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "The employer gets +1 bleed."
const EMPLOYER_BLEED: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Bleed,
    n: 1,
    during: &[],
    who: Bearer::Any,
});

/// "Unique mortal with 1 life. The employer gets +1 bleed."
pub static J_S_SIMMONS: CardDef = CardDef {
    name: "J. S. Simmons, Esq.",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        EMPLOYER_BLEED,
    ])],
    ..CARD
};

/// "Unique mortal with 1 life. The employer gets +1 bleed."
pub static TASHA_MORGAN: CardDef = CardDef {
    name: "Tasha Morgan",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        EMPLOYER_BLEED,
    ])],
    ..CARD
};

/// "Unique mortal with 1 life. This minion gets an optional maneuver each
/// combat."
pub static JACKIE_THERMAN: CardDef = CardDef {
    name: "Jackie Therman",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[],
            &[Effect::Maneuver],
        )
    }],
    ..CARD
};

/// "Unique ghoul with 1 life. During your unlock phase, Carter's employer
/// burns 1 blood, or Carter is burned. The vampire with this retainer gets
/// +2 bleed." The employer's controller's choice (LSJ 20051126).
pub static ROBERT_CARTER: CardDef = CardDef {
    name: "Robert Carter",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Bleed,
            n: 2,
            during: &[],
            who: Bearer::Vampire,
        }),
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::HostBurnsBloodOrThisBurns(1)],
    }],
    ..CARD
};

/// "Retainer with 1 life. This vampire gets +1 capacity. During their master
/// phase, they can choose a Discipline they have at inferior and get +1 level
/// of the chosen Discipline until their next master phase." Kept even if
/// the retainer is burned or stolen (LSJ 19970224), until the next master
/// phase as printed, not the ruling's unlock phase (rules-qa 76.24); no
/// subtype (ANK 20230308).
pub static CAMARILLA_VITAE_SLAVE: CardDef = CardDef {
    name: "Camarilla Vitae Slave",
    modes: &[mode_of(
        &[Window::ActionDeclareEmploy],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::HostCapacity(1)),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::InferiorDiscipline),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::HostSuperiorChosenUntilMaster],
        )
    }],
    ..CARD
};

/// "Unique demon with 1 life. Put Charnas on a minion (this is a +1
/// stealth Ⓓ action if the target minion is controlled by another
/// Methuselah). Charnas inflicts 1 damage on the employer during their
/// unlock phase. Charnas is immune to damage from the employer. If the
/// employer is about to be burned, their controller can put Charnas on
/// another minion." (Tremere.) An employ action whatever its target (ANK
/// 20230408), on the target only when played (else on the playing minion,
/// LSJ 20090824); the unlock damage out of combat. Its employer's damage
/// (Shadow Twin, Cryptic Mission) skips it, the action still successful
/// (RTR 19941109). Moved on, it follows its new employer's controller; an
/// ousted controller's is removed with their cards (ANK 20180408).
pub static CHARNAS_THE_IMP: CardDef = CardDef {
    name: "Charnas the Imp",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::ImmuneToHostDamage,
        ])
    }],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::DamageHost(1)],
        },
        Rider {
            hook: Hook::BearerBurned,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::MayMoveOffBurnedBearer],
        },
    ],
    ..CARD
};

/// "Ghoul with 1 life. Vampire with this retainer may burn X blood to get
/// +X intercept for the current action." Any number of times in the action
/// (TOM 19960109): no "during" (rules-qa 79.3); X burned 1 at a time, each
/// while the intercept is needed (rules-qa 3.2); a ghoul is no mortal (ANK
/// 20200203-2).
pub static CORPSE_MINION: CardDef = CardDef {
    name: "Corpse Minion",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::HostVampire,
            Requirement::HostBloodAtLeast(1),
            Requirement::InterceptNeeded,
        ],
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "Retainer with 1 life. [pro][ser] The employer can prevent 1 damage each
/// combat. Hatch the Viper inflicts 1 damage on the opposing minion each
/// round of combat during normal strike resolution at close range.
/// [PRO][SER] As above, but it inflicts 2 damage." (1 blood.) Environmental,
/// the retainer its source (ANK 20180612, ANK 20211127); against a dodge,
/// not after a combat ends strike (RTR 19941109); the version as employed
/// (RTR 19941109, ANK 20180612); no strikes of its own to gain.
pub static HATCH_THE_VIPER: CardDef = CardDef {
    name: "Hatch the Viper",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 2,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        )
    }],
    ..CARD
};

/// "Unique wraith with 1 life. While this vampire is in combat, you get +2
/// hand size, and the opposing minion is considered the acting minion."
/// Over Deep Song; burned in combat, the acting minion is the usual one
/// again at once (ANK 20211022; owner, 2026-10-29); a new combat, the hand
/// size again (LSJ 20030530).
pub static NAR_SHEPTHA: CardDef = CardDef {
    name: "Nar-Sheptha",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::HandSizeInCombat(2)),
        Effect::Layer(Modifier::OpponentActsInCombat),
    ])],
    ..CARD
};

/// "Wraith with 2 life. The employer gets +1 bleed. Vengeful Spirit
/// inflicts 1 damage on the opposing minion each round of combat during
/// normal strike resolution at close range." (Harbinger of Skulls; 1
/// blood.) Dread Mastiff's damage: environmental, the retainer its source
/// (ANK 20180612), against a dodge too, not after a combat ends strike (RTR
/// 19941109).
pub static VENGEFUL_SPIRIT: CardDef = CardDef {
    name: "Vengeful Spirit",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::RetainerDamageClose {
            n: 1,
            when: RetainerWhen::ALWAYS,
        }),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Bleed,
            n: 1,
            during: &[],
            who: Bearer::Any,
        }),
    ])],
    ..CARD
};

/// "Animal with 1 life. Requires a Laibon. Put Ilomba on any minion (this
/// is a +1 stealth Ⓓ action if that minion is controlled by another
/// Methuselah). If Ilomba would burn a life (or would otherwise be
/// burned), this minion burns a blood or life instead. If he or she
/// cannot, he or she is burned. A minion may have only one Ilomba." Each
/// point of damage (ANK 20180525); neither mortal nor monster (ANK
/// 20200203-2); on another minion only when played (LSJ 20090824), an
/// employ whatever its target (ANK 20230408).
pub static ILOMBA: CardDef = CardDef {
    name: "Ilomba",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetWithout(Holding::Named("Ilomba"))],
        ),
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::LifeFromHost),
        ])
    }],
    ..CARD
};

/// "Gargoyle creature with 2 life. The Gargoyle with this retainer gets +1
/// intercept. When the Gargoyle with this retainer is in combat, the
/// opposing minion takes 1R damage during the initial strike resolution
/// phase of each round, at long or close range." (2 pool; Gargoyle.)
/// Environmental, the retainer its source, through a dodge (ANK 20180612,
/// RTR 19941109); defined with Soul of the Earth, its first Gargoyle hire.
pub static RAZOR_BAT: CardDef = CardDef {
    name: "Razor Bat",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Intercept,
            n: 1,
            during: &[],
            who: Bearer::Clan("Gargoyle"),
        }),
        Effect::Layer(Modifier::RetainerDamageWhen {
            n: 1,
            who: Bearer::Clan("Gargoyle"),
        }),
    ])],
    ..CARD
};

/// "Changeling with 1 life. This Malkavian gets +1 bleed." Nothing for a
/// bearer not Malkavian (ANK 20180719-3).
pub static CHILDLING_MUSE: CardDef = CardDef {
    name: "Childling Muse",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Bleed,
            n: 1,
            during: &[],
            who: Bearer::Clan("Malkavian"),
        }),
    ])],
    ..CARD
};

/// "Ghoul with 2 life. 1 strength. During the initial strike resolution
/// each round, the Ghoul Retainer inflicts 1 damage or may use a weapon not
/// used by the employing minion (or another retainer) that round (either
/// before or after). This is not a strike, although it does count as
/// 'using' the weapon." Its 1 damage not at long range (ANK 20210929),
/// environmental, the retainer its source (ANK 20180612); the employer the
/// weapon's bearer (TOM 19951114), its whole text resolving, no maneuver,
/// press nor additional strike, no ammo played (LSJ 20080210), no bearer
/// limit (ANK 20171003).
pub static GHOUL_RETAINER: CardDef = CardDef {
    name: "Ghoul Retainer",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::RetainerDamageClose {
            n: 1,
            when: RetainerWhen::ALWAYS,
        }),
    ])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetOnActor,
                Requirement::TargetWeapon,
                Requirement::WeaponFreeThisRound,
            ],
        ),
        limit: Some(Limit::PerRound),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::HostInCombat, Requirement::InitialStrike],
            &[Effect::RetainerUsesWeapon { strength: 1 }],
        )
    }],
    ..CARD
};

/// "Unique ghoul with 1 life. The employer can burn 1 blood to set the range
/// for the round before range is determined during the first round of combat."
/// (Banu Haqim, 1 pool.) Once, in the first round (rules-qa 6.6); a range
/// already set has priority (PIB 20120214); other pre-range effects still
/// follow (RTR 19970630, ANK 20180720); a ghoul is no mortal (ANK 20200203-2).
pub static OMAEL_KUMAN: CardDef = CardDef {
    name: "Omael Kuman",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::Host,
                &[Requirement::FirstRound, Requirement::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::SetRange(Range::Close)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::Host,
                &[Requirement::FirstRound, Requirement::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::SetRange(Range::Long)],
            )
        },
    ],
    ..CARD
};

/// "Requires a non-Camarilla vampire. Unique mortal with 1 life. Malajit's
/// employer may lock him to get +1 stealth for the current action. If that
/// action is blocked, burn Malajit." (1 pool.) As stealth is needed
/// (rules-qa 3.2); burned at the block before any other effect, ordered by
/// the acting Methuselah (ANK 20220116, ANK 20211207); a later sect change
/// keeps him (rules-digest D13).
pub static MALAJIT_CHANDRAMOULI: CardDef = CardDef {
    name: "Malajit Chandramouli",
    modes: &[ModeDef {
        requires: &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[
                Sect::Anarch,
                Sect::Independent,
                Sect::Sabbat,
                Sect::Laibon,
            ]),
        ],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
        ])
    }],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::CardUnlocked,
            Requirement::StealthNeeded,
        ],
        &[
            Effect::LockSelf,
            Effect::AddStealth(1),
            Effect::BurnSourceIfBlocked,
        ],
    )],
    ..CARD
};

/// "Unique wraith with 1 life. This Giovanni gets +1 stealth when hunting.
/// If a minion controlled by your prey would be burned, instead remove that
/// burning minion from the game and put 1 soul counter on Charigger. This
/// Giovanni gets +1 bleed for each soul counter on Charigger." (Giovanni.)
/// "Your prey" read as the burn happens; before anything keyed to the burn
/// (LSJ 20071003-2), after the burning minion's own replacement and Book of
/// Going Forth by Night's (ANK 20230816: another replacement may come
/// first); "this Giovanni" the current employer (ANK 20180719-3).
pub static CHARIGGER_THE_AXE: CardDef = CardDef {
    name: "Charigger, The Axe",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Stealth,
            n: 1,
            during: &[ActionKind::Hunt],
            who: Bearer::Clan("Giovanni"),
        }),
        Effect::Layer(Modifier::RemovesPreyBurningMinions),
        Effect::Layer(Modifier::BearerPerCounter {
            stat: Stat::Bleed,
            who: Bearer::Clan("Giovanni"),
        }),
    ])],
    ..CARD
};

/// "Ghoul with 2 life. The minion with this retainer gets +1 stealth when
/// attempting an action that requires Presence [pre]." (2 blood.) An action
/// card played with a [pre] mode (rules-digest D29).
pub static MARIJAVA_GHOUL: CardDef = CardDef {
    name: "Marijava Ghoul",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::BearerStealthOnActionsRequiring {
            disciplines: &["pre"],
            n: 1,
            who: Bearer::Any,
        }),
    ])],
    ..CARD
};

/// "Animal with 2 life. [ani] When the minion with this retainer is in
/// combat, the opposing minion takes 1 damage during strike resolution (if
/// the range is close). [ANI] As above, but Wolf Companion has 3 life." (1
/// blood.) Environmental, the retainer its source (ANK 20180612, ANK
/// 20211127); the version fixed at employ (RTR 19941109).
pub static WOLF_COMPANION: CardDef = CardDef {
    name: "Wolf Companion",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 3 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
    ],
    ..CARD
};

/// "Demon with 2 life. [tha] The vampire with this retainer can play a card
/// that requires a Discipline he or she does not have as if he or she had
/// the basic level of that Discipline; if he or she does so, place an
/// investment counter on the Infernal Familiar. If the number of investment
/// counters on the Familiar is greater than this vampire's capacity, burn
/// this vampire." (2 blood.) No counter when another effect meets it (RTR
/// 20020501, LSJ 20100517); a counter even if canceled as played (LSJ
/// 20000424); one requirement of a combo card at most, never with another
/// grant (LSJ 20011217, LSJ 20020218); the vampire does not have it (LSJ
/// 19980303).
pub static INFERNAL_FAMILIAR: CardDef = CardDef {
    name: "Infernal Familiar",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::BearerPlaysMissingAsBasic),
        Effect::Layer(Modifier::HostBurnedOverCounters),
    ])],
    ..CARD
};

/// "Animal with 3 life. Requires a ready Laibon. When this minion is in
/// combat with an acting minion, the acting minion takes 2 damage during
/// strike resolution each round if the range is close. A minion can have
/// only one Elephant Guardian." (1 blood.) Environmental, the retainer its
/// source (ANK 20180612), in the normal strike pair (RTR 19941109), through
/// a dodge.
pub static ELEPHANT_GUARDIAN: CardDef = CardDef {
    name: "Elephant Guardian",
    modes: &[ModeDef {
        requires: &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorWithout(Holding::Named("Elephant Guardian")),
        ],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 3 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 2,
                when: RetainerWhen {
                    who: Bearer::Any,
                    vs_acting: true,
                },
            }),
        ])
    }],
    ..CARD
};

/// "Gargoyle creature with 4 life. The Gargoyle with this retainer can enter
/// combat with a ready minion controlled by another Methuselah as a Ⓓ action.
/// When the Gargoyle with this retainer is in combat, the opposing minion
/// takes 1 damage during the initial strike resolution phase of each round
/// when the range is close." (3 pool.) A Gargoyle's only (ANK 20180719-3), its
/// action requiring a Gargoyle (LSJ 20080604); the damage environmental (ANK
/// 20180612), in the normal strike pair (RTR 19941109).
pub static STONE_DOG: CardDef = CardDef {
    name: "Stone Dog",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 4 },
        Effect::Layer(Modifier::RetainerDamageClose {
            n: 1,
            when: RetainerWhen {
                who: Bearer::Clan("Gargoyle"),
                vs_acting: false,
            },
        }),
    ])],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorClan("Gargoyle")],
        ..enter_combat(&[Requirement::NotControlled, Requirement::ActorReady])
    }],
    ..CARD
};

/// "Unique mage with 2 life. Requires a ready Laibon. This Laibon has +1
/// intercept. When acting, this Laibon can shuffle this retainer back into
/// his owner's library to get +1 stealth." (1 blood.) "This Laibon" read on
/// the bearer (ANK 20180719-3); the stealth when needed (D15); the shuffle,
/// not a burn.
pub static SHAMAN: CardDef = CardDef {
    name: "Shaman",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Intercept,
                n: 1,
                during: &[],
                who: Bearer::Sect(Sect::Laibon),
            }),
        ])
    }],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::StealthNeeded,
            Requirement::ActorSectIn(&[Sect::Laibon]),
        ],
        &[Effect::ShuffleSelfIntoLibrary, Effect::AddStealth(1)],
    )],
    ..CARD
};

const REDCAP_TOLL: Effect =
    Effect::Layer(Modifier::SmallVampireBlockersOfHostBurn { below: 7, n: 1 });

/// "Changeling with 2 life. [myt] Vampires with capacity less than 7 must
/// burn a blood to attempt to block the minion with this retainer. [MYT] As
/// above, but the cost to employ this retainer is reduced by 1 blood." (2
/// blood.) A toll on the attempt, by the card's owner's reading of capacity
/// (LSJ 20090930); an ally never pays it; a vampire without the blood
/// cannot attempt.
pub static REDCAP_WILDER: CardDef = CardDef {
    name: "Redcap Wilder",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            REDCAP_TOLL,
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::CostsLessBlood(1),
            REDCAP_TOLL,
        ]),
    ],
    ..CARD
};

/// "Ghoul with 1 life. Requires a ready Laibon. The vampire with this
/// retainer may move it to another ready vampire as a +1 stealth action. If
/// the action is successful, the new employer gains 1 blood from the blood
/// bank, and the acting vampire unlocks at the end of the turn. If the
/// action is blocked, cancel combat, burn the Messenger, and do not lock the
/// blocking minion." Any Methuselah's ready vampire, directed when another's
/// (rules-digest D12); the "if blocked" effects ordered with the others
/// (ANK 20220116); gone by resolution, nothing (RTR 19960221).
pub static GHOUL_MESSENGER: CardDef = CardDef {
    name: "Ghoul Messenger",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
        ])
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::OtherThanActor,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost, Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BurnSourceIfBlocked,
                Effect::CancelCombatIfBlocked,
                Effect::MoveSourceToTarget,
                Effect::BloodToTarget(1),
                Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
            ],
        )
    }],
    ..CARD
};

/// "Animal with 1 life. Requires a ready Laibon. Put the Swarm on any ready
/// minion (employing the Swarm is a +1 stealth Ⓓ action if that minion is
/// controlled by another Methuselah). If this action is blocked, put the
/// Swarm on the acting minion instead (no cost is paid). During this
/// minion's unlock phase, if the Swarm has more than 1 life, it burns a
/// life; otherwise, it steals 1 blood or life from this minion. A minion may
/// have only one Swarm." (1 blood.) An employ whatever its target (ANK
/// 20230408), on another minion only when played (LSJ 20090824); blocked,
/// on the acting minion before combat (LSJ 20090601).
pub static SWARM: CardDef = CardDef {
    name: "Swarm",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        target: target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::TargetWithout(Holding::Named("Swarm")),
            ],
        ),
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::OnActingIfBlocked,
            Effect::EmployRetainer { life: 1 },
        ])
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::RetainerDwindlesElseFeeds],
    }],
    ..CARD
};

/// "Animal with 2 life. During strike resolution, if the range is close,
/// this retainer burns a weapon controlled by the opposing minion or
/// inflicts 1 damage on the opposing minion." (1 blood.) Its controller
/// chooses before the strikes resolve, the weapon's strike that round still
/// resolving; with no weapon, the damage; environmental, the retainer its
/// source (ANK 20180612), in the normal pair (RTR 19941109), through a
/// dodge.
pub static DUMA_RAFIKI: CardDef = CardDef {
    name: "Duma Rafiki",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::RetainerBurnsWeaponOrDamagesClose(1)),
    ])],
    ..CARD
};

/// "Ghoul with 2 life. This Baali gets +1 bleed." (Requires Baali.)
pub static DHABI_REVENANT: CardDef = CardDef {
    name: "D'habi Revenant",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Bleed,
            n: 1,
            during: &[],
            who: Bearer::Clan("Baali"),
        }),
    ])],
    ..CARD
};

/// "Unique wraith with 1 life. Spiritual Protector is immune to
/// non-aggravated damage. Minions blocking or blocked by the employer cannot
/// use equipment during the resulting combat." No bar without a block (TOM
/// 19951208-2); immune: not inflicted (LSJ 20010627).
pub static SPIRITUAL_PROTECTOR: CardDef = CardDef {
    name: "Spiritual Protector",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::RetainerImmuneNonAggravated),
        Effect::Layer(Modifier::BlockCombatOpponentNoEquipment),
    ])],
    ..CARD
};

/// "Ghoul with 4 life. Requires a ready vampire. When this vampire is
/// blocked, he or she may burn this retainer and unlock instead of entering
/// combat. (This does not unlock the blocker.)" The block's combat
/// canceled, the action blocked (Stone Travel's); none blocked leaving
/// torpor, no combat (ANK 20181122-1).
pub static GHOUL_ESCORT: CardDef = CardDef {
    name: "Ghoul Escort",
    modes: &[ModeDef {
        requires: &[Requirement::ActorVampire],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 4 },
            Effect::Layer(Modifier::BearerMayCancelBlockCombat),
        ])
    }],
    ..CARD
};

/// "Ghoul with 1 life. [vic] If the employer blocks a directed action, they
/// get 1 optional maneuver during the first round of the resulting combat.
/// [VIC] As above, and the employer gets +1 intercept during directed
/// actions." Its version fixed as employed (RTR 19941109, ANK 20180612); a
/// ghoul is no mortal (ANK 20200203-2).
pub static CORPSE_BALLOON: CardDef = CardDef {
    name: "Corpse Balloon",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::HostInterceptVsDirected(1)),
        ]),
    ],
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Every,
        requires: &[Requirement::ActionDirected],
        effects: &[Effect::BlockedCombatRider(BlockRider::ManeuverFirstRound)],
    }],
    ..CARD
};

/// "Mortal with 1 life. The minion with this retainer may prevent 1 damage
/// each combat." (Toreador.)
pub static RESPLENDENT_PROTECTOR: CardDef = CardDef {
    name: "Resplendent Protector",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        )
    }],
    ..CARD
};

/// "Unique mortal with 1 life. This vampire gets +1 stealth during actions
/// requiring Necromancy [nec]." (Giovanni.) The played mode (rules-digest
/// D29); an ally employer nothing (spec §5.5.4).
pub static GIUSEPPE_GRAVEDIGGER: CardDef = CardDef {
    name: "Giuseppe, Gravedigger",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
        Effect::Layer(Modifier::BearerStealthOnActionsRequiring {
            disciplines: &["nec"],
            n: 1,
            who: Bearer::Vampire,
        }),
    ])],
    ..CARD
};

/// "Wraith with 1 life. [nec] Masquer is immune to non-aggravated damage.
/// The employer gets +1 intercept. You can burn this retainer to give any
/// minion +1 intercept. [NEC] As above, but Masquer has 2 life." (1 blood.)
/// Its version the employing level's (RTR 19941109, ANK 20180612); the gift
/// to any minion attempting a block that needs it (rules-qa 3.2).
pub static MASQUER: CardDef = CardDef {
    name: "Masquer",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::RetainerImmuneNonAggravated),
            BEARER_INTERCEPT,
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerImmuneNonAggravated),
            BEARER_INTERCEPT,
        ]),
    ],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[Requirement::AnyAttemptNeedsIntercept],
        &[Effect::BurnSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Mortal with 1 life. This Ministry gets +1 bleed against a Methuselah
/// who controls a ready Camarilla vampire. While the employer is bleeding,
/// Camarilla vampires get -1 intercept. A vampire can have only one
/// Priestess of Sekhmet." (Ministry, 1 blood.) Read live (rules-digest D13,
/// D31).
pub static PRIESTESS_OF_SEKHMET: CardDef = CardDef {
    name: "Priestess of Sekhmet",
    modes: &[ModeDef {
        requires: &[Requirement::ActorWithout(Holding::Named(
            "Priestess of Sekhmet",
        ))],
        ..employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::HostBleedAgainstSeatWithReadySect {
                sect: Sect::Camarilla,
                n: 1,
                who: Bearer::Clan("Ministry"),
            }),
            Effect::Layer(Modifier::SectInterceptWhileHostBleeds {
                sect: Sect::Camarilla,
                n: -1,
            }),
        ])
    }],
    ..CARD
};

/// "Zombie with 2 life. Zombie inflicts 1 damage on the opposing minion
/// each round of combat during normal strike resolution at close range.
/// This vampire can burn this retainer to gain 2 blood as a +1 stealth
/// action." (Giovanni, 1 blood.) Environmental damage, the retainer its
/// source (ANK 20180612, ANK 20211127), through a dodge (RTR 19941109); no
/// additional strike (RTR 19941109); the retainer burned as the action
/// succeeds, an ally employer none ("this vampire").
pub static ZOMBIE_RETAINER: CardDef = CardDef {
    name: "Zombie",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 2 },
        Effect::Layer(Modifier::RetainerDamageClose {
            n: 1,
            when: RetainerWhen::ALWAYS,
        }),
    ])],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorIsHost, Requirement::ActorVampire],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AddHostBlood(2),
                Effect::BurnSource,
            ],
        )
    }],
    ..CARD
};

/// "Demon with 2 life. [obt] Shade inflicts 1 damage on the opposing minion
/// each round of combat during normal strike resolution at close range.
/// [OBT] As above, but Shade has 3 life." (1 blood.) Environmental, the
/// retainer its source (ANK 20180612, ANK 20211127); the version as
/// employed (RTR 19941109).
pub static SHADE: CardDef = CardDef {
    name: "Shade",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 2 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 3 },
            Effect::Layer(Modifier::RetainerDamageClose {
                n: 1,
                when: RetainerWhen::ALWAYS,
            }),
        ]),
    ],
    ..CARD
};

/// "Mortal with 1 life. If the vampire with this retainer is in torpor, he
/// or she gains 1 blood at the beginning of his or her minion phase." (2
/// blood.) Read as the phase begins, mandatory.
pub static FAITHFUL_SERVANT: CardDef = CardDef {
    name: "Faithful Servant",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    riders: &[Rider {
        hook: Hook::MinionPhaseStart,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostVampire, Requirement::HostInTorpor],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Mortal with 1 life. During your minion phase, you may look at one card
/// picked at random from your prey's hand." Once in the phase; the employer
/// locked or in torpor too (no "ready" printed).
pub static FORTUNE_TELLER: CardDef = CardDef {
    name: "Fortune Teller",
    modes: &[employ(&[
        Effect::DeclareAction(ActionKind::Employ),
        Effect::EmployRetainer { life: 1 },
    ])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::OwnMinionPhase],
            &[Effect::LookAtRandomPreyHandCard { discard_if: None }],
        )
    }],
    ..CARD
};

const JACKAL_PREY: Bearer = Bearer::PreyControlsReadyClan(&["Ministry", "Banu Haqim"]);

/// "Animal with 1 life. [ani] If your prey controls a ready Ministry or
/// Banu Haqim, the minion with this retainer gets +1 stealth. [ANI] As
/// above, but this minion gets +2 stealth." The version the level employing
/// it (RTR 19941109, ANK 20180612); any employer (RTR 19960531).
pub static JACKAL: CardDef = CardDef {
    name: "Jackal",
    modes: &[
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[],
                who: JACKAL_PREY,
            }),
        ]),
        employ(&[
            Effect::DeclareAction(ActionKind::Employ),
            Effect::EmployRetainer { life: 1 },
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 2,
                during: &[],
                who: JACKAL_PREY,
            }),
        ]),
    ],
    ..CARD
};
