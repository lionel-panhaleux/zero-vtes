//! Card definitions: `action_nz` shard.

use super::*;

/// "[dom] Ⓓ Bleed with +2 bleed. Allies cannot block this action. [DOM] Ⓓ
/// Put this card on a vampire controlled by your predator. Each time the
/// attached vampire announces an action, they move 1 blood from themselves
/// to this acting vampire. The attached vampire can burn 4 blood during
/// their minion phase to burn this card. Burn this card after this acting
/// vampire leaves the ready region." (2 blood.) A target no longer the
/// predator's by resolution makes the action fizzle (LSJ 20020725).
pub static SLAUGHTERING_THE_HERD: CardDef = CardDef {
    name: "Slaughtering the Herd",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::AlliesCannotBlock,
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ControlledByPredator,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnTarget],
            )
        },
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[
            Requirement::OwnMinionPhase,
            Requirement::HostBloodAtLeast(4),
        ],
        &[Effect::HostBurnBlood(4), Effect::BurnSelf],
    )],
    riders: &[
        Rider {
            hook: Hook::HostAnnouncesAction,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::HostBloodToBy(1)],
        },
        Rider {
            hook: Hook::ByLeavesReady,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "+1 stealth action. Add 2 blood to a Gangrel in your uncontrolled
/// region."
pub static THING: CardDef = CardDef {
    name: "Thing",
    modes: &[uncontrolled_blood!(
        &[Requirement::TargetClan("Gangrel")],
        2
    )],
    ..CARD
};

/// "[obf] This is a +1 stealth action. [pre] The bleed is with +1 bleed.
/// [pro] Put 1 corruption counter on a minion controlled by the target
/// Methuselah if the bleed is successful (for 1 or more)." The minion is
/// chosen at resolution (ANK 20240706, LSJ 20080608); the counter gives no
/// opportunity to steal it (ANK 20200925). Modes: [obf], [pre], [pro], then
/// each larger set of them.
pub static PLATINUM_PROTOCOL: CardDef = CardDef {
    name: "Platinum Protocol, The",
    modes: &[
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
                Effect::IfBleedSuccessful(&[Effect::CorruptMinionOfTarget]),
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
                Effect::AddStealth(1),
                Effect::IfBleedSuccessful(&[Effect::CorruptMinionOfTarget]),
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::CorruptMinionOfTarget]),
            ],
        ),
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::CorruptMinionOfTarget]),
            ],
        ),
    ],
    ..CARD
};

/// "[pot][pre] Ⓓ Bleed with +1 bleed. If this action is blocked, before
/// range is determined during the first round of the resulting combat,
/// this vampire can gain +1 strength that combat. [POT][PRE] As above, but
/// at +2 bleed and this vampire can gain +2 strength."
pub static SHOW_OF_FORCE: CardDef = CardDef {
    name: "Show of Force",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBlocks(BlockRider::StrengthBeforeRange(1)),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::IfBlocks(BlockRider::StrengthBeforeRange(2)),
            ],
        ),
    ],
    ..CARD
};

/// "[obl] Ⓓ Bleed with +1 bleed. If the bleed is successful (for 1 or
/// more), the target Methuselah discards 2 cards of their choice. [OBL] Ⓓ
/// Remove 7 cards in your prey's ash heap from the game to burn 3 of their
/// pool." The cards removed are chosen by the player; there is no order to
/// the ash heap (LSJ 20090710).
pub static SHROUD_OF_DECAY: CardDef = CardDef {
    name: "Shroud of Decay",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::TargetMethuselahDiscards(2)]),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Seat,
                &[Requirement::TargetPrey, Requirement::TargetAshAtLeast(7)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::RemovePreyAshToBurnPool { remove: 7, pool: 3 },
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Burn a location and burn 2 pool from its controller." (Gangrel.)
/// Directed at the location's controller (LSJ 20090324); one's own is
/// undirected.
pub static REWILDING: CardDef = CardDef {
    name: "Rewilding",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[Requirement::TargetCard(CardFilter::Location)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::TargetControllerBurnsPool(2),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "+2 stealth action. [pot] Put this card on this vampire. This vampire
/// gets +1 strength. They cannot play cards named Torn Signpost. A vampire
/// can have only one Preternatural Strength. [POT] As above, but this
/// vampire gets +2 strength." (1 blood.)
pub static PRETERNATURAL_STRENGTH: CardDef = CardDef {
    name: "Preternatural Strength",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Preternatural Strength",
            ))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::PutOnActor,
                strength_on_bearer(1),
                Effect::Layer(Modifier::BearerCannotPlay("Torn Signpost")),
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Preternatural Strength",
            ))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::PutOnActor,
                strength_on_bearer(2),
                Effect::Layer(Modifier::BearerCannotPlay("Torn Signpost")),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [tha] Put this card on this vampire, locked; this
/// vampire takes 1 unpreventable environmental aggravated damage. During
/// your minion phase, this vampire can lock this card to unlock. A vampire
/// can have only one Rutor's Hand. [THA] As above, and this vampire can
/// burn 3 blood to be immune to this aggravated damage." (1 blood.) The
/// card unlocks in its controller's unlock phase like any.
pub static RUTORS_HAND: CardDef = CardDef {
    name: "Rutor's Hand",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Rutor's Hand"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::LockPlayedCard,
                Effect::ActorTakesAggravated {
                    damage: 1,
                    avoid_for: 0,
                },
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Rutor's Hand"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::LockPlayedCard,
                Effect::ActorTakesAggravated {
                    damage: 1,
                    avoid_for: 3,
                },
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        // Not while the vampire is unlocked (rules-qa 48.7).
        &[
            Requirement::OwnMinionPhase,
            Requirement::CardUnlocked,
            Requirement::HostLocked,
        ],
        &[Effect::LockSelf, Effect::UnlockHost],
    )],
    ..CARD
};

/// "[for] [ACTION] +1 stealth action. Add 3 blood or life to a minion, not
/// to exceed their starting life. [for] [COMBAT] Prevent all damage from
/// the opposing minion's strike. [FOR] [COMBAT] Only usable by a ready
/// vampire not involved in the combat involving another minion you
/// control. Prevent all damage to that minion from the opposing minion's
/// strike." (1 blood; Salubri.) Not usable with no damage to prevent (LSJ
/// 20001114).
pub static TOUCH_OF_VALEREN: CardDef = CardDef {
    name: "Touch of Valeren",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTargetToStart(3),
            ],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Combatant,
            &[Requirement::StrikeDamagePending],
            &[Effect::PreventStrikeDamage],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::OwnOutOfCombat,
            &[Requirement::StrikeDamagePending],
            &[Effect::PreventStrikeDamage],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [aus] Ⓓ Look at your prey's hand and discard one
/// card of your choice from it. [AUS] Put this card in play. Your prey
/// plays with an open hand. Any minion can burn this card as a Ⓓ action."
/// (1 blood.) The replacement is not seen (LSJ 20100119, PIB 20121031).
pub static REVELATIONS: CardDef = CardDef {
    name: "Revelations",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DiscardFromTargetHand,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::Layer(Modifier::PreyOpenHand),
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

/// "+1 stealth action. Unique. Put this card in play with 1 counter. Hecata
/// you control can add 1 counter to this card as a +1 stealth action.
/// During your unlock phase, you can burn this card to move a vampire
/// controlled by your predator or prey with capacity less than X to their
/// owner's uncontrolled region, where X is the number of counters on this
/// card. Vampires can burn this card as a Ⓓ action." (Hecata.) The move is
/// Banishment's: blood kept as counters, the cards on it with it.
pub static PIT_OF_CONTEMPLATION: CardDef = CardDef {
    name: "Pit of Contemplation",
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
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AddCounter(1),
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ControlledByPredatorOrPrey,
                    Requirement::TargetCapacityBelowCounters,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::TargetToUncontrolled, Effect::BurnSelf],
            )
        },
        VAMPIRES_BURN_THIS,
    ],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +2 bleed. [DOM] Ⓓ Put this card on a younger vampire
/// and lock them; you still control this card. The attached vampire does
/// not unlock as normal. During your next minion phase, burn this card to
/// unlock the attached vampire and take control of them until the end of
/// your turn." (2 blood.) Playable on a locked vampire (PIB 20150412); the
/// control taken at any point of that minion phase (LSJ 20001201), which
/// cannot end before; the vampire returns at the end of the turn as it is
/// (LSJ 20010119), removed from the game if its Methuselah is ousted (ANK
/// 20181110).
pub static PUPPET_MASTER: CardDef = CardDef {
    name: "Puppet Master",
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
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StillYours,
                Effect::PutOnTarget,
                Effect::LockTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[
            Requirement::OwnMinionPhase,
            Requirement::EnteredBeforeThisTurn,
        ],
        &[
            Effect::TakeControlOfHost,
            Effect::BurnSelf,
            Effect::DueThisMinionPhase,
        ],
    )],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +1 bleed. [DOM] +1 stealth action. Add 2 blood to a
/// younger vampire in your uncontrolled region."
pub static SCOUTING_MISSION: CardDef = CardDef {
    name: "Scouting Mission",
    modes: &[
        bleed_action!(1),
        uncontrolled_blood!(&[Requirement::Younger], 2),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +1 bleed. [PRE] As above, and gain 1 pool if the
/// bleed is successful (for 1 or more)."
pub static SOCIAL_CHARM: CardDef = CardDef {
    name: "Social Charm",
    modes: &[
        bleed_action!(1),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::IfBleedSuccessful(&[Effect::GainPool(1)]),
            ],
        ),
    ],
    ..CARD
};

/// "[pre] Ⓓ Bleed with +2 bleed. [PRE] As above, and if the bleed is
/// successful (for 1 or more), add 1 blood to a vampire in your
/// uncontrolled region." (1 blood.) The vampire is chosen upon declaration
/// (ANK 20240706).
pub static PUBLIC_TRUST: CardDef = CardDef {
    name: "Public Trust",
    modes: &[
        bleed_action!(2),
        action_at(
            &[],
            target(TargetKind::Uncontrolled, &[]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::IfBleedSuccessful(&[Effect::BloodToUncontrolledTarget(1)]),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [for] This vampire gains 2 blood. [FOR] This vampire
/// gains 3 blood."
pub static RESTORATION: CardDef = CardDef {
    name: "Restoration",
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
                Effect::BloodToActing(3),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [obl] Ⓓ Enter combat with a minion. [OBL] As above,
/// and this acting vampire gets 1 optional maneuver during that combat."
pub static UMBROUS_CLUTCH: CardDef = CardDef {
    name: "Umbrous Clutch",
    modes: &[
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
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

/// "[pre] Ⓓ Bleed with +1 bleed. Titled vampires cannot block this action.
/// [PRE] As above, and the target Methuselah locks a ready unlocked minion
/// they control." (2 blood.) The minion is named as the card is played
/// (rules-qa 31.2).
pub static PROPAGANDA: CardDef = CardDef {
    name: "Propaganda",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::TitledCannotBlock,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::ControlledByPrey,
                    Requirement::ActorReady,
                    Requirement::TargetUnlocked,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::TitledCannotBlock,
                Effect::TargetLocksReadyUnlocked,
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Steal 1 blood or life from a minion controlled by your prey".
const TIER_TARGET: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::ControlledByPrey]);

/// "[ani] Ⓓ Steal 1 blood or life from a minion controlled by your prey.
/// [ANI] As above, and put this card on this vampire. This vampire gets +1
/// bleed against your prey. Minions can burn this card as a Ⓓ action. A
/// vampire can have only one Tier of Souls." An ally left with no life is
/// burned. "Your prey": the card's controller's, read live.
pub static TIER_OF_SOULS: CardDef = CardDef {
    name: "Tier of Souls",
    modes: &[
        action_at(
            &[],
            TIER_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealBloodFromTarget(1),
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Tier of Souls"))],
            TIER_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StealBloodFromTarget(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HostBleedAgainstPrey(1)),
            ],
        ),
    ],
    abilities: &[BURN_ACTION],
    ..CARD
};

/// "+1 stealth action. [pre] Ⓓ Put this card on a minion; you still control
/// this card. The attached minion gets -1 stealth. Minions can burn this
/// card as a Ⓓ action. [PRE] As above, and if the attached minion is
/// blocked, they burn 1 blood or life before block resolution." (1 blood;
/// Ravnos.) Any minion: at the player's own, undirected (rules-qa 20.1).
pub static PHANTASMAGORIA: CardDef = CardDef {
    name: "Phantasmagoria",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StillYours,
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StillYours,
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
    ],
    abilities: &[BURN_ACTION],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[Requirement::SuperiorVersion],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile Follower of Set with capacity
/// 5 or more. Put this card in play. It becomes a 1-capacity (non-unique)
/// Follower of Set and must hunt this turn. You can search your library
/// (shuffle afterward), hand, and/or ash heap for a Discipline master card
/// and put it on this new vampire." (1 blood; Ministry, the Followers of
/// Set's V5 name.) No sect printed: its sire's, the acting vampire's
/// (rules-qa 32.6). It is no vampire in the ash heap (LSJ 20020115); moved
/// to the uncontrolled region, it stays a vampire (RTR 19990712).
pub static WATERS_OF_DUAT: CardDef = CardDef {
    name: "Waters of Duat",
    modes: &[action_at(
        &[
            Requirement::ActorCapacityAtLeast(5),
            Requirement::ActorNotSterile,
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

/// "+1 stealth action. Put this card in play with 2 counters. During your
/// unlock phase, you can burn 1 counter from this card. You can burn
/// counters from no more than two Split the Veil cards each unlock phase.
/// If this card has no counters, burn it and move a wraith or zombie ally
/// from your ash heap to your ready region with life equal to its starting
/// life." (Hecata.) The ally: its inferior version, no requirement, X = 0,
/// able to act this turn (LSJ 20100204, 20040518-2, 20100302-1).
pub static SPLIT_THE_VEIL: CardDef = CardDef {
    name: "Split the Veil",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EnterWithCounters(2),
        ],
    )],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[
            Requirement::CountersAtLeast(1),
            Requirement::FewerCopiesUsedThisPhase(2),
        ],
        &[
            Effect::RemoveCounter(1),
            Effect::RaiseAllyWhenEmpty(&[
                CardFilter::HasLabel(crate::library::Label::Wraith),
                CardFilter::HasLabel(crate::library::Label::Zombie),
            ]),
        ],
    )],
    ..CARD
};

/// "+1 stealth hunt action. Remove an ally in any Methuselah's ash heap from
/// the game to gain 3 blood or to gain 2 blood and unlock." (Hecata.) The
/// two gains are two modes; the ally is named as the card is played
/// (rules-qa 32.12). A vampire that must hunt may hunt with it (rules-qa
/// 32.13).
/// Undirected, whoever's ash heap (LSJ 20010627, ANK 20180202); not
/// playable with no ally in any ash heap (ANK 20200420-3); a minion's one
/// special hunt a turn (NRA).
pub static PSYCHOPHAGIA: CardDef = CardDef {
    name: "Psychophagia",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::EatAshAlly {
                        blood: 3,
                        unlock: false,
                    },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::EatAshAlly {
                        blood: 2,
                        unlock: true,
                    },
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Requires a baron. Only one Open War can be played in
/// a game. Put this card in play. Anarchs can enter combat with a minion as
/// a Ⓓ action. Anarchs can burn a location as a Ⓓ action that costs 2
/// pool. Methuselahs can use a master phase action to move 1 counter from
/// their pool to this card. If this card has 4 counters, burn it and gain 4
/// pool." Its two actions are not cross-restrictive: each once a turn per
/// minion (LSJ 20100909); each requires an Anarch (LSJ 20080604); the
/// location burn is directed at its controller (LSJ 20090324). Its
/// controller gains the 4 pool, whoever moves the fourth counter (rules-qa
/// 32.7).
pub static OPEN_WAR: CardDef = CardDef {
    name: "Open War",
    modes: &[action_at(
        &[BARON, Requirement::NotPlayedThisGame],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[
        ModeDef {
            target: COMBAT_TARGET,
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorSectIn(&[Sect::Anarch])],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::PoolAtLeast(2),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayPool(2),
                    Effect::BurnTargetCard,
                ],
            )
        },
        mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::PoolToCounter(1),
                Effect::AtCountersBurnAndGain { at: 4, pool: 4 },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Unique. Requires a titled Sabbat vampire. Put this
/// card in play with 3 counters. Once each action, a Sabbat vampire you
/// control can burn 1 counter from this card to unlock and attempt to block
/// with +1 intercept, even if intercept is not yet needed. If this card has
/// no counters, burn it." (1 pool.) For intercept, an unlocked vampire too
/// (PIB 20150216), one already attempting (ANK 20181122-2); not one that
/// cannot attempt to block the action (LSJ 20010714-2), the prey, predator
/// and target restrictions kept (ANK 20180623); the attempt stands if the
/// unlock leaves the action without a target (LSJ 20090514). Rules-qa 52.8.
pub static UNDER_SIEGE: CardDef = CardDef {
    name: "Under Siege",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorTitleIn(&[TitleClass::Any]),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::EnterWithCounters(3),
        ],
    )],
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::AnyReadyVampire,
            &[
                Requirement::CountersAtLeast(1),
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::CanAttemptBlock,
                Requirement::YouControlThisCard,
            ],
            &[
                Effect::RemoveCounter(1),
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::AddIntercept(1),
                Effect::BurnSelfWithoutCounters,
            ],
        )
    }],
    ..CARD
};

/// "Ⓓ Enter combat with a vampire; at the end of that combat, if the
/// opposing vampire is not ready, you can put this card on this acting
/// vampire. This vampire gets +1 bleed. A vampire can have only one Pillars
/// Fall." (Path of Caine.) Put whenever it can be (rules-qa 54.3).
pub static PILLARS_FALL: CardDef = CardDef {
    name: "Pillars Fall",
    modes: &[action_at(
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
            Effect::EnterCombatWithTarget,
            Effect::PutOnActorIfOpposingNotReadyAfterCombat,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [obl] or [tha] Remove an ally in an ash heap from the
/// game to gain 2 blood or to add 2 life to a zombie ally you control. [OBL]
/// or [THA] As above, but for 3 blood or life." (Path of Death and the
/// Soul.) Each version splits in two (`lines`), for blood or for a
/// zombie ally's life; the ally named as it is played (rules-qa 32.12).
pub static PUTRESCENT_SUSTENANCE: CardDef = CardDef {
    name: "Putrescent Sustenance",
    lines: &[0, 0, 1, 1],
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::EatAshAlly {
                        blood: 2,
                        unlock: false,
                    },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                target(
                    TargetKind::Minion,
                    &[Requirement::Controlled, Requirement::TargetAllyOf(ZOMBIE)],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::EatAshAllyToTarget(2),
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::EatAshAlly {
                        blood: 3,
                        unlock: false,
                    },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshAlly),
            ..action_at(
                &[Requirement::AllyInAnyAsh],
                target(
                    TargetKind::Minion,
                    &[Requirement::Controlled, Requirement::TargetAllyOf(ZOMBIE)],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::EatAshAllyToTarget(3),
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Unique. If this Nosferatu's capacity is 6 or more,
/// he or she unlocks. Put this card in play. Whenever a referendum
/// succeeds, you may lock this card to look at any Methuselah's hand."
/// (Requires a Nosferatu.) Clan and capacity read at resolution; any
/// referendum passing, any Methuselah's, the look in its action's
/// after-resolution window, the hand open to its user until that action
/// ends.
pub static SCHRECKNET: CardDef = CardDef {
    name: "SchreckNET",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::UnlockActorIfClanCapacity {
                clan: Some("Nosferatu"),
                n: 6,
            },
            Effect::PutInPlay,
        ],
    )],
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[]),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::ReferendumPassed],
            &[Effect::LockSelf, Effect::PeekHand],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Requires an infernal vampire. Unique. [dai] Put this
/// card in play. This card can attempt to block an action directed at you
/// (or a card you control) and is considered a 9-capacity infernal vampire
/// with +2 intercept during that attempt; if successful, the acting minion
/// takes 1 unpreventable environmental aggravated damage and this card is
/// burned. [DAI] As above, and unlock this vampire." (2 pool.) It attempts
/// even locked, and is not locked by it (LSJ 20100210); a vampire with 0
/// blood (LSJ 19970707); not a minion when it burns (ANK 20230317).
pub static UNLEASH_HELLS_FURY: CardDef = CardDef {
    name: "Unleash Hell's Fury",
    modes: &[
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::FuryEnters,
            ],
        ),
        action_at(
            &[Requirement::ActorInfernal],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::FuryEnters,
                Effect::UnlockActor,
            ],
        ),
    ],
    ..CARD
};

