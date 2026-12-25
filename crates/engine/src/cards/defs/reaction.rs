//! Card definitions: `reaction` shard.

use super::*;

/// A wake of the reacting minion: locked, once between its unlock phases.
macro_rules! wake {
    ($requires:expr, $effects:expr) => {
        ModeDef {
            limit: Some(Limit::BetweenUnlockPhases),
            ..mode_of(
                &[Window::Wake, Window::CardAsPlayed],
                Actor::ReactingMinion,
                $requires,
                $effects,
            )
        }
    };
}

/// "Unlocks and attempts to block, even if intercept is not yet needed":
/// a locked reacting minion that could block (engine-checked).
macro_rules! unlock_attempt {
    ($requires:expr, $effects:expr) => {
        ModeDef {
            waives_needed: true,
            ..mode_of(
                &[Window::ReactionUnlockAttempt],
                Actor::ReactingMinion,
                $requires,
                $effects,
            )
        }
    };
}

/// "[aus] Only usable during an action directed at you (or a card you
/// control). +2 intercept. [AUS] Only usable by a locked vampire. This
/// vampire wakes."
pub static EYES_OF_ARGUS: CardDef = CardDef {
    name: "Eyes of Argus",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(2)],
        ),
        mode_of(
            &[Window::Wake, Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[Requirement::LockedActor],
            &[Effect::Wake],
        ),
    ],
    ..CARD
};

/// "Only usable if a minion is bleeding you, after blocks are declined.
/// [dom] Lock this reacting vampire. Change the target of the bleed to
/// another Methuselah other than the acting minion's controller (that
/// Methuselah can attempt to block). [DOM] As above, but do not lock this
/// vampire."
pub static DEFLECTION: CardDef = CardDef {
    name: "Deflection",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Seat,
                &[Requirement::NotActingController, Requirement::NotSelf],
            ),
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Seat,
                &[Requirement::NotActingController, Requirement::NotSelf],
            ),
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                ],
                &[Effect::RedirectBleed],
            )
        },
    ],
    ..CARD
};

/// "[ani] Only usable by a locked vampire who has blocked, after block
/// resolution. Unlock this vampire. [ANI] +1 intercept." Played in the
/// after-resolution window once all queued combats end (ANK 20250716).
pub static CATS_GUIDANCE: CardDef = CardDef {
    name: "Cats' Guidance",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[Requirement::LockedActor, Requirement::ActorHasBlocked],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [obf] Reduce a bleed against you by 2. [pre] Only
/// usable during the polling step of a political action. This vampire gets
/// +2 votes. [pro] +1 intercept."
pub static PARTY_OUT_OF_BOUNDS: CardDef = CardDef {
    name: "Party Out Of Bounds",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
            ],
            &[Effect::ReduceBleed(2)],
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::PollingStep
            ],
            &[Effect::AddVotes(2)]
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Requires a primogen. Only usable during a bleed action against you or
/// during the polling step of a political action. Reduce the bleed amount
/// by 3 or this vampire gains +3 votes against the referendum." The votes
/// force the vampire's cast against; unusable by one voting in favor (LSJ
/// 20031115, 20031119).
pub static PROTECTED_DISTRICT: CardDef = CardDef {
    name: "Protected District",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::ActorTitleIn(&[TitleClass::Primogen]),
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
            ],
            &[Effect::ReduceBleed(3)],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            &[
                Requirement::ActorTitleIn(&[TitleClass::Primogen]),
                Requirement::PollingStep,
                Requirement::ActorNotVotingFor,
            ],
            &[Effect::AddVotesAgainst(3)],
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. Cancel the
/// referendum. Unlock the acting vampire. If a political action card was
/// played to call this referendum, return it to its owner's hand (discard
/// down afterward). Minions controlled by the acting Methuselah cannot
/// perform the same political action again this turn." The acting minion
/// has still taken its political action (RTR 19970630).
pub static DELAYING_TACTICS: CardDef = CardDef {
    name: "Delaying Tactics",
    modes: &[polling_mode!(
        Actor::ReactingMinion,
        &[Requirement::PollingStep],
        &[Effect::CancelReferendum {
            unlock_acting: true,
            forbid_repeat: true,
        }]
    )],
    ..CARD
};

/// "Only usable by a locked vampire. Do not replace until your next unlock
/// phase. This vampire wakes (they ignore the requirement to be unlocked
/// for playing reaction cards and attempting to block until the end of the
/// action)." The wake of Eyes of Argus [AUS], held back until the player's
/// next unlock phase.
pub static WAKE_WITH_EVENINGS_FRESHNESS: CardDef = CardDef {
    name: "Wake with Evening's Freshness",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[mode_of(
        &[Window::Wake, Window::CardAsPlayed],
        Actor::ReactingMinion,
        &[Requirement::ActorVampire, Requirement::LockedActor],
        &[Effect::Wake],
    )],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] Only usable if a minion is bleeding you,
/// after blocks are declined. Lock this reacting vampire. Change the target
/// of the bleed to another Methuselah other than the acting minion's
/// controller (that Methuselah can attempt to block)." (1 blood.)
pub static TELEPATHIC_MISDIRECTION: CardDef = CardDef {
    name: "Telepathic Misdirection",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        ModeDef {
            target: REDIRECT_TARGET,
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
    ],
    ..CARD
};

/// "[viz] [1 CONVICTION] Play when a monster controlled by your predator is
/// bleeding you, after blocks are declined. Lock this reacting imbued. The
/// monster is now bleeding your predator's predator. Or play when a monster
/// controlled by your predator or prey plays an action card. Lock this
/// reacting imbued and cancel that action card as it is played (no cost is
/// paid, and the monster doesn't lock). That monster cannot play the same
/// action card again this turn." The cancel played at once, wakes alone
/// before it (LSJ 20061207, 20021011); any action card, an employ, recruit
/// or political one included (ANK 20200813-2), one played from the hand
/// (RTR 20001020); the canceled card still played (ANK 20190104).
pub static DETERMINE: CardDef = CardDef {
    name: "Determine",
    modes: &[
        ModeDef {
            target: target(TargetKind::Seat, &[Requirement::PredatorsPredator]),
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                    Requirement::ActingByPredator,
                    Requirement::ActingMonster,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCard(CardFilter::ActionCard),
                Requirement::PlayedByPredatorOrPrey,
                Requirement::PlayedByMonster,
            ],
            &[
                Effect::LockActor,
                Effect::CancelPlayed { refund: true },
                Effect::BarCanceledForActorThisTurn,
            ],
        ),
    ],
    ..CARD
};

/// "Requires a baron. Only usable if a minion is bleeding you, after
/// blocks are declined. Lock this reacting vampire. Change the target of
/// the bleed to another Methuselah other than the acting minion's
/// controller (that Methuselah can attempt to block)."
pub static BAIT_AND_SWITCH: CardDef = CardDef {
    name: "Bait and Switch",
    modes: &[ModeDef {
        target: REDIRECT_TARGET,
        ..mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::ReactingMinion,
            &[
                Requirement::ActorTitleIn(&[TitleClass::Baron]),
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
                Requirement::BlocksDeclined,
            ],
            &[Effect::LockActor, Effect::RedirectBleed],
        )
    }],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] Only usable if a minion controlled by your
/// predator is bleeding you, after blocks are declined. Not usable if
/// there are only two Methuselahs left. Lock this reacting vampire. Change
/// the target of the bleed to your predator's predator (that Methuselah can
/// attempt to block)."
pub static MY_ENEMYS_ENEMY: CardDef = CardDef {
    name: "My Enemy's Enemy",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        ModeDef {
            target: target(TargetKind::Seat, &[Requirement::PredatorsPredator]),
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                    Requirement::ActingByPredator,
                    Requirement::MoreThanTwoLeft,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
    ],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] +2 intercept."
pub static ENHANCED_SENSES: CardDef = CardDef {
    name: "Enhanced Senses",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(2)]),
    ],
    ..CARD
};

/// "Requires an Anarch. +1 intercept, with an additional +1 intercept if
/// the acting minion is titled." The title is read live for the rest of
/// the action (ANK 20190416).
pub static PROTECTION_RACKET: CardDef = CardDef {
    name: "Protection Racket",
    modes: &[intercept(
        &[ANARCH, Requirement::InterceptNeeded],
        &[
            Effect::AddIntercept(1),
            Effect::If {
                on: On::Acting,
                requires: &[Requirement::ActorTitleIn(&[TitleClass::Any])],
                then: &Effect::AddIntercept(1),
            },
        ],
    )],
    ..CARD
};

/// "Only usable during an action directed at you (or a card you control).
/// +2 intercept, with an additional +1 intercept if this Nosferatu is
/// titled." (Nosferatu, 1 blood.)
pub static THE_WARRENS: CardDef = CardDef {
    name: "Warrens, The",
    modes: &[intercept(
        &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
        &[
            Effect::AddIntercept(2),
            Effect::If {
                on: On::Actor,
                requires: &[Requirement::ActorTitleIn(&[TitleClass::Any])],
                then: &Effect::AddIntercept(1),
            },
        ],
    )],
    ..CARD
};

/// "Only usable by a locked minion. A minion can play only one On the Qui
/// Vive between their unlock phases. This minion wakes (they ignore the
/// requirement to be unlocked for playing reaction cards and attempting to
/// block until the end of the action). If this minion is an ally, they do
/// not unlock as normal during their next unlock phase."
pub static ON_THE_QUI_VIVE: CardDef = CardDef {
    name: "On the Qui Vive",
    modes: &[wake!(
        &[Requirement::LockedActor],
        &[Effect::Wake, Effect::AllySkipsNextUnlock]
    )],
    ..CARD
};

/// "A vampire can play only one Shadow Sentinel between their unlock
/// phases. [obl] Only usable by a locked vampire. This vampire wakes. [OBL]
/// Usable by a locked vampire. Choose a locked wraith or zombie ally you
/// control. The chosen ally wakes."
pub static SHADOW_SENTINEL: CardDef = CardDef {
    name: "Shadow Sentinel",
    modes: &[
        wake!(
            &[Requirement::LockedActor, Requirement::ActorVampire],
            &[Effect::Wake]
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetLocked,
                    Requirement::TargetAllyOf(&[Label::Wraith, Label::Zombie]),
                ],
            ),
            ..wake!(
                &[Requirement::MayBeLocked, Requirement::ActorVampire],
                &[Effect::WakeTarget]
            )
        },
    ],
    ..CARD
};

/// "Only usable by a locked vampire during a bleed action directed at you.
/// [ani] Unlock this vampire. [ANI] As above, with 1 optional maneuver
/// during the resulting combat if this vampire blocks."
pub static GUARD_DOGS: CardDef = CardDef {
    name: "Guard Dogs",
    modes: &[
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &[
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
            ],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &[
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
            ],
            &[Effect::UnlockActor, Effect::IfBlocks(BlockRider::Maneuver)],
        ),
    ],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] As above, with 1 optional maneuver during the
/// resulting combat if this vampire blocks."
pub static SPIRITS_TOUCH: CardDef = CardDef {
    name: "Spirit's Touch",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if a minion controlled by your predator is acting. [ani]
/// +1 intercept. [ANI] As above, with 1 optional maneuver during the
/// resulting combat if this vampire blocks."
pub static INSTINCTIVE_REACTION: CardDef = CardDef {
    name: "Instinctive Reaction",
    modes: &[
        intercept(
            &[Requirement::ActingByPredator, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        intercept(
            &[Requirement::ActingByPredator, Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] As above, and this vampire can prevent 1
/// damage during the first round of the resulting combat if they block."
pub static PRECOGNITION: CardDef = CardDef {
    name: "Precognition",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::PreventFirstRound(1)),
            ],
        ),
    ],
    ..CARD
};

/// "Requires a prince or justicar. [REACTION] +2 intercept. [REACTION]
/// Only usable by a locked prince or justicar. This vampire burns 1 blood
/// to unlock and attempt to block with +2 intercept, even if intercept is
/// not yet needed." The blood is an effect, not a cost: not reduced, and
/// the card is not playable without it (ANK 20210226).
pub static SECOND_TRADITION_DOMAIN: CardDef = CardDef {
    name: "Second Tradition: Domain",
    modes: &[
        intercept(
            &[PRINCE_OR_JUSTICAR, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(2)],
        ),
        unlock_attempt!(
            &[
                Requirement::LockedActor,
                PRINCE_OR_JUSTICAR,
                Requirement::ActorBloodAtLeast(1),
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::BurnActorBlood(1),
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::AddIntercept(2),
            ]
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [ani] Only usable during an action directed at you
/// (or a card you control). +2 intercept. [for] Reduce a bleed against you
/// by 2. [pro] Only usable by a locked vampire. This vampire burns 1 blood
/// to unlock."
pub static DEEP_ECOLOGY: CardDef = CardDef {
    name: "Deep Ecology",
    modes: &[
        intercept(
            &[
                ANARCH,
                Requirement::DirectedAtYou,
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(2)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[ANARCH, Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(2)],
        ),
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "Only usable during an action directed at you (or a card you control).
/// [pro] +2 intercept. [PRO] Only usable by a locked vampire. This vampire
/// unlocks and attempts to block. If they block, neither combatant can
/// strike during the first round of the resulting combat." (Tzimisce.)
pub static ONE_WITH_THE_LAND: CardDef = CardDef {
    name: "One With the Land",
    modes: &[
        intercept(
            &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(2)],
        ),
        unlock_attempt!(
            &[
                Requirement::DirectedAtYou,
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::IfBlocks(BlockRider::NoStrikesFirstRound),
            ]
        ),
    ],
    ..CARD
};

/// "[obl] +1 intercept. [OBL] As above, and if this vampire blocks, they
/// can burn 1 blood to unlock after block resolution."
pub static TRUTH_IN_DARKNESS: CardDef = CardDef {
    name: "Truth in Darkness",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::UnlockAfterForBlood(1)),
            ],
        ),
    ],
    ..CARD
};

/// "Requires a baron. Usable by a locked baron. An Anarch you control gets
/// +1 intercept. Also usable to unlock a locked Anarch you control; that
/// Anarch attempts to block with +1 intercept, even if intercept is not
/// yet needed." The intercept goes to the Anarch attempting to block; the
/// forced attempt keeps the blocking restrictions (ANK 20180623).
pub static ORGANIZED_RESISTANCE: CardDef = CardDef {
    name: "Organized Resistance",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[
                BARON,
                Requirement::MayBeLocked,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingSectIn(&[Sect::Anarch]),
            ],
            &[Effect::AttemptingIntercept(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetLocked,
                    ANARCH,
                    Requirement::CanAttemptBlock,
                ],
            ),
            waives_needed: true,
            ..mode_of(
                &[Window::ReactionUnlockAttempt],
                Actor::ReactingMinion,
                &[BARON, Requirement::MayBeLocked],
                &[Effect::TargetAttemptsBlock(1)],
            )
        },
    ],
    ..CARD
};

/// "Only usable by a locked Gangrel. This Gangrel unlocks and attempts to
/// block. During this action, this Gangrel can burn 1 blood to get +1
/// intercept. Lock this Gangrel after action resolution if they did not
/// block this action." The burn once (rules-qa 79.1).
pub static EYES_OF_THE_WILD: CardDef = CardDef {
    name: "Eyes of the Wild",
    modes: &[unlock_attempt!(
        &[Requirement::LockedActor, Requirement::CanAttemptBlock,],
        &[
            Effect::UnlockActor,
            Effect::AttemptBlock,
            Effect::BurnForInterceptThisAction,
            Effect::LockIfNoBlock,
        ]
    )],
    ..CARD
};

/// "[obf][pre] Reduce the acting minion's stealth to 0. (The acting minion
/// can still increase their stealth.) [OBF][PRE] As above, and if this
/// vampire blocks, they can strike: combat ends during the first round of
/// the resulting combat." (1 blood.) Any time before resolution, no attempt
/// needed (LSJ 20020612); a fixed -X by ruling, X the stealth as played
/// (RTR 20030519) — the exception to live conditions.
pub static NIGHT_TERRORS: CardDef = CardDef {
    name: "Night Terrors",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[],
            &[Effect::ReduceStealthToZero],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[],
            &[
                Effect::ReduceStealthToZero,
                Effect::IfBlocks(BlockRider::CombatEndsFirstRound),
            ],
        ),
    ],
    ..CARD
};

