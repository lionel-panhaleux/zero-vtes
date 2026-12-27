//! Card definitions: `action_modifier_am` shard.

use super::*;

/// "Only usable during a bleed action. [dom] +2 bleed (limited). [DOM] +3
/// bleed (limited)."
pub static CONDITIONING: CardDef = CardDef {
    name: "Conditioning",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(2, true)],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(3, true)],
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [obl] Reaction cards cost +1
/// blood or life. [OBL] As above, and those cards are not replaced until the
/// end of the action."
pub static CONSIGN_TO_OBLIVION: CardDef = CardDef {
    name: "Consign to Oblivion",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::ActionLayer(Modifier::ReactionBloodCost(1))],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[
                Effect::ActionLayer(Modifier::ReactionBloodCost(1)),
                Effect::DeferReactionReplacement,
            ],
        ),
    ],
    ..CARD
};

/// "[PRO] [ACTION MODIFIER] Only usable as the action is announced. +1
/// stealth, even if stealth is not yet needed."
pub static FORM_OF_THE_COBRA: CardDef = CardDef {
    name: "Form of the Cobra",
    modes: &[
        // [pro] [COMBAT] Strike: steal 1 blood or life (becoming blood).
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: false,
            })],
        ),
        ModeDef {
            waives_needed: true,
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::StealthNeeded],
                &[Effect::AddStealth(1)],
            )
        },
    ],
    ..CARD
};

/// "Requires an Anarch. [ani] This Anarch gets +1 strength this action.
/// [dom] This Anarch cannot be blocked by allies this action. [pro] This
/// Anarch's hand strikes are aggravated this action." Played, it requires
/// the Discipline used (LSJ 20011204-3).
pub static INVIGORATE: CardDef = CardDef {
    name: "Invigorate",
    modes: &[
        modifier(&[ANARCH], &[Effect::StrengthThisAction(1)]),
        modifier(&[ANARCH], &[Effect::AlliesCannotBlock]),
        modifier(&[ANARCH], &[Effect::AggravatedHandsThisAction]),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [dom] +1 bleed (limited). [DOM] +1
/// stealth and +1 bleed (limited)."
pub static BONDING: CardDef = CardDef {
    name: "Bonding",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(1, true)],
        ),
        ModeDef {
            // "+1 stealth and +1 bleed": the stealth is the effect's, so
            // it is playable only while stealth is needed — a block attempt
            // whose intercept matches the current stealth (TOM 19951109).
            windows: &[Window::ActionDuring, Window::ActionStealthIntercept],
            actor: Actor::ActingMinion,
            requires: &[Requirement::IsBleed, Requirement::StealthNeeded],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[Effect::AddStealth(1), bleed(1, true)],
        },
    ],
    ..CARD
};

/// "[pro] +1 stealth. [PRO] +2 stealth." — a pure stealth modifier: only
/// when needed (rules-qa 3.2).
pub static EARTH_CONTROL: CardDef = CardDef {
    name: "Earth Control",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(2)],
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. [pre] This
/// vampire gets +2 votes. [PRE] This vampire gets +4 votes."
pub static BEWITCHING_ORATION: CardDef = CardDef {
    name: "Bewitching Oration",
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(2)],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(4)],
        ),
    ],
    ..CARD
};

/// "Requires a prince, justicar or Inner Circle member. Only usable during
/// the polling step of a political action before votes and ballots are
/// cast. Non-Camarilla vampires cannot cast votes or ballots during this
/// referendum."
pub static CLOSED_SESSION: CardDef = CardDef {
    name: "Closed Session",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[
            Requirement::ActorTitleIn(&[
                TitleClass::Prince,
                TitleClass::Justicar,
                TitleClass::InnerCircle
            ]),
            Requirement::PollingStep,
            Requirement::NoVotesCast
        ],
        &[Effect::BarNonCamarillaVotes]
    )],
    ..CARD
};

/// "Only usable after resolution of a political action whose referendum
/// passed. For each vote by which the referendum passed, distribute 1 blood
/// from the blood bank among the ready Lasombra you control and your pool.
/// A vampire cannot gain more than 1 blood this way. You cannot gain more
/// than 1 pool this way or more than 2 pool this way if this acting
/// Lasombra is titled." (Lasombra.) The distribution is chosen as it
/// resolves, pool first; what finds no room is lost. A referendum passing
/// with no polling step passes by 0 (LSJ 19980107, PIB 20150105).
pub static AMICI_NOCTIS: CardDef = CardDef {
    name: "Amici Noctis",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[Requirement::IsPolitical, Requirement::ReferendumPassed],
        &[Effect::DistributeMargin {
            clan: "Lasombra",
            pool: 1,
            titled_pool: 2,
        }],
    )],
    ..CARD
};

/// "Do not replace until your next discard phase. [tha] +1 stealth. [THA]
/// As above, and if this action is blocked, lock the blocking minion and
/// end the action before block resolution." The stealth only when needed
/// (rules-qa 3.2); the [THA] end is read where the block resolves: the
/// blocker locks, no combat, no diablerie opportunity on a blocked
/// leave-torpor (PIB 20121216), nothing more is played on the action (RTR
/// 20180719).
pub static MIRROR_WALK: CardDef = CardDef {
    name: "Mirror Walk",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(1), Effect::EndActionIfBlocked],
        ),
    ],
    ..CARD
};

/// "[obf] +1 stealth. Lost in Crowds and cards named Into Thin Air cannot
/// both be played during the same action. [OBF] As above, but for +2
/// stealth." By any minion.
pub static LOST_IN_CROWDS: CardDef = CardDef {
    name: "Lost in Crowds",
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::NotPlayedThisAction("Into Thin Air"),
            ],
            ..stealth(&[Effect::AddStealth(1)])
        },
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::NotPlayedThisAction("Into Thin Air"),
            ],
            ..stealth(&[Effect::AddStealth(2)])
        },
    ],
    ..CARD
};

/// "Only usable during a bleed action. [pre] +1 bleed, with an additional
/// +1 bleed if this vampire is Toreador (limited). [PRE] +2 bleed, with an
/// additional +1 bleed if this vampire is Toreador (limited)." (1 blood.)
pub static AIRE_OF_ELATION: CardDef = CardDef {
    name: "Aire of Elation",
    modes: &[
        modifier(
            &[Requirement::IsBleed],
            &[
                bleed(1, true),
                Effect::If {
                    on: On::Actor,
                    requires: &[Requirement::ActorClan("Toreador")],
                    then: &bleed(1, true),
                },
            ],
        ),
        modifier(
            &[Requirement::IsBleed],
            &[
                bleed(2, true),
                Effect::If {
                    on: On::Actor,
                    requires: &[Requirement::ActorClan("Toreador")],
                    then: &bleed(1, true),
                },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [dom] +1 bleed (limited). [DOM] +3
/// bleed if the target Methuselah has 9 or fewer pool (limited)." The
/// condition is read live on the bleed's current target: played against 10
/// or more pool it lingers and does not count against the limit (PIB
/// 20110817); lost to a change of target, it no longer counts and another
/// limited increase may be played (RTR 20191031, ANK 20211019-2).
pub static FORESHADOWING_DESTRUCTION: CardDef = CardDef {
    name: "Foreshadowing Destruction",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(
            &[Requirement::IsBleed],
            &[Effect::If {
                on: On::Acting,
                requires: &[Requirement::BleedTargetPoolAtMost(9)],
                then: &bleed(3, true),
            }],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. Only usable during a bleed action. +X bleed
/// (limited). X must be 1, 2 or 3." (X blood.)
pub static MONKEY_WRENCH: CardDef = CardDef {
    name: "Monkey Wrench",
    modes: &[ModeDef {
        terms: Some(Terms::XBloodIn { min: 1, max: 3 }),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[ANARCH, Requirement::IsBleed],
            &[Effect::BleedModX { limited: true }],
        )
    }],
    ..CARD
};

/// "[pro] [ACTION MODIFIER] Only usable if a minion attempts to block. The
/// blocking minion gets -1 intercept. If this action is blocked, this
/// vampire gets 1 optional maneuver and cannot use equipment during the
/// resulting combat. [PRO] [REACTION] +1 intercept. If this vampire
/// blocks, they get 1 optional maneuver and cannot use equipment during the
/// resulting combat."
pub static FORM_OF_THE_BAT: CardDef = CardDef {
    name: "Form of the Bat",
    modes: &[
        mode_of(
            &[Window::ActionBlockAttempt],
            Actor::ActingMinion,
            &[],
            &[
                Effect::AttemptingIntercept(-1),
                Effect::IfBlocks(BlockRider::Maneuver),
                Effect::IfBlocks(BlockRider::NoEquipment),
            ],
        ),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::IfBlocks(BlockRider::Maneuver),
                Effect::IfBlocks(BlockRider::NoEquipment),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if a minion attempts to block. [dom] The blocking minion
/// gets -1 intercept. [DOM] That attempt fails and the blocking minion
/// cannot attempt to block this action again." (Salubri, 1 blood.)
pub static FORCED_CONFESSIONAL: CardDef = CardDef {
    name: "Forced Confessional",
    modes: &[
        on_attempt!(&[], &[Effect::AttemptingIntercept(-1)]),
        on_attempt!(&[], &[Effect::AttemptFails]),
    ],
    ..CARD
};

/// "[obf] +1 stealth. [OBF] As above, and minions who attempt to block this
/// action and fail become locked before action resolution." The attempts
/// that fail from its play on — the one under way included (LSJ 20081202),
/// not an earlier failure (ANK 20190509) — lock at resolution (ANK
/// 20171017).
pub static FACELESS_NIGHT: CardDef = CardDef {
    name: "Faceless Night",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(1), Effect::LockFailedBlockers]),
    ],
    ..CARD
};

/// "[obf] +1 stealth. [OBF] Only usable by a ready vampire other than the
/// acting minion. The acting minion gets +1 stealth." The [OBF] vampire is
/// the acting minion's controller's (LSJ 19990425), locked or not (RTR
/// 19941109, LSJ 19980210); several may each play one (ANK 20200515).
pub static CLOAK_THE_GATHERING: CardDef = CardDef {
    name: "Cloak the Gathering",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::StealthNeeded],
            &[Effect::AddStealth(1)],
        ),
    ],
    ..CARD
};

/// "[for] Vampires cannot block this action. This vampire takes 2
/// unpreventable environmental aggravated damage after action resolution.
/// [FOR] As above, but this vampire takes 1 …" If blocked, after combat
/// (RTR 19980623); whenever the action reaches resolution, even ended before
/// combat or with no effect (ANK 20220331); not if canceled before (ANK
/// 20220401).
pub static DARING_THE_DAWN: CardDef = CardDef {
    name: "Daring the Dawn",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[],
            &[
                Effect::VampiresCannotBlock,
                Effect::DamageAfterResolution {
                    n: 2,
                    aggravated: true,
                },
            ],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[],
            &[
                Effect::VampiresCannotBlock,
                Effect::DamageAfterResolution {
                    n: 1,
                    aggravated: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable after action resolution. [for] Only usable if the action
/// was successful. Unlock this vampire. [FOR] Only usable if the action was
/// blocked. Unlock this vampire." (1 blood.) A fizzled action is successful
/// (ANK 20220218); after an ended action no card is played (RTR 20180719).
pub static FREAK_DRIVE: CardDef = CardDef {
    name: "Freak Drive",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionBlocked],
            &[Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "Only usable if this minion is blocked, before block resolution. Unlock
/// this minion. The action ends (unsuccessfully). This minion cannot
/// perform the same action again this turn." It has reached resolution
/// (NRA, LSJ 20070709); nothing more is played (LSJ 20010803-1); a blocked
/// leave-torpor gives no diablerie (LSJ 20050105-2).
pub static CHANGE_OF_TARGET: CardDef = CardDef {
    name: "Change of Target",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ActingMinion,
        &[],
        &[Effect::EndBlockedAction],
    )],
    ..CARD
};

/// "[pre][pro] +1 stealth. [PRE][PRO] As above, and once this action, you
/// can burn 1 of your corruption counters from a blocking minion to have
/// their block attempt fail, and they cannot attempt to block this action
/// again."
pub static ENCHANTING_GAZE: CardDef = CardDef {
    name: "Enchanting Gaze",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(1), Effect::FailBlockForCorruption]),
    ],
    ..CARD
};

/// "[obf] [COMBAT] Cancel a combat card requiring Auspex [aus] as it is
/// played, and its cost is not paid. [OBF] [ACTION MODIFIER] Cancel a
/// reaction card requiring Auspex as it is played, and its cost is not
/// paid." A card requiring Auspex as played: not one played with another
/// Discipline (PIB 20130704).
pub static HIDE_THE_MIND: CardDef = CardDef {
    name: "Hide the Mind",
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedCardType(CardType::Combat),
                Requirement::PlayedRequiresDiscipline("aus"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            &[
                Requirement::PlayedCardType(CardType::Reaction),
                Requirement::PlayedRequiresDiscipline("aus"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

/// "Not usable during a bleed action. [obf] +2 stealth. [OBF] +3 stealth."
/// (1 blood.)
pub static FORGOTTEN_LABYRINTH: CardDef = CardDef {
    name: "Forgotten Labyrinth",
    modes: &[
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::NotBleed],
            ..stealth(&[Effect::AddStealth(2)])
        },
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::NotBleed],
            ..stealth(&[Effect::AddStealth(3)])
        },
    ],
    ..CARD
};

/// "Not usable during a bleed action. [obf] +1 stealth. [OBF] Only usable
/// after resolution of a blocked action. This vampire burns 1 blood to
/// continue the action as if unblocked." (Ravnos.) The blood is an effect
/// (ANK 20210226); not once its vampire went to torpor in the action (ANK
/// 20220218, LSJ 20090325-2: Warsaw Station).
pub static GO_GETTER: CardDef = CardDef {
    name: "Go-getter",
    modes: &[
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::NotBleed],
            ..stealth(&[Effect::AddStealth(1)])
        },
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::NotBleed,
                Requirement::ActionBlocked,
                Requirement::ActorReady,
                Requirement::ActorStayedReady,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::ContinueAfterResolution],
        ),
    ],
    ..CARD
};

/// "[obf] +1 stealth. [OBF] Only usable if a minion attempts to block. That
/// attempt fails and the blocking minion cannot attempt to block this
/// action again." (1 blood.)
pub static ELDER_IMPERSONATION: CardDef = CardDef {
    name: "Elder Impersonation",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        on_attempt!(&[], &[Effect::AttemptFails]),
    ],
    ..CARD
};

/// "[ani][pro] +1 stealth. If this vampire is blocked, they can prevent 1
/// damage during the resulting combat. [ANI][PRO] Only usable as a
/// non-bleed action is announced. Vampires cannot block this action." (2
/// blood.) The prevention only in a block's combat, again for a second
/// block (LSJ 20010813, 20010819-2, 20010814-2).
pub static BEAST_MELD: CardDef = CardDef {
    name: "Beast Meld",
    modes: &[
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::PreventInCombat(1)),
        ]),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::NotBleed],
            &[Effect::VampiresCannotBlock],
        ),
    ],
    ..CARD
};

/// "[for] If this action is blocked, all damage inflicted on vampires
/// during the resulting combat is aggravated. If a vampire is currently
/// attempting to block, they can cancel their block attempt. [FOR] As
/// above, but without the option to cancel their block attempt." Only in
/// the combat, not after it (LSJ 20020314, PIB 20130319); environmental and
/// retainer damage too (PIB 20150603-1).
pub static DAWN_OPERATION: CardDef = CardDef {
    name: "Dawn Operation",
    modes: &[
        modifier(&[], &[Effect::DawnOperation { cancel: true }]),
        modifier(&[], &[Effect::DawnOperation { cancel: false }]),
    ],
    ..CARD
};

