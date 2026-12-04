//! Card definitions: `ally` shard.

use super::*;

/// "Unique mortal with 2 life. 1 strength, 0 bleed. You can burn 47th
/// Street Royals to reduce a bleed against you by 3." Its controller's,
/// during the bleed, locked or not.
pub static FORTY_SEVENTH_STREET_ROYALS: CardDef = CardDef {
    name: "47th Street Royals",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Controller,
        &[Requirement::IsBleed, Requirement::DirectedAtYou],
        &[Effect::BurnSelf, Effect::ReduceBleed(3)],
    )],
    ..CARD
};

/// "Mortal with 2 life. 0 strength, 0 bleed. This ally can strike: 1R
/// damage. This ally gets 1 optional maneuver each combat. This ally can
/// lock to give a Ravnos you control +1 stealth." The lock gives the
/// stealth to the acting Ravnos, when needed; usable the turn it is
/// recruited (ANK 20180517).
pub static CITY_STAR_TAXI: CardDef = CardDef {
    name: "City Star Taxi",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::OtherActingControlled,
                Requirement::OtherActingClan("Ravnos"),
                Requirement::StealthNeeded,
            ],
            &[Effect::LockSelf, Effect::AddStealth(1)],
        ),
    ],
    ..CARD
};

/// "Unique werewolf with 3 life. 1 strength, 1 bleed. Double Deuce has +1
/// stealth. If Double Deuce has 2 or fewer life during your unlock phase,
/// he gains 1 life." The gain is an unlock-phase rider its controller
/// orders among their own (rules-qa 6.1).
pub static DOUBLE_DEUCE: CardDef = CardDef {
    name: "Double Deuce",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Stealth,
            n: 1,
            during: &[],
            who: Bearer::Any,
        }),
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(2)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Ghoul with 5 life. 4 strength, 0 bleed. After this ally enters play,
/// burn an ally or retainer you control. It can prevent 1 damage each round
/// of combat. It can enter combat with a vampire as a Ⓓ action. It can lock
/// and burn itself to burn a location, except during combat." The entry
/// burn applies however it enters (ANK 20170309-2), itself if there is no
/// other (RTR 19961113); the location burn may answer an action stealing
/// that location (PIB 20121031).
pub static WAR_GHOUL: CardDef = CardDef {
    name: "War Ghoul",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryBurnAllyOrRetainer,
    ])],
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            Limit::PerRound,
            &[Effect::Prevent(1)],
        ),
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
        ]),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[Requirement::CardUnlocked, Requirement::NotInCombat],
                &[Effect::LockSelf, Effect::BurnTargetCard, Effect::BurnSelf],
            )
        },
    ],
    ..CARD
};

/// "Unique ghoul with 5 life. 3 strength, 0 bleed. After this ally enters
/// play, burn an ally or retainer you control. It can strike: 3R damage. It
/// can enter combat with a minion as a Ⓓ action. During your unlock phase,
/// you can discard an ally or retainer card to add 2 life to this ally."
/// The unlock discard is once per phase (rules-qa 6.6).
pub static VOZHD_OF_SOFIA: CardDef = CardDef {
    name: "Vozhd of Sofia, The",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryBurnAllyOrRetainer,
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::AllyOrRetainer,
            }),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[],
                &[Effect::AddHostBlood(2)],
            )
        },
    ],
    ..CARD
};

/// "Zombie with 1 life. 1 strength, 1 bleed. [obl] This ally cannot have or
/// use equipment or retainers. During a bleed action, you can lock another
/// copy of this ally you control to give this ally +1 bleed. [OBL] As
/// above, and during a bleed action, a Hecata you control can burn 1 blood
/// to give this ally +1 bleed." During its bleed, before resolution (ANK
/// 20231124); a copy recruited this turn may be locked (ANK 20180517).
/// Each ability once per action per copy (the "during" template, rules-qa
/// 6.6, 42.3, 42.9).
pub static BONE_SHAMBLER: CardDef = CardDef {
    name: "Bone Shambler",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::NoEquipmentOrRetainers),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::NoEquipmentOrRetainers),
        ]),
    ],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetOtherCopy,
                    Requirement::TargetUnlocked,
                ],
            ),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[Requirement::ActorActing, Requirement::IsBleed],
                &[Effect::LockTarget, bleed(1, false)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorClan("Hecata"),
                    Requirement::BloodAtLeast(1),
                ],
            ),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[
                    Requirement::SuperiorVersion,
                    Requirement::ActorActing,
                    Requirement::IsBleed,
                ],
                &[Effect::TargetBurnsBlood(1), bleed(1, false)],
            )
        },
    ],
    ..CARD
};

/// "Animal with 1 life. 0 strength, 0 bleed. [ani] This ally can burn 1
/// life to give a minion you control 1 press. During an action directed at
/// you (or a card you control), you can burn this ally if it is not
/// blocking to unlock a ready minion you control. [ANI] As above, but this
/// ally has 2 life and 1 strength." The press is usable the turn it is
/// recruited (ANK 20180517).
pub static UNDERBRIDGE_STRAY: CardDef = CardDef {
    name: "Underbridge Stray",
    modes: &[
        recruit(&[Effect::DeclareAction(ActionKind::Recruit)]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Version(crate::library::Body {
                life: 2,
                strength: 1,
                bleed: 0,
            }),
        ]),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatPress],
            Actor::ForOwnCombatant,
            &[Requirement::LifeAtLeast(1)],
            &[Effect::BurnOwnLife(1), Effect::Press],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::ActorReady],
            ),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::Host,
                &[Requirement::DirectedAtYou, Requirement::ActorNotBlocking],
                &[Effect::BurnSelf, Effect::UnlockTarget],
            )
        },
    ],
    ..CARD
};

/// "Mortal with 3 life. 1 strength, 0 bleed. Operation Antigen. ECTU
/// Operative can strike: 1R damage. He gets 1 optional maneuver each combat.
/// He can burn a vampire in torpor as a Ⓓ action." (2 pool.) Any vampire in
/// torpor, directed at its controller, undirected at one's own (rules-qa
/// 20.1, 38.2); out of torpor by resolution, the action fizzles.
pub static ECTU_OPERATIVE: CardDef = CardDef {
    name: "ECTU Operative",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
            ],
        ),
    ],
    ..CARD
};

/// "Unique mortal with 3 life. 1 strength, 1 bleed. Operation Antigen.
/// Michael can search your library for an equipment card and equip with it
/// as a +1 stealth action (requirements and cost apply as normal; shuffle
/// afterward). If he is in combat with a vampire, you can burn 1 pool once
/// each round before range is determined to set the range for the round."
/// (3 pool.) The equipment is chosen at resolution, as Magic of the
/// Smith's; an equip action (TOM 19960130), not the same action as
/// equipping that card from hand (ANK 20180817). The range, once set, is
/// not set again that round (RTR 19970630, ANK 20180720): another effect
/// that set it first has priority (PIB 20120214) — which also makes it
/// once a round.
pub static MICHAEL_HARRIS: CardDef = CardDef {
    name: "Michael Harris, the Incinerator",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::SearchEquip(&[]),
            ],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[Requirement::OpponentVampire, Requirement::PoolAtLeast(1)],
            &[Effect::PayPool(1), Effect::SetRange(Range::Close)],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[Requirement::OpponentVampire, Requirement::PoolAtLeast(1)],
            &[Effect::PayPool(1), Effect::SetRange(Range::Long)],
        ),
    ],
    ..CARD
};

/// "Unique mortal with 3 life. 1 strength, 1 bleed. Operation Antigen. If
/// Valerie is in combat with a vampire, you can burn 1 pool once each round
/// to make her immune to all non-aggravated damage from a strike or
/// damaging effect. Once each turn after combat involving Valerie ends, she
/// can unlock if the opposing vampire is not ready." (3 pool.) Used as the
/// damage is to be prevented: the opposing strike's, or the other damage
/// pending (rules-qa 38.3); the unlock ordered among the after-combat
/// effects, as Monster's.
pub static VALERIE_DIAZ: CardDef = CardDef {
    name: "Valerie Diaz, Antigen Commander",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[
                    Requirement::OpponentVampire,
                    Requirement::PoolAtLeast(1),
                    Requirement::DamagePending,
                    Requirement::StrikeNormalDamagePending,
                ],
                &[Effect::PayPool(1), Effect::ImmuneStrikeNonAggravated],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[
                    Requirement::OpponentVampire,
                    Requirement::PoolAtLeast(1),
                    Requirement::DamagePending,
                    Requirement::EffectNormalDamagePending,
                ],
                &[Effect::PayPool(1), Effect::ImmuneEffectNonAggravated],
            )
        },
        ability(
            &[Window::ActionAfterResolution],
            Actor::Host,
            // Not while she is unlocked (rules-qa 48.7).
            &[
                Requirement::HostCombatOpposingVampireNotReady,
                Requirement::HostLocked,
            ],
            Limit::PerTurn,
            &[Effect::UnlockHost],
        ),
    ],
    ..CARD
};

/// "Unique mortal with 2 life. 0 strength, 0 bleed. Vagabond Mystic can lock
/// to add 1 life to an ally you control who has fewer life than its
/// starting life. Vagabond Mystic cannot block vampires." Not in the middle
/// of a damage resolution step (LSJ 20001111); starting life is the
/// entering version's (advanced rules 5.5.2).
pub static VAGABOND_MYSTIC: CardDef = CardDef {
    name: "Vagabond Mystic",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::CannotBlockVampires),
    ])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetAllyHurt],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::NotInDamageResolution,
            ],
            &[Effect::LockSelf, Effect::BloodToTarget(1)],
        )
    }],
    ..CARD
};

/// "Wraith with 1 life. 1 strength, 1 bleed. You can burn this ally to give
/// a minion controlled by your predator or prey -1 stealth. You can burn
/// this ally as an action directed at an ally you control is announced to
/// have it fail." The stealth goes off the acting minion; the failure comes
/// after the acting Methuselah's own as-announced effects (LSJ 20081105)
/// and before any other (ANK 20190425); the failed action reached
/// resolution (NRA) and was not blocked. The -1 stealth comes from the
/// block window on, with no block attempt needed (rules-qa 66.1, LSJ
/// 20020612): not printed "as announced".
pub static SCREAMER: CardDef = CardDef {
    name: "Screamer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[Requirement::ActingByPredatorOrPrey],
            &[Effect::BurnSelf, Effect::ReduceStealth(1)],
        ),
        mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::Controller,
            &[Requirement::DirectedAtYourAlly],
            &[Effect::BurnSelf, Effect::ActionFails],
        ),
    ],
    ..CARD
};

/// "Unique ghoul with 5 life. 4 strength, 0 bleed. After this ally enters
/// play, burn an ally or retainer you control. This ally can enter combat
/// with a vampire as a Ⓓ action. Once each combat, this ally can discard a
/// card requiring Protean [pro] to prevent 2 damage. During any other
/// Methuselah's minion phase, a Tzimisce you control can burn 1 blood to
/// unlock this ally." The unlock is offered while the ally is locked.
pub static VOZHD_OF_SZCZECIN: CardDef = CardDef {
    name: "Vozhd of Szczecin, The",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryBurnAllyOrRetainer,
    ])],
    abilities: &[
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
        ]),
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Discipline("pro"),
            }),
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::DamagePending],
                &[Effect::Prevent(2)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorClan("Tzimisce"),
                    Requirement::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::OthersMinionPhase, Requirement::CardLocked],
                &[Effect::TargetBurnsBlood(1), Effect::UnlockSelf],
            )
        },
    ],
    ..CARD
};

/// "Zombie with 3 life. 2 strength, 0 bleed. This ally can enter combat
/// with a minion as a Ⓓ action. This ally cannot be the target of directed
/// actions requiring Dominate [dom] or Presence [pre]. In combat, strikes
/// made by this ally cannot be dodged. This ally cannot gain life
/// (instead, any life it would gain goes to the blood bank)." A dodge has
/// no effect on its strikes, but may still be played (LSJ 20030902-2).
pub static AGGRESSIVE_CORPSE: CardDef = CardDef {
    name: "Aggressive Corpse",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::ImmuneToDirectedActions(&["dom", "pre"])),
        Effect::Layer(Modifier::UndodgeableStrikes),
        Effect::CannotGainLife,
    ])],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    ..CARD
};

