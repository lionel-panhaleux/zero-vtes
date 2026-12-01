//! Card definitions: `power` shard.

use super::*;

/// A power's play: an imbued's +1 stealth action, the power on it if
/// successful, the imbued unlocked (rulebook "Appendix: Imbued Rules" 3);
/// `requires` names the power, no second copy.
const fn power(requires: &'static [Requirement], effects: &'static [Effect]) -> ModeDef {
    mode_of(
        &[Window::ActionDeclarePower],
        Actor::ActingCandidate,
        requires,
        effects,
    )
}

/// "[COMBAT] Lock this imbued before range is determined to end a combat
/// between a monster and a mortal. If the mortal is a minion other than
/// this imbued, you may move a conviction [1 CONVICTION] to this imbued from
/// your hand or ash heap." Usable incapacitated (LSJ 20081016); the power
/// locked with it (rulebook "Appendix: Imbued Rules" 3); in any
/// Methuselah's combat (rules-qa 87.28).
pub static ABJURE: CardDef = CardDef {
    name: "Abjure",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Abjure")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::HostOutOfCombat,
            &[
                Requirement::HostOutOfCombat,
                Requirement::CombatMonsterVsMortal,
                Requirement::CardUnlocked,
                Requirement::HostUnlocked,
            ],
            &[
                Effect::LockSelf,
                Effect::LockHost,
                Effect::EndCombat,
                Effect::GainConviction { library: false },
            ],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[
                Requirement::HostInCombat,
                Requirement::CombatMonsterVsMortal,
                Requirement::CardUnlocked,
                Requirement::HostUnlocked,
            ],
            &[Effect::LockSelf, Effect::LockHost, Effect::EndCombat],
        ),
    ],
    ..CARD
};

/// "[REACTION] [2 CONVICTION] Only usable when a monster controlled by
/// another Methuselah is taking an action directed at you or an imbued
/// controlled by any player. The action fails and the acting monster enters
/// combat with this imbued instead." Not a reaction card (LSJ 20070403); not
/// during a block attempt (ANK 20260316); the action goes on until the
/// combat ends (LSJ 20070217), failed, not blocked (LSJ 20070219).
pub static CHAMPION: CardDef = CardDef {
    name: "Champion",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Champion")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Host,
        &[
            Requirement::HostMayReact,
            Requirement::ActingMonster,
            Requirement::AnyOf(&[
                &[Requirement::DirectedAtYou],
                &[Requirement::ActionTargetsImbued],
            ]),
            Requirement::NoBlockAttempt,
            Requirement::CardUnlocked,
            Requirement::HostConvictionAtLeast(2),
        ],
        &[
            Effect::LockSelf,
            Effect::BurnConviction(2),
            Effect::FailsIntoCombatWithHost,
        ],
    )],
    ..CARD
};

/// "[REACTION] +1 intercept. Only usable when a monster is acting." Not a
/// reaction card (LSJ 20070403).
pub static DISCERN: CardDef = CardDef {
    name: "Discern",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Discern")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::HostMayReact,
            Requirement::ActingMonster,
            Requirement::InterceptNeeded,
            Requirement::CardUnlocked,
        ],
        &[Effect::LockSelf, Effect::AddIntercept(1)],
    )],
    ..CARD
};

/// "[ACTION MODIFIER] [1 CONVICTION] Only usable during a bleed action by a
/// ready imbued other than the acting mortal. Burn this card to give the
/// acting mortal you control +1 bleed (limited). [REACTION] [1 CONVICTION]
/// Burn this card to give another mortal you control +1 intercept. [COMBAT]
/// [1 CONVICTION] Only usable by a ready imbued other than a mortal
/// combatant you control. Burn this card to give that combatant +1
/// strength for the remainder of the action." The bleed before resolution
/// (ANK 20231124).
pub static DONATE: CardDef = CardDef {
    name: "Donate",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Donate")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                Requirement::IsBleed,
                Requirement::HostReady,
                Requirement::OtherActingControlled,
                Requirement::ActingAllyOf(&[Label::Mortal]),
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::BurnSelf,
                bleed(1, true),
            ],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostMayReact,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingAllyOf(&[Label::Mortal]),
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::BurnSelf,
                Effect::AttemptingIntercept(1),
            ],
        ),
        mode_of(
            &[Window::CombatUntimed],
            Actor::ForOwnCombatant,
            &[
                Requirement::HostOutOfCombat,
                Requirement::HostReady,
                Requirement::ActorAllyOf(&[Label::Mortal]),
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::BurnSelf,
                Effect::ActorLasting(Lasting::Strength(1), crate::state::Expiry::Action),
            ],
        ),
    ],
    ..CARD
};