/// "[dom] [ACTION MODIFIER] Only usable during a bleed action. +1 bleed
/// (limited). [DOM] [REACTION] Only usable if a younger vampire is bleeding
/// you, after blocks are declined. Lock this reacting vampire. Change the
/// target of the bleed to another Methuselah other than the acting
/// vampire's controller (that Methuselah can attempt to block)." The
/// reaction is Redirection [dom]'s: blocks failed on stealth were declined
/// (ANK 20211003), before any "would be successful" card (LSJ 19980105),
/// only to a Methuselah the bleed could target (PIB 20130711).
pub static MURMUR_OF_THE_FALSE_WILL: CardDef = CardDef {
    name: "Murmur of the False Will",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(1, true)],
        ),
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
    ],
    ..CARD
};

/// "A vampire can play only one Forced March each turn. [cel][for] Only usable
/// after resolution of a successful action. Unlock this vampire. [CEL][FOR] +1
/// stealth. After action resolution, if the action was successful, this
/// vampire can burn 1 blood to unlock." Both modes count toward the limit.
/// After resolution, still during the action (LSJ 19981028; ANK 20190425);
/// successful though the action had no effect (LSJ 20070411) or fizzled (ANK
/// 20220218). The blood burned is an effect, not a cost: no reduction applies
/// (ANK 20210226).
pub static FORCED_MARCH: CardDef = CardDef {
    name: "Forced March",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::UnlockActor],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::ActingMinion,
                &[Requirement::StealthNeeded],
                &[Effect::AddStealth(1), Effect::UnlockForBloodIfSuccessful(1)],
            )
        },
    ],
    ..CARD
};

/// "[cel][pro] +1 stealth. [CEL][PRO] Only usable after resolution of a
/// successful action. Unlock this vampire. A vampire can play only one
/// Instantaneous Transformation at superior each turn." The limit is the
/// superior mode's alone. After resolution, after any combat, still during
/// the action (PIB 20150915; LSJ 19981028; ANK 20190425); an unblocked
/// action without effect (LSJ 20070411) or fizzled (ANK 20220218) is
/// successful.
pub static INSTANTANEOUS_TRANSFORMATION: CardDef = CardDef {
    name: "Instantaneous Transformation",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(1)],
        ),
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::UnlockActor],
            )
        },
    ],
    ..CARD
};

/// "Unique. Requires a vampire with capacity 10 or more. Only usable after
/// resolution of a successful bleed against your prey. Put this card on
/// this vampire. This vampire gets +1 bleed. During any Methuselah's minion
/// phase, this vampire can lock this card to take an action." After
/// resolution, after any combat, still during the action (PIB 20150915; LSJ
/// 19981028; ANK 20190425); a bleed redirected away from the prey is not
/// against them. The action: offered only as another Methuselah declares
/// the end of their minion phase; taken, the impulse returns to them and
/// their phase goes on (rules-qa 49.6) — in its own Methuselah's phase the
/// vampire acts as usual, and the Cog is offered only while the
/// vampire has an action to take; a redirected bleed is not against
/// the prey (spec §3.7.1). A normal action: ready, unlocked, locking. An
/// action card canceled as it is played leaves the Cog locked and the
/// action to take again, or to let go (LSJ 20081213-1; ANK 20210124); an
/// action canceled later was taken.
pub static ENKIL_COG: CardDef = CardDef {
    name: "Enkil Cog",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            Requirement::ActorCapacityAtLeast(10),
            Requirement::BleedSuccessful,
            Requirement::BleedAgainstPrey,
        ],
        &[
            Effect::PutOnActor,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::OthersMinionPhaseEnd],
        Actor::Host,
        &[
            Requirement::CardUnlocked,
            Requirement::HostReady,
            Requirement::HostUnlocked,
        ],
        &[Effect::LockSelf, Effect::TakeAnyAction],
    )],
    ..CARD
};

/// "Only usable during the polling step of a political action. [pre] This
/// vampire gets +X+1 votes. [PRE] This vampire gets +2X+1 votes." (X
/// blood.) X may be 0, not less (LSJ 20030502).
pub static AWE: CardDef = CardDef {
    name: "Awe",
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingMinion,
                &[Requirement::PollingStep],
                &[Effect::AddVotesXLinear { mul: 1, plus: 1 }],
            )
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingMinion,
                &[Requirement::PollingStep],
                &[Effect::AddVotesXLinear { mul: 2, plus: 1 }],
            )
        },
    ],
    ..CARD
};

/// "Only one Loup can be played each turn. Put this card in play. Toreador
/// get +1 stealth. Burn this card at the end of the turn or after a
/// Toreador performs a successful action." (Toreador.) Played by an acting
/// Toreador, even if stealth is not yet needed (LSJ 20011214-2); every
/// Toreador's stealth, any Methuselah's; burned after any Toreador's
/// successful action.
pub static LOUP: CardDef = CardDef {
    name: "Loup",
    modes: &[ModeDef {
        waives_needed: true,
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::NotPlayedThisTurn],
            &[
                Effect::PutInPlay,
                Effect::Layer(Modifier::ClanStat {
                    clan: "Toreador",
                    stat: Stat::Stealth,
                    n: 1,
                    own: false,
                    titled: Titled::Any,
                    during: &[],
                }),
            ],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::EndOfTurn,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
        Rider {
            hook: Hook::ClanActionSuccessful("Toreador"),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. [pre]
/// Methuselahs can burn pool to get votes during the resolution of this
/// card (resolve this card before moving on). A Methuselah gets +2 votes
/// for each pool they burn. [PRE] As above, but you get +3 votes for each
/// pool you burn." A round of its own as it resolves, from its player
/// clockwise: one pool at a time for votes on a side, burned at once, until
/// all pass in a row (RTR 19960530); nothing left for the
/// rest of the action; after the terms are set (RTR 20040501).
pub static BUSINESS_PRESSURE: CardDef = CardDef {
    name: "Business Pressure",
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::PoolForVotesRound { per: 2, own: 2 }],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::PoolForVotesRound { per: 2, own: 3 }],
        ),
    ],
    ..CARD
};

/// "[pot] or [pre] Only usable if a minion attempts to block. The blocking
/// minion gets -1 intercept. [POT] or [PRE] Only usable as the action is
/// announced. Choose a vampire. The chosen vampire cannot block this
/// action." (Path of Power and the Inner Voice.) Played, it requires the
/// Discipline used (LSJ 20011204-3); as announced, before the other
/// modifiers (ANK 20190425), its action card replaced first (ANK 20181208).
/// "Or": either Discipline (rules-qa 25.2).
pub static DOMINANT_PERSONALITY: CardDef = CardDef {
    name: "Dominant Personality",
    modes: &[
        on_attempt!(&[], &[Effect::AttemptingIntercept(-1)]),
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetCannotBlock],
            )
        },
    ],
    ..CARD
};

/// "[pot][pre] Only usable during the polling step of a political action.
/// This vampire gets +2 votes. [POT][PRE] Only usable during a bleed
/// action. +2 bleed (limited)." Not in a referendum passing automatically
/// (PIB 20150105): it has no polling step.
pub static IRON_GLARE: CardDef = CardDef {
    name: "Iron Glare",
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(2)],
        ),
        modifier(&[Requirement::IsBleed], &[bleed(2, true)]),
    ],
    ..CARD
};

/// "Only usable after resolution of a political action whose referendum
/// passed. [dom] or [pot] Add 2 blood to a Sabbat vampire in your
/// uncontrolled region. [DOM] or [POT] Add 1 blood to each Sabbat vampire in
/// your uncontrolled region." (Path of Power and the Inner Voice.) Played,
/// it requires the Discipline used (LSJ 20011204-3). The sect printed.
pub static MAGNETIC_AUTHORITY: CardDef = CardDef {
    name: "Magnetic Authority",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[Requirement::ActorSectIn(&[Sect::Sabbat])],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::IsPolitical, Requirement::ReferendumPassed],
                &[Effect::BloodToUncontrolledTarget(2)],
            )
        },
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::IsPolitical, Requirement::ReferendumPassed],
            &[Effect::BloodToEachUncontrolledOfSect(Sect::Sabbat, 1)],
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. [pot][pre]
/// This vampire gets +3 votes. [POT][PRE] Vampires who do not follow the
/// Path of Power and the Inner Voice get -1 vote." (1 blood; Path of Power
/// and the Inner Voice.) An action modifier for the acting vampire, a
/// reaction for another; the -1 reaches votes already cast, a vampire's
/// votes stopping at 0 (ANK 20251125).
pub static ABSOLUTE_TYRANNY: CardDef = CardDef {
    name: "Absolute Tyranny",
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingOrReactingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(3)],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ActingOrReactingMinion,
            &[Requirement::PollingStep],
            &[Effect::NotPathVotesMinus("Power and the Inner Voice", 1)],
        ),
    ],
    ..CARD
};

/// "[for] or [pre] +1 bleed (limited). [FOR] or [PRE] As above, and if the
/// bleed is successful (for 1 or more), you can put this card on this
/// vampire after action resolution. This vampire can burn this card during
/// a bleed action they perform to have a block attempt fail; the blocking
/// minion cannot attempt to block this action again. A vampire can have
/// only one Fever Pitch." (1 blood; Path of Cathari.) Put on it at its
/// player's choice, never worse than the ash heap (rules-qa 53.5).
pub static FEVER_PITCH: CardDef = CardDef {
    name: "Fever Pitch",
    modes: &[
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        modifier(
            &[Requirement::IsBleed],
            &[LIMITED_BLEED, Effect::PutOnActorIfBleedSuccessful],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionBlockAttempt],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::IsBleed],
        &[Effect::BurnSelf, Effect::AttemptFails],
    )],
    ..CARD
};

/// "Only usable by a ready unlocked vampire other than the acting minion
/// if a minion attempts to block. [for] or [pre] That attempt fails and the
/// blocking minion cannot attempt to block this action again. Lock this
/// vampire and the blocking minion, and queue a combat between them. [FOR]
/// or [PRE] As above, but queue no combat." (Path of Cathari.) One queued
/// combat at a time, none if the action ends first (LSJ 20021121, LSJ
/// 20090826); part of the action (ANK 20170918-2): it begins after block
/// resolution, or after a successful action's effects, the
/// block's combat's after-combat effects lost (ANK 20250613).
pub static HEDONISM: CardDef = CardDef {
    name: "Hedonism",
    modes: &[
        mode_of(
            &[Window::ActionBlockAttempt],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::NoQueuedCombat,
            ],
            &[
                Effect::LockAttempting,
                Effect::QueueCombatWithAttempting {
                    after_resolution: false,
                },
                Effect::LockActor,
                Effect::AttemptFails,
            ],
        ),
        mode_of(
            &[Window::ActionBlockAttempt],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::ActorUnlocked],
            &[
                Effect::LockAttempting,
                Effect::LockActor,
                Effect::AttemptFails,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable by a ready unlocked vampire other than the acting wraith
/// or zombie ally. [dom] or [obl] The acting ally gets +1 bleed (limited).
/// [DOM] or [OBL] As above, and after action resolution, this vampire can
/// burn 1 blood to unlock the acting ally." (Path of Death and the Soul.)
/// The unlock after a resolution, the bleed successful, failed or blocked
/// (rules-qa 132.1).
pub static GIFTS_FROM_HEREAFTER: CardDef = CardDef {
    name: "Gifts From Hereafter",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::IsBleed,
                Requirement::ActingAllyOf(WRAITH_OR_ZOMBIE_LABELS),
            ],
            &[LIMITED_BLEED],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::IsBleed,
                Requirement::ActingAllyOf(WRAITH_OR_ZOMBIE_LABELS),
            ],
            &[LIMITED_BLEED, Effect::UnlockActingForActorBlood(1)],
        ),
    ],
    ..CARD
};

/// "[obf] Only usable by a ready, unlocked vampire other than the acting
/// minion who is capable of performing the action. Not usable if any
/// action modifiers or other effects have been used that could not have
/// been used if this vampire were the acting vampire. Unlock the acting
/// minion and lock this vampire instead. The action continues with this
/// vampire as the acting minion. [OBF] As above, with +1 stealth." The
/// acting minion's controller's (LSJ 19990425); not an action an equipment
/// grants (LSJ 20020926), nor one needing a locked minion (LSJ 20020927);
/// also once blocked, before the block resolves (LSJ 20010803); not in
/// resolution, a referendum or combat (LSJ 19980825); a mandatory action
/// the masker could take (LSJ 20001113); the modifiers carry over, the
/// inherent ones do not (RTR 19951110, ANK 20210309); several on one
/// action, by different vampires (ANK 20200515).
pub static MASK_OF_A_THOUSAND_FACES: CardDef = CardDef {
    name: "Mask of a Thousand Faces",
    modes: &[
        mode_of(
            &[Window::ActionBlocked, Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorUnlocked,
                Requirement::ActorVampire,
                Requirement::MaskCapable,
            ],
            &[Effect::TakeOverAction],
        ),
        mode_of(
            &[
                Window::ActionBlocked,
                Window::ActionDuring,
                Window::ActionStealthIntercept,
            ],
            Actor::OtherOwnMinion,
            // [OBF] only while stealth is needed (spec §3.5.2, the
            // "only when needed" stealth of 3.2).
            &[
                Requirement::ActorUnlocked,
                Requirement::ActorVampire,
                Requirement::MaskCapable,
                Requirement::StealthNeeded,
            ],
            &[Effect::TakeOverAction, Effect::AddStealth(1)],
        ),
    ],
    ..CARD
};

/// "[vic] Only usable during a bleed action. +1 bleed (limited). [VIC] +1
/// stealth."
pub static CHANGELING: CardDef = CardDef {
    name: "Changeling",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(1, true)],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Only usable if an ally or younger vampire attempts to block. [aus] That
/// attempt fails and the blocking minion's controller cannot attempt to
/// block this action again. The blocking minion can burn 1 blood or life
/// to cancel this card as it is played. [AUS] As above, but canceling this
/// card requires 1 additional blood or life." Younger than the acting
/// vampire; the cancel payable while the blocker has it (an ally paying
/// its last life burns); canceled, the card was still played.
pub static CROCODILES_TONGUE: CardDef = CardDef {
    name: "Crocodile's Tongue",
    modes: &[
        on_attempt!(
            &[Requirement::AttemptingAllyOrYounger],
            &[
                Effect::CancelableForBlockerBlood(1),
                Effect::AttemptFailsBarSeat
            ]
        ),
        on_attempt!(
            &[Requirement::AttemptingAllyOrYounger],
            &[
                Effect::CancelableForBlockerBlood(2),
                Effect::AttemptFailsBarSeat
            ]
        ),
    ],
    ..CARD
};

const I_AM_LEGION_CANCEL: &[Requirement] = &[
    Requirement::PlayedCardType(CardType::Reaction),
    Requirement::PlayedRequiresDiscipline("aus"),
];

/// "[dai] +1 stealth. [dai][obf] Cancel a reaction card requiring Auspex
/// [aus] as it is played (cost must be paid). [DAI][OBF] As [dai][obf]
/// above, and/or gain 1 pool after action resolution if this action is
/// successful." The pool without a cancel too (LSJ 20100902-2); the
/// canceled card still played, its cost paid (ANK 20260216).
pub static I_AM_LEGION: CardDef = CardDef {
    name: "I am Legion",
    // [DAI][OBF]: the cancel and the pool, or either.
    lines: &[0, 1, 2, 2],
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            I_AM_LEGION_CANCEL,
            &[Effect::CancelPlayed { refund: false }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            I_AM_LEGION_CANCEL,
            &[
                Effect::CancelPlayed { refund: false },
                Effect::PoolIfSuccessful(1),
            ],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[],
            &[Effect::PoolIfSuccessful(1)],
        ),
    ],
    ..CARD
};