/// "[ACTION] +1 stealth action. Ⓓ Put this card on a vampire. You still
/// control this card. The vampire with this card cannot gain blood. Any
/// blood he or she gains goes to the blood bank instead. Burn this card
/// during your next unlock phase. [COMBAT] As [ACTION] above, but put this
/// card on the opposing vampire as a hand strike (at strength damage)
/// instead." (Redemption.) As a strike, the card goes on as it lands (as
/// Sculpt the Flesh [PRO]); burned in its player's unlock phase.
pub static PUNISH: CardDef = CardDef {
    name: "Punish",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::StillYours,
                Effect::Layer(Modifier::HostCannotGainBlood),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampire],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                Effect::StillYours,
                Effect::Layer(Modifier::HostCannotGainBlood),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. [for] Put this card on this vampire. During your
/// unlock phase, this vampire can burn this card to move from torpor to the
/// ready region. A vampire can have only one Renewed Vigor. [obe] Move a
/// vampire from torpor to their controller's ready region. [obe] Add enough
/// life to an ally or retainer to reach their starting life. [OBE] Add
/// enough blood to another vampire to reach full capacity." (1 blood.)
/// [obe]/[OBE] directed at the target's controller if another's (PIB
/// 20121210); a target out of torpor by resolution: it fizzles (ANK
/// 20210124). Modes: [for], [obe] torpor, [obe] an ally, [obe] a retainer,
/// [OBE].
pub static RENEWED_VIGOR: CardDef = CardDef {
    name: "Renewed Vigor",
    lines: &[0, 1, 2, 2, 3],
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Renewed Vigor"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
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
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTargetToStart(u8::MAX),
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
                Effect::RetainerToStartingLife,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::OtherThanActor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTargetFull,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::CardMode(0), Requirement::HostInTorpor],
        &[Effect::BurnSelf, Effect::HostLeavesTorpor],
    )],
    ..CARD
};

/// "+1 stealth action. Choose three library cards in your ash heap by name.
/// Move them to the top of your library, then discard 3 cards at random
/// (draw afterward)." (Giovanni.) Named as the action is declared, not
/// this card (LSJ 20050422, LSJ 20090722); any copy fetched (ANK
/// 20230105); one gone is skipped, the 3 still discarded (LSJ 20090722);
/// a hand not full draws the returned cards first (LSJ 20080612-2).
pub static SUDARIO_REFRACTION: CardDef = CardDef {
    name: "Sudario Refraction",
    modes: &[ModeDef {
        terms: Some(Terms::AshCards(3)),
        ..action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SudarioRefraction,
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready Sabbat vampire. Put this card on
/// this acting vampire and move 1 blood from the blood bank to this
/// vampire. This Sabbat vampire can burn this card any time after this turn
/// ends to unlock. A vampire can have only one Zillah's Tears."
pub static ZILLAHS_TEARS: CardDef = CardDef {
    name: "Zillah's Tears",
    modes: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorWithout(Holding::Named("Zillah's Tears")),
        ],
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::BloodToActing(1),
        ],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[
            Requirement::HostLocked,
            Requirement::EnteredBeforeThisTurn,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        &[Effect::BurnSelf, Effect::UnlockHost],
    )],
    ..CARD
};