/// "Zombie with 6 life. 3 strength, 0 bleed. [obl] After this ally enters
/// play, burn it unless you remove an ally or vampire in your ash heap from
/// the game. This ally cannot gain life. This ally can enter combat with a
/// minion as a Ⓓ action that costs 1 life. [OBL] As above, and during the
/// first round of each combat, this ally can burn 1 life to get 1 press."
/// Its controller may decline the removal (LSJ 20030701-2); paying its last
/// life for the action, the action succeeds and the combat ends at once
/// (LSJ 20080512).
pub static ROTTING_BEHEMOTH: CardDef = CardDef {
    name: "Rotting Behemoth",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::EntryRemoveFromAshOrBurn,
            Effect::CannotGainLife,
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::EntryRemoveFromAshOrBurn,
            Effect::CannotGainLife,
        ]),
    ],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::NotControlled, Requirement::ActorReady],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayLife(1),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        // "During the first round of each combat": once in it (rules-qa
        // 58.7).
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatPress],
                Actor::Host,
                &[
                    Requirement::SuperiorVersion,
                    Requirement::FirstRound,
                    Requirement::LifeAtLeast(1),
                ],
                &[Effect::BurnOwnLife(1), Effect::Press],
            )
        },
    ],
    ..CARD
};

/// "Unique ghoul with 5 life. 4 strength, 0 bleed. After this ally enters
/// play, burn an ally or retainer you control. This ally can enter combat
/// with a vampire as a Ⓓ action. This ally can prevent 1 damage each round
/// of combat. During combat, this ally can burn 1 life to cancel a strike
/// card as it is played by the opposing minion, and its cost is not paid
/// (the minion chooses a strike again)." The canceled card is discarded
/// and replaced (spec §1.8.3).
pub static VOZHD_OF_GRAVESEND: CardDef = CardDef {
    name: "Vozhd of Gravesend, The",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryBurnAllyOrRetainer,
    ])],
    abilities: &[
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
        ]),
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            Limit::PerRound,
            &[Effect::Prevent(1)],
        ),
        // "During combat, this ally can": once each combat (rules-qa
        // 58.7).
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CardAsPlayed],
                Actor::Host,
                &[
                    Requirement::PlayedStrikeByOpponent,
                    Requirement::LifeAtLeast(1),
                ],
                &[
                    Effect::BurnOwnLife(1),
                    Effect::CancelPlayed { refund: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique ghoul with 5 life. 4 strength, 0 bleed. After this ally enters
/// play, burn an ally or retainer you control. This ally can enter combat
/// with a vampire as a Ⓓ action. This ally can play cards requiring basic
/// Animalism [ani] as a vampire with capacity 5. During your unlock phase,
/// this ally can steal any amount of blood (becoming life) from a Tzimisce
/// you control, not to exceed its starting life." Played as a vampire, its
/// life pays, its last life burns it (ANK 20180928-1, LSJ 20080512); it
/// meets one Discipline requirement, at basic level only (LSJ 20011217,
/// ANK 20180111), and does not have the Discipline (LSJ 19980303).
pub static VOZHD_OF_JUIZ_DE_FORA: CardDef = CardDef {
    name: "Vozhd of Juiz de Fora, The",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryBurnAllyOrRetainer,
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["ani"],
            capacity: 5,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
        ]),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorClan("Tzimisce"),
                    Requirement::BloodAtLeast(1),
                ],
            ),
            terms: Some(Terms::LifeFromTarget),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[Requirement::HostBelowStartingLife],
                &[Effect::StealBloodToHostX],
            )
        },
    ],
    ..CARD
};

/// "Wraith with 1 life. 1 strength, 1 bleed. [obl] This ally can perform
/// actions the turn it is recruited. Unlock this vampire if this is their
/// first successful recruit ally action this turn. This ally can play
/// non-action cards requiring basic Oblivion [obl] as a vampire. During
/// your unlock phase, burn this ally. [OBL] As above, but during your
/// unlock phase, you can burn 1 pool instead of burning this ally." It acts
/// only in its own Methuselah's minion phase (ANK 20200930); played as a
/// vampire, it counts as independent (LSJ 20020503).
pub static SPECTRAL_SERVITOR: CardDef = CardDef {
    name: "Spectral Servitor",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::ActsWhenRecruited,
            Effect::UnlockRecruiterOnFirst,
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["obl"],
                capacity: 1,
                non_action: true,
                non_ally: false,
                sect: Sect::Independent,
                strike_only: false,
                once_per_combat: false,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: false,
            })),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::ActsWhenRecruited,
            Effect::UnlockRecruiterOnFirst,
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["obl"],
                capacity: 1,
                non_action: true,
                non_ally: false,
                sect: Sect::Independent,
                strike_only: false,
                once_per_combat: false,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: false,
            })),
        ]),
    ],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::BasicVersion],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::SuperiorVersion],
            effects: &[Effect::BurnSelfUnlessPool(1)],
        },
    ],
    ..CARD
};

/// "Unique mortal with 1 life. 0 strength, 3 bleed." Recruited by a Ventrue
/// (the card's clan requirement); its type line is all its text.
pub static POLITICAL_ALLY: CardDef = CardDef {
    name: "Political Ally",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    ..CARD
};

/// "Unique mortal with 1 life. 0 strength, 0 bleed. Requires a ready
/// imbued. Moise may strike for 2R damage. He may take a +1 stealth action
/// to search your library (shuffle afterward) or hand for an equipment and
/// move it to any ready imbued you control (that imbued must meet the
/// requirements and pay the cost as normal)." (2 pool.) Recruited by a
/// ready imbued: a minion card's requirement is its player's (rulebook
/// "Requirements"). The imbued chosen as the action is announced
/// (choices at declaration), its own action (undirected); the equipment
/// found at success, as Magic of the Smith's.
pub static MOISE_KASAVUBU: CardDef = CardDef {
    name: "Moise Kasavubu",
    modes: &[ModeDef {
        requires: &[Requirement::ActorImbued],
        ..recruit(&[Effect::DeclareAction(ActionKind::Recruit)])
    }],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetImbued,
                    Requirement::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::SearchEquipForTarget,
            ],
        ),
    ],
    ..CARD
};

/// "Unique mummy with 2 life. 2 strength, 1 bleed. During an action,
/// Saatet-ta can lock to give a Follower of Set you control +1 stealth, +1
/// intercept, or +1 bleed. If she is burned, shuffle her into her owner's
/// library." Follower of Set is the clan's V5 name, Ministry. The stealth to
/// the acting Follower when needed, the intercept to one attempting to
/// block when needed, the bleed during a bleed action before it resolves
/// (ANK 20231124); usable the turn she is recruited (ANK 20180517).
/// Shuffled when burned, still burned (ANK 20200813); not when discarded
/// (RTR 20010711).
pub static SAATET_TA: CardDef = CardDef {
    name: "Saatet-ta",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::OtherActingControlled,
                    Requirement::OtherActingClan("Ministry"),
                    Requirement::StealthNeeded,
                ],
                &[Effect::LockSelf, Effect::AddStealth(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::YourAttemptNeedsIntercept,
                    Requirement::AttemptingClan("Ministry"),
                ],
                &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::IsBleed,
                    Requirement::OtherActingControlled,
                    Requirement::OtherActingClan("Ministry"),
                ],
                &[Effect::LockSelf, bleed(1, false)],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Unique mortal with 2 life. 0 strength, 0 bleed. Carlton can strike: 1R
/// damage. Once each combat, he can strike: dodge. Carlton gets +1
/// intercept against vampires. During your discard phase, you can burn
/// Carlton to burn a vampire who has committed diablerie since your last
/// turn." Since the end of your last turn, your current one included (LSJ
/// 20020429), the turn he is recruited too (ANK 20180517); any vampire,
/// yours or in torpor included.
pub static CARLTON_VAN_WYK: CardDef = CardDef {
    name: "Carlton Van Wyk",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostInterceptVsVampires {
            n: 1,
            who: Bearer::Any,
        }),
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        DODGE_EACH_COMBAT,
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetDiablerieSinceYourLastTurn,
                ],
            ),
            ..mode_of(
                &[Window::DiscardPhase],
                Actor::Controller,
                &[],
                &[Effect::BurnSelf, Effect::BurnTargetMinion],
            )
        },
    ],
    ..CARD
};

/// "Unique wraith with 1 life. 1 strength, 1 bleed. Fiorella can lock to
/// give another wraith or zombie ally you control +1 stealth or +1
/// intercept." (1 pool; Path of Death and the Soul.) The turn she is
/// recruited too (ANK 20180517).
pub static FIORELLA: CardDef = CardDef {
    name: "Fiorella, Empty One",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::HostUnlocked,
                Requirement::OtherActingControlled,
                Requirement::ActingAllyOf(WRAITH_OR_ZOMBIE_LABELS),
                Requirement::StealthNeeded,
            ],
            &[Effect::LockHost, Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::HostUnlocked,
                Requirement::AttemptingAllyOf(WRAITH_OR_ZOMBIE_LABELS),
                Requirement::YourAttemptNeedsIntercept,
            ],
            &[Effect::LockHost, Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Zombie with 3 life. 3 strength, 1 bleed. [obl] or [tha] During your
/// unlock phase, this ally burns 1 life. This ally can enter combat with a
/// minion as a Ⓓ action. [OBL] or [THA] As above, but this ally has 4
/// life." (2 blood; Path of Death and the Soul.)
pub static FREAKISH_CONGLOMERATION: CardDef = CardDef {
    name: "Freakish Conglomeration",
    modes: &[
        recruit(&[Effect::DeclareAction(ActionKind::Recruit)]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Version(crate::library::Body {
                life: 4,
                strength: 3,
                bleed: 1,
            }),
        ]),
    ],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "Zombie with 2 life. 1 strength, 1 bleed. [obl] This ally can burn 1
/// life to prevent 1 damage to another copy of this ally you control in
/// combat. This ally cannot have or use equipment. [OBL] As above, and
/// during a bleed action, this ally can burn 1 life from another copy of
/// this ally you control to get +1 bleed." (2 blood; Path of Death and the
/// Soul.)
pub static GRAVEBOUND_DRONE: CardDef = CardDef {
    name: "Gravebound Drone",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::NoEquipmentHeld),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::NoEquipmentHeld),
        ]),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::ForOwnCombatant,
            &[
                Requirement::OwnCombatantOtherCopy,
                Requirement::HostBloodAtLeast(1),
                Requirement::DamagePending,
            ],
            &[Effect::HostBurnLife(1), Effect::Prevent(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetOtherCopyControlled],
            ),
            // "During a bleed action": once in it (6.6, as Bone Shambler
            // 42.9).
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[
                    Requirement::SuperiorVersion,
                    Requirement::ActorActing,
                    Requirement::IsBleed,
                ],
                &[Effect::TargetBurnLife(1), PLUS_ONE_BLEED],
            )
        },
    ],
    ..CARD
};

/// "Unique wraith with 1 life. 1 strength, 1 bleed. The Heartrender can
/// remove itself from the game to burn a non-wraith non-zombie ally or
/// retainer as a +1 stealth Ⓓ action." (1 pool; Path of Death and the
/// Soul.) Removed as the action succeeds (rules-qa 55.4).
pub static HEARTRENDER: CardDef = CardDef {
    name: "Heartrender",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetAlly,
                    Requirement::TargetAllyNotOf(WRAITH_OR_ZOMBIE_LABELS),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::RemoveActorToBurnTarget,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::RemoveActorToBurnTarget,
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique changeling with 1 life. 0 strength, 1 bleed. Once each combat,
/// Mylan can strike: dodge. He can unlock a ready non-Camarilla vampire
/// with capacity 8 or more as a +1 stealth action. Mylan cannot block
/// vampires." (1 pool.) The unlock is undirected at a vampire of his
/// controller's, directed otherwise (PIB 20121028).
pub static MYLAN_HORSEED: CardDef = CardDef {
    name: "Mylan Horseed",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::CannotBlockVampires),
    ])],
    abilities: &[
        DODGE_EACH_COMBAT,
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetSectNot(Sect::Camarilla),
                    Requirement::TargetCapacityAtLeast(8),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
    ],
    ..CARD
};

/// "Mage with 2 life. 0 strength, 1 bleed. Nephandus can strike: 1R damage.
/// Nephandus gets 1 optional press each combat. Nephandus can burn a
/// vampire in torpor to gain 1 life as a Ⓓ action. Each strike or damaging
/// effect made by the opposing minion against Nephandus in combat inflicts
/// 1 less damage." (Tremere antitribu; 2 pool.) The reduction before
/// prevention, unpreventable damage included (LSJ 20100519), a strike's
/// damage after combat too (LSJ 20080630), not environmental damage (PIB
/// 20111017), an aim's add-on not reduced again (LSJ 20091123-2); his life
/// may exceed his starting life (ANK 20171109).
pub static NEPHANDUS: CardDef = CardDef {
    name: "Nephandus",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::OpposingDamageLess(1)),
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(&[Window::CombatPress], Actor::Host, &[], &[Effect::Press])
        },
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
                Effect::AddHostBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "Unique mage with 2 life. 1 strength, 2 bleed. Requires an infernal