/// "[COMBAT] [1 CONVICTION] Only usable before range is determined on the
/// first round of combat resulting from a block. Look at the opposing
/// minion's controller's hand. You may then choose to cancel combat. If you
/// do, and this imbued was blocking, the action continues as if unblocked."
/// The action's modifiers and reactions stand (RTR 19941109); no new block
/// from those who declined (ANK 20190116).
pub static FORESEE: CardDef = CardDef {
    name: "Foresee",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Foresee")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[
            Requirement::FirstRound,
            Requirement::CombatFromBlock,
            Requirement::CardUnlocked,
            Requirement::HostConvictionAtLeast(1),
        ],
        &[
            Effect::LockSelf,
            Effect::BurnConviction(1),
            Effect::PeekOpponentControllersHand,
            Effect::MayCancelCombat,
        ],
    )],
    ..CARD
};

/// "Not usable by an imbued with Illuminate. [ACTION MODIFIER] [1
/// CONVICTION] Only usable as the action is announced. Monsters get -1
/// intercept against this action. [REACTION] [1 CONVICTION] Only usable
/// during a monster's action directed at this imbued. The action fails."
/// The failed action reached resolution (RTR 20180719); not during a block
/// attempt (ANK 20260316).
pub static HIDE: CardDef = CardDef {
    name: "Hide",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Hide")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::ActorWithout(Holding::Named("Illuminate")),
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::ActionLayer(Modifier::MonsterInterceptMod(-1)),
            ],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                Requirement::HostMayReact,
                Requirement::ActingMonster,
                Requirement::ActionTargetsHost,
                Requirement::NoBlockAttempt,
                Requirement::ActorWithout(Holding::Named("Illuminate")),
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::ActionFails,
            ],
        ),
    ],
    ..CARD
};

/// "All imbued get +1 intercept when blocking monsters (not cumulative with
/// any other Illuminate in play, nor with The Unmasking). Any monster may
/// enter combat with this imbued as a Ⓓ action. Burn this card during your
/// next unlock phase or if this imbued leaves the ready region." The action
/// granted requires what the card lists (LSJ 20080604).
pub static ILLUMINATE: CardDef = CardDef {
    name: "Illuminate",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Illuminate")),
        ],
        &[
            Effect::DeclareAction(ActionKind::Power),
            Effect::Layer(Modifier::ImbuedInterceptVsMonsters),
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
            &[Requirement::ActorMonster],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::HostIncapacitated,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "[ACTION] [1 CONVICTION] +1 stealth action. Add a counter to an imbued in
/// your uncontrolled region or move the conviction [1 CONVICTION] you paid
/// for this action from your ash heap to any imbued in play." The
/// conviction named as announced, burned at resolution (RTR 20111202).
pub static INSPIRE: CardDef = CardDef {
    name: "Inspire",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Inspire")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[Requirement::TargetImbued]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[
                    Requirement::CardUnlocked,
                    Requirement::HostConvictionAtLeast(1),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::LockSelf,
                    Effect::PayConviction,
                    Effect::BloodToUncontrolledTarget(1),
                ],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetImbued]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[
                    Requirement::CardUnlocked,
                    Requirement::HostConvictionAtLeast(1),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::LockSelf,
                    Effect::PayConviction,
                    Effect::PaidConvictionToTarget,
                ],
            )
        },
    ],
    ..CARD
};

/// "[ACTION MODIFIER] [1 CONVICTION] Only usable as the action is announced.
/// Vampires with capacity less than 7 and monster allies who cost less than
/// 4 pool cannot block this action."
pub static PROJECT: CardDef = CardDef {
    name: "Project",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Project")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::CardUnlocked,
            Requirement::HostConvictionAtLeast(1),
        ],
        &[
            Effect::LockSelf,
            Effect::BurnConviction(1),
            Effect::SmallMonstersCannotBlock {
                capacity_below: 7,
                ally_pool_below: 4,
            },
        ],
    )],
    ..CARD
};

/// The "[ACTION] [1 CONVICTION] +1 stealth action. Add 1 blood to a vampire
/// or 1 life to any other ally, not to exceed starting life." of Rejuvenate
/// and Respire.
const MEND_ACTION: ModeDef = ModeDef {
    target: target(TargetKind::Minion, &[Requirement::OtherThanActor]),
    ..mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[
            Requirement::CardUnlocked,
            Requirement::HostConvictionAtLeast(1),
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LockSelf,
            Effect::PayConviction,
            Effect::BloodToTargetToStart(1),
        ],
    )
};