/// "[obf][pre] Reduce a bleed against you by 3. [OBF][PRE] Lock this
/// vampire to reduce a bleed against you to 0. (The acting minion can
/// still increase the bleed amount.)" (1 blood; a combo card.)
pub static VISIONS_OF_ZAPATHASURA: CardDef = CardDef {
    name: "Visions of Zapathasura",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(3)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::LockActor, Effect::ReduceBleedToZero],
        ),
    ],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] This vampire attempts to block the current
/// action, ignoring the normal prey, predator or target restrictions for
/// blocking actions." Only who may block is widened: a barred blocker
/// (Seduction) or a Methuselah who declined stays out (RTR 19950413, RTR
/// 20020501); one attempt only — continued as if unblocked, the action
/// needs another (LSJ 20030227).
pub static EAGLES_SIGHT: CardDef = CardDef {
    name: "Eagle's Sight",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::CanAttemptBlockAnyone],
            &[Effect::AttemptBlock],
        ),
    ],
    ..CARD
};

/// "Only usable by a locked vampire. [ani] This vampire unlocks and attempts
/// to block. If this vampire does not block this action, lock them after
/// action resolution. [ANI] As above, and if this vampire does not block
/// this action, put this card on them after action resolution. This
/// vampire can burn this card to get +1 intercept. A vampire can have only
/// one Dogged Pursuit." (Ravnos.)
pub static DOGGED_PURSUIT: CardDef = CardDef {
    name: "Dogged Pursuit",
    modes: &[
        unlock_attempt!(
            &[Requirement::LockedActor, Requirement::CanAttemptBlock],
            &[
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::LockIfNoBlock,
            ]
        ),
        unlock_attempt!(
            &[Requirement::LockedActor, Requirement::CanAttemptBlock],
            &[
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::LockIfNoBlock,
                Effect::PutOnActorIfNoBlock,
            ]
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::HostAttempting,
            Requirement::YourAttemptNeedsIntercept,
        ],
        &[Effect::BurnSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Only usable during a bleed action directed at you. Do not replace until
/// after this action. +2 intercept. A vampire cannot play both Elder
/// Intervention and cards named Pack Tactics during the same action." (1
/// blood.) Any bleed against you, redirected ones included (RTR 19960530).
pub static ELDER_INTERVENTION: CardDef = CardDef {
    name: "Elder Intervention",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[intercept(
        &[
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::InterceptNeeded,
            Requirement::ActorNotPlayedThisAction("Pack Tactics"),
        ],
        &[Effect::AddIntercept(2)],
    )],
    ..CARD
};

/// "Only usable by a locked vampire. This vampire wakes (they ignore the
/// requirement to be unlocked for playing reaction cards and attempting to
/// block until the end of the action). If they do not block this action, they
/// burn 1 blood before action resolution." The blood as the action begins to
/// resolve (LSJ 19990421) — another minion's block included, the block being
/// the resolution — not after a block of theirs, even one
/// continued (LSJ 20070417), blocks before the card not counted (ANK
/// 20230319); playable in the as-played window of an action, not in combat
/// (ANK 20210819), after resolution too (LSJ 20091123).
pub static FORCED_AWAKENING: CardDef = CardDef {
    name: "Forced Awakening",
    modes: &[mode_of(
        &[Window::Wake, Window::CardAsPlayed],
        Actor::ReactingMinion,
        &[Requirement::ActorVampire, Requirement::LockedActor],
        &[Effect::Wake, Effect::BurnIfNoBlock(1)],
    )],
    ..CARD
};

/// "[for] Only usable by a locked vampire who has blocked, after block
/// resolution. Unlock this vampire. [FOR] Only usable by a locked vampire
/// during an action directed at you (or a card you control). Unlock this
/// vampire." (1 blood.)
pub static FORCED_VIGILANCE: CardDef = CardDef {
    name: "Forced Vigilance",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[Requirement::LockedActor, Requirement::ActorHasBlocked],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &[Requirement::LockedActor, Requirement::DirectedAtYou],
            &[Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] As above, and if this vampire blocks, put this
/// card on the acting minion; you still control this card. During a bleed
/// action against the controller of the attached minion, this reacting
/// vampire can burn this card to get +1 bleed." The card goes to the ash
/// heap as played and on the acting minion as the block lands (ANK
/// 20220805; rules-qa 47.1); the bleed burn only before resolution (ANK
/// 20180531, 20231124).
pub static MELANGE: CardDef = CardDef {
    name: "Melange",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::PutOnActingIfBlocks,
                Effect::StillYours,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::ActingMinion,
        &[
            Requirement::YouControlThisCard,
            Requirement::ActingIsBy,
            Requirement::IsBleed,
            Requirement::BleedAgainstHostController,
        ],
        &[Effect::BurnSelf, bleed(1, false)],
    )],
    ..CARD
};

/// "Only usable by a locked vampire during a bleed action against you.
/// [ani] Unlock this vampire. [ANI] As above, with 1 optional press during
/// the resulting combat if this vampire blocks."
pub static RATS_WARNING: CardDef = CardDef {
    name: "Rat's Warning",
    modes: &[
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &RATS_WARNING_REQUIRES,
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &RATS_WARNING_REQUIRES,
            &[Effect::UnlockActor, Effect::IfBlocks(BlockRider::Press)],
        ),
    ],
    ..CARD
};

const RATS_WARNING_REQUIRES: [Requirement; 3] = [
    Requirement::LockedActor,
    Requirement::IsBleed,
    Requirement::DirectedAtYou,
];

/// "[dom] Only usable if a younger vampire is bleeding you, after blocks are
/// declined. Lock this reacting vampire. Change the target of the bleed to
/// another Methuselah other than the acting vampire's controller (that
/// Methuselah can attempt to block). [DOM] As above, but the acting vampire
/// can be the same age or older." Blocks failed on stealth were declined
/// (ANK 20211003); before any "would be successful" card (LSJ 19980105);
/// only to a Methuselah the bleed could target (PIB 20130711).
pub static REDIRECTION: CardDef = CardDef {
    name: "Redirection",
    modes: &[
        ModeDef {
            target: REDIRECT_TARGET,
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                    Requirement::ActingVampire,
                    Requirement::ActingYounger,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
        ModeDef {
            target: REDIRECT_TARGET,
            ..mode_of(
                &[Window::ActionBlocksDeclined],
                Actor::ReactingMinion,
                &[
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                    Requirement::BlocksDeclined,
                    Requirement::ActingVampire,
                ],
                &[Effect::LockActor, Effect::RedirectBleed],
            )
        },
    ],
    ..CARD
};

/// "Requires a vampire with capacity 7 or more. [ani] +1 intercept. [ANI]
/// Only usable by a locked vampire. This vampire unlocks and attempts to
/// block." Already attempting, it keeps its attempt (ANK 20181122-2); only
/// if it could attempt (LSJ 20010714-2), the usual prey, predator and
/// target limits applying (ANK 20180623); the attempt stands without a
/// target left (LSJ 20090514).
pub static SENSE_THE_SAVAGE_WAY: CardDef = CardDef {
    name: "Sense the Savage Way",
    modes: &[
        intercept(
            &[
                Requirement::ActorCapacityAtLeast(7),
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(1)],
        ),
        unlock_attempt!(
            &[
                Requirement::ActorCapacityAtLeast(7),
                Requirement::LockedActor,
                Requirement::CanAttemptBlock,
            ],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
    ],
    ..CARD
};

/// "[aus] Reduce a bleed against you by 1. [AUS] Reduce a bleed against you
/// by 2." Before the bleed is successful (TOM 19960303, LSJ 20061212),
/// before or after block attempts.
pub static TELEPATHIC_COUNTER: CardDef = CardDef {
    name: "Telepathic Counter",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(2)],
        ),
    ],
    ..CARD
};

/// "[ani] or [cel] +1 intercept. [ANI] or [CEL] As above, and strike cards
/// cost the acting minion +1 blood or life during the resulting combat if
/// this vampire blocks." (Path of Caine.) Paid as declared, a granted
/// strike too (LSJ 20090529, LSJ 20090703).
pub static ENSNARE_A_BEAST: CardDef = CardDef {
    name: "Ensnare a Beast",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1), Effect::StrikeTollIfBlocks(1)],
        ),
    ],
    ..CARD
};

/// "[ani] or [tha] Only usable by a locked vampire. This vampire unlocks and
/// attempts to block. [ANI] or [THA] Reduce a bleed against you by 3." (1
/// blood; Path of Caine.) Already attempting too (ANK 20181122-2); not if
/// it cannot attempt (LSJ 20010714-2), the prey, predator and target
/// restrictions kept (ANK 20180623).
pub static SENTRY_SIGNAL: CardDef = CardDef {
    name: "Sentry Signal",
    modes: &[
        unlock_attempt!(
            &[Requirement::LockedActor, Requirement::CanAttemptBlock],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(3)],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire is about to enter combat with an acting
/// younger vampire. [dom] Unlock the acting vampire and end the action. (Do
/// not lock this vampire if they are blocking.) The acting vampire cannot
/// perform the same action this turn. [DOM] As above, but do not unlock the
/// acting vampire." The action reached resolution: NRA (LSJ 20070709), ended
/// unsuccessfully at once, no combat, nothing more played (RTR 20180719); not
/// against a minion taking the acting vampire's place (ANK 20171212). As a
/// block succeeds, or against the combat the action itself begins (a rush,
/// Deep Song: ANK 20200702), blocks declined, by an unlocked or woken vampire,
/// a reaction; against the combat Psyche! queues with an unlocked older
/// vampire (LSJ 19991025), not Hedonism's, whose vampire is not the acting
/// one. Each version splits in two (`lines`).
pub static OBEDIENCE: CardDef = CardDef {
    name: "Obedience",
    lines: &[0, 1, 0, 1],
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::BlockingYoungerActing],
            &[Effect::EndBlockedAction],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::BlockingYoungerActing],
            &[Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocksDeclined, Window::ActionQueuedCombat],
            Actor::ReactingMinion,
            &[Requirement::FoughtByYoungerActing],
            &[Effect::EndBlockedAction],
        ),
        mode_of(
            &[Window::ActionBlocksDeclined, Window::ActionQueuedCombat],
            Actor::ReactingMinion,
            &[Requirement::FoughtByYoungerActing],
            &[Effect::EndBlockedActionLocked],
        ),
    ],
    ..CARD
};

/// "Only usable if an ally or younger vampire is taking an action directed
/// at you (or a card you control). [aus] +2 intercept. [myt] The action
/// fails. Lock this reacting vampire. [MYT] As [myt] above, and the acting
/// minion does not unlock as normal during their next unlock phase." (2
/// blood.) An action at a minion or a card you control is directed at you;
/// "younger" than the reacting vampire. Not while a block is attempted or
/// made (ANK 20260316, LSJ 20041022); failed, it was not blocked (LSJ
/// 20070219) and reached resolution (ANK 20211015, RTR 20180719).
pub static FAERIE_WARDS: CardDef = CardDef {
    name: "Faerie Wards",
    modes: &[
        intercept(
            &[
                Requirement::InterceptNeeded,
                Requirement::DirectedAtYou,
                Requirement::ActingAllyOrYounger,
            ],
            &[Effect::AddIntercept(2)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtYou,
                Requirement::ActingAllyOrYounger,
                Requirement::NoBlockAttempt,
            ],
            &[Effect::LockActor, Effect::ActionFails],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtYou,
                Requirement::ActingAllyOrYounger,
                Requirement::NoBlockAttempt,
            ],
            &[
                Effect::LockActor,
                Effect::ActionFails,
                Effect::ActingSkipsNextUnlock,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Reduce a younger vampire's or an ally's bleed against you by 1.
/// [OBF] Only usable during a referendum before any votes and ballots are
/// cast. Not usable on a referendum that is automatically passing. The
/// acting vampire cannot cast any votes or ballots in this referendum. If
/// the referendum requires a titled vampire, the referendum fails." "Younger"
/// than the reacting vampire; [OBF] in a political action's polling step (a
/// blood hunt takes no reaction), never under an automatic pass (PIB
/// 20150105, LSJ 19980107: its polling window is empty).
pub static CONFUSION_OF_THE_EYE: CardDef = CardDef {
    name: "Confusion of the Eye",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::ActingAllyOrYounger,
            ],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            &[Effect::ActingAbstains, Effect::FailIfTitleRequired],
        ),
    ],
    ..CARD
};

/// "Do not replace until after this action. [ani][aus] +1 intercept. This
/// vampire does not lock for the block. [ANI][AUS] Only usable by a locked
/// vampire. This vampire unlocks and attempts to block with +1 intercept,
/// even if intercept is not yet needed." (1 blood.) [ANI][AUS] locks as
/// usual (no "as above"); already attempting, it keeps its attempt (ANK
/// 20181122-2); only where it could attempt (LSJ 20010714-2, ANK
/// 20180623); the attempt stands without a target left (LSJ 20090514).
pub static READ_THE_WINDS: CardDef = CardDef {
    name: "Read the Winds",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[
        intercept(
            &[Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1), Effect::NoLockForBlock],
        ),
        unlock_attempt!(
            &[
                Requirement::ActorVampire,
                Requirement::LockedActor,
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::AddIntercept(1)
            ]
        ),
    ],
    ..CARD
};

/// "[aus][cel] +1 intercept, with an optional maneuver in the resulting
/// combat if this vampire successfully blocks. [AUS][CEL] As above, but
/// with +2 intercept."
pub static QUICKEN_SIGHT: CardDef = CardDef {
    name: "Quicken Sight",
    modes: &[
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        ),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(2),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        ),
    ],
    ..CARD
};

/// "[san] Reduce a bleed against you by 1. [SAN] Only usable if you control
/// another ready unlocked Blood Brother of the same circle as this Blood
/// Brother. Reduce a bleed against you by 3." A vampire with no circle is
/// in a circle of one (LSJ 20020609).
pub static CAMARADERIE: CardDef = CardDef {
    name: "Camaraderie",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
                Requirement::ControlsOtherReadyUnlockedSameCircle,
            ],
            &[Effect::ReduceBleed(3)],
        ),
    ],
    ..CARD
};

/// "Choose X ready Blood Brothers you control who belong to the same circle
/// as this reacting vampire (including this vampire). Each chosen vampire
/// must burn a blood, or this card has no effect. [san] +X intercept.
/// [SAN] +X intercept, and this vampire may play cards as if he or she
/// possessed all of the chosen Blood Brothers' Disciplines for the
/// remainder of the action." The X chosen as it is played; all burn or
/// none.
pub static GESTALT: CardDef = CardDef {
    name: "Gestalt",
    modes: &[
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::SelfIncluded)),
            ..intercept(
                &[Requirement::InterceptNeeded],
                &[Effect::CircleIntercept { borrow: false }],
            )
        },
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::SelfIncluded)),
            ..intercept(
                &[Requirement::InterceptNeeded],
                &[Effect::CircleIntercept { borrow: true }],
            )
        },
    ],
    ..CARD
};