/// Memory Rift [dem]: "Choose a titled vampire or a younger vampire."
const RIFT_DEM: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::AnyOf(&[
            &[Requirement::TargetTitleIn(&[TitleClass::Any])],
            &[Requirement::Younger],
        ]),
    ],
);

const RIFT_PRE: Effect = Effect::IfBlocks(BlockRider::CombatEndsFirstRound);

/// A Memory Rift mode: as the action is announced, for an acting Anarch.
const fn rift(target: Option<TargetSpec>, stealth: bool, effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        windows: &[Window::ActionAsAnnounced],
        actor: Actor::ActingMinion,
        requires: if stealth {
            &[ANARCH, Requirement::StealthNeeded]
        } else {
            &[ANARCH]
        },
        target,
        terms: None,
        waives_needed: stealth,
        limit: None,
        effects,
    }
}

/// "Requires an Anarch. Only usable as the action is announced. More than
/// one Discipline can be used to play this card. [dem] Choose a titled
/// vampire or a younger vampire. The chosen vampire cannot block this
/// action. [obf] +1 stealth, even if stealth is not yet needed. [pre] If
/// this action is blocked, this Anarch can strike: combat ends during the
/// first round of the resulting combat." Modes: [dem], [obf], [pre], then
/// each larger set (rules-qa 25.2); before the other modifiers, the action
/// card replaced first (ANK 20190425, ANK 20181208). The [dem] vampire is
/// chosen as it is played (titled read then, LSJ 20011022), any
/// Methuselah's.
pub static MEMORY_RIFT: CardDef = CardDef {
    name: "Memory Rift",
    modes: &[
        rift(RIFT_DEM, false, &[Effect::TargetCannotBlock]),
        rift(None, true, &[Effect::AddStealth(1)]),
        rift(None, false, &[RIFT_PRE]),
        rift(
            RIFT_DEM,
            true,
            &[Effect::TargetCannotBlock, Effect::AddStealth(1)],
        ),
        rift(RIFT_DEM, false, &[Effect::TargetCannotBlock, RIFT_PRE]),
        rift(None, true, &[Effect::AddStealth(1), RIFT_PRE]),
        rift(
            RIFT_DEM,
            true,
            &[Effect::TargetCannotBlock, Effect::AddStealth(1), RIFT_PRE],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. Only usable after resolution of a successful action
/// requiring an Anarch or making this vampire Anarch. [pro] Unlock this
/// Anarch. [qui] Unlock another ready Anarch. [tha] Put this card in play.
/// During your minion phase, you can burn 1 pool to unlock a ready Anarch
/// you control." After all combats, still during the action (PIB
/// 20150915); after an unblocked action with no effect too (LSJ 20070411).
/// [qui]: any Methuselah's Anarch (rules-qa 49.5). [tha]: the card itself
/// enters play; its unlock once in its controller's minion phase (rules-qa
/// 6.6), for a locked Anarch.
pub static CRIMETHINC: CardDef = CardDef {
    name: "CrimethInc.",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                ANARCH,
                Requirement::ActionSuccessful,
                Requirement::ActionRequiresAnarch,
            ],
            &[Effect::UnlockActor],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                    Requirement::TargetAnarch,
                    Requirement::OtherThanActor,
                ],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[
                    ANARCH,
                    Requirement::ActionSuccessful,
                    Requirement::ActionRequiresAnarch,
                ],
                &[Effect::UnlockTarget],
            )
        },
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                ANARCH,
                Requirement::ActionSuccessful,
                Requirement::ActionRequiresAnarch,
            ],
            &[Effect::PutInPlay],
        ),
    ],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetAnarch,
                Requirement::TargetLocked,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::OwnMinionPhase, Requirement::PoolAtLeast(1)],
            &[Effect::PayPool(1), Effect::UnlockTarget],
        )
    }],
    ..CARD
};

/// "Only usable when a vampire who does not have Fortitude attempts to
/// block this acting minion. [for] The block attempt is canceled, the
/// blocking vampire burns 2 blood, and the current action is ended
/// (without combat). [FOR] As above, and send the blocking vampire to
/// torpor." (3 blood.) The action canceled before resolution: nothing more
/// played (RTR 20180719), no diablerie of a torpid acting vampire (LSJ
/// 19970325), the same action again allowed unless blocked and continued
/// before (ANK 20211015), still taken (ANK 20210124).
pub static KISS_OF_RA: CardDef = CardDef {
    name: "Kiss of Ra, The",
    modes: &[
        on_attempt!(
            &[Requirement::AttemptingVampireWithout("for")],
            &[Effect::AttemptingBurnsBlood(2), Effect::CancelAction]
        ),
        on_attempt!(
            &[Requirement::AttemptingVampireWithout("for")],
            &[
                Effect::AttemptingBurnsBlood(2),
                Effect::AttemptingToTorpor,
                Effect::CancelAction,
            ]
        ),
    ],
    ..CARD
};

/// "[ani][aus] If this action is blocked, this vampire gets 1 optional
/// maneuver during the first round of the resulting combat and the
/// blocking minion cannot strike: combat ends. [ANI][AUS] As above, with
/// +1 stealth." The combat ends bar for the rest of the action, any round
/// of any combat (LSJ 20100308); the stealth only when needed (rules-qa
/// 3.2).
pub static MIND_OF_THE_WILDS: CardDef = CardDef {
    name: "Mind of the Wilds",
    modes: &[
        modifier(
            &[],
            &[
                Effect::IfBlocks(BlockRider::ManeuverFirstRound),
                Effect::IfBlocks(BlockRider::OpponentNoCombatEndsThisAction),
            ],
        ),
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::ManeuverFirstRound),
            Effect::IfBlocks(BlockRider::OpponentNoCombatEndsThisAction),
        ]),
    ],
    ..CARD
};

/// "[nec] [ACTION MODIFIER] Only usable during an action to recruit or
/// employ a wraith. +2 stealth. [NEC] [COMBAT] Strike: 1 aggravated
/// damage." (1 blood.) The strike at close range (not said to be ranged).
pub static BREATH_OF_THANATOS: CardDef = CardDef {
    name: "Breath of Thanatos",
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::RecruitingSubtype(&[Label::Wraith]),
            ],
            ..stealth(&[Effect::AddStealth(2)])
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: false,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [dem] +1 bleed (limited). [DEM] +1
/// stealth and +1 bleed (limited)." ([DEM]: during a bleed only, ANK
/// 20171023, RTR 19941109; only while stealth is needed, TOM 19951109,
/// advanced rules §1.6.5, §3.2.1.)
pub static CONFUSION: CardDef = CardDef {
    name: "Confusion",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        mode_of(
            &[Window::ActionStealthIntercept, Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed, Requirement::StealthNeeded],
            &[Effect::AddStealth(1), bleed(1, true)],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [dem] +1 bleed (limited). [DEM] +2
/// bleed (limited)."
pub static EYES_OF_CHAOS: CardDef = CardDef {
    name: "Eyes of Chaos",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsBleed], &[bleed(2, true)]),
    ],
    ..CARD
};

/// "[dem] +1 stealth. [DEM] As above, with 1 optional maneuver or press
/// during the resulting combat if this vampire is blocked."
pub static MIND_TRICKS: CardDef = CardDef {
    name: "Mind Tricks",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::ManeuverOrPress),
        ]),
    ],
    ..CARD
};

/// "Only usable if a minion attempts to block. [nec] The blocking minion
/// gets -1 intercept. [NEC] Burn 1 blood to have that attempt fail; the
/// blocking minion cannot attempt to block this action again." As Stygian
/// Shroud: the blood an effect, not reduced (ANK 20210226), unplayable
/// without it.
pub static CALL_OF_THE_HUNGRY_DEAD: CardDef = CardDef {
    name: "Call of the Hungry Dead",
    modes: &[
        on_attempt!(&[], &[Effect::AttemptingIntercept(-1)]),
        on_attempt!(
            &[Requirement::ActorBloodAtLeast(1)],
            &[Effect::BurnActorBlood(1), Effect::AttemptFails]
        ),
    ],
    ..CARD
};

/// "[dem] [COMBAT] Press. [DEM] [ACTION MODIFIER] +1 stealth."
pub static DENY: CardDef = CardDef {
    name: "Deny",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Requires a ready unlocked Blood Brother of the same circle as another
/// one who has just been blocked, before block resolution. [san] Lock the
/// blocking minion and end the action. [SAN] As above, and unlock the
/// acting Blood Brother." (1 blood.) Another ready unlocked minion of the
/// acting Methuselah plays it as the block succeeds; the action ends
/// unsuccessfully at once, nothing more played (RTR 20180719, ANK
/// 20200207).
pub static CLAIMING_THE_BODY: CardDef = CardDef {
    name: "Claiming the Body",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::OtherOwnMinion,
            &[Requirement::ActorUnlocked, Requirement::SameCircleAsActing],
            &[Effect::LockBlocker, Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::OtherOwnMinion,
            &[Requirement::ActorUnlocked, Requirement::SameCircleAsActing],
            &[Effect::LockBlocker, Effect::EndBlockedAction],
        ),
    ],
    ..CARD
};

/// "[obt] +1 stealth. [OBT] Only usable by a ready vampire other than the
/// acting minion if a minion attempts to block. Lock this modifying vampire
/// to have that attempt fail; the blocking minion cannot attempt to block
/// this action again." (1 blood.) Played by the acting minion's controller
/// (LSJ 19990425), one copy for each of their vampires (ANK 20200515); the
/// lock is how the attempt fails: an unlocked vampire's (Hedonism's shape).
pub static BLANKET_OF_NIGHT: CardDef = CardDef {
    name: "Blanket of Night",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionBlockAttempt],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::ActorUnlocked],
            &[Effect::LockActor, Effect::AttemptFails],
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. [ACTION
/// MODIFIER] Each Laibon Ravnos gets +2 votes. [REACTION] Each Ravnos gets +1
/// vote." (Ravnos.) Every Methuselah's (no "you control"), read live for the
/// rest of the referendum; not during one passing automatically (PIB 20150105,
/// LSJ 19980107: no polling step).
pub static THE_ELDEST_ARE_KHOLO: CardDef = CardDef {
    name: "Eldest Are Kholo, The",
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::GrantVotesAll(VoteGrant {
                voters: Voters::ClanSect("Ravnos", Sect::Laibon),
                n: 2,
            })],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            &[Requirement::PollingStep],
            &[Effect::GrantVotesAll(VoteGrant {
                voters: Voters::Clan("Ravnos"),
                n: 1,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable on a successful referendum. The next referendum a vampire
/// you control calls this turn passes automatically." (1 blood.) After the
/// resolution of a political action whose referendum passed, an
/// automatically passing one included (PIB 20150105, LSJ 19980107); the
/// next one has no polling step, so no "during a referendum" effect (LSJ
/// 19980107).
pub static CRYPTIC_RIDER: CardDef = CardDef {
    name: "Cryptic Rider",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[Requirement::IsPolitical, Requirement::ReferendumPassed],
        &[Effect::NextReferendumPasses],
    )],
    ..CARD
};

/// "Requires an Anarch. [ani] Only usable during a bleed action. +1 bleed
/// (limited). [chi] Only usable during the polling step of a political
/// action. This Anarch gets +3 votes. [pot] If this Anarch is blocked, they
/// get +1 strength during the resulting combat." [chi]: no polling step in
/// a referendum passing automatically, so not then (PIB 20150105, LSJ
/// 19980107); played, it requires the Discipline used (LSJ 20011204-3, PIB
/// 20130704).
pub static ADHOCRACY: CardDef = CardDef {
    name: "Adhocracy",
    modes: &[
        modifier(&[ANARCH, Requirement::IsBleed], &[LIMITED_BLEED]),
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            &[ANARCH, Requirement::PollingStep],
            &[Effect::AddVotes(3)],
        ),
        modifier(&[ANARCH], &[Effect::IfBlocks(BlockRider::Strength(1))]),
    ],
    ..CARD
};

/// "Only usable after a successful directed action. [obf] Put this card on
/// the acting vampire. During an action directed at the same Methuselah
/// (or same set of Methuselahs), this vampire may burn this card to get +1
/// stealth. [OBF] As above, but for +2 stealth." Shadow Cast [OBL]'s shape:
/// after resolution, after any combat, still during the action (PIB
/// 20150915, LSJ 19981028, ANK 20190425); the vampire's controller is not
/// part of the set remembered (LSJ 20100527).
pub static MARKED_PATH: CardDef = CardDef {
    name: "Marked Path",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful, Requirement::ActionDirected],
            &[Effect::PutOnActorRemembering],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful, Requirement::ActionDirected],
            &[Effect::PutOnActorRemembering],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::BasicVersion,
                Requirement::ActorActing,
                Requirement::StealthNeeded,
                Requirement::DirectedAtRemembered,
            ],
            &[Effect::BurnSelf, Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::SuperiorVersion,
                Requirement::ActorActing,
                Requirement::StealthNeeded,
                Requirement::DirectedAtRemembered,
            ],
            &[Effect::BurnSelf, Effect::AddStealth(2)],
        ),
    ],
    ..CARD
};

/// "Only usable when this vampire is blocked. [pro] Unlock the blocking
/// minion. This action is not blocked, and it is now unblockable." (4
/// blood.) Crypt's Sons' continuation, no one able to attempt again; not
/// by a vampire in torpor (ANK 20211207).
pub static HORRIFIC_COUNTENANCE: CardDef = CardDef {
    name: "Horrific Countenance",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ActingMinion,
        &[Requirement::ActorReady, Requirement::NotContinued],
        &[
            Effect::UnlockBlocker,
            Effect::Unblockable,
            Effect::ContinueUnblocked,
        ],
    )],
    ..CARD
};

/// "Requires a vampire with capacity 7 or more. [pre] Only usable as the
/// action is announced. Choose a vampire with capacity 6 or less or an
/// ally. That minion cannot block this action. [PRE] Cancel a reaction card
/// played by a vampire with capacity 6 or less or an ally as it is played
/// (no cost is paid). No more action modifiers can be played on this
/// action." [pre]: before the modifiers not played as announced (ANK
/// 20190425), the action card replaced first (ANK 20181208). [PRE]: the
/// cancel rules (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ 20030224).
pub static APPROXIMATION_OF_LOYALTY: CardDef = CardDef {
    name: "Approximation of Loyalty",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetAllyOrCapacityAtMost(6)],
            ),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::ActorCapacityAtLeast(7)],
                &[Effect::TargetCannotBlock],
            )
        },
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            &[
                Requirement::ActorCapacityAtLeast(7),
                Requirement::PlayedCardType(CardType::Reaction),
                Requirement::PlayedByAllyOrCapacityAtMost(6),
            ],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::NoMoreModifiers,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [qui] Choose a younger
/// vampire. The chosen vampire cannot block this action. [QUI] As above,
/// and the chosen vampire cannot play reaction cards during this action."
/// (1 blood.) [QUI]: a wake as it is played comes first (ANK 20231028).
pub static DEED_THE_HEARTS_DESIRE: CardDef = CardDef {
    name: "Deed the Heart's Desire",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetCannotBlock],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::Younger],
            ),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetCannotBlock, Effect::TargetNoReactions],
            )
        },
    ],
    ..CARD
};