/// "During your unlock phase, if this imbued has fewer life than his or her
/// starting amount, he or she gains 1 life. [ACTION] [1 CONVICTION] +1
/// stealth action. Add 1 blood to a vampire or 1 life to any other ally, not
/// to exceed starting life."
pub static REJUVENATE: CardDef = CardDef {
    name: "Rejuvenate",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Rejuvenate")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[MEND_ACTION],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostBelowStartingLife],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "[ACTION] Ⓓ Inflict 1 damage on a vampire with capacity less than 6. If
/// this action is successful, you may move 1 conviction [1 CONVICTION] from
/// your hand or ash heap to this imbued. [ACTION] [1 CONVICTION] +1 stealth
/// action. Add 1 blood to a vampire or 1 life to any other ally, not to
/// exceed starting life."
pub static RESPIRE: CardDef = CardDef {
    name: "Respire",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Respire")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetCapacityAtMost(5),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[Requirement::CardUnlocked],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::LockSelf,
                    Effect::DamageTarget(1),
                    Effect::ActingGainsConviction,
                ],
            )
        },
        MEND_ACTION,
    ],
    ..CARD
};

/// "[COMBAT] [2 CONVICTION] Only usable before strikes are chosen. Burn this
/// card. The opposing monster takes an amount of damage equal to his or her
/// strength, then combat ends. Not usable on an infernal minion, a vampire
/// with capacity above 7, nor a vampire who has Memories of Mortality or
/// Humanitas." The damage environmental (RTR 19970630).
pub static SHAME: CardDef = CardDef {
    name: "Shame",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Shame")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[mode_of(
        &[Window::CombatBeforeStrikes],
        Actor::Host,
        &[
            Requirement::OpponentMonster,
            Requirement::OpponentNotInfernal,
            Requirement::OpponentCapacityAtMost(7),
            Requirement::OpponentWithout(Holding::Named("Memories of Mortality")),
            Requirement::OpponentWithout(Holding::Named("Humanitas")),
            Requirement::CardUnlocked,
            Requirement::HostConvictionAtLeast(2),
        ],
        &[
            Effect::LockSelf,
            Effect::BurnConviction(2),
            Effect::BurnSelf,
            Effect::DamageOpponentByStrength,
            Effect::EndCombat,
        ],
    )],
    ..CARD
};

/// "[COMBAT][REACTION] [1 CONVICTION] Put three surge counters on this
/// imbued. This imbued may burn any number of surge counters to prevent
/// that amount of non-aggravated damage. Burn all surge counters on this
/// imbued at the end of the action." Not aggravated damage, even treated as
/// normal (LSJ 20040812-2). The counters kept on this card.
pub static SURGE: CardDef = CardDef {
    name: "Surge",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Surge")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        mode_of(
            &[Window::CombatUntimed],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::AddCounter(3),
            ],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                Requirement::HostMayReact,
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::AddCounter(3),
            ],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::CountersAtLeast(1),
                Requirement::NonAggravatedDamagePending,
            ],
            &[Effect::RemoveCounter(1), Effect::PreventNonAggravated(1)],
        ),
    ],
    riders: &[Rider {
        hook: Hook::ActionEnds,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ClearCounters],
    }],
    ..CARD
};

/// "[ACTION MODIFIER] Only usable at the end of a successful action (after
/// resolving the action). Unlock this imbued. [REACTION] [1 CONVICTION]
/// Only usable by a locked imbued. Unlock this imbued." Only after-resolution
/// cards after it (ANK 20190425).
pub static VIGILANCE: CardDef = CardDef {
    name: "Vigilance",
    modes: &[power(
        &[
            Requirement::ActorImbued,
            Requirement::ActorWithout(Holding::Named("Vigilance")),
        ],
        &[Effect::DeclareAction(ActionKind::Power)],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::ActionSuccessful,
                Requirement::HostLocked,
                Requirement::CardUnlocked,
            ],
            &[Effect::LockSelf, Effect::UnlockHost],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                Requirement::HostMayReactLocked,
                Requirement::CardUnlocked,
                Requirement::HostConvictionAtLeast(1),
            ],
            &[
                Effect::LockSelf,
                Effect::BurnConviction(1),
                Effect::UnlockHost,
            ],
        ),
    ],
    ..CARD
};