/// vampire. Veneficti has +1 stealth. He can steal a demon ally or burn a
/// demon retainer as a Ⓓ action. He cannot be the target of a directed
/// action performed by an ally or a vampire with capacity 6 or less."
/// (Baali; 1 pool.) The steal at another Methuselah's ally, the burn at
/// any retainer, his own Methuselah's undirected (D12). The burn option
/// needs only infernal vampires in torpor (LSJ 20091203), not a copy in
/// play (LSJ 20100203-2).
pub static VENEFICTI: CardDef = CardDef {
    name: "Veneficti",
    modes: &[ModeDef {
        requires: &[Requirement::ActorInfernal],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::NotDirectedByAllyOrCapacityAtMost(6)),
        ])
    }],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetAllyCard(CardFilter::HasLabel(Label::Demon)),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetAlly,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetCard(CardFilter::HasLabel(Label::Demon)),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "Demon with 5 life. 3 strength, 1 bleed, flight [FLIGHT]. Infernal.
/// Herald of Topheth can play cards requiring basic Daimoinon [dai], basic
/// Potence [pot] and/or basic Presence [pre] as a vampire with capacity 5.
/// It can enter combat with a minion as a Ⓓ action. If it has 4 or fewer
/// life during your unlock phase, it gains 1 life." (Baali; 3 pool;
/// owner-added: a demon for Veneficti.) Infernal: it does not unlock as
/// normal, its controller may burn 1 pool to unlock it; played as a
/// vampire, it counts as Independent (LSJ 20020503) and meets the basic
/// Discipline without having it (LSJ 19980303); its rush at another
/// Methuselah's minion (rules-qa 17.3); its flight generated (`Label::Flight`,
/// rules-qa 84.37).
pub static HERALD_OF_TOPHETH: CardDef = CardDef {
    name: "Herald of Topheth",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["dai", "pot", "pre"],
            capacity: 5,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(4)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Werewolf with 3 life. 2 strength, 0 bleed. Renegade Garou gets an
/// additional strike (limited) each round and an optional maneuver each
/// combat. He may enter combat with a minion controlled by another
/// Methuselah as a +1 stealth Ⓓ action. If Renegade Garou has 2 or fewer
/// life during your unlock phase, he gains 1 life from the blood bank."
/// (Gangrel; 5 pool.) The additional strike mandatory (PIB 20121028), after
/// the normal pair, taking the limited slot.
pub static RENEGADE_GAROU: CardDef = CardDef {
    name: "Renegade Garou",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::AdditionalStrikeEachRound),
    ])],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
            ..enter_combat(&[Requirement::NotControlled, Requirement::ActorReady])
        },
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(2)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Unique ghoul with 4 life. 1 strength, 1 bleed. Gregory can steal 1
/// blood (becoming life) from a vampire controlled by another Methuselah as
/// a +1 stealth Ⓓ action. He can burn a vampire in torpor to gain 2 life as
/// a Ⓓ action. During your unlock phase, Gregory burns 1 life." (2 pool.)
/// From a vampire with no blood too (RTR 20010711); the two actions not
/// cross-restrictive (LSJ 20100909); his life over his starting life.
pub static GREGORY_WINTER: CardDef = CardDef {
    name: "Gregory Winter",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::NotControlled],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
                Effect::AddHostBlood(2),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        // An ally's life is its blood: at 0, burned.
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "Unique werewolf with 4 life. 2 strength, 0 bleed. Red List. Ossian may
/// enter combat with any vampire as a +1 stealth Ⓓ action. In the first
/// round of combat with a vampire who has played a card that requires
/// Auspex during this action, that vampire cannot use any maneuvers or
/// strikes. Ossian gains 1 life at the end of each round for each blood
/// the opposing vampire used to heal damage or prevent destruction that
/// round." (3 pool.) The Auspex clause in any action (LSJ 20050201); range
/// set by an effect still (LSJ 20100827); an Auspex strike before any
/// Auspex card is legal (ANK 20210614); the life after the presses, a
/// round ended early too (RTR 20030519), over his starting life (ANK
/// 20171109). Red List as printed (`Modifier::HostRedList`).
pub static OSSIAN: CardDef = CardDef {
    name: "Ossian",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::FreezesAuspexFoeFirstRound),
        Effect::Layer(Modifier::LifePerFoeBloodLost),
        Effect::Layer(Modifier::HostRedList),
    ])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..CARD
};

/// "Mortal with 1 life. 1 strength, 0 bleed. Lock after resolution of an
/// unsuccessful action to inflict 1 damage on the acting vampire. Only one
/// Neighborhood Watch Commander can lock to inflict damage each action." (2
/// blood.) Any Methuselah's action, blocked or failed; normal damage out
/// of combat (the vampire burns its blood, else goes to torpor).
pub static NEIGHBORHOOD_WATCH_COMMANDER: CardDef = CardDef {
    name: "Neighborhood Watch Commander",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            Requirement::HostReady,
            Requirement::HostUnlocked,
            Requirement::ActionUnsuccessful,
            Requirement::ActingVampire,
            Requirement::NoWatchDamageThisAction,
        ],
        &[Effect::LockHost, Effect::WatchDamagesActing(1)],
    )],
    ..CARD
};

/// "Wraith with 2 life. 2 strength, 1 bleed. During your unlock phase, if
/// you control fewer copies of Emerald Legionnaire than ready unique
/// Harbinger of Skulls, you can remove 7 cards in your ash heap from the
/// game to move an Emerald Legionnaire from your ash heap to the ready
/// region with 2 life." (Harbinger of Skulls; 1 pool.) Used by a ready one
/// (ANK 20180511-1); the new one is put in play, not recruited: no
/// requirement or cost, it may act this turn and use this at once (ANK
/// 20180509). It comes out of the ash heap first, then the 7 cards go.
pub static EMERALD_LEGIONNAIRE: CardDef = CardDef {
    name: "Emerald Legionnaire",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[
            Requirement::HostReady,
            Requirement::FewerCopiesThanReadyOfClan("Harbinger of Skulls"),
            Requirement::AshHasAlly(&[CardFilter::Named("Emerald Legionnaire")]),
            Requirement::AshAtLeast(8),
        ],
        &[
            Effect::RaiseNamedAllyFromAsh("Emerald Legionnaire"),
            Effect::RemoveOwnAshCards(7),
        ],
    )],
    ..CARD
};

/// "Ghoul with 1 life. 1 strength, 0 bleed. Procurer may move 1 blood from
/// the blood bank to a ready vampire you control as a +2 stealth action."
/// (2 blood.)
pub static PROCURER: CardDef = CardDef {
    name: "Procurer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetVampire,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(2),
            Effect::BloodToTarget(1),
        ],
    )],
    ..CARD
};

/// "Unique demon with 2 life. 1 strength, 3 bleed. Requires an infernal
/// vampire. [dai] Infernal Servitor can perform actions the turn it is
/// recruited. Remove it from the game if you control no infernal vampires,
/// or after it performs a successful action. [DAI] As above, and Infernal
/// Servitor can play cards requiring basic Daimoinon [dai] and/or basic
/// Obfuscate [obf] as a vampire." (1 pool.) Acting the turn it is recruited
/// only in its own minion phase (ANK 20200930); as a vampire, independent
/// (LSJ 20020503), at basic level only (ANK 20180111), the Disciplines not
/// its own (LSJ 19980303). The removals read as each step settles and as
/// its action ends.
pub static INFERNAL_SERVITOR: CardDef = CardDef {
    name: "Infernal Servitor",
    modes: &[
        ModeDef {
            requires: &[Requirement::ActorInfernal],
            ..recruit(&[
                Effect::DeclareAction(ActionKind::Recruit),
                Effect::ActsWhenRecruited,
                Effect::RemovedAfterSuccessOrWithoutInfernal,
            ])
        },
        ModeDef {
            requires: &[Requirement::ActorInfernal],
            ..recruit(&[
                Effect::DeclareAction(ActionKind::Recruit),
                Effect::ActsWhenRecruited,
                Effect::RemovedAfterSuccessOrWithoutInfernal,
                Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                    disciplines: &["dai", "obf"],
                    capacity: 1,
                    non_action: false,
                    non_ally: false,
                    sect: Sect::Independent,
                    strike_only: false,
                    once_per_combat: false,
                    combat_only: false,
                    once_per_turn: false,
                    one_of_combo: false,
                })),
            ])
        },
    ],
    ..CARD
};

/// "Unique mage with 2 life. 0 strength, 2 bleed. Thadius Zho can strike: 2R
/// damage. He gets 1 optional maneuver each combat. He can burn 1 blood from
/// a vampire as a +1 stealth Ⓓ action." Any vampire, in torpor too.
pub static THADIUS_ZHO: CardDef = CardDef {
    name: "Thadius Zho",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        printed_action(
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "Unique wraith with 1 life. 0 strength, 1 bleed. Tye can burn a
/// non-ready minion as a Ⓓ action; if that action is successful, you can
/// move a library card from your ash heap to your hand (discard down
/// afterward). He is immune to non-aggravated damage." (3 pool; Giovanni.)
/// A minion in torpor, any Methuselah's (D11); the card picked as the
/// action succeeds (D1), a fizzle too (rules-qa 78.38); immune: none of
/// it lands, unpreventable or outside combat too (LSJ 20010627).
pub static TYE_COOPER: CardDef = CardDef {
    name: "Tye Cooper",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::ImmuneNonAggravated,
    ])],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[Requirement::TargetInTorpor]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetMinion,
            Effect::AshCardToHandOnSuccess(CardFilter::Any),
        ],
    )],
    ..CARD
};

/// "Unique wraith with 1 life. 0 strength, 0 bleed. Ponticulus gets +1
/// intercept during actions directed at you. He can lock to give any
/// Tremere +1 intercept. He is immune to non-aggravated damage. He cannot
/// act and he cannot have or use equipment." Any Methuselah's Tremere
/// attempting to block, while it needs intercept (rules-qa 3.2); immune:
/// none of the damage lands (LSJ 20010627). Blocking is no action: he
/// still blocks.
pub static PONTICULUS: CardDef = CardDef {
    name: "Ponticulus",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostInterceptDirectedAtYou {
            n: 1,
            who: Bearer::Any,
        }),
        Effect::ImmuneNonAggravated,
        Effect::Layer(Modifier::NoEquipmentHeld),
        Effect::Layer(Modifier::OnlyActions(&[])),
    ])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::HostUnlocked,
            Requirement::AnyAttemptNeedsIntercept,
            Requirement::AttemptingClan("Tremere"),
        ],
        &[Effect::LockHost, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Mortal with 1 life. 1 strength, 1 bleed. Dark Web Procurer can search
/// your library (shuffle afterward) for a non-unique equipment card costing
/// 1 or fewer pool and equip with it as a +1 stealth action (requirements
/// and cost apply as normal)." An equip action (TOM 19960130), not the
/// same action as equipping that card from hand (ANK 20180817); a blood
/// cost is no pool (a cap read narrowly, rules-qa default readings).
pub static DARK_WEB_PROCURER: CardDef = CardDef {
    name: "Dark Web Procurer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchEquip(&[
                CardFilter::NonUniqueEquipment,
                CardFilter::PoolCostAtMost(1),
            ]),
        ],
    )],
    ..CARD
};

/// "Unique ghoul with 2 life. 2 strength, 1 bleed. Requires an Anarch.
/// Vivienne can play cards requiring basic Celerity [cel] and/or Fortitude
/// [for] as an Anarch vampire. Vampires you control get -1 stealth during
/// political actions. A vampire you control can give another Methuselah
/// control of Vivienne as a Ⓓ action. A vampire controlled by another
/// Methuselah can steal Vivienne as a Ⓓ action." Anarch for those cards
/// only (ANK 20230417); a ghoul is no mortal (ANK 20200203-2); her last
/// life on a card (ANK 20180928-1, LSJ 20080512, LSJ 20060409) and no
/// diablerie (RTR 19970630) as for any ally playing as a vampire.
pub static VIVIENNE_GEROUX: CardDef = CardDef {
    name: "Vivienne Géroux",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["cel", "for"],
            capacity: 1,
            non_action: false,
            non_ally: false,
            sect: Sect::Anarch,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
        Effect::Layer(Modifier::OwnMinionsStat {
            stat: Stat::Stealth,
            n: -1,
            vampires: true,
            during: &[ActionKind::Political],
        }),
    ])],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Seat, &[Requirement::NotSelf]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorVampire, Requirement::YouControlThisCard],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::TargetSeatTakesSourceAlly,
                ],
            )
        },
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::OthersControlThisCard,
        ]),
    ],
    ..CARD
};

/// "Unique wraith with 1 life. 0 strength, 0 bleed. If a Giovanni you
/// control is in combat, you can lock Giulia before range is determined to
/// set the range for the round to close." (Giovanni; 1 blood.) The turn
/// she is recruited too (ANK 20180517); an earlier range set has priority
/// (PIB 20120214), none resets it (RTR 19970630, ANK 20180720).
pub static GIULIA_GIOVANNI_ABRUZZINA: CardDef = CardDef {
    name: "Giulia Giovanni Abruzzina",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::ForOwnCombatant,
        &[
            Requirement::HostOutOfCombat,
            Requirement::HostReady,
            Requirement::HostUnlocked,
            Requirement::ActorClan("Giovanni"),
        ],
        &[Effect::LockHost, Effect::SetRange(Range::Close)],
    )],
    ..CARD
};

