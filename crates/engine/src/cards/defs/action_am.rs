//! Card definitions: `action_am` shard.

use super::*;

/// Make the Misere: one mode per set of Disciplines used.
macro_rules! misere {
    ($($e:expr),*) => {
        anarch_bleed(
            LOCKED_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                $($e),*
            ],
        )
    };
}

/// "+1 stealth action. Requires an Anarch with capacity 5 or more. Title.
/// Put this card on this Anarch to represent the unique Anarch title of
/// Baron of <city>. While this Anarch is <clan> or <clan> antitribu, they
/// get +1 vote during referendums they call. Vampires can call a
/// referendum to burn this card as a +1 stealth political action; during
/// that referendum, non-Anarch titles are worth -1 vote." A contested
/// title: the card face down, its action unusable (LSJ 20070808-2).
macro_rules! fee_stake {
    // No clan's vote when calling (Fee Stake: Perth).
    ($name:ident, $printed:expr, $city:expr) => {
        pub static $name: CardDef = CardDef {
            name: $printed,
            modes: &[action_at(
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::ActorCapacityAtLeast(5),
                ],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::PutOnActor,
                    Effect::RepresentsTitle(crate::crypt::Title::Baron($city)),
                ],
            )],
            abilities: &[mode_of(
                &[Window::ActionDeclarePolitical],
                Actor::ActingCandidate,
                &[Requirement::ActorVampire],
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::AddStealth(1),
                    Effect::CallReferendum(&FEE_STAKE_BURN),
                ],
            )],
            ..CARD
        };
    };
    ($name:ident, $printed:expr, $city:expr, $clans:expr) => {
        pub static $name: CardDef = CardDef {
            name: $printed,
            modes: &[action_at(
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::ActorCapacityAtLeast(5),
                ],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::PutOnActor,
                    Effect::RepresentsTitle(crate::crypt::Title::Baron($city)),
                    Effect::Layer(Modifier::HostVoteWhenCalling($clans)),
                ],
            )],
            abilities: &[mode_of(
                &[Window::ActionDeclarePolitical],
                Actor::ActingCandidate,
                &[Requirement::ActorVampire],
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::AddStealth(1),
                    Effect::CallReferendum(&FEE_STAKE_BURN),
                ],
            )],
            ..CARD
        };
    };
}

/// "[pre] Ⓓ Bleed with +1 bleed. [PRE] +1 stealth action. Ⓓ Steal an ally
/// controlled by another Methuselah." The ally changes controller with the
/// cards on it; if it left play before resolution, the action is
/// successful with no effect (PIB 20121031).
pub static ENTRANCEMENT: CardDef = CardDef {
    name: "Entrancement",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::NotControlled, Requirement::TargetAlly],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::StealTargetAlly,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [dom] Ⓓ Steal a retainer controlled by another
/// vampire. [DOM] Ⓓ Steal an ally controlled by another Methuselah." (1
/// blood.) Requirements do not apply to a card taken in play (TOM
/// 19960226-1); a retainer on one of the acting Methuselah's other
/// vampires makes the action undirected (rules-qa 17.4).
pub static FAR_MASTERY: CardDef = CardDef {
    name: "Far Mastery",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetOnVampire,
                    Requirement::NotHost,
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::StealTargetCard,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::NotControlled, Requirement::TargetAlly],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::StealTargetAlly,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Requires an Anarch. Unique. Put this card in play
/// with 1 counter. During your unlock phase, add 1 counter to this card.
/// During each other Methuselah's unlock phase, that Methuselah burns X
/// pool and/or cards at random from their hand, where X is the number of
/// counters on this card. Vampires can burn this card as a Ⓓ action that
/// costs 1 pool." The others' rider is announced as a card count (the
/// rest pool; LSJ 20090618); the burn's pool is paid at resolution.
pub static CONSTANT_REVOLUTION: CardDef = CardDef {
    name: "Constant Revolution",
    modes: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Anarch])],
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EnterWithCounters(1),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::PoolAtLeast(1)],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::PayPool(1),
            Effect::BurnSource,
        ],
    )],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::AddCounter(1)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Others,
            requires: &[Requirement::CountersAtLeast(1)],
            effects: &[Effect::PoolOrRandomCardsPerCounter],
        },
    ],
    ..CARD
};

/// Nosferatu. "+1 stealth action. X is the number of copies of this card you
/// control. Put this card in play. During your unlock phase, your prey burns 1
/// pool. Minions can burn this card as a Ⓓ action." X is read when the cost is
/// paid (copies already in play); the unlock-phase burn is the controller's
/// mandatory effect (rules-qa 6.1); the burn action is directed at the
/// controller (undirected, +1 stealth, for their own minions).
pub static CREEPING_SABOTAGE: CardDef = CardDef {
    name: "Creeping Sabotage",
    modes: &[ModeDef {
        terms: Some(Terms::CopiesControlled),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..CARD
};

/// "[def] This action is at +1 stealth if it is undirected. Put this card
/// on any minion. Other Methuselahs' actions targeting this minion cost
/// monsters an additional blood or life. If this minion is a monster, he or
/// she burns a blood or life when he or she attempts an action or a block.
/// This minion may burn this card as an action. A minion can have only one
/// Lock." Controlled by the host's Methuselah; any one target is enough
/// (LSJ 20080809-2, RTR 20081119).
pub static LOCK: CardDef = CardDef {
    name: "Lock",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[Requirement::TargetWithout(Holding::Named("Lock"))],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StealthIfOwnTarget(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::TargetedCostsMonsters(1)),
            Effect::Layer(Modifier::HostBurnsToAttempt(1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [tha] Search your library for an equipment card and
/// equip this vampire with it (requirements and cost apply as normal;
/// shuffle afterward). [THA] As above, but this is a +3 stealth action."
/// (1 blood.) The equipment is chosen at resolution ([RBK search]); one
/// whose blood cost the vampire cannot pay is not offered (rules-qa 9.3).
pub static MAGIC_OF_THE_SMITH: CardDef = CardDef {
    name: "Magic of the Smith",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchEquip(&[]),
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::SearchEquip(&[]),
            ],
        ),
    ],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +2 bleed. [DOM] +1 stealth action. Add 3 blood to
/// a younger vampire in your uncontrolled region."
pub static GOVERN_THE_UNALIGNED: CardDef = CardDef {
    name: "Govern the Unaligned",
    modes: &[
        bleed_action!(2),
        uncontrolled_blood!(&[Requirement::Younger], 3),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +1 bleed. [PRE] +1 stealth action. Add 2 blood to
/// a younger vampire in your uncontrolled region."
pub static ENCHANT_KINDRED: CardDef = CardDef {
    name: "Enchant Kindred",
    modes: &[
        bleed_action!(1),
        uncontrolled_blood!(&[Requirement::Younger], 2),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +1 bleed. [PRE] Ⓓ Bleed with +2 bleed."
pub static INTIMIDATION: CardDef = CardDef {
    name: "Intimidation",
    modes: &[bleed_action!(1), bleed_action!(2)],
    ..CARD
};

/// "+1 stealth action. [pre] Put this card on this vampire. This vampire
/// gets +1 bleed. A vampire can have only one Heart of the City. [PRE] As
/// above, but this vampire gets +2 bleed." (2 blood.)
pub static HEART_OF_THE_CITY: CardDef = CardDef {
    name: "Heart of the City",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorWithout(Holding::Named(
                "Heart of the City",
            ))],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorWithout(Holding::Named(
                "Heart of the City",
            ))],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
    ],
    ..CARD
};

/// "[ani] The bleed is with +1 bleed. [obf] If the bleed is successful, you
/// can lock a minion controlled by the target Methuselah. [pre] If the
/// bleed is successful, add 1 blood to a vampire in your uncontrolled
/// region." The [obf] minion is chosen at resolution, the prey needing
/// none (ANK 20240706). Modes: [ani], [obf], [pre], then each larger set.
pub static BREAK_THE_BONDS: CardDef = CardDef {
    name: "Break the Bonds",
    modes: &[
        anarch_bleed(
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[Effect::LockMinionOfTarget]),
            ],
        ),
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[Effect::BloodToUncontrolledTarget(1)]),
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::LockMinionOfTarget]),
            ],
        ),
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::BloodToUncontrolledTarget(1)]),
            ],
        ),
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[
                    Effect::LockMinionOfTarget,
                    Effect::BloodToUncontrolledTarget(1),
                ]),
            ],
        ),
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[
                    Effect::LockMinionOfTarget,
                    Effect::BloodToUncontrolledTarget(1),
                ]),
            ],
        ),
    ],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +2 bleed. [DOM] As above, and if the bleed is
/// successful (for 1 or more), add 2 blood to a younger vampire you control
/// or in your uncontrolled region." (1 blood; Salubri.) The vampire is
/// chosen when the card is played (ANK 20240628-2): [DOM] splits by where
/// it is (`lines`).
pub static FEAST_OF_THE_SOULS_SECRETS: CardDef = CardDef {
    name: "Feast of the Soul's Secrets",
    lines: &[0, 1, 1],
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(2, false)],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::Younger,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::IfBleedSuccessful(&[Effect::BloodToTarget(2)]),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Uncontrolled, &[Requirement::Younger]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::IfBleedSuccessful(&[Effect::BloodToUncontrolledTarget(2)]),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [cel] Ⓓ Bleed. [CEL] Ⓓ Enter combat with a locked
/// minion. This acting vampire gets 1 optional maneuver during that
/// combat." (1 blood.) A target unlocked by resolution: the action fizzles
/// (ANK 20210124, LSJ 20070411, LSJ 20090514).
pub static FLEETNESS: CardDef = CardDef {
    name: "Fleetness",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetLocked,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "[cel][tha] Ⓓ Enter combat with a minion. This acting vampire gets 1
/// optional press during that combat. [CEL][THA] As above, and the opposing
/// minion cannot strike: combat ends during the first round of that
/// combat."
pub static HUNTERS_MARK: CardDef = CardDef {
    name: "Hunter's Mark",
    modes: &[
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Press),
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Press),
                Effect::InResultingCombat(BlockRider::OpponentNoCombatEndsFirstRound),
            ],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [cel] Ⓓ Steal 1 pool from another Methuselah. [pot]
/// Ⓓ Enter combat with a minion. [pre] Ⓓ Bleed with +1 bleed." A choice:
/// one Discipline (rules-qa 25.2).
pub static LINE_BRAWL: CardDef = CardDef {
    name: "Line Brawl",
    modes: &[
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealPoolFromTarget(1),
            ],
        ),
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
    ],
    ..CARD
};

/// "+3 stealth action. [pot] Put this card on this vampire. This vampire
/// gets +1 strength. This vampire can strike: burn equipment. Burn this
/// card if this vampire is in torpor. A vampire can have only one Heroic
/// Might. [POT] As above, with an additional +1 strength, and this vampire
/// can strike: 2R damage." (3 blood.) The equipment is named with the
/// strike.
pub static HEROIC_MIGHT: CardDef = CardDef {
    name: "Heroic Might",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Heroic Might"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::PutOnActor,
                strength_on_bearer(1),
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Heroic Might"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::PutOnActor,
                strength_on_bearer(2),
            ],
        ),
    ],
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
                &[Window::CombatStrikeDeclaration],
                Actor::Host,
                &[],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 0 })],
            )
        },
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::SuperiorVersion],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[dom][pro] Only usable before range is determined. This vampire gets
/// +1 strength this combat. A vampire can play only one Monstrous Form each
/// round. [DOM][PRO] +1 stealth action. Put this card on this vampire.
/// During combat, you can lock this card to give this vampire +1 strength
/// this round, or 1 maneuver or press."
pub static MONSTROUS_FORM: CardDef = CardDef {
    name: "Monstrous Form",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::Combatant,
                &[Requirement::ActorVampire],
                &[Effect::StrengthThisCombat(1)],
            )
        },
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatUntimed],
            Actor::Host,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::StrengthThisRound(1)],
        ),
        mode_of(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::Maneuver],
        ),
        mode_of(
            &[Window::CombatPress],
            Actor::Host,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::Press],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [tha] Employ an animal retainer from your hand
/// ignoring requirements (pay cost as normal). [THA] Put this card on a
/// minion you control. The attached minion gets 1 optional maneuver each
/// combat and +1 strength." (1 pool.) The retainer is named with the play
/// (as Pack Alpha, LSJ 20100130); its version follows the vampire's
/// Disciplines (LSJ 20080803); it is not an employ action (ANK 20180817).
pub static BIOTHAUMATURGIC_EXPERIMENT: CardDef = CardDef {
    name: "Biothaumaturgic Experiment",
    modes: &[
        ModeDef {
            terms: Some(Terms::EmployFromHandIgnoring(CardFilter::HasLabel(
                Label::Animal,
            ))),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::EmployNamed,
                ],
            )
        },
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::Controlled]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                strength_on_bearer(1),
            ],
        ),
    ],
    abilities: &[crate::cards::vampires::MANEUVER_EACH_COMBAT],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play with 1 counter. During
/// your unlock phase, add 1 counter to this card. During your prey's unlock
/// phase, for each counter on this card, they burn 1 pool or remove a
/// library card at random in their ash heap from the game. Hecata you
/// control with capacity 4 or more can add 1 counter to this card as a +1
/// stealth action. Vampires can burn this card as a Ⓓ action." (Hecata.)
/// The prey's payment is announced as a count of ash heap cards, the rest
/// pool (as Constant Revolution, LSJ 20090618). The granted action
/// requires Hecata (LSJ 20080604).
pub static GATE_OF_ACHERON: CardDef = CardDef {
    name: "Gate of Acheron, The",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EnterWithCounters(1),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorClan("Hecata"),
                Requirement::ActorCapacityAtLeast(4),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AddCounter(1),
            ],
        ),
        VAMPIRES_BURN_THIS,
    ],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::AddCounter(1)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Prey,
            requires: &[Requirement::CountersAtLeast(1)],
            effects: &[Effect::PoolOrAshCardsPerCounter],
        },
    ],
    ..CARD
};