/// "Minions without Necromancy [nec] or Obtenebration [obt] get -1
/// intercept." (Harbinger of Skulls.) Any time during the action before
/// resolution, no attempt needed (LSJ 20020612).
pub static ACHERON_VORTEX: CardDef = CardDef {
    name: "Acheron Vortex",
    modes: &[mode_of(
        &[Window::ActionDuring],
        Actor::ActingMinion,
        &[],
        &[Effect::ActionLayer(Modifier::InterceptModWithout {
            without: &["nec", "obt"],
            n: -1,
        })],
    )],
    ..CARD
};

/// "[obf] +1 stealth. [tem] If this action is blocked, all damage inflicted
/// on vampires during the resulting combat is aggravated. [TEM] Only usable
/// after resolution of a successful action. Unlock this vampire. A vampire
/// can play only one Domain of Evernight at superior each turn." Dawn
/// Operation's, in the combat only (LSJ 20020314); [TEM] still during the
/// action (LSJ 19981028, ANK 20190425), Instantaneous Transformation's.
pub static DOMAIN_OF_EVERNIGHT: CardDef = CardDef {
    name: "Domain of Evernight",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        modifier(&[], &[Effect::DawnOperation { cancel: false }]),
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::UnlockActor],
            )
        },
    ],
    ..CARD
};

/// "Only usable during an equip action. [obf] +2 stealth. [thn] Unlock this
/// vampire after action resolution if this action is successful. [THN] As
/// [thn] above, but with +1 stealth." An equip action as
/// `ActionCtx::is_equip_action` reads it, a take from another minion
/// included (LSJ 20060222); [THN] only while stealth is needed
/// (TOM 19951109).
pub static HAGS_WRINKLES: CardDef = CardDef {
    name: "Hag's Wrinkles",
    modes: &[
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::IsEquipAction],
            ..stealth(&[Effect::AddStealth(2)])
        },
        modifier(
            &[Requirement::IsEquipAction],
            &[Effect::UnlockActorIfSuccessful],
        ),
        ModeDef {
            // Its stealth the effect's: only while stealth is needed
            // (TOM 19951109, Bonding's).
            windows: &[Window::ActionDuring, Window::ActionStealthIntercept],
            requires: &[Requirement::IsEquipAction, Requirement::StealthNeeded],
            ..modifier(
                &[],
                &[Effect::UnlockActorIfSuccessful, Effect::AddStealth(1)],
            )
        },
    ],
    ..CARD
};

/// Into Thin Air's once-this-action burn: 1 blood of the vampire it is on,
/// -1 intercept to an ally or younger vampire attempting to block.
const INTO_THIN_AIR_BURN: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::AttemptingAllyOrYounger,
            Requirement::HostBloodAtLeast(1),
        ],
        &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(-1)],
    )
};

/// "Do not replace until your unlock phase. [obf] +1 stealth. Once this
/// action, this vampire may burn 1 blood to give an ally or younger vampire
/// -1 intercept. Into Thin Air and Lost in Crowds cannot both be played on
/// the same action. [OBF] As above, but for +2 stealth." Replaced before
/// unlocking (ANK 20200129); on the vampire for the action, its burn usable
/// once then, burned as the action ends; the attempting minion's -1
/// intercept for the rest of the action.
pub static INTO_THIN_AIR: CardDef = CardDef {
    name: "Into Thin Air",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::NotPlayedThisAction("Lost in Crowds"),
            ],
            ..stealth(&[
                Effect::AddStealth(1),
                Effect::PutOnActorNowStacking,
                Effect::BurnAtActionEnd,
            ])
        },
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::NotPlayedThisAction("Lost in Crowds"),
            ],
            ..stealth(&[
                Effect::AddStealth(2),
                Effect::PutOnActorNowStacking,
                Effect::BurnAtActionEnd,
            ])
        },
    ],
    abilities: &[INTO_THIN_AIR_BURN],
    ..CARD
};

/// "Only usable during a bleed action. [dom] +1 bleed (limited). [DOM] +1
/// bleed that does not count against the limit." A limited bleed modifier
/// before or after [DOM] (LSJ 20100218, RTR 20180511-2).
pub static COMMAND_OF_THE_BEAST: CardDef = CardDef {
    name: "Command of the Beast",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsBleed], &[bleed(1, false)]),
    ],
    ..CARD
};

/// "Only usable after resolution of a successful action. A minion can play
/// only one As the Crow each turn. [FLIGHT] Unlock this minion." After all
/// combats, still in the action (PIB 20150915, LSJ 19981028, ANK
/// 20190425); Flight printed on the vampire (generated) or gained.
pub static AS_THE_CROW: CardDef = CardDef {
    name: "As the Crow",
    modes: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[Effect::UnlockActor],
        )
    }],
    ..CARD
};

/// "Only usable during a bleed action. +X bleed (limited), where X is the
/// number of ready unlocked Daughters of Cacophony you control. Lock all
/// ready Daughters of Cacophony you control." (Daughter of Cacophony; 1
/// blood.) X counted as it is played, then they lock; X 0 a legal no-op.
pub static ENSEMBLE: CardDef = CardDef {
    name: "Ensemble",
    modes: &[ModeDef {
        terms: Some(Terms::OwnReadyUnlockedOfClan("Daughter of Cacophony")),
        ..modifier(
            &[Requirement::IsBleed],
            &[
                Effect::BleedModX { limited: true },
                Effect::LockOwnReadyOfClan("Daughter of Cacophony"),
            ],
        )
    }],
    ..CARD
};

/// "Only usable during a bleed action. Burn the Edge to get +1 bleed that
/// does not count against the limit. You cannot gain the Edge this action.
/// If you would get the Edge, it is burned instead." Before or after a
/// limited bleed modifier (LSJ 20100218, RTR 20180511-2).
pub static LEVERAGE: CardDef = CardDef {
    name: "Leverage",
    modes: &[modifier(
        &[Requirement::IsBleed, Requirement::HasEdge],
        &[Effect::BurnEdge, bleed(1, false), Effect::NoEdgeThisAction],
    )],
    ..CARD
};

const HIDDEN_LURKER_REQUIRES: &[Requirement] = &[
    Requirement::ActorVampire,
    Requirement::ActorUnlocked,
    Requirement::CombatFromBlock,
    Requirement::BlockerReadyAfterItsCombat,
    Requirement::NoCombatQueued,
];

/// "Only usable by a ready unlocked vampire other than the acting minion.
/// Only usable after a combat between the acting minion you control and a
/// blocking minion. [obf] Lock this vampire. This vampire enters combat
/// with the blocking minion. The first round of this new combat, the
/// blocking minion cannot strike. [OBF] As above, with an optional press."
/// Fast Reaction's mirror: by the acting minion's controller only (LSJ
/// 19990425); not with a combat queued (RTR 20020501), nor against a
/// blocker on its way to torpor (LSJ 20100604-1); the block's combat's
/// end effects lost but an unlock (LSJ 19980109); unable to strike, no
/// strike's maneuver (LSJ 20001126), extra strikes gained (LSJ
/// 19970814-2).
pub static HIDDEN_LURKER: CardDef = CardDef {
    name: "Hidden Lurker",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::OtherOwnMinion,
            HIDDEN_LURKER_REQUIRES,
            &[
                Effect::LockActor,
                Effect::QueueCombatAfterBlock {
                    with_blocker: true,
                    press: false,
                },
            ],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::OtherOwnMinion,
            HIDDEN_LURKER_REQUIRES,
            &[
                Effect::LockActor,
                Effect::QueueCombatAfterBlock {
                    with_blocker: true,
                    press: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[aus] [REACTION] This vampire burns 1 blood to get +1 intercept. [myt]
/// [REACTION] +1 intercept. [MYT] [ACTION MODIFIER] +1 stealth." The [aus]
/// blood is no cost (ANK 20210226): not reduced, and the card is not
/// played without it.
pub static AURA_ABSORPTION: CardDef = CardDef {
    name: "Aura Absorption",
    modes: &[
        intercept(
            &[
                Requirement::InterceptNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddIntercept(1)],
        ),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "[myt] [REFLEX] Cancel a grapple card as it is played, and its cost is
/// not paid. [obt] [COMBAT] Maneuver. [myt] [COMBAT] Maneuver. [MYT] [ACTION
/// MODIFIER] +1 stealth." A grapple card prints "Grapple." (Immortal
/// Grapple, Mighty Grapple, Grasp of the Python, Shoulder Drop). The cancel
/// rules (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ 20030224); one
/// Discipline as played (LSJ 20011204-3, PIB 20130704).
pub static FAE_CONTORTION: CardDef = CardDef {
    name: "Fae Contortion",
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedByOpposingMinion,
                Requirement::PlayedCard(CardFilter::HasLabel(Label::Grapple)),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Only usable during a bleed action by a ready unlocked vampire other
/// than the acting minion. [dom] The acting minion gets +1 bleed (limited).
/// [DOM] As above, but usable by a ready locked vampire." (1 blood.) The
/// acting minion's controller's vampire (LSJ 19990425), Veil the Legions'
/// shape.
pub static EMPOWERING_THE_PUPPET_KING: CardDef = CardDef {
    name: "Empowering the Puppet King",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::IsBleed,
            ],
            &[bleed(1, true)],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::IsBleed],
            &[bleed(1, true)],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [aus][nec] +1 bleed (limited).
/// [AUS][NEC] +1 bleed for every 10 cards in the ash heap of the target
/// Methuselah (limited)."
pub static INEVITABILITY_OF_THE_VOID: CardDef = CardDef {
    name: "Inevitability of the Void",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsBleed], &[Effect::BleedPerTargetAshTens]),
    ],
    ..CARD
};

/// "Requires an anarch. Only usable when this anarch diablerizes a vampire
/// with capacity 7 or more. Put this card in play with 3 clot counters. When
/// an anarch you control inflicts hand or melee weapon damage, you may move a
/// clot counter from this card to the opposing minion. A minion with a clot
/// counter goes to torpor or is burned during his or her unlock phase. If an
/// older vampire rescues the vampire, burn the clot counter." Several on one
/// vampire, all burned by a rescue (PIB 20150122); torpor stays or burns, an
/// ally burns (LSJ 20080612-3). Its "inflicts" is "successfully inflicts":
/// no counter moves on damage prevented or ignored through an immunity
/// (LSJ 20080820; rules-qa 116.138).
pub static BLADE_CLOT: CardDef = CardDef {
    name: "Blade Clot",
    modes: &[mode_of(
        &[Window::ActionAfterDiablerie],
        Actor::ActingOrReactingMinion,
        &[ANARCH, Requirement::DiablerizedCapacityAtLeast(7)],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(3),
            Effect::Layer(Modifier::MovesClotsOnHit),
        ],
    )],
    ..CARD
};

/// "Requires a Laibon with three or more Aye. Play after resolving an
/// action (successfully or not). Lock three Aye on this Laibon to unlock
/// him or her." After all combats, still during the action (PIB 20150915);
/// from torpor too (LSJ 20030103).
pub static DUSK_WORK: CardDef = CardDef {
    name: "Dusk Work",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorHoldsAtLeast(Holding::Named("Aye"), 3),
            Requirement::ActorHoldsUnlocked(Holding::Named("Aye"), 3),
        ],
        &[
            Effect::LockActorHeld(Holding::Named("Aye"), 3),
            Effect::UnlockActor,
        ],
    )],
    ..CARD
};

/// "Usable by a ready Guruhi you control, acting or not. Only usable if you
/// have gained a victory point during this action. You gain 4 pool. If
/// this Guruhi is acting, he or she unlocks and gains enough blood from the
/// bank to reach full capacity. Only one Edge of the World can be played
/// each action." (Guruhi.) Any action window once a VP was gained during it.
pub static EDGE_OF_THE_WORLD: CardDef = CardDef {
    name: "Edge of the World",
    modes: &[ModeDef {
        limit: Some(Limit::OnePerAction),
        ..mode_of(
            &[
                Window::ActionDuring,
                Window::ActionBlocked,
                Window::ActionAfterResolution,
                Window::Referendum,
            ],
            Actor::AnyReadyVampire,
            &[Requirement::GainedVpThisAction],
            &[Effect::GainPool(4), Effect::IfActingUnlockAndFill],
        )
    }],
    ..CARD
};

/// "Only usable by a non-acting Guruhi when an acting Laibon you control is
/// blocked (before combat). Inflict 2 unpreventable damage on both the
/// acting Laibon and the blocking minion and end the action (without
/// combat)." (Guruhi.) Unsuccessfully at once, nothing more played (RTR
/// 20180719); by a locked Guruhi (PIB 20150720), not one in torpor.
pub static MAKE_AN_EXAMPLE: CardDef = CardDef {
    name: "Make an Example",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::AnyReadyVampire,
        &[
            Requirement::ActorNotActing,
            Requirement::OwnActing,
            Requirement::ActingSectIn(&[Sect::Laibon]),
        ],
        &[
            Effect::DamageActingAndBlocker(2),
            Effect::EndBlockedActionLocked,
        ],
    )],
    ..CARD
};

/// "[cel] +1 stealth. [CEL] As above, and if this action is blocked, this
/// acting vampire gets an optional maneuver during the first round of the
/// resulting combat."
pub static ALACRITY: CardDef = CardDef {
    name: "Alacrity",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::ManeuverFirstRound),
        ]),
    ],
    ..CARD
};

/// "Only usable during a referendum before votes and ballots are cast. Gain
/// 1 pool. Any other Methuselah who casts one or more votes or ballots in
/// favor of and does not cast votes or ballots against the referendum gains
/// 1 pool when the results of the referendum are tallied." Never under an
/// automatic pass (PIB 20150105, LSJ 19980107: its polling window is
/// empty).
pub static BRIBES: CardDef = CardDef {
    name: "Bribes",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
        &[Effect::GainPool(1), Effect::TallyBonusForOthers(1)]
    )],
    ..CARD
};

/// "Only usable during a referendum, before any votes and ballots are
/// cast. If this referendum passes, put this card on the acting vampire and
/// put a counter on this card. This vampire gets an additional vote for each
/// counter on this card in referendums he or she calls. Add a counter to
/// this card when a referendum called by this vampire passes. If a
/// referendum called by this vampire fails, burn this card and send this
/// vampire to torpor. A vampire can have only one Aura of Invincibility."
/// It goes to the ash heap as played, and from it on a pass; gone from it,
/// nothing (ANK 20220805); a failed first referendum costs nothing (LSJ
/// 20040730); no cycling on a vampire that has one (LSJ 20040730-2); never
/// under an automatic pass (PIB 20150105).
pub static AURA_OF_INVINCIBILITY: CardDef = CardDef {
    name: "Aura of Invincibility",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[
            Requirement::AnyPollingStep,
            Requirement::NoVotesCast,
            Requirement::ActorWithout(Holding::Named("Aura of Invincibility")),
        ],
        &[
            Effect::PutOnCallingIfPasses(1),
            Effect::Layer(Modifier::HostVotesPerCounterWhenCalling),
        ]
    )],
    riders: &[
        Rider {
            hook: Hook::OwnReferendumPassed,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::AddCounter(1)],
        },
        Rider {
            hook: Hook::OwnReferendumFailed,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf, Effect::GoToTorpor],
        },
    ],
    ..CARD
};

/// "Requires a ready anarch. Only usable when an older non-Anarch vampire
/// successfully blocks. Compare the costs of the top cards in your crypt
/// and the blocker's crypt and shuffle both. If yours is younger, this
/// anarch takes 1 unpreventable damage (and combat occurs as normal).
/// Otherwise, cancel the combat and place this card on the acting anarch.
/// This anarch gets +2 bleed when bleeding the blocking vampire's
/// controller." Before block resolution; environmental damage (RTR
/// 19970630); not with an empty crypt (RTR 20000501, LSJ 20070411-2); the
/// combat canceled, the action stays blocked (LSJ 20090322).
pub static BEAR_BAITING: CardDef = CardDef {
    name: "Bear-Baiting",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ActingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Anarch]),
            Requirement::BlockerOlderNonAnarchCrypts,
        ],
        &[
            Effect::CompareCryptTopsWithBlocker { damage: 1 },
            Effect::Layer(Modifier::HostBleedAgainstRemembered(2)),
        ],
    )],
    ..CARD
};