/// "Unique wraith with 2 life. 1 strength, 1 bleed. If another minion you
/// control is in combat, Gianna can lock and burn herself to burn an
/// equipment on the opposing minion, or lock during normal strike
/// resolution to inflict 1 unpreventable damage on the opposing minion."
/// (Giovanni; 1 pool.) The turn she is recruited too (ANK 20180517); an
/// equipment committed as the strike burned voids it (PIB 20141026); the
/// damage at this round's normal strike resolution, not once combat ends
/// first (ANK 20211130), chosen once strikes are.
pub static GIANNA_DI_CANNETO: CardDef = CardDef {
    name: "Gianna di Canneto",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::ForOwnCombatant,
                &[
                    Requirement::HostOutOfCombat,
                    Requirement::HostReady,
                    Requirement::HostUnlocked,
                ],
                &[Effect::LockHost, Effect::BurnTargetCard, Effect::BurnSelf],
            )
        },
        mode_of(
            &[Window::CombatBeforeResolution],
            Actor::ForOwnCombatant,
            &[
                Requirement::HostOutOfCombat,
                Requirement::HostReady,
                Requirement::HostUnlocked,
                Requirement::NoCombatEndsStrike,
            ],
            &[Effect::LockHost, Effect::ResolutionDamageThisRound(1)],
        ),
    ],
    ..CARD
};

/// Nocturn plays non-ally cards requiring basic Obtenebration [obt] as an
/// independent vampire of capacity 1 (LSJ 20020503).
const NOCTURN_AS_VAMPIRE: Modifier = Modifier::PlaysAsVampire(AsVampire {
    disciplines: &["obt"],
    capacity: 1,
    non_action: false,
    non_ally: true,
    sect: Sect::Independent,
    strike_only: false,
    once_per_combat: false,
    combat_only: false,
    once_per_turn: false,
    one_of_combo: false,
});

/// "Demon with 1 life. 1 strength, 1 bleed. [obt] Nocturn can perform
/// actions the turn it is recruited. Unlock this vampire if this is their
/// first successful recruit ally action this turn. Nocturn can play
/// non-ally cards requiring basic Obtenebration [obt] as a vampire. Burn
/// Nocturn during your unlock phase. [OBT] As above, and this vampire can
/// perform this action again this turn, with the cost increased by 1 blood
/// (cumulative)." (1 blood.) It acts only in its own Methuselah's minion
/// phase (ANK 20200930); its last life paid for a card as a vampire (ANK
/// 20180928-1, LSJ 20080512, LSJ 20060409); no diablerie (RTR 19970630);
/// its grant meets one requirement, gives no Discipline (LSJ 20011217, LSJ
/// 19980303, ANK 20180111). Each [OBT] recruit that succeeds grants one
/// more, each costing +1 blood for each this turn.
pub static NOCTURN: CardDef = CardDef {
    name: "Nocturn",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::ActsWhenRecruited,
            Effect::UnlockRecruiterOnFirst,
            Effect::Layer(NOCTURN_AS_VAMPIRE),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::ActsWhenRecruited,
            Effect::UnlockRecruiterOnFirst,
            Effect::MayRepeatThisTurn,
            Effect::Layer(NOCTURN_AS_VAMPIRE),
        ]),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Unique ghoul with 2 life. 1 strength, 1 bleed. Requires an anarch. Grey
/// may play cards that require Celerity [cel] or Potence [pot] as an Anarch
/// vampire. During your unlock phase, if Grey has only 1 life, any ready
/// anarch may burn a blood to add 1 life to him." Not Anarch (ANK 20230417).
/// One of its controller's anarchs: their choice.
pub static GREY_THORNE: CardDef = CardDef {
    name: "Grey Thorne",
    modes: &[ModeDef {
        requires: &[ANARCH],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["cel", "pot"],
                capacity: 1,
                non_action: false,
                non_ally: false,
                sect: Sect::Anarch,
                strike_only: false,
                once_per_combat: false,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: true,
            })),
        ])
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AnarchMayHealHost],
    }],
    ..CARD
};

/// "Mortal with 1 life. 0 strength, 2 bleed. Billionaire may lock to reduce
/// the cost of an equipment or location you or any of your minions play by 1
/// pool. Only one Billionaire may be used to reduce the cost of a given
/// card." (Toreador antitribu; 3 pool.) Announced with the card; usable the
/// turn it is recruited (ANK 20180517).
pub static ECCENTRIC_BILLIONAIRE: CardDef = CardDef {
    name: "Eccentric Billionaire",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::CostSource(CostSource::Billionaire)),
    ])],
    ..CARD
};

/// "Unique demon with 1 life. 1 strength, 0 bleed. Impundulu has flight
/// [FLIGHT], gets one optional maneuver each combat, and may strike: 1R
/// damage. He may steal 1 blood or life from a minion as a +1 stealth Ⓓ
/// action." On a vampire with no blood too (RTR 20010711); undirected at
/// one's own (ANK 20180917).
pub static IMPUNDULU: CardDef = CardDef {
    name: "Impundulu",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        printed_action(
            target(TargetKind::Minion, &[Requirement::OtherThanActor]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "Unique werewolf with 5 life. 1 strength, 0 bleed. Requires a magaji.
/// The Remnant gets +1 strength for each life it has. The Remnant may enter
/// combat with any minion as a Ⓓ action. If any effect does more than 2
/// damage to the Remnant, ignore the excess. If the Remnant has 4 or fewer
/// life during your unlock phase, it gains 1 life from the blood bank."
/// Each strike an effect, each out-of-combat damage one.
pub static REMNANT_OF_THE_ENDLESS_STORM: CardDef = CardDef {
    name: "Remnant of the Endless Storm",
    modes: &[ModeDef {
        requires: &[Requirement::ActorTitleIn(&[TitleClass::Magaji])],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::StrengthPerLife),
            Effect::Layer(Modifier::DamageCapPerEffect(2)),
        ])
    }],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(4)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Werewolf with 3 life. 1 strength, 1 bleed. The Runner may play cards
/// that require Animalism [ani] as a vampire and may burn 1 life to get +1
/// stealth. If he successfully bleeds, you may look at the target
/// Methuselah's hand. A vampire stealing life from the Runner takes 1
/// damage for each point stolen. If the Runner has 2 or fewer life during
/// your unlock phase, he gains 1 life." (Akunanse.) Independent as a
/// vampire (LSJ 20020503); the damage environmental (RTR 19970630), with
/// the strikes (ANK 20200517-2); the look free, taken.
pub static TUNNEL_RUNNER: CardDef = CardDef {
    name: "Tunnel Runner",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["ani"],
            capacity: 1,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
        Effect::Layer(Modifier::StealersTakeDamage),
    ])],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            Requirement::HostBloodAtLeast(1),
            Requirement::ActorActing,
            Requirement::StealthNeeded,
        ],
        &[Effect::HostBurnLife(1), Effect::AddStealth(1)],
    )],
    riders: &[
        Rider {
            hook: Hook::OwnBleedSuccessful,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::PeekBledHandIfBearer],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::HostBloodAtMost(2)],
            effects: &[Effect::AddHostBlood(1)],
        },
    ],
    ..CARD
};

/// "Unique dhampir with 2 life. 1 strength, 0 bleed. Requires 2 or more
/// Gehenna events in play. Alia can play cards requiring basic Auspex [aus]
/// and/or basic Obeah [obe] as a vampire. She can move a vampire from your
/// torpor region to your ready region as a +1 stealth action. Actions
/// directed at her cost +1 pool." Playing as a vampire, her life pays and
/// her last life burns her (ANK 20180928-1, LSJ 20080512), one Discipline
/// requirement met, basic only (LSJ 20011217, ANK 20180111), Independent
/// (LSJ 20020503); the pool paid by the acting Methuselah as it resolves.
pub static ALIA: CardDef = CardDef {
    name: "Alia, God's Messenger",
    modes: &[ModeDef {
        requires: &[Requirement::GehennaInPlay(2)],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["aus", "obe"],
                capacity: 1,
                non_action: false,
                non_ally: false,
                sect: Sect::Independent,
                strike_only: false,
                once_per_combat: false,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: false,
            })),
            Effect::Layer(Modifier::DirectedAtBearerCostsPool {
                n: 1,
                who: Bearer::Any,
            }),
        ])
    }],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetInTorpor,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::TargetLeavesTorpor,
        ],
    )],
    ..CARD
};

/// "Unique ghoul with 1 life. 0 strength, 0 bleed. If the action to recruit
/// Repo Man is successful, unlock the acting minion at the end of the turn.
/// Repo Man can retrieve the first vehicle you find in your library as a +2
/// stealth action. You then place the vehicle on any ready minion you
/// control who meets the requirements of the card (pay cost to equip as
/// normal). If none of your ready minions meet the requirements of the
/// card, the card is burned without cost. Shuffle afterward." The cost
/// paid if a minion can, even ousting (RTR 19941109, RTR 20010711); a
/// ghoul, not mortal (ANK 20200203-2).
pub static REPO_MAN: CardDef = CardDef {
    name: "Repo Man",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::RecruiterUnlocksAtEndOfTurn,
    ])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::EquipFound),
            Effect::AddStealth(2),
            Effect::EquipFirstFound {
                label: Some(Label::Vehicle),
                on_any_own: true,
            },
        ],
    )],
    ..CARD
};

/// "Unique werewolf with 3 life. 2 strength, 0 bleed. Requires a ready
/// anarch. If the action to recruit this ally is blocked, the acting anarch
/// goes to torpor. This werewolf must enter combat with any minion
/// controlled by another Methuselah as a Ⓓ action. He gets one optional
/// press each combat. This werewolf does not unlock as normal during your
/// unlock phase. If he is locked during your unlock phase, burn him." The
/// torpor among the "if blocked" effects, before any other card (ANK
/// 20220116); unlocked after his action, he is free (LSJ 20090226);
/// unlocked during the unlock phase, he stays (LSJ 20031014); his text
/// whatever his subtype (LSJ 20100212).
pub static CRY_WOLF: CardDef = CardDef {
    name: "Cry Wolf",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Anarch])],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::IfBlocks(BlockRider::ActingToTorpor),
            Effect::Layer(Modifier::HostCombatPress(1)),
            Effect::Layer(Modifier::HostDoesNotUnlock),
        ])
    }],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[Requirement::NotControlled, Requirement::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::MandatoryAction,
            Effect::EnterCombatWithTarget,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhaseEnd,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostLocked],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Unique animal with 2 life. 2 strength, 0 bleed. This ally can steal 1
/// blood or life from a minion controlled by another Methuselah as a +1
/// stealth Ⓓ action. This ally gets +1 bleed for each life above 2 it has.
/// This ally gets 1 optional maneuver each combat." (2 pool; Nosferatu.)
/// Its life read live.
pub static CAOERA: CardDef = CardDef {
    name: "Cãoera",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BleedPerLifeAbove(2)),
    ])],
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[Requirement::NotControlled]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
        MANEUVER_EACH_COMBAT,
    ],
    ..CARD
};

/// "Unique mortal with 2 life. 1 strength, 1 bleed. Government. Ron can
/// prevent 1 damage each combat. He can strike: 1R damage. If another
/// minion you control is in combat, he can lock during the press step to
/// inflict 1 unpreventable damage on the opposing minion." (2 pool.) The
/// lock from out of that combat (Alejandro Aguirre's shape).
pub static RON_ZERTNERT: CardDef = CardDef {
    name: "Ron Zertnert, S.A.D. Agent",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::DamagePending],
                &[Effect::Prevent(1)],
            )
        },
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        mode_of(
            &[Window::CombatPress],
            Actor::HostOutOfCombat,
            &[
                Requirement::HostReady,
                Requirement::HostUnlocked,
                Requirement::OwnMinionInCombat,
            ],
            &[Effect::LockHost, Effect::DamageOpposingOwnCombatantNow(1)],
        ),
    ],
    ..CARD
};

/// "Unique mortal with 2 life. 1 strength, 0 bleed. While Father Anthony is
/// in combat with a vampire, cards requiring 1 or more Disciplines cost that
/// vampire +1 blood. Once each combat, Father Anthony can strike: dodge or
/// strike: stun the opposing minion." (1 pool.) Cards played using a
/// Discipline (rules-digest D29); one use a combat, either strike; the stun
/// at close range, as it lands (Mind Numb's lock and next unlock skipped).
pub static FATHER_ANTHONY: CardDef = CardDef {
    name: "Father Anthony",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::OpposingVampireDisciplineCardsCost(1)),
    ])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatStrikeDeclaration],
                Actor::Host,
                &[],
                &[Effect::Strike(StrikeKind::Dodge)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatStrikeDeclaration],
                Actor::Host,
                &[],
                &[
                    Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                    Effect::StunOpponentOnHit,
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique wraith with 1 life. 0 strength, 0 bleed. Burn this ally unless
/// you remove three cards in your ash heap from the game. After a minion
/// successfully bleeds you (for 1 or more), you can shuffle this ally into
/// your library to inflict 2 damage on the acting minion." (Hecata.) Any
/// three cards of the ash heap, burned vampires included (rules-digest
/// §3.18); the shuffle the price, then the damage.
pub static MULHER_DE_BRANCO: CardDef = CardDef {
    name: "Mulher de Branco",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryRemoveAshCardsOrBurn(3),
    ])],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::BleedSuccessful,
        ],
        &[Effect::ShuffleHostIntoLibrary, Effect::DamageActingNow(2)],
    )],
    ..CARD
};