/// "[ani] Ⓓ Bleed with +1 bleed. [ANI] Frenzy. Ⓓ Enter combat with and lock
/// a vampire. The target vampire is considered the acting minion during
/// that combat." The lock and the combat are simultaneous, both lost if the
/// action ends first (ANK 20200702); another effect changing the acting
/// minion later takes precedence (ANK 20211022). Another Methuselah's
/// ready vampire (rules-qa 17.3).
pub static DEEP_SONG: CardDef = CardDef {
    name: "Deep Song",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::Frenzy,
                Effect::EnterCombatWithTarget,
                Effect::TargetActsInCombat,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile baron. Put this card in play. It
/// becomes a 1-capacity (non-unique) Anarch vampire of the same clan as the
/// acting vampire and must hunt this turn. You can search your library
/// (shuffle afterward), hand and/or ash heap for a Discipline master card and
/// put it on this new vampire." Requiring a baron, it requires an Anarch (LSJ
/// 20080603); not a sterile one (Effie Lowery, Sahana). The new vampire enters
/// with no blood; it is no vampire in the ash heap (LSJ 20020115) — its card
/// goes there as a library card — and, moved to the uncontrolled region, it
/// stays a vampire and can be influenced (RTR 19990712).
pub static CHILDE_OF_THE_REVOLUTION: CardDef = CardDef {
    name: "Childe of the Revolution",
    modes: &[action_at(
        &[BARON, Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: Some(Sect::Anarch),
                clan: BornClan::Sire,
                slave: false,
                master_search: Some(&[]),
                blood_from_sire: 0,
                must_hunt: true,
                idle: false,
                born: &crate::state::NEWBORN,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a prince or justicar. Add 4 blood to
/// another vampire." (1 blood.) Any Methuselah's, in torpor too (rulebook:
/// torpor vampires are eligible targets); at another Methuselah's, directed
/// at them (Ⓓ is only indicative, rules-qa 20.1).
pub static FIFTH_TRADITION: CardDef = CardDef {
    name: "Fifth Tradition: Hospitality",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR],
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::OtherThanActor],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodToTarget(4),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a prince or justicar. Add 3 blood to a
/// younger vampire in your uncontrolled region." (1 blood.)
pub static FOURTH_TRADITION: CardDef = CardDef {
    name: "Fourth Tradition: The Accounting",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR],
        target(TargetKind::Uncontrolled, &[Requirement::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodToUncontrolledTarget(3),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Ⓓ Enter combat with a vampire. [AUS] As
/// above, and at the end of that combat, if this vampire is ready and the
/// opposing vampire is not, add 2 blood to a Salubri in your uncontrolled
/// region." (Salubri.) The Salubri is chosen then.
pub static HUNTING_THE_BEAST: CardDef = CardDef {
    name: "Hunting the Beast",
    modes: &[
        action_at(
            &[],
            VAMPIRE_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[],
            VAMPIRE_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::UncontrolledBloodIfWon {
                    clan: "Salubri",
                    n: 2,
                }),
            ],
        ),
    ],
    ..CARD
};

const MISERE_CEL: Effect = Effect::InResultingCombat(BlockRider::Maneuver);

const MISERE_POT: Effect = Effect::InResultingCombat(BlockRider::Strength(1));

/// "Requires an Anarch. More than one Discipline can be used to play this
/// card. Ⓓ Enter combat with a locked minion. [cel] This Anarch gets 1
/// optional maneuver during that combat. [obf] This is a +1 stealth
/// action. [pot] This Anarch gets +1 strength during that combat." Modes:
/// [cel], [obf], [pot], then each larger set (LSJ 20011204-3, PIB
/// 20130704). A target unlocked by resolution: the action fizzles (ANK
/// 20210124).
pub static MAKE_THE_MISERE: CardDef = CardDef {
    name: "Make the Misere",
    modes: &[
        misere!(MISERE_CEL),
        misere!(Effect::AddStealth(1)),
        misere!(MISERE_POT),
        misere!(Effect::AddStealth(1), MISERE_CEL),
        misere!(MISERE_CEL, MISERE_POT),
        misere!(Effect::AddStealth(1), MISERE_POT),
        misere!(Effect::AddStealth(1), MISERE_CEL, MISERE_POT),
    ],
    ..CARD
};

/// "Ⓓ Stun an unlocked vampire".
const STUN_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::NotControlled,
        Requirement::TargetVampire,
        Requirement::TargetUnlocked,
    ],
);

/// "[pre] Ⓓ Stun an unlocked vampire. [PRE] As above, and this is a +1
/// stealth action." (1 blood.) A target locked by resolution: the action
/// fizzles (ANK 20210124).
pub static MIND_NUMB: CardDef = CardDef {
    name: "Mind Numb",
    modes: &[
        action_at(
            &[],
            STUN_TARGET,
            &[Effect::DeclareAction(ActionKind::Card), Effect::Stun],
        ),
        action_at(
            &[],
            STUN_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::Stun,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Ⓓ Burn an equipment. [OBF] Ⓓ Burn a location." Directed at the
/// card's controller, not the minion it is on (LSJ 20090324); one's own is
/// undirected. A location in play is no equipment (Living Manse).
pub static CONCEAL: CardDef = CardDef {
    name: "Conceal",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Equipment,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "[dom] +1 stealth action. Ⓓ Bleed with +1 bleed. [DOM] Ⓓ Steal a
/// location." (2 blood.) Another Methuselah's location: its control changes
/// and nothing else (RTR 19980623); one on a minion moves onto a minion of
/// the player's (RTR 19960112).
pub static DOMINATE_KINE: CardDef = CardDef {
    name: "Dominate Kine",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::NotControlled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealLocation,
            ],
        ),
    ],
    ..CARD
};

/// "[dom] Ⓓ Steal a vampire in torpor controlled by another Methuselah.
/// [DOM] As above, and this acting vampire can burn 2 blood to move the
/// stolen vampire to your ready region." Out of torpor by resolution: the
/// action fizzles (ANK 20210124); the 2 blood is a burn, not a cost (ANK
/// 20210226).
pub static GRAVEROBBING: CardDef = CardDef {
    name: "Graverobbing",
    modes: &[
        action_at(
            &[],
            GRAVEROBBING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealTargetVampire,
            ],
        ),
        action_at(
            &[],
            GRAVEROBBING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealTargetVampire,
                Effect::StolenToReadyForBlood(2),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [ani] Put this card in play. During your unlock
/// phase, your prey burns 1 pool. You can burn only 1 pool each turn with
/// Army of Rats cards. Minions can burn this card as a Ⓓ action." The burn
/// action is directed at the controller (undirected for their own
/// minions).
pub static ARMY_OF_RATS: CardDef = CardDef {
    name: "Army of Rats",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::OneCopyPerTurn],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Requires a prince or justicar. Put this card in
/// play. Each Methuselah controlling a non-Camarilla vampire burns 1 pool
/// during their unlock phase. Methuselahs can burn a non-Camarilla vampire
/// they control during their master phase to burn this card." (1 blood.)
/// Copies stack (ANK 20200703-4); the condition is read as the burn
/// resolves, other unlock effects first if the player wants (ANK
/// 20181016).
pub static JUDGMENT_CAMARILLA_SEGREGATION: CardDef = CardDef {
    name: "Judgment: Camarilla Segregation",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetSectNot(Sect::Camarilla),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BurnTargetMinion, Effect::BurnSelf],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::ActiveControlsNonSect(Sect::Camarilla)],
        effects: &[Effect::BurnPool(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play. You can lock
/// Aranthebes to give a minion controlled by your predator -1 stealth.
/// While Aranthebes is unlocked, vampires with capacity 4 or less get -1
/// bleed against you. Vampires with capacity 5 or more can shuffle
/// Aranthebes into your library as a Ⓓ action." (1 pool.) The lock: any
/// time during the action before resolution, no block attempt needed (LSJ
/// 20020612) — on the acting minion. The action it provides requires
/// capacity 5 or more (LSJ 20080604). With the blocks, not as the
/// action is announced (rules-qa 66.1).
pub static ARANTHEBES: CardDef = CardDef {
    name: "Aranthebes, The Immortal",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::Layer(Modifier::YoungBleedAgainstController { max: 4, n: -1 }),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::ActingByPredator],
            &[Effect::LockSelf, Effect::ReduceStealth(1)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorCapacityAtLeast(5),
            ],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::ShuffleSourceIntoLibrary,
            ],
        ),
    ],
    ..CARD
};

/// Fee Stake's referendum: "burn this card; during that referendum,
/// non-Anarch titles are worth -1 vote" (the Priscus sub-referendum's votes
/// untouched, ANK 20180307-1: no Priscus in V5).
static FEE_STAKE_BURN: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnSource,
    grants: &[],
    non_anarch_titles_minus: true,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

fee_stake!(
    FEE_STAKE_BOSTON,
    "Fee Stake: Boston",
    "Boston",
    &[Bearer::Clan("Toreador"), Bearer::Clan("Toreador antitribu")]
);

fee_stake!(
    FEE_STAKE_NEW_YORK,
    "Fee Stake: New York",
    "New York",
    &[Bearer::Clan("Brujah"), Bearer::Clan("Brujah antitribu")]
);

fee_stake!(
    FEE_STAKE_SEATTLE,
    "Fee Stake: Seattle",
    "Seattle",
    &[Bearer::Clan("Gangrel"), Bearer::Clan("Gangrel antitribu")]
);

/// "+1 stealth action. Unique. Not usable if any non-mandatory actions have
/// been performed this turn. Put this card on this Assamite and unlock
/// them. This Assamite gets +1 bleed. If your prey is ousted, you gain 4
/// additional pool. Burn this card during your unlock phase." (Banu Haqim,
/// the Assamites' V5 name.)
pub static KHABAR_GLORY: CardDef = CardDef {
    name: "Khabar: Glory",
    modes: &[action_at(
        &[Requirement::NoOptionalActionThisTurn],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActor,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    riders: &[
        Rider {
            hook: Hook::PreyOusted,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::GainPool(4)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "[obf] or [pre] Ⓓ Bleed with +1 bleed. [OBF] or [PRE] As above, and if
/// the bleed is successful (for 1 or more), this vampire can burn 1 blood
/// to draw 1 card from your crypt." (Path of Cathari.) The draw offered
/// after resolution, from an empty crypt none.
pub static ENTHRALL: CardDef = CardDef {
    name: "Enthrall",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::CryptForBloodIfBleedSuccessful(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a Sabbat vampire. Put this card on this
/// Sabbat vampire and unlock them. This Sabbat vampire gets +1 intercept
/// during actions directed at their controller. A vampire can have only one
/// Abbot." Directed at a card they control too, not at another Methuselah
/// (LSJ 20061222).
pub static ABBOT: CardDef = CardDef {
    name: "Abbot",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorWithout(Holding::Named("Abbot")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActor,
            Effect::Layer(Modifier::HostInterceptDirectedAtYou {
                n: 1,
                who: Bearer::Sect(Sect::Sabbat),
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Ⓓ Enter combat with a minion. At the end of that
/// combat, if only one combatant is ready, the controller of the opposing
/// minion burns 1 pool." (Path of Caine.) The opponent of the ready one:
/// the acting minion down, its own controller pays (rules-qa 54.7).
pub static ABUSE_OF_POWER: CardDef = CardDef {
    name: "Abuse of Power",
    modes: &[action_at(
        &[],
        COMBAT_TARGET,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::OpposingBurnsPoolIfOneReadyAfterCombat(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Put this card in play. During your prey's unlock
/// phase, for each vampire in torpor they control, they burn 1 pool. If
/// your prey controls no vampires in torpor or after they are ousted, burn
/// this card. A Methuselah can have only one Augury of Doom." (Path of
/// Caine.) The "no vampires in torpor" read in that unlock phase (rules-qa
/// 54.2).
pub static AUGURY_OF_DOOM: CardDef = CardDef {
    name: "Augury of Doom",
    modes: &[action_at(
        &[Requirement::OnePerMethuselah],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Prey,
            requires: &[],
            effects: &[Effect::PreyBurnsPoolPerTorpor],
        },
        Rider {
            hook: Hook::PreyOusted,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "Requires a Sabbat vampire. Ⓓ Bleed with +1 bleed. Anarchs get -1
/// intercept during this action. If this vampire is Tzimisce and the bleed
/// is successful, this Tzimisce can burn 1 blood during your next discard
/// phase to unlock." This turn's discard phase; the clan read as the bleed
/// succeeds and again there (rules-qa 54.5).
pub static FIENDISH_TONGUE: CardDef = CardDef {
    name: "Fiendish Tongue",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            PLUS_ONE_BLEED,
            Effect::SectInterceptThisAction(Sect::Anarch, -1),
            Effect::DiscardUnlockIfBleedSuccessful {
                clan: "Tzimisce",
                blood: 1,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play with 4 counters. Once
/// each combat, you can burn 1 counter from this card to give a wraith or
/// zombie ally you control 1 maneuver or press. If this card has no
/// counters, burn it." (Path of Death and the Soul.)
pub static DANCE_OF_THE_DEAD: CardDef = CardDef {
    name: "Dance of the Dead",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EnterWithCounters(4),
        ],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatBeforeRange, Window::CombatDetermineRange],
                Actor::ForOwnCombatant,
                &[
                    Requirement::CountersAtLeast(1),
                    Requirement::ActorAllyOf(WRAITH_OR_ZOMBIE_LABELS),
                ],
                &[
                    Effect::RemoveCounter(1),
                    Effect::OptionalManeuver,
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatPress],
                Actor::ForOwnCombatant,
                &[
                    Requirement::CountersAtLeast(1),
                    Requirement::ActorAllyOf(WRAITH_OR_ZOMBIE_LABELS),
                ],
                &[
                    Effect::RemoveCounter(1),
                    Effect::OptionalPress,
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
    ],
    ..CARD
};

/// "Do not replace until after this action. Ⓓ Enter combat with a minion.
/// This acting minion gets 1 optional maneuver during that combat." Not
/// replaced if blocked: replaced as the action ends, after every combat and
/// after-resolution effect (LSJ 20001120, LSJ 20101021); no continuing "as
/// if unblocked" after its combat (RTR 19970630).
pub static BUMS_RUSH: CardDef = CardDef {
    name: "Bum's Rush",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[action_at(
        &[],
        COMBAT_TARGET,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::Maneuver),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Condemnation. [chi] Ⓓ Lock a younger vampire. [dai]
/// Requires an infernal vampire. Ⓓ Put this card on a ready vampire. The
/// attached vampire gets -3 votes. Burn all other condemnation cards on
/// this minion. [DAI] As [dai] above, and the attached vampire burns 1
/// blood after a referendum passes." Votes, not ballots (PIB 20110802),
/// net negative counting as none (ANK 20251125); any Methuselah's vampire,
/// Ⓓ a reminder; after any referendum, a blood hunt included.
pub static CONDEMNATION_MUTE: CardDef = CardDef {
    name: "Condemnation: Mute",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
                CONDEMNATION_VOTES,
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
                CONDEMNATION_VOTES,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::AnyReferendumPassed,
        scope: RiderScope::Every,
        requires: &[Requirement::CardMode(2)],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

const CONDEMNATION_VOTES: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Votes,
    n: -3,
    during: &[],
    who: Bearer::Any,
});

/// "+1 stealth action. Put this card with X ritual counters on this Baali,
/// where X is this Baali's capacity. This Baali can put 1 ritual counter on
/// this card as a +1 stealth action. If this card has 11 or more ritual
/// counters, move this card to your ready region, burn this Baali and
/// choose three Disciplines; this card becomes a 9-capacity unique
/// clanless Independent infernal vampire with 4 strength, 3 bleed, the
/// chosen three Disciplines at the superior level and 9 blood who can enter
/// combat with a minion as a Ⓓ action and can prevent 1 damage each
/// combat." (1 blood; Baali.) The counter action requires a Baali (LSJ
/// 20080604); none while its Methuselah controls a Great Beast (LSJ
/// 20101130). Not a vampire in the ash heap (LSJ 20020115). The 11th
/// counter's action puts a vampire in play: not a sterile Baali's (LSJ
/// 20060815, LSJ 20011212).
pub static CALL_THE_GREAT_BEAST: CardDef = CardDef {
    name: "Call the Great Beast",
    modes: &[action_at(
        &[Requirement::NoGreatBeastControlled],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::CountersFromActorCapacity { half: false },
            Effect::GreatBeastAtEleven,
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorIsHost,
                Requirement::ActorClan("Baali"),
                Requirement::NoGreatBeastControlled,
                Requirement::CountersAtMost(9),
            ],
            CALL_THE_GREAT_BEAST_COUNTER,
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorIsHost,
                Requirement::ActorClan("Baali"),
                Requirement::NoGreatBeastControlled,
                Requirement::CountersAtLeast(10),
                Requirement::ActorNotSterile,
            ],
            CALL_THE_GREAT_BEAST_COUNTER,
        ),
    ],
    ..CARD
};

const CALL_THE_GREAT_BEAST_COUNTER: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Ability),
    Effect::AddStealth(1),
    Effect::AddCounter(1),
    Effect::GreatBeastAtEleven,
];

/// "+1 stealth action. Requires an infernal vampire. Unique. [dai] Put this
/// card on this vampire. During each other Methuselah's unlock phase, they
/// burn 1 pool if this vampire is ready. [DAI] As [dai] above, and once
/// each combat, this vampire can strike: put 1 corruption counter on the
/// opposing minion; if the number of your corruption counters on the minion
/// equals or exceeds their capacity or cost, you can burn those counters to
/// steal the opposing minion after the resolution of this strike (ending
/// combat)." (Baali.) The card itself goes on the vampire (rules-qa 47.1),
/// remembering its level; the pool burn a mandatory effect of each other
/// Methuselah's unlock phase, the vampire's readiness read as it resolves.
/// The strike at close range (rules-qa 21.1), once over the combat
/// (rules-qa 14.2); the steal part of its resolution, dodged with it (ANK
/// 20200909), only the striker's counters counting (rules-qa 35.2).
pub static CONTAGION: CardDef = CardDef {
    name: "Contagion",
    modes: &[
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::CardMode(1)],
            &[Effect::Strike(StrikeKind::Corrupt)],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Others,
        requires: &[Requirement::HostReady],
        effects: &[Effect::BurnPool(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Hunt at +4 hunt. After successful resolution, a
/// referendum is called to call a blood hunt on this vampire (independent of
/// the action, just as if they had committed diablerie)." 5 blood, hunt bonuses
/// on top (rules-qa 59.1); "successful" means unblocked and a successful hunt
/// (LSJ 20090411), at capacity too (rules-qa 63.2); not a diablerie (LSJ
/// 20090724, ANK 20180129-1); still a blood hunt (LSJ 20091026), part of the
/// action, before its after-resolution window (LSJ 20100112, PIB 20121028). A
/// special hunt: once each turn (rulebook).
pub static ABACTOR: CardDef = CardDef {
    name: "Abactor",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::HuntAction,
            Effect::HuntAt(4),
            Effect::BloodHuntIfHuntSuccessful,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Unique. [chi] Put this card in play with 1 counter.
/// During your unlock phase, a ready vampire with Chimerstry [chi] you
/// control can move 1 blood to this card. You can burn X counters from this
/// card to reduce a bleed against you by X. [CHI] As above, but this card
/// comes into play with 2 counters." The move once each unlock phase
/// (rules-qa 6.6); the burn once each bleed (rules-qa 63.14).
pub static ILLUSORY_RESOURCES: CardDef = CardDef {
    name: "Illusory Resources",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::EnterWithCounters(1),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::EnterWithCounters(2),
            ],
        ),
    ],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetDiscipline("chi"),
                    Requirement::ActorReady,
                    Requirement::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::BloodToCard(1)],
            )
        },
        ModeDef {
            terms: Some(Terms::XCounters),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::Controller,
                &[
                    Requirement::IsBleed,
                    Requirement::DirectedAtYou,
                    Requirement::CountersAtLeast(1),
                ],
                &[Effect::RemoveCountersX, Effect::ReduceBleedX],
            )
        },
    ],
    ..CARD
};

/// "Requires a vampire. If this vampire is Ravnos, this is a +1 stealth
/// action. Put this card on this vampire. During your unlock phase, burn
/// this card and each other Methuselah chooses a ready vampire they control
/// who is not older than this vampire; if you control a ready Lasombra, you
/// choose the vampires instead; this vampire and the chosen vampires go to
/// torpor." Nothing played between the picks and the torpor (LSJ
/// 20050111); no action, so a Secure Haven vampire may be chosen (PIB
/// 20121028); not older than this vampire, the Lasombra controller choosing
/// too (ANK 20210529).
pub static BALTIMORE_PURGE: CardDef = CardDef {
    name: "Baltimore Purge",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StealthForClan {
                clan: "Ravnos",
                n: 1,
            },
            Effect::PutOnActor,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::Purge {
            chooser_clan: "Lasombra",
        }],
    }],
    ..CARD
};

/// "+1 stealth action. Add 2 blood to a younger Harbinger of Skulls in your
/// uncontrolled region, or search your crypt for a Harbinger of Skulls,
/// reveal them, and move them to your uncontrolled region (shuffle
/// afterward)." (Harbinger of Skulls.) The choice made as the card is
/// played (rules-qa default reading): the vampire to feed, chosen then
/// (ANK 20240628-2), or the search, made as it resolves.
pub static DISCIPLE_OF_LAZARUS: CardDef = CardDef {
    name: "Disciple of Lazarus",
    lines: &[0, 0],
    modes: &[
        uncontrolled_blood!(
            &[
                Requirement::Younger,
                Requirement::TargetClan("Harbinger of Skulls")
            ],
            2
        ),
        action_at(
            &[Requirement::CryptNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::CryptClanToUncontrolled {
                    clan: Some("Harbinger of Skulls"),
                    blood: 0,
                    younger: false,
                    max_level: None,
                    scarce: false,
                    with: None,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[dem] Ⓓ Bleed any Methuselah. Gain 1 pool if the bleed is successful
/// (for 1 or more). [DEM] As above, with +1 bleed." The Methuselah chosen
/// as the card is played.
pub static KINDRED_SPIRITS: CardDef = CardDef {
    name: "Kindred Spirits",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[Effect::GainPool(1)]),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(1, false),
                Effect::IfBleedSuccessful(&[Effect::GainPool(1)]),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [san] Unlock this Blood Brother and another ready
/// Blood Brother of the same circle. Only one Hive Mind can be played at
/// [san] each turn. [SAN] Add 3 blood to a Blood Brother of the same circle
/// in your uncontrolled region." (1 blood.) The other Blood Brother any
/// Methuselah's; the uncontrolled one by its printed circle.
pub static HIVE_MIND: CardDef = CardDef {
    name: "Hive Mind",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetSameCircle { sanguinus: true },
                ],
            ),
            ..action_at(
                &[Requirement::NotPlayedThisTurn],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::UnlockActor,
                    Effect::UnlockTarget,
                ],
            )
        },
        action_at(
            &[],
            target(
                TargetKind::Uncontrolled,
                &[Requirement::TargetSameCircle { sanguinus: true }],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(3),
            ],
        ),
    ],
    ..CARD
};

/// "Choose X other ready Blood Brothers you control who belong to the same
/// circle as this acting vampire. [san] Ⓓ Enter combat with a ready minion
/// controlled by another Methuselah. This acting vampire has +X strength
/// and +X capacity during this action (if this action if successful).
/// Before the combat begins, each chosen vampire must move 1 blood to the
/// acting vampire or this action is canceled. [SAN] As [san] above, and
/// this vampire may prevent up to X damage during that combat." The X
/// chosen as it is played; the blood moved at resolution, one that cannot
/// cancels it (rules-qa 68.6); the capacity until the action ends; the
/// prevention optional, unused points kept (ANK 20200318).
pub static COAGULATED_ENTITY: CardDef = CardDef {
    name: "Coagulated Entity",
    modes: &[
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::Others)),
            ..action_at(
                &[],
                COMBAT_TARGET,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::EnterCombatWithTarget,
                    Effect::CoagulateFromPicks { prevent: false },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::Others)),
            ..action_at(
                &[],
                COMBAT_TARGET,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::EnterCombatWithTarget,
                    Effect::CoagulateFromPicks { prevent: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "Ⓓ Enter combat with a locked minion. This acting minion gets 1 optional
/// maneuver during that combat." Unblocked with the target unlocked at
/// resolution, it fizzles: successful, no effect, not paid (ANK 20210124,
/// LSJ 20070411, LSJ 20090514; rules-qa 17.4).
pub static AMBUSH: CardDef = CardDef {
    name: "Ambush",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetLocked,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::Maneuver),
        ],
    )],
    ..CARD
};

/// "+1 stealth hunt action. [pro] Hunt, and put this card on this vampire.
/// This vampire can burn this card and 1 blood to get +1 stealth. A
/// vampire can have only one Loki's Gift. [PRO] Ⓓ As above, and burn 1
/// blood from any vampire. This vampire can burn this card as above, or can
/// burn it during the polling step of any referendum to get +2 votes." A
/// special hunt, once a turn (NRA); the blood burned not a hunt amount (ANK
/// 20220809).
pub static LOKIS_GIFT: CardDef = CardDef {
    name: "Loki's Gift",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Loki's Gift"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::HuntAt(0),
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Loki's Gift"))],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::HuntAt(0),
                Effect::PutOnActor,
                Effect::TargetBurnsBlood(1),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[
                Requirement::ActingIsHost,
                Requirement::StealthNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::BurnSelf,
                Effect::HostBurnBlood(1),
                Effect::AddStealth(1),
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[Requirement::AnyPollingStep, Requirement::CardMode(1)],
            &[Effect::BurnSelf, Effect::HostVotes(2)],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile vampire. Put this card in
/// play. It becomes a 1-capacity non-unique vampire of the same clan and
/// sect as the acting vampire, and must hunt this turn." (2 blood.) Childe
/// of the Revolution's vampire, with no Discipline master search; no
/// vampire in the ash heap (LSJ 20020115); moved to the uncontrolled
/// region, it stays a vampire (RTR 19990712).
pub static THE_EMBRACE: CardDef = CardDef {
    name: "Embrace, The",
    modes: &[action_at(
        &[Requirement::ActorVampire, Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Sire,
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: true,
                idle: false,
                born: &crate::state::NEWBORN,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Gain 2 pool." (Toreador antitribu.)
pub static ART_SCAM: CardDef = CardDef {
    name: "Art Scam",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::GainPool(2),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a Laibon or non-titled vampire. If this
/// vampire is Laibon, draw 1 card from your crypt. Otherwise, this vampire
/// becomes Laibon, and they unlock if they are Akunanse, Guruhi, Ishtarri,
/// Osebo, Assamite, Follower of Set, Ravnos, Lasombra, Tzimisce, Harbinger
/// of Skulls, or Salubri antitribu." Not by a Laibon with an empty crypt
/// (LSJ 20070411-2, RTR 20000501). Assamite and Follower of Set: Banu
/// Haqim and Ministry, their V5 names.
pub static MOZAMBIQUE_ALLURE: CardDef = CardDef {
    name: "Mozambique Allure",
    modes: &[action_at(
        &[Requirement::AnyOf(&[
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::CryptNotEmpty,
            ],
            &[
                Requirement::ActorUntitled,
                Requirement::ActorSectIn(&[
                    Sect::Camarilla,
                    Sect::Anarch,
                    Sect::Independent,
                    Sect::Sabbat,
                ]),
            ],
        ])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::LaibonOrCryptDraw(&[
                "Akunanse",
                "Guruhi",
                "Ishtarri",
                "Osebo",
                "Banu Haqim",
                "Ministry",
                "Ravnos",
                "Lasombra",
                "Tzimisce",
                "Harbinger of Skulls",
                "Salubri antitribu",
            ]),
        ],
    )],
    ..CARD
};

/// "+2 stealth action. Requires an unmerged advanced vampire. Unlock this
/// vampire, search your crypt (shuffle afterward), uncontrolled region,
/// and/or ash heap for their base version, and merge them with it." The
/// merge as the rulebook's ("Advanced"), not entering play (advanced
/// rules 5.1.2); none found, the action is still successful.
pub static LEGACY: CardDef = CardDef {
    name: "Legacy",
    modes: &[action_at(
        &[Requirement::ActorUnmergedAdvanced],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::MergeWithBase,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a baron. Ⓓ Take control of a younger
/// vampire with capacity of X who entered play since your last minion
/// phase. That vampire becomes Anarch." (X blood.) Requiring a baron, it
/// requires an Anarch (LSJ 20080603, LSJ 20050128); one of the player's own
/// to make it Anarch (LSJ 20080803-2); not a vampire that merged — merging
/// is not entering play (PIB 20150728). X is the target's capacity.
pub static CHAMELEON: CardDef = CardDef {
    name: "Chameleon",
    modes: &[ModeDef {
        terms: Some(Terms::TargetCapacity),
        ..action_at(
            &[BARON],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Younger,
                    Requirement::TargetEnteredSinceYourLastMinionPhase,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetVampire,
                Effect::TargetBecomesSect(Sect::Anarch),
            ],
        )
    }],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +2 bleed. [PRE] As above, and gain 1 pool if the
/// bleed is successful (for 1 or more)." (1 blood.)
pub static LEGAL_MANIPULATIONS: CardDef = CardDef {
    name: "Legal Manipulations",
    modes: &[
        bleed_action!(2),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::IfBleedSuccessful(&[Effect::GainPool(1)]),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Reveal the top card of your crypt. If it is a
/// Follower of Set, draw it and add 2 blood to it if it is younger.
/// Otherwise, shuffle it back into your crypt." (1 blood; Ministry.) Not
/// with an empty crypt (RTR 20000501, LSJ 20070411-2); drawn to the
/// uncontrolled region, younger than the acting vampire.
pub static MESU_BEDSHET: CardDef = CardDef {
    name: "Mesu Bedshet",
    modes: &[action_at(
        &[Requirement::CryptNotEmpty],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::RevealCryptTop {
                clan: "Ministry",
                blood: 2,
                if_younger: true,
                shuffle: true,
            },
        ],
    )],
    ..CARD
};

/// "[viz] [1 CONVICTION] +1 stealth action. Look at the hands of your
/// predator and prey and at the top three cards of your library. This
/// acting imbued unlocks at the end of the action." The conviction named as
/// the action is announced, burned as it resolves (rules-qa 102.1); its
/// effects, the unlock included, on success (Big Game's).
pub static AUGUR: CardDef = CardDef {
    name: "Augur",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PeekNeighborHands,
            Effect::ActorLooksAtLibraryTop(3),
            Effect::UnlockAtEndIfReady,
        ],
    )],
    ..CARD
};

/// "[ven] +2 stealth action. Ⓓ If this action is successful, choose a
/// monster controlled by your prey at random. This imbued enters combat
/// with the chosen monster." Directed at the prey; any monster it
/// controls, torpid too (D28), chosen as the action succeeds.
pub static MUSE_OF_FLAME: CardDef = CardDef {
    name: "Muse of Flame",
    modes: &[action_at(
        &[],
        target(TargetKind::Seat, &[Requirement::TargetPrey]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::EnterCombatWithRandomPreyMonster,
        ],
    )],
    ..CARD
};

/// "Do not replace until after this action. Ⓓ Enter combat with a ready
/// minion controlled by another Methuselah. If that minion is a Red List
/// minion, this minion gets an optional maneuver or press in that combat
/// and unlocks at the end of the action if he or she is still ready." "That
/// minion" the target, "this minion" the acting one (ANK 20180518);
/// replaced as the action ends, after its combats and after-resolution
/// effects (LSJ 20001120, LSJ 20101021). Split by the target
/// (`lines`): Red List is printed.
pub static BIG_GAME: CardDef = CardDef {
    name: "Big Game",
    lines: &[0, 0],
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetNotRedList,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetRedList,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::ManeuverOrPress),
                Effect::UnlockAtEndIfReady,
            ],
        ),
    ],
    ..CARD
};

/// "Do not replace until after the action. Ⓓ Burn a location." Replaced
/// after all combats and after-resolution effects (LSJ 20001120, LSJ
/// 20101021); directed at the location's controller (LSJ 20090324).
pub static ARSON: CardDef = CardDef {
    name: "Arson",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[Requirement::TargetCard(CardFilter::Location)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "[qui] Ⓓ Burn an equipment or location on a minion controlled by your
/// predator or prey. [QUI] Ⓓ Bleed with +2 bleed." (1 blood.) Directed at
/// the card's controller (LSJ 20090324); a location on a minion is a
/// locquipment in play (LSJ 20080114).
pub static LOSS: CardDef = CardDef {
    name: "Loss",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::AnyOf(&[
                        &[Requirement::TargetCard(CardFilter::Type(
                            CardType::Equipment,
                        ))],
                        &[Requirement::TargetCard(CardFilter::Location)],
                    ]),
                    Requirement::TargetOnPredatorOrPreyMinion,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(2, false)],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [dem] This vampire gets superior Dementation [DEM]
/// until the end of the turn and unlocks. [DEM] Put this card on this
/// vampire. This vampire gets +1 bleed. Older vampires can burn this card
/// as a Ⓓ action. A vampire can have no more than two Dive into Madness."
/// [dem] also by a vampire with [DEM] (PIB 20130311).
pub static DIVE_INTO_MADNESS: CardDef = CardDef {
    name: "Dive into Madness",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorLasting(Lasting::Superior("dem"), Expiry::EndOfTurn),
                Effect::UnlockActor,
            ],
        ),
        action_at(
            &[Requirement::ActorHoldsFewer(
                Holding::Named("Dive into Madness"),
                2,
            )],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
    ],
    abilities: &[burn_this_by(&[
        Requirement::ActorVampire,
        Requirement::ActorOlderThanHost,
    ])],
    ..CARD
};

/// A Gear Up mode: "+1 stealth action. Requires an Anarch. … This Anarch
/// unlocks" (1 blood).
const fn gear_up(requires: &'static [Requirement], effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        requires,
        ..action_at(&[], None, effects)
    }
}

/// "+1 stealth action. Requires an Anarch. [nec] This Anarch unlocks. Move
/// a card from your ash heap to your hand. [pre] This Anarch unlocks and
/// gets +1 stealth until the end of the turn. [vic] This Anarch unlocks
/// and gets +1 strength until your unlock phase." (1 blood.) [nec] The card
/// named as the action is declared (LSJ 20010627).
pub static GEAR_UP: CardDef = CardDef {
    name: "Gear Up",
    modes: &[
        gear_up(
            &[ANARCH, Requirement::OwnAshNotEmpty],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::AshCardOfToHand(CardFilter::Any),
            ],
        ),
        gear_up(
            &[ANARCH],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::ActorLasting(Lasting::Stealth(1), Expiry::EndOfTurn),
            ],
        ),
        gear_up(
            &[ANARCH],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::ActorLasting(Lasting::Strength(1), Expiry::UnlockPhase),
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Enter combat with a vampire who has 3 or fewer blood or with a locked
/// minion. This acting minion gets 1 optional press, only usable to
/// continue combat, during that combat." A target now above 3 blood and
/// unlocked, unblocked: the action fizzles (LSJ 20070411, LSJ 20090514).
pub static HARASS: CardDef = CardDef {
    name: "Harass",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::AnyOf(&[
                    &[Requirement::TargetVampire, Requirement::BloodAtMost(3)],
                    &[Requirement::TargetLocked],
                ]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::ContinuePress),
        ],
    )],
    ..CARD
};

/// A Divine Sign mode: "+1 stealth action. Ⓓ Choose any minion, put this
/// card on this acting minion, and unlock this acting minion. … A minion
/// can have only one Divine Sign."
const fn divine_sign(effects: &'static [Effect]) -> ModeDef {
    action_at(
        &[Requirement::ActorWithout(Holding::Named("Divine Sign"))],
        target(TargetKind::Minion, &[]),
        effects,
    )
}

/// "+1 stealth action. [nec] Ⓓ Choose any minion, put this card on this
/// acting minion, and unlock this acting minion. This minion gets +2
/// intercept against the chosen minion. The chosen minion can burn this
/// card as a Ⓓ action. A minion can have only one Divine Sign. [NEC] As
/// above, and if this minion blocks the chosen minion, their controller
/// plays with an open hand during the resulting combat." The chosen
/// minion is the action's target, named as it is played (rules-digest D1).
pub static DIVINE_SIGN: CardDef = CardDef {
    name: "Divine Sign",
    modes: &[
        divine_sign(&[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ChooseTarget,
            Effect::UnlockActor,
            Effect::Layer(Modifier::HostInterceptVsChosen(2)),
        ]),
        divine_sign(&[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ChooseTarget,
            Effect::UnlockActor,
            Effect::Layer(Modifier::HostInterceptVsChosen(2)),
            Effect::Layer(Modifier::OpenHandOfChosenBlocked),
        ]),
    ],
    abilities: &[burn_this_by(&[Requirement::ActorIsChosen])],
    ..CARD
};

/// "[jud] +3 stealth action. Ⓓ Put this card on a non-Sabbat vampire with
/// capacity less than 8. The vampire with this card cannot hunt. If he or
/// she must hunt, he or she locks and goes to torpor instead. Burn this card
/// during this vampire's discard phase." Pulled Fangs' torpor, locked
/// first; the card its vampire's controller's, burned in their discard
/// phase.
pub static ANTITHESIS: CardDef = CardDef {
    name: "Antithesis",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSectNot(Sect::Sabbat),
                Requirement::TargetCapacityAtMost(7),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(3),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostHuntsToTorpor { lock: true }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. Contract. Requires an Assamite with capacity 5 or
/// more. Ⓓ Enter combat with a minion and put this card on the target
/// minion. This Assamite is chosen for this contract. This Assamite can
/// enter combat with the attached minion as a +1 stealth Ⓓ action." (1
/// pool; Banu Haqim.) Playing it and the action it grants are different
/// actions (ANK 20220910); the granted one counts as requiring an Assamite
/// of capacity 5 or more (LSJ 20080604).
pub static CLANDESTINE_CONTRACT: CardDef = CardDef {
    name: "Clandestine Contract",
    modes: &[action_at(
        &[Requirement::ActorCapacityAtLeast(5)],
        target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetTakesContracts,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::PutOnTarget,
            Effect::ChooseActor,
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetIsHost,
                Requirement::NotControlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsChosen],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Ⓓ Bleed with +1 bleed."
pub static COMPUTER_HACKING: CardDef = CardDef {
    name: "Computer Hacking",
    modes: &[bleed_action!(1)],
    ..CARD
};

/// "+1 stealth action. [obt] Put this card on this vampire. This vampire
/// gets 1 optional additional strike (limited) each round. A vampire can
/// have only one Black Metamorphosis. [OBT] As above, and this vampire gets
/// 1 optional press each combat."
pub static BLACK_METAMORPHOSIS: CardDef = CardDef {
    name: "Black Metamorphosis",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorWithout(Holding::Named(
                "Black Metamorphosis",
            ))],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorWithout(Holding::Named(
                "Black Metamorphosis",
            ))],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HostCombatPress(1)),
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..mode_of(
            &[Window::CombatAdditionalStrike],
            Actor::Host,
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        )
    }],
    ..CARD
};

/// Form of Corruption's master-phase burn: a vampire of the prey's, in
/// torpor too, with no more blood than the counters.
const fn corruption_steal(version: &'static [Requirement], effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ControlledByPrey,
                Requirement::NotControlled,
                Requirement::TargetBloodAtMostCounters,
            ],
        ),
        ..mode_of(&[Window::MasterPhase], Actor::Controller, version, effects)
    }
}

/// "[ser] Put this card in play. If your prey gets the Edge anew, you can
/// add 1 counter to this card. If the number of counters on this card
/// equals or exceeds the amount of blood on a vampire controlled by your
/// prey during your master phase, you can burn this card to steal that
/// vampire. A Methuselah can have only one Form of Corruption. [SER] As
/// above, and your prey burns 1 pool after you burn this card." "Anew":
/// not holding it before; the burn no master phase action, the vampire
/// stolen for good.
pub static FORM_OF_CORRUPTION: CardDef = CardDef {
    name: "Form of Corruption",
    modes: &[
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[Effect::DeclareAction(ActionKind::Card), Effect::PutInPlay],
        ),
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[Effect::DeclareAction(ActionKind::Card), Effect::PutInPlay],
        ),
    ],
    abilities: &[
        corruption_steal(
            &[Requirement::BasicVersion],
            &[Effect::BurnSelf, Effect::StealTargetVampire],
        ),
        corruption_steal(
            &[Requirement::SuperiorVersion],
            &[
                Effect::BurnSelf,
                Effect::StealTargetVampire,
                Effect::PreyBurnsPool(1),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::GainsEdgeAnew,
        scope: RiderScope::Prey,
        requires: &[],
        effects: &[Effect::MayAddCounter],
    }],
    ..CARD
};

/// "Ⓓ Burn the Edge to burn 3 blood from a vampire controlled by another
/// Methuselah, or to burn 3 pool from your prey." Two ways to play it.
pub static INSIDE_DIRT: CardDef = CardDef {
    name: "Inside Dirt",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[Requirement::HasEdge],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::NotControlled],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnEdge,
                Effect::TargetBurnsBlood(3),
            ],
        ),
        action_at(
            &[Requirement::HasEdge],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnEdge,
                Effect::PreyBurnsPool(3),
            ],
        ),
    ],
    ..CARD
};