/// "Requires an Anarch. Only usable as the action is announced. If this
/// action is blocked, apply the following effect before block resolution:
/// [dem] Lock a younger non-blocking vampire controlled by the blocking
/// minion's controller. [tha] Move 2 blood from a non-blocking vampire
/// controlled by the blocking minion's controller to this vampire. [vic]
/// Damage from this vampire's hand strikes is aggravated during the
/// resulting combat." Played before the other modifiers (ANK 20190425);
/// the [dem] and [tha] effects among the "if blocked" ones, the acting
/// Methuselah's choice.
pub static LOOSE_CANNON: CardDef = CardDef {
    name: "Loose Cannon",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[Effect::IfBlocks(BlockRider::LockYoungerOfBlockersSeat)],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[Effect::IfBlocks(BlockRider::BloodFromBlockersSeat(2))],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[Effect::IfBlocks(BlockRider::AggravatedHands)],
        ),
    ],
    ..CARD
};

/// "Requires a ready baron. Only usable during a referendum before votes
/// and ballots are cast. Choose a ready unlocked anarch you control. Lock
/// the chosen anarch. That anarch gains 3 votes. Any Camarilla vampire older
/// than that anarch can lock to cancel that anarch's votes and ballots."
/// Counts as requiring an anarch (LSJ 20080603); never under an automatic
/// pass (PIB 20150105); the cancel any Methuselah's, once, its effect in
/// play for the referendum.
pub static EMISSARY: CardDef = CardDef {
    name: "Emissary",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetUnlocked,
                Requirement::TargetSect(Sect::Anarch),
            ],
        ),
        ..polling_mode!(
            Actor::ActingMinion,
            &[
                Requirement::AnyPollingStep,
                Requirement::NoVotesCast,
                Requirement::ActorTitleIn(&[TitleClass::Baron]),
            ],
            &[
                Effect::LockTarget,
                Effect::TargetGainsVotes(3),
                Effect::GrantForReferendum,
            ]
        )
    }],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::AnyPollingStep,
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Camarilla]),
                Requirement::ActorUnlocked,
                Requirement::ActorOlderThanChosen,
            ],
            &[Effect::LockActor, Effect::CancelChosenVotes],
        )
    }],
    ..CARD
};

/// "Only usable during a referendum. Each vampire with a capacity above 4
/// can burn blood to gain votes. A vampire gains 1 vote for each blood he
/// or she burns. A vampire with a capacity above 7 gains an additional vote
/// for each blood he or she burns." Decided as it resolves, one blood at a
/// time around the table, no ability left after (LSJ 20030602); never
/// under an automatic pass (PIB 20150105).
pub static MOB_RULE: CardDef = CardDef {
    name: "Mob Rule",
    modes: &[polling_mode!(
        Actor::ActingOrReactingMinion,
        &[Requirement::AnyPollingStep],
        &[Effect::BloodForVotesRound {
            min: 4,
            more: 7,
            votes: 1,
            extra: 1,
        }]
    )],
    ..CARD
};

/// "Only usable when the action to recruit a mortal ally is announced. If
/// this action is successful, put this card on that ally and add 1
/// additional life to the ally from the blood bank. This ally is considered
/// a ghoul and not a mortal. Once each combat, this ally can play a strike
/// card that requires basic Potence [pot] as a vampire." Recruited as a
/// mortal, its starting life the mortal's (LSJ 20030520-2); gone from the
/// ash heap by then, no effect (ANK 20220805); the grant one basic
/// Discipline, the ally Independent as it plays (LSJ 20011217, 20020503).
pub static GHOULED: CardDef = CardDef {
    name: "Ghouled",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::RecruitingSubtype(&[Label::Mortal])],
        &[
            Effect::PutOnRecruitedIfSuccessful {
                life: 1,
                lock: false,
            },
            Effect::Layer(Modifier::BearerSubtypeInstead {
                is: Label::Ghoul,
                not: Label::Mortal,
            }),
            Effect::Layer(Modifier::PlaysAsVampire(AsVampire {
                disciplines: &["pot"],
                capacity: 1,
                non_action: false,
                non_ally: false,
                sect: Sect::Independent,
                strike_only: true,
                once_per_combat: true,
                combat_only: false,
                once_per_turn: false,
                one_of_combo: false,
            })),
        ],
    )],
    ..CARD
};

/// "Requires a ready primogen. Only one Backroom Deal can be played each
/// action. [ACTION MODIFIER] +1 stealth. [ACTION MODIFIER] Only usable by a
/// ready primogen other than the acting Camarilla vampire. The acting
/// Camarilla vampire gets +1 stealth." Cloak the Gathering's second shape,
/// locked or not.
pub static BACKROOM_DEAL: CardDef = CardDef {
    name: "Backroom Deal",
    modes: &[
        ModeDef {
            limit: Some(Limit::OnePerAction),
            requires: &[PRIMOGEN, Requirement::StealthNeeded],
            ..stealth(&[Effect::AddStealth(1)])
        },
        ModeDef {
            limit: Some(Limit::OnePerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::OtherOwnMinion,
                &[
                    PRIMOGEN,
                    Requirement::ActorVampire,
                    Requirement::ActingVampire,
                    Requirement::ActingSectIn(&[Sect::Camarilla]),
                    Requirement::StealthNeeded,
                ],
                &[Effect::AddStealth(1)],
            )
        },
    ],
    ..CARD
};

/// "[obf] Only usable during a bleed action. +1 bleed (limited). [OBF] Only
/// usable during the polling step of a political action. Force another
/// vampire to abstain. After action resolution, if the referendum was
/// successful, you can draw 1 card." The draw made (Michael Luther's "may
/// draw").
pub static DEADLY_SECRETS: CardDef = CardDef {
    name: "Deadly Secrets",
    modes: &[
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::OtherThanActor],
            ),
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingMinion,
                &[Requirement::IsPolitical, Requirement::PollingStep],
                &[
                    Effect::Abstain {
                        lock: false,
                        burn: 0,
                    },
                    Effect::DrawIfReferendumPasses,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable on an undirected action as the action is announced.
/// Equipment and conviction [1 CONVICTION] cards cannot grant intercept
/// this action (any intercept they grant is lost). Reaction cards (and
/// powers) that grant intercept for this action cost an additional blood
/// or life." (Harbinger of Skulls.) Before the other modifiers, the action
/// card replaced first (ANK 20190425, ANK 20181208).
pub static DIN_OF_THE_DAMNED: CardDef = CardDef {
    name: "Din of the Damned",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::ActionUndirected],
        &[Effect::NoGearIntercept, Effect::InterceptReactionToll(1)],
    )],
    ..CARD
};

/// "[obf] [ACTION MODIFIER] +1 stealth. [obe] [ACTION MODIFIER][REACTION] Only
/// usable if this vampire is about to enter combat with an ally. Lock that
/// ally and end the action. (Do not lock this vampire if they are blocking.)
/// [OBE] [ACTION MODIFIER] +1 stealth." The action ends unsuccessfully at
/// once, nothing more played (RTR 20180719, ANK 20200207); Obedience's moments
/// (ANK 20200702; LSJ 19991025). [obe] splits: the acting vampire's, the
/// blocker's (locked by its block), the rushed one's.
pub static GIFT_OF_SLEEP: CardDef = CardDef {
    name: "Gift of Sleep",
    lines: &[0, 1, 1, 1, 2],
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[
                Window::ActionBlocked,
                Window::ActionBlocksDeclined,
                Window::ActionQueuedCombat,
            ],
            Actor::ActingMinion,
            &[Requirement::FightsAlly],
            &[Effect::LockFoe, Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[Requirement::MayBeLocked, Requirement::BlockingActingAlly],
            &[Effect::LockFoe, Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocksDeclined, Window::ActionQueuedCombat],
            Actor::ReactingMinion,
            &[Requirement::FoughtByActingAlly],
            &[Effect::LockFoe, Effect::EndBlockedActionLocked],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// Hay Ride's choice: a Blood Brother of the player's of this one's circle,
/// itself included (LSJ 20020609: no circle, a circle of one).
const HAY_RIDE_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::Controlled,
        Requirement::TargetSameCircle { sanguinus: true },
    ],
);

/// "Only usable after action resolution (successful or not). [san] Choose a
/// Blood Brother of the same circle as this Blood Brother. As your next
/// action, the chosen Blood Brother can play the action card used for this
/// action from your ash heap as if from your hand. [SAN] As above, but this
/// card costs 1 fewer blood." (1 blood.) After a block's combat (RTR
/// 19980623); the card played as from hand, no replacement (LSJ 20081126).
pub static HAY_RIDE: CardDef = CardDef {
    name: "Hay Ride",
    modes: &[
        ModeDef {
            target: HAY_RIDE_TARGET,
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionCardToAsh],
                &[Effect::NextActionFromAsh],
            )
        },
        ModeDef {
            target: HAY_RIDE_TARGET,
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionCardToAsh],
                &[Effect::NextActionFromAsh, Effect::CostsLessBlood(1)],
            )
        },
    ],
    ..CARD
};

/// "Requires an infernal vampire. Only usable during the polling step of a
/// political action. Force a younger vampire to abstain (this can cancel
/// their votes and ballots)." Younger than the infernal playing it; none in
/// a referendum passing automatically (PIB 20150105).
pub static KNOTTED_CORD: CardDef = CardDef {
    name: "Knotted Cord",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::YoungerThanPlayer],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::ActingOrReactingMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorInfernal,
                Requirement::PollingStep,
            ],
            &[Effect::Abstain {
                lock: false,
                burn: 0,
            }],
        )
    }],
    ..CARD
};

/// Masca's strike, from the card on its vampire for the action.
const MASCA_STRIKE: ModeDef = ModeDef {
    limit: Some(Limit::PerRound),
    ..mode_of(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[Requirement::ActorActing],
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: true,
        }],
    )
};

/// "[obf] +1 stealth. [str] This acting vampire gets an optional additional
/// strike (limited) each round of combat until the end of this action.
/// [str] is not a Discipline. [STR] As [str] above, but with +2 stealth."
/// (1 blood.) The card on its vampire for the action, burned as it ends
/// (Into Thin Air's); [STR] only while stealth is needed (TOM 19951109).
pub static MASCA: CardDef = CardDef {
    name: "Masca",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        modifier(
            &[],
            &[Effect::PutOnActorNowStacking, Effect::BurnAtActionEnd],
        ),
        ModeDef {
            windows: &[Window::ActionDuring, Window::ActionStealthIntercept],
            requires: &[Requirement::StealthNeeded],
            ..modifier(
                &[],
                &[
                    Effect::AddStealth(2),
                    Effect::PutOnActorNowStacking,
                    Effect::BurnAtActionEnd,
                ],
            )
        },
    ],
    abilities: &[MASCA_STRIKE],
    ..CARD
};

/// "[ani] Only usable if an ally or younger vampire attempts to block.
/// Allies and younger vampires get -1 intercept. [spi] +1 stealth. [SPI]
/// Burn 1 blood to get +2 stealth." (1 blood.) The blood an effect beside
/// the cost, needed (ANK 20210226); [ani]'s -1 for the rest of the action.
pub static MOLES_TUNNELING: CardDef = CardDef {
    name: "Mole's Tunneling",
    modes: &[
        on_attempt!(
            &[Requirement::AttemptingAllyOrYounger],
            &[Effect::YoungerIntercept(-1)]
        ),
        stealth(&[Effect::AddStealth(1)]),
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            ..stealth(&[Effect::BurnActorBlood(1), Effect::AddStealth(2)])
        },
    ],
    ..CARD
};

/// "Requires a vampire with capacity 7 or more. Only usable after
/// resolution of an action blocked by an ally or a vampire with capacity 5
/// or less. Not usable if, during this action, more than 1 round of combat
/// has occurred or this vampire has lost 3 or more blood or ended combat
/// before the press step. The action continues as if unblocked." After
/// every combat, from torpor too (LSJ 20030130, ANK 20181219); the blocker
/// read, a slave taking its combat (ANK 20200114); never after a rush (RTR
/// 19970630).
pub static MOMENTARY_DELAY: CardDef = CardDef {
    name: "Momentary Delay",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            Requirement::ActorCapacityAtLeast(7),
            Requirement::ActionBlocked,
            Requirement::BlockerAllyOrCapacityAtMost(5),
            Requirement::ActionCombatRoundsAtMost(1),
            Requirement::ActorBloodLostThisActionBelow(3),
            Requirement::ActorEndedNoCombatEarly,
        ],
        &[Effect::ContinueAfterResolution],
    )],
    ..CARD
};

/// Mouthpiece [DOM]'s grant: basic Dominate, the acting minion's own
/// capacity and sect for a vampire, an ally's 1 and Independent (LSJ
/// 20020503).
const MOUTHPIECE_GRANT: AsVampire = AsVampire {
    disciplines: &["dom"],
    capacity: 1,
    non_action: false,
    non_ally: false,
    sect: Sect::Independent,
    strike_only: false,
    once_per_combat: false,
    combat_only: false,
    once_per_turn: false,
    one_of_combo: false,
};

/// "[dom] Only usable during a bleed action. +1 bleed (limited). [DOM] Only
/// usable by a ready vampire other than the acting minion. The acting
/// minion can play cards requiring basic Dominate [dom] as a vampire until
/// the end of this action." [DOM] by the acting Methuselah's vampire,
/// locked or not (LSJ 19990425, LSJ 19980210), several by several minions
/// (ANK 20200515); basic only, one requirement of a card, the Discipline
/// not had (ANK 20180111, LSJ 20011217, LSJ 20020218, LSJ 19980303).
pub static MOUTHPIECE: CardDef = CardDef {
    name: "Mouthpiece",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(1, true)],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire],
            &[Effect::ActionLayer(Modifier::ActingPlaysAsVampire(
                MOUTHPIECE_GRANT,
            ))],
        ),
    ],
    ..CARD
};

/// "[pre] [COMBAT] Strike: combat ends. [PRE] [ACTION MODIFIER] Only usable
/// as the action is announced. Vampires must burn 1 blood to attempt to
/// block this action. Non-zombie allies cannot block this action." (1
/// blood.) Before regular modifiers and reactions (ANK 20190425), the
/// action card replaced first (ANK 20181208).
pub static FORCE_OF_PERSONALITY: CardDef = CardDef {
    name: "Force of Personality",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[
                Effect::VampireBlockToll(1),
                Effect::AlliesCannotBlockUnless(Label::Zombie),
            ],
        ),
    ],
    ..CARD
};

/// "[for] Only usable as the action is announced. Vampires cannot block
/// this action. The acting vampire goes to torpor after resolving the
/// action. [FOR] As above, but usable if a minion is attempting to block."
/// (1 blood.) A vampire's attempt under way fails (spec §3.3); the
/// torpor ordered with Force of Will's damage by the acting Methuselah (LSJ
/// 20040120-2), whenever the action reaches resolution (as Daring the
/// Dawn); Eagle's Sight and Anneke do not lift the bar (RTR 20020501).
pub static DAY_OPERATION: CardDef = CardDef {
    name: "Day Operation",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::VampiresCannotBlock, Effect::TorporAfterResolution],
        ),
        mode_of(
            &[Window::ActionAsAnnounced, Window::ActionBlockAttempt],
            Actor::ActingMinion,
            &[],
            &[Effect::VampiresCannotBlock, Effect::TorporAfterResolution],
        ),
    ],
    ..CARD
};