/// "Unique changeling with 3 life. 1 strength, 1 bleed. During an action
/// performed by a minion you control, you can lock Iara to give a blocking
/// minion -1 intercept; if that action is blocked, instead of resolving the
/// block, Iara enters combat with and locks the blocking minion." (2 pool;
/// Malkavian.) As a minion attempts to block (Lambreta's window); once, by
/// the lock; the acting minion out of the combat (`StandInIfBlocked`).
pub static IARA: CardDef = CardDef {
    name: "Iara",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[mode_of(
        &[Window::ActionBlockAttempt],
        Actor::Host,
        &[Requirement::OwnActing, Requirement::HostUnlocked],
        &[
            Effect::LockHost,
            Effect::AttemptingIntercept(-1),
            Effect::StandInIfBlocked,
        ],
    )],
    ..CARD
};

/// "Unique mortal with 1 life. 1 strength, 1 bleed. Put up to three
/// equipment cards from your hand and/or ash heap on Aaron, face down and
/// out of play (you can look at the cards at any time). Minions you control
/// can equip with one of those cards (face up) as a +1 stealth equip
/// action." (2 pool.) As he enters play, hand cards first (replaced); the
/// card equipped named with the action (rules-digest D1), one ability a
/// stored card (Delivery Truck's equip, requirements and cost as normal).
pub static AARON_FLETCHER: CardDef = CardDef {
    name: "Aaron Fletcher, Silent Investor",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryStoreEquipmentUpTo(3),
    ])],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorMayEquipStored(0),
            ],
            &[
                Effect::DeclareAction(ActionKind::EquipFound),
                Effect::AddStealth(1),
                Effect::EquipStored(0),
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorMayEquipStored(1),
            ],
            &[
                Effect::DeclareAction(ActionKind::EquipFound),
                Effect::AddStealth(1),
                Effect::EquipStored(1),
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorMayEquipStored(2),
            ],
            &[
                Effect::DeclareAction(ActionKind::EquipFound),
                Effect::AddStealth(1),
                Effect::EquipStored(2),
            ],
        ),
    ],
    ..CARD
};

/// "Unique changeling with 1 life. 1 strength, 0 bleed. Draeven can lock to
/// prevent 1 damage inflicted in combat on a Kiasyd. Cards requiring
/// Chimerstry [chi] can neither be played while he is acting, blocking, or
/// in combat, nor target him." Usable the turn he is recruited (ANK
/// 20180517); any Methuselah's Kiasyd, in his own combat too (the text
/// sets no bar); the play bar is the mode played, the target bar any card
/// printing [chi] (rules-digest D29); both bind every Methuselah.
pub static DRAEVEN_SOFTFOOT: CardDef = CardDef {
    name: "Draeven Softfoot",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::ShunsDiscipline(&["chi"])),
    ])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetInCombatWithDamage,
                Requirement::TargetClan("Kiasyd"),
            ],
        ),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::HostAnyCombat,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::PreventOnTarget(1)],
        )
    }],
    ..CARD
};

/// "Mortal with 2 life. 0 strength, 0 bleed. This ally cannot perform
/// actions. During an action directed at you (or a card you control), this
/// ally can burn 1 life to get +1 intercept. Burn this ally if he blocks a
/// vampire, before block resolution." Once each action (rules-digest D7);
/// burned blocking a vampire, the action is blocked with no combat (rules-qa
/// 53.1).
pub static MEMBER_OF_THE_ENTOURAGE: CardDef = CardDef {
    name: "Member of the Entourage",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::OnlyActions(&[])),
    ])],
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::HostAttempting,
            Requirement::HostBloodAtLeast(1),
            Requirement::InterceptNeeded,
            Requirement::DirectedAtYou,
        ],
        Limit::PerAction,
        &[Effect::HostBurnLife(1), Effect::AddIntercept(1)],
    )],
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Every,
        requires: &[Requirement::ActingVampire],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Zombie with 2 life. 2 strength, 2 bleed. [thn] Put X pathos counters on
/// this corpse when it enters play. During your unlock phase, burn 1 pathos
/// counter. Remove the corpse from the game if it has no pathos counters.
/// The corpse can play combat cards that require basic Fortitude [for] as a
/// vampire. [THN] As above, but put 2 additional pathos counters on the
/// corpse." (X blood.) X 0 or more (LSJ 20030502); put in play, X is 0 and
/// it leaves at once (LSJ 20100204, LSJ 20071015, ANK 20170309-2).
pub static REANIMATED_CORPSE: CardDef = CardDef {
    name: "Reanimated Corpse",
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..recruit(&[
                Effect::DeclareAction(ActionKind::Recruit),
                Effect::EntryCountersXPlus(0),
                CORPSE_AS_VAMPIRE,
            ])
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..recruit(&[
                Effect::DeclareAction(ActionKind::Recruit),
                Effect::EntryCountersXPlus(2),
                CORPSE_AS_VAMPIRE,
            ])
        },
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::RemoveCounter(1), Effect::RemoveSelfWithoutCounters],
    }],
    ..CARD
};

/// "Gargoyle creature with 4 life. 3 strength, 0 bleed. Rock Cat may enter
/// combat with a ready minion as a Ⓓ action. Opposing vampires with
/// capacity 3 or less cannot strike in the first round. Rock Cat gets an
/// optional press each combat. Rock Cat may play cards requiring basic
/// Potence [pot] as a 3-capacity vampire." (4 pool; Gargoyle.) No strike
/// means no strike's maneuver either (LSJ 20001126); another Methuselah's
/// minion only.
pub static ROCK_CAT: CardDef = CardDef {
    name: "Rock Cat",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::FoesUpToCapacityNoStrikeFirstRound(3)),
        Effect::Layer(Modifier::HostCombatPress(1)),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["pot"],
            capacity: 3,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    ..CARD
};

/// "Mortal with 1 life. 1 strength, 0 bleed. Arms Dealer may take a +1
/// stealth action to allow you to search your library for a weapon and
/// move it to your hand. Shuffle and discard afterward." (Brujah.) The
/// weapon found at success, the hand then discarded down.
pub static ARMS_DEALER: CardDef = CardDef {
    name: "Arms Dealer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::HasLabel(Label::Weapon),
                shown: false,
            },
        ],
    )],
    ..CARD
};

/// "Mortal with 2 life. 1 strength, 0 bleed." Recruited by a Brujah (the
/// card's clan requirement); its type line is all its text.
pub static LOYAL_STREET_GANG: CardDef = CardDef {
    name: "Loyal Street Gang",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    ..CARD
};

/// "Unique mortal with 1 life. 4 strength, 0 bleed. The Muddled Vampire
/// Hunter strikes with first strike. He may enter combat with a ready
/// vampire controlled by another Methuselah as a Ⓓ action." (Malkavian.)
/// Each of his strikes, a weapon's too (rulebook "First Strike").
pub static MUDDLED_VAMPIRE_HUNTER: CardDef = CardDef {
    name: "Muddled Vampire Hunter",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::FirstStrike,
            n: 1,
            during: &[],
            who: Bearer::Any,
        }),
    ])],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
        Requirement::TargetVampire,
    ])],
    ..CARD
};

/// "Unique mortal with 3 life. 0 strength, 0 bleed. Wendell can strike: 2R
/// damage. He inflicts +2 damage with melee weapons. He gets 1 optional
/// maneuver each combat. He can enter combat with any minion as a Ⓓ
/// action. If Wendell has 2 or less life during your unlock phase, he
/// gains 1 life. During your unlock phase, Wendell inflicts 2 unpreventable
/// damage on a ready vampire you control." The +2 of the weapon's kind,
/// none on a strike dealing none (RTR 19960221, TOM 19960225); his unlock
/// dues ordered by his controller (rules-qa 6.1), the damage his: Carolina
/// Vález takes none (ANK 20210228).
pub static WENDELL_DELBURTON: CardDef = CardDef {
    name: "Wendell Delburton",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::MeleeDamage,
            n: 2,
            during: &[],
            who: Bearer::Any,
        }),
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
    ],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::HostBloodAtMost(2)],
            effects: &[Effect::AddHostBlood(1)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::HostDamagesOwnReadyVampire(2)],
        },
    ],
    ..CARD
};

/// "Unique ghoul with 1 life. 0 strength, 1 bleed. Arcane Appraiser can
/// move an equipment from a vampire in torpor to a ready minion you control
/// as a +1 stealth Ⓓ action. If a second copy of a unique equipment you
/// control would enter play, instead it is burned." (Toreador.) A move, no
/// equip (rules-digest §3.7); the minion chosen as the action is announced,
/// both re-checked at resolution (D1, rules-qa 41.7); a ghoul, no mortal
/// (ANK 20200203-2); the last sentence the rulebook's contest with oneself
/// (`Engine::move_card_onto`).
pub static ARCANE_APPRAISER: CardDef = CardDef {
    name: "Arcane Appraiser",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                Requirement::TargetOnTorpidVampire,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::TargetCardToChosen(Holder::ReadyMinion),
        ],
    )],
    ..CARD
};

/// "Zombie with 3 life. 0 strength, 0 bleed. [nec] After this ally enters
/// play, remove an ally or vampire in your ash heap from the game or burn
/// this ally. This ally gets +1 strength for each life it has. This ally
/// can enter combat with a minion as a Ⓓ action. It cannot gain life
/// (instead, any life it would gain goes to the blood bank). [NEC] As
/// above, but this ally has 4 life." (3 blood.) Its controller may burn it
/// rather than remove a card (LSJ 20030701-2); however it enters (ANK
/// 20170309-2); its strike's damage read as strike resolution begins, after
/// its strike is paid for (LSJ 20030307, LSJ 20100119, LSJ 20090703).
pub static SHAMBLING_HORDES: CardDef = CardDef {
    name: "Shambling Hordes",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::EntryRemoveFromAshOrBurn,
            Effect::CannotGainLife,
            Effect::Layer(Modifier::StrengthPerLife),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Version(crate::library::Body {
                life: 4,
                strength: 0,
                bleed: 0,
            }),
            Effect::EntryRemoveFromAshOrBurn,
            Effect::CannotGainLife,
            Effect::Layer(Modifier::StrengthPerLife),
        ]),
    ],
    abilities: &[enter_combat(&[
        Requirement::NotControlled,
        Requirement::ActorReady,
    ])],
    ..CARD
};

/// "Unique mummy with 5 life. 2 strength, 0 bleed. Nephren-Ka can prevent
/// 1 non-aggravated damage each combat. He can play cards requiring basic
/// Necromancy [nec] as a vampire. He can enter combat with a minion as a Ⓓ
/// action. If he is burned, shuffle him into his owner's library."
/// (Ministry, 3 pool.) Never aggravated damage (LSJ 20040812-2); as an
/// Independent vampire (LSJ 20020503), meeting one requirement at basic
/// level without having the Discipline (LSJ 20011217, ANK 20180111, LSJ
/// 19980303); shuffled, still burned (ANK 20200813), never when discarded
/// (RTR 20010711).
pub static NEPHREN_KA: CardDef = CardDef {
    name: "Nephren-Ka",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["nec"],
            capacity: 1,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::NonAggravatedDamagePending],
            Limit::PerCombat,
            &[Effect::PreventNonAggravated(1)],
        ),
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
    ],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Unique mummy with 3 life. 2 strength, 1 bleed. Once each combat, Tutu