/// "+1 stealth action. Only one Oppugnant Night can be played each turn.
/// Put this card in play and unlock this Blood Brother. Each Blood Brother
/// of this circle (including this one) can enter combat with a minion as a
/// Ⓓ action. Burn this card at the end of this minion phase." The granted
/// action requires a Blood Brother (LSJ 20080604); another Methuselah's
/// ready minion.
pub static OPPUGNANT_NIGHT: CardDef = CardDef {
    name: "Oppugnant Night",
    modes: &[action_at(
        &[Requirement::NotPlayedThisTurn],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::UnlockActor,
        ],
    )],
    abilities: &[ModeDef {
        target: COMBAT_TARGET,
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorClan("Blood Brother"),
                Requirement::ActorOfByCircle,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. [san] This vampire gains X+1 blood, where X is the
/// number of ready, unlocked Blood Brothers of the same circle as the
/// acting vampire. [SAN] Add 1 blood from the blood bank to each Blood
/// Brother in your uncontrolled region of the same circle as the acting
/// vampire." [LSJ 20050927] [ANK 20211113]: New Blood (or Angelo) may add
/// it to one uncontrolled Blood Brother with no circle designation, a
/// circle of one (rules-qa 68.7).
pub static UNWHOLESOME_BOND: CardDef = CardDef {
    name: "Unwholesome Bond",
    // [SAN]: the circle's, or New Blood's circle of one.
    lines: &[0, 1, 1],
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::GainPerUnlockedCircleMember,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledCircle,
            ],
        ),
        action_at(
            &[Requirement::ActorUnprintedCircle],
            target(
                TargetKind::Uncontrolled,
                &[Requirement::TargetCirclelessBloodBrother],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready vampire. Choose a Discipline this
/// vampire has at superior. Put this card on a ready vampire of the same
/// clan as this acting vampire. The vampire with this card gains one level
/// of the chosen Discipline. The vampire's capacity increases by 1: the
/// vampire is one generation older. Cannot be placed on a vampire with the
/// superior version of the Discipline." The Discipline chosen as it is
/// played, after its target (rules-qa 68.8); any Methuselah's vampire.
pub static SANGUINE_INSTRUCTION: CardDef = CardDef {
    name: "Sanguine Instruction",
    modes: &[ModeDef {
        terms: Some(Terms::SuperiorDiscipline),
        ..action_at(
            &[Requirement::ActorVampire],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::SameClanAsActor,
                    Requirement::TargetLacksActorSuperior,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ChosenDisciplineLevel),
            ],
        )
    }],
    ..CARD
};

/// "[pot] Ⓓ Burn any location. If you control the location, this is a +1
/// stealth action." One's own location: no Methuselah directed at (rules-qa
/// 17.1).
pub static RAMPAGE: CardDef = CardDef {
    name: "Rampage",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[Requirement::TargetCard(CardFilter::Location)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StealthIfOwnTarget(1),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [san] This acting vampire gains a blood. Then move
/// any amount of blood and equipment among the Blood Brothers in this
/// circle. [SAN] As above, and unlock this acting vampire." Its Methuselah's
/// Blood Brothers in play, none uncontrolled (LSJ 20061109).
pub static REDISTRIBUTION: CardDef = CardDef {
    name: "Redistribution",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToActing(1),
                Effect::CircleBloodMoves { equipment: true },
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToActing(1),
                Effect::UnlockActor,
                Effect::CircleBloodMoves { equipment: true },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Put this card in play in your uncontrolled region
/// with 3 training counters. During your unlock phase, burn 1 training
/// counter from this card. You can burn training counters from no more than
/// two Web of Knives Recruit cards each unlock phase. After the last
/// training counter is burned, move this card to your ready region; it
/// becomes a 3-capacity (non-unique) Independent Assamite with Celerity
/// [cel], Obfuscate [obf], Potence [pot], Quietus [qui] and 3 blood who is
/// Blood cursed." (1 pool; Banu Haqim, the Assamites' V5 name.) No action
/// puts the vampire in play (LSJ 20060616-2); two of the player's choosing
/// when more train.
pub static WEB_OF_KNIVES_RECRUIT: CardDef = CardDef {
    name: "Web of Knives Recruit",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TrainInUncontrolled {
                counters: 3,
                becomes: &crate::cards::Trained {
                    clan: "Banu Haqim",
                    sect: Sect::Independent,
                    born: crate::state::Born {
                        capacity: 3,
                        disciplines: &["cel", "obf", "pot", "qui"],
                        blood_cursed: true,
                        unique: false,
                    },
                    blood: 3,
                },
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile prince or justicar. Put this
/// card in play. It becomes a 1-capacity (non-unique) Camarilla vampire of
/// the same clan as the acting vampire and cannot perform actions this
/// turn. You can search your library (shuffle afterward), hand and/or ash
/// heap for a Discipline master card and put it on this new vampire. Move
/// up to 2 blood from the acting vampire to this new vampire." (1 blood.)
/// The blood decided as it resolves (PIB 20150418); no vampire in the ash
/// heap (LSJ 20020115); moved to the uncontrolled region, it stays a
/// vampire (RTR 19990712); going to the crypt, it burns (LSJ 20041201-2).
pub static THIRD_TRADITION_PROGENY: CardDef = CardDef {
    name: "Third Tradition: Progeny",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR, Requirement::ActorNotSterile],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: Some(Sect::Camarilla),
                clan: BornClan::Sire,
                slave: false,
                master_search: Some(&[]),
                blood_from_sire: 0,
                must_hunt: false,
                idle: true,
                born: &crate::state::NEWBORN,
            },
            Effect::ActingBloodToNewUpTo(2),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Ⓓ Enter combat with a ready locked minion
/// controlled by another Methuselah. This acting minion gets an optional
/// maneuver in that combat. [spi] As [aus] above, with an additional
/// optional maneuver during that combat. [SPI] As [spi] above, but enter
/// combat with any ready minion controlled by another Methuselah." A target
/// unlocked by resolution: the action fizzles (ANK 20210124, LSJ 20070411,
/// LSJ 20090514); the card counts as requiring the Discipline used (LSJ
/// 20011204-3).
pub static NOSE_OF_THE_HOUND: CardDef = CardDef {
    name: "Nose of the Hound",
    modes: &[
        action_at(
            &[],
            LOCKED_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
        action_at(
            &[],
            LOCKED_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Maneuver),
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Maneuver),
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready anarch. Unique. Put this card in
/// play. During your master phase, you may move 1 blood from a ready
/// anarch you control to another ready anarch. When a blocking anarch has
/// just completed combat with an acting minion, you may lock this card and
/// a ready unlocked anarch you control other than the blocking anarch.
/// That anarch enters combat with the acting minion. The acting minion
/// cannot use any strikes in the first round of that combat." The other
/// anarch the player's too, the blocking anarch theirs (rules-qa 32.7);
/// once each master phase (rules-qa 6.6). The acting minion can neither
/// strike nor use a strike's maneuver then (LSJ 20001126), additional
/// strikes gained uselessly (LSJ 19970814-2).
pub static THE_STATUS_PERFECTUS: CardDef = CardDef {
    name: "Status Perfectus, The",
    modes: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[ANARCH],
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
                    Requirement::Controlled,
                    Requirement::TargetAnarch,
                    Requirement::ActorReady,
                    Requirement::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[],
                &[Effect::GiveBloodToOwnAnarch],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAnarch,
                    Requirement::ActorReady,
                    Requirement::TargetUnlocked,
                    Requirement::TargetNotBlocker,
                ],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::CombatFromBlock,
                    Requirement::BlockerOwnAnarch,
                    Requirement::NoCombatQueued,
                ],
                &[
                    Effect::LockSelf,
                    Effect::LockTarget,
                    Effect::TargetEntersCombatWithActing,
                ],
            )
        },
    ],
    ..CARD
};

/// "[ani] Ⓓ Enter combat with any vampire, with an optional maneuver in
/// that combat. [ANI] Choose a ready vampire controlled by your predator
/// and another controlled by your prey (not usable when only one other
/// Methuselah is in the game). The chosen vampires enter combat. If only
/// one is ready at the end of that combat, he or she gains 4 blood."
/// [ANI]: both vampires its targets, the action directed at both and their
/// controllers (rules-qa 71.21) — the prey's the play's
/// target, the predator's its terms' pick; the prey's goes first in that
/// combat (LSJ 20070319); either one no longer ready as it resolves, no
/// combat.
pub static TAUNT_THE_CAGED_BEAST: CardDef = CardDef {
    name: "Taunt the Caged Beast",
    modes: &[
        action_at(
            &[],
            VAMPIRE_COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
        ModeDef {
            terms: Some(Terms::TauntPair),
            ..action_at(
                &[Requirement::PredatorAndPreyReadyVampires],
                target(
                    TargetKind::Minion,
                    &[
                        Requirement::ControlledByPrey,
                        Requirement::TargetVampire,
                        Requirement::ActorReady,
                    ],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::TauntCombat(4),
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Not usable if any Methuselah's crypt is empty. Each
/// Methuselah reveals the top card of his or her crypt. If there is a tie
/// for highest or lowest cost among the revealed cards, every Methuselah
/// burns 1 pool. Otherwise, the Methuselah revealing the highest cost
/// steals 3 pool from the Methuselah revealing the lowest cost. All
/// Methuselahs shuffle their crypts afterward." (Malkavian.) Not with an
/// empty crypt (RTR 20000501, LSJ 20070411-2); a vampire's cost its
/// capacity.
pub static PETRA_RESONANCE: CardDef = CardDef {
    name: "Petra Resonance",
    modes: &[action_at(
        &[Requirement::NoCryptEmpty],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PetraResonance,
        ],
    )],
    ..CARD
};

/// "[tem] Search your library (shuffle afterward) and/or ash heap for an
/// ally, retainer or equipment card costing X or fewer blood or pool and put
/// that card in play, on this vampire and with life equal to its starting
/// life if applicable. [TEM] Search your crypt (shuffle afterward) and/or
/// ash heap for a non-scarce vampire card with capacity X or less and put
/// that vampire in play (with no blood)." (X blood.) X chosen as it is
/// played, 0 or more (LSJ 20100314, LSJ 20030502); a fetched card's cost X
/// is 0 (PIB 20111101); put in play: inferior, no requirement, able to act
/// this turn (LSJ 20100204, LSJ 20100302-1).
pub static SUMMON_HISTORY: CardDef = CardDef {
    name: "Summon History",
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::SearchPutInPlayUpToX { vampire: false },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..action_at(
                &[],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::SearchPutInPlayUpToX { vampire: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. Requires a Black Hand vampire. Draw 1 card from your
/// crypt and reveal it. Add 1 blood from the blood bank to it if it is a
/// Black Hand vampire." From an empty crypt, nothing drawn (LSJ 20060620;
/// rules-qa 77.35).
pub static RECRUITMENT_EXERCISE: CardDef = CardDef {
    name: "Recruitment Exercise",
    modes: &[action_at(
        &[Requirement::ActorBlackHand],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::DrawCryptBloodIfBlackHand(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires an infernal minion. Unique. Put this card in
/// play. Your prey burns 1 pool after resolution of each action during
/// which you have burned corruption counters. Methuselahs can burn a
/// vampire they control with any corruption counters during their unlock
/// phase to burn this card." Counters you burned, whoever's (owner,
/// rules-qa 77.28); any Methuselah's unlock, any vampire of theirs bearing
/// anyone's counters.
pub static RISE_OF_THE_FALLEN: CardDef = CardDef {
    name: "Rise of the Fallen",
    modes: &[action_at(
        &[Requirement::ActorInfernal],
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
                Requirement::TargetVampire,
                Requirement::TargetCorrupted,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Methuselah,
            &[],
            &[Effect::BurnTargetMinion, Effect::BurnSelf],
        )
    }],
    riders: &[Rider {
        hook: Hook::CorruptionBurnedInAction,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..CARD
};

/// "+1 stealth action. Requires a Seraph. Put this card on this acting
/// Seraph. This ready Seraph may lock this card to unlock another Black
/// Hand vampire. A minion may have only one Tattoo Signal." Any
/// Methuselah's Black Hand vampire (D11); its burn option open while no
/// ready Seraph is controlled (LSJ 20091203, LSJ 20070410; rules-qa 33.8).
pub static TATTOO_SIGNAL: CardDef = CardDef {
    name: "Tattoo Signal",
    modes: &[action_at(
        &[
            Requirement::ActorSeraph,
            Requirement::ActorWithout(Holding::Named("Tattoo Signal")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorBlackHand,
                Requirement::TargetLocked,
                Requirement::NotHost,
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::CardUnlocked, Requirement::HostReady],
            &[Effect::LockSelf, Effect::UnlockTarget],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [ani] Ⓓ Enter combat with a younger vampire. [val]
/// Ⓓ Enter combat with any minion. This acting vampire gets an optional
/// press during this combat. [VAL] As [val] above, and this acting vampire
/// gets an optional maneuver during this combat." The mode's Discipline
/// required (LSJ 20011204-3).
pub static SENSE_DEATH: CardDef = CardDef {
    name: "Sense Death",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                    Requirement::Younger,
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
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Press),
            ],
        ),
        action_at(
            &[],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
                Effect::InResultingCombat(BlockRider::Press),
                Effect::InResultingCombat(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Ⓓ Bleed your predator or prey at +3 stealth. If more than 1 pool
/// is bled with this action, ignore the excess. [OBF] Ⓓ As above, but bleed
/// at +6 stealth." The bleed amount kept (a bleed for 2 is for 2); only the
/// pool burned capped, as Protected Resources' (LSJ 20030211).
pub static NIGHT_MOVES: CardDef = CardDef {
    name: "Night Moves",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPredatorOrPrey]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(3),
                Effect::BleedPoolCap(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPredatorOrPrey]),
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(6),
                Effect::BleedPoolCap(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Put this card on the acting Nosferatu. This vampire
/// gets an optional maneuver each combat. Once each combat, this vampire
/// may burn 1 blood to gain flight [FLIGHT] for the remainder of the round.
/// A vampire may have only 1 Patagia card." In its vampire's own combat
/// (ANK 20221021); the flight read as any (Earthshock, rules-qa 84.37).
pub static PATAGIA: CardDef = CardDef {
    name: "Patagia: Flaps Allowing Limited Flight",
    modes: &[action_at(
        &[Requirement::ActorWithout(Holding::Named(
            "Patagia: Flaps Allowing Limited Flight",
        ))],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatUntimed, Window::CombatPress],
                Actor::Host,
                &[Requirement::HostBloodAtLeast(1)],
                &[
                    Effect::HostBurnBlood(1),
                    Effect::ActorLasting(Lasting::Superior("flight"), crate::state::Expiry::Round),
                ],
            )
        },
    ],
    ..CARD
};

/// "Requires a Sabbat vampire. Ⓓ Enter combat with a ready minion
/// controlled by another Methuselah. In that combat, your hand size is
/// increased by one. If this acting vampire is not ready at the end of the
/// action, you burn 1 pool." The burn blocked or not: the end of the
/// action, its combats over.
pub static RUMBLE: CardDef = CardDef {
    name: "Rumble",
    modes: &[action_at(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        COMBAT_TARGET,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::HandSize(1)),
            Effect::BurnPoolAtEndIfNotReady(1),
        ],
    )],
    ..CARD
};

/// "Requires an Anarch. [ani] +1 stealth action. Ⓓ Burn 2 life from an ally
/// or retainer. [dem] Ⓓ Bleed with +1 bleed. [pot] +1 stealth action. Ⓓ
/// Burn a location controlled by your predator or prey." An ally burned so
/// is burned by a Ⓓ action (ANK 20220507); directed at the card's
/// controller (LSJ 20090324); the mode's Discipline required (LSJ
/// 20011204-3).
pub static SMASH_AND_GRAB: CardDef = CardDef {
    name: "Smash and Grab",
    lines: &[0, 0, 1, 2],
    modes: &[
        action_at(
            &[ANARCH],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetBurnLife(2),
            ],
        ),
        action_at(
            &[ANARCH],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Retainer,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetRetainerBurnsLife(2),
            ],
        ),
        action_at(
            &[ANARCH],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), PLUS_ONE_BLEED],
        ),
        action_at(
            &[ANARCH],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::CardControlledByPredatorOrPrey,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "+3 stealth action. Ⓓ Look at each Methuselah's hand and discard a card
/// of your choice from among all those hands (including your own hand)."
/// The replacement unseen (PIB 20121031); directed at every other
/// Methuselah, each hand a target (rules-qa 17.2, 20.1).
pub static VATICINATION: CardDef = CardDef {
    name: "Vaticination",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(3),
            Effect::DiscardFromAllHands,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Unique. Put this card in play; it becomes a
/// 2-capacity unique Nosferatu of the same sect as the acting Nosferatu
/// with basic Animalism [ani]. Nosferatu Bestial cannot perform non-hunt
/// actions, cast votes or ballots, or have or use equipment. During your
/// unlock phase, Nosferatu Bestial can employ a retainer requiring
/// Animalism from your hand (requirements and cost apply as normal; this is
/// not an action and cannot be blocked)." The employ: its own Disciplines
/// pick the version (LSJ 20080803); requirements apply, not as an
/// action's (LSJ 20100725, ANK 20180817); not an employ action (LSJ
/// 20080815), no action's cost reduction (LSJ 20090115-1) but others (ANK
/// 20230824); not played by the minion (ANK 20201229). Nothing bars its
/// acting the turn it enters (Third Tradition prints its bar).
pub static NOSFERATU_BESTIAL: CardDef = CardDef {
    name: "Nosferatu Bestial",
    modes: &[action_at(
        &[],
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
                idle: false,
                born: &crate::state::Born {
                    capacity: 2,
                    disciplines: &["ani"],
                    blood_cursed: false,
                    unique: true,
                },
            },
            Effect::Layer(Modifier::OnlyActions(&[ActionKind::Hunt])),
            Effect::Layer(Modifier::CastsNoVotes),
            Effect::Layer(Modifier::NoEquipmentHeld),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::EmployFromHand(CardFilter::Discipline("ani"))),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::EmployNamed],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Path. Put this card on this True Brujah and unlock
/// them. Frenzy cards cannot be used on this True Brujah. While this True
/// Brujah is acting or in combat, minions controlled by other Methuselahs
/// cannot play cards requiring Presence [pre]. A vampire can follow only
/// one path." (True Brujah.) Not on a vampire with a printed path nor one
/// with this card already; frenzy cards barred in or out of combat, one
/// already used staying (no cancel printed); a Presence combo card barred
/// (played using it, rules-qa 38.4).
pub static THE_PATH_OF_THE_SCORCHED_HEART: CardDef = CardDef {
    name: "Path of the Scorched Heart, The",
    modes: &[action_at(
        &[
            Requirement::ActorFollowsNoPath,
            Requirement::ActorWithout(Holding::Named("Path of the Scorched Heart, The")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActor,
            Effect::Layer(Modifier::BearerFrenzyImmune {
                capacity_at_least: 0,
            }),
            Effect::Layer(Modifier::DisciplineBarAround(&["pre"])),
            Effect::Layer(Modifier::PathCard),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a non-Red List, non-Anarch vampire. Ⓓ
/// Choose a non-titled, non-Red List minion who either has successfully
/// bled for 3 or more pool since your last turn or is infernal or anarch.
/// The chosen minion becomes Red List." "Since your last turn": from its
/// end to now, the current turn counting (LSJ 20020429); "bled for 3" the
/// bleed amount, against anyone; an ally too ("minion"); any Methuselah's,
/// undirected aimed at one's own (rules-qa 20.1).
pub static PUBLIC_ENEMY: CardDef = CardDef {
    name: "Public Enemy",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorNotRedList,
            Requirement::ActorSectIn(&[
                Sect::Camarilla,
                Sect::Sabbat,
                Sect::Independent,
                Sect::Laibon,
            ]),
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetUntitled,
                Requirement::TargetNotRedList,
                Requirement::AnyOf(&[
                    &[Requirement::TargetBledSinceYourLastTurn {
                        min: 3,
                        against_you: false,
                    }],
                    &[Requirement::TargetInfernal],
                    &[Requirement::TargetAnarch],
                ]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TargetBecomesRedList,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a slave. Ⓓ Put this card in play and move a
/// vampire in torpor to this card, face up and out of play. A vampire you
/// control to whom this Gargoyle is enslaved can remove that vampire from
/// the game as a +1 stealth action to turn this card into a Gargoyle with
/// the same capacity, Fortitude [for], Potence [pot], Visceratika [vis] and
/// flight [FLIGHT], enslaved to the acting vampire's clan and of the same
/// sect as this Gargoyle." (Gargoyle.) The target no longer in torpor: no
/// effect (ANK 20210124); the cards on it burned (LSJ 20100302-2); the
/// card leaving play burns its vampire (LSJ 20021128); the second action
/// one to put a vampire in play, a sterile vampire barred (LSJ 20011212),
/// only while "this Gargoyle" is in play (read live, rules-qa 84.9), its
/// Gargoyle not unique (LSJ 20100221) and a slave (`RECRUITED_SLAVE`).
pub static RAW_RECRUIT: CardDef = CardDef {
    name: "Raw Recruit",
    modes: &[action_at(
        &[Requirement::ActorSlave],
        target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetInTorpor],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::HoldTargetVampire,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorVampire,
            Requirement::ActorNotSterile,
            Requirement::YouControlThisCard,
            Requirement::ActorIsBysMaster,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::HeldVampireBecomesGargoyle,
        ],
    )],
    ..CARD
};

/// "[obf] Burn a vampire in torpor that you control. The acting vampire
/// gains blood equal to the burned vampire's capacity (ignore excess
/// blood). You may also transfer equipment from the burned vampire to this
/// one. This action is not considered diablerie. [OBF] Ⓓ As above, but
/// burn a vampire in another Methuselah's torpor region." (3 blood.) The
/// equipment taken before it burns, as a diablerie's: a Soul Gem of Etrius
/// not taken, its effect applying (LSJ 19970516); out of torpor by
/// resolution, it fizzles (ANK 20210124).
pub static SACRIFICIAL_LAMB: CardDef = CardDef {
    name: "Sacrificial Lamb",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetInTorpor,
                    Requirement::Controlled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::SacrificeTarget,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetInTorpor,
                    Requirement::NotControlled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::SacrificeTarget,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Unique. Unlock this acting Kiasyd and put this card
/// in play. All Kiasyd and changeling allies get +1 bleed. During your
/// discard phase, burn this card and inflict 1 unpreventable damage on each
/// Kiasyd or changeling ally you control who did not successfully bleed
/// this turn." (1 pool.) Every Methuselah's Kiasyd and changelings get the
/// bleed (D11); the damage to its controller's, torpid Kiasyd included.
pub static SONG_OF_PAN: CardDef = CardDef {
    name: "Song of Pan",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::UnlockActor,
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Kiasyd",
                stat: Stat::Bleed,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
            Effect::Layer(Modifier::SubtypeStat {
                label: Label::Changeling,
                stat: Stat::Bleed,
                n: 1,
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[
            Effect::BurnSelf,
            Effect::DamageUnbledThisTurn {
                clan: "Kiasyd",
                label: Label::Changeling,
                n: 1,
            },
        ],
    }],
    ..CARD
};

/// "[chi] Ⓓ Bleed with +1 bleed. [CHI] As above, and minion cards that reduce
/// the bleed or change its target cost 1 additional blood or life." The
/// surcharge is any Methuselah's, read where the cost is
/// (`Engine::card_surcharge`).
pub static SUSPENSION_OF_DISBELIEF: CardDef = CardDef {
    name: "Suspension of Disbelief",
    modes: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(1, false),
                Effect::BleedChangeCardsCost(1),
            ],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. Do not replace until after this action. If you
/// would replace this card, instead you can take this card from your ash
/// heap. [ani] [COMBAT] Strike: hand strike or use a melee weapon strike.
/// This strike is at +1 damage, with 1 optional press. [dom] [ACTION] Ⓓ
/// Bleed with +1 bleed. [qui] [ACTION] +1 stealth action. Ⓓ Enter combat
/// with a minion." Replaced as the action ends, after every combat and
/// after-resolution effect (LSJ 20001120, LSJ 20101021), from the ash heap
/// only if the card is there (RBK targeting-of-cards), a delayed
/// replacement keeping the choice (LSJ 20100527); [ani] splits as Lam Into,
/// the press this round only (TOM 19960521).
pub static STEELY_TENACITY: CardDef = CardDef {
    name: "Steely Tenacity",
    lines: &[0, 0, 1, 2],
    delayed_replacement: Some(Until::EndOfAction),
    retake_from_ash: Some(Retake::Always),
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[ANARCH],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::PressThisRound,
            ],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[ANARCH, Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(1), Effect::PressThisRound],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[ANARCH],
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
        ),
        action_at(
            &[ANARCH],
            COMBAT_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a non-titled Gangrel with capacity 5 or
/// more. Unique. Put this card on this Gangrel and unlock them. This
/// non-titled Gangrel gets +2 votes in referendums called by a Gangrel. Any
/// older non-titled Gangrel can steal this card as a +1 stealth Ⓓ action."
/// The votes read the bearer and the caller live; the steal requires what
/// it names (LSJ 20080604).
pub static SKAALD: CardDef = CardDef {
    name: "Skaald",
    modes: &[action_at(
        SKAALD_GANGREL,
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActor,
            Effect::Layer(Modifier::HostVotesWhenCallerOfClan {
                clan: "Gangrel",
                n: 2,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::StealCard),
            Effect::AddStealth(1),
        ],
        ..steal_this(&[
            Requirement::ActorClan("Gangrel"),
            Requirement::ActorUntitled,
            Requirement::ActorOlderThanHost,
        ])
    }],
    ..CARD
};

const SKAALD_GANGREL: &[Requirement] = &[
    Requirement::ActorClan("Gangrel"),
    Requirement::ActorUntitled,
    Requirement::ActorCapacityAtLeast(5),
];

/// "+3 stealth action. Ⓓ Bleed." (Nosferatu antitribu; 1 blood.)
pub static VERMIN_CHANNEL: CardDef = CardDef {
    name: "Vermin Channel",
    modes: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::AddStealth(3),
        ],
    )],
    ..CARD
};

/// "+2 stealth action. Put this card on the acting minion. This minion may
/// burn this card to get +1 stealth." The burn: Shadow Cast's, during any
/// of its later actions, when stealth is needed (rules-qa 3.2).
pub static ZIP_LINE: CardDef = CardDef {
    name: "Zip Line",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(2),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::StealthNeeded],
        &[Effect::BurnSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "Requires an Anarch. [chi] +1 stealth action. Ⓓ Look at another
/// Methuselah's hand and discard one card of your choice from it. [dem] +2
/// stealth action. Burn an event. This action is undirected, no matter who
/// controls the event. [pro] Ⓓ Inflict 2 unpreventable damage on a ready
/// minion." (1 blood.)
pub static SHATTERING: CardDef = CardDef {
    name: "Shattering",
    modes: &[
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::DiscardFromTargetHand,
            ],
        ),
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(CardType::Event))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::UndirectedAction,
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::UnpreventableDamageTarget(2),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires an anarch. Ⓓ Diablerize an older vampire in
/// torpor and put this card on the acting anarch. Capacity increases by 1.
/// In the resulting blood hunt referendum, each anarch gets an additional
/// vote."
pub static STEALING_YEARS: CardDef = CardDef {
    name: "Stealing Years",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Anarch]),
            Requirement::ActorCanDiablerize,
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetInTorpor,
                Requirement::TargetOlder,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Diablerie),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::Layer(Modifier::HostCapacity(1)),
            Effect::BloodHuntVotesForAnarchs(1),
        ],
    )],
    ..CARD
};

/// "[dem] +1 stealth action. Ⓓ Burn an ally or retainer. [DEM] Ⓓ Put this
/// card on a vampire. The attached vampire gets -1 stealth and -2 intercept.
/// Any vampire(s) can burn this card with three +1 stealth actions. A vampire
/// can have only one Prison of the Mind." (3 blood.) Its [dem] line is an
/// ally's mode and a retainer's.
pub static PRISON_OF_THE_MIND: CardDef = CardDef {
    name: "Prison of the Mind",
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
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Retainer,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetWithout(crate::cards::Holding::Named("Prison of the Mind")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Intercept,
                    n: -2,
                    during: &[],
                    who: Bearer::Any,
                }),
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
            Effect::AddCounter(1),
            Effect::BurnSelfAtCounters(3),
        ],
    )],
    lines: &[0, 0, 1],
    ..CARD
};

/// "+1 stealth action. Requires a ready Seraph. Unique. Title. Put this card
/// on a non-Black Hand Sabbat vampire with a capacity above 6 to represent
/// the title of cardinal. Burn this card if you do not control a ready Seraph
/// (or if this vampire otherwise loses the title)." (1 pool.)
pub static PRAETORIAN_BACKER: CardDef = CardDef {
    name: "Praetorian Backer",
    modes: &[action_at(
        &[Requirement::ActorSeraph],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::TargetNotBlackHand,
                Requirement::TargetCapacityAtLeast(7),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::RepresentsTitle(crate::crypt::Title::Cardinal),
            Effect::Layer(Modifier::SeraphBound),
        ],
    )],
    ..CARD
};

/// "Requires an Anarch. [dom] Ⓓ Burn half the blood rounded down on a crypt
/// card in your prey's uncontrolled region. [obf] +1 stealth action. Ⓓ Burn a
/// location. [vic] Ⓓ Burn 4 blood from a ready titled non-Anarch vampire."
/// (2 blood.) The crypt card chosen as played (D1; rules-qa 130.1).
pub static THE_WORLDS_A_CANVAS: CardDef = CardDef {
    name: "World's a Canvas, The",
    modes: &[
        ModeDef {
            terms: Some(Terms::PreySlot),
            ..action_at(
                &[ANARCH, Requirement::PreyHasUncontrolled],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::BurnHalfPreySlot,
                ],
            )
        },
        action_at(
            &[ANARCH],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Location)],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[ANARCH],
            target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetTitleIn(&[TitleClass::Any]),
                    Requirement::TargetSectNot(Sect::Anarch),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetBurnsBlood(4),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a Laibon. Put this card on this Laibon. If
/// his or her capacity is 5 or more, he or she unlocks. Once each combat,
/// this Laibon may prevent 1 non-aggravated damage from the opponent's
/// strike. A minion can have only one Well-Marked." Not aggravated damage
/// treated as normal (LSJ 20040812-2).
pub static WELL_MARKED: CardDef = CardDef {
    name: "Well-Marked",
    modes: &[action_at(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorWithout(Holding::Named("Well-Marked")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActorIfClanCapacity { clan: None, n: 5 },
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::StrikeNormalDamagePending],
            &[Effect::PreventStrike {
                n: 1,
                aggravated: false,
            }],
        )
    }],
    ..CARD
};

/// "Requires a ready anarch. [obf] Ⓓ Bleed at +1 stealth, with an optional
/// maneuver in the resulting combat if the action is blocked. [pre] Ⓓ Bleed
/// at +1 bleed. [pro] Ⓓ Bleed at +1 stealth."
pub static SKULLDUGGERY: CardDef = CardDef {
    name: "Skullduggery",
    modes: &[
        anarch_bleed(
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::IfBlocks(BlockRider::Maneuver),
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
                Effect::AddStealth(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires an Anarch. [aus] Ⓓ Burn an equipment. [qui]
/// Ⓓ Burn 1 blood from an unlocked vampire and lock them. [ser] Ⓓ Steal 1
/// blood from a ready vampire." [aus] directed at the equipment's
/// controller (LSJ 20090324); [qui] and [ser] at a vampire with no blood too
/// (RTR 20010711), [qui] fizzling at a target locked by then (ANK 20210124,
/// LSJ 20070411, LSJ 20090514). One's own equipment or vampire too,
/// undirected (D12, rules-qa 20.1, 89.9; a blood steal, 71.13), never the
/// actor itself.
pub static PRINCIPIA_DISCORDIA: CardDef = CardDef {
    name: "Principia Discordia",
    modes: &[
        action_at(
            &[ANARCH],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::Type(
                    CardType::Equipment,
                ))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[ANARCH],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::OtherThanActor,
                    Requirement::TargetUnlocked,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetBurnsBlood(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[ANARCH],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::OtherThanActor,
                    Requirement::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealBloodFromTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires an Anarch. [chi] Ⓓ Steal an equipment from
/// your predator or prey. [dom] Ⓓ Burn 1 blood to steal a hunting ground.
/// [ser] Ⓓ Put 1 corruption counter on any vampire. If the number of your
/// corruption counters on the vampire equals or exceeds their capacity, you
/// can burn those counters to steal the target vampire." [chi] needs an
/// equipment to take (RTR 19980928); [dom]'s blood no cost, unaffordable
/// barring it (ANK 20210226). [ser] on one's own vampire too, undirected
/// and never a steal (D12, rules-qa 20.1, 90.4).
pub static REFORMATION: CardDef = CardDef {
    name: "Reformation",
    modes: &[
        action_at(
            &[ANARCH],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::NotControlled,
                    Requirement::CardControlledByPredatorOrPrey,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
        action_at(
            &[ANARCH, Requirement::ActorBloodAtLeast(1)],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::HasLabel(Label::HuntingGround)),
                    Requirement::NotControlled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnActorBlood(1),
                Effect::StealLocation,
            ],
        ),
        action_at(
            &[ANARCH],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::CorruptTargetMayStealAtCapacity,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Only usable by a vampire in torpor. [for] The acting
/// vampire leaves torpor. If the vampire is blocked, there is no combat. If
/// the blocking minion is a vampire who can commit diablerie, that vampire
/// may diablerize the acting vampire. [FOR] As above, and the acting
/// vampire gains 1 blood from the blood bank." Not the rulebook action: no
/// blood paid (ANK 20181017); a leave torpor action (LSJ 19980126); out of
/// torpor before it resolves, it fizzles (ANK 20220218).
pub static RAPID_HEALING: CardDef = CardDef {
    name: "Rapid Healing",
    modes: &[
        action_at(
            &[Requirement::ActorInTorpor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorLeavesTorpor,
            ],
        ),
        action_at(
            &[Requirement::ActorInTorpor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorLeavesTorpor,
                Effect::ActorGainsBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [vic] Rescue a vampire from torpor. [VIC] Add 1 life
/// to an ally who has fewer life than their starting life." [vic] not the
/// rulebook rescue: no blood paid (ANK 20181017); the target out of torpor
/// by resolution, it fizzles (ANK 20210124, LSJ 20070411, LSJ 20090514).
/// Any Methuselah's vampire or ally.
pub static ROOT_OF_VITALITY: CardDef = CardDef {
    name: "Root of Vitality",
    modes: &[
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
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAllyHurt]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "[dem] Ⓓ Send a younger vampire with 0 or 1 blood to torpor. [DEM] As
/// above, but the vampire can be the same age or older." (2 blood.) Two or
/// more blood by resolution, it fizzles (LSJ 20090514, LSJ 20070411). One's
/// own vampire too, undirected (D12, rules-qa 20.1).
pub static SLEEP_OF_REASON: CardDef = CardDef {
    name: "Sleep of Reason",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::Younger,
                    Requirement::BloodAtMost(1),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetToTorpor,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::BloodAtMost(1),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetToTorpor,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [qui] Ⓓ Send a vampire who has committed diablerie since
/// your last turn to torpor, and burn 2 blood from them. [QUI] Ⓓ Bleed. This
/// action gets +1 bleed against the controller of any vampire who has
/// successfully hunted since your last turn." A hunt gaining no blood (a
/// diseased hunter) is not successful (LSJ 20050720-2), one at capacity is
/// (rules-qa 89.1, 89.26); since your last turn: from its end, this turn
/// included (LSJ 20020429). [qui] at one's own vampire too, undirected (D12,
/// rules-qa 20.1).
pub static SONGS_OF_THE_DISTANT_VITAE: CardDef = CardDef {
    name: "Songs of the Distant Vitae",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetDiablerieSinceYourLastTurn,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetToTorpor,
                Effect::TargetBurnsBlood(2),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::If {
                    on: On::Acting,
                    requires: &[Requirement::DirectedSeatHuntedSinceYourLastTurn],
                    then: &PLUS_ONE_BLEED,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Requires a ready anarch. Ⓓ Each other Methuselah locks an unlocked
/// ready younger vampire he or she controls. If this action is blocked by a
/// non-titled vampire, the acting anarch can burn 1 blood to cancel combat
/// and unlock." Directed at each other Methuselah (PIB 20150821); each
/// chooses their own vampire, younger than the acting anarch, at
/// resolution.
pub static SOWING_DISSENSION: CardDef = CardDef {
    name: "Sowing Dissension",
    modes: &[action_at(
        &[ANARCH],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::MayCancelCombatIfBlocked {
                blood: 1,
                unlock: true,
                untitled_blocker: true,
            },
            Effect::EachOtherLocksYoungerVampire,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a vampire. Only one Siphon can be played
/// each turn. Choose one or more vampires in torpor, who must be younger if
/// there are no Gehenna events in play. Steal 1 blood from each chosen
/// vampire. If this acting vampire is Giovanni, you can also move one card
/// from your ash heap to your hand for each blood stolen (discard down
/// afterward)." Chosen at resolution, any Methuselah's, empty ones too
/// (PIB 20110725, RTR 20010711); this Siphon is not in the ash heap yet
/// (PIB 20110725).
pub static SIPHON: CardDef = CardDef {
    name: "Siphon",
    modes: &[action_at(
        &[Requirement::ActorVampire, Requirement::NotPlayedThisTurn],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::StealFromTorpid {
                steal: 1,
                younger: true,
                clan: "Giovanni",
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [spi] Put this card on a vampire you control. The
/// attached vampire gets 1 optional maneuver each combat. A vampire can
/// have only one New Moon Sigil. [SPI] As above, and during an action, the
/// attached vampire can burn 2 blood to get +1 stealth." (2 blood.) [SPI]:
/// in its own action, once each action (rules-digest D7).
pub static NEW_MOON_SIGIL: CardDef = CardDef {
    name: "New Moon Sigil",
    modes: &[
        action_at(&[], NEW_MOON_SIGIL_TARGET, NEW_MOON_SIGIL_EFFECTS),
        action_at(&[], NEW_MOON_SIGIL_TARGET, NEW_MOON_SIGIL_EFFECTS),
    ],
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Host,
                &[
                    Requirement::CardMode(1),
                    Requirement::ActorActing,
                    Requirement::StealthNeeded,
                    Requirement::HostBloodAtLeast(2),
                ],
                &[Effect::HostBurnBlood(2), Effect::AddStealth(1)],
            )
        },
    ],
    ..CARD
};

const NEW_MOON_SIGIL_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::Controlled,
        Requirement::TargetWithout(Holding::Named("New Moon Sigil")),
    ],
);

const NEW_MOON_SIGIL_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTarget,
];

/// "+1 stealth action. Gain 1 pool. If you do not have the Edge, you get
/// the Edge. Otherwise, you can burn the Edge to gain 1 additional pool."
/// (Samedi.) The Edge burned before the pool is gained: under The Rising it
/// needs a victory point (LSJ 20100207).
pub static OFF_KILTER: CardDef = CardDef {
    name: "Off Kilter",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::GainPool(1),
            Effect::GainEdgeOrBurnItForPool(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Put this card on a Gargoyle enslaved to this
/// vampire's clan. If this Gargoyle is burned or sent to torpor in combat,
/// he or she burns and inflicts 3 aggravated damage on the opposing minion
/// and each retainer in combat. A minion may have only one Potio
/// Martyrium." (Tremere or Tremere antitribu.) Either clan plays it (ANK
/// 20190203), any Methuselah's Gargoyle; the damage at any range, during
/// combat, prevented with combat cards (ANK 20181024, LSJ 20100205).
pub static POTIO_MARTYRIUM: CardDef = CardDef {
    name: "Potio Martyrium",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gargoyle"),
                Requirement::TargetSlaveOfActorClan,
                Requirement::TargetWithout(Holding::Named("Potio Martyrium")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostMartyrdom(3)),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [thn] Move an ally in any ash heap who was burned
/// from play to your ready region with this card and life equal to its
/// starting life. This ally is a zombie instead of what it used to be, gets
/// -1 bleed, cannot gain life, and can play cards requiring basic Fortitude
/// [for] as a vampire. [THN] As above, but with 1 additional life."
/// Undirected, from any heap (LSJ 20010627, ANK 20180202); not a card
/// burned representing something else (LSJ 20100325-2); put in play, its
/// inferior version, able to act (LSJ 20100204); its text kept (LSJ
/// 20100212); as an independent vampire, basic Fortitude only (LSJ
/// 20020503, LSJ 19980303).
pub static PRESSING_FLESH: CardDef = CardDef {
    name: "Pressing Flesh",
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshBurnedAlly),
            ..action_at(
                &[Requirement::BurnedAllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::RaiseAshAllyWithThis { extra: 0 },
                    Effect::Layer(Modifier::BearerSubtypeOnly(Label::Zombie)),
                    PRESSING_FLESH_BLEED,
                    Effect::Layer(Modifier::HostCannotGainBlood),
                    PRESSING_FLESH_AS_VAMPIRE,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshBurnedAlly),
            ..action_at(
                &[Requirement::BurnedAllyInAnyAsh],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::RaiseAshAllyWithThis { extra: 1 },
                    Effect::Layer(Modifier::BearerSubtypeOnly(Label::Zombie)),
                    PRESSING_FLESH_BLEED,
                    Effect::Layer(Modifier::HostCannotGainBlood),
                    PRESSING_FLESH_AS_VAMPIRE,
                ],
            )
        },
    ],
    ..CARD
};

const PRESSING_FLESH_BLEED: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Bleed,
    n: -1,
    during: &[],
    who: Bearer::Any,
});

const PRESSING_FLESH_AS_VAMPIRE: Effect = Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
    disciplines: &["for"],
    capacity: 1,
    non_action: false,
    non_ally: false,
    sect: Sect::Independent,
    strike_only: false,
    once_per_combat: false,
    combat_only: false,
    once_per_turn: false,
    one_of_combo: false,
}));

/// "+1 stealth action. [nec] Move a minion card from your ash heap to the
/// top of your library. [myt] Search your library for a minion card
/// (shuffle afterward), reveal it, and move it to the top of your library.
/// [MYT] As [myt] above, with an additional +1 stealth." (2 blood.) [nec]:
/// the card named as the action is declared (LSJ 20010627); [myt]: the
/// library shuffled, then the card on top.
pub static SCARLET_LORE: CardDef = CardDef {
    name: "Scarlet Lore",
    modes: &[
        action_at(
            &[Requirement::OwnAshHas(CardFilter::MinionCard)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::AshCardOfToLibraryTop(CardFilter::MinionCard),
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchLibraryToTop(CardFilter::MinionCard),
            ],
        ),
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(2),
                Effect::SearchLibraryToTop(CardFilter::MinionCard),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [aus][obt] Ⓓ Put this card on an ally or younger
/// vampire. The attached minion gets -2 intercept and cannot perform
/// directed actions or use ranged strikes. Any minion can burn this card as
/// a +1 stealth action. [AUS][OBT] As above, and the action to burn this
/// card costs 1 additional blood or life." (1 blood.) Any strike usable at
/// long range; the burn directed when the card is another's, its bearer's
/// own included.
pub static SHADOWED_EYES: CardDef = CardDef {
    name: "Shadowed Eyes",
    modes: &[
        action_at(&[], SHADOWED_EYES_TARGET, SHADOWED_EYES_EFFECTS),
        action_at(&[], SHADOWED_EYES_TARGET, SHADOWED_EYES_EFFECTS),
    ],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(0)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::BurnSource,
            ],
        ),
        // An ally pays life (rules-qa 73.5).
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

const SHADOWED_EYES_TARGET: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::AllyOrYounger]);

const SHADOWED_EYES_EFFECTS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTarget,
    Effect::Layer(Modifier::Bearer {
        stat: Stat::Intercept,
        n: -2,
        during: &[],
        who: Bearer::Any,
    }),
    Effect::Layer(Modifier::HostNoDirectedActions),
    Effect::Layer(Modifier::HostNoRangedStrikes),
];

/// "+1 stealth action. Requires an infernal Baali with capacity 9 or more.
/// Put this card on this Baali; if this Baali has three copies of this
/// card, burn these copies to give each other Methuselah who has no
/// shattered counters 1 shattered counter with "During your unlock phase,
/// burn 3 pool". A vampire with capacity 6 or more can burn the Edge to
/// burn this card as a Ⓓ action." (Baali.) The counters outlast their giver
/// (LSJ 20100206-2); the burn an action requiring capacity 6 (LSJ
/// 20080604), the Edge burned as it resolves.
pub static SHATTER_THE_GATE: CardDef = CardDef {
    name: "Shatter the Gate",
    modes: &[action_at(
        &[
            Requirement::ActorInfernal,
            Requirement::ActorCapacityAtLeast(9),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ShatterAtCopies { copies: 3, burn: 3 },
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorVampire,
            Requirement::ActorCapacityAtLeast(6),
            Requirement::HasEdge,
        ],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnEdge,
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "[pro] Ⓓ Inflict 1 unpreventable damage on an ally or retainer. [mel] Ⓓ
/// Discard a Shattering Crescendo to inflict 2 unpreventable damage on each
/// of up to two minions controlled by a single Methuselah. [MEL] As [mel]
/// above, but for 3 unpreventable damage each." (1 blood.) [mel]: the
/// second copy in hand to play it (LSJ 20100208-2), discarded as it
/// resolves (rules-qa 59.1); the minions chosen as played, targeted (LSJ
/// 20031010).
pub static SHATTERING_CRESCENDO: CardDef = CardDef {
    name: "Shattering Crescendo",
    lines: &[0, 0, 1, 2],
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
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
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
        ModeDef {
            terms: Some(Terms::OptionalSecondTarget {
                same_controller: true,
            }),
            ..action_at(
                SHATTERING_CRESCENDO_COPY,
                target(TargetKind::Minion, &[]),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::DiscardNamedFromHand("Shattering Crescendo"),
                    Effect::DamageTargets(2),
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::OptionalSecondTarget {
                same_controller: true,
            }),
            ..action_at(
                SHATTERING_CRESCENDO_COPY,
                target(TargetKind::Minion, &[]),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::DiscardNamedFromHand("Shattering Crescendo"),
                    Effect::DamageTargets(3),
                ],
            )
        },
    ],
    ..CARD
};

/// The copy played and a second one in hand.
const SHATTERING_CRESCENDO_COPY: &[Requirement] = &[Requirement::HandHas(
    CardFilter::Named("Shattering Crescendo"),
    2,
)];

/// "+1 stealth action. Put this card on a slave Gargoyle. The Gargoyle with
/// this card can burn it to reduce the cost of recruiting or employing an
/// ally or retainer that requires a Gargoyle by up to 3 blood or pool."
/// (Tremere or Tremere antitribu.) Either clan plays it (ANK 20190203); any
/// recruit or employ of its controller's, by another card too (ANK
/// 20210928).
pub static SOUL_OF_THE_EARTH: CardDef = CardDef {
    name: "Soul of the Earth",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gargoyle"),
                Requirement::TargetSlave,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::CostSource(CostSource::HireRequiringClan {
                clan: "Gargoyle",
                n: 3,
            })),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Burn a card played by another Methuselah on a
/// vampire you control. Lock that vampire." (Harbinger of Skulls.) A card
/// another Methuselah played, whoever controls it now; the vampire locked
/// first.
pub static THREADING_THE_PATH_OF_ORPHEUS: CardDef = CardDef {
    name: "Threading the Path of Orpheus",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[
                Requirement::TargetOnVampire,
                Requirement::TargetOnOwnMinion,
                Requirement::TargetCardPlayedByOther,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::LockTargetCardHost,
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Put this card on this Ahrimane. This Ahrimane gets
/// +1 level of Spiritus [spi]. If this action is blocked, this Ahrimane does
/// not unlock as normal during their next unlock phase." (Ahrimane.) An
/// infernal one may still pay to unlock (LSJ 20050114).
pub static VISIONQUEST: CardDef = CardDef {
    name: "Visionquest",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::SkipNextUnlock),
            Effect::PutOnActor,
            Effect::Layer(Modifier::BearerClanDisciplineLevel {
                clan: "Ahrimane",
                discipline: "spi",
            }),
        ],
    )],
    ..CARD
};

/// "[pre] +1 stealth action. Unlock a younger non-infernal vampire. [val]
/// +1 stealth action. Rescue a non-infernal vampire from torpor. [VAL] Ⓓ
/// Diablerize a vampire in torpor. Vampires cannot cast votes or ballots in
/// favor of the blood hunt unless they are Baali, Tremere or Tremere
/// antitribu." [val]: no blood paid (ANK 20181017), a rescue to every
/// rescue reader (owner, rules-qa 124.204), out of torpor by then it
/// fizzles (ANK 20210124); [VAL]: every Methuselah's vampires.
pub static WARDING_THE_BEAST: CardDef = CardDef {
    name: "Warding the Beast",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Younger,
                    Requirement::TargetNotInfernal,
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
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetInTorpor,
                    Requirement::TargetNotInfernal,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetLeavesTorpor,
                Effect::RescueAction,
            ],
        ),
        action_at(
            &[Requirement::ActorCanDiablerize],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetInTorpor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Diablerie),
                Effect::BloodHuntFavorOnlyClans(&["Baali", "Tremere", "Tremere antitribu"]),
            ],
        ),
    ],
    ..CARD
};

/// "[pro] [COMBAT] Damage from this vampire's hand strikes is aggravated
/// this round. [pro][spi] [COMBAT] Maneuver and as [pro] above. [PRO][SPI]
/// [ACTION] +1 stealth action. Unique. Put this card on this vampire.
/// Damage from this vampire's hand strikes is aggravated." (1 blood.) The
/// combat versions do not contest the action's (ANK 20180629); played
/// after both strikes are chosen, before resolution (RTR 19960112).
pub static SPIRIT_CLAWS: CardDef = CardDef {
    name: "Spirit Claws",
    modes: &[
        combat(&[Window::CombatUntimed], &[], &[Effect::AggravatedHands]),
        combat(
            &[Window::CombatDetermineRange],
            &[],
            &[Effect::Maneuver, Effect::AggravatedHands],
        ),
        action_at(
            &[Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::BearerAggravatedHands),
            ],
        ),
    ],
    ..CARD
};

/// "[dem] [ACTION] Unlock an ally or younger vampire. [obe] [ACTION] As
/// [dem] above, with +1 stealth. [OBE] [REACTION] Cancel a card as it is
/// played by another Methuselah that would be put on a vampire with
/// Dementation [dem] they do not control. Usable even if there is no
/// action." [OBE]: at once, nothing but wakes first (LSJ 20061207, LSJ
/// 20021011), not that allowance for wakes (PIB 20120808), not in combat
/// (LSJ 20080618); the canceled card's cost paid (RBK cancel-a-card, ANK
/// 20260216).
pub static TREAT_THE_SICK_MIND: CardDef = CardDef {
    name: "Treat the Sick Mind",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::AllyOrYounger]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::AllyOrYounger]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedByOtherSeat,
                Requirement::PlayedPutsOnUncontrolledWith("dem"),
            ],
            &[Effect::CancelPlayed { refund: false }],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready prince or justicar. Ⓓ Burn a
/// vampire who has committed diablerie since your last turn." Since the
/// end of your last turn (LSJ 20020429).
pub static SIXTH_TRADITION_DESTRUCTION: CardDef = CardDef {
    name: "Sixth Tradition: Destruction",
    modes: &[action_at(
        &[PRINCE_OR_JUSTICAR],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetDiablerieSinceYourLastTurn,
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

/// "Do not replace until after this action. Ⓓ Take control of a location
/// that is free or costs 1 blood or pool." Its printed cost; its
/// requirements not checked (TOM 19960226-1); one's own allowed, nothing
/// changing (LSJ 20080803-2); replaced after every combat and
/// after-resolution effect (LSJ 20001120, LSJ 20101021).
pub static NEW_MANAGEMENT: CardDef = CardDef {
    name: "New Management",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::TargetCard(CardFilter::CostAtMost(1)),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::StealLocation,
        ],
    )],
    ..CARD
};

/// "[obf] All of your vampires' actions are at +1 stealth this turn. [OBF]
/// All of your minions' actions are at +1 stealth this turn." From its
/// success on, read live on each action.
pub static PSYCHIC_VEIL: CardDef = CardDef {
    name: "Psychic Veil",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::ActionStealthThisTurn {
                    vampires_only: true,
                },
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::ActionStealthThisTurn {
                    vampires_only: false,
                },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Look at up to 3 cards from the top of your library
/// and move up to 2 of them to your hand (shuffle and discard afterward)."
pub static SCROUNGING: CardDef = CardDef {
    name: "Scrounging",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::LookTopTakeToHand { look: 3, take: 2 },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Search your crypt for a younger vampire without
/// Obfuscate [obf], reveal them, and move them to your uncontrolled region
/// (shuffle afterward). [AUS] As above, but you can search for a younger
/// vampire with up to one level of Obfuscate." (1 blood.) Younger than the
/// acting vampire as it resolves.
pub static SOUL_SCAN: CardDef = CardDef {
    name: "Soul Scan",
    modes: &[
        action_at(
            &[Requirement::CryptNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::CryptClanToUncontrolled {
                    clan: None,
                    blood: 0,
                    younger: true,
                    max_level: Some(("obf", 0)),
                    scarce: false,
                    with: None,
                },
            ],
        ),
        action_at(
            &[Requirement::CryptNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::CryptClanToUncontrolled {
                    clan: None,
                    blood: 0,
                    younger: true,
                    max_level: Some(("obf", 1)),
                    scarce: false,
                    with: None,
                },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Put this card in play and choose a card in your
/// prey's ash heap by name. During any Methuselah's unlock phase, you may
/// lock this card to remove three copies of the chosen card in your prey's
/// ash heap from the game to cause your prey to burn 1 pool." (1 blood.)
/// Fewer copies: removed, no pool (LSJ 20050408-2); the prey read as it is
/// used (ANK 20230103).
pub static VICTIM_OF_HABIT: CardDef = CardDef {
    name: "Victim of Habit",
    modes: &[ModeDef {
        terms: Some(Terms::PreyAshCard),
        ..action_at(
            &[Requirement::PreyAshAnyNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::RememberAshNamed,
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[
            Effect::LockSelf,
            Effect::RemoveNamedFromPreyAsh { copies: 3, pool: 1 },
        ],
    )],
    ..CARD
};

/// "+3 stealth action. [for] Put this card on this vampire. In combat, this
/// vampire may heal aggravated damage by burning 3 blood per point healed.
/// Burn this card if this vampire goes to torpor. [FOR] As above, but burn
/// only 2 blood per point." Healed in the damage step, one point a use;
/// double against Sword of Nuln (LSJ 20031219, LSJ 20100527).
pub static REPAIR_THE_UNDEAD_FLESH: CardDef = CardDef {
    name: "Repair the Undead Flesh",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::PutOnActor,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(3),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::CardMode(0),
                Requirement::AggravatedDamagePending,
                Requirement::HostBloodAtLeast(3),
            ],
            &[Effect::HealAggravatedForBlood(3)],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::CardMode(1),
                Requirement::AggravatedDamagePending,
                Requirement::HostBloodAtLeast(2),
            ],
            &[Effect::HealAggravatedForBlood(2)],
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

/// "+1 stealth action. [pre] Search your library for an ally or retainer.
/// Show it to all players and put it in your hand (shuffle and discard
/// afterward). [PRE] Search your library for an ally. This vampire
/// recruits that ally (requirements and cost apply as normal). Shuffle
/// afterward." [PRE]: a recruit action (TOM 19960130), not one of a
/// specific type (ANK 20250526); the ally cannot act this turn (RBK
/// recruit-ally), is not canceled as played (ANK 20201229); requirements
/// not the action's (LSJ 20100303), never met as if (LSJ 20050119).
pub static THE_SUMMONING: CardDef = CardDef {
    name: "Summoning, The",
    modes: &[
        action_at(
            &[Requirement::LibraryAtLeast(1)],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::SearchLibraryToHand {
                    filter: CardFilter::AllyOrRetainer,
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
                Effect::SearchRecruit,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready primogen. Put this card on the
/// acting primogen. During the referendum of a political action, this
/// primogen can burn 1 blood to gain 1 vote. This primogen can burn this
/// card to play a card that requires a prince as if he or she were a
/// prince. This primogen can burn this card when a prince enters torpor to
/// receive (and contest) the same title as that prince. A vampire can have
/// only 1 Will of the Council." As a prince for that card only, no prince's
/// votes (LSJ 20101013, rules-qa 59.14); "this primogen": the bearer
/// still a primogen for each ability (rules-digest D31; rules-qa 9.1, 70.20).
pub static WILL_OF_THE_COUNCIL: CardDef = CardDef {
    name: "Will of the Council",
    modes: &[action_at(
        &[
            PRIMOGEN,
            Requirement::ActorWithout(Holding::Named("Will of the Council")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::Layer(Modifier::BurnToPlayAsPrince {
                bearer: TitleClass::Primogen,
            }),
            Effect::Layer(Modifier::MayTakeTorporedPrinceTitle {
                bearer: TitleClass::Primogen,
            }),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[
                PRIMOGEN,
                Requirement::PollingStep,
                Requirement::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [nec] Only usable by a vampire in torpor. Leave
/// torpor. If this action is blocked, there is no combat and if the blocking
/// minion can commit diablerie, they can diablerize this acting vampire.
/// [NEC] Rescue a vampire from torpor." Not the rulebook actions: no blood
/// paid (ANK 20181017); out of torpor before it resolves, either fizzles
/// unpaid (ANK 20220218, ANK 20210124, LSJ 20070411, LSJ 20090514).
pub static RESUME_THE_COIL: CardDef = CardDef {
    name: "Resume the Coil",
    modes: &[
        action_at(
            &[Requirement::ActorInTorpor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorLeavesTorpor,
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
            ],
        ),
    ],
    ..CARD
};

/// "This vampire gains 4 blood. Put this card on this vampire. This vampire
/// does not unlock as normal. Burn this card during your unlock phase."
/// Its next unlock phase skipped, the card burned in it; an infernal one
/// still pays its pool to unlock (LSJ 20050114).
pub static SHEEPDOG: CardDef = CardDef {
    name: "Sheepdog",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::ActorGainsBlood(4),
            Effect::PutOnActor,
            Effect::Layer(Modifier::HostDoesNotUnlock),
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

/// "[nec] Move a library card from your ash heap to your hand (discard down
/// afterward). [NEC] As above, and this is a +1 stealth action." (1 blood.)
/// The card named as the action is declared (LSJ 20010627).
pub static WHISPERS_FROM_THE_DEAD: CardDef = CardDef {
    name: "Whispers from the Dead",
    modes: &[
        action_at(
            &[Requirement::OwnAshNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AshCardOfToHand(CardFilter::Any),
            ],
        ),
        action_at(
            &[Requirement::OwnAshNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::AshCardOfToHand(CardFilter::Any),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [ser] Ⓓ Lock a ready minion controlled by your prey.
/// [SER] As above, and put 1 corruption counter on the target minion. If the
/// number of your corruption counters on the minion equals or exceeds their
/// capacity or cost, you can burn those counters to steal the target
/// minion." A locked minion too (ANK 20170303); the steal ignores the
/// card's requirements (TOM 19960226-1).
pub static REVELATION_OF_ECSTASY: CardDef = CardDef {
    name: "Revelation of Ecstasy",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::ControlledByPrey, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::ControlledByPrey, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
                Effect::CorruptTargetMayStealAtCapacity,
            ],
        ),
    ],
    ..CARD
};

/// "[chi] Ⓓ Unlock this vampire and lock a ready minion. [aus][chi] Ⓓ Put
/// this card on a ready minion and lock them. The attached minion does not
/// unlock as normal. During their unlock phase, they can burn 1 pool to
/// unlock. Burn this card after this acting vampire leaves the ready region
/// [AUS][CHI] As [aus][chi] above, but without the option to burn pool to
/// unlock." (2 blood.) A locked minion too; the pool its controller's.
pub static NIGHTMARE_CURSE: CardDef = CardDef {
    name: "Nightmare Curse",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::UnlockActor,
                Effect::LockTarget,
            ],
        ),
        NIGHTMARE_CURSE_PUT,
        NIGHTMARE_CURSE_PUT,
    ],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[
            Requirement::CardMode(1),
            Requirement::HostLocked,
            Requirement::PoolAtLeast(1),
        ],
        &[Effect::PayPool(1), Effect::UnlockHost],
    )],
    riders: &[Rider {
        hook: Hook::ByLeavesReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

const NIGHTMARE_CURSE_PUT: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::ActorReady]),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::PutOnTarget,
        Effect::LockTarget,
        Effect::Layer(Modifier::HostDoesNotUnlock),
    ],
);

/// "[ser] Ⓓ Put this card on a ready vampire; you still control this card.
/// During your master phase, you can add 1 counter to this card. During your
/// minion phase, if the number of counters on this card equals or exceeds
/// the amount of blood on the attached vampire, you can burn the counters to
/// unlock and take control of them until the end of the turn. [SER] As
/// above, and this card comes into play with 1 counter." (1 blood.) On one's
/// own vampire undirected, used to unlock it (LSJ 20010828, ANK 20180917);
/// each copy apart (LSJ 20010227); at any point of the minion phase (LSJ
/// 20001201), nothing in between (PIB 20121028); the card stays.
pub static TEMPTATION: CardDef = CardDef {
    name: "Temptation",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StillYours,
                Effect::PutOnTarget,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StillYours,
                Effect::PutOnTarget,
                Effect::EnterWithCounters(1),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::AddCounter(1)],
        ),
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[
                    Requirement::OwnMinionPhase,
                    Requirement::CountersAtLeastHostBlood,
                ],
                &[Effect::RemoveAllSourceCounters, Effect::TakeControlOfHost],
            )
        },
    ],
    ..CARD
};

/// "+1 stealth action. [nec] Hunt, or burn a wraith to hunt with +3 hunt
/// (this is a directed action if you do not control the wraith). [NEC] As
/// above, with an additional +1 hunt." The +1 on either hunt; the wraith an
/// ally or a retainer, chosen as declared; a special hunt, once each turn
/// (rulebook).
pub static SOUL_FEASTING: CardDef = CardDef {
    name: "Soul Feasting",
    lines: &[0, 0, 0, 1, 1, 1],
    modes: &[
        action_at(
            &[Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::HuntAt(0),
            ],
        ),
        action_at(
            &[Requirement::ActorVampire],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetAlly,
                    Requirement::TargetAllyOf(&[Label::Wraith]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::BurnTargetMinion,
                Effect::HuntAt(3),
            ],
        ),
        action_at(
            &[Requirement::ActorVampire],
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
                Effect::HuntAction,
                Effect::BurnTargetCard,
                Effect::HuntAt(3),
            ],
        ),
        action_at(
            &[Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::HuntAt(1),
            ],
        ),
        action_at(
            &[Requirement::ActorVampire],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetAlly,
                    Requirement::TargetAllyOf(&[Label::Wraith]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::BurnTargetMinion,
                Effect::HuntAt(4),
            ],
        ),
        action_at(
            &[Requirement::ActorVampire],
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
                Effect::HuntAction,
                Effect::BurnTargetCard,
                Effect::HuntAt(4),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [qui] Ⓓ Burn a hunting ground. [QUI] Ⓓ Burn all
/// hunting grounds controlled by other Methuselahs." [qui] directed at the
/// card's controller, one's own undirected (LSJ 20090324); [QUI] directed at
/// every other Methuselah (as Sowing Dissension, PIB 20150821), offered with
/// none to burn.
pub static POISON_THE_WELL_OF_LIFE: CardDef = CardDef {
    name: "Poison the Well of Life",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::HasLabel(
                    Label::HuntingGround,
                ))],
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
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnOthersInPlayLabeled(Label::HuntingGround),
            ],
        ),
    ],
    ..CARD
};

/// "[aus][qui] Ⓓ Bleed with +1 bleed. If this action is blocked, the
/// blocking minion's controller discards 2 cards at random before block
/// resolution. Those cards are not replaced until after this action.
/// [AUS][QUI] As above, but bleed with +2 bleed." Applied before any other
/// card or effect (group "Triggered by block"), even if the action is then
/// ended (RTR 19991206).
pub static TRUTH_OF_BLOOD: CardDef = CardDef {
    name: "Truth of Blood",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                PLUS_ONE_BLEED,
                Effect::BlockerControllerDiscardsAtRandomHeld(2),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(2, false),
                Effect::BlockerControllerDiscardsAtRandomHeld(2),
            ],
        ),
    ],
    ..CARD
};

/// "[nec] Move a vampire from your ash heap to your uncontrolled region.
/// [NEC] Move a vampire from your ash heap to your ready region with 1
/// blood." (2 blood.) Named as the action is declared; a crypt card (a
/// burned mummy too, LSJ 20071014; a created vampire's card never, LSJ
/// 20020115); its former effects gone (LSJ 20040726).
pub static POSSESSION: CardDef = CardDef {
    name: "Possession",
    modes: &[
        ModeDef {
            terms: Some(Terms::OwnAshVampire),
            ..action_at(
                &[Requirement::OwnAshVampire],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::NamedAshVampireTo { ready_blood: None },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::OwnAshVampire),
            ..action_at(
                &[Requirement::OwnAshVampire],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::NamedAshVampireTo {
                        ready_blood: Some(1),
                    },
                ],
            )
        },
    ],
    ..CARD
};

/// Set's Curse's ally: "it becomes an animal ally with 3 life, 2 strength
/// and 0 bleed. This ally cannot play action cards and cannot have or use
/// equipment or retainers."
const SETS_CURSE_ALLY: crate::library::Body = crate::library::Body {
    life: 3,
    strength: 2,
    bleed: 0,
};

/// "+1 stealth action. [ser] Ⓓ Burn an ally or retainer controlled by any
/// Methuselah to put this card in play; it becomes an animal ally with 3
/// life, 2 strength and 0 bleed. This ally cannot play action cards and
/// cannot have or use equipment or retainers. [SER] As above, but burn a
/// vampire with capacity 2 or less to put this card in play." (2 blood.)
/// Not burned (Ilomba), not put in play (ANK 20190422); burned then
/// shuffled, both apply (ANK 20200813); an ally costing 0 (LSJ 20080804).
pub static SETS_CURSE: CardDef = CardDef {
    name: "Set's Curse",
    lines: &[0, 0, 1],
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
                Effect::BecomesAllyIfTargetBurned(SETS_CURSE_ALLY),
                Effect::Layer(Modifier::BearerSubtypeOnly(Label::Animal)),
                Effect::Layer(Modifier::NoEquipmentOrRetainers),
                Effect::Layer(Modifier::BearerNoActionCards),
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
                Effect::BurnTargetCard,
                Effect::BecomesAllyIfTargetBurned(SETS_CURSE_ALLY),
                Effect::Layer(Modifier::BearerSubtypeOnly(Label::Animal)),
                Effect::Layer(Modifier::NoEquipmentOrRetainers),
                Effect::Layer(Modifier::BearerNoActionCards),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetCapacityAtMost(2),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
                Effect::BecomesAllyIfTargetBurned(SETS_CURSE_ALLY),
                Effect::Layer(Modifier::BearerSubtypeOnly(Label::Animal)),
                Effect::Layer(Modifier::NoEquipmentOrRetainers),
                Effect::Layer(Modifier::BearerNoActionCards),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [cel][qui] Put this card on this vampire. Blood this
/// vampire spends to play cards requiring Celerity [cel] or Quietus [qui]
/// can be put on this card instead of returning to the blood bank. During
/// your unlock phase, you can move 1 blood from this card to this vampire.
/// [CEL][QUI] As above, but you can move 2 blood." A card's paid cost, its
/// played mode requiring either at any level; up to the blood there.
pub static RETAIN_THE_QUICK_BLOOD: CardDef = CardDef {
    name: "Retain the Quick Blood",
    modes: &[RETAIN_THE_QUICK_BLOOD_MODE, RETAIN_THE_QUICK_BLOOD_MODE],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardMode(0), Requirement::CountersAtLeast(1)],
            &[Effect::CountersToHostBlood(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardMode(1), Requirement::CountersAtLeast(1)],
            &[Effect::CountersToHostBlood(2)],
        ),
    ],
    ..CARD
};

const RETAIN_THE_QUICK_BLOOD_MODE: ModeDef = action_at(
    &[Requirement::ActorVampire],
    None,
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::AddStealth(1),
        Effect::PutOnActor,
        Effect::Layer(Modifier::SpentBloodToCard(&["cel", "qui"])),
    ],
);

/// "+1 stealth action. [cel] Ⓓ Choose a card by name. Your prey must
/// discard a copy of that card, if possible. [CEL] As above, and if your
/// prey discards a copy, this vampire may burn 1 blood to burn 1 of your
/// prey's pool." The name chosen as declared, any library card's; the
/// burn an effect at resolution, offered with the blood.
pub static PRECISION: CardDef = CardDef {
    name: "Precision",
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyCardName),
            ..action_at(
                &[],
                target(TargetKind::Seat, &[Requirement::TargetPrey]),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::TargetDiscardsNamed { then: None },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyCardName),
            ..action_at(
                &[],
                target(TargetKind::Seat, &[Requirement::TargetPrey]),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::TargetDiscardsNamed { then: Some((1, 1)) },
                ],
            )
        },
    ],
    ..CARD
};

/// "Ⓓ Put this card on a ready unique non-wraith non-zombie minion who does
/// not already have a Shell Break. If the attached minion is about to be
/// burned, move this card to this acting Giovanni; it becomes a wraith
/// retainer with 2 life who is immune to non-aggravated damage and whose
/// employer gets +1 bleed and +1 intercept." (Giovanni.) Any burn of its
/// bearer; its Giovanni gone, it burns with it; immune: damage not
/// inflicted, unpreventable too (LSJ 20010627, LSJ 20010629, LSJ
/// 20090304-1).
pub static SHELL_BREAK: CardDef = CardDef {
    name: "Shell Break",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::TargetUniqueMinion,
                Requirement::TargetSubtypeNotIn(&[Label::Wraith, Label::Zombie]),
                Requirement::TargetWithout(Holding::Named("Shell Break")),
            ],
        ),
        &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::BearerBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BecomesRetainerOnBy {
            life: 2,
            subtype: Label::Wraith,
            layers: &[
                Modifier::RetainerImmuneNonAggravated,
                Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                },
                Modifier::Bearer {
                    stat: Stat::Intercept,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                },
            ],
        }],
    }],
    ..CARD
};