/// "Only usable during a referendum, before votes and ballots are cast. If
/// the referendum passes and the effect of the referendum causes you to
/// lose pool, the controller of the acting vampire loses the same amount of
/// pool (in addition to the effects of the referendum)." Any decrease
/// counts (ANK 20180719-2), a gain offsets none (ANK 20180813, LSJ
/// 20041025); not during one passing automatically (PIB 20150105).
pub static POISON_PILL: CardDef = CardDef {
    name: "Poison Pill",
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::ReactingMinion,
        &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
        &[Effect::PoisonPill],
    )],
    ..CARD
};

/// "Only usable if this vampire blocks an ally or younger vampire, before
/// block resolution. [obf] Lock this vampire and end the action. This card
/// costs Followers of Set 1 fewer blood. [OBF] As above, but do not lock
/// this vampire." (1 blood.) The block made, the action ends unsuccessfully
/// at once, nothing more played (RTR 20180719, ANK 20200207), the acting
/// minion left locked (no unlock printed); the blocker locked ([obf]) or as
/// it was before the block ([OBF]). Against the minion that was acting as
/// the block was made (ANK 20171212).
pub static MENTAL_MAZE: CardDef = CardDef {
    name: "Mental Maze",
    cheaper_for: Some(("Ministry", 1)),
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActorHasBlocked,
                Requirement::ActingAllyOrYounger,
            ],
            &[Effect::LockBlocker, Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActorHasBlocked,
                Requirement::ActingAllyOrYounger,
            ],
            &[Effect::EndBlockedActionLocked],
        ),
    ],
    ..CARD
};

/// "Only usable by a locked vampire. This vampire unlocks and attempts to
/// block." (1 blood.) The attempt stands without a target left (LSJ
/// 20090514); already attempting too (ANK 20181122-2); not if it cannot
/// attempt (LSJ 20010714-2), the prey, predator and target restrictions
/// kept (ANK 20180623).
pub static ELUDING_THE_ARMS_OF_MORPHEUS: CardDef = CardDef {
    name: "Eluding the Arms of Morpheus",
    modes: &[unlock_attempt!(
        &[
            Requirement::LockedActor,
            Requirement::ActorVampire,
            Requirement::CanAttemptBlock,
        ],
        &[Effect::UnlockActor, Effect::AttemptBlock]
    )],
    ..CARD
};

/// A Guardian Vigil mode: "Requires an Anarch. This Anarch attempts to
/// block", with the Disciplines used.
const fn vigil(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        waives_needed: true,
        ..intercept(&[ANARCH, Requirement::CanAttemptBlock], effects)
    }
}

/// "Requires an Anarch. More than one Discipline can be used to play this
/// card. This Anarch attempts to block. [aus] +1 intercept, even if
/// intercept is not yet needed. [cel] This Anarch gets 1 optional maneuver
/// during the resulting combat if they block. [for] This Anarch does not
/// lock for blocking this action." Before the block succeeds, after the
/// acting Methuselah declined stealth (ANK 20180926); for the whole action,
/// again if it continues as if unblocked (LSJ 20010814-2, ANK 20181127);
/// the maneuver in the block's combat only (LSJ 20010813); already
/// attempting too (ANK 20181122-2); modes by the set of Disciplines used
/// (LSJ 20011204-3).
pub static GUARDIAN_VIGIL: CardDef = CardDef {
    name: "Guardian Vigil",
    modes: &[
        vigil(&[Effect::AttemptBlock, Effect::AddIntercept(1)]),
        vigil(&[Effect::AttemptBlock, Effect::IfBlocks(BlockRider::Maneuver)]),
        vigil(&[Effect::AttemptBlock, Effect::NoLockForBlock]),
        vigil(&[
            Effect::AttemptBlock,
            Effect::AddIntercept(1),
            Effect::IfBlocks(BlockRider::Maneuver),
        ]),
        vigil(&[
            Effect::AttemptBlock,
            Effect::AddIntercept(1),
            Effect::NoLockForBlock,
        ]),
        vigil(&[
            Effect::AttemptBlock,
            Effect::IfBlocks(BlockRider::Maneuver),
            Effect::NoLockForBlock,
        ]),
        vigil(&[
            Effect::AttemptBlock,
            Effect::AddIntercept(1),
            Effect::IfBlocks(BlockRider::Maneuver),
            Effect::NoLockForBlock,
        ]),
    ],
    ..CARD
};

/// "[pre] Reduce a bleed against you by 1. [tem] Cancel an action card as it
/// is played (the acting minion does not lock). [TEM] Usable even though
/// there is no action. Cancel a non-out-of-turn master card as it is played
/// by another Methuselah, and its cost is not paid. That Methuselah gets +1
/// master phase action." (2 blood.) The cancels at once, nothing but wakes
/// first (LSJ 20061207, LSJ 20021011); the canceled card still played (ANK
/// 20190104); any action card (ANK 20200813-2), not one played otherwise
/// than from hand (RTR 20001020); [TEM] not in combat (LSJ 20080618), its
/// no-action use not extended to wakes (PIB 20120808).
pub static REWIND_TIME: CardDef = CardDef {
    name: "Rewind Time",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[Requirement::PlayedCard(CardFilter::ActionCard)],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardIsMaster,
                Requirement::PlayedByOtherSeat,
                Requirement::PlayedNotOutOfTurn,
            ],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::CanceledGetsMasterAction,
            ],
        ),
    ],
    ..CARD
};

/// "[aus] This reacting vampire gets +1 intercept. [AUS] Only usable if a
/// minion controlled by your predator successfully bleeds you. Your
/// predator burns 1 pool." (1 blood.) [AUS] after the bleed resolved, as
/// Ilonka's.
pub static BURNT_OFFERINGS: CardDef = CardDef {
    name: "Burnt Offerings",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[
                Requirement::ActingByPredator,
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::BleedSuccessful,
            ],
            &[Effect::ActingControllerBurnsPool(1)],
        ),
    ],
    ..CARD
};

/// "[aus] Reduce a bleed against you by 1. [dai] Requires an infernal
/// vampire. Only usable if this vampire blocks, before block resolution.
/// Put 4 pact counters on the acting minion; if the number of pact counters
/// equals or exceeds their capacity or cost, burn those counters to make
/// them infernal. [DAI] As [dai] above, and the acting minion's controller
/// burns 1 pool." The pool whether or not the counters reach it (LSJ
/// 20100205-2, ANK 20221007); the Discipline played counts (LSJ
/// 20011204-3).
pub static DIABOLIC_LURE: CardDef = CardDef {
    name: "Diabolic Lure",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActorHasBlocked,
                Requirement::ActorInfernal,
            ],
            &[Effect::PactCountersOnActing(4)],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActorHasBlocked,
                Requirement::ActorInfernal,
            ],
            &[
                Effect::PactCountersOnActing(4),
                Effect::ActingControllerBurnsPool(1),
            ],
        ),
    ],
    ..CARD
};

/// "[dem] Reduce a bleed against you by 2. [DEM] Only usable during the
/// polling step of a political action. This vampire gets +4 votes against
/// the referendum." Not by a vampire voting in favour; the votes force its
/// vote against, and stop counting while it is forced in favour (LSJ
/// 20031115, 20031119); not in an automatic pass (PIB 20150105).
pub static WRONG_AND_CROSSWISE: CardDef = CardDef {
    name: "Wrong and Crosswise",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(2)],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            &[Requirement::PollingStep, Requirement::ActorNotVotingFor],
            &[Effect::AddVotesAgainst(4)],
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action before votes
/// and ballots are cast. If the referendum passes, the next referendum a
/// vampire you control calls passes automatically (skip the polling step)."
/// No "this turn": whenever that referendum comes; none of the "during a
/// referendum" effects in it, and its margin none (LSJ 19980107); not in
/// an automatic pass (PIB 20150105).
pub static MALKAVIAN_RIDER_CLAUSE: CardDef = CardDef {
    name: "Malkavian Rider Clause",
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::ReactingMinion,
        &[Requirement::PollingStep, Requirement::NoVotesCast],
        &[Effect::NextReferendumPassesIfPasses],
    )],
    ..CARD
};

const FAST_REACTION_REQUIRES: &[Requirement] = &[
    Requirement::CombatFromBlock,
    Requirement::BlockerOwn,
    Requirement::ActorNotBlocker,
    Requirement::NoCombatQueued,
];

/// "Only usable after a combat between a blocking minion you control other
/// than this vampire and the acting minion. [aus] Lock this vampire. This
/// vampire enters combat with the acting minion. The first round of this
/// new combat, the acting minion cannot strike. [AUS] As above, with an
/// optional press." Not with a combat already queued (RTR 20020501); after
/// it, the effects ending combat and then doing something lost, but an
/// unlock (LSJ 19980109); unable to strike, no strike's maneuver either
/// (LSJ 20001126), extra strikes still gained (LSJ 19970814-2).
pub static FAST_REACTION: CardDef = CardDef {
    name: "Fast Reaction",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            FAST_REACTION_REQUIRES,
            &[
                Effect::LockActor,
                Effect::QueueCombatAfterBlock {
                    with_blocker: false,
                    press: false,
                },
            ],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            FAST_REACTION_REQUIRES,
            &[
                Effect::LockActor,
                Effect::QueueCombatAfterBlock {
                    with_blocker: false,
                    press: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable by a locked vampire. [qui] Only usable during an action
/// directed at you (or a card you control). This vampire unlocks and
/// attempts to block. [QUI] This vampire unlocks and attempts to block."
/// Sense the Savage Way's rulings: the attempt stands with no target left
/// (LSJ 20090514), by one attempting already (ANK 20181122-2), not by one
/// that could not attempt (LSJ 20010714-2), the usual limits (ANK
/// 20180623).
pub static BLACK_SUNRISE: CardDef = CardDef {
    name: "Black Sunrise",
    modes: &[
        unlock_attempt!(
            &[
                Requirement::DirectedAtYou,
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::CanAttemptBlock,
            ],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
        unlock_attempt!(
            &[
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::CanAttemptBlock,
            ],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [aus] Look at the acting Methuselah's hand. [chi]
/// Choose another ready minion you control. The chosen minion unlocks and
/// attempts to block. [dem] Give another minion you control +1 intercept."
/// [aus] after the target's block decision (LSJ 20100507, ANK
/// 20210131-1); [chi] the forced attempt keeps the blocking restrictions
/// (ANK 20180623, LSJ 20010714-2), Organized Resistance's shape; [dem] to
/// the minion of yours attempting to block, when needed.
pub static NETWAR: CardDef = CardDef {
    name: "Netwar",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[ANARCH],
            &[Effect::PeekActingControllersHand],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::OtherThanPlayer,
                    Requirement::CanAttemptBlock,
                ],
            ),
            waives_needed: true,
            ..mode_of(
                &[Window::ReactionUnlockAttempt],
                Actor::ReactingMinion,
                &[ANARCH],
                &[Effect::TargetAttemptsBlock(0)],
            )
        },
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::ActorNotBlocking,
            ],
            &[Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

/// "[pre][ser] Reduce a bleed against you by 2. [PRE][SER] Only usable
/// during a political action, after blocks are declined. Cancel an action
/// modifier card as it is played, and its cost is not paid." The bleed at
/// its player, after a redirect too; the cancel Hide the Mind's, after the
/// action succeeds too (Voter Captivation, Freak Drive; ANK 20180909).
pub static OPHIDIAN_GAZE: CardDef = CardDef {
    name: "Ophidian Gaze",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(2)],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::IsPolitical,
                Requirement::AfterBlocksDeclined,
                Requirement::PlayedCardType(CardType::ActionModifier),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

const MUMMY_WRAITH_ZOMBIE: &[Label] = &[Label::Mummy, Label::Wraith, Label::Zombie];

/// "Usable by a locked vampire. [nec] Unlock a mummy, wraith, or zombie ally
/// you control. [NEC] Unlock up to two mummy, wraith, and/or zombie allies
/// you control." (1 blood.) The allies chosen as it is played; [NEC]'s
/// second picked by its terms, the first again picking none more; an
/// unlocked one a legal no-op.
pub static FUNERAL_WAKE: CardDef = CardDef {
    name: "Funeral Wake",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(MUMMY_WRAITH_ZOMBIE),
                ],
            ),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::MayBeLocked],
                &[Effect::UnlockTarget],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(MUMMY_WRAITH_ZOMBIE),
                ],
            ),
            terms: Some(Terms::OwnAllyOfSubtype(MUMMY_WRAITH_ZOMBIE)),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::MayBeLocked],
                &[Effect::UnlockTarget, Effect::UnlockChosen],
            )
        },
    ],
    ..CARD
};

/// "Only usable when a bleed against you is successful or a referendum
/// passes. Play after resolution. [pot] This vampire inflicts 1 damage on
/// the acting minion. Only one Touch of Pain can be played each action.
/// [POT] As above, but for 2 damage." (1 blood.) After every combat, still
/// during the action (PIB 20150915); the damage out of combat, as
/// Neighborhood Watch Commander's.
pub static TOUCH_OF_PAIN: CardDef = CardDef {
    name: "Touch of Pain",
    modes: &[
        ModeDef {
            limit: Some(Limit::OnePerAction),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ReactingMinion,
                TOUCH_OF_PAIN_WHEN,
                &[Effect::DamageActing(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::OnePerAction),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ReactingMinion,
                TOUCH_OF_PAIN_WHEN,
                &[Effect::DamageActing(2)],
            )
        },
    ],
    ..CARD
};

const TOUCH_OF_PAIN_WHEN: &[Requirement] = &[Requirement::AnyOf(&[
    &[
        Requirement::IsBleed,
        Requirement::DirectedAtYou,
        Requirement::BleedSuccessful,
    ],
    &[Requirement::ReferendumPassed],
])];

/// "Requires a Black Hand vampire. Only usable when a vampire who is not
/// Black Hand is bleeding you. Reduce the bleed amount by 2."
pub static TRUTH_IN_INK: CardDef = CardDef {
    name: "Truth in Ink",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[
            Requirement::ActorBlackHand,
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::ActingVampire,
            Requirement::ActingNotBlackHand,
        ],
        &[Effect::ReduceBleed(2)],
    )],
    ..CARD
};

const FOLLOW_REQUIRES: &[Requirement] = &[
    Requirement::ActorBlackHand,
    Requirement::IsHunt,
    Requirement::ActionSuccessful,
];

/// "Requires a Black Hand vampire. Only usable when a hunt action is
/// successful, after resolution. Lock this Black Hand vampire. He or she
/// enters combat with the acting vampire. This reacting vampire gets an
/// optional maneuver or press in that combat." After all combats, still in
/// the action. The maneuver or press is named as it is played.
pub static FOLLOW_THE_BLOOD: CardDef = CardDef {
    name: "Follow the Blood",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            FOLLOW_REQUIRES,
            &[Effect::FollowActing { maneuver: true }],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            FOLLOW_REQUIRES,
            &[Effect::FollowActing { maneuver: false }],
        ),
    ],
    lines: &[0, 0],
    ..CARD
};