/// can strike: dodge. During your minion phase, Tutu can unlock. Tutu can
/// steal an equipment from a vampire in torpor as a Ⓓ action. If Tutu is
/// burned, shuffle him into his owner's library." (Ministry, 4 pool.) The
/// unlock once in the phase (rules-digest D7); the steal never from his
/// own Methuselah (rules-qa 90.4), a move checking no requirement; the
/// shuffle as Nephren-Ka's (ANK 20200813, RTR 20010711).
pub static TUTU_THE_DOUBLY_EVIL_ONE: CardDef = CardDef {
    name: "Tutu the Doubly Evil One",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        DODGE_EACH_COMBAT,
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[Requirement::OwnMinionPhase, Requirement::HostLocked],
                &[Effect::UnlockHost],
            )
        },
        printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnTorpidVampire,
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Werewolf with 3 life. 1 strength, 0 bleed. Damage from Black Spiral
/// Buddy's hand strikes is aggravated. Once each combat, Black Spiral Buddy
/// gets an additional strike (limited). If Black Spiral Buddy has fewer than
/// 3 life during your unlock phase, he gains 1 life." (Gangrel antitribu; 4
/// pool.) The additional strike is mandatory (PIB 20121028).
pub static BLACK_SPIRAL_BUDDY: CardDef = CardDef {
    name: "Black Spiral Buddy",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BearerAggravatedHands),
        Effect::Layer(Modifier::AdditionalStrikeOnceEachCombat),
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(2)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Mortal with 1 life. 1 strength, 1 bleed. During a political action, the
/// Antagonist may lock to give a Ventrue antitribu +1 intercept." (Ventrue
/// antitribu; 2 pool.) Any Methuselah's Ventrue antitribu attempting to
/// block that needs it, for the rest of the action (rules-qa 77.20).
pub static POLITICAL_ANTAGONIST: CardDef = CardDef {
    name: "Political Antagonist",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerActionCard),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::IsPolitical,
                Requirement::AnyAttemptNeedsIntercept,
                Requirement::AttemptingClan("Ventrue antitribu"),
            ],
            &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
        )
    }],
    ..CARD
};

/// "Ghoul with 2 life. 1 bleed, 1 strength. Rafastio Ghoul can play cards
/// requiring basic Blood Sorcery [tha] as a vampire with a capacity of 3."
/// (3 pool.)
pub static RAFASTIO_GHOUL: CardDef = CardDef {
    name: "Rafastio Ghoul",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["tha"],
            capacity: 3,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    ..CARD
};

/// "Demon with 3 life. 1 strength, 0 bleed. Damage from Succubus's hand
/// strikes is aggravated. Succubus may steal 1 blood or life (gaining a life)
/// from a minion as a +1 stealth Ⓓ action. Once each turn, she may burn 1
/// life to get +1 bleed for the current action." (Tremere antitribu; 4
/// pool.) A vampire with no blood is a target (RTR 20010711); an ally left
/// with no life burns, by a Ⓓ action (ANK 20220507). The bleed only during
/// her bleed, before resolution (ANK 20231124, LSJ 19970718), once in each
/// Methuselah's turn (ANK 20180719-4).
pub static SUCCUBUS: CardDef = CardDef {
    name: "Succubus",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BearerAggravatedHands),
    ])],
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[Requirement::OtherThanActor]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::IsBleed,
                Requirement::HostBloodAtLeast(1),
            ],
            Limit::PerTurn,
            &[Effect::HostBurnLife(1), bleed(1, false)],
        ),
    ],
    ..CARD
};

/// "Mortal with 1 life. 0 strength, 0 bleed. This ally can strike: 2R
/// damage. He can lock to give a Brujah antitribu you control 1 maneuver."
/// (Brujah antitribu; 2 pool.) Usable the turn he is recruited (ANK
/// 20180517).
pub static SURVIVALIST: CardDef = CardDef {
    name: "Survivalist",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        mode_of(
            &[Window::CombatDetermineRange],
            Actor::ForOwnCombatant,
            &[
                Requirement::CardUnlocked,
                Requirement::ActorClan("Brujah antitribu"),
            ],
            &[Effect::LockSelf, Effect::Maneuver],
        ),
    ],
    ..CARD
};

/// "Unique mage with 3 life. 0 strength, 0 bleed. Talaq may strike for 1R
/// damage. Talaq may play cards that require basic Quietus [qui] or basic
/// Blood Sorcery [tha] as a vampire with a capacity of 3. Talaq gets an
/// optional maneuver each combat." (3 pool.) He does not have them (LSJ
/// 19980303: no Tremere Convocation).
pub static TALAQ_THE_IMMORTAL: CardDef = CardDef {
    name: "Talaq, The Immortal",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["qui", "tha"],
            capacity: 3,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: true,
        })),
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
    ],
    ..CARD
};

/// "Unique mortal with 3 life. 2 strength, 0 bleed. The Young Bloods can
/// burn 2 blood from a locked vampire with a capacity less than 8 as a +1
/// stealth Ⓓ action. If a vampire controlled by another Methuselah burns the
/// Young Bloods in combat or as an action, he or she gains 2 blood." (2
/// pool.) A vampire with 1 blood burns it (LSJ 20070213); unlocked by
/// resolution, the action fizzles (ANK 20210124); the blood after the
/// strike's resolution (LSJ 20080212).
pub static YOUNG_BLOODS: CardDef = CardDef {
    name: "Young Bloods",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BurnerVampireGainsBlood(2)),
    ])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetLocked,
                Requirement::TargetCapacityAtMost(7),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::TargetBurnsBlood(2),
        ],
    )],
    ..CARD
};

/// "Mortal with 1 life. 1 strength, 0 bleed. This ally can strike: hand
/// strike at +1 damage, aggravated; burn him at the end of combat if this
/// strike has resolved. This ally can enter combat with a minion as a Ⓓ
/// action." (Malkavian antitribu; 2 pool.) Chosen at strike declaration
/// beside his hand strike (ANK 20190717-2); only his own strike burns him
/// (LSJ 20001127-2, RTR 20020501), not one that never resolved (LSJ
/// 20010627, LSJ 20070508); dodged, voided or at long range it resolved
/// (rules-qa 122.62); resolved, nothing saves him (LSJ 20070507, LSJ
/// 20021205).
pub static ESCAPED_MENTAL_PATIENT: CardDef = CardDef {
    name: "Escaped Mental Patient",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::AggravatedStrike,
                Effect::BurnSelfAtCombatEndIfResolved,
            ],
        ),
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
    ],
    ..CARD
};

/// "Mortal with 1 life. 0 strength, 1 bleed. Courier gets -1 intercept when
/// attempting to block a vampire. When a minion you control successfully
/// bleeds, you may look at the top card of the library of the Methuselah
/// being bled, and you may lock the Courier to discard that card."
/// (Nosferatu antitribu; 2 blood.) The look needs no unlocked Courier, the
/// discard its lock (LSJ 20001102); several Couriers each in succession
/// (LSJ 20001102), each once a bleed (LSJ 20001102-2), the turn recruited
/// too (ANK 20180517).
pub static COURIER: CardDef = CardDef {
    name: "Courier",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostInterceptVsVampires {
            n: -1,
            who: Bearer::Any,
        }),
    ])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                Requirement::OwnActing,
                Requirement::IsBleed,
                Requirement::BleedSuccessful,
                Requirement::BledLibraryNotEmpty,
            ],
            &[
                Effect::LookAtBledLibraryTop(1),
                Effect::MayLockToDiscardLooked,
            ],
        )
    }],
    ..CARD
};

/// "Changeling with 4 life. 3 strength, 0 bleed. Dauntain Black Magician
/// can move a master discipline card from any vampire to a vampire you
/// control as a Ⓓ action. The Black Magician can burn himself and a
/// Tremere antitribu controlled by your predator as a Ⓓ action." (Malkavian
/// antitribu; 3 pool.) Two actions, not cross-restrictive (LSJ 20100909).
/// The receiving vampire chosen as the move is announced, torpid too (D28),
/// a move, no requirement checked (rules-digest §3.7) but the master's
/// superior bar (`can_hold`, rules-qa 81.1); the burns together
/// as the action succeeds, neither if it fails or fizzles (rules-qa 55.4).
pub static DAUNTAIN_BLACK_MAGICIAN: CardDef = CardDef {
    name: "Dauntain Black Magician",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Labeled(
                        CardType::Master,
                        Label::Discipline,
                    )),
                    Requirement::TargetOnVampire,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetCardToChosen(Holder::Vampire),
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ControlledByPredator,
                    Requirement::TargetClan("Tremere antitribu"),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Ally with 3 life. 1 strength, 0 bleed. Hexaped may give a link counter
/// to any Methuselah as a +1 stealth Ⓓ action. Remove Hexaped from the game
/// if that action succeeds. The Tremere antitribu who recruited it gets +1
/// bleed and +1 stealth when bleeding the Methuselah with that link
/// counter." (Tremere antitribu; 1 pool.) The counter outlasts the Hexaped
/// (D33), names the vampire whose recruit action brought it in (none put
/// in play otherwise, rules-digest §3.7), read on the bleed's target live.
pub static HEXAPED: CardDef = CardDef {
    name: "Hexaped",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::RemembersRecruiter,
    ])],
    abilities: &[printed_action(
        target(TargetKind::Seat, &[]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LinkCounterToTargetSeat,
            Effect::RemoveHostFromGame,
        ],
    )],
    ..CARD
};

/// "Ghoul with 1 life. 0 strength, 0 bleed. [vic] After this ally enters
/// play, you can remove from the game any number of ally, retainer or
/// vampire cards from your ash heap or hand; this ally gains 1 life for each
/// card removed this way. This ally gets +1 strength for each life it has.
/// During your unlock phase, this ally burns 1 life. [VIC] As above, and
/// this ally has 1 additional life." (1 pool.) However it enters play (ANK
/// 20170309-2); a hand card removed is not replaced (advanced rules
/// §1.9.8); strength read live (LSJ 20030307).
pub static CORRUPT_CONSTRUCTION: CardDef = CardDef {
    name: "Corrupt Construction",
    modes: &[
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::EntryRemoveForLife,
            Effect::Layer(Modifier::StrengthPerLife),
        ]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Version(crate::library::Body {
                life: 2,
                strength: 0,
                bleed: 0,
            }),
            Effect::EntryRemoveForLife,
            Effect::Layer(Modifier::StrengthPerLife),
        ]),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "Changeling with 3 life. 1 strength, 1 bleed. When the Satyr enters
/// play, you can put a combat card from your hand on him. Once each combat,
/// the Satyr can use the ability of that card as if played from your hand.
/// If the card requires a vampire (e.g., costs blood or requires a
/// Discipline), he can use it as a vampire with the basic level of 1 of the
/// Discipline(s) (if any)." (Gangrel antitribu; 3 pool.) However he enters
/// play (ANK 20170309-2); the card on him not in play (ANK 20190629), used
/// in combat only (LSJ 20060502), one Discipline mode a use (LSJ
/// 20021210-2), any card as a vampire (LSJ 20080717); no card played: no
/// cancel as played but its own text's (LSJ 20010716, ANK 20221011),
/// moved off him no longer his (LSJ 20010716).
pub static SHADOW_COURT_SATYR: CardDef = CardDef {
    name: "Shadow Court Satyr",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryStoreFromHand(CardFilter::Type(CardType::Combat)),
        Effect::UsesStoredCard,
    ])],
    ..CARD
};

/// "Ghoul with 3 life. 2 strength, 0 bleed. Asanbonsam Ghoul gets +1
/// intercept during directed actions. If Asanbonsam Ghoul blocks a directed
/// action, set the range for the first round of the resulting combat to
/// close." Any directed action, at anyone; the range after the acting
/// side's setters (Squirrel Balance, Gang Tactics), before the others (PIB
/// 20120214), the step skipped (RTR 19970630).
pub static ASANBONSAM_GHOUL: CardDef = CardDef {
    name: "Asanbonsam Ghoul",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostInterceptVsDirected(1)),
    ])],
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Every,
        requires: &[Requirement::ActionDirected],
        effects: &[Effect::BlockedCombatRider(BlockRider::RangeFirstRound(
            Range::Close,
        ))],
    }],
    ..CARD
};

/// "Unique werewolf with 3 life. 1 strength, 0 bleed. High Top gets +1
/// intercept. High Top may enter combat with any minion controlled by
/// another Methuselah as a Ⓓ action. High Top gets an additional strike
/// (limited) each round and an optional maneuver once each combat. He may
/// play cards requiring basic Celerity [cel] as a vampire with a capacity of
/// 4. If High Top has less than 3 life during your unlock phase, he gains 1
/// life." The additional strike mandatory (PIB 20121028); an Independent
/// vampire (LSJ 20020503).
pub static HIGH_TOP: CardDef = CardDef {
    name: "High Top",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Intercept,
            n: 1,
            during: &[],
            who: Bearer::Any,
        }),
        Effect::Layer(Modifier::AdditionalStrikeEachRound),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["cel"],
            capacity: 4,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(2)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Mortal with 1 life. 0 strength, 0 bleed. The Informant cannot act or
/// block. During your unlock phase, any Methuselah who controls a ready
/// Ishtarri may look at your hand. During your discard phase, your predator
/// takes control of the Informant." "Your": its current controller's; the
/// look free, taken.
pub static INFORMANT: CardDef = CardDef {
    name: "Informant",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::OnlyActions(&[])),
        Effect::Layer(Modifier::HostCannotBlock),
    ])],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::HandSeenByReadyClanControllers("Ishtarri")],
        },
        Rider {
            hook: Hook::DiscardPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::PredatorTakesControl],
        },
    ],
    ..CARD
};