/// Spell of Life's mummy: "a unique mummy ally with life equal to capacity,
/// 2 strength and 1 bleed who can enter combat with a minion as a Ⓓ
/// action"; unique by its card's name (LSJ 20070928-2, LSJ 20071001-2).
static SPELL_OF_LIFE_MUMMY: crate::state::Represent = crate::state::Represent {
    subtype: Label::Mummy,
    life: None,
    strength: 2,
    bleed: 1,
    stealth: 0,
    named: true,
    rush: true,
};

/// "+1 stealth action. Only one Spell of Life can be played each turn. Put
/// this card in play. You can burn five copies of this card in play to put
/// up to five vampires from your uncontrolled region in play; each becomes
/// a unique mummy ally with life equal to capacity, 2 strength and 1 bleed
/// who can enter combat with a minion as a Ⓓ action." (Ministry.) The
/// copies anyone's (LSJ 20090428); a mummy burned is a vampire in its ash
/// heap (LSJ 20071014); Wormwood does not reach them (LSJ 20100716).
pub static SPELL_OF_LIFE: CardDef = CardDef {
    name: "Spell of Life",
    modes: &[action_at(
        &[Requirement::NotPlayedThisTurn],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
        ],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[Requirement::CopiesInPlayAtLeast(5)],
        &[Effect::BurnCopiesToRepresentUncontrolled {
            copies: 5,
            up_to: 5,
            of: &SPELL_OF_LIFE_MUMMY,
        }],
    )],
    ..CARD
};