/// "Requires a ready anarch. Lock this anarch and one other unlocked ready
/// anarch you control to cancel a library card as it is played. Usable even
/// if there is no action. Not usable during your own turn." (2 blood.) The
/// canceled card's cost still paid (no "cost is not paid": ANK 20260216).
pub static POWER_OF_ALL: CardDef = CardDef {
    name: "Power of All",
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::ReactingMinion,
        &[
            ANARCH,
            Requirement::NotOwnTurn,
            Requirement::ControlsOtherUnlockedAnarch,
            Requirement::PlayedCard(CardFilter::Any),
        ],
        &[
            Effect::LockActor,
            Effect::LockOtherAnarch,
            Effect::CancelPlayed { refund: false },
        ],
    )],
    ..CARD
};

/// "Requires an Anarch. [ani] Only usable during an action directed at a
/// minion or location you control. The action fails unless the acting minion
/// burns 2 blood (allies cannot burn blood). [ser] +1 intercept. [tha] Reduce
/// a bleed against you by 2." Not during a block attempt (LSJ 20041022); it
/// was not blocked (LSJ 20070219).
pub static DETECT_AUTHORITY: CardDef = CardDef {
    name: "Detect Authority",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::NoBlockAttempt,
                Requirement::AnyOf(&[
                    &[Requirement::DirectedAtYourMinion],
                    &[Requirement::DirectedAtYourCard(&[CardFilter::Location])],
                ]),
            ],
            &[Effect::ActingBurnsOrFails {
                n: 2,
                or_life: false,
            }],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[ANARCH, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[ANARCH, Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(2)],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [aus] Only usable if the acting vampire would gain 1
/// or more blood. Instead, the acting vampire and this reacting Anarch each
/// gain 1 blood. [dem] Only usable during the polling step of a political
/// action. This vampire gets +4 votes. [for] Only usable if an ally is
/// acting. The action fails and the ally takes 1 environmental damage. Lock
/// this Anarch." [aus]: the acting vampire's next gain this action, of any
/// kind (owner, 2026-11-02).
pub static FINAL_LOOSENING: CardDef = CardDef {
    name: "Final Loosening",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[ANARCH, Requirement::ActingVampire],
            &[Effect::SplitBloodGain],
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[ANARCH, Requirement::PollingStep],
            &[Effect::AddVotes(4)]
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::ActingIsAlly,
                Requirement::NoBlockAttempt,
            ],
            &[
                Effect::LockActor,
                Effect::DamageActing(1),
                Effect::ActionFails,
            ],
        ),
    ],
    ..CARD
};

/// The allies printed "Gargoyle creature".
const GARGOYLE_CREATURE_ALLIES: CardFilter = CardFilter::NamedAny(&["Rock Cat"]);

/// "Usable by a locked vampire. Unlock a gargoyle creature ally or a ready
/// slave Gargoyle you control." (Tremere, Tremere antitribu.)
pub static THEIR_MASTERS_VOICE: CardDef = CardDef {
    name: "Their Master's Voice",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::AnyOf(&[
                    &[Requirement::TargetAllyCard(GARGOYLE_CREATURE_ALLIES)],
                    &[
                        Requirement::ActorReady,
                        Requirement::ActorSlave,
                        Requirement::ActorClan("Gargoyle"),
                    ],
                ]),
            ],
        ),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked],
            &[Effect::UnlockTarget],
        )
    }],
    ..CARD
};

/// "Requires a Laibon. Only usable on an action directed at another Laibon
/// you control or on a bleed against you. +1 intercept. If this block
/// fails, the acting minion may choose to make the action fail. If the
/// action succeeds, this Laibon may lock (after resolution) to enter combat
/// with the acting minion." Only when intercept is needed (ANK 20200329);
/// not a locked Laibon, woken or not (PIB 20121107); a failed action is no
/// blocked one (LSJ 20070219), resolved for NRA (ANK 20211015).
pub static FAMILIAL_BOND: CardDef = CardDef {
    name: "Familial Bond",
    modes: &[intercept(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::InterceptNeeded,
            Requirement::AnyOf(&[
                &[Requirement::DirectedAtYourOtherOfSect(Sect::Laibon)],
                &[Requirement::IsBleed, Requirement::DirectedAtYou],
            ]),
        ],
        &[Effect::AddIntercept(1), Effect::FailOrFightBond],
    )],
    ..CARD
};

/// "Requires a Laibon. [cel] This Laibon burns 1 blood to get +1 intercept.
/// [CEL] Lock this Laibon or an Aye on him or her to unlock another ready
/// Laibon. Not usable by a blocking Laibon." The blood not reduced by cost
/// reductions, and needed to play it (ANK 20210226); any Methuselah's
/// Laibon (D11).
pub static SAVANNAH_RUNNER: CardDef = CardDef {
    name: "Savannah Runner",
    lines: &[0, 1, 1],
    modes: &[
        intercept(
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorBloodAtLeast(1),
                Requirement::InterceptNeeded,
            ],
            &[Effect::BurnActorBlood(1), Effect::AddIntercept(1)],
        ),
        savannah_runner_unlock(
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorNotBlocking,
            ],
            &[Effect::LockActor, Effect::UnlockTarget],
        ),
        savannah_runner_unlock(
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorNotBlocking,
                Requirement::ActorHoldsUnlocked(Holding::Named("Aye"), 1),
            ],
            &[
                Effect::LockActorHeld(Holding::Named("Aye"), 1),
                Effect::UnlockTarget,
            ],
        ),
    ],
    ..CARD
};

/// Savannah Runner [CEL]: lock to unlock another ready Laibon.
const fn savannah_runner_unlock(
    requires: &'static [Requirement],
    effects: &'static [Effect],
) -> ModeDef {
    ModeDef {
        windows: &[Window::ReactionDuringAction],
        actor: Actor::ReactingMinion,
        requires,
        target: target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::TargetSect(Sect::Laibon),
                Requirement::OtherThanPlayer,
            ],
        ),
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// Taking the Skin: Vulture's [abo] and [ABO] modes, as a reaction.
const fn vulture_skin() -> ModeDef {
    intercept(
        &[
            Requirement::InterceptNeeded,
            Requirement::ActorWithout(Holding::Named("Taking the Skin: Minion")),
            Requirement::ActorWithout(Holding::Named("Taking the Skin: Vulture")),
        ],
        &[
            Effect::AddIntercept(1),
            Effect::PutOnActorNow,
            Effect::Layer(Modifier::BearerSuperiorDiscipline("flight")),
        ],
    )
}

/// "Skin. [abo] [REFLEX] Cancel a frenzy card played on this vampire as it
/// is played. [abo] +1 intercept, and put this card on this vampire. This
/// vampire has flight [FLIGHT]. Burn this card during your next unlock
/// phase. A minion can have only one skin. [ABO] As above, and this vampire
/// gets an optional maneuver each combat." The skins: Taking the Skin:
/// Minion and this.
pub static TAKING_THE_SKIN_VULTURE: CardDef = CardDef {
    name: "Taking the Skin: Vulture",
    modes: &[ABO_REFLEX, vulture_skin(), vulture_skin()],
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[Requirement::CardMode(2)],
        Limit::PerCombat,
        &[Effect::Maneuver],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Only usable during a referendum. [pre] This reacting vampire gains 2
/// votes. [PRE] This reacting vampire gains 4 votes." Not during a
/// referendum passing automatically (PIB 20150105, LSJ 19980107).
pub static DREAD_GAZE: CardDef = CardDef {
    name: "Dread Gaze",
    modes: &[
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::AddVotes(2)]
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::AddVotes(4)]
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [for] Reduce a bleed against you by 2. [nec] +1
/// intercept. [obt] Only usable after a vampire successfully bleeds you. The
/// acting vampire burns 2 blood." (1 blood.) As Party Out Of Bounds; [obt]
/// after the bleed resolved.
pub static FRIEND_OF_MINE: CardDef = CardDef {
    name: "Friend of Mine",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[ANARCH, Requirement::DirectedAtYou, Requirement::IsBleed],
            &[Effect::ReduceBleed(2)],
        ),
        intercept(
            &[ANARCH, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::ActingVampire,
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::BleedSuccessful,
            ],
            &[Effect::ActingBurnsBlood(2)],
        ),
    ],
    ..CARD
};

/// "Requires a ready anarch. Only usable when a non-anarch minion is
/// acting. [ani] Only usable by a locked vampire. This vampire unlocks and
/// attempts to block. [cel] +1 intercept. Not usable if the acting minion
/// has Celerity [cel]. [dom] Only usable when you are being bled by a
/// younger vampire. Lock this vampire to cause the action to fail." [ani]
/// as Eagle's Sight's: by a vampire attempting already (ANK 20181122-2),
/// not by one who cannot (LSJ 20010714-2), the targets kept (ANK 20180623),
/// the attempt made if the target went (LSJ 20090514); [dom] not once a
/// block is attempted (ANK 20260316, LSJ 20041022).
pub static THE_MOLE: CardDef = CardDef {
    name: "Mole, The",
    modes: &[
        unlock_attempt!(
            &[
                Requirement::LockedActor,
                ANARCH,
                Requirement::ActingSectNot(Sect::Anarch),
                Requirement::CanAttemptBlock,
            ],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
        intercept(
            &[
                ANARCH,
                Requirement::ActingSectNot(Sect::Anarch),
                Requirement::ActingLacksDiscipline("cel"),
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::ActingSectNot(Sect::Anarch),
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::ActingVampire,
                Requirement::ActingYounger,
                Requirement::NoBlockAttempt,
            ],
            &[Effect::LockActor, Effect::ActionFails],
        ),
    ],
    ..CARD
};

/// "Only usable during a referendum. Lock this reacting vampire to force the
/// acting vampire to abstain (this can cancel that vampire's votes and
/// ballots)." (1 blood.) Never under an automatic pass (PIB 20150105, LSJ
/// 19980107).
pub static IRREGULAR_PROTOCOL: CardDef = CardDef {
    name: "Irregular Protocol",
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::ReactingMinion,
        &[Requirement::ActorVampire, Requirement::AnyPollingStep],
        &[Effect::LockActor, Effect::ActingAbstains],
    )],
    ..CARD
};

/// "Do not replace until after this action. Only usable during a bleed
/// against you. This reacting vampire gets +2 intercept. A vampire cannot
/// play both Pack Tactics and Elder Intervention during the same action."
/// (1 blood.)
pub static PACK_TACTICS: CardDef = CardDef {
    name: "Pack Tactics",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[intercept(
        &[
            Requirement::ActorVampire,
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::InterceptNeeded,
            Requirement::ActorNotPlayedThisAction("Elder Intervention"),
        ],
        &[Effect::AddIntercept(2)],
    )],
    ..CARD
};

/// "Requires a ready anarch. Only usable as the action is announced. Lock
/// this reacting minion. If the acting minion has a vehicle, the action
/// fails, the vehicle is burned, and the acting minion takes 2 damage (not
/// preventable). Otherwise, the action gets -1 stealth." After the acting
/// Methuselah's own as-announced effects (LSJ 20081105), before the other
/// modifiers and reactions (ANK 20190425); the failed action reached
/// resolution (ANK 20211015, RTR 20180719), was not blocked (LSJ 20070219).
pub static CAR_BOMB: CardDef = CardDef {
    name: "Car Bomb",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::ActingHolds(Holding::Label(Label::Vehicle)),
            ],
            &[
                Effect::LockActor,
                Effect::BurnActingHeld(Holding::Label(Label::Vehicle)),
                Effect::UnpreventableDamageActing(2),
                Effect::ActionFails,
            ],
        ),
        mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::ReactingMinion,
            &[
                ANARCH,
                Requirement::ActingHoldsNone(Holding::Label(Label::Vehicle)),
            ],
            &[Effect::LockActor, Effect::ActionStealthMinus(1)],
        ),
    ],
    ..CARD
};

/// "Lock this reacting vampire. Give this card to the controller of the
/// acting minion and move an action modifier from that Methuselah's ash
/// heap to this card. The chosen action modifier costs that Methuselah's
/// vampires an additional blood. That Methuselah may burn this card by
/// discarding a copy of the chosen action modifier card during his or her
/// discard phase. A Methuselah can have only 1 Elder Michaelis's Hold."
/// Locked, a blocker's attempt fails (LSJ 20010702); leaving play, the card
/// on it burns (LSJ 20021128); none in that ash heap, not played (D14,
/// spec §3.1.1); allies not taxed (D16).
pub static ELDER_MICHAELISS_HOLD: CardDef = CardDef {
    name: "Elder Michaelis's Hold",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[Requirement::HoldRecipient(Recipient::ActingController)],
        &[
            Effect::LockActor,
            Effect::GiveHold {
                to: Recipient::ActingController,
                of: CardType::ActionModifier,
            },
            Effect::Layer(Modifier::StoredCardsCostBlood(1)),
        ],
    )],
    abilities: &[HOLD_DISCARD],
    ..CARD
};

/// "Requires a primogen. [REACTION] +1 intercept. [REACTION] Only usable by
/// a locked primogen. This primogen unlocks and attempts to block." Sense
/// the Savage Way's shape.
pub static EMBOLDENED_COUNCILOR: CardDef = CardDef {
    name: "Emboldened Councilor",
    modes: &[
        intercept(
            &[PRIMOGEN, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        unlock_attempt!(
            &[
                Requirement::LockedActor,
                PRIMOGEN,
                Requirement::CanAttemptBlock,
            ],
            &[Effect::UnlockActor, Effect::AttemptBlock]
        ),
    ],
    ..CARD
};

/// "[REACTION] Reduce a bleed against you by 1. [REACTION] Only usable
/// during a referendum. This Kiasyd gains 4 votes." (Kiasyd.) The polling
/// step, none in a referendum passing automatically (PIB 20150105).
pub static COVINCRAFT: CardDef = CardDef {
    name: "Covincraft",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::AddVotes(4)]
        ),
    ],
    ..CARD
};

/// "[pro] Burn 1 blood to get +1 intercept. [spi] +1 intercept. [SPI] +2
/// intercept." The blood an effect, not reduced, and needed (ANK 20210226).
pub static EARS_OF_THE_HARE: CardDef = CardDef {
    name: "Ears of the Hare",
    modes: &[
        intercept(
            &[
                Requirement::InterceptNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(2)]),
    ],
    ..CARD
};

/// "[aus] This vampire burns 1 blood to reduce a bleed against you by 1.
/// [myt] Reduce a bleed against you by 1. [MYT] Reduce a bleed against any
/// Methuselah by 1." The blood an effect, needed (ANK 20210226); [MYT] in
/// sequence (ANK 20200607).
pub static FOLDEROL: CardDef = CardDef {
    name: "Folderol",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed],
            &[Effect::ReduceBleed(1)],
        ),
    ],
    ..CARD
};

/// "[aus] Reduce a bleed against you by 1. [val] The action fails, unless
/// the acting minion burns 1 blood. Only one Hide the Heart can be played at
/// [val] each action. [VAL] Reduce a bleed against you by 2, or lock to
/// reduce a bleed against any Methuselah by 2." [val] in sequence (ANK
/// 20200607), not while a block is attempted or made (ANK 20260316, LSJ
/// 20041022); an ally cannot pay (LSJ 20050216, ANK 20190701); [VAL]'s lock
/// by an unlocked vampire (ANK 20230817). [VAL] splits in two.
pub static HIDE_THE_HEART: CardDef = CardDef {
    name: "Hide the Heart",
    lines: &[0, 1, 2, 2],
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        ModeDef {
            limit: Some(Limit::OnePerActionThisMode),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::NoBlockAttempt],
                &[Effect::ActingBurnsOrFails {
                    n: 1,
                    or_life: false,
                }],
            )
        },
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(2)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::ActorUnlockedToLock],
            &[Effect::LockActor, Effect::ReduceBleed(2)],
        ),
    ],
    ..CARD
};