/// "+2 stealth action. Put this card on this vampire and unlock them. You
/// can burn this card to give this vampire +2 intercept during an action
/// directed at you (or a card you control). A vampire can have only one
/// Marked Territory." Abbot's shape (LSJ 20061222).
pub static MARKED_TERRITORY: CardDef = CardDef {
    name: "Marked Territory",
    modes: &[action_at(
        &[Requirement::ActorWithout(Holding::Named(
            "Marked Territory",
        ))],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::PutOnActor,
            Effect::UnlockActor,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
        &[Effect::BurnSelf, Effect::AddIntercept(2)],
    )],
    ..CARD
};

/// "+1 stealth action. Unique. [pot][pre] Put this card in play and unlock
/// this vampire. Minions you control get +1 strength. Burn this card during
/// your unlock phase. [POT][PRE] As above, and you can burn this card to
/// cancel an action card requiring Dementation [dem], Dominate [dom] or
/// Presence [pre] that would target you (or a card you control) as it is
/// played." The cancel at once, nothing but wakes first (LSJ 20061207); the
/// card still played (ANK 20190104), any action card (ANK 20200813-2), not
/// one played otherwise than from hand (RTR 20001020); the action not taken
/// and free to be tried again (RBK cancel-a-card).
pub static ESPRIT_DE_CORPS: CardDef = CardDef {
    name: "Esprit de Corps",
    modes: &[
        action_at(&[], None, ESPRIT_DE_CORPS_EFFECTS),
        action_at(&[], None, ESPRIT_DE_CORPS_EFFECTS),
    ],
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Controller,
        &[
            Requirement::SuperiorVersion,
            Requirement::PlayedCard(CardFilter::ActionCard),
            Requirement::AnyOf(&[
                &[Requirement::PlayedRequiresDiscipline("dem")],
                &[Requirement::PlayedRequiresDiscipline("dom")],
                &[Requirement::PlayedRequiresDiscipline("pre")],
            ]),
            Requirement::PlayedActionCardTargetsYou,
        ],
        &[Effect::BurnSelf, Effect::CancelPlayed { refund: true }],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const ESPRIT_DE_CORPS_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutInPlay,
    Effect::UnlockActor,
    Effect::Layer(Modifier::OwnMinionsStat {
        stat: Stat::Strength,
        n: 1,
        vampires: false,
        during: &[],
    }),
];

/// "+1 stealth action. Put this card in play. During your unlock phase, you
/// may move 1 pool from your prey's pool to this card or move the pool on
/// this card to your pool. Your prey can burn the Edge to move the counters
/// on this card to his or her pool and burn this card." (Osebo.) One of the
/// two each unlock phase (rules-qa 6.6); the prey may burn it with no
/// counter on it (ANK 20221011-3).
pub static OPERATION_419: CardDef = CardDef {
    name: "419 Operation",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::PreyPoolToCounter(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[Effect::CountersToPool],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::ControllersPrey,
            &[Requirement::HasEdge],
            &[Effect::BurnEdge, Effect::CountersToPool, Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [for] This vampire gains 2 blood. [spi] As [for]
/// above, and unlock this vampire during the next discard phase. [SPI] This
/// vampire gains 2 blood and unlocks." Feral Hound's discard-phase unlock.
pub static ENGLING_FURY: CardDef = CardDef {
    name: "Engling Fury",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToActing(2),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToActing(2),
                Effect::UnlockActorAtDiscard,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToActing(2),
                Effect::UnlockActor,
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Ⓓ Bleed. If the bleed is successful, draw two cards (discard
/// afterward). [CEL] Ⓓ Bleed. If the bleed is successful, this vampire
/// unlocks." As much as the library holds (LSJ 20060620); another bleed
/// than Elen Kamjian's forced one (ANK 20211009-2).
pub static FLURRY_OF_ACTION: CardDef = CardDef {
    name: "Flurry of Action",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[Effect::DrawThenDiscardDown(2)]),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::IfBleedSuccessful(&[Effect::UnlockActor]),
            ],
        ),
    ],
    ..CARD
};

/// "[pro] +1 stealth action. The acting vampire unlocks. Until his or her
/// next unlock phase, damage from this vampire's hand strikes is
/// aggravated. [PRO] As above, and this vampire gets +1 strength until his
/// or her next unlock phase." (1 blood.) Gear Up's lasting bonus.
pub static MANTLE_OF_THE_BESTIAL_MAJESTY: CardDef = CardDef {
    name: "Mantle of the Bestial Majesty",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::ActorLasting(Lasting::AggravatedHands, Expiry::UnlockPhase),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::ActorLasting(Lasting::AggravatedHands, Expiry::UnlockPhase),
                Effect::ActorLasting(Lasting::Strength(1), Expiry::UnlockPhase),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put this card on a younger vampire. The attached
/// vampire is considered the same clan and sect as this acting vampire. The
/// attached vampire does not unlock as normal. During their unlock phase,
/// they can burn 1 blood to unlock. The attached vampire can move this card
/// to another vampire as a Ⓓ action. Cannot be put on a Malkavian or
/// Malkavian antitribu." Either clan plays it (ANK 20190203); the clan and
/// sect set as played, kept as it moves (LSJ 20070707), over the underlying
/// ones and a sect change (LSJ 20100811, ANK 20190619), gone with the card
/// (RTR 20201130); a title off its sect lost meanwhile (RTR 20201130, LSJ
/// 20060904); any unlock costing blood still an unlock (ANK 20221210-2).
pub static DERANGE: CardDef = CardDef {
    name: "Derange",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::TargetClanNotIn(&["Malkavian", "Malkavian antitribu"]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::DerangeTarget,
            Effect::Layer(Modifier::HostDoesNotUnlock),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostLocked, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnBloodToUnlock],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::OtherThanActor,
                    Requirement::TargetClanNotIn(&["Malkavian", "Malkavian antitribu"]),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorIsHost],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::MoveSourceToTarget,
                ],
            )
        },
    ],
    ..CARD
};

/// Descent into Darkness's out-of-play vampire, in its controller's
/// influence phase: 2 blood, and the return for this card, each its own use
/// of the phase ("can gain 2 blood and you can choose to burn this card").
const DESCENT_BLOOD: ModeDef = ModeDef {
    limit: Some(Limit::PerPhaseEach),
    ..mode_of(
        &[Window::InfluencePhaseOwn],
        Actor::Controller,
        &[Requirement::HostOutOfPlay],
        &[Effect::OutOfPlayHostGainsBlood(2)],
    )
};

/// "+1 stealth action. [obt] Put this card on this vampire, then put this
/// vampire and any other cards and counters on them out of play (breaking
/// any temporary control effects; this card remains in play). During your
/// influence phase, this vampire can gain 2 blood and you can choose to
/// burn this card to return the vampire to play (in the same region as they
/// were before), locked. [OBT] As above, but the vampire is unlocked as
/// they return to play." The vampire and the card to its permanent
/// controller (LSJ 20040526); damage after resolution not applied (LSJ
/// 20040616); an ally never comes back (LSJ 20060124); its cards back
/// unlocked (LSJ 20060908), its effects remembered, titles too (RTR
/// 20000501), and those targeting it resumed (TOM 19960211, LSJ
/// 20010809-2).
pub static DESCENT_INTO_DARKNESS: CardDef = CardDef {
    name: "Descent into Darkness",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::DescendActor,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::DescendActor,
            ],
        ),
    ],
    abilities: &[
        DESCENT_BLOOD,
        ModeDef {
            limit: Some(Limit::PerPhaseEach),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[Requirement::HostOutOfPlay, Requirement::CardMode(0)],
                &[Effect::ReturnHost { unlocked: false }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerPhaseEach),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[Requirement::HostOutOfPlay, Requirement::CardMode(1)],
                &[Effect::ReturnHost { unlocked: true }],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [pro] Unlock this vampire. During this minion phase,
/// you may unlock this vampire again. [PRO] This acting vampire's capacity
/// is reduced by 1 until the end of the game. Put this card in play, locked.
/// It becomes a non-unique vampire with the same clan, sect, capacity and
/// Disciplines as the acting vampire. You may move up to 2 blood from the
/// acting vampire to this vampire. If either minion leaves the ready
/// region, the other is burned." (2 blood.) [pro]: on the vampire for the
/// minion phase, its unlock once, burned as the phase ends. [PRO]: the
/// capacity first, never below 1, for good (LSJ 20050116, RTR 19990712,
/// LSJ 20051103); the Disciplines as it resolves, added ones too (ANK
/// 20170226), no title or trait (LSJ 20050116); the set burned with any
/// one leaving, not again (LSJ 20050117).
pub static DUAL_FORM: CardDef = CardDef {
    name: "Dual Form",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::DualFormCopy,
                Effect::ActingBloodToNewUpTo(2),
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                Requirement::CardMode(0),
                Requirement::OwnMinionPhase,
                Requirement::HostLocked,
            ],
            &[Effect::UnlockHost],
        )
    }],
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(0)],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

// "+1 stealth action. Requires an Anarch with capacity 5 or more. Title.
// Put this card on this Anarch to represent the unique Anarch title of
// Baron of Perth. Vampires can call a referendum to burn this card as a +1
// stealth political action; during that referendum, non-Anarch titles are
// worth -1 vote." The Priscus sub-referendum unaffected (ANK 20180307-1);
// contested, face down (LSJ 20070808-2).
fee_stake!(FEE_STAKE_PERTH, "Fee Stake: Perth", "Perth");

/// "+1 stealth action. Move the top card from your crypt to your
/// uncontrolled region." Not with an empty crypt (RTR 20000501, LSJ
/// 20070411-2), read at resolution too.
pub static KINDRED_INTELLIGENCE: CardDef = CardDef {
    name: "Kindred Intelligence",
    modes: &[action_at(
        &[Requirement::CryptNotEmpty],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::CryptTopToUncontrolled,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [FLIGHT] Ⓓ Enter combat with a minion. This acting
/// minion gets 1 optional maneuver during the first round of that combat.
/// If this action is blocked, the blocking minion gets 1 optional press
/// during the first round of the resulting combat." Another Methuselah's
/// ready minion (rules-qa 17.3).
pub static DIVE_BOMB: CardDef = CardDef {
    name: "Dive Bomb",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[Requirement::NotControlled, Requirement::ActorReady],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::ManeuverFirstRound),
            Effect::IfBlocks(BlockRider::OpponentPressFirstRound),
        ],
    )],
    ..CARD
};

/// "Requires a ready vampire with capacity above 7. +1 stealth action. Put
/// this card on this acting vampire. This non-Sterile vampire can put a
/// Master Discipline card from your hand or ash heap in play to represent a
/// fledgling with 1 level of that Discipline and discard the rest of your
/// hand as a +2 stealth action. The fledgling is a 1-capacity, non-unique
/// vampire of the same clan and sect as this vampire. The fledgling cannot
/// act or block or play cards if this vampire is not ready." The master card
/// named with the announcement (from hand or ash heap alike: the rest of
/// the hand goes), an action to put a vampire in play (sterile barred);
/// the hand replaced after (rules-qa 8.3); the fledgling a vampire card
/// thereafter (advanced rules §5.1.3).
pub static LEGION: CardDef = CardDef {
    name: "Legion",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorCapacityAtLeast(8),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorIsHost, Requirement::ActorNotSterile],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(2),
            Effect::FledglingFromNamedMaster,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready non-sterile archbishop, priscus,
/// cardinal or regent. Put this card in play. It becomes a 1-capacity
/// (non-unique) Sabbat vampire of the same clan as the acting vampire, and
/// cannot perform actions this turn. You can search your library (shuffle
/// afterward), hand, and/or ash heap for a master Discipline card and put
/// it on this new vampire. Move up to 1 blood from the acting vampire to
/// this new vampire." (1 blood.) Third Tradition: Progeny's: the blood
/// decided as it resolves (PIB 20150418); no vampire in the ash heap (LSJ
/// 20020115); moved to the uncontrolled region, it stays a vampire (RTR
/// 19990712); going to the crypt, it burns (LSJ 20041201-2).
pub static CREATION_RITES: CardDef = CardDef {
    name: "Creation Rites",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE, Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: Some(Sect::Sabbat),
                clan: BornClan::Sire,
                slave: false,
                master_search: Some(&[]),
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::NEWBORN,
            },
            Effect::ActingBloodToNewUpTo(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready archbishop, priscus, cardinal or
/// regent. Put this card on the acting vampire. During an action, this
/// Sabbat vampire can burn 1 blood to unlock and attempt to block. Burn
/// this card if this vampire goes to torpor." (1 blood.) Under Siege's
/// unlock and block: once each action (D7), one already attempting
/// included (ANK 20181122-2), not one that cannot attempt to block the
/// action (LSJ 20010714-2), the prey, predator and target restrictions
/// kept (ANK 20180623), the attempt standing if the unlock leaves the
/// action without a target (LSJ 20090514).
pub static ETERNAL_VIGILANCE: CardDef = CardDef {
    name: "Eternal Vigilance",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::HostBloodAtLeast(1),
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::UnlockHost,
                Effect::AttemptBlock,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[inn] +1 stealth action. Move an incapacitated imbued to his or her
/// controller's ready region. That imbued gains a life (not to exceed his
/// or her starting amount)." Any Methuselah's imbued; the life the one an
/// imbued gains leaving the region, no more (LSJ 20091118).
pub static BOND: CardDef = CardDef {
    name: "Bond",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[Requirement::TargetImbued, Requirement::TargetIncapacitated],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TargetLeavesIncapacitated,
        ],
    )],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +1 bleed. [myt] +1 stealth action. Ⓓ Burn an
/// equipment. Not usable on melee weapons. [MYT] +1 stealth action. Ⓓ Bleed
/// with +1 bleed." Directed at the equipment's controller (LSJ 20090324); a
/// location in play is no equipment (Conceal's).
pub static GREMLINS: CardDef = CardDef {
    name: "Gremlins",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetCardNot(CardFilter::MeleeWeapon),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
            ],
        ),
    ],
    ..CARD
};

// "+1 stealth action. Requires an Anarch with capacity 5 or more. Title.
// Put this card on this Anarch to represent the unique Anarch title of
// Baron of <Corte | Los Angeles>. Vampires can call a referendum to burn
// this card as a +1 stealth political action; during that referendum,
// non-Anarch titles are worth -1 vote." As Perth's.
fee_stake!(FEE_STAKE_CORTE, "Fee Stake: Corte", "Corte");

fee_stake!(
    FEE_STAKE_LOS_ANGELES,
    "Fee Stake: Los Angeles",
    "Los Angeles"
);

/// "+1 stealth action. Requires a Sabbat vampire. Put this card on this
/// vampire. Once each turn, when this vampire successfully hunts, they gain
/// 1 additional blood. A vampire can have only one Harvest Rites." (1
/// blood.) Every hunt, a card's too, the blood from the hunt's target (RTR
/// 20030519, RTR 20180511); a hunt at capacity is successful, its blood
/// draining off, and spends it (owner, rules-qa 89.1).
pub static HARVEST_RITES: CardDef = CardDef {
    name: "Harvest Rites",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorWithout(Holding::Named("Harvest Rites")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::Layer(Modifier::BearerHuntOncePerTurn(1)),
        ],
    )],
    ..CARD
};

/// "[pot] Ⓓ Burn a location. [myt] +1 stealth action. Search your library
/// for a location or equipment that is a location while in play. Show it
/// to the other players and put it in your hand. Shuffle and discard
/// afterward. [MYT] As [myt] above, and if the location or equipment is a
/// haven, you may put it on this vampire instead (requirements and cost, if
/// any, must be met and paid as normal)." [pot] directed at the location's
/// controller, undirected at one's own (LSJ 20090324). Discarded down to the
/// hand size afterward; the haven put on, not played in the normal fashion
/// (Secure Haven, Zaire River Ferry), one a vampire.
pub static GOBLINISM: CardDef = CardDef {
    name: "Goblinism",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchLibraryToHand {
                    filter: CardFilter::Location,
                    shown: true,
                },
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchLibraryToHandOrHavenOnActor(CardFilter::Location),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires an Anarch. Unlock this vampire, choose a
/// Discipline they have at superior, and put this card on another ready
/// non-titled vampire you control. The attached vampire is considered
/// Anarch and gets +1 level of the chosen Discipline. If the attached
/// vampire changes sect, burn this card. A vampire can have only one Field
/// Training." (1 blood.) The Discipline the acting vampire's, chosen as it
/// is played (ANK 20180731-2; Sanguine Instruction's terms); the vampire
/// chosen then too. An actual sect change, burning the card once its sect
/// changes again or an override lands (LSJ 20100811); the level adds no
/// capacity.
pub static FIELD_TRAINING: CardDef = CardDef {
    name: "Field Training",
    modes: &[ModeDef {
        terms: Some(Terms::ActorSuperiorDiscipline),
        ..action_at(
            &[ANARCH, Requirement::ActorHasSuperior],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::OtherThanActor,
                    Requirement::TargetUntitled,
                    Requirement::TargetWithout(Holding::Named("Field Training")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockActor,
                Effect::PutOnTarget,
                Effect::TargetBecomesSect(Sect::Anarch),
                Effect::Layer(Modifier::BearerChosenDisciplineLevel),
                Effect::Layer(Modifier::SectBound(Sect::Anarch)),
            ],
        )
    }],
    ..CARD
};

/// "Requires an Anarch. More than one Discipline can be used to play this
/// card. Ⓓ Bleed. [cel] Unlock this Anarch if the bleed is successful. [chi]
/// This is a +1 stealth action. [pre] The bleed is with +1 bleed." Modes:
/// [cel], [chi], [pre], then each larger set (The Platinum Protocol's); the
/// unlock on a bleed for 1 or more, a redirected one included.
pub static ILLEGALISM: CardDef = CardDef {
    name: "Illegalism",
    modes: &[
        anarch_bleed(
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), ILLEGALISM_UNLOCK],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
            ],
        ),
        anarch_bleed(
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                ILLEGALISM_UNLOCK,
                Effect::AddStealth(1),
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                ILLEGALISM_UNLOCK,
                PLUS_ONE_BLEED,
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                ILLEGALISM_UNLOCK,
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
            ],
        ),
    ],
    ..CARD
};

const ILLEGALISM_UNLOCK: Effect = Effect::IfBleedSuccessful(&[Effect::UnlockActor]);

/// "+1 stealth action. Put this card on this Gangrel with any number of
/// cards requiring Protean [pro] from your hand face down and out of play
/// (you can look at the cards at any time). This Gangrel can play these
/// cards as if from your hand. Burn this card if it has no cards on it. A
/// vampire can have only one Gift of Proteus." The number announced with
/// the action, that many put on as it resolves, all there are if fewer
/// (PIB 20150428); played from it, not replaced (LSJ 20081126), cancelable
/// as played (LSJ 20060106); not discarded or burned for another effect
/// (LSJ 20050118): not in hand.
pub static GIFT_OF_PROTEUS: CardDef = CardDef {
    name: "Gift of Proteus",
    modes: &[ModeDef {
        terms: Some(Terms::HandCards(CardFilter::Discipline("pro"))),
        ..action_at(
            &[Requirement::ActorWithout(Holding::Named("Gift of Proteus"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::StoreFromHandX(CardFilter::Discipline("pro")),
                Effect::BearerStore(Bearer::Clan("Gangrel")),
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready Black Hand vampire. Put this card
/// on a younger non-Black Hand Sabbat vampire who has performed a
/// successful action this turn, and unlock that vampire. The Sabbat vampire
/// with this card is Black Hand." Any Methuselah's vampire; not Black Hand
/// if not Sabbat (LSJ 20070322), read live.
pub static MUSTAJIB: CardDef = CardDef {
    name: "Mustajib",
    modes: &[action_at(
        &[Requirement::ActorBlackHand],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::ActorNotBlackHand,
                Requirement::TargetActedSuccessfully,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::UnlockTarget,
            Effect::Layer(Modifier::HostBlackHandWhileSabbat),
        ],
    )],
    ..CARD
};

/// "+3 stealth equip action. Requires a vampire. Equip this vampire with a
/// non-location equipment card from your hand (requirements and cost apply
/// as normal)." Named as it is played (LSJ 20100130), of the type of the
/// action it is (TOM 19960130); the equipment's requirements are not the
/// action's (ANK 20180817).
pub static ANONYMOUS_FREIGHT: CardDef = CardDef {
    name: "Anonymous Freight",
    modes: &[ModeDef {
        terms: Some(Terms::EquipFromHand {
            filter: CardFilter::EquipmentWithout(&[]),
            blood_share: false,
        }),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::EquipNamed,
            ],
        )
    }],
    ..CARD
};

/// "+2 stealth action. [tha] Equip with an equipment card from your hand and
/// reduce its cost by 1 pool or 1 blood (requirements apply as normal).
/// [vis] Search your library (shuffle afterward) and/or hand for a gargoyle
/// creature retainer and employ it (requirements and cost apply as normal).
/// [VIS] As [vis] above, but reduce its cost by 1 blood or pool." The
/// gargoyle creature retainers: Razor Bat, Stone Dog; employed as the
/// action resolves, an employ action ("an action of the appropriate type
/// for the chosen card", TOM 19960130), as Muricia's Call.
pub static CHILDREN_OF_STONE: CardDef = CardDef {
    name: "Children of Stone",
    modes: &[
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::Type(CardType::Equipment),
                blood_share: false,
            }),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(2),
                    Effect::NamedCardOff { pool: 1, blood: 1 },
                    Effect::EquipNamed,
                ],
            )
        },
        CHILDREN_OF_STONE_SEARCH,
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::SearchEmploy {
                    filter: GARGOYLE_RETAINERS,
                    extra_life: 0,
                    off: 1,
                    hand: true,
                },
            ],
            ..CHILDREN_OF_STONE_SEARCH
        },
    ],
    ..CARD
};

const CHILDREN_OF_STONE_SEARCH: ModeDef = mode_of(
    &[Window::ActionDeclare],
    Actor::ActingCandidate,
    &[],
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(2),
        Effect::SearchEmploy {
            filter: GARGOYLE_RETAINERS,
            extra_life: 0,
            off: 0,
            hand: true,
        },
    ],
);

const GARGOYLE_RETAINERS: CardFilter = CardFilter::NamedAny(&["Razor Bat", "Stone Dog"]);

/// "Requires a vampire with capacity above 5 who can commit diablerie. Ⓓ
/// Diablerize a vampire in torpor, and this vampire may gain one level of a
/// Discipline the victim had. In the resulting blood hunt referendum, this
/// vampire gets an additional 2 votes." Out of torpor as it resolves, it
/// fizzles (LSJ 20070411).
pub static CLOAK_OF_BLOOD: CardDef = CardDef {
    name: "Cloak of Blood",
    modes: &[action_at(
        &[
            Requirement::ActorCapacityAtLeast(6),
            Requirement::ActorCanDiablerize,
        ],
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetInTorpor],
        ),
        &[
            Effect::DeclareAction(ActionKind::Diablerie),
            Effect::GainVictimDiscipline,
            Effect::BloodHuntVotesForDiablerist(2),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires an anarch. Ⓓ Put this card on the acting
/// anarch and choose a ready minion. If the anarch with this card is blocked,
/// this card is burned. Then the blocking minion enters combat with the
/// chosen minion instead of this anarch (or the action ends with no combat if
/// that combat cannot occur)." (2 blood.)
pub static THE_FRAMING: CardDef = CardDef {
    name: "Framing, The",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Anarch])],
        target(TargetKind::Minion, &[Requirement::ActorReady]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ChooseTarget,
        ],
    )],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::FramesBlocker],
    }],
    ..CARD
};

/// "+1 stealth action. Requires an anarch. Put this card in play. At the end
/// of a combat involving an anarch you control, if both combatants are still
/// ready, you may burn this card to have the two combatants begin another
/// combat." Not with a combat queued (RTR 20020501); after-combat effects are
/// lost, unlocks kept (LSJ 19980109).
pub static HAVEN_HUNTING: CardDef = CardDef {
    name: "Haven Hunting",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Anarch])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    riders: &[Rider {
        hook: Hook::OwnAnarchCombatEnded,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::MayBurnForNewCombat],
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready Seraph. Unique. Put this card on a
/// ready Black Hand vampire. This Black Hand vampire gets X additional votes,
/// where X is the number of ready Black Hand vampires you control. Any Seraph
/// may move this card to a ready Black Hand vampire as a +1 stealth Ⓓ action,
/// directed at the controller of this card." (1 pool.)
pub static BLACK_HAND_EMISSARY: CardDef = CardDef {
    name: "Black Hand Emissary",
    modes: &[action_at(
        &[Requirement::ActorSeraph],
        target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::ActorBlackHand],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostVotesPerOwnBlackHand),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::ActorBlackHand],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorSeraph],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::DirectedAtSourceController,
                Effect::MoveSourceToTarget,
            ],
        )
    }],
    ..CARD
};

const KINE_BLOOD: Effect = Effect::ActorGainsBlood(1);

const KINE_ALLY: Effect = Effect::IfBleedSuccessful(&[Effect::BurnPreyAllyUpToBleed]);

/// "Requires an Anarch. More than one Discipline can be used to play this
/// card. Ⓓ Bleed. [cel] This vampire gains 1 blood. [nec] The bleed is with
/// +1 bleed. [obf] If this action is successful, you can burn an ally
/// controlled by your prey whose cost is not greater than the bleed amount."
/// The ally chosen at resolution (LSJ 20080608). Modes: [cel], [nec], [obf],
/// then each larger set.
pub static KEYSTONE_KINE: CardDef = CardDef {
    name: "Keystone Kine",
    modes: &[
        anarch_bleed(
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), KINE_BLOOD],
        ),
        anarch_bleed(
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        anarch_bleed(None, &[Effect::DeclareAction(ActionKind::Bleed), KINE_ALLY]),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                KINE_BLOOD,
                PLUS_ONE_BLEED,
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                KINE_BLOOD,
                KINE_ALLY,
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                KINE_ALLY,
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                KINE_BLOOD,
                PLUS_ONE_BLEED,
                KINE_ALLY,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Frenzy. [pre] Put this card on a vampire you control.
/// This vampire has +1 strength and may enter combat with any minion as a Ⓓ
/// action. Burn this card at the end of this turn. [PRE] Ⓓ Put this card on
/// any vampire. This vampire must burn 2 blood to attempt any action except
/// hunts and actions to enter combat. Burn this card after resolving this
/// vampire's action." Unable to pay, no such action (ANK 20180327); canceled,
/// nothing burned (LSJ 20090208).
pub static ENRAGE: CardDef = CardDef {
    name: "Enrage",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetVampire],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                strength_on_bearer(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostActionToll(2)),
            ],
        ),
    ],
    abilities: &[ModeDef {
        target: COMBAT_TARGET,
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[Requirement::CardMode(0)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[Requirement::CardMode(0)],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. Put this card on this Lasombra. This Lasombra gets +1
/// strength and cards requiring Obtenebration [obt] cost them 1 fewer blood.
/// During your unlock phase, this Lasombra burns 1 blood or this card is
/// burned. Burn this card if any ranged aggravated damage is inflicted on
/// this vampire (even if prevented)." The controller's choice (ANK 20220503).
pub static DRINK_THE_BLOOD_OF_AHRIMAN: CardDef = CardDef {
    name: "Drink the Blood of Ahriman",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            strength_on_bearer(1),
            Effect::Layer(Modifier::HostDisciplineBloodOff {
                discipline: "obt",
                n: 1,
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::BurnedByRangedAggravated),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnsBloodOrBurnSelf {
            n: 1,
            to_card: false,
        }],
    }],
    ..CARD
};

/// "+2 stealth action. Requires an unmerged base vampire. Unlock this acting
/// vampire and search your crypt, uncontrolled region, or ash heap for his or
/// her advanced version to move to him or her. Shuffle your crypt afterward."
pub static EPIPHANY: CardDef = CardDef {
    name: "Epiphany",
    modes: &[action_at(
        &[Requirement::ActorUnmergedBase],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::UnlockActor,
            Effect::MergeWithAdvanced,
        ],
    )],
    ..CARD
};