/// "+1 stealth action. Unlock a younger Toreador antitribu and this acting
/// vampire. You may play only one Patronage per turn." (1 pool; Toreador
/// antitribu.) Any Methuselah's, in torpor too (rules-qa 121.48).
pub static PATRONAGE: CardDef = CardDef {
    name: "Patronage",
    modes: &[action_at(
        &[Requirement::NotPlayedThisTurn],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Toreador antitribu"),
                Requirement::Younger,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::UnlockTarget,
            Effect::UnlockActor,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put this card on a ready vampire controlled by
/// another Methuselah. The acting vampire can enter combat with the attached
/// vampire as a +1 stealth Ⓓ action. If the attached vampire is burned or
/// sent to torpor, this card is burned and the acting vampire gets +X votes,
/// where X is the number of non-contested votes this vampire has."
/// (Lasombra.) However it is burned (LSJ 19990119), before a diablerie's
/// blood hunt (LSJ 20050707); bonus votes counted, conditional ones and a
/// priscus ballot not (ANK 20211009, LSJ 20040518-2, LSJ 20041025).
pub static POLITICAL_STRUGGLE: CardDef = CardDef {
    name: "Political Struggle",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::ActorReady,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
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
    riders: &[Rider {
        hook: Hook::HostBurnedOrToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ChosenGainsHostVotes, Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. [aus] For the remainder of this turn, you may look at
/// all Methuselahs' hands. [AUS] Put this card on the acting vampire. The
/// vampire with this card gets +2 bleed. A vampire can have only one Pulse
/// of the Canaille." (3 blood.)
pub static PULSE_OF_THE_CANAILLE: CardDef = CardDef {
    name: "Pulse of the Canaille",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PeekEachHandThisTurn,
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Pulse of the Canaille",
            ))],
            None,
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

/// "+1 stealth action. Requires a ready vampire. Ⓓ Enter combat with an ally
/// controlled by your prey. The acting vampire gets +2 strength in that
/// combat."
pub static PURITY_OF_THE_BEAST: CardDef = CardDef {
    name: "Purity of the Beast",
    modes: &[action_at(
        &[Requirement::ActorVampire],
        target(
            TargetKind::Minion,
            &[
                Requirement::ControlledByPrey,
                Requirement::TargetAlly,
                Requirement::ActorReady,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::Strength(2)),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Move as much blood (or life) and/or equipment from
/// the acting minion to any ready vampires you control." One move at a
/// time, once per recipient (rules-qa 68.10); an ally moving its last life
/// is burned (rules-qa 73.5).
pub static RAVE: CardDef = CardDef {
    name: "Rave",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodMovesFromActing { equipment: true },
        ],
    )],
    ..CARD
};

/// "Each Ventrue antitribu in your uncontrolled region gains 1 blood from
/// the blood bank." (Ventrue antitribu.)
pub static RECRUITING_PARTY: CardDef = CardDef {
    name: "Recruiting Party",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::BloodToOwnUncontrolled {
                filter: &[Requirement::TargetClan("Ventrue antitribu")],
                n: 1,
            },
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Only usable by a vampire in torpor. Usable by a
/// locked vampire. The acting vampire leaves torpor. If this action is
/// blocked, there is no combat. If the blocking minion is a vampire who can
/// commit diablerie, that vampire may diablerize the acting vampire."
/// (Tremere antitribu.) No blood paid (ANK 20181017); out of torpor before
/// it resolves, it fizzles (ANK 20220218).
pub static RECURE_OF_THE_HOMELAND: CardDef = CardDef {
    name: "Recure of the Homeland",
    modes: &[action_at(
        &[
            Requirement::ActorInTorpor,
            Requirement::ActorVampire,
            Requirement::MayBeLocked,
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::ActorLeavesTorpor,
        ],
    )],
    ..CARD
};

/// "[dem] Ⓓ Put this card on an ally. The attached ally does not unlock as
/// normal. Their controller can burn 1 pool during their unlock phase to
/// unlock the attached ally. [DEM] Ⓓ Steal an ally controlled by another
/// Methuselah." (1 blood.) The stolen ally's requirements do not apply (TOM
/// 19960226-1).
pub static RESTRUCTURE: CardDef = CardDef {
    name: "Restructure",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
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
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::HostLocked, Requirement::PoolAtLeast(1)],
        &[Effect::PayPool(1), Effect::UnlockHost],
    )],
    ..CARD
};

/// "[pro] Put this card on the acting vampire. The vampire with this card
/// gets an optional maneuver each combat. A vampire may have only one Shadow
/// of the Beast. [PRO] As above, and this vampire gets an optional press
/// each combat." (1 blood.)
pub static SHADOW_OF_THE_BEAST: CardDef = CardDef {
    name: "Shadow of the Beast",
    modes: &[
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Shadow of the Beast",
            ))],
            None,
            &[Effect::DeclareAction(ActionKind::Card), Effect::PutOnActor],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named(
                "Shadow of the Beast",
            ))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnActor,
                Effect::Layer(Modifier::HostCombatPress(1)),
            ],
        ),
    ],
    abilities: &[MANEUVER_EACH_COMBAT],
    ..CARD
};

/// "+1 stealth action. X is the number of Sibyl's Tongues in your ash heap.
/// Choose a card by name. Search your library for a copy of the chosen
/// card, reveal it and move it to your hand (shuffle and discard down
/// afterward)." (X blood; Malkavian antitribu.) The name any library
/// card's, chosen as declared (rules-qa 121.121); X read as the cost is
/// paid, this copy not yet in the ash heap.
pub static SIBYLS_TONGUE: CardDef = CardDef {
    name: "Sibyl's Tongue",
    x_counts: Some(XCount::CopiesInOwnAsh),
    modes: &[ModeDef {
        terms: Some(Terms::AnyCardName),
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

/// "+1 stealth action. Requires a ready Sabbat vampire. Put this card on the
/// acting vampire; he or she takes one point of aggravated damage (not
/// preventable). You may burn this card when this vampire declares an
/// action to make that action unblockable."
pub static SUNRISE_SERVICE: CardDef = CardDef {
    name: "Sunrise Service",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ActorTakesAggravated {
                damage: 1,
                avoid_for: 0,
            },
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[Requirement::ActorActing],
        &[Effect::BurnSelf, Effect::Unblockable],
    )],
    ..CARD
};

/// Total Insanity's target: "an ally or younger vampire".
const TOTAL_INSANITY_TARGET: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::AllyOrYounger]);