/// "+1 intercept." (Flight.)
pub static PATROL: CardDef = CardDef {
    name: "Patrol",
    modes: &[intercept(
        &[Requirement::InterceptNeeded],
        &[Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "[pre] Reduce a bleed against you by 1. [str] The acting minion gets -1
/// stealth. [str] is not a Discipline. [STR] As [str] above, and the action
/// fails unless the acting minion burns 1 blood or life." Any time before
/// resolution (LSJ 20020612), in sequence (ANK 20200607); [STR] not while a
/// block is attempted or made (ANK 20260316, LSJ 20041022), failed, not
/// blocked (LSJ 20070219).
pub static SCOBAX: CardDef = CardDef {
    name: "Scobax",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[],
            &[Effect::ActionStealthMinus(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::NoBlockAttempt],
            &[
                Effect::ActionStealthMinus(1),
                Effect::ActingBurnsOrFails {
                    n: 1,
                    or_life: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// Scry the Hearthstone's cancel: a card requiring Chimerstry or
/// Obfuscate, as played (PIB 20130704).
const CHI_OR_OBF: Requirement = Requirement::AnyOf(&[
    &[Requirement::PlayedRequiresDiscipline("chi")],
    &[Requirement::PlayedRequiresDiscipline("obf")],
]);

/// "Only usable during an action directed at you (or a card you control).
/// [tha] +1 intercept. [vis] As [tha] above, with 1 optional maneuver
/// during the resulting combat if this vampire blocks. [VIS] Cancel an
/// action card or action modifier card requiring Chimerstry [chi] or
/// Obfuscate [obf] as it is played, and its cost is not paid." The
/// maneuver in the block's combat only, again on a second block (LSJ
/// 20010813, 20010814-2); the cancel at once, nothing but wakes first (LSJ
/// 20061207, 20021011), the card still played (ANK 20190104). [VIS] splits:
/// an action card's, a modifier's.
pub static SCRY_THE_HEARTHSTONE: CardDef = CardDef {
    name: "Scry the Hearthstone",
    lines: &[0, 1, 2, 2],
    modes: &[
        intercept(
            &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        intercept(
            &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCard(CardFilter::ActionCard),
                Requirement::PlayedActionCardTargetsYou,
                CHI_OR_OBF,
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardType(CardType::ActionModifier),
                Requirement::DirectedAtYou,
                CHI_OR_OBF,
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

/// "[for] Only usable during an action directed at you (or a card you
/// control). +1 intercept. [FOR] Reduce a bleed against you by 1." [FOR]
/// is not "as above": no intercept.
pub static STEADFASTNESS: CardDef = CardDef {
    name: "Steadfastness",
    modes: &[
        intercept(
            &[Requirement::DirectedAtYou, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
    ],
    ..CARD
};

/// "[str] +1 intercept, even if intercept is not yet needed. If this
/// vampire successfully blocks this action, he or she unlocks at the end of
/// the action. [str] is not a Discipline. [STR] Only usable when a bleed
/// against you is about to be successful. The bleed burns no pool (but is
/// still successful), this vampire is locked and enters combat with the
/// acting minion." (1 blood.) [STR]: the Edge gained, the action resolved
/// before the combat (ANK 20200221); the burn option with every [str]
/// vampire in torpor (LSJ 20091203).
pub static STRIX: CardDef = CardDef {
    name: "Strix",
    modes: &[
        intercept(
            &[Requirement::ActorAttempting],
            &[Effect::AddIntercept(1), Effect::UnlockAtEndIfBlocks],
        ),
        mode_of(
            &[Window::ActionWouldBeSuccessful],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[
                Effect::BleedBurnsNoPool,
                Effect::LockActor,
                Effect::FightActingAtResolution,
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Burn 1 blood to get +1 intercept. [vis] +1 intercept, or give +1
/// intercept to a vampire to whom this vampire is enslaved. [VIS] Reduce a
/// bleed against you by 2." The blood an effect, needed, not reduced (ANK
/// 20210226); its master a vampire of its controller's of the clan it is
/// enslaved to (ANK 20210124). [vis] splits.
pub static VOICES_OF_THE_CASTLE: CardDef = CardDef {
    name: "Voices of the Castle",
    lines: &[0, 1, 1, 2],
    modes: &[
        intercept(
            &[
                Requirement::InterceptNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingOfActorsMasterClan,
            ],
            &[Effect::AttemptingIntercept(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(2)],
        ),
    ],
    ..CARD
};

/// "Choose another ready unlocked vampire you control of the same sect as
/// this reacting vampire. These two vampires attempt to block, using the sum
/// of their intercept to see if the block succeeds. If successful, both lock
/// and then you choose one to be the blocking vampire (and the other ceases
/// to be blocking)." One attempt of the two (rules-qa 48.3), joined by one
/// already attempting (ANK 20181122-2), only where each could attempt (LSJ
/// 20010714-2, ANK 20180623); the one not picked still blocked (LSJ
/// 20090309).
pub static COTERIE_TACTICS: CardDef = CardDef {
    name: "Coterie Tactics",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetUnlocked,
                Requirement::OtherThanPlayer,
                Requirement::SameSectAsPlayer,
                Requirement::CanAttemptBlock,
            ],
        ),
        waives_needed: true,
        ..intercept(
            &[Requirement::ActorVampire, Requirement::CanAttemptBlock],
            &[Effect::JointAttemptBlock],
        )
    }],
    ..CARD
};

/// "Only usable during a referendum before any votes or ballots are cast.
/// If the referendum fails, the Methuselah calling the referendum burns 1
/// pool plus 1 additional pool for each vote difference." Not during one
/// passing automatically (PIB 20150105, LSJ 19980107).
pub static ELDER_KINDRED_NETWORK: CardDef = CardDef {
    name: "Elder Kindred Network",
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::ReactingMinion,
        &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
        &[Effect::CallerBurnsPoolIfFails {
            base: 1,
            per_vote: 1,
        }],
    )],
    ..CARD
};

const EYES_OF_THE_BEAST_STEALTH: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Stealth,
    n: -1,
    during: &[],
    who: Bearer::Any,
});

/// "[pro] +1 intercept, and put this card on this vampire. This vampire gets
/// -1 stealth. Burn this card during your discard phase. [PRO] As above,
/// with 1 optional maneuver during the first round of the resulting combat
/// if this vampire blocks." The intercept for this action, the card itself
/// on the vampire; the maneuver only in this action, again on a second
/// block in it (ANK 20191108).
pub static EYES_OF_THE_BEAST: CardDef = CardDef {
    name: "Eyes of the Beast",
    modes: &[
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::PutOnActor,
                EYES_OF_THE_BEAST_STEALTH,
            ],
        ),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::ManeuverFirstRound),
                Effect::PutOnActor,
                EYES_OF_THE_BEAST_STEALTH,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Reduce a bleed against you by 1 for each point of stealth the acting
/// minion has when this card is played." (1 blood.) The stealth as the card
/// resolves, none below 1.
pub static KEEP_IT_SIMPLE: CardDef = CardDef {
    name: "Keep it Simple",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[Requirement::IsBleed, Requirement::DirectedAtYou],
        &[Effect::ReduceBleedByActingStealth],
    )],
    ..CARD
};

/// "Only usable when this vampire successfully blocks an ally or a younger
/// vampire (play before combat, if any). This vampire doesn't lock for
/// successfully blocking." Left as it was before the block (as Mental Maze
/// [OBF]).
pub static MINOR_IRRITATION: CardDef = CardDef {
    name: "Minor Irritation",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ReactingMinion,
        &[
            Requirement::ActorVampire,
            Requirement::MayBeLocked,
            Requirement::ActorHasBlocked,
            Requirement::ActingAllyOrYounger,
        ],
        &[Effect::BlockerNotLockedForBlock],
    )],
    ..CARD
};

const SHATTERED_MIRROR_ON: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::ActorHasBlocked,
    Requirement::ActingAllyOrYounger,
    Requirement::IsBleed,
    Requirement::DirectedAtYou,
    Requirement::ActingHoldsNone(Holding::Named("Shattered Mirror")),
];

const SHATTERED_MIRROR_BLEED: Effect = Effect::Layer(Modifier::Bearer {
    stat: Stat::Bleed,
    n: -1,
    during: &[],
    who: Bearer::Any,
});

/// "Only usable if this vampire blocks an ally or younger vampire bleeding
/// you, before block resolution. [dem] Put this card on the acting minion,
/// lock this vampire, and end the action. The attached minion gets -1
/// bleed. The attached vampire can burn this card as an action that costs 1
/// blood. A minion can have only one Shattered Mirror. [DEM] As above, but
/// do not lock this vampire." The action ends at once, nothing more played
/// on it (RTR 20180719, ANK 20200207); the card controlled by the attached
/// minion's Methuselah.
pub static SHATTERED_MIRROR: CardDef = CardDef {
    name: "Shattered Mirror",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            SHATTERED_MIRROR_ON,
            &[
                Effect::PutOnActingNow,
                SHATTERED_MIRROR_BLEED,
                Effect::LockBlocker,
                Effect::EndBlockedActionLocked,
            ],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            SHATTERED_MIRROR_ON,
            &[
                Effect::PutOnActingNow,
                SHATTERED_MIRROR_BLEED,
                Effect::EndBlockedActionLocked,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::PayBlood(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Do not replace until after the current turn. [pro] +1 intercept, only
/// usable during a directed action. [PRO] +1 intercept." Any directed
/// action; replaced as the turn ends.
pub static SONAR: CardDef = CardDef {
    name: "Sonar",
    delayed_replacement: Some(Until::EndOfTurn),
    modes: &[
        intercept(
            &[Requirement::ActionDirected, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
    ],
    ..CARD
};

const VOICE_OF_MADNESS_ON: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::ActorHasBlocked,
    Requirement::ActingAllyOrYounger,
];

/// "Only usable if this vampire blocks an ally or younger vampire, before
/// block resolution. [dem] Lock this vampire and end the action. [DEM] As
/// above, and the acting minion burns 1 blood or life." (1 blood.) The
/// action ends at once, nothing more played on it (RTR 20180719, ANK
/// 20200207).
pub static VOICE_OF_MADNESS: CardDef = CardDef {
    name: "Voice of Madness",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            VOICE_OF_MADNESS_ON,
            &[Effect::LockBlocker, Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            VOICE_OF_MADNESS_ON,
            &[
                Effect::ActingBurnsBlood(1),
                Effect::LockBlocker,
                Effect::EndBlockedActionLocked,
            ],
        ),
    ],
    ..CARD
};

/// "Usable by a locked vampire. [chi] Only usable during the polling step
/// of a political action. This vampire gets +3 votes. [CHI] Only usable if
/// an ally or younger vampire is performing an action directed at a minion
/// you control. Burn 2 blood to have the action fail." Not on a referendum
/// passing automatically (PIB 20150105); the 2 blood an effect, needed to
/// play (ANK 20210226); not once a block is attempted or made (ANK
/// 20260316, LSJ 20041022).
pub static ARMY_OF_APPARITIONS: CardDef = CardDef {
    name: "Army of Apparitions",
    modes: &[
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::PollingStep],
            &[Effect::AddVotes(3)]
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActingAllyOrYounger,
                Requirement::DirectedAtYourMinion,
                Requirement::NoBlockAttempt,
                Requirement::ActorBloodAtLeast(2),
            ],
            &[Effect::BurnActorBlood(2), Effect::ActionFails],
        ),
    ],
    ..CARD
};

/// "[ser] Reduce a bleed against you by 1. [SER] As above, and after action
/// resolution, if the bleed resolved for 0 (or less), the acting minion
/// burns 1 blood or life." The burn ordered by the acting Methuselah among
/// the after-resolution effects (ANK 20180206).
pub static ECSTASY: CardDef = CardDef {
    name: "Ecstasy",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1), Effect::BurnActingAfterZeroBleed(1)],
        ),
    ],
    ..CARD
};

/// "Requires a vampire. Usable by a locked vampire. Choose a younger locked
/// vampire you control. The chosen vampire can play reaction cards and
/// attempt to block as though unlocked until the current action is
/// concluded. A vampire may play only one Fillip each turn." A wake of the
/// chosen vampire (advanced rules §5.2.3), in an as-played window too
/// (rules-qa 2.4).
pub static FILLIP: CardDef = CardDef {
    name: "Fillip",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetLocked,
                Requirement::YoungerThanPlayer,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..wake!(
            &[Requirement::MayBeLocked, Requirement::ActorVampire],
            &[Effect::WakeTarget]
        )
    }],
    ..CARD
};

/// "Only usable if a vampire would successfully hunt. [qui] The acting
/// vampire gets -1 hunt and, after action resolution, takes 1 unpreventable
/// environmental damage. Lock this reacting vampire. [QUI] As above, but do
/// not lock this reacting vampire." The hunt unblocked, before its blood;
/// a hunt gaining no blood is not successful (LSJ 20050720-2).
pub static FOUL_BLOOD: CardDef = CardDef {
    name: "Foul Blood",
    modes: &[
        mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::ReactingMinion,
            &[Requirement::HuntWouldSucceed],
            &[
                Effect::HuntBonusThisAction(-1),
                Effect::DamageAfterResolution {
                    n: 1,
                    aggravated: false,
                },
                Effect::LockActor,
            ],
        ),
        mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::ReactingMinion,
            &[Requirement::HuntWouldSucceed],
            &[
                Effect::HuntBonusThisAction(-1),
                Effect::DamageAfterResolution {
                    n: 1,
                    aggravated: false,
                },
            ],
        ),
    ],
    ..CARD
};

/// Hard Case's play: this vampire's successful block of an ally or younger
/// vampire, locked by it (ANK 20190708).
const HARD_CASE_ON: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::ActorHasBlocked,
    Requirement::ActingAllyOrYounger,
];

/// "Only usable when this vampire successfully blocks an ally or younger
/// vampire. [for] Cancel the resulting combat. [FOR] As above, and destroy
/// a weapon or vehicle on the acting minion." The action still blocked, no
/// combat (advanced rules §3.5.4); [FOR] names a card there must be
/// (advanced rules §1.6.5).
pub static HARD_CASE: CardDef = CardDef {
    name: "Hard Case",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            HARD_CASE_ON,
            &[Effect::CancelBlockCombat],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetOnActing,
                    Requirement::AnyOf(&[
                        &[Requirement::TargetWeapon],
                        &[Requirement::TargetCard(CardFilter::HasLabel(
                            Label::Vehicle,
                        ))],
                    ]),
                ],
            ),
            ..mode_of(
                &[Window::ActionBlocked],
                Actor::ReactingMinion,
                HARD_CASE_ON,
                &[Effect::CancelBlockCombat, Effect::BurnTargetCard],
            )
        },
    ],
    ..CARD
};

/// "[chi] The acting minion gets -1 stealth until the end of the turn.
/// [CHI] Reduce a bleed against any Methuselah by 1." [chi] any time before
/// resolution, no attempt needed (LSJ 20020612); [CHI] by the impulse
/// (ANK 20200607).
pub static IGNIS_FATUUS: CardDef = CardDef {
    name: "Ignis Fatuus",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[],
            &[Effect::ActingLasting(
                Lasting::Stealth(-1),
                Expiry::EndOfTurn,
            )],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed],
            &[Effect::ReduceBleed(1)],
        ),
    ],
    ..CARD
};