/// "Requires a non-sterile Laibon with capacity 4 or more. +1 stealth
/// action. Put this card in play; it becomes a 1-capacity non-unique Laibon
/// of the same clan and cannot act this turn. If the acting Laibon is a
/// magaji, you may search your library, hand and ash heap for a master:
/// Discipline card to play on this vampire (pay cost as normal) and you may
/// move 1 blood from that magaji to this Laibon." One Discipline card in
/// all (LSJ 20090528-1); no vampire in the ash heap (LSJ 20020115), still
/// one in the uncontrolled region (RTR 19990712), burned instead of going
/// to the crypt (LSJ 20041201-2).
pub static BAMBA: CardDef = CardDef {
    name: "Bamba",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorNotSterile,
            Requirement::ActorCapacityAtLeast(4),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: Some(Sect::Laibon),
                clan: BornClan::Sire,
                slave: false,
                master_search: Some(&[Requirement::ActorTitleIn(&[TitleClass::Magaji])]),
                blood_from_sire: 1,
                must_hunt: false,
                idle: true,
                born: &crate::state::NEWBORN,
            },
        ],
    )],
    ..CARD
};

/// "[pot] Ⓓ Bleed at +1 bleed. When the action is announced, this vampire
/// may lock X Orun on him or her to get an additional +X bleed. [POT] +1
/// stealth action. Lock X Orun on this vampire to move X blood from the
/// bank to a younger Laibon in your uncontrolled region." A non-Laibon may
/// lock its Orun too (ANK 20221208).
pub static BRUTAL_INFLUENCE: CardDef = CardDef {
    name: "Brutal Influence",
    modes: &[
        ModeDef {
            terms: Some(Terms::XUnlockedHeld(Holding::Named("Orun"))),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Bleed),
                    bleed(1, false),
                    Effect::LockActorHeldX(Holding::Named("Orun")),
                    Effect::BleedModX { limited: false },
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[Requirement::Younger, Requirement::TargetSect(Sect::Laibon)],
            ),
            terms: Some(Terms::XUnlockedHeld(Holding::Named("Orun"))),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockHeldForUncontrolledBloodX(Holding::Named("Orun")),
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Put this card on this Ishtarri and put 1 counter on
/// this card. This Ishtarri gets +X bleed, where X is the number of
/// counters on this card. This Ishtarri can add a counter to this card as
/// a +1 stealth action that costs X blood." (Ishtarri.) The granted action
/// requires an Ishtarri (LSJ 20080604); X read as it is paid.
pub static DESPIRAL: CardDef = CardDef {
    name: "Despiral",
    modes: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::EnterWithCounters(1),
            Effect::Layer(Modifier::BearerPerCounter {
                stat: Stat::Bleed,
                who: Bearer::Clan("Ishtarri"),
            }),
        ],
    )],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorClan("Ishtarri")],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBloodPerCounter,
                Effect::AddCounter(1),
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [pre] Ⓓ Lock an ally or younger vampire and unlock
/// this acting vampire. [PRE] Ⓓ Lock X Orun on this vampire to send a
/// vampire or imbued with capacity or cost 2X or less to his or her owner's
/// uncontrolled region." A non-Laibon may lock its Orun too (ANK
/// 20221208); X from half the target's capacity, so the lock sends it.
pub static EXILE: CardDef = CardDef {
    name: "Exile",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::AllyOrYounger]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
                Effect::UnlockActor,
            ],
        ),
        ModeDef {
            terms: Some(Terms::XHeldForTarget(Holding::Named("Orun"))),
            ..action_at(
                &[],
                target(
                    TargetKind::Minion,
                    &[
                        Requirement::AnyOf(&[
                            &[Requirement::TargetVampire],
                            &[Requirement::TargetImbued],
                        ]),
                        Requirement::TargetCapacityAtMostTwiceHeld(Holding::Named("Orun")),
                    ],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockHeldToUncontrolledX(Holding::Named("Orun")),
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable by a locked vampire. [for] Ⓓ Bleed with +1 bleed. After
/// resolution, this vampire takes 2 unpreventable aggravated damage even if
/// the action is blocked. [FOR] As above, but with +2 bleed, and the acting
/// vampire takes only 1 unpreventable aggravated damage." (1 blood.) As
/// Daring the Dawn's damage: whenever the action reaches resolution (ANK
/// 20220331, ANK 20210124, LSJ 20020927, LSJ 20021115, ANK 20221011-2), not
/// if canceled before (ANK 20220401, ANK 20211015).
pub static FORCE_OF_WILL: CardDef = CardDef {
    name: "Force of Will",
    modes: &[
        action_at(
            &[Requirement::LockedActor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(1, false),
                Effect::DamageAfterResolution {
                    n: 2,
                    aggravated: true,
                },
            ],
        ),
        action_at(
            &[Requirement::LockedActor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::DamageAfterResolution {
                    n: 1,
                    aggravated: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready non-titled, non-Anarch vampire. Put
/// this card on the acting vampire; they become Anarch and unlock. If this
/// vampire changes sects, burn this card." Not the default action: no blood
/// paid (ANK 20181017); an actual sect change (LSJ 20100811).
pub static GO_ANARCH: CardDef = CardDef {
    name: "Go Anarch",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorUntitled,
            Requirement::ActorSectIn(&[
                Sect::Camarilla,
                Sect::Sabbat,
                Sect::Independent,
                Sect::Laibon,
            ]),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ActorBecomesSect(Sect::Anarch),
            Effect::Layer(Modifier::SectBound(Sect::Anarch)),
            Effect::UnlockActor,
        ],
    )],
    ..CARD
};

/// "+2 stealth action. Only usable by a locked vampire in torpor. [pro] The
/// acting vampire unlocks. If this action is blocked, there is no combat.
/// If the blocking minion is a vampire, he or she gets the opportunity to
/// diablerize this acting vampire. [PRO] As above, and this vampire also
/// gains 1 blood from the blood bank." It stays in torpor; out of torpor
/// before it resolves, it fizzles (ANK 20220218).
pub static MOVEMENT_OF_THE_SLOW_BODY: CardDef = CardDef {
    name: "Movement of the Slow Body",
    modes: &[
        action_at(
            &[
                Requirement::ActorInTorpor,
                Requirement::LockedActor,
                Requirement::ActorVampire,
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::UnlockActor,
            ],
        ),
        action_at(
            &[
                Requirement::ActorInTorpor,
                Requirement::LockedActor,
                Requirement::ActorVampire,
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::UnlockActor,
                Effect::ActorGainsBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. If this vampire has 4 or more blood, he or she gains
/// 4 blood." Read at resolution; with less, or by an ally, a legal no-op
/// (D16).
pub static ENTRENCHING: CardDef = CardDef {
    name: "Entrenching",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::ActorGainsBloodIfAtLeast { min: 4, n: 4 },
        ],
    )],
    ..CARD
};

/// "Requires a ready Sabbat vampire. Ⓓ Enter combat with an older vampire
/// controlled by another Methuselah. At the end of that combat, if only one
/// combatant is ready, that ready vampire gains blood equal to the opposing
/// vampire's capacity from the blood bank." After the combat, no combat
/// card after it (LSJ 20100324).
pub static GAMES_OF_INSTINCT: CardDef = CardDef {
    name: "Games of Instinct",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetOlder,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::LoneReadyGainsCapacity),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready anarch. Ⓓ Each other Methuselah
/// discards one card at random from his or her hand, and this anarch
/// unlocks at the end of the turn." Directed at each other Methuselah, as
/// Vaticination (rules-qa 17.2); each discard replaced.
pub static BORDER_SKIRMISH: CardDef = CardDef {
    name: "Border Skirmish",
    modes: &[action_at(
        &[ANARCH],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EachOtherDiscardsAtRandom(1),
            Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready Black Hand vampire. Unlock a
/// younger Black Hand vampire or Ⓓ burn any Gehenna card in play. Any "Do
/// not replace until" directive on that card is ended (and the controller
/// draws to replace it, if it hadn't been replaced yet)." Burning another
/// Methuselah's card is directed at them; one's own is undirected, as
/// Rewilding (LSJ 20090324).
pub static BLACK_HAND_RITUAL: CardDef = CardDef {
    name: "Black Hand Ritual",
    modes: &[
        action_at(
            &[Requirement::ActorBlackHand],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetBlackHand,
                    Requirement::Younger,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[Requirement::ActorBlackHand],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::HasLabel(
                    crate::library::Label::Gehenna,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EndTargetCardHold,
                Effect::BurnTargetCard,
            ],
        ),
    ],
    lines: &[0, 0],
    ..CARD
};

/// "+1 stealth action. Requires a ready Seraph. Unique. Put this card on the
/// acting Seraph. During each political action, this Seraph gets X
/// additional votes, where X is the number of Gehenna cards in play. If
/// there are no Gehenna cards in play, burn this card." X read live; the
/// burn as the last Gehenna card leaves play (or at once with none).
pub static EMERGENCY_POWERS: CardDef = CardDef {
    name: "Emergency Powers",
    modes: &[action_at(
        &[Requirement::ActorSeraph],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::Layer(Modifier::HostVotesPerGehennaInPolitics),
            Effect::Layer(Modifier::GehennaBound),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Put this card on this acting vampire. Each
/// round of combat, this vampire gets +X strength, where X is the amount of
/// damage successfully inflicted on this vampire in the previous round of
/// this combat. [AUS] As above, and once per combat, this vampire may press
/// to continue combat if any damage has been successfully inflicted on him
/// or her in the current round." The damage landed, after prevention.
pub static ECSTATIC_AGONY: CardDef = CardDef {
    name: "Ecstatic Agony",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HostStrengthPerLastRoundDamage),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HostStrengthPerLastRoundDamage),
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatPress],
            Actor::Host,
            &[
                Requirement::SuperiorVersion,
                Requirement::NoContinuePress,
                Requirement::ActorDamagedThisRound,
            ],
            &[Effect::Press],
        )
    }],
    ..CARD
};

/// "Ⓓ Give this card to another Methuselah and move an action card from
/// that Methuselah's ash heap to this card. The chosen action costs that
/// Methuselah's vampires an additional blood. Any vampire can move up to 4
/// blood to this card as a +1 stealth action. Burn this card when it has 4
/// blood counters. A Methuselah can have only 1 Cold Amber's Hold." Leaving
/// play, the card on it burns (LSJ 20021128); the action card named as the
/// action is announced, none there not played, gone by resolution a
/// fizzle (D1, D14, rules-qa 60.17); allies not taxed (D16);
/// the move any Methuselah's vampire's action, the amount chosen as it
/// resolves.
pub static COLD_AMBERS_HOLD: CardDef = CardDef {
    name: "Cold Amber's Hold",
    modes: &[ModeDef {
        requires: &[Requirement::HoldRecipient(Recipient::Target)],
        terms: Some(Terms::HoldCardOfTarget),
        ..action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::GiveHold {
                    to: Recipient::Target,
                    of: CardType::Action,
                },
                Effect::Layer(Modifier::StoredCardsCostBlood(1)),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::AnyMethuselahsMinion,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::ActorBloodToSourceCardUpTo {
                least: 1,
                max: 4,
                burn_at: Some(4),
            },
        ],
    )],
    ..CARD
};

/// "Requires a ready titled non-Anarch vampire. +1 stealth action. Choose
/// up to two Anarch vampires with capacities of 5 or less. Each chosen
/// vampire is locked and does not unlock as normal on his or her next
/// unlock phase." Chosen as played (default readings), any Methuselah's,
/// the action directed at theirs; none redundant with infernal (LSJ
/// 20050114).
pub static LIBERTY_CLUB_INTRIGUE: CardDef = CardDef {
    name: "Liberty Club Intrigue",
    modes: &[ModeDef {
        terms: Some(Terms::OptionalSecondTarget {
            same_controller: false,
        }),
        ..action_at(
            &[
                Requirement::ActorTitleIn(&[TitleClass::Any]),
                Requirement::ActorSectIn(&[
                    Sect::Camarilla,
                    Sect::Independent,
                    Sect::Sabbat,
                    Sect::Laibon,
                ]),
            ],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetSect(Sect::Anarch),
                    Requirement::TargetCapacityAtMost(5),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTargetsSkipUnlock,
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play, locked, and choose a
/// younger Gangrel in your uncontrolled region. During the influence phase,
/// you may lock this card to move that Gangrel from your uncontrolled
/// region to your ready region, with any counters he or she has, unless
/// that Gangrel would contest a vampire in play. Any vampire can burn this
/// card as a Ⓓ action that costs 1 pool." Any Methuselah's influence phase
/// (ANK 20240118); from the uncontrolled region only, no rescue (LSJ
/// 20030520-1); scarce paid as it moves.
pub static GATHER: CardDef = CardDef {
    name: "Gather",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Uncontrolled,
            &[Requirement::TargetClan("Gangrel"), Requirement::Younger],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EntersLocked,
            Effect::ChooseUncontrolledTarget,
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::InfluencePhaseOwn, Window::OthersInfluencePhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::ChosenUncontrolledToReady],
        ),
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::PayPool(1),
                Effect::BurnSource,
            ],
            ..burn_this_by(&[Requirement::ActorVampire])
        },
    ],
    ..CARD
};

/// "+2 stealth action. Requires a ready vampire. This vampire equips or
/// employs an equipment or retainer from your hand. The cost of that card is
/// reduced by 1 pool or by up to 2 blood." Named by name as declared, from
/// the hand only (LSJ 20100130, LSJ 20050913); an equip or employ action
/// (TOM 19960130), the card's requirements not the action's (ANK 20180817);
/// its version by the vampire's Disciplines (LSJ 20080803).
pub static JACK_OF_BOTH_SIDES: CardDef = CardDef {
    name: "Jack of Both Sides",
    modes: &[
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::Any,
                blood_share: false,
            }),
            ..action_at(
                &[Requirement::ActorVampire],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(2),
                    Effect::NamedCardOff { pool: 1, blood: 2 },
                    Effect::EquipNamed,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::EmployFromHand(CardFilter::Any)),
            ..action_at(
                &[Requirement::ActorVampire],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(2),
                    Effect::NamedCardOff { pool: 1, blood: 2 },
                    Effect::EmployNamed,
                ],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

/// "+1 stealth action. [dom] Put X younger vampires from your uncontrolled
/// region in play with 1 blood from the blood bank each (and with any blood
/// they already have). You cannot choose any unique vampires already in
/// play. Those vampires must bleed. When one of them bleeds successfully,
/// or when all that can bleed have, move them all to the bottom of your
/// crypt. [DOM] As above, but move X+1 younger vampires." (X blood.) Two
/// copies of a unique vampire neither (LSJ 20040722); one burned stays in
/// the ash heap (LSJ 20040616); none able to bleed, all go back at once
/// (LSJ 20040518-2). The vampires named as played, X their number (D1),
/// each re-checked as it resolves.
pub static CHAIN_OF_COMMAND: CardDef = CardDef {
    name: "Chain of Command",
    modes: &[
        ModeDef {
            terms: Some(Terms::CommandPicks),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::CommandUncontrolled { more: 0, blood: 1 },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::CommandPicks),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::CommandUncontrolled { more: 1, blood: 1 },
                ],
            )
        },
    ],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +1 bleed. [obe] Ⓓ Bleed with +1 bleed. Vampires
/// with Dementation [dem], mortals, and mages get -1 intercept during this
/// action. [OBE] +1 stealth action. Ⓓ Take control of a Malkavian,
/// Malkavian antitribu, mortal, or mage until the end of the turn." The
/// [obe] strip on any Methuselah's such minions, read live at the attempt;
/// [OBE] another Methuselah's minion, any type line saying mortal (imbued
/// too) or mage; its holder ousted, it is removed (LSJ 20081105).
pub static THE_AILING_SPIRIT: CardDef = CardDef {
    name: "Ailing Spirit, The",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::DeclaredActionLayer(Modifier::InterceptModFor {
                    disciplines: &["dem"],
                    subtypes: &[Label::Mortal, Label::Mage],
                    n: -1,
                }),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::AnyOf(&[
                        &[
                            Requirement::TargetVampire,
                            Requirement::TargetClan("Malkavian"),
                        ],
                        &[
                            Requirement::TargetVampire,
                            Requirement::TargetClan("Malkavian antitribu"),
                        ],
                        &[Requirement::TargetAllyOf(&[Label::Mortal, Label::Mage])],
                    ]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TakeControlOfTargetUntilEndOfTurn,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [mal] Ⓓ Put this card on a vampire and unlock this
/// acting vampire. This vampire is sterile and his or her capacity
/// decreases by 2 (to a minimum of 1.) [mal] is not a Discipline. [MAL] Ⓓ
/// Burn a vampire whose capacity is 1." Any Methuselah's vampire; [MAL]
/// reads capacity with Orun's before the minimum of 1, [mal] subtracts from
/// the true capacity (ANK 20180719-1).
pub static BARRENNESS: CardDef = CardDef {
    name: "Barrenness",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::UnlockActor,
                Effect::Layer(Modifier::HostSterile),
                Effect::Layer(Modifier::HostCapacityDown(2)),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetCapacityAtMost(1),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Usable by a locked Salubri antitribu. You may not
/// play this card if you have a Blessing of the Name in play. Put this card
/// in play and choose this acting vampire and up to two other minions you
/// control. The chosen minions unlock, and they have +1 intercept and
/// inflict +1 damage with melee weapons while this card is in play. During
/// your unlock phase, burn this card and lock the chosen minions." (1
/// blood.) The others chosen as played; +1 damage on a melee weapon's strike
/// dealing damage, of its kind (RTR 19960221, RTR 19970630).
pub static BLESSING_OF_THE_NAME: CardDef = CardDef {
    name: "Blessing of the Name",
    modes: &[ModeDef {
        terms: Some(Terms::OwnOtherMinionsUpTo(2)),
        ..action_at(
            &[Requirement::MayBeLocked, Requirement::OnePerMethuselah],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::ChooseActorAndPicksUnlock,
                Effect::Layer(Modifier::ChosenStat {
                    stat: Stat::Intercept,
                    n: 1,
                }),
                Effect::Layer(Modifier::ChosenStat {
                    stat: Stat::MeleeDamage,
                    n: 1,
                }),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::LockChosen, Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. [for][qui] Put this card on an equipment. This melee
/// weapon inflicts +1 damage each strike. If this equipment prevents damage
/// in combat, it can prevent 1 additional point. An equipment can have only
/// one Blood Tempering. [FOR][QUI] As above, and unlock this vampire." (1
/// blood.) Any Methuselah's equipment; each clause a no-op on equipment it
/// does not fit; +1 damage of the strike's kind, none on a strike dealing
/// none (RTR 19970630, RTR 19960221).
pub static BLOOD_TEMPERING: CardDef = CardDef {
    name: "Blood Tempering",
    modes: &[
        action_at(&[], BLOOD_TEMPERING_TARGET, BLOOD_TEMPERING_EFFECTS),
        action_at(
            &[],
            BLOOD_TEMPERING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTargetCard,
                Effect::Layer(Modifier::WeaponDamage(1)),
                Effect::Layer(Modifier::EquipmentPreventsMore(1)),
                Effect::UnlockActor,
            ],
        ),
    ],
    ..CARD
};

const BLOOD_TEMPERING_TARGET: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
        Requirement::TargetCardWithout("Blood Tempering"),
    ],
);

const BLOOD_TEMPERING_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTargetCard,
    Effect::Layer(Modifier::WeaponDamage(1)),
    Effect::Layer(Modifier::EquipmentPreventsMore(1)),
];

/// "+1 stealth action. Requires a ready, non-sterile Salubri antitribu with
/// capacity above 2. Put this card in play; it becomes a 2-capacity,
/// non-unique Salubri antitribu of the same sect as the acting Salubri
/// antitribu with basic Valeren [val]. Move 1 blood from the acting vampire
/// to this vampire. This vampire cannot act this turn. During your unlock
/// phase, if you control more ready Brothers in Arms than ready unique
/// Salubri antitribu, burn the excess ready Brothers in Arms." (1 pool.)
/// Not a vampire in the ash heap (LSJ 20020115); moved to the uncontrolled
/// region, still one (RTR 19990712); to the crypt, burned (LSJ
/// 20041201-2); each copy's due ordered by its controller.
pub static BROTHER_IN_ARMS: CardDef = CardDef {
    name: "Brother in Arms",
    modes: &[action_at(
        &[
            Requirement::ActorNotSterile,
            Requirement::ActorCapacityAtLeast(3),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Sire,
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::Born {
                    capacity: 2,
                    disciplines: &["val"],
                    blood_cursed: false,
                    unique: false,
                },
            },
            Effect::ActingBloodToNew(1),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnBodyIfExcessCreated {
            clan: "Salubri antitribu",
        }],
    }],
    ..CARD
};

/// "[for] Ⓓ Enter combat with a locked minion. [spi] Ⓓ Enter combat with a
/// minion. Set the range for the first round of that combat to close, and
/// this acting vampire's initial strike during that round is strike: hand
/// strike at +1 damage. [SPI] As [spi] above, but the strike is at +2
/// damage." [for]: an unlocked target by resolution fizzles (ANK 20210124);
/// the +n of the hand strike's kind (TOM 19960225).
pub static CHARGE_OF_THE_BUFFALO: CardDef = CardDef {
    name: "Charge of the Buffalo",
    modes: &[
        action_at(
            &[],
            LOCKED_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::RangeFirstRound(Range::Close)),
                Effect::InResultingCombat(BlockRider::InitialHandStrikeFirstRound(1)),
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::RangeFirstRound(Range::Close)),
                Effect::InResultingCombat(BlockRider::InitialHandStrikeFirstRound(2)),
            ],
        ),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +2 bleed. [tem] Ⓓ Bleed. Minions without Temporis
/// [tem] cannot block this action and this vampire cannot play other cards
/// requiring 1 or more Disciplines this action. [TEM] As [tem] above, and
/// unlock this vampire." (3 blood.) Allies cannot block it (no Temporis);
/// the unlock as the action succeeds, whatever the bleed.
pub static CHEAT_THE_FATES: CardDef = CardDef {
    name: "Cheat the Fates",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(2, false)],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::DeclaredActionLayer(Modifier::CannotBlockWithout("tem")),
                Effect::NoDisciplineCardsThisAction,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::DeclaredActionLayer(Modifier::CannotBlockWithout("tem")),
                Effect::NoDisciplineCardsThisAction,
                Effect::UnlockActor,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile vampire. Put this card into
/// play; it represents a 2-capacity slave Gargoyle of the same sect
/// enslaved to the acting vampire's clan with basic Visceratika [vis] and
/// flight [FLIGHT]. You may search your hand, library and/or ash heap for a
/// master: Discipline to place on this Gargoyle. Move up to 3 blood from
/// the acting vampire to this Gargoyle. This Gargoyle cannot act this
/// turn." (2 pool; Tremere or Tremere antitribu.) Either clan plays it (ANK
/// 20190203), the Gargoyle enslaved to the actor's; the blood decided as it
/// resolves (PIB 20150418).
pub static CREATE_GARGOYLE: CardDef = CardDef {
    name: "Create Gargoyle",
    modes: &[action_at(
        &[Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Of("Gargoyle"),
                slave: true,
                master_search: Some(&[]),
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::Born {
                    capacity: 2,
                    disciplines: &["vis", "FLIGHT"],
                    blood_cursed: false,
                    unique: false,
                },
            },
            Effect::ActingBloodToNewUpTo(3),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [thn] Ⓓ Put this card on any minion. The attached
/// minion gets -1 stealth on non-hunt actions and cannot use additional
/// strikes. During their unlock phase, the attached minion can burn 2 blood
/// or life to burn this card. [THN] As [thn] above, and presses cost the
/// attached minion 1 additional blood or life to use." Any Methuselah's
/// minion, the card its controller's; no card giving an additional strike,
/// even for its other effect (LSJ 20011214-5); a card hunt is a hunt.
pub static DECOMPOSE: CardDef = CardDef {
    name: "Decompose",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerOnNonHunt {
                    stat: Stat::Stealth,
                    n: -1,
                }),
                Effect::Layer(Modifier::HostNoAdditionalStrikes),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerOnNonHunt {
                    stat: Stat::Stealth,
                    n: -1,
                }),
                Effect::Layer(Modifier::HostNoAdditionalStrikes),
                Effect::Layer(Modifier::HostPressCost(1)),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostVampire, Requirement::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::BurnSelf],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostAlly, Requirement::HostBloodAtLeast(2)],
            &[Effect::HostBurnLife(2), Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Put this card on a slave Gargoyle with a capacity
/// above 4. This Gargoyle gets +2 intercept against directed actions. A
/// Gargoyle can have only one Defender of the Haven." (1 blood; Tremere or
/// Tremere antitribu.) Either clan plays it (ANK 20190203); any
/// Methuselah's slave Gargoyle; any directed action, at anyone.
pub static DEFENDER_OF_THE_HAVEN: CardDef = CardDef {
    name: "Defender of the Haven",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gargoyle"),
                Requirement::TargetSlave,
                Requirement::TargetCapacityAtLeast(5),
                Requirement::TargetWithout(Holding::Named("Defender of the Haven")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostInterceptVsDirected(2)),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [dai] Ⓓ Bleed and gain 1 pool. [mal] Ⓓ Put this
/// card on an ally or a younger vampire. Bleed actions and combat cards
/// cost this minion an additional blood or life. A minion can have only
/// one Greater Curse. [mal] is not a Discipline. [MAL] As [mal] above, but
/// the vampire need not be younger." (1 blood.) [dai]'s pool as the bleed
/// resolves, whatever its amount; an ally pays life (rules-qa 73.5).
pub static GREATER_CURSE: CardDef = CardDef {
    name: "Greater Curse",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::GainPool(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::AllyOrYounger,
                    Requirement::TargetWithout(Holding::Named("Greater Curse")),
                ],
            ),
            GREATER_CURSE_EFFECTS,
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetWithout(Holding::Named("Greater Curse"))],
            ),
            GREATER_CURSE_EFFECTS,
        ),
    ],
    ..CARD
};

const GREATER_CURSE_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTarget,
    Effect::Layer(Modifier::HostBleedToll(1)),
    Effect::Layer(Modifier::HostCombatCardsCost(1)),
];