/// "Werewolf with 4 life. 2 strength, 1 bleed. Ananasi gets an optional
/// maneuver each combat. Once each combat, she can burn a life during the
/// press step to get a press and set the range in the next round of that
/// combat, if any. She can gain a life as a +1 stealth action. Once each
/// turn, she may play a card that requires basic Animalism [ani] as a
/// vampire." (Guruhi; 4 pool.) The range chosen as she uses it, an earlier
/// setter keeping it (PIB 20120214); her last life paid, she burns (ANK
/// 20180928-1); once each turn, any player's (ANK 20180719-4), Pack Alpha's
/// Raven Spy met by the same use (LSJ 20080205-2); an Independent vampire
/// of capacity 1 (LSJ 20020503).
pub static ANANASI_VAMPIREPHILE: CardDef = CardDef {
    name: "Ananasi Vampirephile",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["ani"],
            capacity: 1,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: true,
            one_of_combo: false,
        })),
    ])],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatPress],
                Actor::Host,
                &[Requirement::LifeAtLeast(1)],
                &[
                    Effect::BurnOwnLife(1),
                    Effect::Press,
                    Effect::SetNextRoundRange,
                ],
            )
        },
        printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AddHostBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "Ghoul with 2 life. 2 strength, 1 bleed. After Bima enters play, put a
/// master Discipline card from your hand on it or burn Bima. Bima can play
/// cards requiring the basic level of that Discipline as a vampire." (1
/// blood.) However it enters play (ANK 20170309-2), the card chosen then,
/// the recruit card's replacement included (PIB 20150418), its requirements
/// ignored (LSJ 20051116-2), its own text applying (Agent of Power, LSJ
/// 20071001-1); "that Discipline" read live, gone with the card (LSJ
/// 20071006); the card gives Bima no level (LSJ 19980303).
pub static BIMA: CardDef = CardDef {
    name: "Bima",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::EntryDisciplineMasterFromHandOrBurn,
        Effect::Layer(Modifier::PlaysAsVampireOfCardOn),
    ])],
    ..CARD
};

/// "Unique werewolf with 3 life. 3 strength, 0 bleed. When a minion you
/// control would enter combat with an acting minion, you may lock Ohoyo to
/// cancel that combat and have Ohoyo enter combat with the acting minion
/// instead. She gets an optional maneuver each combat. If she has less than
/// 3 life during your unlock phase, she gains 1 life from the blood bank."
/// (3 pool.) The block stands, its blocker locked (ANK 20200714); usable
/// the turn she is recruited (ANK 20180517).
pub static OHOYO_HOPOKSIA: CardDef = CardDef {
    name: "Ohoyo Hopoksia (Bastet)",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::TakesCombatOfOwnMinion),
    ])],
    abilities: &[MANEUVER_EACH_COMBAT],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(2)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Ghoul with 2 life. 1 strength, 0 bleed. The Hellhound cannot take
/// actions. If the Hellhound has only 1 life during your unlock phase, it
/// gains 1 life from the blood bank."
pub static HELLHOUND: CardDef = CardDef {
    name: "Hellhound",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::OnlyActions(&[])),
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(1)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Requires a ready cardinal or regent. Unique werewolf with 4 life. 2
/// strength, 0 bleed. Harzomatuili gets one optional maneuver each combat.
/// Damage from his hand strikes is aggravated. Once during a directed
/// action, he can burn 1 life to get +1 intercept. If Harzomatuili has fewer
/// than 4 life during your unlock phase, he gains 1 life from the blood
/// bank." Any directed action, whoever takes it (rules-qa 13.2).
pub static HARZOMATUILI: CardDef = CardDef {
    name: "Harzomatuili",
    modes: &[ModeDef {
        requires: &[Requirement::ActorTitleIn(&[
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::BearerAggravatedHands),
        ])
    }],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ability(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostAttempting,
                Requirement::HostBloodAtLeast(1),
                Requirement::InterceptNeeded,
                Requirement::ActionDirected,
            ],
            Limit::PerAction,
            &[Effect::HostBurnLife(1), Effect::AddIntercept(1)],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(3)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

static SAMUEL_HAIGHT_RED_LIST: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::SourceAllyBecomesRedList,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Unique werewolf with 4 life. 3 strength, 0 bleed. Once each action,
/// Samuel may burn a life to get +1 bleed. He may steal equipment as a
/// strike. He may play cards requiring basic Celerity [cel] or basic Blood
/// Sorcery [tha] as a vampire. Any vampire may call a referendum to make
/// Samuel become Red List as a +1 stealth political action. If Samuel has
/// less than 4 life during your unlock phase, he gains 1 life from the
/// blood bank." The bleed during his bleed only (ANK 20231124); the steal
/// with equipment to steal only (RTR 19980928), close range (rules-qa
/// 21.1); Independent as a vampire (LSJ 20020503).
pub static SAMUEL_HAIGHT: CardDef = CardDef {
    name: "Samuel Haight",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["cel", "tha"],
            capacity: 1,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: true,
        })),
    ])],
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::IsBleed,
                Requirement::HostBloodAtLeast(1),
            ],
            Limit::PerAction,
            &[Effect::HostBurnLife(1), bleed(1, false)],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..mode_of(
                &[Window::CombatStrikeDeclaration],
                Actor::Host,
                &[],
                &[Effect::Strike(StrikeKind::StealEquipment)],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&SAMUEL_HAIGHT_RED_LIST),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBloodAtMost(3)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Unique mortal with 2 life. 1 strength, 0 bleed. Caiaphas may strike for
/// 1R damage. Caiaphas gets an optional maneuver each combat. Any vampire
/// blocking Caiaphas is burned after the combat (if any). Caiaphas cannot
/// bleed. If he is unlocked at the start of your turn, your predator takes
/// control of him." Read before anything unlocks (Club Zombie's); a block
/// with no combat still burns its vampire, as the action ends (a red
/// reading, rules-qa Batch 125).
pub static CAIAPHAS_SMITH: CardDef = CardDef {
    name: "Caiaphas Smith",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BearerCannotBleed),
        Effect::Layer(Modifier::BlockingVampireBurnedAfterCombat),
    ])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardUnlockedAtTurnStart],
        effects: &[Effect::PredatorTakesControl],
    }],
    ..CARD
};

/// "Unique ghoul with 2 life. 1 strength, 0 bleed. If Deviki is ready
/// during your master phase, you can lock her to search your library
/// (shuffle afterward) and/or ash heap for a master Discipline card and put
/// it on a ready Banu Haqim you control." Put, not played (rules-digest D2):
/// never one the vampire could not take, superior already (ANK 20200320).
pub static DEVIKI_PRASANTA: CardDef = CardDef {
    name: "Deviki Prasanta",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetClan("Banu Haqim"),
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::SearchDisciplineMaster {
                    to_target: true,
                    library_only: false,
                },
            ],
        )
    }],
    ..CARD
};

/// "Demon with 4 life. 3 strength, 0 bleed. Abyssal Hunter can inflict 1
/// damage on any minion as a Ⓓ action. During your unlock phase, Abyssal
/// Hunter inflicts 1 damage on a ready vampire you control. Burn Abyssal
/// Hunter if any ranged aggravated damage is inflicted on it (even if
/// prevented)." (Lasombra.) At close range too (PIB 20110818); an ally its
/// action burns, burned by a directed action (ANK 20220507); Carolina Vález
/// takes none (ANK 20210228).
pub static ABYSSAL_HUNTER: CardDef = CardDef {
    name: "Abyssal Hunter",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::BurnedByRangedAggravated),
    ])],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageTarget(1),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostDamagesOwnReadyVampire(1)],
    }],
    ..CARD
};

/// "Unique mortal with 2 life. 2 strength, 0 bleed." (Brujah.)
pub static THE_KNIGHTS: CardDef = CardDef {
    name: "Knights, The",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    ..CARD
};

/// "Ghoul with 3 life. 1 strength, 1 bleed. Requires a ready Black Hand
/// vampire. The thuggee can play cards requiring basic Obfuscate [obf] as a
/// vampire. He can inflict 1 damage on a ready vampire as a Ⓓ action. During
/// your unlock phase, if the number of thuggees you control is greater than
/// the number of Black Hand vampires you control, lock all the thuggees you
/// control." As an Independent vampire of capacity 1, basic only (LSJ
/// 20020503, ANK 20180111), one Discipline of a combo (LSJ 20011217, LSJ
/// 20020218), no Obfuscate had (LSJ 19980303).
pub static MARIJAVA_THUGGEE: CardDef = CardDef {
    name: "Marijava Thuggee",
    modes: &[ModeDef {
        requires: &[Requirement::ActorBlackHand],
        ..recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["obf"],
                capacity: 1,
                non_action: false,
                non_ally: false,
                sect: Sect::Independent,
                strike_only: false,
                once_per_combat: false,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: false,
            })),
        ])
    }],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageTarget(1),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::OwnCopiesOutnumberOwnBlackHand],
        effects: &[Effect::LockOwnCopies],
    }],
    ..CARD
};

/// "Unique mortal with 3 life. 0 strength, 0 bleed. The Slashers may strike
/// for 1R damage." (Brujah.)
pub static THE_SLASHERS: CardDef = CardDef {
    name: "Slashers, The",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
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
    ..CARD
};

/// "Unique mummy with 3 life. 3 strength, 1 bleed. Akhenaten can play cards
/// requiring basic Necromancy [nec] as a 3-capacity vampire. In combat with
/// a Ministry, any damage he inflicts is aggravated. Akhenaten can burn
/// himself to burn a Ministry controlled by your prey as a Ⓓ action. If he
/// is burned, shuffle him into his owner's library." (4 pool.) As an
/// Independent vampire for those cards (LSJ 20020503); his damage in combat
/// only (advanced rules §4.4.3); both burns as the action succeeds (rules-qa
/// 55.4); shuffled, still burned (ANK 20200813), never when discarded (RTR
/// 20010711).
pub static AKHENATEN_THE_SUN_PHARAOH: CardDef = CardDef {
    name: "Akhenaten, The Sun Pharaoh",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["nec"],
            capacity: 3,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
        Effect::Layer(Modifier::BearerAggravatedVsClan("Ministry")),
    ])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ControlledByPrey,
                Requirement::TargetClan("Ministry"),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetMinion,
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Unique mummy with 3 life. 2 strength, 0 bleed. Amam can enter combat
/// with a minion as a Ⓓ action. Amam can burn a vampire in torpor to gain 1
/// life as a Ⓓ action. If a minion opposing Amam in combat is burned, Amam
/// can gain 1 life. If Amam is burned, shuffle him into his owner's
/// library." (Ministry, 2 pool.) Two actions, not cross-restrictive (LSJ
/// 20100909); his life past 3 (Nephandus); burned with his opponent, no
/// gain (LSJ 20080701); the shuffle as Nephren-Ka's (ANK 20200813).
pub static AMAM_THE_DEVOURER: CardDef = CardDef {
    name: "Amam the Devourer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
                Effect::AddHostBlood(1),
            ],
        ),
    ],
    riders: &[
        Rider {
            hook: Hook::CombatOpponentBurned,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::MayAddHostBlood(1)],
        },
        Rider {
            hook: Hook::SelfBurned,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::ShuffleSourceIntoLibrary],
        },
    ],
    ..CARD
};

/// "Unique wraith with 2 life. 1 strength, 0 bleed. Ambrosius can move a
/// retainer from your ash heap to a ready vampire you control and put 3
/// pathos counters on that retainer as an action. During your unlock phase,
/// burn 1 pathos counter from that retainer. Remove the retainer from the
/// game if it has no pathos counters. Ambrosius is immune to non-aggravated
/// damage." (Giovanni, 3 pool.) The retainer named as announced (rules-qa
/// 41.6), put in play at its inferior version, no requirement or cost (LSJ
/// 20080116); burned, to the ash heap, its counters gone; the waning outlasts
/// him (rules-qa 74.2).
pub static AMBROSIUS_THE_FERRYMAN: CardDef = CardDef {
    name: "Ambrosius, The Ferryman",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::ImmuneNonAggravated,
    ])],
    abilities: &[ModeDef {
        requires: &[Requirement::OwnAshHas(CardFilter::Type(CardType::Retainer))],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Controlled,
                    Requirement::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AshRetainerOntoTarget(3),
            ],
        )
    }],
    ..CARD
};

/// "Unique wraith with 3 life. 1 strength, 2 bleed. Lock Brigitte as a
/// minion you control announces a bleed action to give them +1 bleed for
/// that action. If that action is blocked and combat occurs, Brigitte burns
/// 1 life." (Giovanni, 3 pool.) The turn she is recruited too (ANK
/// 20180517); the life only if the combat begins (LSJ 20010716), her last
/// no burn by the acting minion (LSJ 20090922, ANK 20181022).
pub static BRIGITTE_GEBAUER: CardDef = CardDef {
    name: "Brigitte Gebauer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::HostUnlocked,
                Requirement::IsBleed,
                Requirement::OtherActingControlled,
            ],
            &[
                Effect::LockHost,
                bleed(1, false),
                Effect::UserBurnsLifeIfBlockCombat(1),
            ],
        )
    }],
    ..CARD
};