/// Total Insanity's "-1 stealth".
const TOTAL_INSANITY_STEALTH: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Stealth,
    n: -1,
    during: &[],
    who: Bearer::Any,
});

/// "[dem] Ⓓ Put this card on an ally or younger vampire. The attached minion
/// gets -1 stealth. During their unlock phase, add 1 counter to this card.
/// Burn this card if it has 3 counters. [DEM] As above, and the attached
/// minion cannot play action cards." Their unlock phase: the attached
/// minion's controller's, who controls the card.
pub static TOTAL_INSANITY: CardDef = CardDef {
    name: "Total Insanity",
    modes: &[
        action_at(
            &[],
            TOTAL_INSANITY_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                TOTAL_INSANITY_STEALTH,
            ],
        ),
        action_at(
            &[],
            TOTAL_INSANITY_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                TOTAL_INSANITY_STEALTH,
                Effect::Layer(Modifier::BearerNoActionCards),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1), Effect::BurnSelfAtCounters(3)],
    }],
    ..CARD
};

/// "+1 stealth action. Requires an archbishop, priscus, cardinal or regent.
/// Ⓓ Put this card on a vampire who is not an archbishop, priscus, cardinal
/// or regent. Any vampire may enter combat with that vampire as a +1
/// stealth Ⓓ action." Any Methuselah's vampire but its controller's
/// (rules-qa 17.3, 52.6).
pub static WAR_PARTY: CardDef = CardDef {
    name: "War Party",
    modes: &[action_at(
        &[SABBAT_HIGH_TITLE],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetTitleNotIn(SABBAT_HIGH),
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

/// "+1 stealth action. [aus] Burn 1 blood to unlock a younger vampire.
/// [obe] Add 1 life to an ally who has fewer life than their starting life.
/// [OBE] As [obe] above, and unlock that ally during the next discard
/// phase." [aus]'s blood is an effect, not a cost (ANK 20210226).
pub static PANACEA: CardDef = CardDef {
    name: "Panacea",
    modes: &[
        action_at(
            &[Requirement::ActorBloodAtLeast(1)],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnActorBlood(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAllyHurt]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAllyHurt]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
                Effect::UnlockTargetAtDiscard,
            ],
        ),
    ],
    ..CARD
};

/// "[ani] This vampire burns 1 blood to unlock an ally. [val] Ⓓ Bleed with
/// +1 bleed. [VAL] +1 stealth action. Add 1 life from the blood bank to an
/// ally that has fewer life than his or her starting amount." [ani]'s
/// blood is an effect, not a cost (ANK 20210226).
pub static RAYZEELS_SONG: CardDef = CardDef {
    name: "Rayzeel's Song",
    modes: &[
        action_at(
            &[Requirement::ActorBloodAtLeast(1)],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnActorBlood(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAllyHurt]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [for] This vampire gains 2 blood. [val] Rescue a
/// vampire from torpor. [VAL] As [val] above, and the rescued vampire gains
/// 1 blood." No rulebook rescue: no blood paid for it (ANK 20181017); a
/// rescue to every rescue reader (owner, rules-qa 124.204).
pub static SENSE_VITALITY: CardDef = CardDef {
    name: "Sense Vitality",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorGainsBlood(2),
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

/// "+1 stealth action. [aus] Put this card on a minion you control. The
/// minion with this card gets +2 intercept. Burn this card during your
/// unlock phase. [AUS] Put this card into play. Each of your minions gets +1
/// intercept. Burn this card during your next unlock phase."
pub static PSYCHIC_PROJECTION: CardDef = CardDef {
    name: "Psychic Projection",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::Controlled]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Intercept,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::Layer(Modifier::OwnMinionsStat {
                    stat: Stat::Intercept,
                    n: 1,
                    vampires: false,
                    during: &[],
                }),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. Choose a younger Gargoyle. That Gargoyle loses any
/// existing slave status and becomes a slave to this acting vampire's clan.
/// Take control of the Gargoyle if another Methuselah controls him or her,
/// move the Gargoyle to your ready region, and unlock him or her." Either
/// clan plays it (ANK 20190203).
pub static REINDOCTRINATION: CardDef = CardDef {
    name: "Reindoctrination",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gargoyle"),
                Requirement::Younger,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::EnslaveTargetToActingClan,
            Effect::StealTargetVampire,
            Effect::TargetLeavesTorpor,
            Effect::UnlockTarget,
        ],
    )],
    ..CARD
};

/// "Ⓓ Put this card on an ally or younger vampire who is not Malkavian or
/// Malkavian antitribu. Put X riddle counters on this card, where X is half
/// the capacity of the acting vampire (round down). The minion with this
/// card burns 1 riddle counter instead of unlocking during his or her
/// unlock phase. Burn this card when it has no counters. You may not play
/// this card if another Riddle Phantastique is in play."
pub static RIDDLE_PHANTASTIQUE: CardDef = CardDef {
    name: "Riddle Phantastique",
    modes: &[action_at(
        &[Requirement::NoCopyInPlay],
        target(
            TargetKind::Minion,
            &[
                Requirement::AllyOrYounger,
                Requirement::TargetNotOfClan("Malkavian"),
                Requirement::TargetNotOfClan("Malkavian antitribu"),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::PutOnTarget,
            Effect::CountersFromActorCapacity { half: true },
            Effect::Layer(Modifier::CounterInsteadOfUnlock),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Put this card on this acting Akunanse. If this action
/// is successful, unlock the acting vampire at the end of the turn. While
/// this Akunanse is ready, your hand size is one card larger. A vampire may
/// have only one Wise Spider."
pub static WISE_SPIDER: CardDef = CardDef {
    name: "Wise Spider",
    modes: &[action_at(
        &[Requirement::ActorWithout(Holding::Named("Wise Spider"))],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
            Effect::Layer(Modifier::HandSizeWhileBearer {
                n: 1,
                who: Bearer::Clan("Akunanse"),
            }),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a ready Laibon. Move 1 blood from the blood
/// bank to any other Laibon. Alternatively, if this Laibon is a magaji, Ⓓ
/// lock two ready Laibon who belong to the same clan (as each other) and
/// are controlled by the same Methuselah (as each other)."
pub static SIRES_COMMAND_CHILDER_INHERIT: CardDef = CardDef {
    name: "Sires Command, Childer Inherit",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[Requirement::ActorSectIn(&[Sect::Laibon])],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetSect(Sect::Laibon),
                    Requirement::OtherThanActor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
        ModeDef {
            terms: Some(Terms::SecondTarget { paired: true }),
            ..action_at(
                &[
                    Requirement::ActorSectIn(&[Sect::Laibon]),
                    Requirement::ActorTitleIn(&[TitleClass::Magaji]),
                ],
                target(
                    TargetKind::Minion,
                    &[
                        Requirement::TargetVampire,
                        Requirement::TargetSect(Sect::Laibon),
                        Requirement::ActorReady,
                    ],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::LockTargets,
                ],
            )
        },
    ],
    ..CARD
};

/// "[dom] Ⓓ Lock a minion. [myt] Ⓓ Put this card on a ready minion. The
/// acting vampire gets +2 intercept when attempting to block that minion.
/// Any minion can burn this card as an action. [MYT] As [myt] above, and
/// the minion with this card gets -1 bleed when bleeding this acting
/// vampire's controller."
pub static STEAL_THE_MIND: CardDef = CardDef {
    name: "Steal the Mind",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[Effect::DeclareAction(ActionKind::Card), Effect::LockTarget],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ByInterceptVsBearer(2)),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ByInterceptVsBearer(2)),
                Effect::Layer(Modifier::BearerBleedAgainstByController(-1)),
            ],
        ),
    ],
    abilities: &[burn_this_by(&[])],
    ..CARD
};

/// "+1 stealth action. Requires a ready magaji. Put this card in play. When a
/// vampire successfully takes an action directed at you, that vampire takes
/// 1 unpreventable damage (after resolving the action). Any vampire may burn
/// this card (and take no damage from it) as a Ⓓ action. A Methuselah may
/// have only one Travelers Obey the Tenets."
pub static TRAVELERS_OBEY_THE_TENETS: CardDef = CardDef {
    name: "Travelers Obey the Tenets",
    modes: &[action_at(
        &[
            Requirement::ActorTitleIn(&[TitleClass::Magaji]),
            Requirement::OnePerMethuselah,
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::Layer(Modifier::DamagesSuccessfulDirectedVampires(1)),
        ],
    )],
    abilities: &[burn_this_by(&[Requirement::ActorVampire])],
    ..CARD
};

/// "+1 stealth action. Only usable if an ally or retainer has been burned
/// from play since your last turn. [val] Move the ally or retainer card from
/// your ash heap to your hand. [obe] Move the retainer card from an ash heap
/// to this vampire, with life equal to its starting life. If it requires a
/// Discipline, use the basic level. [OBE] As [obe] above, but move the ally
/// card instead and put it in your ready region, unlocked." Burned from
/// play only (LSJ 20011216-1); any heap, undirected (LSJ 20010627, ANK
/// 20180202).
pub static RESURRECTION: CardDef = CardDef {
    name: "Resurrection",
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
            terms: Some(Terms::AnyAshPick(AshPick::BurnedSinceYourLastTurnOf(
                CardType::Retainer,
            ))),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(
                    AshPick::BurnedSinceYourLastTurnOf(CardType::Retainer),
                )],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::AshMinionCardToPlay,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::BurnedSinceYourLastTurnOf(
                CardType::Ally,
            ))),
            ..action_at(
                &[Requirement::AshPickInAnyAsh(
                    AshPick::BurnedSinceYourLastTurnOf(CardType::Ally),
                )],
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

/// "+1 stealth action. If this hunt is successful, unlock this vampire.
/// [obf] Remove a minion or retainer in any Methuselah's ash heap from the
/// game to hunt. [spi] As [obf] above, but at +1 hunt. [SPI] As [spi] above,
/// and you gain 1 pool." A hunt action (ANK 20200421), undirected at any
/// heap (LSJ 20010627, ANK 20180202).
pub static VULTURES_BUFFET: CardDef = CardDef {
    name: "Vulture's Buffet",
    modes: &[
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::MinionOrRetainer)),
            ..action_at(
                &[
                    Requirement::ActorVampire,
                    Requirement::AshPickInAnyAsh(AshPick::MinionOrRetainer),
                ],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::RemoveAshPick,
                    Effect::HuntAt(0),
                    Effect::UnlockActorIfHuntSuccessful,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::MinionOrRetainer)),
            ..action_at(
                &[
                    Requirement::ActorVampire,
                    Requirement::AshPickInAnyAsh(AshPick::MinionOrRetainer),
                ],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::RemoveAshPick,
                    Effect::HuntAt(1),
                    Effect::UnlockActorIfHuntSuccessful,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::AnyAshPick(AshPick::MinionOrRetainer)),
            ..action_at(
                &[
                    Requirement::ActorVampire,
                    Requirement::AshPickInAnyAsh(AshPick::MinionOrRetainer),
                ],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::RemoveAshPick,
                    Effect::HuntAt(1),
                    Effect::GainPool(1),
                    Effect::UnlockActorIfHuntSuccessful,
                ],
            )
        },
    ],
    ..CARD
};

const MORTAL_OR_GHOUL_RETAINER: Requirement = Requirement::AnyOf(&[
    &[Requirement::TargetCard(CardFilter::Labeled(
        CardType::Retainer,
        Label::Mortal,
    ))],
    &[Requirement::TargetCard(CardFilter::Labeled(
        CardType::Retainer,
        Label::Ghoul,
    ))],
]);

const PUTRESCENT_SERVITUDE_ALLY: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::PutOnTarget,
    Effect::BloodToTarget(1),
    Effect::Layer(Modifier::PlaysAsVampire(LEECH_GRANT)),
];

/// "+1 stealth action. [thn] Move any mortal or ghoul retainer you control
/// to this vampire, or put this card on a mortal or ghoul ally you control.
/// This ally gains 1 life, and he or she may play cards that require basic
/// Potence [pot] as a vampire. [THN] Ⓓ As above, but take any mortal or
/// ghoul retainer or put this card on any mortal or ghoul ally and take
/// control of that ally." Leech's grant (ANK 20180111, LSJ 20011217, LSJ
/// 19980303, LSJ 20020218); requirements do not apply to the ally taken
/// (TOM 19960226-1).
pub static PUTRESCENT_SERVITUDE: CardDef = CardDef {
    name: "Putrescent Servitude",
    lines: &[0, 0, 1, 1],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[MORTAL_OR_GHOUL_RETAINER, Requirement::TargetOnOwnMinion],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetCardToActor,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(&[Label::Mortal, Label::Ghoul]),
                ],
            ),
            PUTRESCENT_SERVITUDE_ALLY,
        ),
        action_at(
            &[],
            target(TargetKind::Card, &[MORTAL_OR_GHOUL_RETAINER]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetCardToActor,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetAllyOf(&[Label::Mortal, Label::Ghoul]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::StealTargetAlly,
                Effect::BloodToTarget(1),
                Effect::Layer(Modifier::PlaysAsVampire(LEECH_GRANT)),
            ],
        ),
    ],
    ..CARD
};

/// "[ani] +1 stealth action. Move 1 or more blood from this vampire to
/// another vampire. [obe] As [ani] above, and unlock this acting vampire.
/// [OBE] Ⓓ Put this card on an ally or younger vampire. The attached minion
/// cannot perform actions, block or play reaction cards. During the
/// attached minion's unlock phase, burn this card unless this acting
/// vampire burns 2 blood."
pub static UNBURDENING_THE_BESTIAL_SOUL: CardDef = CardDef {
    name: "Unburdening the Bestial Soul",
    modes: &[
        ModeDef {
            terms: Some(Terms::BloodRange {
                min: 1,
                max: u8::MAX,
            }),
            ..action_at(
                &[Requirement::ActorBloodAtLeast(1)],
                target(
                    TargetKind::Minion,
                    &[Requirement::TargetVampire, Requirement::OtherThanActor],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::ActorBloodToTargetX,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::BloodRange {
                min: 1,
                max: u8::MAX,
            }),
            ..action_at(
                &[Requirement::ActorBloodAtLeast(1)],
                target(
                    TargetKind::Minion,
                    &[Requirement::TargetVampire, Requirement::OtherThanActor],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::ActorBloodToTargetX,
                    Effect::UnlockActor,
                ],
            )
        },
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::AllyOrYounger]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::OnlyActions(&[])),
                Effect::Layer(Modifier::HostCannotBlock),
                Effect::Layer(Modifier::BearerNoReactions),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(2)],
        effects: &[Effect::ByBurnsBloodOrThisBurns(2)],
    }],
    ..CARD
};

/// "+1 stealth action. Put this card on the acting Ahrimane. This Ahrimane
/// gets +1 strength and -1 stealth and gets an optional maneuver each
/// combat. He or she cannot use equipment and cannot have retainers (any
/// retainers on this vampire are burned). A vampire can have only one The
/// Wildebeest."
pub static THE_WILDEBEEST: CardDef = CardDef {
    name: "Wildebeest, The",
    modes: &[action_at(
        &[Requirement::ActorWithout(Holding::Named("Wildebeest, The"))],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::BurnActorRetainers,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Clan("Ahrimane"),
            }),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: -1,
                during: &[],
                who: Bearer::Clan("Ahrimane"),
            }),
            Effect::Layer(Modifier::BearerCannotUseEquipment),
            Effect::Layer(Modifier::NoRetainersHeld),
        ],
    )],
    abilities: &[ModeDef {
        requires: &[Requirement::HostClan("Ahrimane")],
        ..MANEUVER_EACH_COMBAT
    }],
    ..CARD
};

/// "+1 stealth action. Requires a ready magaji. Put this card on this magaji
/// and unlock him or her. The magaji with this card gets +1 intercept when
/// attempting to block vampires. If this magaji is locked, he or she may
/// attempt to block a vampire as if unlocked. Burn this card if this magaji
/// attempts to block a vampire but is not successful. A vampire may have
/// only one No Secrets From the Magaji." Not a wake: no reaction while
/// locked (LSJ 20070208).
pub static NO_SECRETS_FROM_THE_MAGAJI: CardDef = CardDef {
    name: "No Secrets From the Magaji",
    modes: &[action_at(
        &[
            Requirement::ActorTitleIn(&[TitleClass::Magaji]),
            Requirement::ActorWithout(Holding::Named("No Secrets From the Magaji")),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
            Effect::UnlockActor,
            Effect::Layer(Modifier::HostInterceptVsVampires {
                n: 1,
                who: Bearer::Title(TitleClass::Magaji),
            }),
            Effect::Layer(Modifier::HostBlocksVampiresLocked(Bearer::Title(
                TitleClass::Magaji,
            ))),
            Effect::Layer(Modifier::BurnsWhenHostFailsToBlockVampire),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Do not replace until your unlock phase. [nec] Move
/// one library card from your ash heap to your hand (discard down
/// afterward). [myt] Each other Methuselah can draw 2 cards. You draw 5
/// cards (discard down afterward). [MYT] As [myt] above, but you can put any
/// of the cards you discard on the top of your library instead of in your
/// ash heap." [nec] The card named as the action is declared (LSJ
/// 20010627); replaced before cards unlock (ANK 20200629-2); [myt] the
/// others choose and draw before the player draws (the printed order).
pub static PANDORAS_WHISPER: CardDef = CardDef {
    name: "Pandora's Whisper",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[
        action_at(
            &[Requirement::OwnAshNotEmpty],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::AshCardOfToHand(CardFilter::Any),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EachOtherMayDraw(2),
                Effect::DrawAfterOthers {
                    n: 5,
                    may_top: false,
                },
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::EachOtherMayDraw(2),
                Effect::DrawAfterOthers {
                    n: 5,
                    may_top: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// A card requiring Melpominee in hand beside the Echo itself, which
/// requires it too.
const ECHO_STORE: &[Requirement] = &[Requirement::HandHas(CardFilter::Discipline("mel"), 2)];

/// "+1 stealth action. [aus] Unlock a vampire with Melpominee [mel]. [mel]
/// Put this card in play with one card requiring Melpominee from your hand
/// on it, face down and out of play (you can look at the card at any
/// time). A vampire you control can burn this card to play the card on it
/// as if from your hand and as if they had basic Melpominee. [MEL] As [mel]
/// above, and the vampire can play the card as if they had superior
/// Melpominee." (1 blood.) Its other requirements the vampire's own (LSJ
/// 20051114); not replaced (LSJ 20081126); burned leaving play with its
/// card (LSJ 20021128).
pub static PERSISTENT_ECHO: CardDef = CardDef {
    name: "Persistent Echo",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetDiscipline("mel"),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            ECHO_STORE,
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::StoreOneFromHand(CardFilter::Discipline("mel")),
                Effect::VampiresPlayStoredAsIf {
                    discipline: "mel",
                    superior: false,
                },
            ],
        ),
        action_at(
            ECHO_STORE,
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::StoreOneFromHand(CardFilter::Discipline("mel")),
                Effect::VampiresPlayStoredAsIf {
                    discipline: "mel",
                    superior: true,
                },
            ],
        ),
    ],
    ..CARD
};

const ON_OWN_READY_ALLY: &[Requirement] = &[
    Requirement::TargetCardPlayedByOther,
    Requirement::TargetOnOwnMinion,
    Requirement::TargetOnAlly,
    Requirement::TargetOnReadyMinion,
];

const ON_OWN_READY_VAMPIRE: &[Requirement] = &[
    Requirement::TargetCardPlayedByOther,
    Requirement::TargetOnOwnMinion,
    Requirement::TargetOnVampire,
    Requirement::TargetOnReadyMinion,
];

/// Shadow of Taint's move, chosen as played (rules-digest D1).
const fn taint(on: &'static [Requirement], to: Holder, effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        terms: Some(Terms::CardDestination(to)),
        ..action_at(&[], target(TargetKind::Card, on), effects)
    }
}

const TAINT: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::TargetCardToChosen(Holder::Ally),
];

const TAINT_PLAYABLE: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::TargetCardToChosen(Holder::WherePlayable),
];

const TAINT_STEALTH: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::TargetCardToChosen(Holder::Ally),
];

const TAINT_PLAYABLE_STEALTH: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::TargetCardToChosen(Holder::WherePlayable),
];