/// "+1 stealth action. Ⓓ Your prey burns 3 pool for each card named Choir
/// you control. Burn all those cards." (Daughter of Cacophony.) Directed at
/// the prey, a legal no-op with none.
pub static HARMONY: CardDef = CardDef {
    name: "Harmony",
    modes: &[action_at(
        &[],
        target(TargetKind::Seat, &[Requirement::TargetPrey]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PreyBurnsPoolPerNamed {
                name: "Choir",
                per: 3,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile Gargoyle. Put this card into
/// play. This card represents a 1-capacity Gargoyle of the same sect with
/// basic Visceratika [vis]. Move 1 blood from the bank to this Gargoyle.
/// This Gargoyle cannot act this turn. Once this game, this Gargoyle can
/// burn 1 blood during your unlock phase to gain flight [FLIGHT]." (2
/// blood.) Not unique (LSJ 20100221), not a slave; flight for the rest of
/// the game.
pub static HATCHLING: CardDef = CardDef {
    name: "Hatchling",
    modes: &[action_at(
        &[Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Of("Gargoyle"),
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::Born {
                    capacity: 1,
                    disciplines: &["vis"],
                    blood_cursed: false,
                    unique: false,
                },
            },
            Effect::BankBloodToNew(1),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerGame),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::ActorLasting(Lasting::Superior("flight"), crate::state::Expiry::Never),
            ],
        )
    }],
    ..CARD
};

/// "[pot] Ⓓ Inflict 1 unpreventable damage on a ready minion. [POT] Ⓓ
/// Inflict 2 unpreventable damage on a ready minion." An ally it burns
/// counts as burned by a Ⓓ action (ANK 20220507); one's own minion,
/// undirected.
pub static HORSESHOES: CardDef = CardDef {
    name: "Horseshoes",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::UnpreventableDamageTarget(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::UnpreventableDamageTarget(2),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. This acting Samedi and all younger Samedi in your
/// uncontrolled region each gain a blood from the bank." (Samedi.) Younger
/// by the actor's capacity in play, the slot's printed one (rules-qa
/// 60.18).
pub static LITTLE_MOUNTAIN_CEMETERY: CardDef = CardDef {
    name: "Little Mountain Cemetery",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::ActorGainsBlood(1),
            Effect::BloodToOwnUncontrolled {
                filter: &[Requirement::TargetClan("Samedi"), Requirement::Younger],
                n: 1,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [for] Rescue up to two vampires from torpor.
/// Vampires can ignore the normal prey, predator or target restrictions for
/// blocking this action. [obe] Put this card on this vampire. During your
/// unlock phase, this vampire can gain 1 blood. Vampires can burn this card
/// as a Ⓓ action. [OBE] As [obe] above, but this vampire can gain 2 blood."
/// (3 blood.) [for]: no blood paid (ANK 20181017), each target re-read, both
/// gone it fizzles (ANK 20210124); allies keep the normal restrictions.
pub static LORD_OF_SERENITY: CardDef = CardDef {
    name: "Lord of Serenity",
    modes: &[
        ModeDef {
            terms: Some(Terms::OptionalSecondTarget {
                same_controller: false,
            }),
            ..action_at(
                &[],
                target(
                    TargetKind::Minion,
                    &[Requirement::TargetVampire, Requirement::TargetInTorpor],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::DeclaredActionLayer(Modifier::VampiresBlockAnywhere),
                    Effect::TargetsLeaveTorpor,
                    Effect::RescueAction,
                ],
            )
        },
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[Requirement::CardMode(1)],
                &[Effect::AddHostBlood(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[Requirement::CardMode(2)],
                &[Effect::AddHostBlood(2)],
            )
        },
        VAMPIRES_BURN_THIS,
    ],
    ..CARD
};

/// "+1 stealth action. [mal] Ⓓ Put this card on any minion. This minion's
/// controller doesn't replace cards played by this minion until the end of
/// the action. [mal] is not a Discipline. [MAL] As above, but the cards are
/// not replaced until the discard phase of that turn." Every card the
/// minion plays during an action ([mal]; none outside one) or that turn
/// ([MAL]).
pub static MINOR_CURSE: CardDef = CardDef {
    name: "Minor Curse",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostPlaysHeldUntil(
                    crate::state::Release::EndOfAction,
                )),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostPlaysHeldUntil(
                    crate::state::Release::TurnDiscardPhase,
                )),
            ],
        ),
    ],
    ..CARD
};

/// "[vis] [ACTION] +1 stealth action. Put this card on a location and
/// unlock this vampire. While this vampire is ready, their controller can
/// burn this card during an action directed at the attached location to
/// have the action fail, and the acting minion and this vampire enter
/// combat. [VIS] [REACTION] Only usable during an action directed at a
/// location. This vampire unlocks, the action fails, and the acting minion
/// and this vampire enter combat." Not while a block is attempted or made
/// (ANK 20260316, LSJ 20041022); the action goes on until the combat ends,
/// failed, not blocked (LSJ 20070217, 20070214-2, 20070219). The burn is
/// the vampire's (`by`), whoever controls it.
pub static ENSCONCED: CardDef = CardDef {
    name: "Ensconced",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTargetCard,
                Effect::UnlockActor,
            ],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtCard(&[CardFilter::Location]),
                Requirement::NoBlockAttempt,
            ],
            &[Effect::UnlockActor, Effect::FailsIntoCombatWithActor],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::AnyReadyVampire,
        &[
            Requirement::ActingIsBy,
            Requirement::DirectedAtCardItIsOn,
            Requirement::NoBlockAttempt,
        ],
        &[Effect::BurnSelf, Effect::FailsIntoCombatWithActor],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a vampire with capacity 8 or more. Gain 2
/// pool."
pub static DARK_MIRROR_OF_THE_MIND: CardDef = CardDef {
    name: "Dark Mirror of the Mind",
    modes: &[action_at(
        &[Requirement::ActorCapacityAtLeast(8)],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::GainPool(2),
        ],
    )],
    ..CARD
};

/// "Requires a ready vampire with capacity 5 or more. Ⓓ Bleed. If the
/// bleed is successful, this acting vampire gains 1 blood." Successful:
/// for 1 or more.
pub static FORGERY: CardDef = CardDef {
    name: "Forgery",
    modes: &[action_at(
        &[Requirement::ActorCapacityAtLeast(5)],
        None,
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::IfBleedSuccessful(&[Effect::ActorGainsBlood(1)]),
        ],
    )],
    ..CARD
};

const HAUNTING_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetWithout(Holding::Named("Haunting, The"))],
);

/// "[dem] Ⓓ Put this card on a minion. The attached minion burns 1 blood or
/// life during their unlock phase. Minions can burn this card as an
/// action. A minion can have only one The Haunting. [DEM] As above, and
/// this is a +1 stealth action." An ally burns life (rules-qa 73.5).
pub static THE_HAUNTING: CardDef = CardDef {
    name: "Haunting, The",
    modes: &[
        action_at(
            &[],
            HAUNTING_TARGET,
            &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnTarget],
        ),
        action_at(
            &[],
            HAUNTING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

const HAVEN_ON_ALLY_OR_YOUNGER: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::HasLabel(Label::Haven)),
        Requirement::TargetOnAllyOrYounger,
    ],
);

const ALLY_OR_YOUNGER: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::AllyOrYounger]);

/// "[pot] Ⓓ Burn a haven on an ally or younger vampire, or lock an ally or
/// younger vampire. [POT] As above, and inflict 1 damage on that minion."
/// An ally burned by the damage is burned by a Ⓓ action (ANK 20220507).
pub static BRICK_LAYING: CardDef = CardDef {
    name: "Brick Laying",
    lines: &[0, 0, 1, 1],
    modes: &[
        action_at(
            &[],
            HAVEN_ON_ALLY_OR_YOUNGER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            ALLY_OR_YOUNGER,
            &[Effect::DeclareAction(ActionKind::Card), Effect::LockTarget],
        ),
        action_at(
            &[],
            HAVEN_ON_ALLY_OR_YOUNGER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::DamageTargetCardHost(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            ALLY_OR_YOUNGER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::LockTarget,
                Effect::DamageTarget(1),
            ],
        ),
    ],
    ..CARD
};

const ANIMA_CHOSEN: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::Controlled, Requirement::OtherThanActor],
);

/// "+1 stealth action. [aus] Put this card on this acting vampire and
/// choose another minion you control. Burn this card if this minion
/// unlocks. During your unlock phase, you may choose not to unlock this
/// minion as normal. The chosen minion gets +2 intercept. [AUS] As above,
/// and the chosen minion also gets +1 bleed." "This minion" is the bearer;
/// a return from the uncontrolled region is no unlock (LSJ 20060808-2, LSJ
/// 20060213).
pub static ANIMA_GATHERING: CardDef = CardDef {
    name: "Anima Gathering",
    modes: &[
        action_at(
            &[],
            ANIMA_CHOSEN,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::ChooseTarget,
                Effect::Layer(Modifier::ChosenStat {
                    stat: Stat::Intercept,
                    n: 2,
                }),
                Effect::Layer(Modifier::HostUnlockBound),
                Effect::Layer(Modifier::HostMayStayLocked),
            ],
        ),
        action_at(
            &[],
            ANIMA_CHOSEN,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::ChooseTarget,
                Effect::Layer(Modifier::ChosenStat {
                    stat: Stat::Intercept,
                    n: 2,
                }),
                Effect::Layer(Modifier::ChosenStat {
                    stat: Stat::Bleed,
                    n: 1,
                }),
                Effect::Layer(Modifier::HostUnlockBound),
                Effect::Layer(Modifier::HostMayStayLocked),
            ],
        ),
    ],
    ..CARD
};

/// "[tha] +1 stealth action. Ⓓ Burn an ally. [THA] +6 stealth action. Ⓓ Put
/// this card on a ready locked younger vampire. Reaction cards the attached
/// vampire plays while locked are canceled as they are played (their cost
/// must be paid still). Burn this card if the attached vampire is in
/// torpor." (2 blood.) Unlocked by resolution, the action fizzles (ANK
/// 20210124, LSJ 20070411); a canceled card's additional costs paid too
/// (ANK 20260216).
pub static BLOOD_OF_SANDMAN: CardDef = CardDef {
    name: "Blood of Sandman",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetLocked,
                    Requirement::Younger,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(6),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostReactionsCanceledWhileLocked),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Requires a ready mortal, ghoul, or mage. Ⓓ Steal a blood (it becomes a
/// life) from a vampire controlled by another Methuselah and unlock this
/// ally. Burn any conviction [1 CONVICTION] cards on this ally. This ally
/// may play cards requiring Potence [pot] as a vampire until his or her
/// next unlock phase." A vampire with no blood is a target (RTR 20010711);
/// the grant basic, one requirement of a card, never with another grant
/// (ANK 20180111, LSJ 20011217, LSJ 20020218), no Potence had (LSJ
/// 19980303). An imbued is a mortal (rules-digest §3.6).
pub static LEECH: CardDef = CardDef {
    name: "Leech",
    modes: &[action_at(
        &[Requirement::ActorAllyOf(&[
            Label::Mortal,
            Label::Ghoul,
            Label::Mage,
        ])],
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::NotControlled],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StealBloodFromTarget(1),
            Effect::UnlockActor,
            Effect::BurnActorConvictions,
            Effect::ActorLasting(Lasting::PlaysAsVampire(LEECH_GRANT), Expiry::UnlockPhase),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready prince or justicar. Ⓓ Put this card
/// on a vampire who is not a prince, a justicar or an Inner Circle member.
/// Any vampire controlled by another Methuselah may enter combat with this
/// vampire as a +1 stealth Ⓓ action." Another than the card's controller,
/// its host's (rules-digest D5); a rush needs a ready target (rules-qa
/// 17.3).
pub static BLOOD_HUNT: CardDef = CardDef {
    name: "Blood Hunt",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetTitleNotIn(&[
                    TitleClass::Prince,
                    TitleClass::Justicar,
                    TitleClass::InnerCircle,
                ]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetIsHost,
                Requirement::NotControlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready non-sterile vampire. Burn a ready
/// unlocked werewolf ally you control to put this card in play. It becomes
/// a unique Independent Abomination with 4 capacity, superior Protean [PRO]
/// and +1 strength. Move up to 4 blood from the acting vampire to this
/// vampire. This vampire gets an additional strike (limited) each round and
/// an optional maneuver each combat. He may enter combat with a ready
/// minion as a Ⓓ action." (1 pool.) The werewolf named at declaration, one
/// recruited this turn too (RTR 20180303); not a vampire in the ash heap,
/// one moved to the uncontrolled region (LSJ 20020115, RTR 19990712), burned
/// instead of going to the crypt (LSJ 20041201-2); the strike mandatory
/// (PIB 20121028).
pub static ABOMINATION: CardDef = CardDef {
    name: "Abomination",
    modes: &[action_at(
        &[Requirement::ActorVampire, Requirement::ActorNotSterile],
        target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetAllyOf(&[Label::Werewolf]),
                Requirement::ActorReady,
                Requirement::TargetUnlocked,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BurnTargetMinion,
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: Some(Sect::Independent),
                clan: BornClan::Of("Abomination"),
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: false,
                idle: false,
                born: &crate::state::Born {
                    capacity: 4,
                    disciplines: &["PRO"],
                    blood_cursed: false,
                    unique: true,
                },
            },
            Effect::ActingBloodToNewUpTo(4),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::AdditionalStrikeEachRound),
        ],
    )],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        enter_combat(&[Requirement::NotControlled, Requirement::ActorReady]),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile vampire. Put this card in
/// play; it becomes a 0-capacity non-unique vampire of the same clan and
/// sect as the acting vampire and cannot act this turn; put up to 3 master
/// discipline cards from your hand to this vampire; move up to 1 blood from
/// the acting vampire to this new vampire. Burn this vampire if they have
/// no capacity-increasing discipline cards." (2 blood.) A 1-capacity
/// vampire in the uncontrolled region (LSJ 20090625); not a vampire in the
/// ash heap (LSJ 20020115), burned instead of going to the crypt (LSJ
/// 20041201-2).
pub static THE_BECOMING: CardDef = CardDef {
    name: "Becoming, The",
    modes: &[action_at(
        &[Requirement::ActorVampire, Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Sire,
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::Born {
                    capacity: 0,
                    disciplines: &[],
                    blood_cursed: false,
                    unique: false,
                },
            },
            Effect::MastersFromHandOntoNew(3),
            Effect::ActingBloodToNewUpTo(1),
            Effect::Layer(Modifier::BodyBurnedWithoutDisciplineCards),
        ],
    )],
    ..CARD
};

/// "+1 stealth political action. [pre] This vampire calls a referendum
/// listed on a political action card in your hand (play that card) or
/// allowed by an effect in play. If the referendum passes, then the next
/// referendum called by any vampire thereafter passes automatically. [PRE]
/// As above, and this vampire gains 2 votes in that first referendum." The
/// card named as announced, kept in hand, played at resolution with its
/// requirements and cost, not the action's (RTR 19991001, ANK 20220704, LSJ
/// 20091021, LSJ 20100725); not a political action card itself (LSJ
/// 20070927).
pub static CHARMING_LOBBY: CardDef = CardDef {
    name: "Charming Lobby",
    modes: &[
        ModeDef {
            terms: Some(Terms::NamedReferendum),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::NextReferendumPassesForAll,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::NamedReferendum),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::NextReferendumPassesForAll,
                    Effect::ActingVotesInReferendum(2),
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Each Methuselah who controls any of the oldest ready
/// Banu Haqim gains 2 pool." (Banu Haqim.) Anyone's, read as it resolves;
/// ties all count, 2 pool once each.
pub static HAQIMS_LAW_LEADERSHIP: CardDef = CardDef {
    name: "Haqim's Law: Leadership",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::OldestReadyOfClanControllersGainPool {
                clan: "Banu Haqim",
                pool: 2,
            },
        ],
    )],
    ..CARD
};

/// Khazar's Diary's wraith: "a wraith ally with 2 life, 0 strength, 1 bleed
/// and +1 stealth", nameless (a red reading: it represents a wraith).
static DIARY_WRAITH: crate::state::Represent = crate::state::Represent {
    subtype: Label::Wraith,
    life: Some(2),
    strength: 0,
    bleed: 1,
    stealth: 1,
    named: false,
    rush: false,
};

/// "+1 stealth action. Put the Diary in play, or add 1 counter to one in
/// play. After a unique minion in play is burned, add 1 counter. While this
/// card has 7 or more counters, Giovanni get superior Necromancy [NEC] and
/// can put a minion from any ash heap in play as a +1 stealth action to
/// represent a wraith ally with 2 life, 0 strength, 1 bleed and +1
/// stealth." (Giovanni.) Any Methuselah's Giovanni; the action undirected
/// whatever the heap (LSJ 20010627, ANK 20180202), not without a minion in
/// one (ANK 20200420-3); the wraith acts at once (LSJ 20080426) and, burned,
/// goes back to its owner's ash heap, not burned from play (PIB
/// 20130128-2, LSJ 20100325-2).
pub static KHAZARS_DIARY_ENDLESS_NIGHT: CardDef = CardDef {
    name: "Khazar's Diary (Endless Night)",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::Layer(Modifier::ClanSuperiorAtCounters {
                    clan: "Giovanni",
                    discipline: "nec",
                    counters: 7,
                }),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Named(
                    "Khazar's Diary (Endless Night)",
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::AddCounterToTargetCard(1),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorClan("Giovanni"),
            Requirement::CountersAtLeast(7),
            Requirement::MinionInAnyAsh,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::RaiseAshMinionRepresented(&DIARY_WRAITH),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UniqueMinionBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// The +1 stealth Blithe Acceptance and Ex Nihilo give their bearer.
const BEARER_STEALTH: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Stealth,
    n: 1,
    during: &[],
    who: Bearer::Any,
});

/// "[obf] Put this card on the acting vampire. This vampire gets +1
/// stealth. Burn this card if this vampire enters combat. A vampire may
/// have only 1 Blithe Acceptance. [OBF] As above, but this vampire can burn
/// 1 blood when he enters combat instead of burning this card." (1 blood.)
/// Each new combat asks again (ANK 20230527); the controller's choice.
pub static BLITHE_ACCEPTANCE: CardDef = CardDef {
    name: "Blithe Acceptance",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Blithe Acceptance",
            ))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnActor,
                BEARER_STEALTH,
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Blithe Acceptance",
            ))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnActor,
                BEARER_STEALTH,
            ],
        ),
    ],
    riders: &[
        Rider {
            hook: Hook::HostEntersCombat,
            scope: RiderScope::Every,
            requires: &[Requirement::CardMode(0)],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::HostEntersCombat,
            scope: RiderScope::Every,
            requires: &[Requirement::SuperiorVersion],
            effects: &[Effect::HostBurnsBloodOrBurnSelf {
                n: 1,
                to_card: false,
            }],
        },
    ],
    ..CARD
};

/// "+1 stealth action. [nec] Put this card on a ready vampire. The attached
/// vampire can burn this card in combat to treat aggravated damage as
/// normal damage until the end of combat. A vampire can have only one Chill
/// of Oblivion. [NEC] As above, and this acting vampire unlocks during your
/// next discard phase." Any Methuselah's vampire, directed on another's.
pub static CHILL_OF_OBLIVION: CardDef = CardDef {
    name: "Chill of Oblivion",
    modes: &[
        action_at(
            &[],
            CHILL_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
            ],
        ),
        action_at(
            &[],
            CHILL_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::UnlockActorAtDiscard,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::CombatUntimed],
        Actor::Host,
        &[],
        &[Effect::BurnSelf, Effect::AggravatedAsNormalThisCombat],
    )],
    ..CARD
};

const CHILL_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::ActorReady,
        Requirement::TargetWithout(Holding::Named("Chill of Oblivion")),
    ],
);

/// "+1 stealth action. [nec] Put this card on this vampire. This vampire
/// gets +1 stealth, inflicts no damage in combat, and is immune to
/// non-aggravated damage. This vampire cannot gain blood (instead, any
/// blood they would gain goes to the blood bank). During your master phase,
/// this vampire burns 1 blood or is burned. You can burn this card during
/// your unlock phase. [NEC] As above, but you can burn this card during any
/// Methuselah's unlock phase." (1 blood.) The master phase: the
/// controller's choice (ANK 20220503); immune even to aggravated damage it
/// treats as normal (LSJ 20040120); its hunt calls no Abactor blood hunt
/// (LSJ 20090411).
pub static EX_NIHILO: CardDef = CardDef {
    name: "Ex Nihilo",
    modes: &[EX_NIHILO_MODE, EX_NIHILO_MODE],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardMode(0)],
            &[Effect::BurnSelf],
        ),
        mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Controller,
            &[Requirement::SuperiorVersion],
            &[Effect::BurnSelf],
        ),
    ],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnsBloodOrIsBurned(1)],
    }],
    ..CARD
};

const EX_NIHILO_MODE: ModeDef = action_at(
    &[],
    None,
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnActor,
        BEARER_STEALTH,
        Effect::Layer(Modifier::BearerInflictsNoCombatDamage),
        Effect::Layer(Modifier::BearerImmuneNonAggravated),
        Effect::Layer(Modifier::HostCannotGainBlood),
    ],
);

/// "[chi] Ⓓ Put this card on a ready minion and lock them. The attached
/// minion cannot play cards or cast votes or ballots and does not unlock as
/// normal. During their unlock phase, they can burn 1 life or 1 blood to
/// burn this card. Burn this card if they enter combat. [CHI] As above, and
/// this is a +1 stealth action." (2 blood.) An infernal minion may still pay
/// a pool to unlock (LSJ 20050114); a vampire pays blood, an ally life
/// (rules-qa 73.5).
pub static FANTASY_WORLD: CardDef = CardDef {
    name: "Fantasy World",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            FANTASY_WORLD_EFFECTS,
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::LockTarget,
                Effect::Layer(Modifier::BearerPlaysNoCards),
                Effect::Layer(Modifier::CastsNoVotes),
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostVampire, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::BurnSelf],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostAlly, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnLife(1), Effect::BurnSelf],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostEntersCombat,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const FANTASY_WORLD_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::PutOnTarget,
    Effect::LockTarget,
    Effect::Layer(Modifier::BearerPlaysNoCards),
    Effect::Layer(Modifier::CastsNoVotes),
    Effect::Layer(Modifier::HostDoesNotUnlock),
];

/// "+1 stealth action. [nec] Ⓓ Remove a mortal or ghoul (ally or retainer)
/// from the game. [NEC] Ⓓ Remove a non-wraith ally or retainer or a vampire
/// with capacity 2 or less from the game." Removed, not burned; an imbued
/// is a mortal (rules-qa 113.129).
pub static CHAIR_OF_HADES: CardDef = CardDef {
    name: "Chair of Hades",
    lines: &[0, 0, 1, 1],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetAllyOf(&[Label::Mortal, Label::Ghoul])],
            ),
            CHAIR_OF_HADES_EFFECTS,
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::AnyOf(&[
                    &[Requirement::TargetCard(CardFilter::Labeled(
                        CardType::Retainer,
                        Label::Mortal,
                    ))],
                    &[Requirement::TargetCard(CardFilter::Labeled(
                        CardType::Retainer,
                        Label::Ghoul,
                    ))],
                ])],
            ),
            CHAIR_OF_HADES_EFFECTS,
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::AnyOf(&[
                    &[
                        Requirement::TargetAlly,
                        Requirement::TargetAllyNotOf(&[Label::Wraith]),
                    ],
                    &[
                        Requirement::TargetVampire,
                        Requirement::TargetCapacityAtMost(2),
                    ],
                ])],
            ),
            CHAIR_OF_HADES_EFFECTS,
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetCardNot(CardFilter::HasLabel(Label::Wraith)),
                ],
            ),
            CHAIR_OF_HADES_EFFECTS,
        ),
    ],
    ..CARD
};

const CHAIR_OF_HADES_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::RemoveTargetFromGame,
];

/// "[chi] Ⓓ Lock a ready minion and inflict 1 unpreventable damage on them.
/// [CHI] Ⓓ Choose any Methuselah. Inflict 1 unpreventable damage on each
/// ready minion controlled by the chosen Methuselah." (2 blood.) Each ready
/// minion a target (LSJ 20071024), one it cannot target spared (RTR
/// 20080808); the damage at once (Dual Form: LSJ 20050805).
pub static EDGED_ILLUSION: CardDef = CardDef {
    name: "Edged Illusion",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::LockTarget,
                Effect::UnpreventableDamageTarget(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::DamageEachReadyMinionOfTargetSeat(1),
            ],
        ),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed at +1 bleed. [PRE] +1 stealth action. Each of your minions
/// gets +1 bleed for the remainder of the turn or until a bleed action is
/// blocked. Only one Dream World can be played at superior each turn." The
/// cap on the superior play only (rules-digest D4).
pub static DREAM_WORLD: CardDef = CardDef {
    name: "Dream World",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        action_at(
            &[Requirement::NotPlayedThisTurn],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::OwnMinionsBleedThisTurn(1),
            ],
        ),
    ],
    ..CARD
};

/// "[ser] Ⓓ Burn the Edge to burn 2 pool from your prey. Minions you control
/// cannot bleed until the end of the turn. [SER] As above, but your prey
/// burns 3 pool." Directed at the prey (LSJ 20010807); the Edge lost during
/// the action, no pool burned but the bar holds (LSJ 20100527).
pub static ENTICEMENT: CardDef = CardDef {
    name: "Enticement",
    modes: &[
        action_at(
            &[Requirement::HasEdge],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnEdgeForTargetPool(2),
                Effect::OwnMinionsCannotBleedThisTurn,
            ],
        ),
        action_at(
            &[Requirement::HasEdge],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnEdgeForTargetPool(3),
                Effect::OwnMinionsCannotBleedThisTurn,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires an Independent or Anarch vampire. Ⓓ Burn a
/// vampire who has diablerized a vampire of the same clan as this acting
/// vampire since your last turn." Since the end of the player's last turn
/// (LSJ 20020429); the victim's clan as it was diablerized.
pub static COMMUNITY_JUSTICE: CardDef = CardDef {
    name: "Community Justice",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Independent, Sect::Anarch]),
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetDiablerizedActorClanSinceYourLastTurn,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BurnTargetMinion,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [for] Play on a vampire you control and unlock this
/// acting vampire. The minion with this card may play combat cards that
/// require Fortitude [for] as a vampire with basic Fortitude. Burn this card
/// at the end of your next turn. [FOR] As above, but play on an ally you
/// control." (1 blood.) Basic only, one requirement of a combo card, never
/// with another grant (ANK 20180111, LSJ 20011217, LSJ 20020218); the
/// bearer does not have Fortitude (LSJ 19980303).
pub static BESTOW_VIGOR: CardDef = CardDef {
    name: "Bestow Vigor",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetVampire],
            ),
            BESTOW_VIGOR_EFFECTS,
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetAlly],
            ),
            BESTOW_VIGOR_EFFECTS,
        ),
    ],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Controller,
        requires: &[Requirement::EnteredBeforeThisTurn],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const BESTOW_VIGOR_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTarget,
    Effect::UnlockActor,
    CORPSE_AS_VAMPIRE,
];

/// "+1 stealth action. [chi] Put this card on this vampire. During your
/// unlock phase, add 1 counter to this card. This vampire can use these
/// counters to pay some or all of the blood cost of cards they play
/// requiring Chimerstry [chi]. [CHI] As above, and this card comes into play
/// with 1 counter." The counters announced with the card, spent as its cost
/// is paid (Ravnos Carnival's way, rules-digest D20).
pub static FATUUS_MASTERY: CardDef = CardDef {
    name: "Fatuus Mastery",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                FATUUS_COUNTERS,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                FATUUS_COUNTERS,
                Effect::EnterWithCounters(1),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

const FATUUS_COUNTERS: Effect = Effect::Layer(Modifier::CostSource(CostSource::HostCounters {
    discipline: Some("chi"),
}));

/// "+1 stealth action. Frenzy. [pre] Choose X minions and put this card in
/// play. Each chosen minion gets an optional press each combat and may enter
/// combat with any minion as a Ⓓ action. Burn this card at the end of the
/// turn. [PRE] As above, but choose X+1 minions." (X blood.) Any
/// Methuselah's minions (rules-digest D11), another's making the action
/// directed at them (D12, D19); the rush once each turn for each copy
/// (rules-qa 32.1).
pub static BLOODLUST: CardDef = CardDef {
    name: "Bloodlust",
    modes: &[
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: &[],
                extra: 0,
                fewer: 0,
                one_exempt: false,
                boost: false,
            }),
            ..action_at(&[], None, BLOODLUST_EFFECTS)
        },
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: &[],
                extra: 1,
                fewer: 0,
                one_exempt: false,
                boost: false,
            }),
            ..action_at(&[], None, BLOODLUST_EFFECTS)
        },
    ],
    abilities: &[ModeDef {
        target: COMBAT_TARGET,
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorAmongChosen],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const BLOODLUST_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutInPlay,
    Effect::ChoosePicks,
    Effect::Layer(Modifier::ChosenStat {
        stat: Stat::CombatPress,
        n: 1,
    }),
];