/// "Only usable when an ally or younger vampire is bleeding you, after
/// blocks are declined. Lock this reacting vampire. Choose another
/// Methuselah other than the acting minion's controller. The acting minion
/// is now bleeding the chosen Methuselah. Only one Lost in Translation may
/// be played each action." Before any "would be successful" play (LSJ
/// 19980105); after an attempt short of the stealth (ANK 20211003).
pub static LOST_IN_TRANSLATION: CardDef = CardDef {
    name: "Lost in Translation",
    modes: &[ModeDef {
        target: target(
            TargetKind::Seat,
            &[Requirement::NotActingController, Requirement::NotSelf],
        ),
        limit: Some(Limit::OnePerAction),
        ..mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::ReactingMinion,
            &[
                Requirement::ActorVampire,
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
                Requirement::BlocksDeclined,
                Requirement::ActingAllyOrYounger,
            ],
            &[Effect::LockActor, Effect::RedirectBleed],
        )
    }],
    ..CARD
};

/// "Not usable if the acting minion is an Banu Haqim or wraith or has
/// flight [FLIGHT]. Reduce a bleed against you by 1. If the acting minion is
/// an ally or vampire with capacity 5 or less, reduce the bleed amount by 3
/// instead." Flight a trait, printed or gained (rulebook "Flight"); the 3
/// read live as the bleed resolves (D13).
pub static NEST_OF_EAGLES: CardDef = CardDef {
    name: "Nest of Eagles",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::ActingNotClan("Banu Haqim"),
            Requirement::ActingNotAllyOf(&[Label::Wraith]),
            Requirement::ActingLacksDiscipline("flight"),
        ],
        &[
            Effect::ReduceBleed(1),
            Effect::If {
                on: On::Acting,
                requires: &[Requirement::TargetAllyOrCapacityAtMost(5)],
                then: &Effect::ReduceBleed(2),
            },
        ],
    )],
    ..CARD
};

/// "Only usable by a vampire who has been chosen for a contract on the
/// acting minion. This vampire attempts to block with +2 intercept and gets
/// an optional maneuver in the resulting combat if successful. Usable by a
/// locked vampire even if intercept is not yet needed." Chosen as the
/// contract was played, not by its effect in play (LSJ 20070708, LSJ
/// 20071109); locked, no other reaction as if unlocked (LSJ 20080605); one
/// attempt (LSJ 20030227); already attempting too (ANK 20181122-2); not if
/// it cannot attempt (LSJ 20010714-2, ANK 20180623).
pub static OPEN_DOSSIER: CardDef = CardDef {
    name: "Open Dossier",
    modes: &[ModeDef {
        waives_needed: true,
        ..intercept(
            &[
                Requirement::MayBeLocked,
                Requirement::ActorChosenForContractOnActing,
                Requirement::CanAttemptBlockLocked,
            ],
            &[
                Effect::AttemptBlockLocked,
                Effect::AddIntercept(2),
                Effect::IfBlocks(BlockRider::Maneuver),
            ],
        )
    }],
    ..CARD
};

/// Pseudo-Blindness's play: by the vampire attempting to block, on an
/// action modifier played using Chimerstry or Obfuscate (PIB 20130704).
const PSEUDO_BLINDNESS_ON: &[Requirement] = &[
    Requirement::ActorAttempting,
    Requirement::PlayedCardType(CardType::ActionModifier),
    Requirement::AnyOf(&[
        &[Requirement::PlayedRequiresDiscipline("chi")],
        &[Requirement::PlayedRequiresDiscipline("obf")],
    ]),
];

/// "Only usable by a blocking vampire. [chi] Cancel an action modifier card
/// requiring Chimerstry [chi] or Obfuscate [obf] as it is played. [CHI] As
/// above, and the acting minion cannot use cards requiring Chimerstry or
/// Obfuscate during the resulting combat if this vampire blocks." Its cost
/// paid (ANK 20260216); immediately, only wakes before (LSJ 20061207, LSJ
/// 20021011).
pub static PSEUDO_BLINDNESS: CardDef = CardDef {
    name: "Pseudo-Blindness",
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            PSEUDO_BLINDNESS_ON,
            &[Effect::CancelPlayed { refund: false }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            PSEUDO_BLINDNESS_ON,
            &[
                Effect::CancelPlayed { refund: false },
                Effect::IfBlocks(BlockRider::OpponentBarredDisciplines(&["chi", "obf"])),
            ],
        ),
    ],
    ..CARD
};

/// Revelation of Despair's play: this vampire's block, before its
/// resolution.
const REVELATION_OF_DESPAIR_ON: &[Requirement] =
    &[Requirement::MayBeLocked, Requirement::ActorHasBlocked];

/// "Only usable if this vampire blocks, before block resolution. [ser] The
/// acting minion burns 1 blood or life. [SER] Put 1 corruption counter on
/// the acting minion. If the number of your corruption counters on the
/// minion equals or exceeds their capacity or cost, you can burn those
/// counters to steal the target minion." Stolen, the block stands and the
/// blocker locks (ANK 20220127); gone, the action ends and the blocker
/// does not lock (RBK resolve-the-action).
pub static REVELATION_OF_DESPAIR: CardDef = CardDef {
    name: "Revelation of Despair",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            REVELATION_OF_DESPAIR_ON,
            &[Effect::ActingBurnsBlood(1)],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            REVELATION_OF_DESPAIR_ON,
            &[Effect::CorruptActingMayStealAtCapacity],
        ),
    ],
    ..CARD
};

/// "[cel] +1 intercept. Not usable if the acting minion has Celerity [cel].
/// [CEL] +1 intercept. Not usable if the acting minion has superior
/// Celerity [CEL]." The bar read as played (The Mole [cel]).
pub static ROOFTOP_SHADOW: CardDef = CardDef {
    name: "Rooftop Shadow",
    modes: &[
        intercept(
            &[
                Requirement::ActingLacksDiscipline("cel"),
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(1)],
        ),
        intercept(
            &[
                Requirement::ActingLacksSuperior("cel"),
                Requirement::InterceptNeeded,
            ],
            &[Effect::AddIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Requires a ready archbishop, priscus, cardinal or regent. Only usable
/// after a combat involving this vampire and a non-titled Sabbat vampire;
/// only usable if the opposing vampire is ready. Usable by a locked
/// vampire. The opposing vampire goes into torpor." The opposing vampire
/// the target, its traits and the titles the effective ones read live
/// (rules-digest §3.15).
pub static CARDINAL_SIN_INSUBORDINATION: CardDef = CardDef {
    name: "Cardinal Sin: Insubordination",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetFoughtPlayer,
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Sabbat),
                Requirement::TargetUntitled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[
                Requirement::ActorTitleIn(&[
                    TitleClass::Archbishop,
                    TitleClass::Priscus,
                    TitleClass::Cardinal,
                    TitleClass::Regent,
                ]),
                Requirement::MayBeLocked,
            ],
            &[Effect::TargetToTorpor],
        )
    }],
    ..CARD
};

/// "[obt] +1 intercept. [OBT] As above, and if this vampire blocks, put
/// this card on the acting minion. The attached minion gets -1 stealth when
/// bleeding this reacting vampire's controller. Any minion can burn this
/// card as a +1 stealth action." (1 blood.) To the ash heap as played, on
/// the acting minion as the block lands; gone from the ash heap by then,
/// no effect (ANK 20220805). The reacting vampire's controller read live.
pub static DARKSIGHT: CardDef = CardDef {
    name: "Darksight",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::PutOnActingIfBlocks,
                Effect::Layer(Modifier::BearerStealthBleedingPlayer(-1)),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Do not replace until your next unlock phase. +1 intercept. Not usable
/// by a vampire with more than 0 intercept." (1 blood.) Replaced before
/// cards unlock (ANK 20200629-2); the intercept read live; never an ally's,
/// its blood cost unpaid by life (rulebook, allies).
pub static LEGWORK: CardDef = CardDef {
    name: "Legwork",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[intercept(
        &[
            Requirement::InterceptNeeded,
            Requirement::NotVampireWithInterceptAbove(0),
        ],
        &[Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "Only usable after a minion successfully bleeds you for 3 or more. Put
/// this card on the acting minion. Brujah antitribu get +1 strength in
/// combat with the attached minion. Brujah antitribu can enter combat with
/// the attached minion as a Ⓓ action. If the attached minion is in torpor,
/// burn this card." (Brujah antitribu.) The amount the bleed resolved for;
/// the rush any other Methuselah's Brujah antitribu's (spec §3.7.5), an
/// action requiring the clan (LSJ 20080604).
pub static VENDETTA: CardDef = CardDef {
    name: "Vendetta",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ReactingMinion,
        &[
            Requirement::IsBleed,
            Requirement::DirectedAtYou,
            Requirement::BleedSuccessful,
            Requirement::BledAtLeast(3),
        ],
        &[
            Effect::PutOnActingNow,
            Effect::Layer(Modifier::ClanStrengthVsBearer {
                clan: "Brujah antitribu",
                n: 1,
            }),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetIsHost,
                Requirement::ActorReady,
                Requirement::NotControlled,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorClan("Brujah antitribu"),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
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

/// "[cel] Reduce a bleed against you by 1. [val] Burn X pool to reduce a
/// bleed against you by 2X+1. [VAL] Only usable when a minion is bleeding
/// you for 1 or more. Put this card on the acting minion. You still control
/// this card. This minion gets -1 bleed when bleeding you. Any minion may
/// burn this card as a +1 stealth Ⓓ action." (1 blood.) Played via one
/// Discipline, it requires that one (LSJ 20011204-3); X chosen as played
/// (spec §3.1.1), the pool an effect, not a cost; the -1 read live, the
/// current bleed too.
pub static AVERSION: CardDef = CardDef {
    name: "Aversion",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        ),
        ModeDef {
            terms: Some(Terms::XPool),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::IsBleed, Requirement::DirectedAtYou],
                &[Effect::ReduceBleedForPoolX { mul: 2, plus: 1 }],
            )
        },
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::BleedAmountAtLeast(1),
            ],
            &[
                Effect::PutOnActingNow,
                Effect::StillYours,
                Effect::Layer(Modifier::HostBleedAgainstController(-1)),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Requires a minion with a Kerrie. Usable by a locked minion. Play during
/// an action directed at this minion or a card on this minion. Only usable
/// when a vampire without Auspex [aus] is acting. The action ends
/// (unsuccessfully), and no cost is paid. A minion may play only one Bind
/// the Night-Walker each turn." Ends at once, nothing more played (RTR
/// 20180719), having reached resolution (ANK 20211015); not once a block is
/// attempted or made (LSJ 20050114's reading: ANK 20260316, LSJ
/// 20041022); the action's cost is paid at resolution, never reached.
pub static BIND_THE_NIGHT_WALKER: CardDef = CardDef {
    name: "Bind the Night-Walker",
    modes: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::ActorHolds(Holding::Named("Kerrie")),
                Requirement::DirectedAtActorOrItsCard,
                Requirement::ActingVampire,
                Requirement::ActingLacksDiscipline("aus"),
                Requirement::NoBlockAttempt,
            ],
            &[Effect::EndBlockedActionLocked],
        )
    }],
    ..CARD
};

/// "[ani] This vampire burns 1 blood to get +1 intercept. [spi] +1
/// intercept. [SPI] This reacting vampire attempts to block the current
/// action, ignoring the normal prey, predator or target restrictions for
/// blocking actions." The blood an effect, needed to play, not reduced
/// (ANK 20210226); [SPI] as Eagle's Sight [AUS] (RTR 19950413, RTR
/// 20020501, LSJ 20030227).
pub static FALCONS_EYE: CardDef = CardDef {
    name: "Falcon's Eye",
    modes: &[
        intercept(
            &[
                Requirement::ActorBloodAtLeast(1),
                Requirement::InterceptNeeded,
            ],
            &[Effect::BurnActorBlood(1), Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::CanAttemptBlockAnyone],
            &[Effect::AttemptBlock],
        ),
    ],
    ..CARD
};

/// "Only usable if a minion is bleeding you. [aus][obe] You can look at the
/// acting minion's controller's hand. [AUS][OBE] As above, and the bleed
/// amount is reduced by 1 for each action modifier card in their hand." A
/// combo (both Disciplines); the count as it resolves.
pub static GLARE_OF_LIES: CardDef = CardDef {
    name: "Glare of Lies",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::PeekActingControllersHand],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[
                Effect::PeekActingControllersHand,
                Effect::ReduceBleedPerActingHandCard(CardType::ActionModifier),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire blocks, before block resolution. [pre]
/// During the resulting combat, this vampire can strike: combat ends. If
/// they do so and the acting minion is an ally or younger vampire, unlock
/// this blocking vampire before combat ends. [tem] This blocking vampire
/// sets the range for the first round of the resulting combat. [TEM] The
/// acting minion does not unlock during their next unlock phase." (1
/// blood.) Before combat (LSJ 20020204); the unlock only with this strike
/// (RTR 20020501); an earlier range setter first (PIB 20120214).
pub static INTERNAL_RECURSION: CardDef = CardDef {
    name: "Internal Recursion",
    lines: &[0, 1, 1, 2],
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[Effect::IfBlocks(BlockRider::CombatEndsStrike {
                unlock_vs_ally_or_younger: true,
            })],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[Effect::IfBlocks(BlockRider::RangeFirstRound(Range::Close))],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[Effect::IfBlocks(BlockRider::RangeFirstRound(Range::Long))],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[Effect::ActingSkipsNextUnlock],
        ),
    ],
    ..CARD
};

/// "Only usable during a referendum. Boon. This Guruhi gets 3 additional
/// votes. If this Guruhi casts votes in favor, and the referendum passes by
/// the number of votes this Guruhi cast or fewer, put this card in play.
/// While this card is in play, that acting vampire may not block this
/// Guruhi. You may burn this card during any Methuselah's unlock phase to
/// move up to 3 blood from that vampire to this Guruhi." (Guruhi.) A
/// reaction: another Methuselah's Guruhi; any referendum's polling step (a
/// blood hunt's takes no minion card, spec §3.7.6; spec §3.7.8.2), never an
/// automatic pass (PIB 20150105);
/// the margin and the cast read at the tally; the move chosen as used, what
/// that vampire has.
pub static KINGS_FAVOR: CardDef = CardDef {
    name: "King's Favor",
    modes: &[polling_mode!(
        Actor::ReactingMinion,
        &[Requirement::AnyPollingStep],
        &[
            Effect::AddVotes(3),
            Effect::PutInPlayIfNarrowPass(Modifier::ChosenCannotBlockChosen)
        ]
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Count { min: 0, max: 3 }),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Controller,
            &[Requirement::YouControlThisCard],
            &[Effect::MoveChosenBloodX, Effect::BurnSelf],
        )
    }],
    ..CARD
};