/// "[qui] [REACTION] +1 intercept. [QUI] [ACTION MODIFIER] Only usable if a
/// younger vampire attempts to block this vampire. That attempt fails and
/// the blocking vampire cannot attempt to block this action again." (1
/// blood.) The type follows who plays it (rules-digest D18); younger by
/// capacity, never an ally (D30).
pub static BLOOD_AWAKENING: CardDef = CardDef {
    name: "Blood Awakening",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        on_attempt!(
            &[Requirement::AttemptingYoungerVampire],
            &[Effect::AttemptFails]
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [ser] This action, this vampire
/// gets -1 stealth, +1 strength, and can prevent 1 damage each combat.
/// [SER] As above, with +1 bleed that does not count against the limit,
/// only usable during a bleed action." (1 blood.) A limited bleed modifier
/// before or after [SER] (LSJ 20100218, RTR 20180511-2); the prevention
/// fresh in every combat of the action (LSJ 20021213: a new combat is still
/// the action's).
pub static DIVINE_IMAGE: CardDef = CardDef {
    name: "Divine Image",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[
                Effect::ActionStealthMinus(1),
                Effect::StrengthThisAction(1),
                Effect::PreventEachCombatThisAction(1),
            ],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[
                Effect::ActionStealthMinus(1),
                Effect::StrengthThisAction(1),
                Effect::PreventEachCombatThisAction(1),
                bleed(1, false),
            ],
        ),
    ],
    ..CARD
};

const FALSE_RESONANCE_PLAYED: &[Requirement] = &[
    Requirement::PlayedCardType(CardType::Reaction),
    Requirement::AnyOf(&[
        &[Requirement::PlayedRequiresDiscipline("aus")],
        &[Requirement::PlayedRequiresDiscipline("dem")],
    ]),
];

/// False Resonance [CHI]'s cancel, from the card on its vampire for the
/// action: the blood an effect, never reduced (ANK 20210226).
const FALSE_RESONANCE_CANCEL: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::HostBloodAtLeast(1),
            Requirement::PlayedCardType(CardType::Reaction),
            Requirement::AnyOf(&[
                &[Requirement::PlayedRequiresDiscipline("aus")],
                &[Requirement::PlayedRequiresDiscipline("dem")],
            ]),
        ],
        &[
            Effect::HostBurnBlood(1),
            Effect::CancelPlayed { refund: true },
        ],
    )
};

/// "[chi] Cancel a reaction card requiring Auspex [aus] or Dementation
/// [dem] as it is played, and its cost is not paid. [CHI] +1 stealth, and
/// once this action, this vampire can burn 1 blood to use the [chi] effect
/// above." (1 blood.) Requiring as played (rules-digest D29); the canceled
/// card still played (ANK 20190104); [CHI]'s card on its vampire for the
/// action, burned as it ends (Masca's), never canceling the card already
/// played (ANK 20180201).
pub static FALSE_RESONANCE: CardDef = CardDef {
    name: "False Resonance",
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingMinion,
            FALSE_RESONANCE_PLAYED,
            &[Effect::CancelPlayed { refund: true }],
        ),
        stealth(&[
            Effect::AddStealth(1),
            Effect::PutOnActorNowStacking,
            Effect::BurnAtActionEnd,
        ]),
    ],
    abilities: &[FALSE_RESONANCE_CANCEL],
    ..CARD
};

/// "[chi] +1 stealth. [CHI] Only usable during a bleed action. +1 bleed
/// (limited), or +1 stealth and +1 bleed (limited)." (1 blood.) The "or" a
/// choice (rules-qa 3.2), the stealth only while needed (TOM 19951109).
pub static FATA_MORGANA: CardDef = CardDef {
    name: "Fata Morgana",
    lines: &[0, 1, 1],
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::IsBleed],
            ..stealth(&[Effect::AddStealth(1), LIMITED_BLEED])
        },
    ],
    ..CARD
};

const FORGERS_HAMMER_ON: &[Requirement] = &[
    Requirement::EquipFromHand(&[CardFilter::MeleeWeapon, CardFilter::NonUniqueEquipment]),
    Requirement::BlocksDeclined,
    Requirement::ActionNotFailed,
];

/// "Only usable when an action to equip a non-unique melee weapon from
/// your hand is successful. [pot] Put this card on the weapon. This weapon
/// inflicts +1 damage each strike. [POT] As above, and the cost of this
/// weapon is reduced by 1 blood or 1 pool." Played once blocks are declined,
/// before the resolution pays the weapon's cost (spec §1.7.3); onto the
/// weapon from the ash heap as it enters play, none there no effect
/// (Ghouled's, LSJ 20030520-2); the damage the strike's own kind (RTR
/// 19970630, TOM 19960225).
pub static FORGERS_HAMMER: CardDef = CardDef {
    name: "Forger's Hammer",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            FORGERS_HAMMER_ON,
            &[
                Effect::PutOnEquippedIfSuccessful,
                Effect::Layer(Modifier::WeaponDamage(1)),
            ],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            FORGERS_HAMMER_ON,
            &[
                Effect::ReduceActionCost(1),
                Effect::PutOnEquippedIfSuccessful,
                Effect::Layer(Modifier::WeaponDamage(1)),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [aus][chi] +1 bleed (limited). If an
/// ally or younger vampire is currently attempting to block this action,
/// that attempt fails and the blocking minion cannot attempt to block this
/// action again. [AUS][CHI] As above, but with +2 bleed (limited)." (1
/// blood.) Played with no attempt pending, the bleed alone.
pub static HEARTS_DESIRE: CardDef = CardDef {
    name: "Heart's Desire",
    modes: &[
        modifier(
            &[Requirement::IsBleed],
            &[
                LIMITED_BLEED,
                Effect::AttemptFailsIf(&[Requirement::AttemptingAllyOrYounger]),
            ],
        ),
        modifier(
            &[Requirement::IsBleed],
            &[
                bleed(2, true),
                Effect::AttemptFailsIf(&[Requirement::AttemptingAllyOrYounger]),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable by a ready vampire other than the acting minion.
/// [pot][pre] The acting ally or younger vampire gets +1 strength during
/// this action. [POT][PRE] The acting ally or younger vampire gets +2
/// strength during this action." (1 blood.) By the acting Methuselah's
/// vampire only (LSJ 19990425), a locked one too (LSJ 19980210); younger
/// than the vampire playing it (rules-digest D30); copies by different
/// vampires stack (ANK 20200515).
pub static INSPIRE_GREATNESS: CardDef = CardDef {
    name: "Inspire Greatness",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::ActingAllyOrYounger],
            &[Effect::StrengthThisAction(1)],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::ActingAllyOrYounger],
            &[Effect::StrengthThisAction(2)],
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. This action is unblockable."
/// (Ravnos, 4 blood.)
pub static MANTLE_OF_THE_MOON: CardDef = CardDef {
    name: "Mantle of the Moon",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[],
        &[Effect::Unblockable],
    )],
    ..CARD
};

/// "[chi] [ACTION MODIFIER] +1 stealth. [CHI] [COMBAT] Strike: combat ends.
/// If this vampire was blocked while performing a non-bleed action, the
/// action continues as if unblocked." (1 blood.) Shadow Body's continuation
/// (rules-qa 132.1; RTR 19970630, RTR 20020501, ANK 20190116, LSJ
/// 20070808-1).
pub static MIRROR_IMAGE: CardDef = CardDef {
    name: "Mirror Image",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[ActionKind::Bleed]),
            ],
        ),
    ],
    ..CARD
};

/// "[chi] Only usable if this vampire is blocked, before block resolution.
/// Unlock this vampire, lock the blocking minion, and end the action. This
/// vampire cannot perform actions again this turn. [CHI] +2 stealth if this
/// is an undirected action, otherwise +1 stealth." (1 blood.) The action
/// ends unsuccessfully at once, nothing more played (RTR 20180719, ANK
/// 20200207); directed as declared (rules-digest D12).
pub static MIRRORS_VISAGE: CardDef = CardDef {
    name: "Mirror's Visage",
    lines: &[0, 1, 1],
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[],
            &[
                Effect::LockBlocker,
                Effect::EndBlockedAction,
                Effect::ActingCannotActThisTurn,
            ],
        ),
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::ActionUndirected],
            ..stealth(&[Effect::AddStealth(2)])
        },
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::ActionDirected],
            ..stealth(&[Effect::AddStealth(1)])
        },
    ],
    ..CARD
};

/// "Requires a ready titled Sabbat vampire. Only usable during a
/// referendum. Any vampire casting votes or ballots against this
/// referendum burns 1 blood when the results are tallied." Votes cast
/// before it was played too (RTR 19951110); not in a referendum passing
/// automatically (PIB 20150105, LSJ 19980107); not a cost, a vampire with
/// no blood burns none (spec §3.7.6).
pub static CHEVAL_DE_BATAILLE: CardDef = CardDef {
    name: "Cheval de Bataille",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[
            Requirement::AnyPollingStep,
            TITLED_SABBAT[0],
            TITLED_SABBAT[1]
        ],
        &[Effect::TallyBloodAgainst(1)]
    )],
    ..CARD
};

/// "[dom] Only usable when an ally attempts to block. The attempt fails
/// and lock that ally. That ally cannot attempt to block this action
/// again. [DOM] As above, and put this card on the ally. This ally does not
/// unlock as normal. During this ally's next unlock phase, burn this card."
/// Any Methuselah's ally; the card on it its controller's, burned at that
/// controller's next unlock phase, the ally still locked through it (as
/// Rötschreck; ANK 20191025).
pub static COMMAND: CardDef = CardDef {
    name: "Command",
    modes: &[
        on_attempt!(
            &[Requirement::AttemptingAlly],
            &[Effect::LockAttempting, Effect::AttemptFails]
        ),
        on_attempt!(
            &[Requirement::AttemptingAlly],
            &[
                Effect::LockAttempting,
                Effect::PutOnAttemptingNow,
                Effect::Layer(Modifier::HostDoesNotUnlock),
                Effect::AttemptFails,
            ]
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

/// "Only usable when the action is announced. If the action is blocked,
/// the resulting combat is at close range. Other effects cannot change
/// this; skip the determine range step during that combat." (Nosferatu
/// antitribu.) Every round of the block's combat, other pre-range effects
/// still played (RTR 19970630, ANK 20180720); the first setter has
/// priority (PIB 20120214).
pub static GANG_TACTICS: CardDef = CardDef {
    name: "Gang Tactics",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[],
        &[Effect::CloseEachRoundIfBlocked],
    )],
    ..CARD
};

/// Kindred Manipulation's side, chosen as it is played.
const fn kindred_manipulation(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::Younger],
        ),
        ..polling_mode!(Actor::ActingMinion, &[Requirement::AnyPollingStep], effects)
    }
}

/// "Only usable during a referendum. Change the votes and ballots of a
/// younger vampire to votes and ballots of your choice." (Ventrue
/// antitribu, 1 blood.) An abstaining vampire is not forced to vote, its
/// choice restricted if it does (RTR 19991001, LSJ 20030828); a cast
/// changed pays no toll again (ANK 20221019); not in a referendum passing
/// automatically (PIB 20150105, LSJ 19980107).
pub static KINDRED_MANIPULATION: CardDef = CardDef {
    name: "Kindred Manipulation",
    lines: &[0, 0],
    modes: &[
        kindred_manipulation(&[Effect::ChangeTargetVotes(true)]),
        kindred_manipulation(&[Effect::ChangeTargetVotes(false)]),
    ],
    ..CARD
};

/// Lobotomy on its ally.
const LOBOTOMY_ON: [Effect; 3] = [
    Effect::Layer(Modifier::NoEffectFromActionsRequiring(&["dom", "pre"])),
    Effect::Layer(Modifier::Bearer {
        stat: Stat::Bleed,
        n: -1,
        during: &[],
        who: Bearer::Any,
    }),
    Effect::Layer(Modifier::BearerNoManeuver),
];

/// "Only usable during a recruit ally action. [vic] Put this card on the
/// ally and lock the ally after action resolution if this action is
/// successful. Actions requiring Dominate [dom] or Presence [pre] have no
/// effect on the attached ally. The attached ally gets -1 bleed and cannot
/// maneuver. [VIC] As above, but the ally is not locked." From the ash heap
/// as the recruit succeeds (as Ghouled); such an action at the ally
/// fizzles.
pub static LOBOTOMY: CardDef = CardDef {
    name: "Lobotomy",
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsRecruit],
            &[
                Effect::PutOnRecruitedIfSuccessful {
                    life: 0,
                    lock: true,
                },
                LOBOTOMY_ON[0],
                LOBOTOMY_ON[1],
                LOBOTOMY_ON[2],
            ],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsRecruit],
            &[
                Effect::PutOnRecruitedIfSuccessful {
                    life: 0,
                    lock: false,
                },
                LOBOTOMY_ON[0],
                LOBOTOMY_ON[1],
                LOBOTOMY_ON[2],
            ],
        ),
    ],
    ..CARD
};

/// "Only usable during a referendum. Usable by a locked vampire. Title. Put
/// this card on this Laibon Akunanse to represent the unique Laibon title
/// of Akunanse Kholo (worth 2 votes). Not usable if there are any older
/// ready untitled Laibon Akunanse. Whenever this vampire is not a ready
/// Laibon Akunanse or there is an older ready untitled Laibon Akunanse,
/// move this card to (one of) the oldest ready untitled Laibon Akunanse (if
/// any)." Osebo Kholo's text (spec §5.8): an action modifier by the
/// acting vampire, a reaction by another, locked too; never in a referendum
/// passing automatically (PIB 20150105, LSJ 19980107: no polling step).
pub static AKUNANSE_KHOLO: CardDef = CardDef {
    name: "Akunanse Kholo",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            AKUNANSE_KHOLO_REQUIRES,
            AKUNANSE_KHOLO_EFFECTS,
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            AKUNANSE_KHOLO_REQUIRES_LOCKED,
            AKUNANSE_KHOLO_EFFECTS,
        ),
    ],
    ..CARD
};

const AKUNANSE_KHOLO_REQUIRES: &[Requirement] = &[
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Akunanse",
        sect: Sect::Laibon,
    },
];

const AKUNANSE_KHOLO_REQUIRES_LOCKED: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Akunanse",
        sect: Sect::Laibon,
    },
];

const AKUNANSE_KHOLO_EFFECTS: &[Effect] = &[
    Effect::PutOnActor,
    Effect::RepresentsTitle(crate::crypt::Title::Laibon {
        name: "Akunanse Kholo",
        votes: 2,
    }),
    Effect::MovesToOldestUntitled {
        clan: "Akunanse",
        sect: Sect::Laibon,
    },
];

/// Akunanse Kholo's text for a Laibon Guruhi: "… to represent the unique
/// Laibon title of Guruhi Kholo (worth 2 votes) …" (spec §5.8).
pub static GURUHI_KHOLO: CardDef = CardDef {
    name: "Guruhi Kholo",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            GURUHI_KHOLO_REQUIRES,
            GURUHI_KHOLO_EFFECTS,
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            GURUHI_KHOLO_REQUIRES_LOCKED,
            GURUHI_KHOLO_EFFECTS,
        ),
    ],
    ..CARD
};

const GURUHI_KHOLO_REQUIRES: &[Requirement] = &[
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Guruhi",
        sect: Sect::Laibon,
    },
];