/// "[dom] Lock X-1 allies or younger vampires. [DOM] As above, but one of
/// the minions may be the same age or older." (X blood.) Any Methuselah's,
/// chosen as played (rules-digest D1, D11), another's making the action
/// directed at them (D12, D19); younger than the acting vampire, read live.
pub static COMMAND_THE_LEGION: CardDef = CardDef {
    name: "Command the Legion",
    modes: &[
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: LEGION_PICKS,
                extra: 0,
                fewer: 1,
                one_exempt: false,
                boost: false,
            }),
            ..action_at(
                &[],
                None,
                &[Effect::DeclareAction(ActionKind::Card), Effect::LockXPicks],
            )
        },
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: LEGION_PICKS,
                extra: 0,
                fewer: 1,
                one_exempt: true,
                boost: false,
            }),
            ..action_at(
                &[],
                None,
                &[Effect::DeclareAction(ActionKind::Card), Effect::LockXPicks],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [qui] Ⓓ Choose a clan. Lock all younger vampires of
/// the chosen clan. [QUI] As above, and each of those vampires burns 1
/// blood." (1 blood.) Directed at every Methuselah controlling one (RTR
/// 20081119, ANK 20180917); the vampires read as it resolves.
pub static CONDEMN_THE_SINS_OF_THE_FATHER: CardDef = CardDef {
    name: "Condemn the Sins of the Father",
    modes: &[
        ModeDef {
            terms: Some(Terms::ChooseYoungerClan),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockYoungerOfChosenClan { burn: 0 },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::ChooseYoungerClan),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockYoungerOfChosenClan { burn: 1 },
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [nec] Move an ally or retainer that has been burned
/// from play since your last turn from your ash heap to your hand. [NEC] As
/// above, but move it to your ready region (ignore requirements and cost)
/// with life equal to its starting life. If it is a retainer, move it to the
/// acting minion." (1 blood.) Named as played, still in the ash heap at
/// resolution (RTR 19980928); a new minion (LSJ 20010627); never a card
/// that represented another while in play (LSJ 20071014: Khazar's Diary's,
/// Spell of Life's), nor Jake Washington.
pub static COMPEL_THE_SPIRIT: CardDef = CardDef {
    name: "Compel the Spirit",
    modes: &[
        ModeDef {
            terms: Some(Terms::OwnAshMinionCardBurnedSinceLastTurn),
            ..action_at(
                &[Requirement::OwnAshMinionCardBurnedSinceLastTurn],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshMinionCardToHand,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::OwnAshMinionCardBurnedSinceLastTurn),
            ..action_at(
                &[Requirement::OwnAshMinionCardBurnedSinceLastTurn],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshMinionCardToPlay,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [ser] Ⓓ Bleed with +1 bleed. [SER] Put this card on
/// this vampire and move a unique vampire from any ash heap to your ready
/// region with any amount of blood from this acting vampire. The attached
/// minion cannot perform actions, block, play reaction cards or cast votes
/// or ballots. You can burn this card and the chosen vampire during any
/// unlock phase." (1 blood.) Undirected, any heap (LSJ 20010627, ANK
/// 20180202), not without a target (ANK 20200420-3); the vampire gone or
/// returned anew, no burn (LSJ 20070928-1, LSJ 20040726); the card burned
/// otherwise, the vampire stays (LSJ 20071206).
pub static THE_ETERNAL_MASK: CardDef = CardDef {
    name: "Eternal Mask, The",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
            ],
        ),
        ModeDef {
            terms: Some(Terms::AnyAshUniqueVampireWithBlood),
            ..action_at(
                &[Requirement::UniqueVampireInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::PutOnActor,
                    Effect::AshVampireToReadyWithActorBlood,
                    Effect::Layer(Modifier::OnlyActions(&[])),
                    Effect::Layer(Modifier::HostCannotBlock),
                    Effect::Layer(Modifier::BearerNoReactions),
                    Effect::Layer(Modifier::CastsNoVotes),
                ],
            )
        },
    ],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Controller,
        &[Requirement::ChosenInPlay],
        &[Effect::BurnChosenMinion, Effect::BurnSelf],
    )],
    ..CARD
};

/// "+1 stealth action. Do not replace until after this action. Choose a card
/// in play or in any ash heap by name. Search your library or crypt for the
/// chosen card, show it to all Methuselahs, and move it to your hand
/// (discard afterward) or uncontrolled region." (1 pool.) Replaced as the
/// action ends, after every combat and after-resolution effect, blocked too
/// (LSJ 20001120, LSJ 20101021); the name is no target, undirected.
pub static GRAMLE: CardDef = CardDef {
    name: "Gramle",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[ModeDef {
        terms: Some(Terms::NameInPlayOrAsh),
        ..action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchNamedToHandOrUncontrolled,
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [for] Put this card on the acting vampire and put 3
/// ablative counters on this card. While in combat, this vampire may remove
/// any number of ablative counters from this card to prevent that amount of
/// non-aggravated damage. Burn this card when it has no more ablative
/// counters. [FOR] As above, but this vampire may also prevent aggravated
/// damage in combat in this way." [for] never aggravated damage, even
/// treated as normal (LSJ 20040812-2, PIB 20130327); not a Fortitude-proof
/// strike's (LSJ 19990216: `ability_gate`).
pub static ABLATIVE_SKIN: CardDef = CardDef {
    name: "Ablative Skin",
    modes: &[ABLATIVE_SKIN_PUT, ABLATIVE_SKIN_PUT],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::CardMode(0),
                Requirement::CountersAtLeast(1),
                Requirement::NonAggravatedDamagePending,
            ],
            &[
                Effect::RemoveCounter(1),
                Effect::PreventNonAggravated(1),
                Effect::BurnSelfWithoutCounters,
            ],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::CardMode(1),
                Requirement::CountersAtLeast(1),
                Requirement::DamagePending,
            ],
            &[
                Effect::RemoveCounter(1),
                Effect::Prevent(1),
                Effect::BurnSelfWithoutCounters,
            ],
        ),
    ],
    ..CARD
};

const ABLATIVE_SKIN_PUT: ModeDef = action_at(
    &[],
    None,
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnActor,
        Effect::EnterWithCounters(3),
    ],
);

/// "+1 stealth action. [vic] Put this card on this vampire, search your
/// library for a non-unique non-location equipment card, and put it on
/// another minion you control (ignore requirements and cost; shuffle
/// afterward). This vampire cannot perform actions, block or cast votes or
/// ballots. You can burn this card and the chosen equipment during your
/// unlock phase or after the minion with the chosen equipment leaves the
/// controlled region. [VIC] As above, but you can burn this card and the
/// chosen equipment at any time." (2 blood.) Not burned with its equipment
/// gone, or burned and back (RTR 20080808, LSJ 20040726, ANK 20191031);
/// burned otherwise, the equipment stays (LSJ 20090113-1).
pub static BAUBLE: CardDef = CardDef {
    name: "Bauble",
    modes: &[BAUBLE_PUT, BAUBLE_PUT],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardMode(0), Requirement::ChosenCardInPlay],
            &[Effect::BurnChosenCard, Effect::BurnSelf],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[
                Requirement::CardMode(0),
                Requirement::ChosenCardInPlay,
                Requirement::ChosenCardBearerNotYours,
            ],
            &[Effect::BurnChosenCard, Effect::BurnSelf],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardMode(1), Requirement::ChosenCardInPlay],
            &[Effect::BurnChosenCard, Effect::BurnSelf],
        ),
    ],
    ..CARD
};

const BAUBLE_PUT: ModeDef = action_at(
    &[],
    target(
        TargetKind::Minion,
        &[Requirement::Controlled, Requirement::OtherThanActor],
    ),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnActor,
        Effect::Layer(Modifier::OnlyActions(&[])),
        Effect::Layer(Modifier::HostCannotBlock),
        Effect::Layer(Modifier::CastsNoVotes),
        Effect::SearchEquipOntoTarget(&[
            CardFilter::NonUniqueEquipment,
            CardFilter::EquipmentWithout(&[]),
        ]),
    ],
);

const CHAOS_DISCIPLINES: &[&str] = &["dem", "chi", "dom", "pre"];

/// "+1 stealth action. [dem] Put this card on this vampire. In combat,
/// opposing vampires cannot play cards requiring Dementation [dem],
/// Chimerstry [chi], Dominate [dom] or Presence [pre]. If this vampire
/// attempts to block, the acting vampire cannot play action modifier cards
/// requiring any of those Disciplines until the end of the action. [DEM] As
/// above, and minions cannot perform actions requiring any of those
/// Disciplines directed at this vampire." (1 blood.) From the attempt on, a
/// failed one too (LSJ 20080818).
pub static BLESSING_OF_CHAOS: CardDef = CardDef {
    name: "Blessing of Chaos",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::BarsOpposingDisciplines(CHAOS_DISCIPLINES)),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::BarsOpposingDisciplines(CHAOS_DISCIPLINES)),
                Effect::Layer(Modifier::ImmuneToDirectedActions(CHAOS_DISCIPLINES)),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready archbishop, priscus, cardinal or
/// regent. Each ready Sabbat vampire you control gains 1 blood from the
/// blood bank." (1 blood.)
pub static BLOOD_FEAST: CardDef = CardDef {
    name: "Blood Feast",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodToOwnVampires {
                filter: &[
                    Requirement::ActorReady,
                    Requirement::TargetSect(Sect::Sabbat),
                ],
                n: 1,
                every_methuselah: false,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready archbishop, priscus, cardinal or
/// regent. Put this card on a Sabbat vampire other than the acting vampire.
/// The vampire with this card gains 1 blood after each successful directed
/// action he or she performs. A vampire may have only one Blood of the
/// Sabbat." (1 blood.) A fizzle is successful (rules-qa 113.103).
pub static BLOOD_OF_THE_SABBAT: CardDef = CardDef {
    name: "Blood of the Sabbat",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::OtherThanActor,
                Requirement::TargetWithout(Holding::Named("Blood of the Sabbat")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
        ],
    )],
    riders: &[Rider {
        hook: Hook::HostDirectedActionSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready archbishop, priscus, cardinal or
/// regent. Move 2 blood from the blood bank to a ready Sabbat vampire with
/// capacity above 4. Put this card on that vampire. The vampire with this
/// card gains 1 additional vote unless he or she has a title. A vampire may
/// have only one Bloodbath." (1 blood.) The vote read live (LSJ 19970224).
pub static BLOODBATH: CardDef = CardDef {
    name: "Bloodbath",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::TargetCapacityAtLeast(5),
                Requirement::TargetWithout(Holding::Named("Bloodbath")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodToTarget(2),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Votes,
                n: 1,
                during: &[],
                who: Bearer::Untitled,
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus][dem] Add 2 blood to a younger vampire with
/// Dementation [dem] in your uncontrolled region. [AUS][DEM] As above, but
/// add 3 blood."
pub static THE_CALL: CardDef = CardDef {
    name: "Call, The",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Uncontrolled,
                &[Requirement::Younger, Requirement::TargetDiscipline("dem")],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(2),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Uncontrolled,
                &[Requirement::Younger, Requirement::TargetDiscipline("dem")],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(3),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Look at another Methuselah's hand. That
/// Methuselah discards all ally or retainer cards in his or her hand. The
/// acting vampire gains 1 blood from the blood bank for each card discarded
/// in this way." (1 blood.)
pub static CULL_THE_HERD: CardDef = CardDef {
    name: "Cull the Herd",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        target(TargetKind::Seat, &[Requirement::NotSelf]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TargetDiscardsAllOf {
                filter: CardFilter::AllyOrRetainer,
                blood_each: 1,
                put_on_actor: None,
            },
        ],
    )],
    ..CARD
};

const ESBAT_TARGET: &[Requirement] = &[
    Requirement::TargetVampire,
    Requirement::TargetUnlocked,
    Requirement::TargetSect(Sect::Sabbat),
    Requirement::OtherThanActor,
];

/// "+1 stealth action. Requires a Sabbat vampire. Move 2 blood from the
/// blood bank to an unlocked Sabbat vampire, or move 1 blood to each of two
/// unlocked Sabbat vampires." Locked as it resolves, a target gets nothing,
/// the action successful (ANK 20210124, LSJ 20070411, LSJ 20090514).
pub static ESBAT: CardDef = CardDef {
    name: "Esbat",
    modes: &[
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Sabbat])],
            target(TargetKind::Minion, ESBAT_TARGET),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(2),
            ],
        ),
        ModeDef {
            terms: Some(Terms::SecondTarget { paired: false }),
            ..action_at(
                &[Requirement::ActorSectIn(&[Sect::Sabbat])],
                target(TargetKind::Minion, ESBAT_TARGET),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::BloodToTargets(1),
                ],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

const HIDDEN_PATHWAYS_STEALTH: Effect = Effect::Layer(Modifier::StealthDirectedAtPrey {
    n: 1,
    bleeds: false,
});

/// "[obf] Put this card in play. Your minions get +1 stealth on
/// non-bleeding actions directed at your prey. Any minion may burn this card
/// as a Ⓓ action. A Methuselah may have only one Hidden Pathways in play.
/// [OBF] As above, but playing this card is a +1 stealth action." (1 blood.)
pub static HIDDEN_PATHWAYS: CardDef = CardDef {
    name: "Hidden Pathways",
    modes: &[
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutInPlay,
                HIDDEN_PATHWAYS_STEALTH,
            ],
        ),
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                HIDDEN_PATHWAYS_STEALTH,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

const LUNATIC_ERUPTION_PUT: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::ActorReady]),
    &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnTarget],
);

/// "[dem] Ⓓ Put this card on a ready minion. During their minion phase, the
/// attached minion must enter combat with a minion controlled by their prey
/// as a Ⓓ action unless they must hunt. Minions can burn this card as an
/// action. [DEM] As above, and burning this card as an action inflicts 1
/// unpreventable environmental damage on the acting minion." (2 blood.)
/// First, before any other action (LSJ 20001127); taken, then unlocked, the
/// minion is free (LSJ 20090226, ANK 20200227); two copies: stuck (LSJ
/// 20041103); the burn directed at the bearer's controller (LSJ 20010328);
/// the two actions not cross-restrictive (LSJ 20100909).
pub static LUNATIC_ERUPTION: CardDef = CardDef {
    name: "Lunatic Eruption",
    modes: &[LUNATIC_ERUPTION_PUT, LUNATIC_ERUPTION_PUT],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[Requirement::ControlledByPrey, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::MandatoryAction,
                Effect::EnterCombatWithTarget,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(0)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
                Effect::ActingMinionTakesDamage(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready Sabbat vampire. Put this card on a
/// younger Sabbat vampire and unlock this acting vampire. The Sabbat vampire
/// with this card gets +1 strength. During your next unlock phase, burn this
/// card." (1 blood.)
pub static MARTIAL_RITUS: CardDef = CardDef {
    name: "Martial Ritus",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::Younger,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::UnlockActor,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Sect(Sect::Sabbat),
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +2 bleed. [PRE] Each of your unlocked vampires gains
/// 1 blood from the blood bank." (1 blood.)
pub static MEDIA_INFLUENCE: CardDef = CardDef {
    name: "Media Influence",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(2, false)],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BloodToOwnVampires {
                    filter: &[Requirement::TargetUnlocked],
                    n: 1,
                    every_methuselah: false,
                },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready Sabbat vampire. Ⓓ Enter combat with
/// a ready Sabbat vampire controlled by another Methuselah. That vampire may
/// end combat before range is chosen during the first round of combat. If he
/// or she does so, put this card on him or her; that vampire gets -1 bleed."
/// Not put on if the combat ends by another effect (RTR 20020501).
pub static MONOMANCY: CardDef = CardDef {
    name: "Monomancy",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Sabbat),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::OpposingMayEndBeforeRangeTakingCard,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: -1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    ..CARD
};

/// "[ACTION] +1 stealth action. Ⓓ Enter combat with a wraith ally or burn a
/// wraith retainer. [REACTION] Only usable when a minion or retainer is
/// being burned by any means except diablerie. Usable during combat. Usable
/// by a locked Nagaraja. Remove that minion or retainer from the game
/// instead. This Nagaraja gains 1 blood if the minion was a vampire or gains
/// X+1 blood, where X is the blood or pool cost of that ally or retainer."
/// (Nagaraja.) Any Methuselah's minion, any Methuselah's Nagaraja but the
/// acting one's (a reaction, D18; D11), only during an action, never at a
/// blood hunt's burn (rules-qa 122.1; advanced rules §5.4.4) nor while a
/// standing replacement applies (rules-qa 122.2); removed, it is not
/// burned: nothing keyed to a burn fires. The burn option with no ready
/// Nagaraja (ANK 20240610).
pub static CONSUME_THE_DEAD: CardDef = CardDef {
    name: "Consume the Dead",
    lines: &[0, 0, 1],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetAllyOf(&[Label::Wraith]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Labeled(
                    CardType::Retainer,
                    Label::Wraith,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        mode_of(
            &[Window::MinionWouldBurn],
            Actor::AnyReadyVampire,
            &[Requirement::NotActingMethuselah],
            &[Effect::RemoveBurningFromGame {
                vampire_blood: 1,
                cost_plus: 1,
            }],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Put this card on the acting Osebo. This Osebo gets
/// +1 strength. A minion can have only one Enforcer."
pub static ENFORCER: CardDef = CardDef {
    name: "Enforcer",
    modes: &[action_at(
        &[Requirement::ActorWithout(Holding::Named("Enforcer"))],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Clan("Osebo"),
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready magaji. Unlock another ready Laibon
/// or move 2 blood from the blood bank to a younger Laibon in your
/// uncontrolled region."
pub static BELONGING_GRANTS_PROTECTION: CardDef = CardDef {
    name: "Belonging Grants Protection",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[Requirement::ActorTitleIn(&[TitleClass::Magaji])],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetSect(Sect::Laibon),
                    Requirement::OtherThanActor,
                    Requirement::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[Requirement::ActorTitleIn(&[TitleClass::Magaji])],
            target(
                TargetKind::Uncontrolled,
                &[Requirement::Younger, Requirement::TargetSect(Sect::Laibon)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(2),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Inflict 1 damage on a vampire controlled by your
/// predator or prey or take control of an ally controlled by your predator
/// or prey." The ally's requirements do not apply (TOM 19960226-1).
pub static LEGEND_OF_THE_LEOPARD: CardDef = CardDef {
    name: "Legend of the Leopard",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::ControlledByPredatorOrPrey,
                    Requirement::TargetVampire,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DamageTarget(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ControlledByPredatorOrPrey,
                    Requirement::TargetAlly,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetAlly,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [cel] Unlock a younger vampire you control. [obe] Add
/// up to 2 life to an ally, not to exceed their starting life. [OBE] Rescue
/// a vampire from torpor. The rescued vampire gains 1 blood." [OBE] is no
/// rulebook rescue: no blood paid for it (ANK 20181017).
pub static HEALING_TOUCH: CardDef = CardDef {
    name: "Healing Touch",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::Younger,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTargetToStart(2),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetLeavesTorpor,
                Effect::RescueAction,
                Effect::BloodToTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready Laibon. Ⓓ Diablerize a locked
/// vampire in torpor. In the resulting blood hunt referendum, this vampire
/// gets 2 additional votes."
pub static FIRE_ON_THE_MOUNTAIN: CardDef = CardDef {
    name: "Fire on the Mountain",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorCanDiablerize,
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetInTorpor,
                Requirement::TargetLocked,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Diablerie),
            Effect::AddStealth(1),
            Effect::BloodHuntVotesForDiablerist(2),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [obf] Draw 1 card from your crypt. [tem] Add 2 blood
/// to a younger vampire in your uncontrolled region. [TEM] Put this card on
/// this vampire, locked. During your minion phase, this vampire can lock
/// this card and burn 1 blood to unlock." [obf] draws from an empty crypt
/// too (LSJ 20060620).
pub static CLOTHOS_GIFT: CardDef = CardDef {
    name: "Clotho's Gift",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::CryptTopToUncontrolled,
            ],
        ),
        uncontrolled_blood!(&[Requirement::Younger], 2),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::LockPlayedCard,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        // Not while the vampire is unlocked (rules-qa 48.7).
        &[
            Requirement::CardMode(2),
            Requirement::OwnMinionPhase,
            Requirement::CardUnlocked,
            Requirement::HostLocked,
            Requirement::HostBloodAtLeast(1),
        ],
        &[
            Effect::LockSelf,
            Effect::HostBurnBlood(1),
            Effect::UnlockHost,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. A Methuselah can have only one Frozen Object. [ser]
/// Ⓓ Look at a Methuselah's hand and discard all equipment cards from it.
/// [tem] Put this card on this vampire. If this vampire blocks a directed
/// action, you can burn this card to inflict 2 unpreventable environmental
/// damage on the acting minion before block resolution. [TEM] Put this card
/// in play. You can burn this card after a minion successfully bleeds you to
/// inflict 2 unpreventable environmental damage on them." An acting minion
/// gone before block resolution ends the action, its blocker unlocked (RBK
/// resolve-the-action).
pub static FROZEN_OBJECT: CardDef = CardDef {
    name: "Frozen Object",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetDiscardsAllOf {
                    filter: CardFilter::Type(CardType::Equipment),
                    blood_each: 0,
                    put_on_actor: None,
                },
            ],
        ),
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[Requirement::OnePerMethuselah],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::Host,
            &[
                Requirement::CardMode(1),
                Requirement::ActorHasBlocked,
                Requirement::ActionDirected,
            ],
            &[Effect::BurnSelf, Effect::UnpreventableDamageActingNow(2)],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::CardMode(2),
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::BleedSuccessful,
            ],
            &[Effect::BurnSelf, Effect::UnpreventableDamageActingNow(2)],
        ),
    ],
    ..CARD
};

const KISS_OF_LACHESIS_BURNS: &[Requirement] = &[Requirement::AnyOf(&[
    &[Requirement::TargetCard(CardFilter::Type(
        CardType::Retainer,
    ))],
    &[Requirement::TargetCard(CardFilter::EquipmentWithout(&[
        Label::Unique,
    ]))],
])];

/// "+1 stealth action. [ser] Ⓓ Burn a retainer or non-unique equipment.
/// [tem] Ⓓ Burn an ally, retainer or non-unique equipment. [TEM] Move a
/// non-unique equipment card from an ash heap to this vampire. If the
/// equipment card is moved from your ash heap, pay half the cost rounded
/// down; otherwise, pay no cost." [TEM]: undirected from any ash heap (LSJ
/// 20010627), not played with none (ANK 20200420-3), inferior, its
/// requirements ignored, X 0 (LSJ 20100204); not an equip action, a Flaming
/// Candle played already comes back (LSJ 20060209).
pub static KISS_OF_LACHESIS: CardDef = CardDef {
    name: "Kiss of Lachesis",
    lines: &[0, 1, 1, 2],
    modes: &[
        action_at(
            &[],
            target(TargetKind::Card, KISS_OF_LACHESIS_BURNS),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Card, KISS_OF_LACHESIS_BURNS),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
            ],
        ),
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::NonUniqueEquipment)),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(AshPick::NonUniqueEquipment)],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshEquipmentToActor,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play, and this Ahrimane may
/// burn 1 blood to unlock at the end of the action. You may burn this card
/// to cause an action directed at an ally or location you control to fail.
/// You may burn this card during an action against you to give an Ahrimane
/// you control +1 intercept."
pub static AHRIMANE_PROTECTORATE: CardDef = CardDef {
    name: "Ahrimane Protectorate",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::UnlockForBloodIfSuccessful(1),
        ],
    )],
    abilities: &[
        // No block attempted yet (ANK 20260316, as Detect Authority's).
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[
                Requirement::NoBlockAttempt,
                Requirement::AnyOf(&[
                    &[Requirement::DirectedAtYourAlly],
                    &[Requirement::DirectedAtYourCard(&[CardFilter::Location])],
                ]),
            ],
            &[Effect::BurnSelf, Effect::ActionFails],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::DirectedAtYou,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingClan("Ahrimane"),
            ],
            &[Effect::BurnSelf, Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

const ARMOR_OF_TERRA_LAYER: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::AggravatedAsNormal,
    n: 1,
    during: &[],
    who: Bearer::Clan("Gargoyle"),
});

/// "+1 stealth action. [tha] Put this card on a slave Gargoyle you control.
/// The Gargoyle with this card treats aggravated damage as normal damage.
/// Burn this card if this Gargoyle goes to torpor. A Gargoyle can have only
/// one Armor of Terra. [vis] As [tha] above, but put this card on this
/// acting Gargoyle. [VIS] As [vis] above, and the Gargoyle with this card
/// may prevent 1 damage each combat." [vis] and [VIS] by a non-slave
/// Gargoyle too (LSJ 20011204-2); in combat or out (no "in combat" printed,
/// unlike Gotsdam's).
pub static ARMOR_OF_TERRA: CardDef = CardDef {
    name: "Armor of Terra",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetClan("Gargoyle"),
                    Requirement::TargetSlave,
                    Requirement::TargetWithout(Holding::Named("Armor of Terra")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                ARMOR_OF_TERRA_LAYER,
            ],
        ),
        action_at(
            &[
                Requirement::ActorClan("Gargoyle"),
                Requirement::ActorWithout(Holding::Named("Armor of Terra")),
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                ARMOR_OF_TERRA_LAYER,
            ],
        ),
        action_at(
            &[
                Requirement::ActorClan("Gargoyle"),
                Requirement::ActorWithout(Holding::Named("Armor of Terra")),
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                ARMOR_OF_TERRA_LAYER,
            ],
        ),
    ],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[Requirement::CardMode(2), Requirement::DamagePending],
        Limit::PerCombat,
        &[Effect::Prevent(1)],
    )],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. [aus] Ⓓ Lock an unlocked minion. [mel] Ⓓ As [aus]
/// above, and the target minion burns 1 blood or life. [MEL] Ⓓ Put this
/// card on a ready unlocked minion and lock them. The attached minion burns
/// 1 blood or life each time they announce an action or attempt to block.
/// During their master phase, they can lock and burn 1 pool to burn this
/// card. A minion can have only one Art's Traumatic Essence." A target
/// locked by resolution: the action fizzles (ANK 20210124).
pub static ARTS_TRAUMATIC_ESSENCE: CardDef = CardDef {
    name: "Art's Traumatic Essence",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetUnlocked]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetUnlocked]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
                Effect::TargetBurnLife(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetUnlocked,
                    Requirement::TargetWithout(Holding::Named("Art's Traumatic Essence")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::LockTarget,
                Effect::Layer(Modifier::HostBurnsOnAttempt(1)),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[Requirement::CardMode(2), Requirement::HostUnlocked],
        &[Effect::LockHost, Effect::PayPool(1), Effect::BurnSelf],
    )],
    ..CARD
};

const BLESSED_AUDIENCE_PICKS: &[Requirement] = &[
    Requirement::ControlledByPredatorOrPrey,
    Requirement::AnyOf(&[
        &[Requirement::TargetAlly],
        &[Requirement::TargetVampire, Requirement::Younger],
    ]),
];