/// "[aus] +1 intercept. [mel] Give a minion you control (even this one) +1
/// intercept. [MEL] Give a minion +1 intercept." The gift to the minion
/// attempting to block, for the rest of the action (rules-qa 3.2).
pub static TOURETTES_VOICE: CardDef = CardDef {
    name: "Tourette's Voice",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::YourAttemptNeedsIntercept],
            &[Effect::AttemptingIntercept(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[Requirement::AnyAttemptNeedsIntercept],
            &[Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

/// "[ani] +1 intercept. Only usable during a bleed action. [spi] +1
/// intercept. [SPI] Only usable by a locked vampire. This vampire unlocks
/// and attempts to block. Once this action, this vampire can burn 1 blood
/// to get +1 intercept." Already attempting, it keeps its attempt (ANK
/// 20181122-2); only where it could attempt (LSJ 20010714-2, ANK 20180623);
/// the attempt stands without a target left (LSJ 20090514); the burn once
/// (rules-qa 79.1).
pub static SPEAK_WITH_SPIRITS: CardDef = CardDef {
    name: "Speak with Spirits",
    modes: &[
        intercept(
            &[Requirement::InterceptNeeded, Requirement::IsBleed],
            &[Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        unlock_attempt!(
            &[
                Requirement::ActorVampire,
                Requirement::LockedActor,
                Requirement::CanAttemptBlock,
            ],
            &[
                Effect::UnlockActor,
                Effect::AttemptBlock,
                Effect::BurnForInterceptThisAction,
            ]
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] +1 intercept. Only usable when a vampire is acting. [ABO]
/// Only usable by a locked vampire when a vampire is acting. This reacting
/// vampire unlocks."
pub static PREDATORS_COMMUNION: CardDef = CardDef {
    name: "Predator's Communion",
    modes: &[
        ABO_REFLEX,
        intercept(
            &[Requirement::InterceptNeeded, Requirement::ActingVampire],
            &[Effect::AddIntercept(1)],
        ),
        mode_of(
            &[Window::ReactionUnlock],
            Actor::ReactingMinion,
            &[
                Requirement::LockedActor,
                Requirement::ActorVampire,
                Requirement::ActingVampire,
            ],
            &[Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Only usable during an action directed at this vampire. Not
/// usable if the acting minion is an older vampire. The action fails.
/// [ABO] As above, but usable by a locked vampire." (1 blood.) Not once a
/// block is attempted or made (ANK 20260316, LSJ 20041022); failed, it
/// reached resolution (ANK 20211015), was not blocked (LSJ 20070219), and
/// the after-action cards stay playable (ANK 20221205).
pub static UNSEEN_HIBERNATION: CardDef = CardDef {
    name: "Unseen Hibernation",
    modes: &[
        ABO_REFLEX,
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::DirectedAtActor,
                Requirement::ActingNotOlder,
                Requirement::NoBlockAttempt,
            ],
            &[Effect::ActionFails],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::DirectedAtActor,
                Requirement::ActingNotOlder,
                Requirement::NoBlockAttempt,
            ],
            &[Effect::ActionFails],
        ),
    ],
    ..CARD
};

const PEACEMAKER_ON: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::ActorHasBlocked,
    Requirement::DirectedAtYou,
    Requirement::NotContinued,
];

/// "Only usable if this vampire blocks an action directed at you (or a card
/// you control), before block resolution. [pre] Lock this blocking vampire.
/// The action continues as if unblocked. This action, all minions get -1
/// bleed and -1 strength. [obe] As [pre] above, and unlock this blocking
/// vampire after action resolution. [OBE] As [obe] above, but all minions
/// get -2 bleed and -2 strength and cannot use weapons." Modifiers and
/// reactions stay, declines too (RTR 19941109, ANK 20190116); the unlock
/// after all the action's combats (Strix's).
pub static PEACEMAKER: CardDef = CardDef {
    name: "Peacemaker",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            PEACEMAKER_ON,
            &[
                Effect::LockBlocker,
                Effect::ContinueUnblocked,
                Effect::AllMinionsThisAction {
                    bleed: -1,
                    strength: -1,
                    no_weapons: false,
                },
            ],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            PEACEMAKER_ON,
            &[
                Effect::LockBlocker,
                Effect::ContinueUnblocked,
                Effect::AllMinionsThisAction {
                    bleed: -1,
                    strength: -1,
                    no_weapons: false,
                },
                Effect::UnlockAtEndIfBlocks,
            ],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            PEACEMAKER_ON,
            &[
                Effect::LockBlocker,
                Effect::ContinueUnblocked,
                Effect::AllMinionsThisAction {
                    bleed: -2,
                    strength: -2,
                    no_weapons: true,
                },
                Effect::UnlockAtEndIfBlocks,
            ],
        ),
    ],
    ..CARD
};

/// "Requires a ready Laibon. Not usable if you control any ready
/// non-Laibon vampires. Reduce a bleed against you made by a non-Laibon
/// controlled by your predator by 1, or burn a blood to cancel a card that
/// would retarget a bleed to you played by a non-Laibon as it is played
/// (no cost is paid)." The cancel at once, only wakes before it (LSJ
/// 20061207, LSJ 20021011); its blood an effect, needed to play; "a
/// non-Laibon" any minion, an ally too.
pub static TERRA_INCOGNITA: CardDef = CardDef {
    name: "Terra Incognita",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ControlsNoReadyVampireNotOfSect(Sect::Laibon),
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::ActingByPredator,
                Requirement::ActingSectNot(Sect::Laibon),
            ],
            &[Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ControlsNoReadyVampireNotOfSect(Sect::Laibon),
                Requirement::PlayedRedirectsBleedToYou,
                Requirement::PlayedByNotOfSect(Sect::Laibon),
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::BurnActorBlood(1),
                Effect::CancelPlayed { refund: true },
            ],
        ),
    ],
    ..CARD
};

/// "[FLIGHT] Only usable when another minion you control enters combat with
/// a minion without flight. Lock this minion. In that combat, this minion
/// may make a hand or melee weapon strike (with or without a strike card)
/// on the opposing minion during normal strike resolution (as if at close
/// range). Dodge will avoid this strike, and damage prevention effects can
/// treat this as a strike from an opposing minion. This minion may be the
/// target of effects that inflict damage or steal blood as a retainer could
/// be." As the combat begins; the "Second" is not in combat, none of its or
/// its retainers' combat abilities apply (LSJ 20051126-2, ANK 20221021). Its
/// strike chosen after its combatant's, in the normal pair only: no aim,
/// no additional strike; a strike card's other riders have no effect.
/// Damage on it resolves out of combat as the strikes are read.
pub static WINGED_SECOND: CardDef = CardDef {
    name: "Winged Second",
    modes: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::OwnOutOfCombat,
        &[
            Requirement::NotActingMethuselah,
            Requirement::FirstRound,
            Requirement::ActorUnlocked,
            Requirement::OpponentWithoutFlight,
        ],
        &[Effect::LockActor, Effect::JoinAsSecond],
    )],
    ..CARD
};

/// "Only usable if this Baali blocks an ally or younger vampire, before
/// block resolution. Lock this Baali. This Baali inflicts 1 unpreventable
/// damage on the acting minion and each retainer on the acting minion. The
/// action ends." (Baali.) Unsuccessfully at once, nothing more played (RTR
/// 20180719, ANK 20200207); the acting minion left locked; an Ilomba on it
/// ordered with it by its controller (LSJ 20090617-2).
pub static BLOODSTORM_OF_CHORAZIN: CardDef = CardDef {
    name: "Bloodstorm of Chorazin",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ReactingMinion,
        &[
            Requirement::MayBeLocked,
            Requirement::ActorHasBlocked,
            Requirement::ActingAllyOrYounger,
        ],
        &[
            Effect::LockBlocker,
            Effect::DamageActingAndRetainers(1),
            Effect::EndBlockedActionLocked,
        ],
    )],
    ..CARD
};

/// "Requires a ready prince, justicar or Inner Circle member. Only usable
/// when another vampire you control enters combat. Lock this reacting
/// vampire and end combat. Each of the vampires involved in that combat
/// goes to torpor." (3 blood.) Played as the combat begins (ANK 20200109);
/// an ally in it untouched (RTR 19960112); no torpor if the combat
/// continues or a new one begins (RTR 20020501, LSJ 20021126).
pub static LEGACY_OF_POWER: CardDef = CardDef {
    name: "Legacy of Power",
    modes: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::OwnOutOfCombat,
        &[
            Requirement::NotActingMethuselah,
            Requirement::FirstRound,
            Requirement::ActorUnlocked,
            Requirement::ActorTitleIn(&[
                TitleClass::Prince,
                TitleClass::Justicar,
                TitleClass::InnerCircle,
            ]),
            Requirement::OwnCombatantVampire,
        ],
        &[
            Effect::LockActor,
            Effect::CombatantVampiresToTorporAfterCombat,
            Effect::EndCombat,
        ],
    )],
    ..CARD
};

/// "[aus] +1 intercept. [AUS] Put this card on the acting vampire. You still
/// control this card. This reacting vampire gets +1 intercept when the
/// vampire with this card attempts to bleed you. The vampire with this card
/// can burn this card as a Ⓓ action." (1 blood.) [AUS] with no block
/// attempt, by several minions on one action (LSJ 19990611).
pub static SINS_OF_THE_CAUCHEMAR: CardDef = CardDef {
    name: "Sins of the Cauchemar",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::ActingVampire],
            &[
                Effect::PutOnActingNow,
                Effect::StillYours,
                Effect::Layer(Modifier::ByInterceptVsBearerBleedingYou(1)),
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

/// "Only usable if a vampire controlled by your predator is about to
/// successfully hunt. The hunting vampire gets +2 hunt this action and put
/// this card on them; you still control this card. The attached vampire
/// must burn 1 additional blood to announce a bleed action (if it is not
/// canceled as played) against you." (2 blood; Ministry.) The hunt
/// unblocked and gaining blood (LSJ 20050720-2); a card hunt too (RTR
/// 20030519, RTR 20180511).
pub static TAINTED_VITAE: CardDef = CardDef {
    name: "Tainted Vitae",
    modes: &[mode_of(
        &[Window::ActionBlocksDeclined],
        Actor::ReactingMinion,
        &[
            Requirement::ActingByPredator,
            Requirement::ActingVampire,
            Requirement::HuntWouldSucceed,
        ],
        &[
            Effect::HuntBonusThisAction(2),
            Effect::PutOnActingNow,
            Effect::StillYours,
            Effect::Layer(Modifier::HostBleedAnnounceTollVsController(1)),
        ],
    )],
    ..CARD
};

/// "Only usable if this Baali blocks, before block resolution. Put this
/// card on the acting vampire. If there are any vampires in torpor that the
/// attached vampire can diablerize, they cannot perform any action other
/// than diablerie (although they are free not to perform any action). If
/// they must hunt, they can choose to diablerize a vampire instead."
/// (Baali.) An empty one hunts or diablerizes (LSJ 20081213-2); nothing on
/// one barred from diablerie (LSJ 20050324-2).
pub static UNDYING_THIRST: CardDef = CardDef {
    name: "Undying Thirst",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ReactingMinion,
        &[
            Requirement::MayBeLocked,
            Requirement::ActorHasBlocked,
            Requirement::ActingVampire,
        ],
        &[
            Effect::PutOnActingNow,
            Effect::Layer(Modifier::OnlyDiablerieWhileAble),
        ],
    )],
    ..CARD
};

/// "Only usable by a blocking vampire. [chi] Reduce the acting minion's
/// stealth to 0. (The minion can still increase their stealth.) [CHI] As
/// above, and this blocking vampire can strike: steal 1 blood or life
/// (becoming blood) during the resulting combat if they block." (2 blood.)
/// "A blocking vampire" is one attempting to block (PIB 20130704,
/// Pseudo-Blindness's; owner, 2026-11-19); a fixed -X (RTR 20030519); the
/// strike once, any round (RTR 19960112), not ranged (TOM 19951215-2), on an
/// empty minion too (RTR 20010711).
pub static VEILED_SIGHT: CardDef = CardDef {
    name: "Veiled Sight",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::ActorVampire, Requirement::ActorAttempting],
            &[Effect::ReduceStealthToZero],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::ActorVampire, Requirement::ActorAttempting],
            &[
                Effect::ReduceStealthToZero,
                Effect::IfBlocks(BlockRider::StrikeOnceInCombat(StrikeKind::StealBlood {
                    n: 1,
                    ranged: false,
                })),
            ],
        ),
    ],
    ..CARD
};

/// "[dem] Give another ready minion +1 intercept. [DEM] Not usable by a
/// blocking minion. Lock this vampire to unlock another ready minion."
pub static BABBLE: CardDef = CardDef {
    name: "Babble",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ReactingMinion,
            &[
                Requirement::AnyAttemptNeedsIntercept,
                Requirement::ActorNotBlocking,
            ],
            &[Effect::AttemptingIntercept(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::ActorReady, Requirement::OtherThanActor],
            ),
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::ActorNotBlocking],
                &[Effect::LockActor, Effect::UnlockTarget],
            )
        },
    ],
    ..CARD
};

/// Kindred Coercion's picks: any Methuselah's vampires not older than the
/// reacting one (rules-digest D30).
const COERCION_PICKS: &[Requirement] =
    &[Requirement::TargetVampire, Requirement::NotOlderThanPlayer];

/// Kindred Coercion at X blood, X its picks.
const fn coercion(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        terms: Some(Terms::XMinionPicks {
            filter: COERCION_PICKS,
            extra: 0,
            fewer: 0,
            one_exempt: false,
            boost: false,
        }),
        ..polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep],
            effects
        )
    }
}

/// "Only usable during a referendum. [dom] Force X vampires to abstain. This
/// can cancel those vampires' votes and ballots. The affected vampires cannot
/// be older than this reacting vampire. [DOM] As above, but you may change
/// the votes and ballots that the affected vampires cast to votes and
/// ballots of your choice instead. (The affected vampires may choose to
/// abstain if they have not already cast their votes and ballots.)" An
/// uncast pick kept abstaining (RTR 19991001); [DOM] on an uncast one
/// restricts its side (RTR 19991001, LSJ 20030828), the treatment chosen
/// pick by pick (PIB 20131014).
pub static KINDRED_COERCION: CardDef = CardDef {
    name: "Kindred Coercion",
    modes: &[
        coercion(&[Effect::AbstainPicks]),
        coercion(&[Effect::CoercePicks]),
    ],
    ..CARD
};

/// "Only usable during a referendum. Usable by a locked vampire. This vampire
/// gains 3 votes against the referendum. If the acting vampire is Sabbat and
/// the referendum fails, move up to 2 blood from the acting vampire to this
/// vampire." Not by a vampire voting in favor; its votes uncounted while it
/// is turned in favor (LSJ 20031115); its cast forced against (LSJ
/// 20031119).
pub static LOYALIST: CardDef = CardDef {
    name: "Loyalist",
    modes: &[polling_mode!(
        Actor::ReactingMinion,
        &[
            Requirement::AnyPollingStep,
            Requirement::MayBeLocked,
            Requirement::ActorNotVotingFor,
        ],
        &[
            Effect::AddVotesAgainst(3),
            Effect::ActingBloodToActorIfReferendumFails {
                up_to: 2,
                sect: Sect::Sabbat,
            },
        ]
    )],
    ..CARD
};

/// "Requires a ready Black Hand vampire. Do not replace until after this
/// action. This vampire gets +2 intercept. If the acting vampire is Sabbat,
/// this vampire gets an additional +1 intercept. If this vampire does not
/// successfully block this action, he or she is locked after action
/// resolution." The +1 gained or lost as the acting vampire's sect changes
/// (ANK 20190416).
pub static MINISTRY: CardDef = CardDef {
    name: "Ministry",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[intercept(
        &[Requirement::ActorBlackHand, Requirement::InterceptNeeded],
        &[
            Effect::AddIntercept(2),
            Effect::If {
                on: On::Acting,
                requires: &[Requirement::ActorSectIn(&[Sect::Sabbat])],
                then: &Effect::AddIntercept(1),
            },
            Effect::LockIfNoBlock,
        ],
    )],
    ..CARD
};