const GURUHI_KHOLO_REQUIRES_LOCKED: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Guruhi",
        sect: Sect::Laibon,
    },
];

const GURUHI_KHOLO_EFFECTS: &[Effect] = &[
    Effect::PutOnActor,
    Effect::RepresentsTitle(crate::crypt::Title::Laibon {
        name: "Guruhi Kholo",
        votes: 2,
    }),
    Effect::MovesToOldestUntitled {
        clan: "Guruhi",
        sect: Sect::Laibon,
    },
];

/// Akunanse Kholo's text for a Laibon Ishtarri: "… to represent the unique
/// Laibon title of Ishtarri Kholo (worth 2 votes) …" (spec §5.8).
pub static ISHTARRI_KHOLO: CardDef = CardDef {
    name: "Ishtarri Kholo",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            ISHTARRI_KHOLO_REQUIRES,
            ISHTARRI_KHOLO_EFFECTS,
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            ISHTARRI_KHOLO_REQUIRES_LOCKED,
            ISHTARRI_KHOLO_EFFECTS,
        ),
    ],
    ..CARD
};

const ISHTARRI_KHOLO_REQUIRES: &[Requirement] = &[
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Ishtarri",
        sect: Sect::Laibon,
    },
];

const ISHTARRI_KHOLO_REQUIRES_LOCKED: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Ishtarri",
        sect: Sect::Laibon,
    },
];

const ISHTARRI_KHOLO_EFFECTS: &[Effect] = &[
    Effect::PutOnActor,
    Effect::RepresentsTitle(crate::crypt::Title::Laibon {
        name: "Ishtarri Kholo",
        votes: 2,
    }),
    Effect::MovesToOldestUntitled {
        clan: "Ishtarri",
        sect: Sect::Laibon,
    },
];

/// "Requires a ready Laibon. [aus] [REACTION] Reduce a bleed against you
/// by 1. [AUS] [ACTION MODIFIER] Only usable during a bleed action. +1
/// bleed (limited)."
pub static ANCESTORS_INSIGHT: CardDef = CardDef {
    name: "Ancestor's Insight",
    modes: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
            ],
            &[Effect::ReduceBleed(1)],
        ),
        modifier(
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::IsBleed,
            ],
            &[bleed(1, true)],
        ),
    ],
    ..CARD
};

/// "Requires a Laibon with no blood. Only usable when this vampire is about
/// to hunt successfully. This Laibon gets +2 hunt." The hunt unblocked,
/// before its blood (Foul Blood's moment, LSJ 20050720-2); a card's hunt
/// too, its blood from that hunt's source (RTR 20030519, RTR 20180511).
pub static EXCELLENT_THIRST: CardDef = CardDef {
    name: "Excellent Thirst",
    modes: &[modifier(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorBloodAtMost(0),
            Requirement::BlocksDeclined,
            Requirement::HuntWouldSucceed,
        ],
        &[Effect::HuntBonusThisAction(2)],
    )],
    ..CARD
};

/// "Only usable during a bleed, hunt, or equip action. If this is a bleed
/// action, this Guruhi gets +1 bleed (limited). If this is a hunt action,
/// this Guruhi gains an additional blood if successful. If this is an equip
/// action, this Guruhi unlocks if the action is successful." (Guruhi.) The
/// blood a hunt bonus (a card's hunt too); an equip as
/// `ActionCtx::is_equip_action` reads it (LSJ 20060222).
pub static THE_GURUHI_ARE_THE_LAND: CardDef = CardDef {
    name: "Guruhi Are the Land, The",
    lines: &[0, 0, 0],
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsHunt], &[Effect::HuntBonusThisAction(1)]),
        modifier(
            &[Requirement::IsEquipAction],
            &[Effect::UnlockActorIfSuccessful],
        ),
    ],
    ..CARD
};

/// "Requires a Laibon with three or more Aye. +1 stealth, +2 stealth if
/// this action is undirected. If the action succeeds, you may discard up to
/// two cards from your hand (draw afterward)." The discard after resolution
/// and its combats (LSJ 20060426); a fizzle succeeds.
pub static HIGH_AYE: CardDef = CardDef {
    name: "High Aye",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            requires: &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorHoldsAtLeast(Holding::Named("Aye"), 3),
                Requirement::StealthNeeded,
                Requirement::ActionDirected,
            ],
            ..stealth(&[Effect::AddStealth(1), Effect::DiscardUpToIfSuccessful(2)])
        },
        ModeDef {
            requires: &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorHoldsAtLeast(Holding::Named("Aye"), 3),
                Requirement::StealthNeeded,
                Requirement::ActionUndirected,
            ],
            ..stealth(&[Effect::AddStealth(2), Effect::DiscardUpToIfSuccessful(2)])
        },
    ],
    ..CARD
};

/// "Requires a Laibon with three or more Orun. For the remainder of this
/// action, cards that require any Disciplines cost this Laibon 1 less
/// blood, and your hand size is one card larger." The current action card
/// too, paid at resolution (LSJ 20091002); never an effect's blood
/// (Savannah Runner, ANK 20210226); a burn option barred by a Laibon with
/// three Orun, in torpor too (ANK 20240610).
pub static HIGH_ORUN: CardDef = CardDef {
    name: "High Orun",
    modes: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::ActingOrReactingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorHoldsAtLeast(Holding::Named("Orun"), 3),
        ],
        &[
            Effect::ActorLasting(Lasting::DisciplineBloodOff(1), Expiry::Action),
            Effect::HandSizeThisAction(1),
        ],
    )],
    ..CARD
};

/// "Only usable during the polling step of a political action before votes
/// and ballots are cast. [pre] [REACTION] This vampire gets +2 votes. [mel]
/// [ACTION MODIFIER][REACTION] This vampire gets +2 votes. [MEL] [ACTION
/// MODIFIER][REACTION] As [mel] above, and vampires casting votes or ballots
/// in agreement with this vampire gain 1 blood. Vampires casting votes or
/// ballots in opposition to this vampire burn 1 blood. Blood is gained or
/// burned once results are tallied." By the final dispositions, nothing if
/// this vampire abstains (LSJ 20020123), itself in agreement; Methuselah
/// ballots move no blood (spec §3.7.6's reading).
pub static MADRIGAL: CardDef = CardDef {
    name: "Madrigal",
    modes: &[
        polling_mode!(
            Actor::ReactingMinion,
            &[Requirement::PollingStep, Requirement::NoVotesCast],
            &[Effect::AddVotes(2)]
        ),
        polling_mode!(
            Actor::ActingOrReactingMinion,
            &[Requirement::PollingStep, Requirement::NoVotesCast],
            &[Effect::AddVotes(2)]
        ),
        polling_mode!(
            Actor::ActingOrReactingMinion,
            &[Requirement::PollingStep, Requirement::NoVotesCast],
            &[
                Effect::AddVotes(2),
                Effect::TallyBloodBySide { gain: 1, burn: 1 }
            ]
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Frenzy (played on this acting vampire). Only usable when a
/// non-werewolf ally or younger vampire attempts to block. That minion's
/// blocking attempt fails (do not lock that minion). That minion cannot
/// attempt to block this action again. [ABO] As above, but lock that
/// blocking minion." (1 blood.) The reflex as Devil-Channel: Feet's (LSJ
/// 20051113), its cost paid (ANK 20260216); younger than the acting
/// vampire.
pub static DEVIL_CHANNEL_THROAT: CardDef = CardDef {
    name: "Devil-Channel: Throat",
    modes: &[
        ABO_REFLEX,
        on_attempt!(
            &[
                Requirement::AttemptingAllyOrYounger,
                Requirement::AttemptingNotAllyOf(&[Label::Werewolf]),
            ],
            &[Effect::Frenzy, Effect::AttemptFails]
        ),
        on_attempt!(
            &[
                Requirement::AttemptingAllyOrYounger,
                Requirement::AttemptingNotAllyOf(&[Label::Werewolf]),
            ],
            &[Effect::Frenzy, Effect::LockAttempting, Effect::AttemptFails]
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. [dom]
/// [ACTION MODIFIER] Requires a vampire with capacity 5 or more. This
/// vampire gets +2 votes. [tem] [ACTION MODIFIER][REACTION] Cancel a
/// reaction card as it is played by a younger vampire without Temporis
/// [tem], and its cost is not paid. [TEM] [ACTION MODIFIER][REACTION]
/// Multiplier. Only usable by a ready unlocked vampire other than the
/// acting vampire. The acting vampire's votes are doubled when tallying
/// results. Only one multiplier can be played on a vampire each action."
/// (1 blood.) [TEM] by the acting Methuselah's other vampires too (LSJ
/// 19990425); no multiplier on Orlando Oriundus's controller's vampires
/// while he is ready.
pub static HALL_OF_HADES_COURT: CardDef = CardDef {
    name: "Hall of Hades' Court",
    lines: &[0, 1, 2, 2],
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[
                Requirement::PollingStep,
                Requirement::ActorCapacityAtLeast(5)
            ],
            &[Effect::AddVotes(2)]
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ActingOrReactingMinion,
            &[
                Requirement::PollingStep,
                Requirement::PlayedCardType(CardType::Reaction),
                Requirement::PlayedNotByActing,
                Requirement::PlayedByYoungerVampire,
                Requirement::PlayedByLacksDiscipline("tem"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        polling_mode!(
            Actor::OtherOwnMinion,
            &[
                Requirement::PollingStep,
                Requirement::ActorUnlocked,
                Requirement::MultiplierAllowedOnActing,
            ],
            &[Effect::DoubleActingVotes]
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[
                Requirement::PollingStep,
                Requirement::MultiplierAllowedOnActing,
            ],
            &[Effect::DoubleActingVotes]
        ),
    ],
    ..CARD
};

/// "Only usable when an action is blocked. [vis] The opposing minion takes
/// 1 damage during strike resolution each round of the resulting combat
/// when the range is close. [VIS] Cancel the resulting combat and put this
/// card into play. This card represents an ally with 2 life and 2
/// strength. This ally enters combat with the blocking minion. This ally
/// gets an optional press during the combat. Burn this card after combat
/// or if the combat is canceled." [vis]: environmental (RTR 19970630),
/// through a dodge, not after a strike: combat ends (TOM 19951216, PIB
/// 20140324); [VIS]: the action stays blocked; the statue burned by its own
/// text is no one's burn, by the blocker the blocker's (LSJ 20090922, ANK
/// 20220916).
pub static CONSCRIPTED_STATUE: CardDef = CardDef {
    name: "Conscripted Statue",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[],
            &[Effect::IfBlocks(BlockRider::Environmental {
                n: 1,
                close: true,
            })],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[],
            &[Effect::FightsBlockerAsAlly {
                body: crate::library::Body {
                    life: 2,
                    strength: 2,
                    bleed: 0,
                },
                press: true,
            }],
        ),
    ],
    ..CARD
};

/// "[pre] Only usable during the polling step of a political action. This
/// vampire gets +2 votes. [mel] As [pre] above, and usable by a ready
/// vampire other than the acting minion. [MEL] Only usable after resolution
/// of a political action. Usable by a ready vampire other than the acting
/// minion. Move the political action card used to call the referendum from
/// your ash heap to this vampire, face down and out of play; this vampire
/// can play it as if from your hand (requirements and cost apply as
/// normal)." (1 blood.) The acting Methuselah's vampires (LSJ 19990425),
/// locked too (LSJ 19980210), a copy each (ANK 20200515); none without the
/// card bound for the ash heap (LSJ 20020911, LSJ 20050804); the card
/// played from the vampire as Hukros's (`Minion::stored`): requirements, 1
/// vote, cancelable as played (LSJ 20100426), never named by Charming Lobby
/// (ANK 20201029), discarded or burned for votes (LSJ 20050118).
pub static ECHO_OF_HARMONIES: CardDef = CardDef {
    name: "Echo of Harmonies",
    lines: &[0, 1, 1, 2, 2],
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(2)]
        ),
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(2)]
        ),
        polling_mode!(
            Actor::OtherOwnMinion,
            &[Requirement::ActorVampire, Requirement::PollingStep],
            &[Effect::AddVotes(2)]
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::IsPolitical, Requirement::PoliticalCardToAsh],
            &[Effect::StoreActionCardOnActor],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::IsPolitical,
                Requirement::PoliticalCardToAsh,
            ],
            &[Effect::StoreActionCardOnActor],
        ),
    ],
    ..CARD
};

/// "[aus] If this action is blocked, your hand size is one card larger
/// during the resulting combat. [val] Only usable when an action to equip
/// with a weapon is successful. Unlock this acting vampire. [VAL] Only
/// usable when an action to equip with a weapon from your hand is blocked.
/// Before combat begins, equip this vampire with the weapon instead of
/// placing it in your ash heap (pay cost as normal). During the first round
/// of this combat, that weapon cannot be used." [val]: a weapon taken from
/// another minion too (ANK 20170326); [VAL]: not the equip action (LSJ
/// 20080815): its requirements met, its cost paid with the reductions not
/// referring to an action (ANK 20230824), not played by the minion (ANK
/// 20201229).
pub static GIFT_OF_BELLONA: CardDef = CardDef {
    name: "Gift of Bellona",
    modes: &[
        modifier(&[], &[Effect::IfBlocks(BlockRider::HandSize(1))]),
        modifier(
            &[Requirement::IsWeaponEquip, Requirement::BlocksDeclined],
            &[Effect::UnlockActorIfSuccessful],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::ActionWeaponEquippable],
            &[Effect::EquipActionWeaponNow],
        ),
    ],
    ..CARD
};

/// "Only usable when an action is announced. Vampires cannot block this
/// minion. This acting vampire is treated as a mortal ally for the duration
/// of the action (cannot spend or burn blood, cannot use Disciplines, will
/// burn if reduced to 0 life, etc.). This vampire's blood represents his or
/// her life while he or she is an ally. Only usable on an action that
/// doesn't cost blood or require a vampire, clan or Discipline." (Kiasyd, 2
/// blood.) Before the other modifiers, the action card replaced first (ANK
/// 20190425, ANK 20181208); no starting life (LSJ 20011214-1); Left for
/// Dead saves it (LSJ 20100527).
pub static THE_GRANDEST_TRICK: CardDef = CardDef {
    name: "Grandest Trick, The",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::ActorVampire, Requirement::ActionAllyCouldTake],
        &[Effect::VampiresCannotBlock, Effect::ActsAsMortalAlly],
    )],
    ..CARD
};

/// "Only usable during a referendum, before votes and ballots are cast.
/// Starting with your prey and going clockwise, each Methuselah with any
/// ready titled vampires may elect to cast all of his or her vampires'
/// votes and ballots in favor for 1 pool. Each time a Methuselah declines,
/// this Ishtarri burns 1 blood to add 1 pool to that amount. Continue until
/// a Methuselah accepts or this Ishtarri fails to burn a blood. When
/// results are tallied, each vampire casting votes or ballots against this
/// referendum burns 2 blood." (Ishtarri, 1 blood.) The acting Methuselah
/// asked too, any number of declines (LSJ 20051026); the vampires' votes
/// and ballots forced in favor (Mustafa's force), the Methuselah's own
/// ballots free; the tally's blood as Cheval de Bataille's (spec §3.7.6).
pub static IGOLIS_LOYALTY: CardDef = CardDef {
    name: "Igoli's Loyalty",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
        &[
            Effect::FavorAuction { start: 1 },
            Effect::TallyBloodAgainst(2)
        ]
    )],
    ..CARD
};