const BLESSED_AUDIENCE_BOUGHT: &[Requirement] = &[
    Requirement::ControlledByPredatorOrPrey,
    Requirement::AnyOf(&[&[Requirement::TargetAlly], &[Requirement::TargetVampire]]),
];

/// "[aus] Ⓓ Lock X-1 allies or younger vampires controlled by your predator
/// and/or prey. [mel] As [aus] above, with +1 stealth. [MEL] As [mel] above,
/// and this vampire can increase their capacity for purposes of choosing
/// the targets of this effect. This action costs +1 blood for each point of
/// capacity gained (chosen as the action is announced)." (X blood.)
pub static BLESSED_AUDIENCE: CardDef = CardDef {
    name: "Blessed Audience",
    modes: &[
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: BLESSED_AUDIENCE_PICKS,
                extra: 0,
                fewer: 1,
                one_exempt: false,
                boost: false,
            }),
            ..action_at(
                &[],
                None,
                &[Effect::DeclareAction(ActionKind::Card), Effect::LockXPicks],
            )
        },
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: BLESSED_AUDIENCE_PICKS,
                extra: 0,
                fewer: 1,
                one_exempt: false,
                boost: false,
            }),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockXPicks,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: BLESSED_AUDIENCE_BOUGHT,
                extra: 0,
                fewer: 1,
                one_exempt: false,
                boost: true,
            }),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockXPicks,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [mel] Put this card in play. Burn this card during
/// your influence phase. [MEL] Ⓓ Your prey burns 2 pool for each copy of
/// this card you control (not counting this one). Burn all those copies."
pub static CHOIR: CardDef = CardDef {
    name: "Choir",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::BurnAtInfluence,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PreyBurnsPoolPerNamed {
                    name: "Choir",
                    per: 2,
                },
            ],
        ),
    ],
    ..CARD
};

const CLEANSING_RITUAL_ON: &[Requirement] = &[
    Requirement::TargetOnOwnMinion,
    Requirement::TargetOnReadyMinion,
    Requirement::TargetOnAllyOrYounger,
];

/// "+1 stealth action. [dom] Add 1 blood to a vampire you control. [obe]
/// Burn a card on an ally or younger vampire in your ready region. [OBE] As
/// [obe] above, and unlock the target minion during the next discard
/// phase."
pub static CLEANSING_RITUAL: CardDef = CardDef {
    name: "Cleansing Ritual",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetVampire],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Card, CLEANSING_RITUAL_ON),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Card, CLEANSING_RITUAL_ON),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTargetHostAtDiscard,
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [dom] Ⓓ Burn 1 pool from a Methuselah who is
/// contesting a card with you. [tem] Exchange a card from your hand for a
/// non-unique non-master library card in your ash heap. [TEM] Ⓓ Choose a
/// Methuselah who is contesting a vampire with you. That Methuselah yields
/// their copy. If no other Methuselah is contesting the vampire, turn the
/// vampire face up (unlocked)." [tem]: both cards named as announced (LSJ
/// 20000222, LSJ 20011023).
pub static CLIOS_KISS: CardDef = CardDef {
    name: "Clio's Kiss",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Seat,
                &[Requirement::TargetSeatContestsWithYou {
                    vampire_only: false,
                }],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetSeatBurnsPool(1),
            ],
        ),
        // A card in hand besides this one.
        action_at(
            &[
                Requirement::HandHas(CardFilter::Any, 2),
                Requirement::OwnAshHas(CardFilter::NonUniqueNonMaster),
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ExchangeHandForAsh(CardFilter::NonUniqueNonMaster),
            ],
        ),
        ModeDef {
            terms: Some(Terms::OwnContestedVampire),
            ..action_at(
                &[],
                target(
                    TargetKind::Seat,
                    &[Requirement::TargetSeatContestsWithYou { vampire_only: true }],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::TargetSeatYieldsContestedVampire,
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Put this card on this Daughter of Cacophony. During
/// your unlock phase, burn this card to have this vampire gain enough blood
/// to reach full capacity." No "may": done in the next unlock phase.
pub static CONCERT_TOUR: CardDef = CardDef {
    name: "Concert Tour",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBloodToCapacity, Effect::BurnSelf],
    }],
    ..CARD
};

/// "+2 stealth hunt action. Requires a ready Laibon. Hunt. If the hunt is
/// successful, put this card on this acting Laibon. This Laibon gets +1
/// stealth when hunting. A vampire can have only one Earth-Feeder." This
/// special hunt once each turn (RBK action-card-or-card-in-play); one put on
/// after the play, a second not put on (rules-qa 99.2).
pub static EARTH_FEEDER: CardDef = CardDef {
    name: "Earth-Feeder",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Laibon])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::HuntAction,
            Effect::HuntAt(0),
            Effect::PutOnActorIfHuntSuccessful,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[ActionKind::Hunt],
                who: Bearer::Sect(Sect::Laibon),
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Remove a mortal (ally or retainer) in any
/// Methuselah's ash heap from the game to put this card on the acting
/// Nagaraja. During your unlock phase you may burn this card to restore this
/// ready Nagaraja to full capacity with blood from the blood bank. A vampire
/// may have only one Emergency Rations." Undirected at any ash heap (LSJ
/// 20010627, ANK 20180202), not played with none (ANK 20200420-3).
pub static EMERGENCY_RATIONS: CardDef = CardDef {
    name: "Emergency Rations",
    modes: &[ModeDef {
        terms: Some(Terms::AnyAshPick(AshPick::Mortal)),
        ..action_at(
            &[
                Requirement::AshPickInAnyAsh(AshPick::Mortal),
                Requirement::ActorWithout(Holding::Named("Emergency Rations")),
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::RemoveAshPick,
                Effect::PutOnActor,
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::HostReady, Requirement::ActorClan("Nagaraja")],
        &[Effect::ActorBloodToCapacity, Effect::BurnSelf],
    )],
    ..CARD
};

/// "+1 stealth action. Put this card on a younger Laibon in your
/// uncontrolled region and move 4 blood from the blood bank to that vampire.
/// (This card remains in play.) A vampire may have only one Founders of the
/// Ebony Kingdom. Burn this card if the vampire leaves the uncontrolled
/// region."
pub static FOUNDERS_OF_THE_EBONY_KINGDOM: CardDef = CardDef {
    name: "Founders of the Ebony Kingdom",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Uncontrolled,
            &[
                Requirement::Younger,
                Requirement::TargetSect(Sect::Laibon),
                Requirement::SlotWithout("Founders of the Ebony Kingdom"),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::BloodToUncontrolledTarget(4),
            Effect::BurnsLeavingUncontrolled,
        ],
    )],
    ..CARD
};

/// "+1 stealth hunt action. Choose a minion or retainer in any ash heap who
/// was burned from play since your last turn. Remove the chosen minion or
/// retainer from the game to add X blood to this Harbinger of Skulls, where X
/// is the capacity of the chosen vampire or the starting life of the chosen
/// ally or retainer." Since the end of the player's last turn (LSJ
/// 20020429); undirected (LSJ 20010627, ANK 20180202); not played with none
/// (ANK 20200420-3); this special hunt once each turn (RBK
/// action-card-or-card-in-play).
pub static GHOST_EATER: CardDef = CardDef {
    name: "Ghost-Eater",
    modes: &[ModeDef {
        terms: Some(Terms::AnyAshPick(AshPick::BurnedSinceYourLastTurn)),
        ..action_at(
            &[Requirement::AshPickInAnyAsh(
                AshPick::BurnedSinceYourLastTurn,
            )],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::EatAshPick,
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [pot] Draw 3 cards (discard down afterward). [tem]
/// Draw 4 cards without discarding, then move four cards from your hand to
/// the top of your library in any order. Unlock this vampire. [TEM] Put this
/// card on this vampire. During your unlock phase, this vampire can burn 2
/// blood to add 1 counter to this card. While this vampire is ready, you get
/// +1 hand size for each counter on this card." Draws take what the library
/// holds (LSJ 20060620).
pub static HOURGLASS_OF_THE_MIND: CardDef = CardDef {
    name: "Hourglass of the Mind",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DrawThenDiscardDown(3),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DrawThenHandToTop(4),
                Effect::UnlockActor,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HandSizePerCounterWhileBearerReady),
            ],
        ),
    ],
    abilities: &[ability(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::CardMode(2), Requirement::HostBloodAtLeast(2)],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(2), Effect::AddCounter(1)],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready Laibon. Unique. Put this card on the
/// acting Laibon. This Laibon may burn this card as a +1 stealth action to
/// get +1 strength for the remainder of the game. Burn this card during the
/// discard phase of your next turn." The granted action requires a Laibon
/// (LSJ 20080604).
pub static MASAI_BLOOD_MILK: CardDef = CardDef {
    name: "Masai Blood Milk",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Laibon])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ActorSectIn(&[Sect::Laibon])],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::BurnSource,
            Effect::ActorLasting(Lasting::Strength(1), Expiry::Never),
        ],
    )],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::EnteredBeforeThisTurn],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const MURICIA: CardFilter = CardFilter::TypeRequiring(CardType::Retainer, "ani");

/// "+1 stealth employ retainer action. [ani] Search your library for a
/// retainer that requires Animalism. This vampire employs that retainer (pay
/// cost as normal). Shuffle your library afterward. [ani][spi] As [ani]
/// above, and the retainer has an additional life. [ANI][SPI] As [ani][spi]
/// above, and unlock this acting vampire at the end of the turn." An employ
/// action (TOM 19960130); the retainer's version by the vampire's
/// Disciplines (LSJ 20080803); its requirements not the action's (ANK
/// 20180817).
pub static MURICIAS_CALL: CardDef = CardDef {
    name: "Muricia's Call",
    modes: &[
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchEmploy {
                    filter: MURICIA,
                    extra_life: 0,
                    off: 0,
                    hand: false,
                },
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchEmploy {
                    filter: MURICIA,
                    extra_life: 1,
                    off: 0,
                    hand: false,
                },
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchEmploy {
                    filter: MURICIA,
                    extra_life: 1,
                    off: 0,
                    hand: false,
                },
                Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put this card on any vampire. The vampire with
/// this card cannot block this acting vampire." (2 blood.) Any
/// Methuselah's vampire, torpid too; only the vampire that played it is
/// barred (Infection [THN]'s `by`), not circumvented by Eagle's Sight,
/// Falcon's Eye or Anneke (RTR 20020501).
pub static BLOOD_BOND: CardDef = CardDef {
    name: "Blood Bond",
    modes: &[action_at(
        &[],
        target(TargetKind::Minion, &[Requirement::TargetVampire]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostCannotBlockBy),
        ],
    )],
    ..CARD
};

const AGGRAVATED_AS_NORMAL_ON_BEARER: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::AggravatedAsNormal,
    n: 1,
    during: &[],
    who: Bearer::Any,
});

/// "[ser] Put this card on this vampire. This vampire treats aggravated
/// damage as normal damage. Any minion can burn this card as a Ⓓ action.
/// [SER] As above, and this vampire can prevent 1 damage each combat." (2
/// blood.) No stealth printed; in combat or out, torpor too.
pub static HEART_OF_DARKNESS: CardDef = CardDef {
    name: "Heart of Darkness",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnActor,
                AGGRAVATED_AS_NORMAL_ON_BEARER,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnActor,
                AGGRAVATED_AS_NORMAL_ON_BEARER,
            ],
        ),
    ],
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::CardMode(1), Requirement::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
        BURN_ACTION,
    ],
    ..CARD
};

/// "+1 stealth action. [ser] Ⓓ Bleed. If more than 1 pool is bled with this
/// action, ignore the excess. [dai] Requires an infernal vampire. Put this
/// card on this vampire. This vampire treats aggravated damage as normal
/// damage and gets +1 strength and -1 stealth. [DAI] As [dai] above, and
/// this vampire gets flight [FLIGHT]. During your influence phase, this
/// vampire can burn 1 blood to unlock." (1 blood.) Infernal only as played:
/// it applies after (LSJ 20090207); the unlock once each influence phase.
pub static CONCORDANCE: CardDef = CardDef {
    name: "Concordance",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::BleedPoolCap(1),
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                AGGRAVATED_AS_NORMAL_ON_BEARER,
                strength_on_bearer(1),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                AGGRAVATED_AS_NORMAL_ON_BEARER,
                strength_on_bearer(1),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::BearerSuperiorDiscipline("flight")),
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[
                Requirement::CardMode(2),
                Requirement::HostLocked,
                Requirement::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBloodToUnlock],
        )
    }],
    ..CARD
};

/// "Requires a ready archbishop, priscus, cardinal or regent. +1 stealth
/// action. Put this card on a location you control. You may burn this card
/// to cause an action directed at the location to fail." Not while a block
/// is attempted or made (ANK 20260316, LSJ 20041022); the failed action
/// reached resolution, not blocked (ANK 20211015, LSJ 20070219).
pub static CONSECRATION_RITES: CardDef = CardDef {
    name: "Consecration Rites",
    modes: &[action_at(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Archbishop,
            TitleClass::Priscus,
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::Controlled,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTargetCard,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Controller,
        &[
            Requirement::DirectedAtCardItIsOn,
            Requirement::NoBlockAttempt,
        ],
        &[Effect::BurnSelf, Effect::ActionFails],
    )],
    ..CARD
};

/// "Requires a ready archbishop, priscus, cardinal or regent. +1 stealth
/// action. Put this card on a Sabbat vampire. Once each combat, the vampire
/// with this card may treat 1 aggravated damage inflicted on him or her as
/// normal damage. A vampire may have only one Fire Dance." The target chosen
/// as announced (RTR 19970425); "each combat": in combat only, any of its
/// rounds.
pub static FIRE_DANCE: CardDef = CardDef {
    name: "Fire Dance",
    modes: &[action_at(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Archbishop,
            TitleClass::Priscus,
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::TargetWithout(Holding::Named("Fire Dance")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
        ],
    )],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[Requirement::AggravatedDamagePending],
        Limit::PerCombat,
        &[Effect::AggravatedToNormal(1)],
    )],
    ..CARD
};

/// "Requires a ready non-Camarilla vampire with a capacity above 7. Put this
/// card in play. Any non-Camarilla vampire may enter combat with any
/// Camarilla vampire controlled by another Methuselah as a Ⓓ action. Any
/// vampire may burn this card as a Ⓓ action. Camarilla vampires get -1
/// stealth when attempting that action." (1 blood.) No stealth printed. Its
/// two actions are not cross-restrictive (LSJ 20100909); a ready combat
/// target (rules-qa 85.6); sects read as each action is declared.
pub static COVENANT_OF_BLOOD: CardDef = CardDef {
    name: "Covenant of Blood",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            NON_CAMARILLA,
            Requirement::ActorCapacityAtLeast(8),
        ],
        None,
        &[Effect::DeclareAction(ActionKind::Card), Effect::PutInPlay],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                    Requirement::TargetSect(Sect::Camarilla),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorVampire, NON_CAMARILLA],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::StealthForSect {
                    sect: Sect::Camarilla,
                    n: -1,
                    except: false,
                },
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready, non-anarch, titled vampire. This
/// vampire becomes Anarch. If he or she had a city title, put this card on
/// him or her as a title card to represent the title of baron of the same
/// city. Minions without titles cannot block this action." A city title:
/// prince, baron or archbishop (advanced rules §5.8.3); none, the card to
/// the ash heap, the old title dormant off-sect. Vlad Tepes plays it as
/// the prince of any city, a made-up one or one held in play (PIB
/// 20150306).
pub static ANARCH_SECESSION: CardDef = CardDef {
    name: "Anarch Secession",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[
                Sect::Camarilla,
                Sect::Sabbat,
                Sect::Independent,
                Sect::Laibon,
            ]),
            Requirement::ActorTitleIn(&[TitleClass::Any]),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::DeclaredActionLayer(Modifier::CannotBlockUntitled),
            Effect::ActorBecomesSect(Sect::Anarch),
            Effect::BaronOfActorCity,
        ],
    )],
    ..CARD
};

const DISTANT_FRIEND_PLAY: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::TargetVampire]),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutInPlay,
        Effect::ChooseTarget,
        Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
    ],
);

/// A Distant Friend burn: the chosen vampire's votes and ballots.
const fn distant_friend_burn(
    requires: &'static [Requirement],
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerReferendumCard),
        ..mode_of(&[Window::Referendum], Actor::Controller, requires, effects)
    }
}

/// "+1 stealth action. [dom][pre] Ⓓ Choose a vampire and put this card in
/// play. If this action is successful, unlock the acting vampire at the end
/// of the turn. You may burn this card during a referendum to change the
/// votes and ballots of the chosen vampire to votes and ballots of your
/// choice. [DOM][PRE] As above, and you can force the chosen vampire to
/// cast his or her votes and ballots when you burn this card." Not under an
/// automatic pass (PIB 20150105, LSJ 19980107: no polling); a change
/// compels no cast (RTR 19991001), the superior's may; the chosen vampire
/// gone, a legal no-op (rules-qa 17.4, as Baleful Doll's LSJ 20011105).
pub static DISTANT_FRIEND: CardDef = CardDef {
    name: "Distant Friend",
    modes: &[DISTANT_FRIEND_PLAY, DISTANT_FRIEND_PLAY],
    abilities: &[
        distant_friend_burn(
            &[Requirement::AnyPollingStep],
            &[Effect::ChangeChosenVotes(true), Effect::BurnSelf],
        ),
        distant_friend_burn(
            &[Requirement::AnyPollingStep],
            &[Effect::ChangeChosenVotes(false), Effect::BurnSelf],
        ),
        distant_friend_burn(
            &[Requirement::AnyPollingStep, Requirement::CardMode(1)],
            &[Effect::CastChosenVotes(true), Effect::BurnSelf],
        ),
        distant_friend_burn(
            &[Requirement::AnyPollingStep, Requirement::CardMode(1)],
            &[Effect::CastChosenVotes(false), Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [ser] Ⓓ Steal 1 blood or life (becoming blood) from
/// a ready minion. [SER] Ⓓ Put this card on a ready minion. During the
/// attached minion's unlock phase, they burn 1 blood or life. If they
/// cannot, they go to torpor. Burn this card after this acting minion
/// enters combat or leaves the ready region. A minion can have only one
/// Consignment to Duat." (1 blood.) [ser] at a vampire with no blood too
/// (RTR 20010711); an ally burned so, burned by a Ⓓ action (ANK 20220507).
pub static CONSIGNMENT_TO_DUAT: CardDef = CardDef {
    name: "Consignment to Duat",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetWithout(Holding::Named("Consignment to Duat")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
            ],
        ),
    ],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::HostBurnsBloodOrLifeElseTorpor(1)],
        },
        Rider {
            hook: Hook::ByEntersCombat,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::ByLeavesReady,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

const MIND_OF_A_KILLER_TARGET: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::ActorReady]);

/// "+1 stealth action. [dem] Ⓓ Put this card on a ready minion. The
/// attached minion gets +1 strength. Burn this card after a combat
/// involving them ends. During their discard phase, burn this card, and
/// their controller must inflict 2 unpreventable environmental damage on
/// another ready minion they control. [DEM] As above, and lock the attached
/// minion after this card is burned." Their discard phase: the attached
/// minion's controller's; the damage out of combat, none with no other
/// ready minion; [DEM]'s lock after any burn of the card, another card's
/// too (Cleansing Ritual; owner, 2026-11-19).
pub static MIND_OF_A_KILLER: CardDef = CardDef {
    name: "Mind of a Killer",
    modes: &[
        action_at(
            &[],
            MIND_OF_A_KILLER_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                strength_on_bearer(1),
            ],
        ),
        action_at(
            &[],
            MIND_OF_A_KILLER_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                strength_on_bearer(1),
                Effect::BurnedLocksBearer,
            ],
        ),
    ],
    riders: &[
        Rider {
            hook: Hook::HostCombatEnded,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::DiscardPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf, Effect::OtherReadyMinionDamaged(2)],
        },
    ],
    ..CARD
};

/// "Requires a ready Sabbat vampire. +1 stealth action. Ⓓ Choose one or more
/// bishops. Each of the chosen bishops loses his or her title and takes 2
/// unpreventable damage. The controllers of the chosen bishops may attempt
/// to block in addition to the normally eligible blockers." Any
/// Methuselah's bishops, torpid too; directed at each chosen bishop's
/// controller (rules-digest D19); a bishop no longer one at resolution
/// spared.
pub static INQUISITION: CardDef = CardDef {
    name: "Inquisition",
    modes: &[ModeDef {
        terms: Some(Terms::MinionPicks {
            filter: &[
                Requirement::TargetVampire,
                Requirement::TargetTitleIn(&[TitleClass::Bishop]),
            ],
            min: 1,
            max: u8::MAX,
        }),
        ..action_at(
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                // The damage first: the title lost, no pick would still
                // qualify as a bishop.
                Effect::DamagePicks(2),
                Effect::PicksLoseTitle,
            ],
        )
    }],
    ..CARD
};

const LIFELESS_TONGUES_PLAY: ModeDef = ModeDef {
    terms: Some(Terms::AnyAshPick(AshPick::Vampire)),
    ..action_at(
        &[Requirement::AshPickInAnyAsh(AshPick::Vampire)],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::RemoveAshPick,
            Effect::PutInPlay,
            Effect::ChooseActor,
            Effect::AshPickSeatTakesCard,
        ],
    )
};