/// "Only usable when a referendum fails. The controller of the acting
/// vampire burns 2 pool." A political action's referendum held and failed:
/// not a blood hunt (LSJ 20000426), not one canceled (LSJ 20001019), not an
/// ally's (LSJ 20060503); copies add (LSJ 20010124).
pub static POLITICAL_BACKLASH: CardDef = CardDef {
    name: "Political Backlash",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ReactingMinion,
        &[
            Requirement::IsPolitical,
            Requirement::ReferendumFailed,
            Requirement::ActingVampire,
        ],
        &[Effect::ActingControllerBurnsPool(2)],
    )],
    ..CARD
};

/// "Only usable during a referendum. [dom] Force a younger vampire to
/// abstain. This can cancel that vampire's votes and ballots. [DOM] As above,
/// but the affected vampire can be the same age or older."
pub static PULLING_STRINGS: CardDef = CardDef {
    name: "Pulling Strings",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::YoungerThanPlayer],
            ),
            ..polling_mode!(
                Actor::ReactingMinion,
                &[Requirement::AnyPollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }]
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
            ..polling_mode!(
                Actor::ReactingMinion,
                &[Requirement::AnyPollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }]
            )
        },
    ],
    ..CARD
};

/// "Requires a ready vampire. Only usable during the referendum of a
/// political action. This reacting vampire gains 2 votes."
pub static SURPRISE_INFLUENCE: CardDef = CardDef {
    name: "Surprise Influence",
    modes: &[polling_mode!(
        Actor::ReactingMinion,
        &[Requirement::ActorVampire, Requirement::PollingStep],
        &[Effect::AddVotes(2)]
    )],
    ..CARD
};

/// "Only usable during a referendum before any votes and ballots are cast.
/// [pre] If the referendum passes, the controller of the vampire calling the
/// referendum burns 1 pool. [PRE] As above, and any other Methuselahs who
/// cast votes or ballots in favor of the referendum burn 1 pool when the
/// votes are tallied." [pre] after the referendum's effects (LSJ
/// 20090115-2); [PRE] at the tally, before them (RTR 20010711), anyone but
/// the caller's controller.
pub static TREACHERY: CardDef = CardDef {
    name: "Treachery",
    modes: &[
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            &[Effect::CallerBurnsPoolIfPasses(1)]
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            &[
                Effect::CallerBurnsPoolIfPasses(1),
                Effect::TallyPenaltyFavorOthers(1),
            ]
        ),
    ],
    ..CARD
};

/// "Requires a Black Hand vampire. Only usable when attempting to block a
/// directed action. +1 intercept."
pub static WATCH_COMMANDER: CardDef = CardDef {
    name: "Watch Commander",
    modes: &[intercept(
        &[
            Requirement::ActorBlackHand,
            Requirement::ActionDirected,
            Requirement::InterceptNeeded,
        ],
        &[Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "Requires an Independent or Anarch vampire. Only usable if a Camarilla
/// or Sabbat vampire is bleeding you. Reduce the bleed amount by 1." Sects
/// read live (rules-digest D13).
pub static BANNER_OF_NEUTRALITY: CardDef = CardDef {
    name: "Banner of Neutrality",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[
            Requirement::ActorSectIn(IND_OR_ANARCH),
            Requirement::DirectedAtYou,
            Requirement::IsBleed,
            Requirement::ActingVampire,
            Requirement::ActingSectIn(&[Sect::Camarilla, Sect::Sabbat]),
        ],
        &[Effect::ReduceBleed(1)],
    )],
    ..CARD
};

/// A vampire who has blocked, locked or not (Extortion, Set's Call).
const BLOCKER_BY: [Requirement; 3] = [
    Requirement::ActorVampire,
    Requirement::MayBeLocked,
    Requirement::ActorHasBlocked,
];

/// "Only usable by a vampire who has blocked, after block resolution.
/// Usable by a locked vampire. [ser] Put this card on the acting minion.
/// The attached minion burns 1 additional blood to unlock during their
/// unlock phase (allies cannot burn blood). A Methuselah can burn the Edge
/// to burn all Extortion cards they have. [SER] Put this card in play under
/// the control of the acting minion's controller. The controller of this
/// card burns 1 pool during their unlock phase. They can burn the Edge to
/// burn all Extortion cards they have." (1 blood.) The blocker still ready
/// after combat (LSJ 20010725); the blood a cost to unlock (LSJ 20020604,
/// LSJ 20011004); one Edge for all of them (LSJ 20010716).
pub static EXTORTION: CardDef = CardDef {
    name: "Extortion",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &BLOCKER_BY,
            &[
                Effect::PutOnActingNow,
                Effect::Layer(Modifier::HostBloodToUnlock(1)),
            ],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &BLOCKER_BY,
            &[Effect::PutInPlay, Effect::ActingSeatTakesCard],
        ),
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[Requirement::HasEdge],
        &[Effect::BurnEdge, Effect::BurnCopiesYouControl],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(1)],
        effects: &[Effect::BurnPool(1)],
    }],
    ..CARD
};

/// "[pot][pre] Cancel an action modifier that requires Presence [pre] as
/// it is played. That card has no effect. No cost is paid. [POT][PRE] As
/// [pot][pre] above, but cancel an action modifier that requires Dominate
/// [dom]." (1 blood.) The mode played (PIB 20130704); the type as played
/// (rules-digest D18).
pub static IRON_HEART: CardDef = CardDef {
    name: "Iron Heart",
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardType(CardType::ActionModifier),
                Requirement::PlayedRequiresDiscipline("pre"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardType(CardType::ActionModifier),
                Requirement::PlayedRequiresDiscipline("dom"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

/// "[ser] Only usable if this vampire blocks an employ retainer action,
/// before block resolution. This action is successful (and the cost is
/// paid), but this vampire steals the retainer and combat does not occur.
/// [SER] Only usable if this vampire blocks a recruit ally action, before
/// block resolution. This action is successful (and the cost is paid), but
/// this vampire steals the ally and combat does not occur." Its
/// requirements aside (TOM 19960226-1), its entry the recruiter's (LSJ
/// 20030701-2); still blocked for a reader of one (LSJ 20090901).
pub static SETS_CALL: CardDef = CardDef {
    name: "Set's Call",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                BLOCKER_BY[0],
                BLOCKER_BY[1],
                BLOCKER_BY[2],
                Requirement::IsEmploy,
            ],
            &[Effect::BlockedActionSucceedsForBlocker],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                BLOCKER_BY[0],
                BLOCKER_BY[1],
                BLOCKER_BY[2],
                Requirement::IsRecruit,
            ],
            &[Effect::BlockedActionSucceedsForBlocker],
        ),
    ],
    ..CARD
};

const SHILMULO_ON: &[Requirement] = &[
    Requirement::ActorVampire,
    Requirement::BlockerYours,
    Requirement::ActorNotBlocker,
    Requirement::ActorMayBlockActing,
    Requirement::ActorCouldPlayBlockersReactions,
];

/// "Only usable if a minion you control blocks, before block resolution.
/// Not usable if the blocking minion played any reaction cards that this
/// vampire could not play. [chi] This action is blocked with this vampire
/// as the blocking minion instead (and the block is resolved as normal).
/// [CHI] As above, and this vampire gets 1 optional maneuver during the
/// first round of the resulting combat." The new blocker locks, the first
/// stays locked (LSJ 20050304, LSJ 20071210); a vampire unable to block
/// cannot (LSJ 20040319); reactions it could not play bar it (LSJ
/// 20030615, LSJ 20040219).
pub static SHILMULO_DECEPTION: CardDef = CardDef {
    name: "Shilmulo Deception",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            SHILMULO_ON,
            &[Effect::ActorBecomesBlocker],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            SHILMULO_ON,
            &[
                Effect::ActorBecomesBlocker,
                Effect::IfBlocks(BlockRider::ManeuverFirstRound),
            ],
        ),
    ],
    ..CARD
};

/// "[qui] Only usable by a vampire who successfully blocks an action. This
/// vampire gets First Strike with hand and melee weapon strikes during the
/// first round of the resulting combat. [QUI] As above, and the acting
/// minion cannot dodge during the first round of the resulting combat." (1
/// blood.)
pub static VEIL_OF_SILENCE: CardDef = CardDef {
    name: "Veil of Silence",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[Effect::IfBlocks(BlockRider::HandMeleeFirstStrikeFirstRound)],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::ActorHasBlocked],
            &[
                Effect::IfBlocks(BlockRider::HandMeleeFirstStrikeFirstRound),
                Effect::IfBlocks(BlockRider::OpponentNoDodgeFirstRound),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if a Camarilla vampire is acting. +2 intercept." (1
/// blood.)
pub static VENETIAN_CONFERENCE: CardDef = CardDef {
    name: "Venetian Conference",
    modes: &[intercept(
        &[
            Requirement::ActingVampire,
            Requirement::ActingSectIn(&[Sect::Camarilla]),
            Requirement::InterceptNeeded,
        ],
        &[Effect::AddIntercept(2)],
    )],
    ..CARD
};

/// "Requires a ready archbishop, cardinal or regent. Only usable when this
/// vampire has blocked a Sabbat vampire without a title, before combat
/// begins. Put this card on that vampire. You still control this card. Any
/// Sabbat vampire controlled by another Methuselah may enter combat with
/// the vampire with this card as a Ⓓ action. Any Sabbat vampire can burn
/// this card as a Ⓓ action." (2 blood.) The rush by a Sabbat vampire not
/// controlled by the host's controller, the card's player's too; the burn
/// directed at the card's controller (RTR 19991001); both actions require a
/// Sabbat vampire (LSJ 20080604).
pub static CARDINAL_SIN_FAILURE_OF_MISSION: CardDef = CardDef {
    name: "Cardinal Sin: Failure of Mission",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ReactingMinion,
        &[
            Requirement::ActorTitleIn(&[
                TitleClass::Archbishop,
                TitleClass::Cardinal,
                TitleClass::Regent,
            ]),
            Requirement::MayBeLocked,
            Requirement::ActorHasBlocked,
            Requirement::ActingVampire,
            Requirement::ActingSectIn(&[Sect::Sabbat]),
            Requirement::ActingUntitled,
        ],
        &[Effect::PutOnActingNow, Effect::StillYours],
    )],
    abilities: &[
        ModeDef {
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
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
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
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable during a referendum. Cancel the votes and ballots of a
/// vampire who belongs to the same clan as this reacting minion." Any
/// Methuselah's vampire of the clan, itself too; one abstaining already a
/// legal no-op (rules-qa 17.4); in the polling step (PIB 20150105, LSJ
/// 19980107).
pub static CONFLICT_OF_INTERESTS: CardDef = CardDef {
    name: "Conflict of Interests",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::SameClanAsPlayer],
        ),
        ..polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::Abstain {
                lock: false,
                burn: 0,
            }]
        )
    }],
    ..CARD
};

/// "Requires a ready vampire. Only usable when a vampire attempts to commit
/// diablerie. This reacting vampire gets +2 intercept. If this vampire
/// successfully blocks and combat occurs, this reacting vampire gets +2
/// strength until the end of combat."
pub static THE_DEADLIEST_SIN: CardDef = CardDef {
    name: "Deadliest Sin, The",
    modes: &[intercept(
        &[
            Requirement::InterceptNeeded,
            Requirement::IsDiablerie,
            Requirement::ActorVampire,
        ],
        &[
            Effect::AddIntercept(2),
            Effect::IfBlocks(BlockRider::Strength(2)),
        ],
    )],
    ..CARD
};

const EYES_OF_THE_DEAD_ON: &[Requirement] = &[
    Requirement::InterceptNeeded,
    Requirement::IsDiablerie,
    Requirement::DirectedAtYou,
    Requirement::ActorVampire,
];

/// "Only usable when a reacting vampire you control attempts to block a
/// vampire who is attempting to diablerize one of your vampires. [nec] This
/// reacting vampire gets +1 intercept. [NEC] As above, but with +2
/// intercept." A diablerie is directed at its victim's controller.
pub static EYES_OF_THE_DEAD: CardDef = CardDef {
    name: "Eyes of the Dead",
    modes: &[
        intercept(EYES_OF_THE_DEAD_ON, &[Effect::AddIntercept(1)]),
        intercept(EYES_OF_THE_DEAD_ON, &[Effect::AddIntercept(2)]),
    ],
    ..CARD
};

/// "[obt] +1 intercept. [OBT] As above, with 1 optional maneuver or press
/// during the resulting combat if this vampire blocks."
pub static EYES_OF_THE_NIGHT: CardDef = CardDef {
    name: "Eyes of the Night",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::ManeuverOrPress),
            ],
        ),
    ],
    ..CARD
};

const IMMACULATE_VITAE_ON: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetVampire, Requirement::TargetIsActing],
);

/// "Only usable when a vampire controlled by another Methuselah successfully
/// hunts. [qui] Put this card on that vampire; that vampire cannot block
/// this reacting vampire. Burn this card if that vampire goes into torpor.
/// [QUI] As above, but the acting vampire does not gain blood from the
/// current hunting action." After the hunt gained blood (LSJ 20050720-2);
/// [QUI]'s blood back to the bank (RTR 20030519, as Masquerade Endangered).
pub static IMMACULATE_VITAE: CardDef = CardDef {
    name: "Immaculate Vitae",
    modes: &[
        ModeDef {
            target: IMMACULATE_VITAE_ON,
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ReactingMinion,
                &[Requirement::ActionHuntSucceeded],
                &[
                    Effect::PutOnTarget,
                    Effect::Layer(Modifier::HostCannotBlockBy),
                ],
            )
        },
        ModeDef {
            target: IMMACULATE_VITAE_ON,
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ReactingMinion,
                &[Requirement::ActionHuntSucceeded],
                &[
                    Effect::PutOnTarget,
                    Effect::TargetLosesHuntBlood,
                    Effect::Layer(Modifier::HostCannotBlockBy),
                ],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Only usable if a Ventrue antitribu is hunting. The action fails and the
/// acting vampire goes to torpor." Not during a block attempt nor after a
/// block (ANK 20260316, LSJ 20041022).
pub static MISTAKEN_IDENTITY: CardDef = CardDef {
    name: "Mistaken Identity",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetIsActing, Requirement::TargetVampire],
        ),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::IsHunt,
                Requirement::ActingClan("Ventrue antitribu"),
                Requirement::NoBlockAttempt,
            ],
            &[Effect::ActionFails, Effect::TargetToTorpor],
        )
    }],
    ..CARD
};

/// "Usable by a locked Tremere. Cause an action directed at a location you
/// control to fail and put this card on that location. You may burn this
/// card to cause an action directed at this location to fail." (2 blood;
/// Tremere.) Not while a block is attempted or made (ANK 20260316, LSJ
/// 20041022); failed, not blocked (LSJ 20070219); the card the location's
/// controller's (LSJ 20090617), its burn needing no Tremere.
pub static SALT_OF_THOTH: CardDef = CardDef {
    name: "Salt of Thoth",
    modes: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::ReactingMinion,
        &[
            Requirement::MayBeLocked,
            Requirement::NoBlockAttempt,
            Requirement::DirectedAtYourCard(&[CardFilter::Location]),
        ],
        &[Effect::PutOnActionTargetCard, Effect::ActionFails],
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