/// "[dom] Ⓓ Move a card played by another Methuselah on an ally in your
/// ready region to another ally. [val] As [dom] above, or move a card
/// played by another Methuselah on a vampire in your ready region to
/// another minion on whom the card could be played. That minion cannot be a
/// vampire older than the vampire with the card. [VAL] As [val] above, and
/// this action is at +1 stealth." A move, not a play: no cost, the card
/// keeping its controller and counters.
pub static SHADOW_OF_TAINT: CardDef = CardDef {
    name: "Shadow of Taint",
    lines: &[0, 1, 1, 2, 2],
    modes: &[
        taint(ON_OWN_READY_ALLY, Holder::Ally, TAINT),
        taint(ON_OWN_READY_ALLY, Holder::Ally, TAINT),
        taint(ON_OWN_READY_VAMPIRE, Holder::WherePlayable, TAINT_PLAYABLE),
        taint(ON_OWN_READY_ALLY, Holder::Ally, TAINT_STEALTH),
        taint(
            ON_OWN_READY_VAMPIRE,
            Holder::WherePlayable,
            TAINT_PLAYABLE_STEALTH,
        ),
    ],
    ..CARD
};

/// "[dom] Ⓓ Bleed with +1 bleed. [obe] Ⓓ Bleed with +1 bleed and lock a
/// ready minion controlled by your prey (even if the target of the bleed is
/// changed). [OBE] +1 stealth action. Ⓓ Take control of a ready unlocked
/// minion until the end of the next action. That minion must bleed your
/// prey unless they must hunt." Its forced bleed before any other
/// non-mandatory action, ordered freely with the must-hunt hunts (rules-qa
/// 124.218; LSJ 20011216-2), a bleed card too (LSJ 20021121-2);
/// requirements do not apply to the minion taken (TOM 19960226-1).
pub static SPIRIT_MARIONETTE: CardDef = CardDef {
    name: "Spirit Marionette",
    modes: &[
        action_at(
            &[],
            None,
            &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                bleed(1, false),
                Effect::LockMinionOfPrey,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetUnlocked,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TakeControlOfTargetUntilNextActionEnd { forced_bleed: true },
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Requires a ready, titled, non-Red List vampire.
/// Choose a Red List minion. The chosen minion is no longer Red List." Any
/// Methuselah's minion, Red List however (printed, made, a card's), the
/// cards making it so burned (Trumped-Up Charges' "burn this card if the
/// minion is no longer Red List"); undirected aimed at one's own (rules-qa
/// 20.1).
pub static PRIORITY_SHIFT: CardDef = CardDef {
    name: "Priority Shift",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::ActorNotRedList,
        ],
        target(TargetKind::Minion, &[Requirement::TargetRedList]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::TargetNoLongerRedList,
        ],
    )],
    ..CARD
};

/// "[qui][ACTION] +1 stealth action. Add 1 life to an ally who has fewer
/// life than their starting life. [QUI][REACTION] Only usable during an
/// action requiring Dominate [dom] or Presence [pre] against a minion you
/// control. The action fails." Not while a block is attempted or after one
/// succeeded (ANK 20260316, LSJ 20041022); failed: reached resolution, not
/// blocked (ANK 20221205, ANK 20211015, LSJ 20070219).
pub static PURIFICATION: CardDef = CardDef {
    name: "Purification",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetAlly, Requirement::TargetAllyHurt],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToTargetToStart(1),
            ],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtYourMinion,
                Requirement::NoBlockAttempt,
                Requirement::AnyOf(&[
                    &[Requirement::ActionRequiresDiscipline("dom")],
                    &[Requirement::ActionRequiresDiscipline("pre")],
                ]),
            ],
            &[Effect::ActionFails],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. If this action succeeds, put this card on the acting
/// Gangrel. This vampire gets +1 strength. A vampire may have only one
/// Ritual Challenge card." (1 blood; Gangrel.) Put on after the play: a
/// Gangrel with one still plays it, the second to the ash heap (rules-qa
/// 99.2, D14).
pub static RITUAL_CHALLENGE: CardDef = CardDef {
    name: "Ritual Challenge",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActorOnlyOne,
            strength_on_bearer(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [obf][vic] Ⓓ Bleed. [OBF][VIC] Put this card on this
/// vampire. During an action this vampire performs, they can cancel a card
/// requiring Auspex [aus] as it is played, and its cost is not paid." Once
/// each action; the cancel rules (LSJ 20061207, LSJ 20080630, ANK 20190104,
/// LSJ 20030224, LSJ 20060106).
pub static SOUL_DECORATION: CardDef = CardDef {
    name: "Soul Decoration",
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
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
            ],
        ),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            &[
                Requirement::ActingIsHost,
                Requirement::PlayedRequiresDiscipline("aus"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        )
    }],
    ..CARD
};

/// "Requires a ready, titled, non-Red List vampire. Ⓓ Choose a ready ally
/// or a ready younger vampire. The chosen minion becomes Red List. That
/// minion may not attempt to block this action." No stealth printed;
/// younger as the acting player reads capacities.
pub static RED_LIST: CardDef = CardDef {
    name: "Red List",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::ActorNotRedList,
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::AnyOf(&[
                    &[Requirement::TargetAlly],
                    &[Requirement::TargetVampire, Requirement::Younger],
                ]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::TargetCannotBlock,
            Effect::TargetBecomesRedList,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Requires a non-sterile Ravnos with capacity 5 or
/// more. Put this card in play; it becomes a 2-capacity (non-unique) Ravnos
/// of the same sect as the acting Ravnos with basic Chimerstry [chi], and
/// must hunt this turn. You can put a master Discipline card from your hand
/// on this new vampire." (2 blood; Ravnos.) Not a vampire in the ash heap
/// (LSJ 20020115); moved to the uncontrolled region, still one (RTR
/// 19990712); to the crypt, burned (LSJ 20041201-2).
pub static TUMNIMOS: CardDef = CardDef {
    name: "Tumnimos",
    modes: &[action_at(
        &[
            Requirement::ActorNotSterile,
            Requirement::ActorCapacityAtLeast(5),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Of("Ravnos"),
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: true,
                idle: false,
                born: &crate::state::Born {
                    capacity: 2,
                    disciplines: &["chi"],
                    blood_cursed: false,
                    unique: false,
                },
            },
            Effect::MastersFromHandOntoNew(1),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put this card on a titled vampire. The vampire's
/// title is worth 1 less vote during referendums, and he or she gets -1
/// stealth when attempting political actions. This vampire's capacity is
/// reduced by 1. (A vampire's capacity cannot go below 1.) A vampire may
/// have only one Rastacourere." (1 pool.) The prisci sub-referendum
/// untouched (LSJ 20041202, ANK 20180307-1); the title read live.
pub static RASTACOURERE: CardDef = CardDef {
    name: "Rastacourere",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetTitleIn(&[TitleClass::Any]),
                Requirement::TargetWithout(Holding::Named("Rastacourere")),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostTitleVoteMinus(1)),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: -1,
                during: &[ActionKind::Political],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::HostCapacityDown(1)),
        ],
    )],
    ..CARD
};

/// "Requires a ready non-sterile vampire who is not Caitiff. Put this card
/// on a younger Caitiff. The vampire with this card is now considered to be
/// a member of the same clan as the acting vampire. He or she is no longer
/// considered Caitiff. His or her capacity increases by 1." (1 blood.) The
/// clan the actor's as it resolves, held by the card (rules-qa 104.3's
/// rule); younger compared before the +1.
pub static REVELATION_OF_THE_SIRE: CardDef = CardDef {
    name: "Revelation of the Sire",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorNotSterile,
            Requirement::ActorNotClan("Caitiff"),
        ],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Caitiff"),
                Requirement::Younger,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::PutOnTarget,
            Effect::TargetBecomesActingClan,
            Effect::Layer(Modifier::HostCapacity(1)),
        ],
    )],
    ..CARD
};

const NAME_FORGOTTEN_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::ActorReady,
        Requirement::TargetVampire,
        Requirement::TargetUniqueMinion,
    ],
);

/// "[tha] Ⓓ Put this card on a ready unique vampire. If the vampire with
/// this card is burned, he or she is removed from the game instead, and all
/// Methuselahs remove all other vampires with the same name in their
/// crypts, uncontrolled regions and ash heaps from the game as well
/// (shuffle all crypts afterward). [THA] As above, but this action is at +1
/// stealth." Every copy found (LSJ 20050611). A burn replacement: a
/// diablerie of its vampire is unsuccessful (rules-qa 121.20).
pub static THE_NAME_FORGOTTEN: CardDef = CardDef {
    name: "Name Forgotten, The",
    modes: &[
        action_at(
            &[],
            NAME_FORGOTTEN_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostForgottenWhenBurned),
            ],
        ),
        action_at(
            &[],
            NAME_FORGOTTEN_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostForgottenWhenBurned),
            ],
        ),
    ],
    ..CARD
};

/// "Allies or younger vampires controlled by your predator and/or prey".
const NIGHTMARE_PICK: &[Requirement] = &[
    Requirement::ControlledByPredatorOrPrey,
    Requirement::AnyOf(&[
        &[Requirement::TargetAlly],
        &[Requirement::TargetVampire, Requirement::Younger],
    ]),
];

const NIGHTMARE: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::PicksLasting(Lasting::CannotBlock, Expiry::EndOfTurn),
    Effect::PicksLasting(Lasting::CastsNoVotes, Expiry::EndOfTurn),
];

/// "[chi] Choose one or two allies or younger vampires controlled by your
/// predator and/or prey. The chosen minions cannot block or cast votes or
/// ballots this turn. [CHI] As above, but choose three allies or younger
/// vampires." (3 blood.) No stealth printed; directed at each pick's
/// controller (rules-digest D19); torpid ones too; [CHI] exactly three,
/// not offered with fewer eligible (owner, 2026-11-19: "card text is just
/// three (not lower) - but the vampire can use the inferior effect if it
/// wants less").
pub static SHARED_NIGHTMARE: CardDef = CardDef {
    name: "Shared Nightmare",
    modes: &[
        ModeDef {
            terms: Some(Terms::MinionPicks {
                filter: NIGHTMARE_PICK,
                min: 1,
                max: 2,
            }),
            ..action_at(&[], None, NIGHTMARE)
        },
        ModeDef {
            terms: Some(Terms::MinionPicks {
                filter: NIGHTMARE_PICK,
                min: 3,
                max: 3,
            }),
            ..action_at(&[], None, NIGHTMARE)
        },
    ],
    ..CARD
};

/// "+1 stealth action. [ani] Ⓓ Take control of a card in play that requires
/// Animalism. If it is an equipment or retainer card, place it on any
/// vampire you control. [ANI] Take control of all cards in play that
/// require Animalism. Place the equipment and retainer cards on any
/// vampires you control." (2 blood.) [ani]'s vampire chosen as announced
/// (rules-digest D1); an ally requiring Animalism taken with its card.
/// [ANI] directed at all Methuselahs controlling one (RBK
/// who-may-attempt-to-block); the player's own on an ally move (LSJ
/// 20080803-2, LSJ 19981102).
pub static SHEPHERDS_INNOCENCE: CardDef = CardDef {
    name: "Shepherd's Innocence",
    lines: &[0, 0, 0, 1],
    modes: &[
        ModeDef {
            terms: Some(Terms::CardDestination(Holder::OwnVampire)),
            ..action_at(
                &[],
                target(
                    TargetKind::Card,
                    &[
                        Requirement::NotControlled,
                        Requirement::TargetCard(CardFilter::Discipline("ani")),
                        Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    ],
                ),
                SHEPHERD_HOLDS,
            )
        },
        ModeDef {
            terms: Some(Terms::CardDestination(Holder::OwnVampire)),
            ..action_at(
                &[],
                target(
                    TargetKind::Card,
                    &[
                        Requirement::NotControlled,
                        Requirement::TargetCard(CardFilter::Discipline("ani")),
                        Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    ],
                ),
                SHEPHERD_HOLDS,
            )
        },
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetCard(CardFilter::Discipline("ani")),
                    Requirement::TargetCardNot(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetCardNot(CardFilter::Type(CardType::Retainer)),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TakeControlOfTargetCard,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TakeControlOfAllRequiring("ani"),
            ],
        ),
    ],
    ..CARD
};

const SHEPHERD_HOLDS: &[Effect] = &[
    Effect::DeclareAction(ActionKind::Card),
    Effect::AddStealth(1),
    Effect::TargetCardToChosen(Holder::OwnVampire),
];

/// "+1 stealth action. Requires an Anarch. Choose a vampire in your
/// uncontrolled region. [chi] Ⓓ Move 1 blood from a crypt card in any
/// uncontrolled region to the chosen vampire. [pre] Ⓓ Bleed. If the bleed
/// is successful, add 1 blood to the chosen vampire. [qui] Add 1 blood to
/// the chosen vampire. If the amount of blood equals or exceeds their
/// capacity, move them to your ready region." Not played with no vampire
/// in the uncontrolled region (LSJ 20060623); taxed by Blood Cult Awareness
/// Network (ANK 20240118-2, LSJ 20060414); [chi] directed only at another's
/// region; [qui]'s move no influence.
pub static UNDUE_INFLUENCE: CardDef = CardDef {
    name: "Undue Influence",
    modes: &[
        ModeDef {
            terms: Some(Terms::UncontrolledSourceAny),
            ..anarch_bleed(
                UNCONTROLLED_VAMPIRE,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::UncontrolledSourceBloodToTarget(1),
                ],
            )
        },
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::AddStealth(1),
                Effect::IfBleedSuccessful(&[Effect::BloodToUncontrolledTarget(1)]),
            ],
        ),
        anarch_bleed(
            UNCONTROLLED_VAMPIRE,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(1),
                Effect::UncontrolledTargetToReadyIfFull,
            ],
        ),
    ],
    ..CARD
};

/// "Requires a ready primogen. +1 stealth action. Title. Choose a
/// Camarilla vampire with a capacity above 5 who does not have a title.
/// Put this card on that vampire to represent the Camarilla title of
/// primogen. Not usable on Caitiff." Directed at another Methuselah's
/// vampire (ANK 20190606).
pub static OF_NOBLE_BLOOD: CardDef = CardDef {
    name: "Of Noble Blood",
    modes: &[action_at(
        &[PRIMOGEN],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Camarilla),
                Requirement::TargetUntitled,
                Requirement::TargetClanNotIn(&["Caitiff"]),
                Requirement::TargetCapacityAtLeast(6),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnTarget,
            Effect::RepresentsTitle(crate::crypt::Title::Primogen),
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [aus] Unlock a younger vampire or an ally. [AUS]
/// Unlock a vampire." Another's minion directed (D12); [AUS] the acting
/// vampire itself too (rules-qa 121.10's reading).
pub static PRECOGNIZANT_MOBILITY: CardDef = CardDef {
    name: "Precognizant Mobility",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::AllyOrYounger]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnlockTarget,
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Ⓓ Bleed. If more than 1 pool is bled with this action, ignore
/// the excess. Minions without Celerity [cel] cannot block this action.
/// [CEL] As above, but minions without superior Celerity [CEL] cannot
/// block this action." Allies have no Celerity (Cheat the Fates').
pub static SPEED_OF_THOUGHT: CardDef = CardDef {
    name: "Speed of Thought",
    modes: &[
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::BleedPoolCap(1),
                Effect::DeclaredActionLayer(Modifier::CannotBlockWithout("cel")),
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::BleedPoolCap(1),
                Effect::DeclaredActionLayer(Modifier::CannotBlockWithout("CEL")),
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Send a Toreador into torpor or burn a location that requires a
/// Toreador. If this acting Nosferatu has a capacity above 5, this action
/// is at +1 stealth." (Nosferatu.) A ready Toreador, the clan read live;
/// another's location directed at its controller (LSJ 20090324).
pub static NOSFERATU_PERFORMANCE_ART: CardDef = CardDef {
    name: "Nosferatu Performance Art",
    lines: &[0, 0],
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Toreador"),
                    Requirement::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                NPA_STEALTH,
                Effect::TargetToTorpor,
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::TargetCard(CardFilter::Clan("Toreador")),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                NPA_STEALTH,
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

const NPA_STEALTH: Effect = Effect::If {
    on: On::Acting,
    requires: &[Requirement::TargetCapacityAtLeast(6)],
    then: &Effect::AddStealth(1),
};

/// "+1 stealth action. Requires a Black Hand vampire. Move 2 blood from the
/// blood bank to a Black Hand vampire in your uncontrolled region." Its
/// printed Black Hand there (a grant holds while controlled); named as
/// played (ANK 20240628-2).
pub static REUNION_KAMUT: CardDef = CardDef {
    name: "Reunion Kamut",
    modes: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[Requirement::TargetBlackHand]),
        ..action_at(
            &[Requirement::ActorBlackHand],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BloodToUncontrolledTarget(2),
            ],
        )
    }],
    ..CARD
};

/// "+1 stealth action. [ani] Ⓓ Steal an animal retainer controlled by
/// another Methuselah. [ANI] Put this card on this acting vampire. When
/// this vampire is acting or in combat, cards that require Animalism cost
/// other vampires an additional blood, and animal retainers employed by
/// other minions lose their abilities. A vampire can have only one
/// Trainer." Played using Animalism (rules-qa 38.4); any other minion's
/// retainers, still retainers (rules-qa 49.3); not while only attempting
/// to block.
pub static TRAINER: CardDef = CardDef {
    name: "Trainer",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                    Requirement::NotControlled,
                    Requirement::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
        action_at(
            &[Requirement::ActorWithout(Holding::Named("Trainer"))],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnActor,
                Effect::Layer(Modifier::DisciplineSurchargeActingOrFighting(&["ani"], 1)),
                Effect::Layer(Modifier::OthersAnimalRetainersLoseTextAround),
            ],
        ),
    ],
    ..CARD
};

/// "Ⓓ Show the top card of your prey's crypt to all players. If it is a
/// Nosferatu, this vampire burns 2 blood. If its cost is below 7, this
/// vampire gains 2 blood (ignore excess blood); if it is from 7 to 10,
/// this vampire unlocks and bleeds your prey with +1 bleed as a +1 stealth
/// Ⓓ action; if it is above 10, this vampire burns 1 blood." (Toreador.)
/// The bleed a separate action, forced next (LSJ 20020509, 20020221), its
/// bonus the Portrait-taker's (LSJ 20030922); having bled this turn, it
/// only unlocks (LSJ 20021118); playable after a bleed (LSJ 20021118).
pub static THE_PORTRAIT: CardDef = CardDef {
    name: "Portrait, The",
    modes: &[action_at(
        &[],
        target(TargetKind::Seat, &[Requirement::TargetPrey]),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::RevealPreyCryptTopBands(&PORTRAIT_BANDS),
        ],
    )],
    ..CARD
};

static PORTRAIT_BANDS: CryptBands = CryptBands {
    clan: "Nosferatu",
    clan_burn: 2,
    low_below: 7,
    low_gain: 2,
    high_above: 10,
    bleed: 1,
    stealth: 1,
    high_burn: 1,
};

/// "+1 stealth action. [for] Put this card on this vampire. As another
/// minion plays an action or combat card requiring Dementation [dem],
/// Dominate [dom], Obeah [obe] or Serpentis [ser], this vampire can burn 1
/// blood. If they do so, that card has no effect on them. [FOR] As above,
/// and unlock this vampire after putting this card in play." Action cards
/// of every type (rules-qa 60.4); offered on any such play (LSJ 20031125), a
/// retainer played by another minion (Hatch the Viper) too; its effects on the
/// vampire only, combat ending not one (LSJ 20040729), a card meant to go on it
/// falls off; Form of Corruption put in play too (LSJ 20031223); no "during":
/// each play while blood lasts.
pub static RESILIENT_MIND: CardDef = CardDef {
    name: "Resilient Mind",
    modes: &[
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
                Effect::UnlockActor,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            Requirement::HostBloodAtLeast(1),
            Requirement::PlayedByOtherMinion,
            // Every action card type (rules-qa 60.4).
            Requirement::AnyOf(&[
                &[Requirement::PlayedCardType(CardType::Action)],
                &[Requirement::PlayedCardType(CardType::PoliticalAction)],
                &[Requirement::PlayedCardType(CardType::Ally)],
                &[Requirement::PlayedCardType(CardType::Equipment)],
                &[Requirement::PlayedCardType(CardType::Retainer)],
                &[Requirement::PlayedCardType(CardType::Combat)],
            ]),
            Requirement::AnyOf(&[
                &[Requirement::PlayedRequiresDiscipline("dem")],
                &[Requirement::PlayedRequiresDiscipline("dom")],
                &[Requirement::PlayedRequiresDiscipline("obe")],
                &[Requirement::PlayedRequiresDiscipline("ser")],
            ]),
        ],
        &[Effect::HostBurnBlood(1), Effect::HostImmuneToPlayed],
    )],
    ..CARD
};