/// "[cel] Requires a vampire with capacity 5 or more. Vampires with
/// capacity 4 or less get -1 intercept. [mel] Allies and younger vampires
/// get -1 intercept. [MEL] +1 stealth." Any time in the action, no attempt
/// needed (LSJ 20020612); played, it requires the Discipline used (LSJ
/// 20011204-3); capacities read live, as the acting player reads them.
pub static THE_MISSING_VOICE: CardDef = CardDef {
    name: "Missing Voice, The",
    modes: &[
        modifier(
            &[Requirement::ActorCapacityAtLeast(5)],
            &[Effect::ActionLayer(Modifier::InterceptModVampiresBelow {
                capacity: 5,
                n: -1,
            })],
        ),
        modifier(&[], &[Effect::YoungerIntercept(-1)]),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Only usable when this Osebo is blocked (play before combat, if any).
/// Choose a ready unlocked Osebo you control who could take that action,
/// put this card in play, and move any other cards this Osebo played this
/// action from your ash heap to this card. After this action, the chosen
/// Osebo must attempt the same action (with the same target, if any). He
/// or she may play cards from this card as if from your hand. Burn this
/// card at the end of that action or if the action is not possible." On the
/// chosen Osebo, its store played by it as if from hand: not replaced (LSJ
/// 20081126), cancelable as played (LSJ 20060106), burned with the card
/// (LSJ 20021128); the action card among the cards moved; the hand-off the
/// chosen Osebo's next action, mandatory.
pub static MASSASSIS_HONOR: CardDef = CardDef {
    name: "Massassi's Honor",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Osebo"),
                Requirement::TargetNotActing,
                Requirement::TargetUnlocked,
                Requirement::TargetCouldTakeAction,
            ],
        ),
        ..mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::NotContinued],
            &[
                Effect::PutOnTarget,
                Effect::BearerStore(Bearer::Any),
                Effect::HandOffAction,
            ],
        )
    }],
    ..CARD
};

/// "[tha] [COMBAT] Strike: 1 damage. This damage cannot be prevented by
/// cards that require Fortitude [for]. [val] [ACTION MODIFIER] If this
/// action is blocked, the blocking minion burns one blood or life before
/// combat begins. Any minion currently attempting to block may now choose
/// not to block. [VAL] [ACTION MODIFIER] Only usable during a bleed action.
/// +1 bleed (limited)." [tha]: no Fortitude prevention card this round once
/// it lands, even to cycle (LSJ 20050628); [val]: among the "if blocked"
/// effects (ANK 20220116).
pub static BURNING_TOUCH: CardDef = CardDef {
    name: "Burning Touch",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::FortitudeProofStrike,
            ],
        ),
        modifier(
            &[],
            &[
                Effect::IfBlocks(BlockRider::BlockerBurnsBloodOrLife(1)),
                Effect::AttemptingMayCancel,
            ],
        ),
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
    ],
    ..CARD
};

/// "Only usable on a successful bleed. For each pool this Nosferatu
/// antitribu bleeds from the target Methuselah, burn one card from the top
/// of that Methuselah's library." (Nosferatu antitribu.) Played after the
/// successful bleed resolves, burning 1 card per pool the target itself
/// actually lost: none when another pays it (LSJ 19970224).
pub static DIRTY_LITTLE_SECRETS: CardDef = CardDef {
    name: "Dirty Little Secrets",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[Requirement::IsBleed, Requirement::BleedSuccessful],
        &[Effect::BurnBledLibraryPerPoolLost],
    )],
    ..CARD
};

/// "Only usable at the end of a successful action directed at the
/// Methuselah with the edge. You gain the edge." The Edge's holder read as
/// it is played.
pub static ESTEEM: CardDef = CardDef {
    name: "Esteem",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            Requirement::ActionSuccessful,
            Requirement::TargetSeatHasEdge,
        ],
        &[Effect::GainEdgeAsPlayed],
    )],
    ..CARD
};

/// "Only usable by a ready unlocked Gangrel antitribu when combat involving
/// another Gangrel antitribu you control ends and the opposing minion is
/// still ready. Lock this Gangrel antitribu. This Gangrel antitribu enters
/// combat with the opposing minion. The first round of this new combat,
/// the opposing minion cannot use maneuvers." (Gangrel antitribu.) The
/// ended combat's after-combat effects lost, its unlocks kept (LSJ
/// 19980109, RTR 20020501); not with a combat queued (RTR 20020501).
pub static FOLLOW_THE_ALPHA: CardDef = CardDef {
    name: "Follow the Alpha",
    modes: &[mode_of(
        &[Window::CombatWouldEnd],
        Actor::OwnOutOfCombat,
        &[
            Requirement::OwnActing,
            Requirement::ActorUnlocked,
            Requirement::OwnCombatantClan("Gangrel antitribu"),
            Requirement::OwnCombatantsOpponentReady,
            Requirement::CombatWouldEnd,
            Requirement::NoCombatQueued,
        ],
        &[Effect::CoordinateAttack {
            maneuver: false,
            bar: FirstRoundBar::Maneuvers,
        }],
    )],
    ..CARD
};

/// "Only usable during a referendum. [ani][obf] This vampire gains 1 vote.
/// [ANI][OBF] This vampire gains 3 votes." Not in a referendum passing
/// automatically (PIB 20150105, LSJ 19980107).
pub static ANIMAL_MAGNETISM: CardDef = CardDef {
    name: "Animal Magnetism",
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::AddVotes(1)]
        ),
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::AnyPollingStep],
            &[Effect::AddVotes(3)]
        ),
    ],
    ..CARD
};

/// "Requires a Black Hand vampire. Only usable when the action is announced.
/// Remove this card from the game when it is played. If the action is
/// successful, move one card played by this vampire during this action from
/// your ash heap to your hand. Discard down to your hand size." After the
/// action's resolution and its combats (LSJ 20031112), the action card
/// itself too (LSJ 20041115).
pub static THE_ART_OF_MEMORY: CardDef = CardDef {
    name: "Art of Memory, The",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::ActorBlackHand],
        &[
            Effect::RemovedOncePlayed,
            Effect::PlayedCardToHandIfSuccessful,
        ],
    )],
    ..CARD
};

/// "Requires a Black Hand vampire. Only usable when a Sabbat vampire attempts
/// to block. The block attempt fails, and that Sabbat vampire cannot attempt
/// to block this action again."
pub static CIRCUMSPECT_REVELATION: CardDef = CardDef {
    name: "Circumspect Revelation",
    modes: &[on_attempt!(
        &[
            Requirement::ActorBlackHand,
            Requirement::AttemptingVampire,
            Requirement::AttemptingSectIn(&[Sect::Sabbat]),
        ],
        &[Effect::AttemptFails]
    )],
    ..CARD
};

/// "Requires a Seraph. Only usable when a minion is attempting to block. If a
/// Sabbat vampire is attempting to block, that block attempt fails (do not
/// lock that vampire). That vampire cannot block this action. Otherwise, the
/// blocking minion gets -1 intercept." The burn option barred with every
/// Seraph of its player in torpor (LSJ 20091204, ANK 20240610). A failed
/// attempt leaves no attempt for the -1: the "otherwise".
pub static COUNCIL_OF_SERAPHIM: CardDef = CardDef {
    name: "Council of Seraphim",
    modes: &[on_attempt!(
        &[Requirement::ActorSeraph],
        &[
            Effect::AttemptFailsIf(&[
                Requirement::AttemptingVampire,
                Requirement::AttemptingSectIn(&[Sect::Sabbat]),
            ]),
            Effect::AttemptingIntercept(-1),
        ]
    )],
    ..CARD
};

/// "Only usable during a referendum before any votes or ballots are cast.
/// [pre] When a vampire votes in this referendum, lock him or her. [PRE] As
/// above, but do not lock your vampires when they cast their votes." A side
/// effect: a locked vampire still votes (RTR 19941109), locked as it casts
/// (RTR 19970425).
pub static DISARMING_PRESENCE: CardDef = CardDef {
    name: "Disarming Presence",
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            &[Effect::LockVampiresAsTheyVote { spare_own: false }]
        ),
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            &[Effect::LockVampiresAsTheyVote { spare_own: true }]
        ),
    ],
    ..CARD
};

/// A Draught of the Soul line: after the acting vampire's diablerie or an
/// action of its burning a vampire, an action modifier; after it burned the
/// opposing vampire in combat, a combat card (LSJ 20090922; rules-qa 88.4).
const fn draught(effects: &'static [Effect]) -> [ModeDef; 2] {
    [
        mode_of(
            &[Window::ActionAfterResolution, Window::ActionAfterDiablerie],
            Actor::ActingMinion,
            &[Requirement::AnyOf(&[
                &[Requirement::DiablerizedCapacityAtLeast(0)],
                &[Requirement::ActorBurnedVampireByAction],
            ])],
            effects,
        ),
        combat(
            &[Window::ActionAfterDiablerie, Window::CombatEndOfRound],
            &[Requirement::ActorActing, Requirement::OpposingVampireBurned],
            effects,
        ),
    ]
}

const DRAUGHT_QUI: [ModeDef; 2] = draught(&[Effect::ActorGainsBlood(1)]);

const DRAUGHT_AUS: [ModeDef; 2] = draught(&[
    Effect::ActorGainsBlood(1),
    Effect::PutOnActor,
    BEARER_INTERCEPT,
]);

const DRAUGHT_AUS_SUP: [ModeDef; 2] = draught(&[
    Effect::ActorGainsBlood(1),
    Effect::PutOnActor,
    BEARER_INTERCEPT,
    Effect::RememberBurnedController,
    Effect::Layer(Modifier::HostBleedAgainstRemembered(1)),
]);

/// "Only usable after this acting vampire burns another vampire. [qui]
/// This vampire gains 1 blood. [aus][qui] As [qui] above, and put this card
/// on this vampire. This vampire gets +1 intercept. [AUS][QUI] As
/// [aus][qui] above, and this vampire gets +1 bleed against the burned
/// vampire's controller." In combat its opponent burned is burned by it (LSJ
/// 20090922); not a referendum's nor a side effect's burn (RTR 19960124,
/// ANK 20181022); after the diablerie's Discipline, before its blood hunt
/// (RTR 19991206).
pub static DRAUGHT_OF_THE_SOUL: CardDef = CardDef {
    name: "Draught of the Soul",
    lines: &[0, 0, 1, 1, 2, 2],
    modes: &[
        DRAUGHT_QUI[0],
        DRAUGHT_QUI[1],
        DRAUGHT_AUS[0],
        DRAUGHT_AUS[1],
        DRAUGHT_AUS_SUP[0],
        DRAUGHT_AUS_SUP[1],
    ],
    ..CARD
};

/// "[ser] [ACTION MODIFIER] +1 stealth. [SER] [COMBAT] Maneuver." (1
/// blood.)
pub static FORM_OF_THE_SERPENT: CardDef = CardDef {
    name: "Form of the Serpent",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "Only usable when this vampire is successfully blocked by a vampire of
/// the same clan (play before combat). Cancel the block and combat. The
/// action continues as normal, and no vampires of that clan may block the
/// acting vampire for the remainder of the turn." (1 blood.) The blocker
/// not locked (ANK 20180321); the action back to its block attempts (ANK
/// 20190116).
pub static CLAN_LOYALTY: CardDef = CardDef {
    name: "Clan Loyalty",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ActingMinion,
        &[
            Requirement::ActorVampire,
            Requirement::NotContinued,
            Requirement::BlockerVampireOfActingClan,
        ],
        &[Effect::BarBlockersClanThisTurn, Effect::BlockFails],
    )],
    ..CARD
};

/// "Only usable by a ready unlocked vampire other than the acting minion.
/// [vic] Only usable if an ally you control is blocked, before block
/// resolution. Instead of resolving the block, unlock the acting minion, and
/// this vampire and the blocking minion lock and enter combat (the action
/// is still blocked). [VIC] As above, but usable if a vampire you control
/// is blocked." (1 blood.) Ready and unlocked (RTR 20010711); the acting
/// minion's action unchanged (LSJ 20011023, RTR 20020501).
pub static MALLEABLE_VISAGE: CardDef = CardDef {
    name: "Malleable Visage",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::ActingIsAlly,
                Requirement::NoSlaveInstead,
            ],
            &[Effect::LockActor, Effect::ActorTakesBlockedCombat],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActorUnlocked,
                Requirement::ActingVampire,
                Requirement::NoSlaveInstead,
            ],
            &[Effect::LockActor, Effect::ActorTakesBlockedCombat],
        ),
    ],
    ..CARD
};

/// "[ser] This acting minion cannot be blocked by allies until the end of
/// this action. [SER] Strike: combat ends. Only usable in combat with an
/// ally."
pub static EYES_OF_THE_SERPENT: CardDef = CardDef {
    name: "Eyes of the Serpent",
    modes: &[
        modifier(&[], &[Effect::AlliesCannotBlock]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentAlly],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire is blocked, before block resolution.
/// Instead of resolving the block, put this card in play (the action is
/// still blocked); it becomes an ally with 3 life and 2 strength who can
/// strike: 2R damage; this ally and the blocking minion enter combat. This
/// ally can play cards requiring basic Potence [pot] as a 3-capacity
/// vampire. If this combat is canceled or at the end of this combat, burn
/// this card." (2 blood.) The combat at once, nothing more played (LSJ
/// 20010806-2); not the block's resulting combat (LSJ 20060223); for a
/// torpid acting vampire too, no diablerie (RTR 20010711); burned by its
/// text no one's burn, by the blocker the blocker's (LSJ 20090922, ANK
/// 20220916).
pub static BLOOD_BROTHER_AMBUSH: CardDef = CardDef {
    name: "Blood Brother Ambush",
    modes: &[mode_of(
        &[Window::ActionBlocked],
        Actor::ActingMinion,
        &[],
        &[
            Effect::FightsBlockerAsAlly {
                body: crate::library::Body {
                    life: 3,
                    strength: 2,
                    bleed: 0,
                },
                press: false,
            },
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
        ],
    )],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Only usable when this acting vampire successfully bleeds a Methuselah.
/// Remove the top card of that Methuselah's crypt from the game." The
/// Methuselah bled after redirects; none with an empty crypt or ousted
/// (RTR 20000501, LSJ 20070411-2).
pub static INNOCENT_BYSTANDER: CardDef = CardDef {
    name: "Innocent Bystander",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            Requirement::IsBleed,
            Requirement::BleedSuccessful,
            Requirement::BledCryptNotEmpty,
        ],
        &[Effect::RemoveBledCryptTop],
    )],
    ..CARD
};

/// "Requires an anarch. Only usable when a blood hunt referendum passes and
/// would burn this anarch. Move this anarch to the uncontrolled region
/// (breaking any temporary control effects). Any cards and counters on this
/// vampire remain with him or her (but are out of play as long as the
/// vampire remains uncontrolled)." (1 blood.) Its last permanent
/// controller's region, as Banishment's (ANK 20210630, RTR 20000501); an
/// action modifier in its own action, a combat card after an Amaranth (ANK
/// 20170531, 20261125): neither, no play.
pub static LAY_LOW: CardDef = CardDef {
    name: "Lay Low",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetHuntedToBurn]),
            ..mode_of(
                &[Window::BloodHuntWouldBurn],
                Actor::HuntedVampire,
                &[ANARCH, Requirement::ActorActing, Requirement::NotInCombat],
                LAY_LOW_EFFECTS,
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetHuntedToBurn]),
            ..mode_of(
                &[Window::BloodHuntWouldBurn],
                Actor::HuntedVampire,
                &[ANARCH, Requirement::ActorInCombat],
                LAY_LOW_EFFECTS,
            )
        },
    ],
    ..CARD
};

const LAY_LOW_EFFECTS: &[Effect] = &[
    Effect::SaveFromHuntBurn { cancels: false },
    Effect::TargetToControllersUncontrolled,
];