/// "+1 stealth action. [nec] Ⓓ Remove a vampire in any Methuselah's ash heap
/// from the game and put this card in play under the control of that
/// Methuselah. During this acting vampire's unlock phase, this acting
/// vampire's controller can look at the hand of this Methuselah. Any minion
/// can burn this card as a +1 stealth action. [NEC] As above, but during
/// any unlock phase." Undirected, as any ash heap pick (Emergency Rations:
/// LSJ 20010627, ANK 20180202); a created vampire is no vampire there (LSJ
/// 20020115); the look the acting vampire's controller's while it is in
/// play (`Actor::ChosenController`), once each unlock phase.
pub static LIFELESS_TONGUES: CardDef = CardDef {
    name: "Lifeless Tongues",
    modes: &[LIFELESS_TONGUES_PLAY, LIFELESS_TONGUES_PLAY],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::ChosenController,
                &[Requirement::CardMode(0), Requirement::OwnTurn],
                &[Effect::PeekCardControllersHand],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::ChosenController,
                &[Requirement::CardMode(1)],
                &[Effect::PeekCardControllersHand],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth political action. Choose a political action card in another
/// Methuselah's ash heap, and call the referendum listed on the chosen card
/// (this Ravnos must meet the requirements of that political action, if
/// any) and remove the chosen card from the game. This vampire gets +3
/// votes in this referendum." (Ravnos.) Named as announced; one that cannot
/// be played any more not chosen (LSJ 20050308); its requirements not the
/// action's (LSJ 20100725); its +1 vote not given, another political
/// action card may be burned for one (LSJ 20080219); Delaying Tactics
/// returns nothing (LSJ 20100527); its cost not paid (not played).
pub static BUJO: CardDef = CardDef {
    name: "Bujo",
    modes: &[ModeDef {
        terms: Some(Terms::OthersAshReferendum),
        ..action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::ActingVotesInReferendum(3),
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready Sabbat vampire. Put this card on
/// the acting vampire and move one blood from the blood bank to this
/// vampire. This Sabbat vampire is Black Hand. A vampire can have only one
/// Blooding." Black Hand while Sabbat, read live (Cadet's, LSJ 20070322).
pub static BLOODING: CardDef = CardDef {
    name: "Blooding",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorWithout(Holding::Named("Blooding")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ActorGainsBlood(1),
            Effect::Layer(Modifier::HostBlackHandWhileSabbat),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [cel] Ⓓ Bleed. If more than 1 pool is bled with
/// this action, ignore the excess. [CEL] Ⓓ Bleed any Methuselah. If more
/// than 1 pool is bled with this action, ignore the excess." The amount
/// kept, the pool burned capped (Night Moves, LSJ 20030211).
pub static CAT_BURGLARY: CardDef = CardDef {
    name: "Cat Burglary",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::BleedPoolCap(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::BleedPoolCap(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready Black Hand vampire. Unique. Put
/// this card in play. You get +1 hand size. Any vampire with a capacity
/// above 4 may steal this card for his or her controller as a Ⓓ action."
/// The hand size its controller's, the thief's after a steal.
pub static CHRONICLE_OF_THE_LOST_TRIBE: CardDef = CardDef {
    name: "Chronicle of the Lost Tribe",
    modes: &[action_at(
        &[Requirement::ActorBlackHand],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::Layer(Modifier::HandSize(1)),
        ],
    )],
    abilities: &[steal_this(&[
        Requirement::ActorVampire,
        Requirement::ActorCapacityAtLeast(5),
    ])],
    ..CARD
};

/// "+1 stealth action. [tha] Ⓓ Burn 1 blood on a vampire, or do 1
/// unpreventable damage to any ally or retainer. [THA] As above, and the
/// acting vampire gains 1 blood from the blood bank." An ally so burned
/// is a Ⓓ action burning an ally (ANK 20220507).
pub static CRYPTIC_MISSION: CardDef = CardDef {
    name: "Cryptic Mission",
    lines: &[0, 0, 0, 1, 1, 1],
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnpreventableDamageTarget(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Retainer,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
                Effect::ActorGainsBlood(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnpreventableDamageTarget(1),
                Effect::ActorGainsBlood(1),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Retainer,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetRetainerBurnsLife(1),
                Effect::ActorGainsBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [cel] Draw 5 cards. Discard down to your hand size
/// afterward. [CEL] Ⓓ Lock a minion controlled by your predator or prey."
/// Draws what the library holds (LSJ 20060620).
pub static DISTRACTION: CardDef = CardDef {
    name: "Distraction",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DrawThenDiscardDown(5),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::ControlledByPredatorOrPrey],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [dom] Ⓓ Steal equipment from an ally. [DOM] Ⓓ
/// Steal equipment from a younger vampire." Not with none to take (RTR
/// 19980928); never one's own (rules-digest D12).
pub static MESMERIZE: CardDef = CardDef {
    name: "Mesmerize",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::NotControlled,
                    Requirement::TargetOnAlly,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::NotControlled,
                    Requirement::TargetOnVampire,
                    Requirement::TargetOnAllyOrYounger,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "[dem] Ⓓ Put this card on a vampire. The attached vampire cannot play
/// cards requiring Disciplines. Vampires can burn this card as a +1
/// stealth action. [DEM] As above, and the attached vampire gets -1
/// capacity (to a minimum of 1)." Any vampire, torpid too; the cards
/// played using a Discipline (rules-digest D29).
pub static MIND_OF_A_CHILD: CardDef = CardDef {
    name: "Mind of a Child",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerCannotPlayDisciplines),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerCannotPlayDisciplines),
                Effect::Layer(Modifier::HostCapacityDown(1)),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Requires a ready Black Hand vampire. Ⓓ Bleed at +1 bleed. If more than
/// 2 pool is bled with this action, ignore the excess. If the Methuselah
/// you are bleeding controls a ready Sabbat vampire, this action is at +1
/// stealth." The stealth read live on the bleed's target; the pool burned
/// capped, the amount kept (Night Moves, LSJ 20030211).
pub static BLOODWORK: CardDef = CardDef {
    name: "Bloodwork",
    modes: &[action_at(
        &[Requirement::ActorBlackHand],
        None,
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            bleed(1, false),
            Effect::BleedPoolCap(2),
            Effect::If {
                on: On::Acting,
                requires: &[Requirement::BleedTargetControlsReadySect(Sect::Sabbat)],
                then: &Effect::AddStealth(1),
            },
        ],
    )],
    ..CARD
};

/// "Requires a ready vampire. Unique. Ⓓ Put this card on a younger ready
/// vampire. You still control this card. This vampire cannot block
/// undirected actions. Directed actions cost this vampire an additional
/// blood." Kuta's toll; the card its player's: unique, copies controlled
/// by different players contest (`library_rivals`).
pub static KAYMAKLI_BARRIER: CardDef = CardDef {
    name: "Kaymakli Barrier",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::ActorReady,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StillYours,
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostCannotBlockUndirected),
            Effect::Layer(Modifier::HostDirectedToll(1)),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready Seraph. Unique. Ⓓ Put this card on
/// a younger ready vampire. You still control this card. During your
/// unlock phase, you may look at this vampire's controller's hand. This
/// vampire can burn this card as a Ⓓ action." The burn option with no
/// ready Seraph, torpid ones not counting (LSJ 20091203, ANK 20240610),
/// whatever copy is in play (LSJ 20100203-2); the look once a phase.
pub static DEEP_COVER_AGENT: CardDef = CardDef {
    name: "Deep Cover Agent",
    modes: &[action_at(
        &[Requirement::ActorSeraph],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::ActorReady,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::StillYours,
            Effect::PutOnTarget,
        ],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::Controller,
                &[Requirement::OwnTurn],
                &[Effect::PeekHostControllersHand],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Choose a clan and put this card on the acting
/// vampire. This vampire is considered to be of the chosen clan instead of
/// his or her original clan (if any). This vampire can burn this card as
/// an action." (2 blood.) Slave status and sect kept (LSJ 20030511, RTR
/// 20201130); back to the underlying clan as it leaves (ANK 20200415); the
/// latest clan override governing (LSJ 20021209); a clan's title idle off
/// it (LSJ 20060904).
pub static CLAN_IMPERSONATION: CardDef = CardDef {
    name: "Clan Impersonation",
    modes: &[ModeDef {
        terms: Some(Terms::Clan),
        ..action_at(
            &[Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::ActorClanFromTerms,
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Ⓓ Choose a Methuselah. That Methuselah
/// selects all but one of the cards in his or her hand and shows them to
/// you. [AUS] As above, but all Methuselahs are chosen." The Methuselah
/// chosen as declared, the hidden card as it resolves (D1); [AUS]
/// directed at every other one (rules-qa 80.35's reading); a hand of one
/// shows nothing; a look, no open hand.
pub static CELESTIAL_HARMONY: CardDef = CardDef {
    name: "Celestial Harmony",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ShowHandButOne { every: false },
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ShowHandButOne { every: true },
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Ⓓ Move an uncontrolled minion from your prey's uncontrolled
/// region to the bottom of his or her crypt. Move all of the blood on that
/// card to your prey's blood pool. [OBF] As above, but move one blood from
/// the card to the acting vampire." (3 blood.) The card named by position
/// as played (D1), directed at the prey; the cards on it burned (SFC
/// 19960919); merged, both crypt cards, the advanced lowest (LSJ
/// 20030422); a created vampire burned (LSJ 20041201-2).
pub static MEMORYS_FADING_GLIMPSE: CardDef = CardDef {
    name: "Memory's Fading Glimpse",
    modes: &[
        ModeDef {
            terms: Some(Terms::PreySlot),
            ..action_at(
                &[Requirement::PreyHasUncontrolled],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::UncontrolledToCryptBottom { to_actor: 0 },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::PreySlot),
            ..action_at(
                &[Requirement::PreyHasUncontrolled],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::UncontrolledToCryptBottom { to_actor: 1 },
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Add 2 blood to a younger Banu Haqim in your
/// uncontrolled region." (Banu Haqim.) Younger than the acting vampire,
/// by capacity (rules-digest D30); over capacity too (rules-qa 28.3).
pub static KHABAR_LOYALTY: CardDef = CardDef {
    name: "Khabar: Loyalty",
    modes: &[uncontrolled_blood!(
        &[Requirement::TargetClan("Banu Haqim"), Requirement::Younger],
        2
    )],
    ..CARD
};

/// "[ser] Ⓓ Steal a retainer controlled by another vampire. [SER] Ⓓ Steal
/// an ally controlled by another Methuselah." (1 blood.) Far Mastery's
/// steals at 0 stealth; the requirements of the stolen card not applied
/// (TOM 19960226-1).
pub static LURE_OF_THE_SERPENT: CardDef = CardDef {
    name: "Lure of the Serpent",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetOnVampire,
                    Requirement::NotHost,
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::StealTargetCard,
                ],
            )
        },
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::NotControlled, Requirement::TargetAlly],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealTargetAlly,
            ],
        ),
    ],
    ..CARD
};

/// "[aus][dem] Ⓓ Bleed with +2 bleed. [AUS][DEM] Ⓓ Put this card on a ready
/// minion controlled by your prey. Not usable if a Madman's Quill is
/// already on any minion controlled by your prey. Vampires with
/// Dementation [dem] get +1 bleed against the attached minion's controller.
/// Vampires can burn this card as an action that costs 2 blood." (1
/// blood.) Any Methuselah's vampire with Dementation, read live; the burn
/// directed at the card's controller when another's (rules-qa 6.8), its
/// cost paid as it resolves (rules-digest D20).
pub static MADMANS_QUILL: CardDef = CardDef {
    name: "Madman's Quill",
    modes: &[
        bleed_action!(2),
        action_at(
            &[Requirement::PreyMinionsWithout(Holding::Named(
                "Madman's Quill",
            ))],
            target(
                TargetKind::Minion,
                &[Requirement::ControlledByPrey, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::VampiresBleedAgainstHostController {
                    n: 1,
                    who: Bearer::Discipline("dem"),
                }),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(2)],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::PayBlood(2),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "[ser] Ⓓ Put this card on a vampire controlled by your prey. Any minion
/// in combat with that vampire gets +1 strength and gets one optional press
/// to continue combat. The vampire with this card may burn this card as an
/// action. [SER] As above, but opposing minions get +2 strength." (1
/// blood.) Any minion, allies too; the press once each combat with it.
pub static MARK_OF_DAMNATION: CardDef = CardDef {
    name: "Mark of Damnation",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ControlledByPrey],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearersOpponents {
                    strength: 1,
                    continue_presses: 1,
                }),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ControlledByPrey],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearersOpponents {
                    strength: 2,
                    continue_presses: 1,
                }),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "[chi] Put this card in play. Minions you control inflict +1 damage with
/// weapons each strike. Any minion can burn this card as a Ⓓ action. [CHI]
/// As above, but they inflict +2 damage each strike." (2 blood.) Copies
/// stack (LSJ 20020904); none on a strike dealing none (RTR 19960221), of
/// the strike's kind (RTR 19970630, TOM 19960225).
pub static MASS_REALITY: CardDef = CardDef {
    name: "Mass Reality",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutInPlay,
                Effect::Layer(Modifier::ControllersWeaponStrikeDamage(1)),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutInPlay,
                Effect::Layer(Modifier::ControllersWeaponStrikeDamage(2)),
            ],
        ),
    ],
    abilities: &[BURN_ACTION],
    ..CARD
};

/// "[for] Prevent 1 non-aggravated damage. [for][obf] This vampire treats
/// all aggravated damage as normal damage for the remainder of combat.
/// [FOR][obf] +1 stealth action. Put this card on this acting vampire. The
/// vampire with this card treats aggravated damage done in combat as normal
/// damage. Burn this card if the vampire goes to torpor." [for] never on
/// aggravated damage, even treated as normal (LSJ 20040812-2, PIB
/// 20130327), nor with none to prevent (LSJ 20001114).
pub static ELEMENTAL_STOICISM: CardDef = CardDef {
    name: "Elemental Stoicism",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::NonAggravatedDamagePending],
            &[Effect::PreventNonAggravated(1)],
        ),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AggravatedAsNormalThisCombat],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::AggravatedAsNormalInCombat,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[chi] [ACTION] +1 stealth action. Ⓓ Put this card on a ready minion;
/// you still control this card. Burn this card to reduce the attached
/// minion's stealth to 0. (The attached minion can still increase their
/// stealth.) [CHI] [REACTION] Reduce the acting minion's stealth to 0. (The
/// minion can still increase their stealth.)" (1 blood.) Any time in the
/// action, no attempt needed (LSJ 20020612); a fixed reduction of the
/// stealth then (LSJ 20021211, RTR 20030519); the burn with the impulse
/// (ANK 20200607).
pub static DRABA: CardDef = CardDef {
    name: "Draba",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::StillYours,
            ],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[],
            &[Effect::ReduceStealthToZero],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::Controller,
        &[Requirement::ActingIsHost],
        &[Effect::BurnSelf, Effect::ReduceStealthToZero],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a vampire with capacity 5 or less. Put this
/// card on this vampire. This vampire gets +1 intercept and does not lock
/// for blocking a vampire the same age or younger. Any vampire can burn
/// this card as a Ⓓ action; Ministries get -1 stealth during that action."
/// (2 blood.) Ages by capacity, read as the block succeeds (rules-digest
/// D30).
pub static ATONEMENT: CardDef = CardDef {
    name: "Atonement",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorCapacityAtMost(5),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            BEARER_INTERCEPT,
            Effect::Layer(Modifier::HostNoLockBlockingNotOlder),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::StealthForClan {
                clan: "Ministry",
                n: -1,
            },
        ],
    )],
    ..CARD
};

const READY_VAMPIRE: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetVampire, Requirement::ActorReady],
);

/// "[obf] Ⓓ Lock a ready vampire. [OBF] Ⓓ Put this card on a ready
/// vampire. The vampire with this card cannot block this acting vampire. He
/// or she may burn this card by burning 2 blood during his or her unlock
/// phase."
pub static BLACKMAIL: CardDef = CardDef {
    name: "Blackmail",
    modes: &[
        action_at(
            &[],
            READY_VAMPIRE,
            &[Effect::DeclareAction(ActionKind::Card), Effect::LockTarget],
        ),
        action_at(
            &[],
            READY_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostCannotBlockBy),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::BurnSelf],
    )],
    ..CARD
};

const BLOOD_CLOTS_PUT: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::NotControlled]),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnTarget,
        Effect::Layer(Modifier::HostCannotGainBlood),
    ],
);

/// "+1 stealth action. [qui] Ⓓ Put this card on a minion controlled by
/// another Methuselah. The attached minion cannot gain blood or life
/// (instead, any blood or life this minion would gain goes to the blood
/// bank). Any minion can burn this card as an action. [QUI] As above, and
/// burning this card also burns 1 blood or life from the attached minion."
/// (1 blood.) Any gain, a steal too (ANK 20221019-2); the burn no stealth.
pub static BLOOD_CLOTS: CardDef = CardDef {
    name: "Blood Clots",
    modes: &[BLOOD_CLOTS_PUT, BLOOD_CLOTS_PUT],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(0)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnedCardHostLosesBloodOrLife(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

const CONDEMN_LOCK: ModeDef = action_at(
    &[],
    target(
        TargetKind::Minion,
        &[Requirement::TargetVampire, Requirement::Younger],
    ),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::LockTarget,
    ],
);

const READY_MINION: Option<TargetSpec> = target(TargetKind::Minion, &[Requirement::ActorReady]);

const BETRAYED_PUT: ModeDef = action_at(
    &[Requirement::ActorInfernal],
    READY_MINION,
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnTarget,
        Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
        Effect::Layer(Modifier::HostBleedTollBloodOnly(1)),
    ],
);

/// "+1 stealth action. Condemnation. [ser] Ⓓ Lock a younger vampire. [dai]
/// Requires an infernal vampire. Ⓓ Put this card on a ready minion. Bleed
/// actions cost the attached minion +1 blood (allies cannot pay blood
/// costs). Burn all other condemnation cards on this minion. [DAI] As
/// [dai] above, and the attached minion's controller burns the top card of
/// their library during their unlock phase." The mode played's Discipline
/// (LSJ 20011204-3).
pub static CONDEMNATION_BETRAYED: CardDef = CardDef {
    name: "Condemnation: Betrayed",
    modes: &[CONDEMN_LOCK, BETRAYED_PUT, BETRAYED_PUT],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(2)],
        effects: &[Effect::HostControllerBurnsLibraryTop(1)],
    }],
    ..CARD
};

const DOOMED_PUT: ModeDef = action_at(
    &[Requirement::ActorInfernal],
    READY_MINION,
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnTarget,
        Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
        Effect::Layer(Modifier::Bearer {
            stat: Stat::Stealth,
            n: -1,
            during: &[],
            who: Bearer::Any,
        }),
    ],
);

/// "+1 stealth action. Condemnation. [obf] Ⓓ Lock a younger vampire. [dai]
/// Requires an infernal vampire. Ⓓ Put this card on a ready minion. The
/// attached minion gets -1 stealth. Burn all other condemnation cards on
/// this minion. [DAI] As [dai] above, and if the attached minion is
/// blocked, their controller burns 1 pool before block resolution." The
/// block's effects first (ANK 20220116).
pub static CONDEMNATION_DOOMED: CardDef = CardDef {
    name: "Condemnation: Doomed",
    modes: &[CONDEMN_LOCK, DOOMED_PUT, DOOMED_PUT],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[Requirement::CardMode(2)],
        effects: &[Effect::HostControllerBurnsPool(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Condemnation. [pre] Ⓓ Lock a younger vampire. [dai]
/// Requires an infernal vampire. Ⓓ Put this card on a ready minion. The
/// attached minion gets -1 strength. Burn all other condemnation cards on
/// this minion. [DAI] As [dai] above, and the attached minion cannot press
/// in combat."
pub static CONDEMNATION_LANGUID: CardDef = CardDef {
    name: "Condemnation: Languid",
    modes: &[
        CONDEMN_LOCK,
        action_at(
            &[Requirement::ActorInfernal],
            READY_MINION,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
                strength_on_bearer(-1),
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            READY_MINION,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::BurnOthersLabeledOnTarget(Label::Condemnation),
                strength_on_bearer(-1),
                Effect::Layer(Modifier::HostCannotPress),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put 1 corruption counter on a minion controlled by
/// your prey. If the number of your corruption counters on the minion
/// equals or exceeds their capacity or cost, you can burn those counters to
/// steal the target minion." (Ministry.) React with Conviction cancels it
/// whole (LSJ 20070222-1).
pub static CORRUPTION: CardDef = CardDef {
    name: "Corruption",
    modes: &[action_at(
        &[],
        target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::CorruptTargetMayStealAtCapacity,
        ],
    )],
    ..CARD
};

const DAEMONIC_PICK: AshPick = AshPick::OthersMinionBurnedSinceYourLastTurn;

/// "[nec] Choose a minion that was controlled by another Methuselah who has
/// been burned since your last turn. Move the chosen minion from their
/// owner's ash heap to your ready region with 1 blood or life, and lock
/// them. [NEC] As above, but do not lock the chosen minion." (2 blood.)
/// Since your last turn's end (LSJ 20020429); undirected (LSJ 20010627);
/// requirements ignored, an ally its inferior version (LSJ 20100204).
pub static DAEMONIC_POSSESSION: CardDef = CardDef {
    name: "Daemonic Possession",
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshPick(DAEMONIC_PICK)),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(DAEMONIC_PICK)],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AshPickToReady { lock: true },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshPick(DAEMONIC_PICK)),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(DAEMONIC_PICK)],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AshPickToReady { lock: false },
                ],
            )
        },
    ],
    ..CARD
};

const OSIRIS_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::TargetInTorpor,
        Requirement::TargetTitleIn(&[TitleClass::Any]),
    ],
);

/// "[ser] Ⓓ Burn a titled vampire in torpor (this is not diablerie). Each
/// ready vampire of the same clan as the titled vampire burns 1 blood.
/// [SER] As above, and the titled vampire's controller burns 1 pool." (1
/// blood.) Fizzles once it left torpor (ANK 20210124).
pub static DISMEMBERMENT_OF_OSIRIS: CardDef = CardDef {
    name: "Dismemberment of Osiris",
    modes: &[
        action_at(
            &[],
            OSIRIS_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::ReadyOfTargetClanBurnBlood(1),
                Effect::BurnTargetMinion,
            ],
        ),
        action_at(
            &[],
            OSIRIS_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::ReadyOfTargetClanBurnBlood(1),
                Effect::TargetControllerBurnsPool(1),
                Effect::BurnTargetMinion,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [ser] Ⓓ Only usable if your prey has the Edge. Your
/// prey burns 1 pool and burns the Edge. [SER] Put this card in play. If
/// your predator would get the Edge for successfully bleeding you, instead
/// you get the Edge. Any minion can burn this card as a Ⓓ action."
pub static EDGE_VITIATION: CardDef = CardDef {
    name: "Edge Vitiation",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Seat,
                &[Requirement::TargetPrey, Requirement::TargetSeatHasEdge],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetSeatBurnsPool(1),
                Effect::TargetSeatBurnsEdge,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::Layer(Modifier::TakesPredatorBleedEdge),
            ],
        ),
    ],
    abilities: &[burn_this_by(&[])],
    ..CARD
};

const EROSION_PUT: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::NotControlled]),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnTarget,
        Effect::Layer(Modifier::HostBaseStrength(0)),
        Effect::Layer(Modifier::HostNoMeleeWeapons),
    ],
);

/// "+1 stealth action. [qui] Ⓓ Put this card on a minion controlled by
/// another Methuselah. The attached minion gets a strength of 0 and cannot
/// use melee weapons. They can burn this card as a +1 stealth action.
/// [QUI] As above, but the action to burn this card does not get +1
/// stealth." (1 blood.) The base reset, modifiers on top (LSJ
/// 19971211-2).
pub static EROSION: CardDef = CardDef {
    name: "Erosion",
    modes: &[EROSION_PUT, EROSION_PUT],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[Requirement::CardMode(0)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::BurnSource,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[Requirement::CardMode(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "[ani][obf] Ⓓ Choose any Methuselah. The chosen Methuselah discards 1
/// card at random from his or her hand. [ANI][OBF] As above, and burns the
/// top 4 cards of his or her library as well." Discard, burn, then replace
/// (ANK 20180725).
pub static FELINE_SABOTEUR: CardDef = CardDef {
    name: "Feline Saboteur",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetSeatDiscardsAtRandomBurnsTop { n: 1, burn: 0 },
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetSeatDiscardsAtRandomBurnsTop { n: 1, burn: 4 },
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Move a retainer, an equipment or 1 blood from a younger vampire
/// controlled by another Methuselah to this Ravnos." (Ravnos.)
pub static FLEECING_THE_GAJE: CardDef = CardDef {
    name: "Fleecing the Gaje",
    lines: &[0, 0, 0],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetOnVampire,
                    Requirement::TargetOnAllyOrYounger,
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnVampire,
                    Requirement::TargetOnAllyOrYounger,
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Younger,
                    Requirement::NotControlled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealBloodFromTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [nec] Move a non-unique non-location equipment card
/// from another Methuselah's ash heap to this minion and put 3 pathos
/// counters on that equipment. During your unlock phase, burn 1 pathos
/// counter from that equipment. Remove the equipment from the game if it
/// has no pathos counters. [NEC] As above, but the equipment can be
/// unique." A move, not an equip (LSJ 20060209); burned early, its owner's
/// ash heap.
pub static GRASP_THE_GHOSTLY: CardDef = CardDef {
    name: "Grasp the Ghostly",
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::OthersNonLocationEquipment {
                unique: false,
            })),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(
                    AshPick::OthersNonLocationEquipment { unique: false },
                )],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshEquipmentMovedToActor,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::OthersNonLocationEquipment {
                unique: true,
            })),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(
                    AshPick::OthersNonLocationEquipment { unique: true },
                )],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshEquipmentMovedToActor,
                ],
            )
        },
    ],
    ..CARD
};

/// "+2 stealth action. Put this card on the acting minion and choose a
/// location. If the chosen location is the target of a directed action
/// (and you control the location), this minion can burn 1 blood or burn
/// this card to unlock and attempt to block with +1 intercept." The
/// location chosen is the action's target, directed if another's (rules-qa
/// 35.1); usable only with intercept needed (LSJ 20010611, LSJ 20030912).
pub static GUARD_DUTY: CardDef = CardDef {
    name: "Guard Duty",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[Requirement::TargetCard(CardFilter::Location)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::PutOnActor,
            Effect::RememberTargetCard,
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
                Requirement::DirectedAtChosenCardYouControl,
                Requirement::HostInterceptWouldBeNeeded,
                Requirement::HostBloodAtLeast(1),
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::UnlockHost,
                Effect::AttemptBlock,
                Effect::AddIntercept(1),
            ],
        ),
        mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
                Requirement::DirectedAtChosenCardYouControl,
                Requirement::HostInterceptWouldBeNeeded,
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::BurnSelf,
                Effect::UnlockHost,
                Effect::AttemptBlock,
                Effect::AddIntercept(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [nec] Put this card on a location you control. You
/// can burn this card to have an action directed at the attached location
/// fail. A location can have only one Haunt. [NEC] Ⓓ Burn a location that
/// does not require Giovanni to play." (1 blood.) Directed at the
/// location's controller (LSJ 20090324); not once a block is attempted (ANK
/// 20260316).
pub static HAUNT: CardDef = CardDef {
    name: "Haunt",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::Controlled,
                    Requirement::TargetCardWithout("Haunt"),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::TargetCard(CardFilter::NotClan("Giovanni")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Controller,
        &[
            Requirement::DirectedAtCardItIsOn,
            Requirement::NoBlockAttempt,
        ],
        &[Effect::BurnSelf, Effect::ActionFails],
    )],
    ..CARD
};

/// "+1 stealth action. [nec] Ⓓ Lock a ready minion. [NEC] As above, and
/// burn 1 blood or life from the target minion." Not damage (TOM
/// 19951212-2); an ally burned is this action's burn (ANK 20220507).
pub static JAR_THE_SOUL: CardDef = CardDef {
    name: "Jar the Soul",
    modes: &[
        action_at(
            &[],
            READY_MINION,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[],
            READY_MINION,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
                Effect::TargetBurnLife(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Ⓓ Choose any minion; the chosen minion cannot block
/// Nosferatu until the end of the turn." (1 blood; Nosferatu.) Any minion,
/// one's own undirected (D12); the clan Nosferatu, the acting vampire's
/// read at each attempt.
pub static DESTRUCTIVE_SECRETS: CardDef = CardDef {
    name: "Destructive Secrets",
    modes: &[action_at(
        &[],
        target(TargetKind::Minion, &[]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TargetCannotBlockClanThisTurn("Nosferatu"),
        ],
    )],
    ..CARD
};

/// "Requires a ready justicar or Inner Circle member. +1 stealth action.
/// Put this card in play. As a Ⓓ action, any Camarilla vampire may enter
/// combat with any Non-Camarilla vampire controlled by another Methuselah.
/// Any vampire may burn this card as a Ⓓ action; Non-Camarilla vampires
/// get -1 stealth when attempting that action." (1 blood.) Covenant of
/// Blood's mirror (rules-qa 125.57): the actions not cross-restrictive, a
/// ready combat target (85.6), sects read as each is declared; the combat
/// action one requiring a Camarilla vampire (LSJ 20080604).
pub static IMPERIAL_DECREE: CardDef = CardDef {
    name: "Imperial Decree",
    modes: &[action_at(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                    Requirement::TargetSectNot(Sect::Camarilla),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorSectIn(&[Sect::Camarilla]),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::StealthForSect {
                    sect: Sect::Camarilla,
                    n: -1,
                    except: true,
                },
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "[pro] Put this card on the acting vampire. The vampire with this card
/// may burn 1 blood to unlock at the end of any Methuselah's turn. Any
/// vampire can burn this card as a Ⓓ action. [PRO] As above, but this
/// action is at +1 stealth." Every turn's end, its controller's too, a
/// torpid vampire too; the burn needs no Discipline (LSJ 19970924).
pub static CARRION_COFFIN: CardDef = CardDef {
    name: "Carrion Coffin",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnActor],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[VAMPIRES_BURN_THIS],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostMayUnlockForBlood(1)],
    }],
    ..CARD
};

const DEATH_PACT_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetVampire, Requirement::ActorReady],
);

/// "This card is an action card that becomes a retainer card. +1 stealth
/// action. [nec] Ⓓ Put this card on a ready vampire. If that vampire is
/// burned, put this card on the vampire who brought this card into play.
/// This card then represents a wraith retainer with 2 life. Once each
/// combat, the vampire with this retainer may treat one aggravated damage
/// inflicted on him or her as normal. [NEC] As above, but the retainer has
/// 3 life." A retainer only once its first vampire burns (LSJ 20020917),
/// not recruited (LSJ 20001130); one point per copy (LSJ 20020918), in
/// combat only (LSJ 20100527), still aggravated for every other reader (RTR
/// 20111202).
pub static DEATH_PACT: CardDef = CardDef {
    name: "Death Pact",
    modes: &[
        action_at(
            &[],
            DEATH_PACT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
            ],
        ),
        action_at(
            &[],
            DEATH_PACT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::CardBecameRetainer],
            &[Effect::AggravatedPointsAsNormal(1)],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::BearerBurned,
            scope: RiderScope::Every,
            requires: &[Requirement::CardMode(0)],
            effects: &[Effect::BecomesRetainerOnBy {
                life: 2,
                subtype: Label::Wraith,
                layers: &[],
            }],
        },
        Rider {
            hook: Hook::BearerBurned,
            scope: RiderScope::Every,
            requires: &[Requirement::CardMode(1)],
            effects: &[Effect::BecomesRetainerOnBy {
                life: 3,
                subtype: Label::Wraith,
                layers: &[],
            }],
        },
    ],
    ..CARD
};

/// "Requires a ready prince or justicar. +1 stealth action. Put this card
/// in play. Any vampire may take a Ⓓ action to enter combat with any Brujah
/// controlled by another Methuselah. Any Methuselah may burn this card by
/// burning a Brujah he or she controls during his or her minion phase. Only
/// one Death to the Brujah! card may be played during a game." (1 blood.)
/// The combat Covenant of Blood's (rules-qa 125.57), at a ready Brujah
/// (85.6); the burn no action, any time in one's own minion phase, a torpid
/// Brujah too (D28); only one a game, any Methuselah's play (D27).
pub static JUDGMENT_DEATH_TO_THE_BRUJAH: CardDef = CardDef {
    name: "Judgment: Death to the Brujah!",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR, Requirement::NotPlayedThisGame],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Brujah"),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorVampire],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Brujah"),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Methuselah,
                &[Requirement::OwnMinionPhase],
                &[Effect::BurnTargetMinion, Effect::BurnSelf],
            )
        },
    ],
    ..CARD
};

const MASOCHISM_COUNTERS: Effect = Effect::Layer(Modifier::CostSource(CostSource::HostCounters {
    discipline: None,
}));

/// "+1 stealth action. [for] Put this card on the acting vampire. Whenever
/// damage is successfully inflicted on this vampire, put 1 rush counter on
/// this card for each point of damage. Remove rush counters in excess of
/// the vampire's capacity. Whenever this vampire plays a card, you may
/// remove X rush counters from this card to reduce that card's blood cost
/// by X. [FOR] As above, but put an additional rush counter on this card at
/// the end of any round of combat in which this vampire takes damage."
/// Every point landed, in or out of combat (LSJ 20030603), capped live
/// (LSJ 20000208); any card's blood cost, X too (LSJ 20010723), announced
/// as played (LSJ 20070211); [FOR]'s after the presses, a round ended early
/// too (RTR 20030519).
pub static MASOCHISM: CardDef = CardDef {
    name: "Masochism",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::CountersPerDamageTaken),
                MASOCHISM_COUNTERS,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::CountersPerDamageTaken),
                MASOCHISM_COUNTERS,
                Effect::Layer(Modifier::CounterAtRoundEndIfDamaged),
            ],
        ),
    ],
    ..CARD
};