/// "Requires a ready non-sterile vampire of capacity less than 3. Put this
/// card into play; it becomes a 1-capacity vampire. This vampire is
/// clanless and sterile. This vampire is not considered unique, must hunt
/// this turn and is the same sect as the acting vampire. Cards that cost
/// blood cost this vampire twice as much blood to play. During your unlock
/// phase, you may lock this vampire to look at the top two cards of any
/// Methuselah's library." (1 blood.) Doubled first, then the reductions
/// (PIB 20150917, RTR 20070707); no vampire in the ash heap (LSJ
/// 20020115), banished it stays one (RTR 19990712), to a crypt it burns
/// (LSJ 20041201-2); the look any Methuselah's, its own too.
pub static THIN_BLOODED_SEER: CardDef = CardDef {
    name: "Thin-Blooded Seer",
    modes: &[action_at(
        &[
            Requirement::ActorVampire,
            Requirement::ActorNotSterile,
            Requirement::ActorCapacityAtMost(2),
        ],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::PutInPlay,
            Effect::BecomesVampire {
                sect: None,
                clan: BornClan::Clanless,
                slave: false,
                master_search: None,
                blood_from_sire: 0,
                must_hunt: true,
                idle: false,
                born: &crate::state::NEWBORN,
            },
            Effect::Layer(Modifier::HostSterile),
            Effect::Layer(Modifier::DoublesBloodCosts),
        ],
    )],
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[Requirement::TargetLibraryNotEmpty]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostUnlocked],
            &[Effect::LockHost, Effect::LookAtTargetLibraryTop(2)],
        )
    }],
    ..CARD
};

/// "+1 stealth action. Each ready unlocked Ravnos gains 1 blood." (Ravnos.)
/// Every Methuselah's (rules-qa 49.5), read as it resolves: the acting
/// vampire, locked, none.
pub static PATSHIV: CardDef = CardDef {
    name: "Patshiv",
    modes: &[action_at(
        &[],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BloodToOwnVampires {
                filter: &[
                    Requirement::ActorReady,
                    Requirement::TargetUnlocked,
                    Requirement::TargetClan("Ravnos"),
                ],
                n: 1,
                every_methuselah: true,
            },
        ],
    )],
    ..CARD
};

/// "[ser] Ⓓ Put this card on any vampire; you still control this card.
/// During your master phase, you can put 1 phobia counter on this card. If
/// a minion you control blocks the attached vampire, you can burn 5 phobia
/// counters from this card before range is determined to end combat.
/// [SER] As above, and this is a +1 stealth action." Once each master phase
/// (rules-digest D7); the bearer's action blocked by the controller's
/// minion, any round's before-range step of that combat.
pub static PHOBIA: CardDef = CardDef {
    name: "Phobia",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::StillYours,
                Effect::PutOnTarget,
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::StillYours,
                Effect::PutOnTarget,
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Controller,
            &[
                Requirement::CountersAtLeast(5),
                Requirement::HostActing,
                Requirement::CombatFromBlock,
                Requirement::OwnCombatant,
            ],
            &[Effect::RemoveCounter(5), Effect::EndCombat],
        ),
    ],
    ..CARD
};

/// "[chi] Ⓓ Put this card on a younger vampire. This vampire cannot be the
/// target of directed actions, cannot perform actions except to burn this
/// card, cannot block and cannot cast votes or ballots. This vampire can
/// burn this card as a +1 stealth action. [CHI] Ⓓ Move a locked younger
/// vampire to the uncontrolled region (breaking any temporary control
/// effects); any cards and counters on the target vampire stay with them
/// but are out of play as long as the target vampire remains
/// uncontrolled." (3 blood.) Undirected actions still reach it (ANK
/// 20200619); two copies, no action at all (advanced rules §1.15, LSJ
/// 20041103); [CHI] fizzling on a target unlocked by resolution (ANK
/// 20210124).
pub static REALITY: CardDef = CardDef {
    name: "Reality",
    modes: &[
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::NotDirectedAt),
                Effect::Layer(Modifier::OnlyActionsBurningThis),
                Effect::Layer(Modifier::HostCannotBlock),
                Effect::Layer(Modifier::CastsNoVotes),
            ],
        ),
        action_at(
            &[],
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Younger,
                    Requirement::TargetLocked,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetToControllersUncontrolled,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// Sensory Deprivation's retainer burn.
const SENSORY_DEPRIVATION_BURN: ModeDef = action_at(
    &[],
    target(
        TargetKind::Card,
        &[Requirement::TargetCard(CardFilter::Type(
            CardType::Retainer,
        ))],
    ),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::BurnTargetCard,
    ],
);

/// "[chi] Ⓓ Burn a retainer or put this card on an ally. The attached
/// minion does not unlock as normal. Burn this card after this acting
/// vampire leaves the ready region. [CHI] As above, but put this card on a
/// vampire in play." (3 blood.) An unlocked target too; wakes and other
/// unlocks still work (PIB 20150111); an infernal still pays to unlock (LSJ
/// 20050114); no Fata Amria burn (LSJ 20010814-3).
pub static SENSORY_DEPRIVATION: CardDef = CardDef {
    name: "Sensory Deprivation",
    modes: &[
        SENSORY_DEPRIVATION_BURN,
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
        SENSORY_DEPRIVATION_BURN,
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::ByLeavesReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    lines: &[0, 0, 1, 1],
    ..CARD
};

/// Sensory Overload's put.
const SENSORY_OVERLOAD_PUT: ModeDef = action_at(
    &[],
    target(TargetKind::Minion, &[Requirement::ActorReady]),
    &[
        Effect::DeclareAction(ActionKind::Card),
        Effect::StillYours,
        Effect::PutOnTarget,
        Effect::Layer(Modifier::OnlyActions(&[])),
        Effect::Layer(Modifier::HostCannotBlock),
    ],
);

/// "[chi] Ⓓ Put this card on a ready minion; you still control this card.
/// The attached minion cannot perform actions or block. Burn this card
/// during their discard phase. [CHI] As above, but burn this card during
/// your unlock phase." (1 blood.) "Their": the attached minion's
/// controller's; reactions still playable.
pub static SENSORY_OVERLOAD: CardDef = CardDef {
    name: "Sensory Overload",
    modes: &[SENSORY_OVERLOAD_PUT, SENSORY_OVERLOAD_PUT],
    riders: &[
        Rider {
            hook: Hook::DiscardPhase,
            scope: RiderScope::Every,
            requires: &[Requirement::CardMode(0), Requirement::HostControllerActive],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::CardMode(1)],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "[chi] Ⓓ Look at another Methuselah's hand and discard all equipment
/// cards from it. [CHI] As above, and you can put one of the non-location
/// equipment cards discarded on this vampire (ignore requirements and
/// cost)." (1 blood.) Not an equip action at either level (owner,
/// 2026-11-20: TOM 19960130 predates the 2021 text "no longer equips"); the
/// card put picked as it resolves.
pub static SLEIGHT_OF_HAND: CardDef = CardDef {
    name: "Sleight of Hand",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetDiscardsAllOf {
                    filter: CardFilter::Type(CardType::Equipment),
                    blood_each: 0,
                    put_on_actor: None,
                },
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::NotSelf]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetDiscardsAllOf {
                    filter: CardFilter::Type(CardType::Equipment),
                    blood_each: 0,
                    put_on_actor: Some(CardFilter::EquipmentWithout(&[Label::Location])),
                },
            ],
        ),
    ],
    ..CARD
};

/// The target of Soul Painting: a ready vampire without one.
const SOUL_PAINTING_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::ActorReady,
        Requirement::TargetWithout(Holding::Named("Soul Painting")),
    ],
);

/// "+1 stealth action. [aus][pre] Ⓓ Put this card on a ready vampire.
/// Vampires with Auspex [aus] get +1 intercept when attempting to block the
/// vampire with this card. This vampire can burn this card as an action
/// that costs 1 blood. A vampire can have only one Soul Painting.
/// [AUS][PRE] As [aus][pre] above, but all vampires get +1 intercept when
/// attempting to block this vampire." (1 blood.) Any Methuselah's vampire,
/// Auspex read live; an ally none (rules-digest D16).
pub static SOUL_PAINTING: CardDef = CardDef {
    name: "Soul Painting",
    modes: &[
        action_at(
            &[],
            SOUL_PAINTING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::VampiresInterceptVsBearer {
                    n: 1,
                    who: Bearer::Discipline("aus"),
                }),
            ],
        ),
        action_at(
            &[],
            SOUL_PAINTING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::VampiresInterceptVsBearer {
                    n: 1,
                    who: Bearer::Vampire,
                }),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ActorBloodAtLeast(1)],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::PayBlood(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [nec] This vampire gains 2 blood. [NEC] Remove this
/// card from the game and shuffle up to two library cards from your ash
/// heap into your library." Removed as it resolves, beyond Shroudsight
/// (ANK 20170331); blocked, to the ash heap.
pub static SUMMON_SOUL: CardDef = CardDef {
    name: "Summon Soul",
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
                Effect::RemoveThisCardOnResolution,
                Effect::ShuffleAshIntoLibraryUpTo(2),
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Search your crypt for a vampire with Serpentis
/// [ser], reveal them, and move them to your uncontrolled region with 1
/// blood (shuffle afterward)." (Ministry, 2 blood.) Serpentis printed,
/// either level; the search may fail.
pub static SUMMON_THE_SERPENT: CardDef = CardDef {
    name: "Summon the Serpent",
    modes: &[action_at(
        &[Requirement::CryptNotEmpty],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::CryptClanToUncontrolled {
                clan: None,
                blood: 1,
                younger: false,
                max_level: None,
                scarce: false,
                with: Some("ser"),
            },
        ],
    )],
    ..CARD
};

/// A ready titled vampire, Thrones Crumble's target.
const THRONES_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::ActorReady,
        Requirement::TargetTitleIn(&[TitleClass::Any]),
    ],
);

/// "[ser] Ⓓ Burn 2 blood from a ready titled vampire. [SER] As above, and
/// lock the target vampire." The effective title, read live.
pub static THRONES_CRUMBLE: CardDef = CardDef {
    name: "Thrones Crumble",
    modes: &[
        action_at(
            &[],
            THRONES_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetBurnsBlood(2),
            ],
        ),
        action_at(
            &[],
            THRONES_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::TargetBurnsBlood(2),
                Effect::LockTarget,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. [chi] Move 1 blood from an uncontrolled minion in
/// your prey's uncontrolled region to your pool or to a vampire in your
/// uncontrolled region." (1 blood.) Directed at the prey (rules-qa 17.2);
/// the card and the destination named as played (D1).
pub static THE_TRICK_OF_THE_DANYA: CardDef = CardDef {
    name: "Trick of the Danya, The",
    modes: &[
        ModeDef {
            terms: Some(Terms::PreySlot),
            ..action_at(
                &[Requirement::PreyHasUncontrolled],
                None,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::UncontrolledSourceBloodToPool(1),
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::PreySlot),
            ..action_at(
                &[Requirement::PreyHasUncontrolled],
                UNCONTROLLED_VAMPIRE,
                &[
                    Effect::DeclareAction(ActionKind::Card),
                    Effect::AddStealth(1),
                    Effect::UncontrolledSourceBloodToTarget(1),
                ],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

/// "+1 stealth action. Burn a contract on a minion you control." Directed
/// only at another Methuselah controlling the contract (Threading the Path
/// of Orpheus, rules-qa 113.149).
pub static VIOLATION_OF_TRUST: CardDef = CardDef {
    name: "Violation of Trust",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::HasLabel(Label::Contract)),
                Requirement::TargetOnOwnMinion,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::BurnTargetCard,
        ],
    )],
    ..CARD
};

/// "[dem] Ⓓ Lock a minion controlled by your prey. [DEM] As above, with +1
/// stealth." The prey read as it resolves (rules-qa 124.42); a locked one
/// a legal no-op.
pub static PASSION: CardDef = CardDef {
    name: "Passion",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
            &[Effect::DeclareAction(ActionKind::Card), Effect::LockTarget],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
    ],
    ..CARD
};

/// "+1 stealth action. Only usable by a vampire in torpor. [for] The acting
/// vampire gains 4 blood from the blood bank. (Remove excess blood.) If
/// this action is blocked, there is no combat; if the blocking minion is a
/// vampire who can commit diablerie, that vampire may diablerize the acting
/// vampire. [FOR] As above, but the acting vampire gains 5 blood from the
/// blood bank." It stays in torpor; out of torpor before it resolves, it
/// fizzles (ANK 20220218); never by an untorpid vampire (advanced rules
/// §1.6.2).
pub static REGENERATION: CardDef = CardDef {
    name: "Regeneration",
    modes: &[
        action_at(
            &[Requirement::ActorInTorpor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorGainsBlood(4),
            ],
        ),
        action_at(
            &[Requirement::ActorInTorpor, Requirement::ActorVampire],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ActorGainsBlood(5),
            ],
        ),
    ],
    ..CARD
};

const PREY_ALLY: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetAlly, Requirement::ControlledByPrey],
);

const PREY_RETAINER: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
        Requirement::CardControlledByPrey,
    ],
);

/// "[nec] Ⓓ Burn an ally or retainer controlled by your prey. [NEC] As
/// above, with +1 stealth." (1 blood.) A card become a retainer is one
/// (rules-qa 121.143); the prey read as it resolves (124.42).
pub static RELEASE_OF_THE_SHACKLED_SOUL: CardDef = CardDef {
    name: "Release of the Shackled Soul",
    lines: &[0, 0, 1, 1],
    modes: &[
        action_at(
            &[],
            PREY_ALLY,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetMinion,
            ],
        ),
        action_at(
            &[],
            PREY_RETAINER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::BurnTargetCard,
            ],
        ),
        action_at(
            &[],
            PREY_ALLY,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetMinion,
            ],
        ),
        action_at(
            &[],
            PREY_RETAINER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "[obt] Ⓓ Each ready vampire controlled by your prey burns 1 blood. [OBT]
/// As above, and this is a +1 stealth action." (2 blood.) The prey and its
/// ready vampires read as it resolves (124.42), a blood burn, no damage.
pub static SUMMON_THE_ABYSS: CardDef = CardDef {
    name: "Summon the Abyss",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::ReadyVampiresOfTargetSeatBurnBlood(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Seat, &[Requirement::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::ReadyVampiresOfTargetSeatBurnBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "Requires a ready archbishop, priscus, cardinal or regent. +1 stealth
/// action. Put this card on the acting vampire. You may burn this card when
/// a Sabbat vampire attempts to block the vampire with this card. That
/// blocking attempt fails; that minion cannot attempt to block this action
/// again. Continue with the action as normal." Any action of its vampire;
/// a Sabbat ally no vampire.
pub static VAULDERIE: CardDef = CardDef {
    name: "Vaulderie",
    modes: &[action_at(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Archbishop,
            TitleClass::Priscus,
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        None,
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::PutOnActor,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionBlockAttempt],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::AttemptingVampire,
            Requirement::AttemptingSectIn(&[Sect::Sabbat]),
        ],
        &[Effect::BurnSelf, Effect::AttemptFails],
    )],
    ..CARD
};

/// "This is a +1 stealth action. [dem] Ⓓ Lock an ally. [DEM] Lock all
/// allies." [DEM] directed at every other Methuselah controlling an ally
/// (LSJ 20080809-1, RTR 20081119); the actor's own locked too, the allies
/// read as it resolves.
pub static WAVE_OF_INSANITY: CardDef = CardDef {
    name: "Wave of Insanity",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        action_at(
            &[],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::LockAllAllies,
            ],
        ),
    ],
    ..CARD
};

const ANY_RETAINER: Option<TargetSpec> = target(
    TargetKind::Card,
    &[Requirement::TargetCard(CardFilter::Type(
        CardType::Retainer,
    ))],
);

/// "+1 stealth action. [obt] Ⓓ Inflict 1 unpreventable damage on any minion
/// or retainer. [OBT] As above, and put this card on the target minion; you
/// still control this card. The attached minion gets -1 stealth. Burn this
/// card during your unlock phase." [OBT] on a retainer only damages (LSJ
/// 20010503); any minion, one's own too; a minion the damage burns leaves
/// the card to the ash heap.
pub static SHADOW_TWIN: CardDef = CardDef {
    name: "Shadow Twin",
    lines: &[0, 0, 1, 1],
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnpreventableDamageTarget(1),
            ],
        ),
        action_at(
            &[],
            ANY_RETAINER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
        action_at(
            &[],
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::UnpreventableDamageTarget(1),
                Effect::StillYours,
                Effect::PutOnTarget,
                stealth_on_bearer(-1),
            ],
        ),
        action_at(
            &[],
            ANY_RETAINER,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "+1 stealth action. Ⓓ Put this card on a Ventrue who is not at full
/// capacity. A Ventrue suffering Triole's Revenge must hunt once each
/// minion phase as his or her first action. If the Ventrue hunts while at
/// full capacity, he or she is burned. Any Ventrue can take an action to
/// burn this card." (2 blood; Brujah.) Burned on an unblocked hunt, even
/// one gaining nothing (TOM 19951212-3), a card's hunt too (advanced rules
/// §3.7.2); other minions act before its hunt (TOM 19951214); the card
/// always its player's, its burn directed at them (RTR 19960112).
pub static TRIOLES_REVENGE: CardDef = CardDef {
    name: "Triole's Revenge",
    modes: &[action_at(
        &[],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Ventrue"),
                Requirement::TargetBelowCapacity,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Card),
            Effect::AddStealth(1),
            Effect::StillYours,
            Effect::PutOnTarget,
            Effect::Layer(Modifier::HostHuntsFirst),
            Effect::Layer(Modifier::HostBurnedIfHuntsAtCapacity),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::ActorClan("Ventrue")],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "+1 stealth action. [dom] Put this card into play and choose a card you
/// are contesting with another Methuselah. Your cost to avoid yielding the
/// contested card is now paid by your prey. (You still decide whether you
/// will yield.) Any minion may burn this card as a Ⓓ action." A short prey
/// pays what it has, is ousted, and the card is yielded (RTR 20010711;
/// advanced rules §6.5); the whole cost, the prey read at each payment; a
/// card's contest only, a title not; the burn needs no Discipline (LSJ
/// 19970924).
pub static THANKS_FOR_THE_DONATION: CardDef = CardDef {
    name: "Thanks for the Donation",
    modes: &[ModeDef {
        terms: Some(Terms::OwnContestedCard),
        ..action_at(
            &[Requirement::ContestsACard],
            None,
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutInPlay,
                Effect::ChooseTermsMinion,
                Effect::Layer(Modifier::ContestCostPaidByPrey),
            ],
        )
    }],
    abilities: &[BURN_ACTION],
    ..CARD
};

/// "+1 stealth action. Requires a titled vampire. Ⓓ Burn a younger
/// non-titled vampire who has burned one of your non-Red List vampires
/// since your last turn." In combat the opposing minion burned it (LSJ
/// 20090923), not a burn after the combat (LSJ 20090922); since the end of
/// your last turn (LSJ 20020429).
pub static RUBICON: CardDef = CardDef {
    name: "Rubicon",
    modes: &[action_at(
        &[Requirement::ActorTitleIn(&[TitleClass::Any])],
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::TargetUntitled,
                Requirement::TargetBurnedYourVampireSinceYourLastTurn,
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

/// "[aus][dom] [ACTION] +1 stealth action. Put this card on a minion you
/// control. If an action to steal the minion with this card is successful,
/// this minion is burned instead and the acting minion takes 1 unpreventable
/// damage. [AUS][DOM] [REACTION] As above, but play when an action to steal
/// a minion you control is successful." Control never changes (LSJ
/// 20080205); any action whose result is the change, temporary too (LSJ
/// 20080206: Far Mastery).
pub static SOUND_OF_A_BREAKING_OATH: CardDef = CardDef {
    name: "Sound of a Breaking Oath",
    modes: &[
        action_at(
            &[],
            target(TargetKind::Minion, &[Requirement::Controlled]),
            &[
                Effect::DeclareAction(ActionKind::Card),
                Effect::AddStealth(1),
                Effect::PutOnTarget,
                Effect::Layer(Modifier::StealReplacedByBurn(1)),
            ],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetStolenByAction]),
            ..mode_of(
                &[Window::ControlAboutToChange],
                Actor::ReactingMinion,
                &[],
                &[Effect::PutOnTarget, Effect::StealReplacedByBurnNow(1)],
            )
        },
    ],
    ..CARD
};