/// "Unique wraith with 2 life. 1 strength, 1 bleed. Felix can burn a
/// location as a +1 stealth Ⓓ action that costs 1 pool." (Giovanni, 2
/// pool.) Directed at the location's controller (LSJ 20090324); the pool
/// paid as it resolves (rules-digest D20).
pub static FELIX_FIX_HESSIAN: CardDef = CardDef {
    name: "Felix \"Fix\" Hessian",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ModeDef {
        requires: &[Requirement::PoolAtLeast(1)],
        ..printed_action(
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayPool(1),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..CARD
};

/// "Unique ghoul with 2 life. 1 strength, 0 bleed. The Ghouls of Plaza
/// Morería can strike: 1R damage. They get 1 optional maneuver each combat.
/// They can burn 1 blood from a ready vampire and put 1 container counter on
/// themselves as a +1 stealth Ⓓ action. Any ready Banu Haqim can burn X
/// container counters from them to gain X blood as a +1 stealth action."
/// (Banu Haqim, 2 pool.) Ghouls, no mortals (ANK 20200203-2); the Banu
/// Haqim's action requires one (LSJ 20080604), its X named as announced
/// (rules-qa 3.5), what is left taken.
pub static THE_GHOULS_OF_PLAZA_MORERIA: CardDef = CardDef {
    name: "Ghouls of Plaza Morería, The",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
                Effect::AddCounter(1),
            ],
        ),
        ModeDef {
            terms: Some(Terms::XCounters),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::AnyMethuselahsMinion,
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorClan("Banu Haqim"),
                    Requirement::CountersAtLeast(1),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::DirectedAtSourceController,
                    Effect::AddStealth(1),
                    Effect::CountersXToActorBlood,
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique mortal with 2 life. 1 strength, 0 bleed. Leonardo can add 1
/// blood to a ready vampire as a +1 stealth action." (Giovanni, 1 pool.)
/// Any Methuselah's, directed when another's (rules-digest D12).
pub static LEONARDO_MORTICIAN: CardDef = CardDef {
    name: "Leonardo, Mortician",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BloodToTarget(1),
        ],
    )],
    ..CARD
};

/// Puppeteer's take: another Methuselah's ally or vampire of capacity 4 or
/// less, ready or torpid (rules-qa 113.45).
const PUPPETEER_TAKES: ModeDef = printed_action(
    target(
        TargetKind::Minion,
        &[
            Requirement::NotControlled,
            Requirement::AnyOf(&[
                &[Requirement::TargetAlly],
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetCapacityAtMost(4),
                ],
            ]),
        ],
    ),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::TakeControlOfTargetUntilEndOfTurn,
    ],
);

/// "Wraith with 1 life. 1 strength, 0 bleed. [nec] Puppeteer can take
/// control of an ally or a vampire with capacity 4 or less until the end of
/// your turn as a Ⓓ action. [NEC] As above, but Puppeteer has 2 life." (1
/// pool.) Temporary control (ANK 20181110, LSJ 20010119).
pub static PUPPETEER: CardDef = CardDef {
    name: "Puppeteer",
    modes: &[
        recruit(&[Effect::DeclareAction(ActionKind::Recruit)]),
        recruit(&[
            Effect::DeclareAction(ActionKind::Recruit),
            Effect::Version(crate::library::Body {
                life: 2,
                strength: 1,
                bleed: 0,
            }),
        ]),
    ],
    abilities: &[PUPPETEER_TAKES],
    ..CARD
};

/// "Unique mummy with 3 life. 1 strength, 2 bleed. Qetu gets 1 optional
/// press each combat, only usable to end combat. If Qetu is burned, shuffle
/// her into her owner's library." (Ministry, 3 pool.) Once over the combat
/// (rules-digest D32), only against a press to continue standing; the
/// shuffle as Nephren-Ka's (ANK 20200813).
pub static QETU_THE_EVIL_DOER: CardDef = CardDef {
    name: "Qetu the Evil Doer",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[Requirement::ContinuePressStands],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Unique mummy with 3 life. 3 strength, 2 bleed. Kherebutu can play cards
/// requiring basic Necromancy [nec] as a vampire with capacity 3.
/// Kherebutu can burn himself and a Tremere with capacity 4 or less
/// controlled by your prey as a Ⓓ action. If he is burned, shuffle him in
/// his owner's library." (Ministry; 5 pool.) As Nephren-Ka's grant (LSJ
/// 20020503, LSJ 20011217, ANK 20180111, LSJ 19980303); shuffled, still
/// burned (ANK 20200813), never when discarded (RTR 20010711); the burns
/// together as the action succeeds (Dauntain's, rules-qa 55.4).
pub static KHEREBUTU: CardDef = CardDef {
    name: "Kherebutu",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["nec"],
            capacity: 3,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ControlledByPrey,
                Requirement::TargetClan("Tremere"),
                Requirement::TargetCapacityAtMost(4),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetMinion,
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::SelfBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ShuffleSourceIntoLibrary],
    }],
    ..CARD
};

/// "Unique mage with 2 life. 0 strength, 1 bleed. Cabal may strike for 1R
/// aggravated damage. Cabal may enter combat with any Tremere controlled by
/// another Methuselah as a Ⓓ action." (4 pool.)
pub static ORDER_OF_HERMES_CABAL: CardDef = CardDef {
    name: "Order of Hermes Cabal",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::TargetClan("Tremere"),
        ]),
    ],
    ..CARD
};

/// "Mage with 2 life. 0 strength, 1 bleed. Outcast Mage may strike for 2R
/// damage. Outcast Mage gets one optional maneuver each combat." (Tremere;
/// 3 pool.)
pub static OUTCAST_MAGE: CardDef = CardDef {
    name: "Outcast Mage",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        MANEUVER_EACH_COMBAT,
    ],
    ..CARD
};

/// "Unique mortal with 3 life. 0 strength, 1 bleed. Scapelli may strike for
/// 2R damage. Once each combat, Scapelli may press to continue combat."
/// (Giovanni; 3 pool.)
pub static SCAPELLI: CardDef = CardDef {
    name: "Scapelli, The Family \"Mechanic\"",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[Requirement::NoContinuePress],
            Limit::PerCombat,
            &[Effect::Press],
        ),
    ],
    ..CARD
};

/// "Unique mage with 2 life. 0 strength, 0 bleed. Mehemet can strike: 2R
/// damage. Mehemet can burn 1 blood and a master discipline card on a
/// vampire controlled by your prey as a Ⓓ action." The blood the vampire's,
/// none needed; a Discipline card needed (LSJ 20010816, LSJ 20010623); the
/// targets chosen (LSJ 20080809); at both controllers (PIB 20110929).
pub static MEHEMET: CardDef = CardDef {
    name: "Mehemet of the Ahl-i-Batin",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Labeled(
                        CardType::Master,
                        Label::Discipline,
                    )),
                    Requirement::TargetOnVampire,
                    Requirement::TargetOnPreyMinion,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetCardHostBurnsBlood(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "Unique mage with 2 life. 0 strength, 0 bleed. Tara can strike: 1R
/// damage. Tara can burn an equipment on a Ravnos as a Ⓓ action; that
/// Ravnos gains blood equal to the cost of the equipment, 1 blood instead
/// if the equipment has no cost." (Ravnos; 3 pool.) Any Methuselah's
/// Ravnos; the printed cost, pool or blood.
pub static TARA: CardDef = CardDef {
    name: "Tara, The Hollow One",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnClan("Ravnos"),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetCardHostGainsCostAsBlood { no_cost: 1 },
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "Unique werewolf with 4 life. 3 strength, 0 bleed. Walks-With-Might gets
/// +1 intercept against Ministries. Master cards cost you 1 additional pool
/// to play. Each strike or damaging effect made against him inflicts 1 less
/// damage on him." (2 pool.) His controller's masters (LSJ 20081124-1);
/// every source of damage, before prevention (Dam the Heart's River's
/// mirror wording, rules-qa 84.6; unpreventable too, LSJ 20100519).
pub static WALKS_WITH_MIGHT: CardDef = CardDef {
    name: "Walks-With-Might",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostInterceptVsActingClan {
            n: 1,
            clan: "Ministry",
        }),
        Effect::Layer(Modifier::ControllerMasterSurcharge(1)),
        Effect::Layer(Modifier::DamageLessFromEach(1)),
    ])],
    ..CARD
};

/// "Unique werewolf with 3 life. 3 strength, 0 bleed. Werewolf Pack is not
/// affected by damage from melee weapons." (Gangrel; 4 pool.) Immune:
/// inflicted, never successfully (rules-qa 116.138), only a weapon printed
/// "melee weapon" (rules-qa 127.236), what the strike adds included (TOM
/// 19960225).
pub static WEREWOLF_PACK: CardDef = CardDef {
    name: "Werewolf Pack",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::MeleeWeaponDamageImmune),
    ])],
    ..CARD
};

/// "Mortal with 2 life. 1 strength, 0 bleed. As a Ⓓ action, Arcanum
/// Investigator can burn an equipment card possessed by a minion controlled
/// by your predator or prey." Directed at the equipment's controller (LSJ
/// 20090324); a locquipment in play is no equipment (LSJ 20080114).
pub static ARCANUM_INVESTIGATOR: CardDef = CardDef {
    name: "Arcanum Investigator",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                Requirement::TargetOnPredatorOrPreyMinion,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "Unique mortal with 2 life. 2 strength, 0 bleed. This ally can burn a
/// location controlled by your prey as a Ⓓ action." Directed at the prey
/// (group "Directed at a card").
pub static THE_BRUISERS: CardDef = CardDef {
    name: "Bruisers, The",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[printed_action(
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::CardControlledByPrey,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "Ghoul with 1 life. 1 strength, 0 bleed. If a card played or controlled
/// by another Methuselah would burn a location you control, you can instead
/// burn Guardian Ghoul." Its controller's choice, locked or not; another
/// Methuselah's card only.
pub static GUARDIAN_GHOUL: CardDef = CardDef {
    name: "Guardian Ghoul",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::MayBurnInsteadOfOwnLocation,
    ])],
    ..CARD
};

const GOTH_BAND_TO: &[Requirement] = &[
    Requirement::TargetCard(CardFilter::Type(CardType::Master)),
    Requirement::TargetUsesCounters,
    Requirement::TargetCounterRoom,
];

/// "Unique mortal with 2 life. 1 strength, 0 bleed. As a +1 stealth Ⓓ
/// action, the Goth Band may move one counter from any master card
/// controlled by another Methuselah to a master card you control that uses
/// counters. The counter is changed to a counter of the type appropriate to
/// the new card." Never from one's own (RTR 19980707), the counter's type
/// the new card's (RTR 19970306); the destination named as the action is
/// announced.
pub static GOTH_BAND: CardDef = CardDef {
    name: "Goth Band",
    modes: &[recruit(&[Effect::DeclareAction(ActionKind::Recruit)])],
    abilities: &[ModeDef {
        requires: &[Requirement::ControlsCardWith(GOTH_BAND_TO)],
        ..printed_action(
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Master)),
                    Requirement::NotControlled,
                    Requirement::TargetCardCountersAtLeast(1),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::MoveTargetCounterToChosen(GOTH_BAND_TO),
            ],
        )
    }],
    ..CARD
};

/// "Ally with 3 life. 2 strength, 0 bleed. Gargoyle Slave cannot use ranged
/// weapons. Gargoyle may prevent one damage each combat. If Gargoyle has
/// less than 3 life, he or she can gain one life as a +1 stealth action."
/// No slave nor Gargoyle (LSJ 20011210-4); a ranged weapon held, unusable
/// (rules-qa 127.17, 127.83); the life checked as the action is declared.
pub static GARGOYLE_SLAVE: CardDef = CardDef {
    name: "Gargoyle Slave",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::HostNoRangedWeapons),
    ])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::DamagePending],
                &[Effect::Prevent(1)],
            )
        },
        ModeDef {
            requires: &[Requirement::HostBelowStartingLife],
            ..printed_action(
                None,
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::AddHostBlood(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "Ghoul with 2 life. 1 strength, 0 bleed. This ally can strike: 1R damage.
/// This ally can play cards requiring basic Potence [pot] as a 2-capacity
/// vampire." Independent (LSJ 20020503).
pub static GHOULED_STREET_THUG: CardDef = CardDef {
    name: "Ghouled Street Thug",
    modes: &[recruit(&[
        Effect::DeclareAction(ActionKind::Recruit),
        Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
            disciplines: &["pot"],
            capacity: 2,
            non_action: false,
            non_ally: false,
            sect: Sect::Independent,
            strike_only: false,
            once_per_combat: false,
            combat_only: false,
            once_per_turn: false,
            one_of_combo: false,
        })),
    ])],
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
    ..CARD
};
