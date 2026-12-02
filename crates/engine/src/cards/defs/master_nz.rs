//! Card definitions: `master_nz` shard.

use super::*;

/// One of Poacher's Hunting Ground's picks: the `$k`-th, open while the
/// other Methuselahs control `$k` non-derivative hunting grounds.
macro_rules! poacher_pick {
    ($k:expr) => {
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::NotHuntingGroundFed,
                ],
            ),
            limit: Some(Limit::PerPhaseEach),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[Requirement::OthersHuntingGroundsAtLeast($k)],
                &[Effect::HuntingGroundBlood(1)],
            )
        }
    };
}

/// "Trifle. Put this card on a vampire you control who has any amount of
/// blood and move 2 to 5 blood from that vampire to your pool. Cards named
/// Minion Tap cost you +1 pool to play. Villein costs +1 pool to play on this
/// vampire." "Any amount" includes none: the terms still 2 to 5, what is
/// there is taken (LSJ 20100216, ANK 20180512-2; advanced rules §3.1).
pub static VILLEIN: CardDef = CardDef {
    name: "Villein",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::Controlled],
        ),
        terms: Some(Terms::BloodRange { min: 2, max: 5 }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::MoveBloodTargetToPoolX,
                Effect::Layer(Modifier::CostMod {
                    name: "Minion Tap",
                    on_host_only: false,
                    owner_only: true,
                    pool: 1,
                }),
                Effect::Layer(Modifier::CostMod {
                    name: "Villein",
                    on_host_only: true,
                    owner_only: true,
                    pool: 1,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Out-of-turn. Cancel a master card as it is played by another Methuselah,
/// and its cost is not paid."
pub static SUDDEN_REVERSAL: CardDef = CardDef {
    name: "Sudden Reversal",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::PlayedCardIsMaster,
            Requirement::PlayedByOtherSeat,
        ],
        &[Effect::CancelPlayed { refund: true }],
    )],
    ..CARD
};

/// "Unique. Put this card in play. After a ready minion is burned or sent
/// to torpor, their controller burns 1 pool. Methuselahs can use a master
/// phase action and discard two master cards to burn this card." The
/// rider fires where the burn or torpor happens (rules-qa 6.4), any
/// controller's minion; the burn is an ability of any Methuselah in their
/// own master phase, its two discards announced with the use.
pub static TENSION_IN_THE_RANKS: CardDef = CardDef {
    name: "Tension in the Ranks",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 2,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::BurnSelf],
        )
    }],
    riders: &[Rider {
        hook: Hook::ReadyMinionBurnedOrTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..CARD
};

/// "Unique. Put this card in play. During your unlock phase, move 1
/// counter from your pool to this card. During each other Methuselah's
/// unlock phase, for each counter on this card, that Methuselah burns 1
/// pool or burns 1 blood from a vampire they control. Vampires can burn
/// this card as a Ⓓ action." Two unlock riders (the controller's, the
/// others'); the payment is chosen unit by unit as the rider resolves; the
/// burn is a granted directed action.
pub static SMILING_JACK: CardDef = CardDef {
    name: "Smiling Jack, The Anarch",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::PoolToCounter(1)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Others,
            requires: &[Requirement::CountersAtLeast(1)],
            effects: &[Effect::PoolOrBloodPerCounter],
        },
    ],
    ..CARD
};

/// "Trifle. Put this card on a vampire and you can burn a card named Blood
/// Doll (if any). During their unlock phase, this vampire's controller can
/// move 1 blood from this vampire to their pool or from their pool to this
/// vampire." Any vampire in play; the Blood Doll may be any in play (rules-qa
/// 6.7), announced with the play like the target and burned at
/// resolution; the ability is the host's controller's.
pub static VESSEL: CardDef = CardDef {
    name: "Vessel",
    trifle: true,
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        terms: Some(Terms::BurnNamedInPlay("Blood Doll")),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::BurnChosenInPlay],
        )
    }],
    abilities: blood_shuttle!(Window::UnlockPhaseOwn),
    ..CARD
};

hunting_ground!(PARK_HUNTING_GROUND, "Park Hunting Ground");

hunting_ground!(POLITICAL_HUNTING_GROUND, "Political Hunting Ground");

hunting_ground!(SLUM_HUNTING_GROUND, "Slum Hunting Ground");

hunting_ground!(SOCIETY_HUNTING_GROUND, "Society Hunting Ground");

hunting_ground!(TEMPLE_HUNTING_GROUND, "Temple Hunting Ground");

hunting_ground!(UNDERWORLD_HUNTING_GROUND, "Underworld Hunting Ground");

hunting_ground!(UPTOWN_HUNTING_GROUND, "Uptown Hunting Ground");

hunting_ground!(WARZONE_HUNTING_GROUND, "Warzone Hunting Ground");

hunting_ground!(ZOO_HUNTING_GROUND, "Zoo Hunting Ground");

/// "Unique location. Hunting ground. Requires a ready vampire with a city
/// title. During your unlock phase, a ready titled vampire you control can
/// gain 2 blood. A vampire can gain blood from only one hunting ground each
/// turn." The play needs a ready vampire with a city title: prince, baron
/// or archbishop (rules-qa 112.21); the pick, any title.
pub static PAPILLON: CardDef = CardDef {
    name: "Papillon",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadyTitled(CITY_TITLES)],
        &[Effect::PutInPlay],
    )],
    abilities: &[hunting_ground_pick!(
        2,
        &[
            Requirement::Controlled,
            Requirement::ActorReady,
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::NotHuntingGroundFed,
        ]
    )],
    ..CARD
};

/// "Unique. Put this card in play with 4 counters. You get +1 hand size for
/// each counter on this card. Each time you would replace a card other than
/// this card, instead burn 1 counter from this card. Burn this card if it has
/// no counters." Its own replacement is drawn normally, up to the new hand
/// size; every later replacement — whatever took the card out of hand (spec
/// §6.8.3) — burns a counter instead, the hand size shrinking with it. A
/// second copy of one's own is masked (PIB 20121031: the self-contest rule,
/// rules-qa 7.1).
pub static VISIT_FROM_THE_CAPUCHIN: CardDef = CardDef {
    name: "Visit from the Capuchin",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(4),
            Effect::Layer(Modifier::HandSizePerCounter),
        ],
    )],
    riders: &[Rider {
        hook: Hook::WouldReplace,
        scope: RiderScope::Controller,
        requires: &[Requirement::CountersAtLeast(1)],
        effects: &[Effect::RemoveCounter(1), Effect::BurnSelfWithoutCounters],
    }],
    ..CARD
};

/// "Master: unique hunter-list. Lock this card and burn 1 pool to move two
/// cards that require an imbued (or a creed or a virtue) from your ash
/// heap to the top of your library. You may then cut your library once."
/// (Visionary.) No printed timing: any time its controller holds the
/// impulse, as a location's lock ability; fewer than two there, what there
/// is; the cut any number of cards (LSJ 20060413).
pub static UNITY: CardDef = CardDef {
    name: "Unity",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::PoolAtLeast(1)],
        &[
            Effect::LockSelf,
            Effect::PayPool(1),
            Effect::AshToLibraryTop {
                n: 2,
                filter: CardFilter::RequiresImbued,
                cut: true,
                bottom: false,
                up_to: false,
            },
        ],
    )],
    ..CARD
};

/// "Put this card on a ready minion you control. If you control this
/// minion, they can equip with the first equipment you find in your library
/// as a +1 stealth equip action (working down from the top; requirements
/// and cost apply as normal; shuffle afterward)."
pub static VAST_WEALTH: CardDef = CardDef {
    name: "Vast Wealth",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ControllerControlsHost],
        &[
            Effect::DeclareAction(ActionKind::EquipFound),
            Effect::AddStealth(1),
            Effect::EquipFirstFound {
                label: None,
                on_any_own: false,
            },
        ],
    )],
    ..CARD
};

/// "Master: unique hunter-list. Put this card in play. Lock this card to
/// give a Defender +1 intercept when a monster is acting." (Defender.) Any
/// Methuselah's Defender attempting to block (D11), while intercept is
/// needed (Market Square's shape); the creed read as a clan (rules-qa
/// 102.2).
pub static VIGIL_THE_THIN_LINE: CardDef = CardDef {
    name: "Vigil: The Thin Line",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::ActingMonster,
            Requirement::AnyAttemptNeedsIntercept,
            Requirement::AttemptingClan("Defender"),
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

stealth_location!(
    OPIUM_DEN,
    "Opium Den",
    "Ministry",
    "\"Unique location. Lock to give a Follower of Set you control +1 \
     stealth.\" Follower of Set is the clan's V5 name, Ministry."
);

/// "Out-of-turn. Trifle. Do not replace until your unlock phase. Cancel a
/// master card played by your predator or prey as it is played, and its
/// cost is not paid. That Methuselah gets +1 master phase action
/// immediately, or at the start of their next master phase if the canceled
/// card is an out-of-turn master." An owner-added legacy card.
pub static WASH: CardDef = CardDef {
    name: "Wash",
    trifle: true,
    out_of_turn: true,
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::PlayedCardIsMaster,
            Requirement::PlayedByPredatorOrPrey,
        ],
        &[
            Effect::CancelPlayed { refund: true },
            Effect::CanceledGetsMasterAction,
        ],
    )],
    ..CARD
};

/// "Unique archetype. Title. Put this card on an Independent Salubri you
/// control to represent a unique Independent title worth 2 votes. This
/// Salubri can lock during any referendum to force a vampire to abstain.
/// Once each turn, this Salubri can lock before range is determined to end
/// a combat involving another minion you control. A vampire can have only
/// one archetype." A second copy contests as a title, paid in blood
/// (glossary "Title"). The abstention may target a vampire that has not
/// cast yet (advanced rules §3.7.6.3).
pub static SAULOTS_GUIDING_WISDOM: CardDef = CardDef {
    name: "Saulot's Guiding Wisdom",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Salubri"),
                Requirement::ActorSectIn(&[Sect::Independent]),
                NO_ARCHETYPE,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::RepresentsTitle(crate::crypt::Title::Independent {
                    name: "Saulot's Guiding Wisdom",
                    votes: 2,
                }),
            ],
        )
    }],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::NotAbstaining],
            ),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[
                    Requirement::AnyPollingStep,
                    Requirement::HostReady,
                    Requirement::HostUnlocked,
                ],
                &[
                    Effect::LockHost,
                    Effect::Abstain {
                        lock: false,
                        burn: 0,
                    },
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::ForOwnCombatant,
                &[
                    Requirement::HostOutOfCombat,
                    Requirement::HostReady,
                    Requirement::HostUnlocked,
                ],
                &[Effect::LockHost, Effect::EndCombat],
            )
        },
    ],
    ..CARD
};

/// "Archetype. Trifle. Put this card on a vampire you control. Once each
/// turn, if they block a titled vampire or a political action, this vampire
/// gains 1 blood before block resolution. A vampire can have only one
/// archetype."
pub static REBEL: CardDef = CardDef {
    name: "Rebel",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                NO_ARCHETYPE,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Every,
        requires: &[
            Requirement::OncePerTurn,
            Requirement::AnyOf(&[
                &[Requirement::ActorTitleIn(&[TitleClass::Any])],
                &[Requirement::IsPolitical],
            ]),
        ],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

vote_location!(
    POWER_STRUCTURE,
    "Power Structure",
    "\"Unique. Put this card in play. During the polling step of a political \
     action, you can lock this card to give each Lasombra you control +1 \
     vote.\" Not during a blood hunt: no political action (ANK \
     20190606-2).",
    &[
        Requirement::PollingStep,
        Requirement::CardUnlocked,
        Requirement::YouControlThisCard,
    ],
    [&[
        Effect::LockSelf,
        Effect::GrantVotes(VoteGrant {
            voters: Voters::Clan("Lasombra"),
            n: 1,
        }),
    ]]
);

vote_location!(
    VENTRUE_HEADQUARTERS,
    "Ventrue Headquarters",
    "\"Unique location. You can lock this card during the polling step of any \
     referendum to get +3 votes.\" The Methuselah's own votes, cast as the \
     card locks, all on one side.",
    &[
        Requirement::AnyPollingStep,
        Requirement::CardUnlocked,
        Requirement::YouControlThisCard,
    ],
    [
        &[
            Effect::LockSelf,
            Effect::MethuselahVotes { n: 3, favor: true }
        ],
        &[
            Effect::LockSelf,
            Effect::MethuselahVotes { n: 3, favor: false }
        ]
    ]
);

/// "Archetype. Put this card on a vampire you control. Once each turn,
/// this vampire can gain 1 blood after performing a successful action
/// during which no reaction cards were played. A vampire can have only one
/// archetype." A reaction canceled as it is played still was played (LSJ
/// 20070330); an unblocked action with no effect is successful (LSJ
/// 20070411); after-resolution cards may follow the gain (ANK 20190113).
pub static PERFECTIONIST: CardDef = CardDef {
    name: "Perfectionist",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::ActionSuccessful,
                Requirement::NoReactionPlayed,
            ],
            &[Effect::AddHostBlood(1)],
        )
    }],
    ..CARD
};

/// "Unique archetype. Put this card on a Salubri you control. This Salubri
/// gets +1 strength. This Salubri can enter combat with a non-Salubri
/// vampire as a Ⓓ action; if that vampire is Tremere, this is a +1 stealth
/// action. A vampire can have only one archetype."
pub static SAULOTS_AVENGING_FIST: CardDef = CardDef {
    name: "Saulot's Avenging Fist",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetClan("Salubri"),
            NO_ARCHETYPE,
        ],
        &[
            Effect::PutOnTarget,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[
        enter_combat(&[
            Requirement::NotControlled,
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::TargetClanNotIn(&["Salubri", "Tremere"]),
        ]),
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetClan("Tremere"),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        ),
    ],
    ..CARD
};

/// "Unique archetype. Put this card on a Salubri you control. Rescuing a
/// non-Tremere vampire from torpor costs this Salubri -2 blood, and if the
/// action is successful, the rescued vampire gains 1 blood. This Salubri
/// can add 1 blood or life to another ready minion, not to exceed starting
/// life, as a +1 stealth action. A vampire can have only one archetype."
/// The discount applies to the action, whoever pays (PIB 20110918, LSJ
/// 20020304-2). The action is directed at the target's controller unless
/// the target is the acting Methuselah's own (Ⓓ is only a reminder:
/// rules-qa 20.1).
pub static SAULOTS_HEALING_TOUCH: CardDef = CardDef {
    name: "Saulot's Healing Touch",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetClan("Salubri"),
            NO_ARCHETYPE,
        ],
        &[
            Effect::PutOnTarget,
            Effect::Layer(Modifier::RescueDiscount {
                not_clan: Some("Tremere"),
                n: 2,
                gain: 1,
            }),
        ],
    )],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::OtherThanActor],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BloodToTargetToStart(1),
        ],
    )],
    ..CARD
};

discipline_master!(OBFUSCATE, "Obfuscate", "obf");

discipline_master!(OBLIVION, "Oblivion", "obl");

discipline_master!(POTENCE, "Potence", "pot");

discipline_master!(PROTEAN, "Protean", "pro");

/// "Unique location. During your master phase, a Tremere you control can move
/// 1 blood from themselves to this card. Lock during your influence phase to
/// move all counters on this card to a Tremere in your uncontrolled region.
/// Any minion can burn this card as a Ⓓ action; Malkavians get +1 stealth
/// during that action." Blood from one Tremere a turn (RTR 19960221: once per
/// master phase per copy), in torpor too: the text does not say ready
/// (rules-qa 28.6). The counters go on in full, over capacity too (rules-qa
/// 28.3).
pub static WASSERSCHLOSS_ANIF: CardDef = CardDef {
    name: "Wasserschloss Anif, Austria",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetClan("Tremere"),
                    Requirement::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[],
                &[Effect::BloodToCard(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[Requirement::TargetClan("Tremere")],
            ),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::CountersToUncontrolledTarget],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
                Effect::StealthForClan {
                    clan: "Malkavian",
                    n: 1,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Trifle. Put this card in play. You can use 1 transfer to draw 1 card
/// from your crypt and then remove a crypt card in your uncontrolled region
/// from the game. You can use 4 transfers to burn this card and gain 2
/// pool." As often as the transfers last; the draw needs a card in the
/// crypt. Removed cards are public (LSJ 20080314).
pub static WIDER_VIEW: CardDef = CardDef {
    name: "Wider View",
    trifle: true,
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::Transfers],
            Actor::Controller,
            &[Requirement::CryptNotEmpty],
            &[Effect::SpendTransfers(1), Effect::DrawCryptThenRemove],
        ),
        mode_of(
            &[Window::Transfers],
            Actor::Controller,
            &[],
            &[
                Effect::SpendTransfers(4),
                Effect::BurnSelf,
                Effect::GainPool(2),
            ],
        ),
    ],
    ..CARD
};

/// "Unique location. During your influence phase, you can add 1 blood to a
/// vampire in your uncontrolled region. Vampires can steal this location
/// as a Ⓓ action." Not locked: once each influence phase. Usable with no
/// transfer taken (LSJ 20100527).
pub static POWERBASE_MONTREAL: CardDef = CardDef {
    name: "Powerbase: Montreal",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[]),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::BloodToUncontrolledTarget(1)],
            )
        },
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::OthersControlThisCard,
        ]),
    ],
    ..CARD
};

/// "Unique location. As this location is played or its controller
/// changes, its controller chooses a ready vampire they control. During
/// this location's controller's unlock phase, the chosen vampire can gain
/// 2 blood. Vampires controlled by another Methuselah can steal this
/// location as a Ⓓ action." The choice holds through a contest or a
/// banishment, and gives blood again on the vampire's return (LSJ
/// 20010809-2/-3) — never to a new copy of a burned one (TOM 19960122) —
/// in torpor too, not while uncontrolled (PIB 20150522); a stolen vampire's
/// new controller decides (ANK 20200130-2). Falling out of a contest makes
/// no new choice (RTR 19960112).
pub static THE_RACK: CardDef = CardDef {
    name: "Rack, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutInPlay,
                Effect::ChooseTarget,
                Effect::RechoosesOnControlChange,
            ],
        )
    }],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseAny],
            Actor::ChosenController,
            &[Requirement::CardControllersTurn],
            &[Effect::BloodToChosen(2)],
        ),
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::OthersControlThisCard,
        ]),
    ],
    ..CARD
};

/// "Unique location. During your discard phase, you can lock this location
/// to get +1 discard phase action. If you use that discard phase action to
/// discard a card requiring an Anarch or making a vampire Anarch, you can
/// unlock a ready Anarch. Anarchs controlled by other Methuselahs can steal
/// this location as a Ⓓ action." A card requiring a baron requires an
/// Anarch (LSJ 20050128, 20080603); the steal is an action requiring an
/// Anarch (LSJ 20080604).
pub static POWERBASE_LOS_ANGELES: CardDef = CardDef {
    name: "Powerbase: Los Angeles",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::DiscardPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::GrantDiscardAction {
                    unlock_anarch: true,
                },
            ],
        ),
        steal_this(&[
            Requirement::ActorSectIn(&[Sect::Anarch]),
            Requirement::OthersControlThisCard,
        ]),
    ],
    ..CARD
};

/// "Unique. Put this card on a ready minion. This minion cannot block.
/// Other minions can burn this card as a Ⓓ action."
pub static PENTEX_SUBVERSION: CardDef = CardDef {
    name: "Pentex(TM) Subversion",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::ActorReady]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostCannotBlock),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::NotHost],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Choose two ready Toreador you control, put this card in play, and lock
/// one of the two. The locked Toreador does not unlock as normal. The other
/// Toreador's non-bleed actions cannot be blocked. Minions can burn this
/// card as a Ⓓ action; Nosferatu get -1 stealth during that action."
/// (Toreador.) Both chosen as it is played (rules-qa 28.5): the one to
/// lock is the target, the other the terms' — it may be the second
/// Toreador of other Grand Balls (TOM 19960528), and stays unblockable on
/// non-bleed actions after a bleed (LSJ 19970814).
pub static TOREADOR_GRAND_BALL: CardDef = CardDef {
    name: "Toreador Grand Ball",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Toreador"),
            ],
        ),
        terms: Some(Terms::OwnOfClan {
            clan: "Toreador",
            other: true,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadyClan("Toreador", 2)],
            &[
                Effect::PutInPlay,
                Effect::ChooseTarget,
                Effect::LockTarget,
                Effect::ChooseSecondOfClan("Toreador"),
                Effect::Layer(Modifier::FirstChosenDoesNotUnlock),
                Effect::Layer(Modifier::SecondChosenUnblockable),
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
            Effect::StealthForClan {
                clan: "Nosferatu",
                n: -1,
            },
        ],
    )],
    ..CARD
};

/// "Unique contract. Trifle. Choose a ready Assamite you control and put
/// this card on a minion controlled by your prey. The chosen Assamite can
/// enter combat with the attached minion as a +1 stealth Ⓓ action. If the
/// attached minion is about to leave the ready region, you can burn this
/// card to gain 3 pool." (Banu Haqim.) The Assamite is chosen as it is
/// played (rules-qa 28.5); the trifle's master phase action comes even if
/// it contests (RBK contested-cards); the pool comes as its controller is
/// ousted too (ANK 20180129-2), and if the card goes with the minion (PIB
/// 20150512).
pub static PRIORITY_CONTRACT: CardDef = CardDef {
    name: "Priority Contract",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::ControlledByPrey,
                Requirement::TargetTakesContracts,
            ],
        ),
        terms: Some(Terms::OwnOfClan {
            clan: "Banu Haqim",
            other: false,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadyClan("Banu Haqim", 1)],
            &[
                Effect::PutOnTarget,
                Effect::ChooseOwnOfClan("Banu Haqim"),
                Effect::PoolWhenHostLeaves(3),
            ],
        )
    }],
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

/// "Requires a ready Anarch. Lock a ready unlocked Anarch you control. That
/// Anarch recruits or employs an ally or retainer from your hand
/// (requirements and cost apply as normal). This is not an action and
/// cannot be blocked." Named as it is played; the ally cannot act this turn
/// (RBK recruit-ally); the Anarch's Disciplines decide the version (LSJ
/// 20080803); its requirements are not the action's (LSJ 20100725); the
/// same vampire may still employ or recruit normally (LSJ 20080815); no
/// cost reduction keyed to an action (LSJ 20090115-1); the card is not
/// played by the minion (ANK 20201229), nor from hand as an action card
/// Direct Intervention could cancel (RTR 20001020).
pub static PIPER: CardDef = CardDef {
    name: "Piper",
    modes: &[ModeDef {
        terms: Some(Terms::RecruitOrEmployFromHand),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::MasterForMinion,
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[Effect::LockActor, Effect::EmployNamed],
        )
    }],
    ..CARD
};

/// "Unique location. You can lock this card as a Nosferatu announces an
/// undirected action; after action resolution, if that action was
/// successful, unlock the acting Nosferatu. You can burn this card (even
/// if it is locked) to move a Nosferatu in torpor to the ready region."
/// (Nosferatu.) Any Methuselah's Nosferatu. The unlock comes after the
/// resolution and any referendum, if the vampire is still Nosferatu (LSJ
/// 20090216, ANK 20180922), with or without the card (ANK 20250120). A
/// vampire leaving torpor mid-action ends what it was the object of: a
/// diablerie or leave-torpor action fizzles (ANK 20220218).
pub static WARSAW_STATION: CardDef = CardDef {
    name: "Warsaw Station",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActingClan("Nosferatu"),
                Requirement::ActionUndirected,
            ],
            &[
                Effect::LockSelf,
                Effect::UnlockActingIfSuccessful("Nosferatu"),
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetClan("Nosferatu"),
                    Requirement::TargetInTorpor,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[],
                &[Effect::BurnSelf, Effect::TargetLeavesTorpor],
            )
        },
    ],
    ..CARD
};

/// "Only one Week of Nightmares can be played in a game. Put this card in play
/// with 10 nightmare counters. Ravnos get +1 bleed and +1 strength and do not
/// hunt as normal. Any Ravnos can steal 1 blood from another Ravnos as a +1
/// stealth hunt action. During each Methuselah's unlock phase, that Methuselah
/// can move 1 nightmare counter from this card to a Ravnos. If this card has no
/// counters, each Ravnos burns 1 blood for each nightmare counter on them or is
/// burned, then burn this card and the nightmare counters." (Ravnos.) The
/// special hunt: once a turn by a minion (RBK action-card-or-card-in-play), at
/// another Ravnos even with no blood, never without one (LSJ 19970224);
/// successful only if it steals blood the thief may gain (LSJ 20050720-2), what
/// it cannot hold going to the blood bank, a diseased thief's all of it (LSJ
/// 20010809-1); it requires a Ravnos (LSJ 20080604); other special hunts stay
/// allowed (LSJ 20090606). A Ravnos that must hunt takes it if it can. Paying
/// its nightmare blood when it can, a Ravnos is burned only if it cannot.
pub static WEEK_OF_NIGHTMARES: CardDef = CardDef {
    name: "Week of Nightmares",
    modes: &[master_in_play(
        &[Requirement::NotPlayedThisGame],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(10),
            Effect::Layer(Modifier::ClanStat {
                clan: "Ravnos",
                stat: Stat::Bleed,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
            Effect::Layer(Modifier::ClanStat {
                clan: "Ravnos",
                stat: Stat::Strength,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
            Effect::Layer(Modifier::ClanCannotHunt("Ravnos")),
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Ravnos"),
                    Requirement::OtherThanActor,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorClan("Ravnos")],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::HuntAction,
                    Effect::StealBloodFromTarget(1),
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Ravnos"),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Methuselah,
                &[Requirement::CountersAtLeast(1)],
                &[Effect::CounterToTarget("Ravnos")],
            )
        },
    ],
    ..CARD
};

/// A ready imbued its player controls with a conviction to burn (The Rose
/// Foundation's cost).
const ROSE_IMBUED: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::Controlled,
        Requirement::TargetImbued,
        Requirement::ActorReady,
        Requirement::TargetConvictionAtLeast(1),
    ],
);

/// "Master: unique location. Lock this location and burn a conviction [1
/// CONVICTION] from a ready imbued you control to reduce a bleed against
/// you by one or to gain two votes in a referendum." The votes for or
/// against, in the polling step.
pub static THE_ROSE_FOUNDATION: CardDef = CardDef {
    name: "Rose Foundation, The",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: ROSE_IMBUED,
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::DirectedAtYou,
                    Requirement::IsBleed,
                ],
                &[
                    Effect::LockSelf,
                    Effect::BurnTargetConviction(1),
                    Effect::ReduceBleed(1),
                ],
            )
        },
        ModeDef {
            target: ROSE_IMBUED,
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::AnyPollingStep],
                &[
                    Effect::LockSelf,
                    Effect::BurnTargetConviction(1),
                    Effect::MethuselahVotes { n: 2, favor: true },
                ],
            )
        },
        ModeDef {
            target: ROSE_IMBUED,
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::AnyPollingStep],
                &[
                    Effect::LockSelf,
                    Effect::BurnTargetConviction(1),
                    Effect::MethuselahVotes { n: 2, favor: false },
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique location. During your master phase, you can lock this card to
/// get +1 master phase action." (2 pool.)
pub static THE_PARTHENON: CardDef = CardDef {
    name: "Parthenon, The",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[Effect::LockSelf, Effect::GainMasterPhaseAction],
    )],
    ..CARD
};

/// "Unique location. You can lock this card and burn X pool during the
/// polling step of a political action to get +2X votes." (Brujah.)
pub static OXFORD_UNIVERSITY: CardDef = CardDef {
    name: "Oxford University, England",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            terms: Some(Terms::XPool),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::CardUnlocked,
                    Requirement::YouControlThisCard,
                ],
                &[
                    Effect::LockSelf,
                    Effect::PayPoolX,
                    Effect::MethuselahVotesX {
                        per: 2,
                        favor: true,
                    },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XPool),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::CardUnlocked,
                    Requirement::YouControlThisCard,
                ],
                &[
                    Effect::LockSelf,
                    Effect::PayPoolX,
                    Effect::MethuselahVotesX {
                        per: 2,
                        favor: false,
                    },
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique. Put this card on a Salubri you control. This Salubri gets +1
/// intercept." (Salubri.)
pub static SIGHT_BEYOND_SIGHT: CardDef = CardDef {
    name: "Sight Beyond Sight",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetClan("Salubri")],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Intercept,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Titled Brujah get +1 bleed and +1 vote. Ventrue get -1
/// vote." (3 pool; Brujah.) Every such vampire; net negative votes count
/// as none (ANK 20251125, LSJ 20050221-2).
pub static NEW_CARTHAGE: CardDef = CardDef {
    name: "New Carthage",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Brujah",
                stat: Stat::Bleed,
                n: 1,
                own: false,
                titled: Titled::Titled,
                during: &[],
            }),
            Effect::Layer(Modifier::ClanStat {
                clan: "Brujah",
                stat: Stat::Votes,
                n: 1,
                own: false,
                titled: Titled::Titled,
                during: &[],
            }),
            Effect::Layer(Modifier::ClanStat {
                clan: "Ventrue",
                stat: Stat::Votes,
                n: -1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
        ],
    )],
    ..CARD
};

/// "Unique location. You can lock this card to give a minion +1 intercept.
/// If that minion does not block the action, burn 1 pool after action
/// resolution." (1 pool.) Any Methuselah's minion attempting to block;
/// blocks before the lock do not count (ANK 20230319); sequencing as
/// usual (ANK 20200607).
pub static WMRH_TALK_RADIO: CardDef = CardDef {
    name: "WMRH Talk Radio",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::AnyAttemptNeedsIntercept,
        ],
        &[
            Effect::LockSelf,
            Effect::AttemptingIntercept(1),
            Effect::PoolIfAttemptingDoesNotBlock,
        ],
    )],
    ..CARD
};

/// "Unique location. You can lock this card during an action to choose a
/// vampire; the chosen vampire can burn 1 blood to get +1 intercept during
/// that action." (1 pool.) Any vampire, once; sequencing as usual (ANK
/// 20200607).
pub static THE_RUMOR_MILL: CardDef = CardDef {
    name: "Rumor Mill, Tabloid Newspaper, The",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::TargetBurnsBloodForIntercept],
        )
    }],
    ..CARD
};

/// "Unique location. During your master phase, you can lock this location to
/// move 1 blood from a vampire with Oblivion [obl] you control to your pool
/// or from your pool to a ready vampire with Oblivion [obl] you control.
/// Independent vampires can burn this location as a Ⓓ action that costs 1
/// blood." (Hecata.) The burn requires an Independent vampire (LSJ
/// 20080604).
pub static POWERBASE_MUNICH: CardDef = CardDef {
    name: "Powerbase: Munich",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::TargetDiscipline("obl"),
                    Requirement::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::TargetBloodToPool(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetDiscipline("obl"),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::PoolToTargetBlood(1)],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorSectIn(&[Sect::Independent]),
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::PayBlood(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Put this card in play with 4 blood. After you put a non-titled
/// non-Anarch vampire in play from your uncontrolled region, you can burn 1
/// blood from this card to make that vampire Anarch. You can use a master
/// phase action to move 1 blood from this card to an Anarch. If this card
/// has no blood, burn it." Its blood as counters.
pub static TWILIGHT_CAMP: CardDef = CardDef {
    name: "Twilight Camp",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(4)],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetAnarch],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[
                Requirement::MasterPhaseActionLeft,
                Requirement::CountersAtLeast(1),
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::CounterToTargetBlood,
                Effect::BurnSelfWithoutCounters,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::OwnVampireInfluenced,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::MayMakeAnarchForCounter],
    }],
    ..CARD
};

/// "Unique location. Haven. Put this card on a minion you control. This
/// minion cannot be the target of other Methuselahs' actions. Master cards
/// targeting this minion cost 1 additional pool. Burn this card after this
/// minion goes to torpor. A minion can have only one haven." (1 pool.) The
/// extra pool from anyone, its controller too (TOM 19951208-1); cards on the
/// minion stay targetable (TOM 19951208-1, LSJ 19980302-1); effects of cards
/// already in play cost nothing more (ANK 20221120); playable on a vampire
/// in torpor (LSJ 20010610).
pub static SECURE_HAVEN: CardDef = CardDef {
    name: "Secure Haven",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetWithout(ONE_HAVEN),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::Layer(Modifier::Haven)],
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

/// "Unique location. If a ready Assamite you control is the target of a
/// directed action or is chosen by the acting Methuselah in the terms of a
/// referendum, you can lock this location to unlock the acting minion and
/// have the action or referendum fail. Only usable as the directed action is
/// announced or during the polling step of the referendum before votes and
/// ballots are cast." (1 pool; Banu Haqim.) After the acting Methuselah's
/// own as-announced effects (LSJ 20081105), before other modifiers and
/// reactions (ANK 20190425); the failed action reached resolution (ANK
/// 20211015, RTR 20180719) and was not blocked (LSJ 20070219).
pub static YORUBA_SHRINE: CardDef = CardDef {
    name: "Yoruba Shrine",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::DirectedAtYourReadyClan("Banu Haqim"),
            ],
            &[Effect::LockSelf, Effect::UnlockActing, Effect::ActionFails],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::PollingStep,
                Requirement::NoVotesCast,
                Requirement::TermsChoseYourReadyClan("Banu Haqim"),
            ],
            &[
                Effect::LockSelf,
                Effect::UnlockActing,
                Effect::FailReferendum,
            ],
        ),
    ],
    ..CARD
};

/// "Unique location. If you have the Edge, you can lock this card to reduce
/// the cost of a card you play by 2 pool or blood. Vampires can steal this
/// location as a Ⓓ action; Ventrue get +1 stealth during that action." (2
/// pool.) Minion cards too (ANK 20221102); the same timing as The Line.
pub static THE_SHARD: CardDef = CardDef {
    name: "Shard, London, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CostSource(CostSource::Shard)),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::HasEdge,
                Requirement::OwnActionCardCosts(CostSource::Shard),
            ],
            &[Effect::LockSelf, Effect::ReduceActionCost(2)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::StealCard),
                Effect::StealthForClan {
                    clan: "Ventrue",
                    n: 1,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Unique location. During your master phase, you can move 1 counter from
/// your pool to this location and add 1 counter (from the blood bank) to
/// it. Minions you control can lock this location to use those counters to
/// pay some or all of the blood or pool cost of equipment they equip." In
/// place of pool or blood, as the cost is (RTR 19960112).
pub static RAVNOS_CACHE: CardDef = CardDef {
    name: "Ravnos Cache",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CostSource(CostSource::Cache)),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::PoolToCounterPlusBank { pool: 1, bank: 1 }],
        ),
        ModeDef {
            terms: Some(Terms::XCounters),
            ..mode_of(
                &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::CountersAtLeast(1),
                    Requirement::OwnActionCardCosts(CostSource::Cache),
                ],
                &[Effect::LockSelf, Effect::PayActionWithCountersX],
            )
        },
    ],
    ..CARD
};

/// "Unique location. This location comes into play with 1 counter for each
/// Ravnos you control. Ravnos you control can use those counters to pay some
/// or all of the blood cost of action cards they play. If this location has
/// no counters, burn it." (1 pool; Ravnos.) An action otherwise unaffordable
/// may be attempted (LSJ 20050408); the counters are announced with the
/// card (RTR 20111202); not a cardless action nor one granted by a card in
/// play (ANK 20180109, LSJ 20070224).
pub static RAVNOS_CARNIVAL: CardDef = CardDef {
    name: "Ravnos Carnival",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwn {
                clans: &["Ravnos"],
                allies: &[],
            },
            Effect::Layer(Modifier::CostSource(CostSource::Carnival("Ravnos"))),
        ],
    )],
    ..CARD
};

/// "Master: unique location. Elysium. You may lock any other unique
/// location you control to end combat involving an acting vampire you
/// control before range is chosen. Any vampire may steal this location for
/// his or her controller as a Ⓓ action." The acting vampire is the one
/// considered acting in the combat, Deep Song's target included (ANK
/// 20230814). "Elysium" is inert: no pool card reads it.
pub static POWERBASE_SAVANNAH: CardDef = CardDef {
    name: "Powerbase: Savannah",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::Controlled,
                    Requirement::TargetCard(CardFilter::Location),
                    Requirement::TargetCard(CardFilter::HasLabel(Label::Unique)),
                    Requirement::TargetUnlocked,
                    Requirement::TargetNotNamed("Powerbase: Savannah"),
                ],
            ),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::Controller,
                &[Requirement::ActingCombatantYourVampire],
                &[Effect::LockTargetCard, Effect::EndCombat],
            )
        },
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::OthersControlThisCard,
        ]),
    ],
    ..CARD
};

/// "Master: out-of-turn. Frenzy. Put this card on a vampire when an opposing
/// minion attempts to inflict aggravated damage on him or her, whether the
/// damage would be successfully inflicted or not. Combat ends. This vampire is
/// locked and sent to torpor. This vampire does not unlock as normal. During
/// this vampire's next unlock phase, burn this card." On the vampire facing the
/// damage, any Methuselah's (RTR 19980623; LSJ 20080821: the acting vampire, by
/// the Yawp Court's player; rules-qa 94.1), once the opposing strike is
/// announced, before or after the vampire's own, before they resolve (LSJ
/// 19990217; rules-qa 44.8); a strike's damage only (ANK 20220114), effective
/// at the range (RTR 19980928), dodged or not (LSJ 20011005), aggravated at its
/// source (ANK 20200130-1). Combat ends at once: nothing resolves, no
/// prevention, no second Rötschreck (LSJ 19990217); both minions still ready as
/// it ends (LSJ 20070907); a combat that continues keeps the card on but no
/// lock nor torpor (RTR 20020501). The unlock ban ends with the card (ANK
/// 20191025).
pub static ROTSCHRECK: CardDef = CardDef {
    name: "Rötschreck",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetFacesAggravatedStrike,
            ],
        ),
        ..mode_of(
            &[
                Window::CombatStrikeAnnounced,
                Window::CombatBeforeResolution,
            ],
            Actor::Methuselah,
            &[
                Requirement::NotOwnTurn,
                Requirement::CombatantFacesAggravatedStrike,
            ],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
                Effect::RotschreckEndsCombat,
            ],
        )
    }],
    // On another Methuselah's vampire too: its controller's unlock phase.
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Add 4 blood to a vampire in your uncontrolled region with capacity 8
/// or more."
pub static ZILLAHS_VALLEY: CardDef = CardDef {
    name: "Zillah's Valley",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::TargetCapacityAtLeast(8)],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BloodToUncontrolledTarget(4)],
        )
    }],
    ..CARD
};

/// "Add 3 blood to a titled Sabbat vampire in your uncontrolled region."
/// (3 pool.) The title and sect printed on it.
pub static UNHOLY_SACRAMENT: CardDef = CardDef {
    name: "Unholy Sacrament",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BloodToUncontrolledTarget(3)],
        )
    }],
    ..CARD
};

/// "Title. Put this card on a Sabbat vampire you control with capacity 8 or
/// more to represent the unique Sabbat title of regent. Sabbat vampires can
/// enter combat with this vampire as a Ⓓ action. If a Sabbat vampire
/// diablerizes this vampire, move this card to the diablerist (before the
/// blood hunt is called)." (1 pool.) Contested, the card is out of play and
/// its action not usable (LSJ 20070808-2); the action requires a Sabbat
/// vampire (LSJ 20080604), not one's own (rules-qa 17.3, 52.6).
pub static REGENT: CardDef = CardDef {
    name: "Regent",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::TargetCapacityAtLeast(8),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::RepresentsTitle(crate::crypt::Title::Regent),
                Effect::MovesToSabbatDiablerist,
            ],
        )
    }],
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
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Unique. Requires 2 or more ready vampires who follow the Path of Power
/// and the Inner Voice. Put this card in play. After a referendum called by
/// a vampire you control passes, you can lock this card to burn 1 pool from
/// your prey." (Path of Power and the Inner Voice.)
pub static PRIVILEGED_POSITION: CardDef = CardDef {
    name: "Privileged Position",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadyOnPath(
            "Power and the Inner Voice",
            2,
        )],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::IsPolitical,
            Requirement::ReferendumPassed,
            Requirement::OtherActingControlled,
        ],
        &[Effect::LockSelf, Effect::PreyBurnsPool(1)],
    )],
    ..CARD
};

/// "Unique location. If this card has 3 or fewer counters during your
/// unlock phase, you can add 1 counter to it. You can lock this card during
/// the polling step of any referendum to give a titled Sabbat vampire +1
/// vote for each counter on this card. Vampires controlled by other
/// Methuselahs can burn all the counters from this card as a Ⓓ action." (1
/// pool.) Any titled Sabbat vampire, its controller's to cast (rules-qa
/// 52.7), the counters read again through the polling (owner,
/// 2026-11-19). The burn is offered with no counter, a legal no-op (rules-qa
/// 73.3), directed at the controller (rules-qa 6.8).
pub static POWERBASE_MADRID: CardDef = CardDef {
    name: "Powerbase: Madrid",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtMost(3)],
            &[Effect::AddCounter(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
                    Requirement::TargetTitleIn(&[TitleClass::Any]),
                ],
            ),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::AnyPollingStep],
                &[Effect::LockSelf, Effect::TargetVotesPerCounter],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::RemoveAllSourceCounters,
            ],
        ),
    ],
    ..CARD
};

/// "Put this card on a ready vampire who follows the Path of Cathari. If
/// this vampire is blocked, the blocking minion's controller burns 1 pool
/// before block resolution. A vampire can have only one Terrifying Visage."
/// (1 pool; Path of Cathari.) Any Methuselah's vampire (rules-qa 53.7);
/// applied first of the "if blocked" effects (ANK 20220116).
pub static TERRIFYING_VISAGE: CardDef = CardDef {
    name: "Terrifying Visage",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetFollowsPath("Cathari"),
                Requirement::TargetWithout(Holding::Named("Terrifying Visage")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerControllerBurnsPool(1)],
    }],
    ..CARD
};

/// "Unique location. Requires a ready Sabbat vampire. If a political action
/// is successful, before the referendum, you can lock this location and a
/// ready unlocked Sabbat vampire you control to have that vampire enter
/// combat with the acting vampire. If the acting vampire is still ready at
/// the end of combat, the Sabbat vampire takes 2 environmental damage and
/// the referendum is conducted as normal." The action's cost paid first
/// (LSJ 20080201); not ready at the end of combat — torpor, even left at
/// once — no referendum (LSJ 20060902, LSJ 20090325-1, LSJ 20080821); the
/// damage environmental (RTR 19970630); in its would-succeed window
/// (rules-qa 54.1).
pub static YAWP_COURT: CardDef = CardDef {
    name: "Yawp Court",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Sabbat])],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionWouldBeSuccessful],
        Actor::AnyReadyVampire,
        &[
            Requirement::CardUnlocked,
            Requirement::IsPolitical,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorUnlocked,
            Requirement::ActorNotActing,
            Requirement::YouControlThisCard,
        ],
        &[Effect::YawpCourtCombat],
    )],
    ..CARD
};

/// "Unique location. During an undirected action, you can lock this
/// location to give a minion you control +1 intercept. A minion you control
/// can lock this location to attempt to move 1 counter from an investment
/// card to your pool as a +1 stealth Ⓓ action." (1 pool.) Locked as the
/// action is declared (Mobile HQ's); any investment card, its own
/// Methuselah's undirected (rules-qa 20.1).
pub static WALL_STREET_NIGHT: CardDef = CardDef {
    name: "Wall Street Night, Financial Newspaper",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActionUndirected,
                Requirement::YourAttemptNeedsIntercept,
            ],
            &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[Requirement::TargetCard(CardFilter::HasLabel(
                    Label::Investment,
                ))],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::YouControlThisCard, Requirement::CardUnlocked],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::LockSelf,
                    Effect::TargetCardCounterToPool,
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique master. Put this card on a vampire. During his or her
/// controller's unlock phase, the vampire with this card either burns 1
/// blood or is burned (the controller's choice). The vampire with this card
/// can move it to any other vampire as a +1 stealth Ⓓ action." Any
/// Methuselah's vampire, in torpor too; the choice free while it has the
/// blood; the move to any Methuselah's vampire, directed when another's.
pub static SOCIETY_OF_LEOPOLD: CardDef = CardDef {
    name: "Society of Leopold",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::OtherThanActor],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::MoveSourceToTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::HostBurnsBloodOrIsBurned(1)],
    }],
    ..CARD
};

/// "Put 1 disease counter on a vampire. If a vampire with a disease counter
/// is in combat at close range with another vampire, the second vampire
/// gets a disease counter before strikes are chosen. A vampire with a
/// disease counter cannot gain blood by hunting. Each time a vampire with a
/// disease counter unlocks, they burn 1 blood or, if unable, burn the
/// disease counter. A vampire can have only one disease counter." Any
/// Methuselah's vampire, in torpor too; on a diseased one, a legal no-op.
/// The counter is minion state: it goes with the vampire (burned or
/// banished, rules-qa 59.4). Each genuine unlock burns, in the unlock phase
/// before the "during" effects (ANK 20180702).
pub static VAMPIRIC_DISEASE: CardDef = CardDef {
    name: "Vampiric Disease",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::DiseaseTarget],
        )
    }],
    ..CARD
};

/// "Master: unique location. Put X blood on this card when it is played,
/// where X is the capacity of a ready Sabbat vampire you control. During
/// your unlock phase, you may move 1 blood from this card to your pool.
/// Any vampire may burn this location as a Ⓓ action. Titled vampires get
/// +1 stealth on that action. Burn this card if it has no counters." The
/// vampire chosen as it is played, its capacity read as it resolves
/// (rules-qa 50.5); not playable without one. Once each unlock phase
/// (rules-qa 6.6). The burn: any Methuselah's vampire, directed when
/// another's (rules-qa 6.8); the titled stealth read live. Emptied, it
/// burns as its controller passes: Church of the Order of St. Blaise may add
/// a counter first (LSJ 20050105-1).
pub static POWERBASE_BARRANQUILLA: CardDef = CardDef {
    name: "Powerbase: Barranquilla",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutInPlay, Effect::CountersFromTargetCapacity],
        )
    }],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[Effect::RemoveCounter(1), Effect::GainPool(1)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::StealthForTitled(1),
                Effect::BurnSource,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhaseEnd,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelfWithoutCounters],
    }],
    ..CARD
};

/// "Unique master. Put this card in play. When a non-Camarilla vampire you
/// control sends an opposing vampire to torpor in combat, you may lock this
/// card to put a torture counter on the opposing vampire. During your
/// unlock phase, each Methuselah who controls any vampires with torture
/// counters burns 1 pool. Any minion may burn this card as a Ⓓ action.
/// Burn all torture counters when this card leaves play." The lock offered
/// as the torpor lands (rules-qa 6.4); the counters gone once no such card
/// is in play.
pub static PATH_OF_LILITH: CardDef = CardDef {
    name: "Path of Lilith, The",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[burn_this_by(&[])],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::TortureBurnPool(1)],
        },
        Rider {
            hook: Hook::OwnNonCamarillaSendsToTorpor,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::MayLockForTorture],
        },
    ],
    ..CARD
};

/// "Master. Location. Hunting ground. Derivative. During your unlock
/// phase, choose up to X ready anarchs you control who each gain 1 blood,
/// where X is the number of non-derivative hunting grounds controlled by
/// other Methuselahs. A vampire can gain blood from only one hunting
/// ground card each turn." Not unique; X read live, one pick at a time
/// (as Carfax Abbey's), a Trophy: Hunting Ground counting even inactive
/// (ANK 20170430). Twelve picks: more hunting grounds than the pool's
/// other Methuselahs can hold at once.
pub static POACHERS_HUNTING_GROUND: CardDef = CardDef {
    name: "Poacher's Hunting Ground",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        poacher_pick!(1),
        poacher_pick!(2),
        poacher_pick!(3),
        poacher_pick!(4),
        poacher_pick!(5),
        poacher_pick!(6),
        poacher_pick!(7),
        poacher_pick!(8),
        poacher_pick!(9),
        poacher_pick!(10),
        poacher_pick!(11),
        poacher_pick!(12),
    ],
    ..CARD
};

/// "Unique master. Requires a ready anarch. Put this card in play. Lock
/// during your unlock phase and choose a locked non-anarch minion
/// controlled by your predator or prey to burn a card on that minion.
/// Cannot be used to burn an equipment or a retainer. That minion's
/// controller then takes control of this card." The card chosen with the
/// minion (its target); its new controller locks it in their own unlock
/// phase.
pub static SMEAR_CAMPAIGN: CardDef = CardDef {
    name: "Smear Campaign",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Anarch])],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetOnLockedMinion,
                Requirement::TargetOnMinionNotOfSect(Sect::Anarch),
                Requirement::TargetOnPredatorOrPreyMinion,
                Requirement::TargetCardNot(CardFilter::Type(CardType::Equipment)),
                Requirement::TargetCardNot(CardFilter::Type(CardType::Retainer)),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::TargetHostControllerTakesControl,
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Lock during any Methuselah's master phase to move 1
/// blood from a ready Giovanni or Laibon you control to your pool or from
/// your pool to a ready vampire you control. Any Giovanni or Laibon can
/// steal this location as a +1 stealth Ⓓ action." (Giovanni.) The steal an
/// action requiring a Giovanni or Laibon (LSJ 20080604).
pub static POWERBASE_CAPE_VERDE: CardDef = CardDef {
    name: "Powerbase: Cape Verde",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::BloodAtLeast(1),
                    Requirement::AnyOf(&[
                        &[Requirement::TargetClan("Giovanni")],
                        &[Requirement::ActorSectIn(&[Sect::Laibon])],
                    ]),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::InMasterPhase],
                &[Effect::LockSelf, Effect::TargetBloodToPool(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::InMasterPhase,
                    Requirement::PoolAtLeast(1),
                ],
                &[Effect::LockSelf, Effect::PoolToTargetBlood(1)],
            )
        },
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::StealCard),
                Effect::AddStealth(1),
            ],
            ..steal_this(&[Requirement::AnyOf(&[
                &[Requirement::ActorClan("Giovanni")],
                &[Requirement::ActorSectIn(&[Sect::Laibon])],
            ])])
        },
    ],
    ..CARD
};

/// "Move 1 blood from each ready vampire you control to your pool."
/// Playable with no ready vampire (ANK 20210717).
pub static TRIBUTE_TO_THE_MASTER: CardDef = CardDef {
    name: "Tribute to the Master",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::OwnReadyVampiresBloodToPool],
    )],
    ..CARD
};

discipline_master!(VICISSITUDE, "Vicissitude", "vic");

/// "Unique. Put this card in play with 3 counters. Toreador antitribu get
/// +1 bleed. During your discard phase, burn 1 counter from this card. Burn
/// this card if it has no counters." (Toreador antitribu.) Every Methuselah's
/// Toreador antitribu (Week of Nightmares' reach).
pub static PALLA_GRANDE: CardDef = CardDef {
    name: "Palla Grande",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(3),
            Effect::Layer(Modifier::ClanStat {
                clan: "Toreador antitribu",
                stat: Stat::Bleed,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::RemoveCounter(1), Effect::BurnSelfWithoutCounters],
    }],
    ..CARD
};

/// "Unique location. Lock to give all vampires +1 stealth on hunt actions
/// until your next unlock phase. Lock to reduce the cost to recruit a
/// mortal ally or employ a mortal retainer by 1 blood or pool (but never
/// less than 0 blood or pool)." (1 pool.) Every Methuselah's hunters. The
/// reduction as The Shard's: from the announcement to just before the cost
/// is paid, announced with a card otherwise unaffordable (ANK 20230620, ANK
/// 20170605, LSJ 20090705, LSJ 20030917, ANK 20230621), for a card played
/// otherwise than as an action too (ANK 20230824, RTR 20070707).
pub static SUNSET_STRIP_HOLLYWOOD: CardDef = CardDef {
    name: "Sunset Strip, Hollywood",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CostSource(CostSource::SunsetStrip)),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::HuntStealthUntilUnlock(1)],
        ),
        mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OwnActionCardCosts(CostSource::SunsetStrip),
            ],
            &[Effect::LockSelf, Effect::ReduceActionCost(1)],
        ),
    ],
    ..CARD
};

/// "Master. Burn a vampire in torpor." (1 pool.) Any Methuselah's, the
/// player's own too.
pub static VULNERABILITY: CardDef = CardDef {
    name: "Vulnerability",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetInTorpor],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BurnTargetMinion],
        )
    }],
    ..CARD
};

/// "Master. Choose a vampire in your ash heap. Gain X pool, where X is half
/// of the capacity of that vampire (round down). Remove that vampire from
/// the game." Chosen as the card is played (rules-qa default readings): a
/// burned crypt card — a created vampire is no vampire in the ash heap
/// (LSJ 20020115).
pub static REDEEM_THE_LOST_SOUL: CardDef = CardDef {
    name: "Redeem the Lost Soul",
    modes: &[ModeDef {
        terms: Some(Terms::OwnAshVampire),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::OwnAshVampire],
            &[Effect::RedeemAshVampire],
        )
    }],
    ..CARD
};

/// "Put this card in play. If you would burn more than 2 pool to a bleed,
/// you burn 2 pool instead. After a minion you control successfully bleeds,
/// burn this card." (2 pool.) After every bleed modifier (TOM 19960413): the
/// bleed amount unchanged, only the pool burned capped (LSJ 20030211); a
/// bleed for 0 is not successful and keeps it (LSJ 20030701-1).
pub static PROTECTED_RESOURCES: CardDef = CardDef {
    name: "Protected Resources",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::BleedBurnCap(2))],
    )],
    ..CARD
};

hunting_ground!(UNIVERSITY_HUNTING_GROUND, "University Hunting Ground");

/// "Master: out-of-turn. Trifle. Play when a minion controlled by a
/// Methuselah other than your predator is bleeding you after blocks are
/// declined. That minion is now bleeding his or her prey. The next card
/// that would change the target of this bleed is canceled as it is
/// played." Declined by stealth too (ANK 20211003); before resolution
/// (LSJ 19980105); the new target may block (a change of target); the
/// canceled card's cost is paid (RBK cancel-a-card).
pub static TWO_WRONGS: CardDef = CardDef {
    name: "Two Wrongs",
    trifle: true,
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::ActionBlocksDeclined],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::DirectedAtYou,
            Requirement::IsBleed,
            Requirement::BlocksDeclined,
            Requirement::ActingNotYourPredator,
        ],
        &[Effect::RedirectBleedToActingPrey],
    )],
    ..CARD
};

/// "Unique contract. Trifle. Requires a Black Hand vampire. Put this card on
/// a ready minion. Every Black Hand vampire is considered chosen for this
/// contract. Any Black Hand vampire can enter combat with this minion as a
/// +1 stealth Ⓓ action. Burn this card if this minion is not ready." The
/// trifle's action even if it contests (RBK contested-cards). Its chosen
/// read live by The Khabar: Honor and Provision of the Silsila
/// (`GameState::chosen_for_contract`).
pub static SHAKAR_THE_HUNT: CardDef = CardDef {
    name: "Shakar: the Hunt",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::TargetTakesContracts],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadyBlackHand],
            &[Effect::PutOnTarget, Effect::BlackHandChosenForContract],
        )
    }],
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
            &[Requirement::ActorVampire, Requirement::ActorBlackHand],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Unique. Put this card in play. You get +1 hand size. During your unlock
/// phase, a True Brujah you control can gain 1 blood. Vampires can call a
/// referendum to burn this card as a +1 stealth political action; during that
/// referendum, you get +1 vote." (True Brujah.) The burn referendum any
/// vampire's; the vote its controller's, once in it, for or against. Its burn
/// option barred while a ready True Brujah is controlled, a copy in play or not
/// (LSJ 20100203-2; `burn_option_discards`).
pub static TABRIZ_ASSEMBLY: CardDef = CardDef {
    name: "Tabriz Assembly",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::HandSize(1))],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetClan("True Brujah"),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::BloodToTarget(1)],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&BURN_THIS_CARD),
            ],
        ),
        ModeDef {
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::ReferendumToBurnThisCard,
                ],
                &[Effect::MethuselahVotes { n: 1, favor: true }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::ReferendumToBurnThisCard,
                ],
                &[Effect::MethuselahVotes { n: 1, favor: false }],
            )
        },
    ],
    ..CARD
};

/// "Master: unique location. Requires a ready Laibon. Lock this card during
/// your master phase and choose a vampire you control. Once this turn, the
/// chosen vampire may enter combat with any minion as a +1 stealth Ⓓ
/// action. Any vampire can steal this location as a Ⓓ action." The chosen
/// vampire's action while the card stays locked, this turn (it unlocks
/// with its controller's next unlock phase); another Methuselah's minion
/// (rules-qa 17.3).
pub static POWERBASE_LUANDA: CardDef = CardDef {
    name: "Powerbase: Luanda",
    modes: &[ModeDef {
        requires: &[Requirement::ControlsReadySect(&[Sect::Laibon])],
        ..LOCATION
    }],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetVampire],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::CardChoosesTarget],
            )
        },
        ModeDef {
            target: COMBAT_TARGET,
            limit: Some(Limit::PerTurn),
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
        },
        steal_this(&[Requirement::ActorVampire]),
    ],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ClearChosen],
    }],
    ..CARD
};

influence_location!(
    NOSFERATU_KINGDOM,
    "Nosferatu Kingdom",
    "Nosferatu antitribu",
    "\"Master: unique location. During your influence phase, lock to move 1 \
     blood from the blood bank to a Nosferatu antitribu in your uncontrolled \
     region.\""
);

/// "Unique. Put this card in play. Tremere get +1 stealth during actions
/// requiring Blood Sorcery [tha]. Vampires with basic Blood Sorcery can play
/// combat cards requiring Blood Sorcery as if they had superior Blood
/// Sorcery [THA]. Any minion can burn this card as a Ⓓ action; Malkavians
/// get -1 stealth during that action." Every Methuselah's Tremere and
/// vampires (no "you control"); an action card requiring Blood Sorcery.
pub static TREMERE_CONVOCATION: CardDef = CardDef {
    name: "Tremere Convocation",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStealthOnActionsRequiring {
                clan: "Tremere",
                discipline: "tha",
                n: 1,
            }),
            Effect::Layer(Modifier::BasicPlaysSuperiorCombat("tha")),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::StealthForClan {
                clan: "Malkavian",
                n: -1,
            },
        ],
    )],
    ..CARD
};

/// "Master. Put this card on a Black Hand vampire. This Black Hand vampire
/// can enter combat with any younger non-Black Hand vampire as a Ⓓ
/// action. A vampire can have only one Shakar." (1 pool.) The action
/// requires a Black Hand vampire (LSJ 20080604): offered while its bearer
/// is one, read live; any Methuselah's Black Hand vampire takes it (D11).
pub static SHAKAR: CardDef = CardDef {
    name: "Shakar",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorBlackHand,
                Requirement::TargetWithout(Holding::Named("Shakar")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::TargetNotBlackHand,
                Requirement::NotControlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorIsHost,
                Requirement::ActorVampire,
                Requirement::ActorBlackHand,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a vampire and choose a Discipline. This
/// vampire gains 1 level of the chosen Discipline. While in play, this card
/// counts as a master: Discipline card." (2 pool.) Chosen as it is played,
/// after its target (rules-qa 68.8): any Discipline the vampire lacks at
/// superior (a master: Discipline card's rule); +1 capacity with it.
pub static SPONTANEOUS_POWER: CardDef = CardDef {
    name: "Spontaneous Power",
    modes: &[ModeDef {
        terms: Some(Terms::AnyDiscipline),
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ChosenDisciplineLevel),
                Effect::Layer(Modifier::CountsAsMasterDiscipline),
            ],
        )
    }],
    ..CARD
};

/// "Master: unique location. Locations cost you 1 less blood or pool."
/// Equipment that are locations too (LSJ 20080107), off whichever they
/// cost; not its own cost (not yet in play).
pub static THERBOLD_REALTY: CardDef = CardDef {
    name: "Therbold Realty",
    modes: &[ModeDef {
        effects: &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::LocationDiscount(1)),
        ],
        ..LOCATION
    }],
    ..CARD
};

/// "Unique master. Put this card in play. During your master phase, you may
/// lock this card to look at your prey's hand. If you do so, your prey
/// takes control of the Prophecies of Gehenna. Any Methuselah may burn this
/// card during his or her unlock phase by revealing his or her hand to all
/// players." Locked as it changes hands; an empty hand revealed still
/// burns it; its controller too may burn it.
pub static PROPHECIES_OF_GEHENNA: CardDef = CardDef {
    name: "Prophecies of Gehenna",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Seat, &[Requirement::TargetPrey]),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::PeekHand, Effect::GiveToPrey],
            )
        },
        mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Methuselah,
            &[Requirement::OwnTurn],
            &[Effect::RevealOwnHandToAll, Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Necromancy [nec] cost
/// Giovanni 1 fewer blood. Any minion can burn this card as a Ⓓ action
/// that inflicts 1 unpreventable environmental damage on acting vampires."
/// (Giovanni; 1 pool.) Any Methuselah's Giovanni, the mode played using
/// Necromancy (rules-qa 38.4); the damage on a vampire burning it, an ally
/// untouched.
pub static THE_PATH_OF_BONE: CardDef = CardDef {
    name: "Path of Bone, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Giovanni",
                discipline: "nec",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Master. Choose a minion who successfully bled you for more than 1 pool
/// since your last turn. The chosen minion takes 3 unpreventable damage. A
/// Methuselah can play only 1 Retribution in a game." "Since your last
/// turn" (LSJ 20020429); "for more than 1" the bleed amount; once each
/// Methuselah, played even if canceled.
pub static RETRIBUTION: CardDef = CardDef {
    name: "Retribution",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetBledSinceYourLastTurn {
                min: 2,
                against_you: true,
            }],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::NotPlayedThisGameBySeat],
            &[Effect::UnpreventableDamageTarget(3)],
        )
    }],
    ..CARD
};

/// "Master: unique location. You may draw a card each time you successfully
/// bleed your prey. Discard to your hand size afterward." (Nosferatu, 1
/// pool.) Your minion's bleed of your prey, as Gostoso's.
pub static SECRET_LIBRARY_OF_ALEXANDRIA: CardDef = CardDef {
    name: "Secret Library of Alexandria, The",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::OwnActing,
                Requirement::BleedAgainstPrey,
                Requirement::BleedSuccessful,
            ],
            &[Effect::DrawThenDiscardDown(1)],
        )
    }],
    ..CARD
};

hunting_ground!(SHANTY_TOWN_HUNTING_GROUND, "Shanty Town Hunting Ground");

/// "Master: location. Put a card from your hand face down (out of play) on
/// this card when you play it. You may look at the card at any time. During
/// your master phase, you may exchange a card in your hand for the card on
/// this Storage Annex." Not the only card in hand (LSJ 20100527); the card
/// put on it replaced, as Fleshforge Chamber's (rules-qa 37.1); the
/// exchange once each master phase (D7), the card going to the
/// controller's hand (PIB 20150224); stolen, the card goes with it (LSJ
/// 20001031, PIB 20121220); leaving play, the card burns (LSJ 20021128).
pub static STORAGE_ANNEX: CardDef = CardDef {
    name: "Storage Annex",
    modes: &[master_in_play(
        &[Requirement::HandHas(CardFilter::Any, 2)],
        &[Effect::PutInPlay, Effect::StoreFromOwnHand],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::StoreNotEmpty],
            &[Effect::SwapPickedWithStored],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a Kiasyd. Non-changelings cannot block this
/// Kiasyd's undirected hunt actions." Any Methuselah's Kiasyd (rules-qa
/// 33.3's reading); a hunt a card makes is a hunt (rules-digest §3.1).
pub static RAVAGER: CardDef = CardDef {
    name: "Ravager",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Kiasyd"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::OnlySubtypeBlocksUndirectedHunts(
                    Label::Changeling,
                )),
            ],
        )
    }],
    ..CARD
};

/// "Master: watchtower. Requires a ready Seraph. Put this card in play.
/// During your discard phase, you may lock this card to unlock any ready
/// Black Hand vampire. Burn this card if another watchtower enters play."
/// (1 pool.) Any Methuselah's Black Hand vampire (D11), once in the phase
/// (a phase window); another watchtower is any Methuselah's.
pub static WATCHTOWER_FOUR_RIDE_FORTH: CardDef = CardDef {
    name: "Watchtower: Four Ride Forth",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySeraph],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::ActorBlackHand,
                Requirement::TargetLocked,
            ],
        ),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::UnlockTarget],
        )
    }],
    riders: &[Rider {
        hook: Hook::LabelEntersPlay(Label::Watchtower),
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Master. Trophy. When this card is moved to a vampire, that vampire gains
/// 4 blood, becomes Sabbat and unlocks, or that vampire can choose to burn
/// this card instead. The vampire with this card is Black Hand. If he or she
/// was already Black Hand when receiving this card, he or she is a Seraph."
/// Burned instead, nothing else (LSJ 20070309-1). In play, no effect until
/// moved; awarded by the Red List rule (`Engine::burned_by`).
pub static TROPHY_CHOSEN: CardDef = CardDef {
    name: "Trophy: Chosen",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::Trophy, Effect::TrophyBlood(4)],
    )],
    ..CARD
};

/// "Master: watchtower. Requires at least one Gehenna card in play and a
/// ready Seraph. Put this card in play. Black Hand vampires get +1 stealth
/// and may strike for 2R damage. A ready Black Hand vampire you control may
/// lock to cancel a Gehenna card as it is played. During your unlock phase,
/// burn X pool or burn this card, where X is the number of Gehenna cards in
/// play (minimum of 1). Burn this card if another watchtower enters play."
/// (1 pool.) Any Methuselah's Black Hand vampire (D11).
pub static WATCHTOWER_THE_WOLVES_FEED: CardDef = CardDef {
    name: "Watchtower: The Wolves Feed",
    modes: &[master_in_play(
        &[
            Requirement::GehennaInPlay(1),
            Requirement::ControlsReadySeraph,
        ],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::BlackHandStealth(1)),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[Requirement::ActorBlackHand],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::ActorBlackHand,
                    Requirement::TargetUnlocked,
                ],
            ),
            ..mode_of(
                &[Window::CardAsPlayed],
                Actor::Controller,
                &[Requirement::PlayedCard(CardFilter::HasLabel(
                    Label::Gehenna,
                ))],
                &[Effect::LockTarget, Effect::CancelPlayed { refund: false }],
            )
        },
    ],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnPoolPerGehennaOrSelf],
        },
        Rider {
            hook: Hook::LabelEntersPlay(Label::Watchtower),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "Master: trifle. Put this card on a Laibon. For non-Orun cards played by
/// Methuselahs other than this Laibon's controller, this Laibon is
/// considered to have 2 additional capacity. A Laibon gets an additional
/// vote for every three Orun he or she has. If this Laibon successfully
/// bleeds for more than 2 or successfully performs an action directed at a
/// non-mortal minion, he or she burns one Orun. Burn this card if this
/// Laibon has more Orun and Aye than his or her capacity." Any Methuselah's
/// Laibon (D11); nothing applies off a Laibon (ANK 20221208); the capacity
/// stacks, the votes count every three (LSJ 20051204), read by cards
/// played before it too (LSJ 20051110); one Orun burns (LSJ 20090603),
/// after a rush's combat (ANK 20240809).
pub static ORUN: CardDef = CardDef {
    name: "Orun",
    trifle: true,
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetSect(Sect::Laibon)]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::CapacityToOthers(2, Sect::Laibon)),
                Effect::Layer(Modifier::HostVotePerThree(Sect::Laibon)),
                Effect::Layer(Modifier::BurnOneOnSuccess(Sect::Laibon)),
                Effect::Layer(Modifier::BurnOverCapacity(ORUN_AND_AYE, Sect::Laibon)),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a Laibon with no Aye and no Pallid. This
/// vampire gets -1 stealth. Burn this card if this vampire gets an Aye.
/// Alternatively, when a vampire with no Aye or a zombie is acting, play
/// this card to your ash heap as an out-of-turn master to give a vampire
/// you control +1 intercept."
pub static PALLID: CardDef = CardDef {
    name: "Pallid",
    out_of_turn: true,
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetSect(Sect::Laibon),
                    Requirement::TargetWithout(Holding::Named("Aye")),
                    Requirement::TargetWithout(Holding::Named("Pallid")),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[
                    Effect::PutOnTarget,
                    Effect::Layer(Modifier::Bearer {
                        stat: Stat::Stealth,
                        n: -1,
                        during: &[],
                        who: Bearer::Any,
                    }),
                    Effect::Layer(Modifier::BurnWhileHostHolds(Holding::Named("Aye"))),
                ],
            )
        },
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Methuselah,
            &[
                Requirement::NotOwnTurn,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingVampire,
                Requirement::AnyOf(&[
                    &[
                        Requirement::ActingVampire,
                        Requirement::ActingHoldsNone(Holding::Named("Aye")),
                    ],
                    &[Requirement::ActingAllyOf(&[Label::Zombie])],
                ]),
            ],
            &[Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Master: trifle. Put this card on a Laibon with Auspex [aus]. This
/// Laibon with Auspex may lock this card during a referendum to get 1
/// additional vote. A vampire can have only one Sense Vibrations." Not in
/// a referendum passing on its own (PIB 20150105); nothing off a Laibon
/// with Auspex (rules-qa 9.1).
pub static SENSE_VIBRATIONS: CardDef = CardDef {
    name: "Sense Vibrations",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetSect(Sect::Laibon),
                Requirement::TargetDiscipline("aus"),
                Requirement::TargetWithout(Holding::Named("Sense Vibrations")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[mode_of(
        &[Window::Referendum],
        Actor::Host,
        &[
            Requirement::AnyPollingStep,
            Requirement::CardUnlocked,
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::HostDiscipline("aus"),
        ],
        &[Effect::LockSelf, Effect::HostVotes(1)],
    )],
    ..CARD
};

/// "Unique master. Put this card on a Laibon with at least three Aye and
/// three Orun. During your unlock phase, this Laibon gains 1 blood. Allies
/// and younger vampires must burn 1 blood or life to attempt to block this
/// Laibon or to perform an action directed at this Laibon. Burn this card
/// if this minion is not ready or has fewer than three Aye or three Orun."
pub static TRANSCENDENT_LAIBON: CardDef = CardDef {
    name: "Transcendent Laibon",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetSect(Sect::Laibon),
                Requirement::TargetHoldsAtLeast(Holding::Named("Aye"), 3),
                Requirement::TargetHoldsAtLeast(Holding::Named("Orun"), 3),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::SmallBlockersOfHostBurn {
                    n: 1,
                    who: Bearer::Sect(Sect::Laibon),
                }),
                Effect::Layer(Modifier::SmallTargetersCost {
                    n: 1,
                    who: Bearer::Sect(Sect::Laibon),
                }),
                Effect::Layer(Modifier::BurnUnlessHostHolds {
                    held: ORUN_AND_AYE,
                    n: 3,
                }),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostSect(Sect::Laibon)],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master. Trifle. Choose a ready Sabbat vampire you control. That vampire
/// becomes Camarilla. (His or her clan is not affected.)" As Into the
/// Fire's (LSJ 20100811, LSJ 20060904).
pub static OUT_OF_THE_FRYING_PAN: CardDef = CardDef {
    name: "Out of the Frying Pan",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetSect(Sect::Sabbat),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::TargetBecomesSect(Sect::Camarilla)],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Lock during your master phase to
/// make a ready non-titled, non-Anarch vampire you control Anarch." An
/// actual sect change, kept once the card is gone.
pub static SEATTLE_COMMITTEE: CardDef = CardDef {
    name: "Seattle Committee",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetUntitled,
                Requirement::TargetSectNot(Sect::Anarch),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::TargetBecomesSect(Sect::Anarch)],
        )
    }],
    ..CARD
};

/// "Master: Discipline. Put this card on a vampire. This vampire gains 1
/// level of Presence [pre]. Capacity increases by 1: the vampire is one
/// generation older. Cannot be placed on a vampire with superior Presence
/// [PRE]." Any Methuselah's vampire, as Abombwe's.
pub static PRESENCE: CardDef = CardDef {
    name: "Presence",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("pre"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("pre")),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a ready vampire you control. After any
/// Methuselah plays a Gehenna card, you may draw two additional cards from
/// your library if this vampire is ready. Discard down to your hand size
/// afterward. A vampire can have only one Servitor of Irad."
pub static SERVITOR_OF_IRAD: CardDef = CardDef {
    name: "Servitor of Irad",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetWithout(Holding::Named("Servitor of Irad")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostReady],
        effects: &[Effect::DrawThenDiscardDown(2)],
    }],
    ..CARD
};

/// "Master: investment. Put this card in play and move 2X blood from the
/// blood bank to this card. You may use a master phase action to move 1
/// blood from this card to your pool. Burn this card when it has no
/// counters." X 0 or more (LSJ 20030502); 0, it burns at once (LSJ
/// 20070308).
pub static SECRET_HORDE: CardDef = CardDef {
    name: "Secret Horde",
    modes: &[ModeDef {
        terms: Some(Terms::XPool),
        ..master_in_play(
            &[],
            &[
                Effect::PutInPlay,
                Effect::EnterWithCountersPerX { per: 2, plus: 0 },
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[
            Requirement::MasterPhaseActionLeft,
            Requirement::CountersAtLeast(1),
        ],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::CounterToPool,
            Effect::BurnSelfWithoutCounters,
        ],
    )],
    ..CARD
};

/// "Master. If your prey has more pool than you (after paying the cost of
/// this card), your prey burns 3 pool. Any Methuselah can cancel this card
/// as it is played by burning 2 pool (the cost of this card is not paid in
/// that case)." (3 pool.)
pub static PERSONAL_INVOLVEMENT: CardDef = CardDef {
    name: "Personal Involvement",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[
            Effect::CancelableForPoolByAny(2),
            Effect::PreyBurnsPoolIfRicher(3),
        ],
    )],
    ..CARD
};

/// "Unique master. Put this card on a ready Ventrue who was moved into your
/// ready region during your last influence phase. This vampire gets 1
/// additional vote in referendums called by younger vampires. A younger
/// vampire who successfully blocks this vampire burns 1 blood (before
/// combat begins, if any)."
pub static PARAGON: CardDef = CardDef {
    name: "Paragon",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Ventrue"),
                Requirement::TargetEnteredInYourLastInfluencePhase,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostVotesWhenCallerYounger(1)),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerBurnsBlood {
            n: 1,
            younger_only: true,
        }],
    }],
    ..CARD
};

/// "Master: archetype. Trifle. Put this card on a vampire you control. Once
/// per turn, when this vampire casts his or her votes or ballots against a
/// referendum and the referendum fails, he or she gains 1 blood from the
/// blood bank. A vampire can have only one archetype." Any referendum, a
/// blood hunt's too, read at the tally.
pub static TRADITIONALIST: CardDef = CardDef {
    name: "Traditionalist",
    trifle: true,
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::BearerVotedAgainstFailed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master: unique location. When a vampire you control with capacity above
/// 7 is burned, burn this card and search your crypt for a vampire with
/// capacity below 5. Place that vampire in your ready region with 1 blood.
/// That vampire cannot act this turn." The capacity as it burns; the crypt
/// shuffled, the search may fail.
pub static VIROLAX_FACILITY: CardDef = CardDef {
    name: "Virolax Facility",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::OwnVampireBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::CryptVampireToReady {
            burned_above: 7,
            below: 5,
            blood: 1,
        }],
    }],
    ..CARD
};

/// "Master: out-of-turn. Put this card in play under the control of another
/// Methuselah during his or her unlock phase and move a reaction card from
/// that Methuselah's ash heap to this card. The chosen reaction card costs
/// that Methuselah's vampires an additional blood. That Methuselah may move
/// 1 pool to this card as a master phase action. Burn this card when it has
/// 2 pool counters. A Methuselah can have only 1 Regarhagan's Hold."
/// Leaving play, the card on it burns (LSJ 20021128); none in that ash
/// heap, not played (D14, rules-qa 60.17); allies not taxed (D16).
pub static REGARHAGANS_HOLD: CardDef = CardDef {
    name: "Regarhagan's Hold",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::HoldRecipient(Recipient::Active),
        ],
        &[
            Effect::GiveHold {
                to: Recipient::Active,
                of: CardType::Reaction,
            },
            Effect::Layer(Modifier::StoredCardsCostBlood(1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[Requirement::MasterPhaseActionLeft],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::PoolToCounter(1),
            Effect::BurnSelfAtCounters(2),
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Only usable when a blood hunt referendum passes and
/// would burn a vampire controlled by another Methuselah. That vampire is
/// not burned. Put this card on that vampire and take control of him or
/// her. This vampire is independent. This vampire gets one optional press
/// when in combat with a Camarilla vampire and can enter combat with any
/// Camarilla vampire as a +1 stealth Ⓓ action. Burn this card if the
/// vampire changes sects." The burn waits on it (`crate::control`); the
/// sect change held by the card (Field Training, rules-qa 104.3); taken
/// for good, a change The Diamond Thunderbolt may stop. The combat action
/// never at one's own vampire (rules-qa 17.3).
pub static REDLINE: CardDef = CardDef {
    name: "Redline",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::TargetHuntedToBurn,
            ],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[
                Effect::SaveFromHuntBurn { cancels: false },
                Effect::PutOnTarget,
                Effect::StealTargetVampire,
                Effect::TargetBecomesSect(Sect::Independent),
                Effect::Layer(Modifier::SectBound(Sect::Independent)),
                Effect::Layer(Modifier::HostCombatPressVsSect(Sect::Camarilla)),
            ],
        )
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::TargetSect(Sect::Camarilla),
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Master: trifle. Beginning with you and going clockwise once around the
/// table, each Methuselah can rearrange the equipment on his or her ready
/// minions." Each equipment's minion chosen, then all moved (ANK
/// 20190617-1).
pub static NOD: CardDef = CardDef {
    name: "Nod",
    trifle: true,
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::RearrangeEquipment],
    )],
    ..CARD
};

/// "Title. Add 1 blood to a non-titled non-Caitiff Camarilla vampire with
/// capacity 4 or more you control and put this card on them to represent
/// the Camarilla title of primogen." Regent's shape; primogen is not
/// unique, so no contest.
pub static RESPECTED_REPRESENTATIVE: CardDef = CardDef {
    name: "Respected Representative",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Camarilla),
                Requirement::TargetUntitled,
                Requirement::TargetClanNotIn(&["Caitiff"]),
                Requirement::TargetCapacityAtLeast(4),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::RepresentsTitle(crate::crypt::Title::Primogen),
                Effect::BloodToTarget(1),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. During an action, you can lock a ready Caitiff you
/// control to give another vampire you control +1 stealth or +1
/// intercept." The Caitiff named and locked as it is used; once each
/// action (rules-digest D7), either way. An ally has no capacity: the
/// attempting minion a vampire.
pub static PALAVRA_SAGRADA: CardDef = CardDef {
    name: "Palavra Sagrada, Rio de Janeiro",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::TargetClan("Caitiff"),
                    Requirement::TargetUnlocked,
                    Requirement::TargetNotActing,
                ],
            ),
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[
                    Requirement::OtherActingControlled,
                    Requirement::ActingVampire,
                    Requirement::StealthNeeded,
                ],
                &[Effect::LockTarget, Effect::AddStealth(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::TargetClan("Caitiff"),
                    Requirement::TargetUnlocked,
                    Requirement::TargetNotAttempting,
                ],
            ),
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[
                    Requirement::YourAttemptNeedsIntercept,
                    Requirement::AttemptingCapacityAtLeast(1),
                ],
                &[Effect::LockTarget, Effect::AttemptingIntercept(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique location. During your unlock phase, you can lock this location
/// to look at and reorder the top 3 cards of your library. You can then
/// move them to the bottom of your library (in the same order)." The move
/// chosen after the look.
pub static ST_PATRICKS_CATHEDRAL: CardDef = CardDef {
    name: "St. Patrick's Cathedral, New York",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[
            Effect::LockSelf,
            Effect::ReorderTopOfLibrary {
                n: 3,
                may_bottom: true,
            },
        ],
    )],
    ..CARD
};

/// "Each Methuselah can play only one Porto de Santos in a game. Gain 1
/// pool. Each Methuselah looks at up to 3 cards from the top of their crypt
/// and moves one of those cards to their uncontrolled region and the others
/// to the bottom of their crypt." From its player on, each their three
/// (fewer in a smaller crypt).
pub static PORTO_DE_SANTOS: CardDef = CardDef {
    name: "Porto de Santos",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGameBySeat],
        &[Effect::GainPool(1), Effect::EachCryptTopPick(3)],
    )],
    ..CARD
};

/// "Discipline. Put this card on a vampire. This vampire gets +1 level of
/// Obtenebration [obt] and +1 capacity. Cannot be put on a vampire with
/// superior Obtenebration [OBT]." Any Methuselah's vampire, as the other
/// Discipline cards.
pub static OBTENEBRATION: CardDef = CardDef {
    name: "Obtenebration",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("obt"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("obt")),
            ],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Spiritus [spi] cost
/// Ahrimanes 1 fewer blood. Any minion can burn this card as a Ⓓ action
/// that inflicts 1 unpreventable environmental damage on acting vampires."
/// (Ahrimane; 1 pool.) The Path of Bone's shape (rules-qa 84.25).
pub static THE_PATH_OF_HARMONY: CardDef = CardDef {
    name: "Path of Harmony, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Ahrimane",
                discipline: "spi",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Cards that require Valeren [val]
/// cost Salubri antitribu 1 less blood. Any minion may burn this card as a
/// Ⓓ action; if that minion is a vampire, he or she takes 1 unpreventable
/// damage when this card is burned." (Salubri antitribu; 1 pool.) The Path
/// of Bone's shape (rules-qa 84.25).
pub static THE_PATH_OF_RETRIBUTION: CardDef = CardDef {
    name: "Path of Retribution, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Salubri antitribu",
                discipline: "val",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Visceratika [vis] cost
/// slave Gargoyles 1 fewer blood. Any minion can burn this card as a Ⓓ
/// action that inflicts 1 unpreventable environmental damage on acting
/// vampires." (Gargoyle; 1 pool.) A slave Gargoyle read live
/// (`GameState::slave_clan`: a freed one is not); the Path of Bone's shape
/// (rules-qa 84.25).
pub static THE_PATH_OF_SERVICE: CardDef = CardDef {
    name: "Path of Service, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Gargoyle",
                discipline: "vis",
                n: 1,
                slave: true,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Search your library for three cards (shuffle afterward) and place them
/// face down in your research area. You may look at the cards in your
/// research area at any time. A Methuselah may play only one Research in a
/// game." Up to three, a search may find fewer; once a game, played even if
/// canceled.
pub static RESEARCH: CardDef = CardDef {
    name: "Research",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[
            Requirement::NotPlayedThisGameBySeat,
            Requirement::LibraryAtLeast(1),
        ],
        &[Effect::SearchLibraryToResearch(3)],
    )],
    ..CARD
};

/// "Master: trifle. Put this card on an infernal vampire. This vampire may
/// play cards that require Striga [str] (not a Discipline). With two of
/// these cards, he or she may play cards that require superior Striga
/// [STR]. Burn this card if this vampire is not infernal." As Maleficia.
pub static STRIGA: CardDef = CardDef {
    name: "Striga",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetInfernal],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerDisciplineLevel("str")),
                Effect::Layer(Modifier::InfernalBound),
            ],
        )
    }],
    ..CARD
};

/// "Choose a ready unlocked infernal Baali you control. Add 3 blood to a
/// younger infernal vampire in your uncontrolled region." (Baali.) Choosing
/// is targeting (LSJ 20031010: Secure Haven's +1 pool); younger by the
/// printed capacity against the Baali's in play; the blood from the bank
/// (ANK 20190311); both chosen as played, read again as it resolves.
pub static TEND_THE_FLOCK: CardDef = CardDef {
    name: "Tend the Flock",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetUnlocked,
                Requirement::TargetClan("Baali"),
                Requirement::TargetInfernal,
            ],
        ),
        terms: Some(Terms::OwnUncontrolled(&[
            Requirement::TargetInfernal,
            Requirement::Younger,
        ])),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BloodToPickedUncontrolled(3)],
        )
    }],
    ..CARD
};

/// "Master: Discipline. Put this card on a vampire. This vampire gains 1
/// level of Blood Sorcery [tha]. Capacity increases by 1: the vampire is
/// one generation older. Cannot be placed on a vampire with superior Blood
/// Sorcery [THA]." Any Methuselah's vampire, as the other Discipline cards.
pub static THAUMATURGY: CardDef = CardDef {
    name: "Thaumaturgy",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("tha"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("tha")),
            ],
        )
    }],
    ..CARD
};

/// "Choose a ready Blood Brother you control. Move a unique Blood Brother
/// of the same circle from your uncontrolled region to your ready region.
/// Not usable if they would contest a card in play." (Blood Brother; 2
/// pool.) Its blood and cards kept (LSJ 20100206-2); no circle is a circle
/// of one (LSJ 20020609); "would contest" a copy in play, anyone's (as
/// Gather), masked as played and read again as it resolves.
pub static THICKER_THAN_BLOOD: CardDef = CardDef {
    name: "Thicker than Blood",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetClan("Blood Brother"),
            ],
        ),
        terms: Some(Terms::OwnUncontrolled(&[
            Requirement::TargetClan("Blood Brother"),
            Requirement::TargetUnique,
            Requirement::TargetSameCircle { sanguinus: false },
            Requirement::TargetWouldNotContest,
        ])),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PickedUncontrolledToReady],
        )
    }],
    ..CARD
};

/// "Unique location. Lock this card and a ready vampire you control during
/// your unlock phase to lock a minion controlled by your prey. Any titled
/// vampire can burn this card as a Ⓓ action." (2 pool.) A locked minion of
/// the prey a legal no-op (D14); the burn requires a titled vampire (LSJ
/// 20080604).
pub static NOCTURN_THEATER: CardDef = CardDef {
    name: "Nocturn Theater",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::AnyReadyVampire,
                &[
                    Requirement::CardUnlocked,
                    Requirement::YouControlThisCard,
                    Requirement::ActorUnlocked,
                ],
                &[Effect::LockSelf, Effect::LockActor, Effect::LockTarget],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorTitleIn(&[TitleClass::Any]),
            ],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Master: unique location. During your unlock phase, you may move 1 blood
/// from the blood bank to this card or move all the blood on this card to
/// your pool. A vampire controlled by another Methuselah can move all the
/// blood on this card to his or her controller's pool as a Ⓓ action." (1
/// pool.) One of the two each unlock phase (rules-qa 6.6); the action
/// directed at the card's controller, legal with none on it (D14).
pub static POWERBASE_CHICAGO: CardDef = CardDef {
    name: "Powerbase: Chicago",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[Effect::CountersToPool],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::CountersToPool,
            ],
        ),
    ],
    ..CARD
};

/// "Unique master. Put this card in play. During your unlock phase, you may
/// lock this card and discard two copies of the same card from your hand to
/// gain 1 pool (draw afterward)." Two of one name, named as it is used.
pub static SPECIALIZATION: CardDef = CardDef {
    name: "Specialization",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        terms: Some(Terms::DiscardSameName(2)),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::GainPool(1)],
        )
    }],
    ..CARD
};

/// "Master: unique location. You may lock this card as a minion you control
/// announces an action. If the action is blocked, the range of each round
/// of the resulting combat is automatically close. Skip the determine
/// range step each round." (Nosferatu.) Set first, a later setter refused,
/// other pre-range effects still played (PIB 20120214, RTR 19970630, ANK
/// 20180720).
pub static STORM_SEWERS: CardDef = CardDef {
    name: "Storm Sewers",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::OwnActing],
        &[Effect::LockSelf, Effect::CloseEachRoundIfBlocked],
    )],
    ..CARD
};

/// "Master: out-of-turn. Only usable when a vampire successfully hunts. Put
/// this card on that vampire. During this vampire's minion phase, he or she
/// must hunt, even if at capacity. Any vampire may burn this card as a +1
/// stealth Ⓓ action." A hunt gaining no blood is not successful (LSJ
/// 20050720-2); never on one's own turn (rulebook "Out-of-turn").
pub static XTC_LACED_BLOOD: CardDef = CardDef {
    name: "XTC-Laced Blood",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetIsActing],
        ),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn, Requirement::ActionHuntSucceeded],
            &[Effect::PutOnTarget, Effect::Layer(Modifier::HostMustHunt)],
        )
    }],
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

/// "Master: out-of-turn. Choose a ready vampire you control. That vampire
/// unlocks and attempts to block. Once this action you may burn 1 pool to
/// give that vampire +1 intercept." The forced attempt keeps the blocking
/// restrictions (ANK 20180623, LSJ 20010714-2), may be one already
/// attempting (ANK 20181122-2), and goes on with no target left (LSJ
/// 20090514); never on one's own turn (rulebook "Out-of-turn").
pub static SPECIAL_REPORT: CardDef = CardDef {
    name: "Special Report",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::CanAttemptBlock,
            ],
        ),
        waives_needed: true,
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[
                Effect::TargetAttemptsBlock(0),
                Effect::PoolForInterceptThisAction,
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. During your master phase, you may
/// choose a location controlled by another Methuselah. Until the end of
/// your minion phase, any minion can move that location to its owner's
/// library as a Ⓓ action (the owner shuffles afterward). If that action is
/// successful, that controller gains X pool, where X is the pool cost of
/// the location. Any vampire can call a referendum to burn this card as a
/// +1 stealth political action. You may lock this card to gain 1 vote in
/// that referendum." (1 pool.) The move and the burn not cross-restrictive
/// (LSJ 20100909); X the printed pool cost, none for a blood cost; the
/// vote its controller's, for or against.
pub static ZONING_BOARD: CardDef = CardDef {
    name: "Zoning Board",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::NotControlled,
                    Requirement::TargetCard(CardFilter::Location),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[],
                &[Effect::MarkTargetCardThisTurn],
            )
        },
        ModeDef {
            target: target(TargetKind::Card, &[Requirement::TargetMarkedThisTurn]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::TargetCardToOwnersLibraryForCost,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&BURN_THIS_CARD),
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[
                Requirement::PollingStep,
                Requirement::ReferendumToBurnThisCard,
                Requirement::CardUnlocked,
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 1, favor: true },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[
                Requirement::PollingStep,
                Requirement::ReferendumToBurnThisCard,
                Requirement::CardUnlocked,
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 1, favor: false },
            ],
        ),
    ],
    ..CARD
};

/// "Master. Put this card on a ready vampire you control. During your
/// influence phase, remove this vampire from the game and move all the
/// blood counters from that vampire to an older vampire in your
/// uncontrolled region." Played with no older vampire: the vampire removed,
/// its blood lost (LSJ 20041015); due that turn's influence phase (D10),
/// the host removed even if torpid by then; older by capacity, the
/// uncontrolled one's printed (rules-qa 60.18).
pub static SOCIAL_LADDER: CardDef = CardDef {
    name: "Social Ladder",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::HostOutBloodToOlderUncontrolled],
        )
    }],
    ..CARD
};

/// "Discipline. Put this card on a vampire. This vampire gets +1 level of
/// Necromancy [nec] and +1 capacity. Cannot be put on a vampire with
/// superior Necromancy [NEC]." As Chimerstry.
pub static NECROMANCY: CardDef = CardDef {
    name: "Necromancy",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("nec"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("nec")),
            ],
        )
    }],
    ..CARD
};

/// "Discipline. Put this card on a vampire. This vampire gets +1 level of
/// Quietus [qui] and +1 capacity. Cannot be put on a vampire with superior
/// Quietus [QUI]." As Chimerstry.
pub static QUIETUS: CardDef = CardDef {
    name: "Quietus",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("qui"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("qui")),
            ],
        )
    }],
    ..CARD
};

/// "Discipline. Put this card on a vampire. This vampire gets +1 level of
/// Serpentis [ser] and +1 capacity. Cannot be put on a vampire with
/// superior Serpentis [SER]." As Chimerstry.
pub static SERPENTIS: CardDef = CardDef {
    name: "Serpentis",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("ser"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("ser")),
            ],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Quietus [qui] cost Banu
/// Haqim 1 fewer blood. Any minion can burn this card as a Ⓓ action that
/// inflicts 1 unpreventable environmental damage on acting vampires." (1
/// pool.) The Path of Bone's readings (rules-qa 84.25).
pub static THE_PATH_OF_BLOOD: CardDef = CardDef {
    name: "Path of Blood, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Banu Haqim",
                discipline: "qui",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Chimerstry [chi] cost
/// Ravnos 1 fewer blood. Any minion can burn this card as a Ⓓ action that
/// inflicts 1 unpreventable environmental damage on acting vampires." (1
/// pool.) The Path of Bone's readings (rules-qa 84.25).
pub static THE_PATH_OF_PARADOX: CardDef = CardDef {
    name: "Path of Paradox, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Ravnos",
                discipline: "chi",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Add 2 blood to a ready Ravnos." Any Methuselah's, locked or not (D11,
/// D28).
pub static SVADHARMA: CardDef = CardDef {
    name: "Svadharma",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetClan("Ravnos"), Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BloodToTarget(2)],
        )
    }],
    ..CARD
};

/// "While you have the Edge, any vampire you control may add 2 blood from
/// the blood bank to a younger vampire in your uncontrolled region as a +1
/// stealth action. If that action is blocked, burn the Edge (before
/// combat, if any). Any Methuselah may burn the Edge during his or her
/// master phase to steal this card." The Edge burned on the block before
/// any other effect (ANK 20220116); the steal no master phase action, not
/// by its controller.
pub static POWERBASE_ZURICH: CardDef = CardDef {
    name: "Powerbase: Zürich",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[Requirement::Younger]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[
                    Requirement::ActorVampire,
                    Requirement::YouControlThisCard,
                    Requirement::HasEdge,
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::BloodToUncontrolledTarget(2),
                    Effect::BurnEdgeIfBlocked,
                ],
            )
        },
        mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::HasEdge, Requirement::OthersControlThisCard],
            &[Effect::BurnEdge, Effect::UserTakesThisCard],
        ),
    ],
    ..CARD
};

/// "Out-of-turn. Only usable after you move a Giovanni from your
/// uncontrolled region to your ready region during your influence phase.
/// Put this card on that Giovanni and add 1 blood to them. This Giovanni
/// gets +1 level of Potence [pot], +1 level of Fortitude [for], and +1
/// capacity" Spends the next master phase action (PIB 20150524); again on
/// one re-influenced (LSJ 20050720-1).
pub static PROXY_KISSED: CardDef = CardDef {
    name: "Proxy Kissed",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Giovanni"),
                Requirement::TargetEnteredSinceYourLastMinionPhase,
            ],
        ),
        ..mode_of(
            &[Window::InfluencedOut],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerDisciplineLevel("pot")),
                Effect::Layer(Modifier::BearerDisciplineLevel("for")),
                Effect::Layer(Modifier::HostCapacity(1)),
                Effect::BloodToTarget(1),
            ],
        )
    }],
    ..CARD
};

/// "Unique investment. Put this card in play with 2 blood. You can use a
/// master phase action to move 1 blood from this card to your pool or to a
/// ready Giovanni you control. After any Methuselah plays an investment
/// card, add 1 blood to this card. Burn this card if it has no blood." Its
/// blood as counters (Secret Horde's); its own play adds none.
pub static SWISS_CUT: CardDef = CardDef {
    name: "Swiss Cut",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(2)],
    )],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[
                Requirement::MasterPhaseActionLeft,
                Requirement::CountersAtLeast(1),
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::CounterToPool,
                Effect::BurnSelfWithoutCounters,
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetClan("Giovanni"),
                    Requirement::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[
                    Requirement::MasterPhaseActionLeft,
                    Requirement::CountersAtLeast(1),
                ],
                &[
                    Effect::SpendMasterPhaseAction,
                    Effect::CounterToTargetBlood,
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::InvestmentPlayed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// "Only one Tajdid can be played in a game. Until the end of the game, the
/// Blood Curse no longer prevents Banu Haqim from committing diablerie."
/// Across the table (D27); they stay blood cursed for any other reader.
pub static TAJDID: CardDef = CardDef {
    name: "Tajdid",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGame],
        &[Effect::LiftBloodCurse("Banu Haqim")],
    )],
    ..CARD
};

/// "Master. Trophy. The controller of this vampire gets +2 hand size. A
/// vampire may have no more than two Trophy: Libraries." No effect until
/// awarded; then its vampire's controller's (rulebook "Trophy").
pub static TROPHY_LIBRARY: CardDef = CardDef {
    name: "Trophy: Library",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::TrophyCap(2),
            Effect::Layer(Modifier::HandSize(2)),
        ],
    )],
    ..CARD
};

/// "Master. Trophy. Put 2 counters on this card. When the vampire with this
/// card announces an action, he or she may burn a counter from it to make
/// the action unblockable. Burn this card when it has no counters." The
/// counters as it enters play, played or awarded.
pub static TROPHY_NO_QUESTIONS: CardDef = CardDef {
    name: "Trophy: No Questions",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::EnterWithCounters(2),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[Requirement::ActorActing, Requirement::CountersAtLeast(1)],
            &[
                Effect::RemoveCounter(1),
                Effect::Unblockable,
                Effect::BurnSelfWithoutCounters,
            ],
        )
    }],
    ..CARD
};

/// "Master. Trophy. The vampire with this card gets +2 bleed. A vampire may
/// have only one Trophy: Revered."
pub static TROPHY_REVERED: CardDef = CardDef {
    name: "Trophy: Revered",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::TrophyCap(1),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 2,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Vicissitude [vic] cost
/// Tzimisce -1 blood. Minions can burn this card as a Ⓓ action that
/// inflicts 1 unpreventable environmental damage on acting vampires."
/// (Tzimisce; 1 pool.) The Path of Bone's reading (rules-qa 84.25): any
/// Methuselah's Tzimisce, the mode played using Vicissitude (38.4); an
/// ally burning it takes nothing.
pub static THE_PATH_OF_METAMORPHOSIS: CardDef = CardDef {
    name: "Path of Metamorphosis, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Tzimisce",
                discipline: "vic",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Obtenebration [obt] cost
/// Lasombra 1 fewer blood. Any minion can burn this card as a Ⓓ action that
/// inflicts 1 unpreventable environmental damage on acting vampires."
pub static THE_PATH_OF_NIGHT: CardDef = CardDef {
    name: "Path of Night, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Lasombra",
                discipline: "obt",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Cards that require Protean [pro]
/// cost Gangrel antitribu 1 less blood. Any minion may burn this card as a
/// Ⓓ action; if that minion is a vampire, he or she takes 1 unpreventable
/// damage when this card is burned."
pub static THE_PATH_OF_THE_FERAL_HEART: CardDef = CardDef {
    name: "Path of the Feral Heart, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Gangrel antitribu",
                discipline: "pro",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Master: unique location. You may lock this card and choose a Sabbat
/// vampire. Once during the current action, the chosen vampire may burn 1
/// blood to get +1 bleed." Only during a bleed, before resolution (ANK
/// 20231124, LSJ 19970718).
pub static PENTEX_LOVES_YOU: CardDef = CardDef {
    name: "Pentex(TM) Loves You!",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
                ],
            ),
            ..mode_of(
                &[Window::ActionDuring, Window::ReactionDuringAction],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::ChooseTargetForAction],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::ActingMinion,
                &[
                    Requirement::ActorChosenForThisAction,
                    Requirement::IsBleed,
                    Requirement::ActingVampire,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
                    Requirement::ActorBloodAtLeast(1),
                ],
                &[Effect::BurnActorBlood(1), bleed(1, false)],
            )
        },
    ],
    ..CARD
};

/// "Master: unique location. Put 5 blood on this card when it is played.
/// During each of your unlock phases, move 1 blood from this card to your
/// pool. Any Sabbat vampire controlled by another Methuselah may move all
/// the blood on the Powerbase to his or her controller's pool as a Ⓓ
/// action. Burn this card if it has no blood." The action requires a
/// Sabbat vampire (LSJ 20080604).
pub static POWERBASE_MEXICO_CITY: CardDef = CardDef {
    name: "Powerbase: Mexico City",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(5)],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::OthersControlThisCard,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DirectedAtSourceController,
            Effect::CountersToPool,
            Effect::BurnSource,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::CounterToPool, Effect::BurnSelfWithoutCounters],
    }],
    ..CARD
};

/// "Unique master. Requires a ready archbishop, priscus, cardinal or regent.
/// Put this card into play. When a Sabbat vampire you control is in combat
/// with another Sabbat vampire, you may lock this card before range is
/// determined to end combat. Any titled Sabbat vampire may call a
/// referendum to burn this card as a +1 stealth political action." The
/// action requires a titled Sabbat vampire (LSJ 20080604).
pub static PURCHASE_PACT: CardDef = CardDef {
    name: "Purchase Pact",
    modes: &[master_in_play(
        &[Requirement::ControlsReadyTitled(&[
            TitleClass::Archbishop,
            TitleClass::Priscus,
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::SectCombatWithYours(Sect::Sabbat),
            ],
            &[Effect::LockSelf, Effect::EndCombat],
        ),
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorTitleIn(&[TitleClass::Any]),
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&BURN_THIS_CARD),
            ],
        ),
    ],
    ..CARD
};

/// "Master. Search your crypt for a vampire. Show it to all players and
/// place it face down in your uncontrolled region. Shuffle afterward."
pub static RECRUITMENT: CardDef = CardDef {
    name: "Recruitment",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::CryptNotEmpty],
        &[Effect::CryptClanToUncontrolled {
            clan: None,
            blood: 0,
            younger: false,
            max_level: None,
            scarce: false,
            with: None,
        }],
    )],
    ..CARD
};

/// "Master. Move any amount of blood from one of your ready vampires to any
/// combination of your other ready vampires." One move at a time, each
/// recipient once (rules-qa 68.10); the excess over capacity to the bank
/// (rules-qa 57.7).
pub static SERMON_OF_CAINE: CardDef = CardDef {
    name: "Sermon of Caine",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadyVampires(2)],
            &[Effect::BloodMovesFromTarget],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play with X blood where X is the number
/// of Methuselahs in the game. You may use a master phase action to move 1
/// blood from this card to your pool. Burn this card if it has no
/// counters."
pub static SLAVE_AUCTION: CardDef = CardDef {
    name: "Slave Auction",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCountersPerMethuselah],
    )],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[
            Requirement::MasterPhaseActionLeft,
            Requirement::CountersAtLeast(1),
        ],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::CounterToPool,
            Effect::BurnSelfWithoutCounters,
        ],
    )],
    ..CARD
};

/// "Master: unique location. Lock this card and burn 1 blood from a ready
/// Tremere antitribu you control to search your library for a minion card
/// that requires Blood Sorcery [tha]. Show that card to all players and put
/// it in your hand. Discard down and shuffle afterward."
pub static SPIRIT_SUMMONING_CHAMBER: CardDef = CardDef {
    name: "Spirit Summoning Chamber",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::OwnReadyClanWithBlood("Tremere antitribu"),
            Requirement::LibraryAtLeast(1),
        ],
        &[
            Effect::LockSelf,
            Effect::OwnClanBurnsBlood("Tremere antitribu"),
            Effect::SearchLibraryToHand {
                filter: CardFilter::MinionCardRequiring("tha"),
                shown: true,
            },
        ],
    )],
    ..CARD
};

/// "Master. Put this card in play. Vampires do not get the normal +1
/// stealth when hunting. Any Methuselah may use a master phase action to
/// put 1 blood counter on this card from his or her pool. If the number of
/// counters on this card equals or exceeds the number of Methuselahs in the
/// game, burn this card." The rulebook hunt only (PIB 20120204).
pub static STRAINED_VITAE_SUPPLY: CardDef = CardDef {
    name: "Strained Vitae Supply",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::NoUsualHuntStealth),
            Effect::Layer(Modifier::BurnAtMethuselahCounters),
        ],
    )],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::MasterPhaseActionLeft],
        &[Effect::SpendMasterPhaseAction, Effect::PoolToCounter(1)],
    )],
    ..CARD
};

/// "Unique master. Put this card on a Gangrel antitribu you control. Damage
/// from this vampire's hand strikes is aggravated. Directed actions cost
/// this vampire an additional blood. This vampire's controller may use a
/// master phase action to burn this card."
pub static TALONS_OF_THE_DEAD: CardDef = CardDef {
    name: "Talons of the Dead",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Gangrel antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerAggravatedHands),
                Effect::Layer(Modifier::HostDirectedToll(1)),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[Requirement::MasterPhaseActionLeft],
        &[Effect::SpendMasterPhaseAction, Effect::BurnSelf],
    )],
    ..CARD
};

/// "Master. Requires a ready Sabbat vampire with a capacity above 4. Burn a
/// Sabbat vampire with a capacity below 4 that has been put into play since
/// your last turn (not usable on a vampire that has been contested)."
/// "Since your last turn": from its end, this turn included (LSJ 20020429).
pub static TOY_CHEST_TEST: CardDef = CardDef {
    name: "Toy Chest Test",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::TargetCapacityAtMost(3),
                Requirement::TargetEnteredSinceYourLastTurn,
                Requirement::TargetNeverContested,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadySectCapacityAtLeast(
                Sect::Sabbat,
                5,
            )],
            &[Effect::BurnTargetMinion],
        )
    }],
    ..CARD
};

/// "Master. Put this card into play. During your unlock phase, if you
/// control the Edge, you may lock this card to gain 1 pool."
pub static USING_THE_ADVANTAGE: CardDef = CardDef {
    name: "Using the Advantage",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::HasEdge],
        &[Effect::LockSelf, Effect::GainPool(1)],
    )],
    ..CARD
};

/// "Master. Investment. Put this card in play with 1 blood on it for each
/// Ventrue antitribu you control. You may use a master phase action to move
/// 1 blood from this card to your pool. Burn this card if it has no blood."
/// Its clan requirement leaves at least one Ventrue antitribu to count.
pub static VENTRUE_INVESTMENT: CardDef = CardDef {
    name: "Ventrue Investment",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwn {
                clans: &["Ventrue antitribu"],
                allies: &[],
            },
        ],
    )],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[
            Requirement::MasterPhaseActionLeft,
            Requirement::CountersAtLeast(1),
        ],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::CounterToPool,
            Effect::BurnSelfWithoutCounters,
        ],
    )],
    ..CARD
};

/// "Unique master. Put this card in play. Each Methuselah gets an additional
/// vote during each referendum. Alternatively, during a referendum, you may
/// play this card from your hand to your ash heap as an out-of-turn master
/// to gain 3 votes in that referendum." Canceled as played out of turn too
/// (LSJ 20031201).
pub static VOX_SENIS: CardDef = CardDef {
    name: "Vox Senis",
    out_of_turn: true,
    lines: &[0, 0, 0],
    modes: &[
        master_in_play(&[], &[Effect::PutInPlay]),
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn, Requirement::AnyPollingStep],
            &[Effect::PlayerVotes { n: 3, favor: true }],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn, Requirement::AnyPollingStep],
            &[Effect::PlayerVotes { n: 3, favor: false }],
        ),
    ],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerReferendumEachSeat),
            ..mode_of(
                &[Window::Referendum],
                Actor::Methuselah,
                &[Requirement::AnyPollingStep],
                &[Effect::MethuselahVotes { n: 1, favor: true }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerReferendumEachSeat),
            ..mode_of(
                &[Window::Referendum],
                Actor::Methuselah,
                &[Requirement::AnyPollingStep],
                &[Effect::MethuselahVotes { n: 1, favor: false }],
            )
        },
    ],
    ..CARD
};

/// "Unique location. During your discard phase, you can lock this location
/// to move a card from your ash heap to the bottom of your library." A
/// library card only (LSJ 20041201); an empty library draws it at once
/// (ANK 20211201).
pub static WASTE_MANAGEMENT_OPERATION: CardDef = CardDef {
    name: "Waste Management Operation",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        terms: Some(Terms::AshCard),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::OwnAshNotEmpty],
            &[Effect::LockSelf, Effect::AshCardToLibraryBottom],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on any vampire with a capacity below 8 who
/// was moved to the ready region in any Methuselah's influence phase since
/// your last turn. This vampire gets -1 stealth. This vampire can burn this
/// card as a Ⓓ action." "Since your last turn": from its end to now (LSJ
/// 20020429).
pub static NEW_IN_TOWN: CardDef = CardDef {
    name: "New in Town",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtMost(7),
                Requirement::TargetInfluencedSinceYourLastTurn,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    abilities: &[burn_this_by(&[Requirement::ActorIsHost])],
    ..CARD
};

/// "Master: unique location. Hunting ground. During your unlock phase, you
/// may move 1 blood from the blood bank to a ready Guruhi you control. Not
/// usable to move a blood to a Guruhi with no blood. A vampire can gain
/// blood from only one hunting ground card each turn." (1 pool; Guruhi.)
pub static PALACE_HUNTING_GROUND: CardDef = CardDef {
    name: "Palace Hunting Ground",
    modes: &[LOCATION],
    abilities: &[hunting_ground_pick!(
        1,
        &[
            Requirement::TargetVampire,
            Requirement::Controlled,
            Requirement::ActorReady,
            Requirement::TargetClan("Guruhi"),
            Requirement::NotHuntingGroundFed,
            Requirement::BloodAtLeast(1),
        ]
    )],
    ..CARD
};

/// "Unique location. You can lock this card to give a Daughter of Cacophony
/// you control +1 stealth. You can lock this card and a Daughter of
/// Cacophony you control to give a minion +1 stealth." (2 pool; Daughter of
/// Cacophony; burn option.) To the acting minion, any Methuselah's for the
/// second, when stealth is needed (rules-qa 3.2).
pub static PARIS_OPERA_HOUSE: CardDef = CardDef {
    name: "Paris Opera House",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OtherActingControlled,
                Requirement::ActingClan("Daughter of Cacophony"),
                Requirement::StealthNeeded,
            ],
            &[Effect::LockSelf, Effect::AddStealth(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::TargetClan("Daughter of Cacophony"),
                    Requirement::TargetUnlocked,
                ],
            ),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::StealthNeeded],
                &[Effect::LockSelf, Effect::LockTarget, Effect::AddStealth(1)],
            )
        },
    ],
    ..CARD
};

/// "Out-of-turn. Path. Only usable after you move a Salubri from your
/// uncontrolled region to your ready region during your influence phase.
/// Put this card on that Salubri. If you burned 3 or more pool for the
/// scarce penalty for this vampire, you gain 3 pool. Cards requiring Obeah
/// [obe] cost this Salubri -1 blood. Minions can burn this card as a Ⓓ
/// action. A vampire can have only one path." (1 pool; Salubri.) Spends the
/// next master phase action (Proxy Kissed, PIB 20150524); `TargetFollowsNoPath`
/// bars a second copy in the same influence phase (`Modifier::PathCard` bars a
/// Sabbat path after it).
pub static THE_PATH_OF_TEARS: CardDef = CardDef {
    name: "Path of Tears, The",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Salubri"),
                Requirement::TargetEnteredSinceYourLastMinionPhase,
                Requirement::TargetFollowsNoPath,
            ],
        ),
        ..mode_of(
            &[Window::InfluencedOut],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::GainPoolIfTargetScarcePaid { min: 3, n: 3 },
                Effect::Layer(Modifier::HostDisciplineBloodOff {
                    discipline: "obe",
                    n: 1,
                    who: Bearer::Clan("Salubri"),
                }),
                Effect::Layer(Modifier::PathCard),
            ],
        )
    }],
    abilities: &[burn_this_by(&[])],
    ..CARD
};

// "Master: unique location. Hunting ground. During your unlock phase, you
// may move 1 blood from the blood bank to a ready vampire you control. A
// vampire can gain blood from only one hunting ground card each turn." (2
// pool; Ishtarri.)
hunting_ground!(PORT_HUNTING_GROUND, "Port Hunting Ground");

/// "Master: unique location. Requires a ready Laibon. Lock this location to
/// reduce the cost of a card you play by 1 pool (this location is not locked
/// if that card is canceled as it is played). Any Laibon may steal this
/// location for his or her controller as a Ⓓ action." Minion cards too (ANK
/// 20221102), pool only (advanced rules §1.7.3); The Line's timing (ANK
/// 20230620, LSJ 20090705; rules-qa 36.1, 36.5); the steal requires a
/// Laibon (LSJ 20080604).
pub static POWERBASE_TSHWANE: CardDef = CardDef {
    name: "Powerbase: Tshwane",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Laibon])],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CostSource(CostSource::LockPool(1))),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OwnActionCardCosts(CostSource::LockPool(1)),
            ],
            &[Effect::LockSelf, Effect::ReduceActionCost(1)],
        ),
        steal_this(&[Requirement::ActorSectIn(&[Sect::Laibon])]),
    ],
    ..CARD
};

/// "Unique master. Put this card on a Samedi you control. The Samedi with
/// this card can heal 2 non-aggravated damage for each blood counter he or
/// she burns." (1 pool; Samedi; burn option.) Every mend of its normal
/// damage, at that rate, while a Samedi (rules-qa 9.1).
pub static REGENERATIVE_BLOOD: CardDef = CardDef {
    name: "Regenerative Blood",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetClan("Samedi"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostHealsPerBlood {
                    n: 2,
                    who: Bearer::Clan("Samedi"),
                }),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a ready minion you control. If this minion is
/// the target of a directed action while he or she is ready, you may burn
/// this card to make the action fail. A minion can have only one Secret
/// Passage." The action resolved, failed, not blocked (ANK 20211015, ANK
/// 20221205, LSJ 20070219); not during a block attempt nor after a
/// successful block (ANK 20260316, LSJ 20041022).
pub static SECRET_PASSAGE: CardDef = CardDef {
    name: "Secret Passage",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetWithout(Holding::Named("Secret Passage")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Controller,
        &[
            Requirement::ActionTargetsHost,
            Requirement::HostReady,
            Requirement::NoBlockAttempt,
        ],
        &[Effect::BurnSelf, Effect::ActionFails],
    )],
    ..CARD
};

/// "Master: location. Lock to burn two cards from the top of your prey's
/// library." (1 pool; Harbinger of Skulls.) Any time (rules-qa 7.7).
pub static THE_SLAUGHTERHOUSE: CardDef = CardDef {
    name: "Slaughterhouse, The",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[Effect::LockSelf, Effect::BurnPreyLibraryTop(2)],
    )],
    ..CARD
};

/// "Master. Requires a ready Laibon. Choose a Laibon you control. If this
/// Laibon was moved to your ready region during your last influence phase,
/// then for every two capacity above 4 this Laibon has, you may move one Aye
/// and one Orun from your hand or library to this Laibon. Otherwise, you may
/// move one Aye or one Orun from your hand or library to this Laibon.
/// Shuffle afterward." In pairs (LSJ 20051127); moved, not played; a hand
/// card replaced.
pub static STATIC_VIRTUE: CardDef = CardDef {
    name: "Static Virtue",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetSect(Sect::Laibon),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadySect(&[Sect::Laibon])],
            &[Effect::FetchHeldOntoTarget(ORUN_AND_AYE)],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Only usable during the referendum of a political
/// action. Not usable on a referendum that is automatically passing. The
/// referendum fails. Each Methuselah may play only one Vox Domini each
/// game." Never on its player's own turn (rulebook "Out-of-turn"), a
/// canceled play counted; an automatic pass opens no polling step.
pub static VOX_DOMINI: CardDef = CardDef {
    name: "Vox Domini",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::PollingStep,
            Requirement::NotPlayedThisGameBySeat,
        ],
        &[Effect::FailReferendum],
    )],
    ..CARD
};

/// "Master: unique location. Hunting ground. Lock during your master phase
/// to move a blood from the blood bank to this card. Lock during your
/// unlock phase to move 1 blood from this card to your pool or to a ready
/// vampire you control. A vampire can gain blood from only one hunting
/// ground card each turn." (3 pool.) No master phase action spent; a move
/// from an empty card a legal no-op, the vampire fed (rules-qa 6.5).
pub static THREESTAR_CAB_COMPANY: CardDef = CardDef {
    name: "Threestar Cab Company",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::CounterToPool],
        ),
        ModeDef {
            target: target(TargetKind::Minion, HUNTING_GROUND_PICK),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[
                    Effect::LockSelf,
                    Effect::CountersToTargetBloodFed { all: false },
                ],
            )
        },
    ],
    ..CARD
};

/// "Master. Trophy. The vampire with this card gets +2 stealth when
/// attempting diablerie. Blood hunts cannot be called against this vampire.
/// If this vampire successfully diablerizes another vampire, burn this card
/// at the end of the action." Awarded for a Red List victim, it bars that
/// blood hunt, every copy burned at the action's end (LSJ 20050222);
/// Abactor's blood hunt too (LSJ 20091026).
pub static TROPHY_DIABLERIE: CardDef = CardDef {
    name: "Trophy: Diablerie",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 2,
                during: &[ActionKind::Diablerie],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::NoBloodHuntOnHost),
            Effect::Layer(Modifier::BurnsAfterBearerDiablerizes),
        ],
    )],
    ..CARD
};

/// "Master. Trophy. The vampire with this card has +1 intercept. Once each
/// action, this vampire can burn 1 blood to unlock and attempt to block."
/// As Eternal Vigilance's: one already attempting included (ANK
/// 20181122-2), not one that cannot attempt to block (LSJ 20010714-2), the
/// prey, predator and target restrictions kept (ANK 20180623), the attempt
/// standing if the unlock leaves no target (LSJ 20090514); its controller
/// uses it (ANK 20210309-3).
pub static TROPHY_DOMAIN: CardDef = CardDef {
    name: "Trophy: Domain",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::Trophy, BEARER_INTERCEPT],
    )],
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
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
    ..CARD
};

/// "Master. Trophy. Hunting ground. During your unlock phase, the vampire
/// with this card gains 2 blood from the blood bank. A vampire can gain
/// blood from only one hunting ground card each turn." A non-derivative
/// hunting ground even unawarded (ANK 20170430, LSJ 20080610); torpid too
/// (D25); fed already, nothing (rules-qa 6.5).
pub static TROPHY_HUNTING_GROUND: CardDef = CardDef {
    name: "Trophy: Hunting Ground",
    modes: &[master_in_play(&[], &[Effect::PutInPlay, Effect::Trophy])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostHuntingGroundBlood(2)],
    }],
    ..CARD
};

/// "Master. Trophy. While the vampire with this card is ready, he or she
/// cannot be the target of other Methuselahs' actions." Torpid, targetable;
/// the cards on it stay targetable (as Secure Haven, TOM 19951208-1).
pub static TROPHY_SAFE_PASSAGE: CardDef = CardDef {
    name: "Trophy: Safe Passage",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::Layer(Modifier::UntargetableByOthersWhileReady),
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Cancel an event card as it is played (no cost is
/// paid). Put this card in play. During your master phase, you get one
/// additional master phase action. During your discard phase, you get one
/// fewer discard phase action, and this card is burned." (1 pool.) Another
/// Methuselah's event (rulebook "Out-of-turn"); the canceled event still
/// played (ANK 20190104), a held replacement released (LSJ 20080630).
pub static NOT_TO_BE: CardDef = CardDef {
    name: "Not to Be",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::PlayedCardType(CardType::Event),
            Requirement::PlayedByOtherSeat,
        ],
        &[
            Effect::CancelPlayed { refund: true },
            Effect::PutInPlay,
            Effect::Layer(Modifier::ControllerMasterPhaseActions(1)),
            Effect::Layer(Modifier::ControllerDiscardPhaseActions(-1)),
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

/// "Unique location. Put pool you burn to unlock infernal minions you
/// control using the infernal trait on this card. During an action, you
/// can burn X counters from this card to reduce a bleed against you by X.
/// During your predator's discard phase, burn all the counters from this
/// card." (Baali.) The trait's unlock only (LSJ 20050228-2), the pool still
/// paid; the reduction once a bleed (rules-qa 63.14).
pub static RUINS_OF_CHARIZEL: CardDef = CardDef {
    name: "Ruins of Charizel",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CollectsInfernalUnlockPool),
            Effect::Layer(Modifier::CountersBurnedInPredatorsDiscardPhase),
        ],
    )],
    abilities: &[ModeDef {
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
    }],
    ..CARD
};

/// "Put this card on a prince who has successfully bled you since your
/// last turn. Each time this prince unlocks, they take 1 unpreventable
/// environmental damage. This prince can burn this card as a Ⓓ action." (1
/// pool; Ravnos.) Any unlock, while a prince (LSJ 19980209); nothing on an
/// empty torpid one (TOM 19960423); "since your last turn" (LSJ 20020429); the
/// action requires the prince (LSJ 20080604).
pub static THE_TREATMENT: CardDef = CardDef {
    name: "Treatment, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetTitleIn(&[TitleClass::Prince]),
                Requirement::TargetBledSinceYourLastTurn {
                    min: 1,
                    against_you: true,
                },
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDamagedOnUnlock {
                    n: 1,
                    title: TitleClass::Prince,
                }),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ActorTitleIn(&[TitleClass::Prince])],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Master. Trophy. When this card enters play, choose a clan. Vampires of
/// the chosen clan cannot block the vampire with this card." Chosen as it
/// enters play, played or awarded (D1); any Methuselah's vampires of that
/// exact clan.
pub static TROPHY_CLAN_RESPECT: CardDef = CardDef {
    name: "Trophy: Clan Respect",
    modes: &[ModeDef {
        terms: Some(Terms::Clan),
        ..master_in_play(
            &[],
            &[
                Effect::PutInPlay,
                Effect::Trophy,
                Effect::Layer(Modifier::ChosenClanCannotBlockBearer),
            ],
        )
    }],
    ..CARD
};

/// "Master. Trophy. When this card enters play, choose a Discipline. The
/// vampire with this card has the chosen Discipline at the superior level."
/// Chosen as it enters play, played or awarded; no capacity with it (as
/// The Sargon Fragment).
pub static TROPHY_DISCIPLINE: CardDef = CardDef {
    name: "Trophy: Discipline",
    modes: &[ModeDef {
        terms: Some(Terms::Discipline),
        ..master_in_play(
            &[],
            &[
                Effect::PutInPlay,
                Effect::Trophy,
                Effect::Layer(Modifier::BearerChosenSuperiorDiscipline),
            ],
        )
    }],
    ..CARD
};

const PROGENY_BORN: crate::state::Born = crate::state::Born {
    capacity: 2,
    disciplines: &[],
    blood_cursed: false,
    unique: false,
};

/// "Master. Trophy. If this card would be moved to a non-sterile vampire,
/// that vampire's controller takes control of it instead, and it becomes a
/// non-unique vampire of the same clan and sect as that vampire with 2
/// capacity. He or she may go through his or her library (shuffle
/// afterward), ash heap or hand to find a Discipline card for this new
/// vampire. Move 2 blood from the blood bank to this new vampire." No
/// vampire in the ash heap (LSJ 20020115); banished, still a vampire (RTR
/// 19990712); to the crypt, burned instead (LSJ 20041201-2).
pub static TROPHY_PROGENY: CardDef = CardDef {
    name: "Trophy: Progeny",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::AwardBecomesVampire {
                born: &PROGENY_BORN,
                bank_blood: 2,
            },
        ],
    )],
    ..CARD
};

/// "Master. Trophy. During your unlock phase, if this card is on a vampire,
/// you may search your library (shuffle afterward) or hand for a retainer.
/// This vampire employs that retainer (he or she must meet the
/// requirements, if any). Pay the cost as normal. This is not an action."
/// The version its player's choice among those its Disciplines meet
/// (rules-qa 125.17); requirements not an action's (LSJ 20100725); no
/// employ action spent (LSJ 20080815); no action's reduction (LSJ
/// 20090115-1), others yes (ANK 20230824).
pub static TROPHY_RETAINERS: CardDef = CardDef {
    name: "Trophy: Retainers",
    modes: &[master_in_play(&[], &[Effect::PutInPlay, Effect::Trophy])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[],
        &[Effect::SearchEmploy {
            filter: CardFilter::Type(CardType::Retainer),
            extra_life: 0,
            off: 0,
            hand: true,
        }],
    )],
    ..CARD
};

/// "Master. Trophy. When this card is placed on a vampire, put five counters
/// on it. The vampire with this card can use these counters to pay some or
/// all of the blood or pool cost of equipment. Burn this card when the last
/// counter is removed." The counters at the award, not a master phase
/// entry; its vampire's equipment, announced with it (as Ravnos Cache's,
/// rules-qa 121.1).
pub static TROPHY_WEALTH: CardDef = CardDef {
    name: "Trophy: Wealth",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Trophy,
            Effect::CountersWhenAwarded(5),
            Effect::Layer(Modifier::CostSource(CostSource::BearerEquip)),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::XCounters),
        ..mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::CountersAtLeast(1),
                Requirement::OwnActionCardCosts(CostSource::BearerEquip),
            ],
            &[
                Effect::PayActionWithCountersX,
                Effect::BurnSelfWithoutCounters,
            ],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Play on a minion targeted by a directed action to
/// give that minion +1 intercept. Alternatively, play on a minion in
/// combat. That minion gets an optional strike: dodge this round." Any
/// Methuselah's minion; the intercept while its block needs it (D15); the
/// dodge one strike this round.
pub static WARNING_SIRENS: CardDef = CardDef {
    name: "Warning Sirens",
    out_of_turn: true,
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetIsActionTargetNeedingIntercept],
            ),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Methuselah,
                &[Requirement::NotOwnTurn],
                &[Effect::TargetInterceptThisAction(1)],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetCombatant]),
            ..mode_of(
                &[Window::CombatUntimed],
                Actor::Methuselah,
                &[Requirement::NotOwnTurn],
                &[Effect::TargetRoundStrikeOnce(StrikeKind::Dodge)],
            )
        },
    ],
    ..CARD
};

/// "Unique master. Put this card in play. When a minion controlled by another
/// Methuselah is burned, you may lock this card to search your library
/// (shuffle afterward), ash heap or hand for a Master: Discipline card. Move 1
/// blood from the blood bank and that card to a ready vampire you control."
/// No card its vampire has at superior (LSJ 20031209); the blood moved even
/// if the search fails (LSJ 20031209).
pub static PATH_OF_DEATH_AND_THE_SOUL: CardDef = CardDef {
    name: "Path of Death and the Soul",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::MinionBurned,
        scope: RiderScope::Others,
        requires: &[],
        effects: &[Effect::MayLockForDisciplineSearch { blood: 1 }],
    }],
    ..CARD
};

/// "Unique. Put this card in play. During your master phase, you can burn 1
/// pool to unlock all infernal minions you control. Minions can burn this card
/// as a Ⓓ action that inflicts 1 unpreventable environmental damage on acting
/// vampires." Not the infernal unlock (LSJ 20050228-2); offered with a locked
/// infernal minion only (rules-qa 48.7).
pub static PATH_OF_EVIL_REVELATIONS: CardDef = CardDef {
    name: "Path of Evil Revelations",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[
                Requirement::PoolAtLeast(1),
                Requirement::ControlsLockedInfernal,
            ],
            &[Effect::PayPool(1), Effect::UnlockControlledInfernal],
        ),
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
                Effect::ActingVampireTakesDamage(1),
            ],
            ..burn_this_by(&[])
        },
    ],
    ..CARD
};

/// The steal of a card in play by the referendum it grants (Powerbase:
/// Berlin).
static STEAL_THIS_CARD: ReferendumDef = ReferendumDef {
    effect: RefEffect::StealSource,
    ..BURN_THIS_CARD
};

/// "Master: unique location. You may use a master phase action to move 1 blood
/// from the blood bank to this card. Any Ventrue you control may move 1 blood
/// to this card as a +1 stealth action. You may lock this card and burn X
/// blood from it to give a Ventrue attempting to block a political action +X
/// intercept. Any vampire can call a referendum to steal this card for his or
/// her controller as a +1 stealth political action." The move's blood the
/// Ventrue's (LSJ 19970414), an action requiring Ventrue (LSJ 20080604); the
/// two actions not cross-restrictive (LSJ 20100909).
pub static POWERBASE_BERLIN: CardDef = CardDef {
    name: "Powerbase: Berlin",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorClan("Ventrue"),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorBloodToSourceCard(1),
            ],
        ),
        ModeDef {
            terms: Some(Terms::XCounters),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::CountersAtLeast(1),
                    Requirement::IsPolitical,
                    Requirement::AnyAttemptNeedsIntercept,
                    Requirement::AttemptingClan("Ventrue"),
                ],
                &[
                    Effect::LockSelf,
                    Effect::RemoveCountersX,
                    Effect::AttemptingInterceptX,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&STEAL_THIS_CARD),
            ],
        ),
    ],
    ..CARD
};

/// "Master: unique location. During your unlock phase, you may move up to 3
/// pool to this card and add 1 blood from the blood bank for each pool you
/// move, or you may move 2 blood from this card to your pool. A vampire
/// controlled by another Methuselah may move all the blood on this card to his
/// or her controller's pool as a Ⓓ action." One of the two each unlock phase
/// (rules-qa 6.6, Powerbase: Chicago).
pub static POWERBASE_WASHINGTON_DC: CardDef = CardDef {
    name: "Powerbase: Washington, D.C.",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            terms: Some(Terms::XPoolUpTo(3)),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::PayPoolX, Effect::AddCountersPerX(2)],
            )
        },
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[Effect::CounterToPool, Effect::CounterToPool],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::CountersToPool,
            ],
        ),
    ],
    ..CARD
};

/// An investment paying 1 counter to its controller's pool per master phase
/// action, burned once empty.
const INVESTMENT_PAYOUT: ModeDef = mode_of(
    &[Window::MasterPhase],
    Actor::Controller,
    &[
        Requirement::MasterPhaseActionLeft,
        Requirement::CountersAtLeast(1),
    ],
    &[
        Effect::SpendMasterPhaseAction,
        Effect::CounterToPool,
        Effect::BurnSelfWithoutCounters,
    ],
);

/// "Master. Investment. Put this card in play and move 5 blood from the blood
/// bank to this card. You may use a master phase action to move 1 blood from
/// this card to your pool. Burn this card when all blood has been removed."
pub static PROTRACTED_INVESTMENT: CardDef = CardDef {
    name: "Protracted Investment",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(5)],
    )],
    abilities: &[INVESTMENT_PAYOUT],
    ..CARD
};

/// "Master. Investment. Put this card in play and move 3 blood from the blood
/// bank to this card. You may use a master phase action to move 1 blood from
/// this card to your blood pool. Burn this card when the last blood counter on
/// it is removed."
pub static SHORT_TERM_INVESTMENT: CardDef = CardDef {
    name: "Short-Term Investment",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(3)],
    )],
    abilities: &[INVESTMENT_PAYOUT],
    ..CARD
};

/// "Master. Put this card on a Black Hand vampire. This vampire can lock any
/// card (including a minion) as a +1 stealth Ⓓ action. A vampire can have
/// only one Remover." An ally's own card is the ally, locked as a minion.
pub static REMOVER: CardDef = CardDef {
    name: "Remover",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetBlackHand,
                Requirement::TargetWithout(Holding::Named("Remover")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::LockTarget,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[Requirement::TargetCardNot(CardFilter::Type(CardType::Ally))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::LockTargetCard,
            ],
        ),
    ],
    ..CARD
};

/// "Master: archetype. Put this card on a Sabbat vampire you control. Once per
/// turn, when this vampire remains ready and burns a minion in combat or sends
/// a vampire to torpor in combat, he or she gains 1 blood from the blood bank.
/// A vampire can have only one archetype."
pub static SOCIOPATH: CardDef = CardDef {
    name: "Sociopath",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[Requirement::OncePerTurn],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master: unique location. During your unlock phase, you may move 1 blood
/// from a ready Nosferatu you control to this card. If a minion you control
/// blocks a bleed against you, you may lock this card during the second round
/// of the resulting combat to inflict 1 damage to the acting minion for each
/// blood on the Spawning Pool. This damage cannot be prevented."
pub static THE_SPAWNING_POOL: CardDef = CardDef {
    name: "Spawning Pool, The",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetClan("Nosferatu"),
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
        mode_of(
            &[Window::CombatUntimed],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::IsBleed,
                Requirement::DirectedAtYou,
                Requirement::BlockerYours,
                Requirement::BlockCombatRound(2),
            ],
            &[Effect::LockSelf, Effect::DamageActingNowPerCounter],
        ),
    ],
    ..CARD
};

/// "Master: unique location. Lock this card during your master phase to look
/// at the top three cards in your prey's library."
pub static STEAM_TUNNELS: CardDef = CardDef {
    name: "Steam Tunnels",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::LookedLibraryNotEmpty(LibraryOf::Prey),
        ],
        &[
            Effect::LockSelf,
            Effect::LookAtLibraryTop {
                of: LibraryOf::Prey,
                n: 3,
            },
        ],
    )],
    ..CARD
};

/// "Master. Burn a location."
pub static UNNATURAL_DISASTER: CardDef = CardDef {
    name: "Unnatural Disaster",
    modes: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[Requirement::TargetCard(CardFilter::Location)],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BurnTargetCard],
        )
    }],
    ..CARD
};

/// "Master. Put this card in play. Each ready Ventrue gets an additional vote
/// during political actions. This card may be burned by any minion as a Ⓓ
/// action; Brujah get +1 stealth when attempting that action." Not in a blood
/// hunt (advanced rules §3.7.8: not a political action).
pub static VENTRUE_DIRECTORATE_ASSEMBLY: CardDef = CardDef {
    name: "Ventrue Directorate Assembly",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Ventrue",
                stat: Stat::Votes,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[ActionKind::Political],
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::StealthForClan {
                clan: "Brujah",
                n: 1,
            },
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Master: watchtower. Requires a ready Seraph. Put this card in play. You
/// may use a master phase action to draw three cards (discard down to your
/// hand size afterward). Burn this card if another watchtower enters play."
/// A short library draws what it holds (LSJ 20060620).
pub static WATCHTOWER_CHOSEN_ARE_CALLED: CardDef = CardDef {
    name: "Watchtower: Chosen are Called",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySeraph],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[Requirement::MasterPhaseActionLeft],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::DrawThenDiscardDown(3),
        ],
    )],
    riders: &[Rider {
        hook: Hook::LabelEntersPlay(Label::Watchtower),
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Unique location. +1 hand size. During your unlock phase, a ready Black
/// Hand vampire you control can gain 1 blood. Any Banu Haqim can burn this
/// card as a Ⓓ action that costs 1 pool." The burn an action requiring Banu
/// Haqim (LSJ 20080604).
pub static WEEPING_STONE: CardDef = CardDef {
    name: "Weeping Stone",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::HandSize(1))],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetBlackHand,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::BloodToTarget(1)],
            )
        },
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::PayPool(1),
                Effect::BurnSource,
            ],
            ..burn_this_by(&[Requirement::ActorClan("Banu Haqim")])
        },
    ],
    ..CARD
};

/// "Unique. Put this card in play. Cards requiring Serpentis [ser] cost
/// Ministries 1 fewer blood. Any minion can burn this card as a Ⓓ action
/// that inflicts 1 unpreventable environmental damage on acting vampires."
/// (1 pool.) The Path of Bone's readings (rules-qa 84.25).
pub static THE_PATH_OF_TYPHON: CardDef = CardDef {
    name: "Path of Typhon, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineBloodOff {
                clan: "Ministry",
                discipline: "ser",
                n: 1,
                slave: false,
            }),
        ],
    )],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::ActingVampireTakesDamage(1),
        ],
        ..burn_this_by(&[])
    }],
    ..CARD
};

/// "Master. Search your crypt for a scarce vampire. Show the card to all
/// players and place it face-down in your uncontrolled region." (1 pool.)
/// The printed trait; the crypt shuffled after (LSJ 20020304-1).
pub static THE_STRANGER_AMONG_US: CardDef = CardDef {
    name: "Stranger Among Us, The",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::CryptNotEmpty],
        &[Effect::CryptClanToUncontrolled {
            clan: None,
            blood: 0,
            younger: false,
            max_level: None,
            scarce: true,
            with: None,
        }],
    )],
    ..CARD
};

/// "Unique location. Lock after resolution of a successful action requiring
/// Necromancy [nec] to gain 1 pool." (2 pool.) Anyone's action; one a card
/// requiring Necromancy grants counts (LSJ 20080604).
pub static TOWER_OF_LONDON: CardDef = CardDef {
    name: "Tower of London",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::ActionSuccessful,
            Requirement::ActionRequiresDiscipline("nec"),
        ],
        &[Effect::LockSelf, Effect::GainPool(1)],
    )],
    ..CARD
};

/// "Unique location. You can use a master phase action to add 1 counter to
/// this card. Any Giovanni you control can move up to 2 blood from
/// themselves to this card as a +1 stealth action. Lock and burn X counters
/// from this card during the polling step of a political action to get +X
/// votes. Any minion can burn all counters from this card as a Ⓓ action."
/// The blood moved chosen as it resolves, 0 to 2 (Cold Amber's Hold,
/// rules-qa 111.13); the two actions not cross-restrictive (LSJ 20100909);
/// the burn offered with no counter (rules-qa 73.3), directed at the
/// controller when another's minion takes it (rules-qa 6.8).
pub static POWERBASE_ROME: CardDef = CardDef {
    name: "Powerbase: Rome",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::YouControlThisCard,
                Requirement::ActorClan("Giovanni"),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorBloodToSourceCardUpTo {
                    least: 0,
                    max: 2,
                    burn_at: None,
                },
            ],
        ),
        ModeDef {
            terms: Some(Terms::XCounters),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::CardUnlocked,
                    Requirement::YouControlThisCard,
                    Requirement::CountersAtLeast(1),
                ],
                &[
                    Effect::LockSelf,
                    Effect::RemoveCountersX,
                    Effect::MethuselahVotesX {
                        per: 1,
                        favor: true,
                    },
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XCounters),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::PollingStep,
                    Requirement::CardUnlocked,
                    Requirement::YouControlThisCard,
                    Requirement::CountersAtLeast(1),
                ],
                &[
                    Effect::LockSelf,
                    Effect::RemoveCountersX,
                    Effect::MethuselahVotesX {
                        per: 1,
                        favor: false,
                    },
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::RemoveAllSourceCounters,
            ],
        ),
    ],
    ..CARD
};

/// "Unique. Put this card in play. If your prey gains 1 or more pool during
/// their master phase, you can gain 1 pool. Any minion can burn this card
/// as a Ⓓ action; titled vampires get -1 stealth during that action." Once
/// per prey's master phase ("during", rules-digest D7), a gain the prey's
/// card then contests included (LSJ 20010128).
pub static THE_REALM_OF_THE_BLACK_SUN: CardDef = CardDef {
    name: "Realm of the Black Sun, The",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::StealthForTitled(-1),
        ],
        ..burn_this_by(&[])
    }],
    riders: &[Rider {
        hook: Hook::PreyGainsPoolInMasterPhase,
        scope: RiderScope::Prey,
        requires: &[],
        effects: &[Effect::MayGainPool(1)],
    }],
    ..CARD
};

/// "Unique. Put this card on a non-infernal mortal ally you control, or
/// burn 2 pool to put this card on a non-infernal minion you control. This
/// minion cannot be the target of directed actions requiring Dominate
/// [dom] or Presence [pre]. In combat, damage this minion inflicts on
/// infernal minions is aggravated. Infernal minions cannot block or strike
/// against this minion. Burn this card if this minion becomes infernal."
/// (1 pool.) Its damage in combat, Alejandro Aguirre's included (ANK
/// 20210620), not after it (advanced rules §4.4.3); "infernal" read live.
pub static TRUE_FAITH: CardDef = CardDef {
    name: "True Faith",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(&[Label::Mortal]),
                    Requirement::TargetNotInfernal,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[
                    Effect::PutOnTarget,
                    Effect::Layer(Modifier::ImmuneToDirectedActions(&["dom", "pre"])),
                    Effect::Layer(Modifier::BearerDamageAggravatedOnInfernal),
                    Effect::Layer(Modifier::InfernalCannotBlockOrStrikeBearer),
                    Effect::Layer(Modifier::NonInfernalBound),
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetNotInfernal],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[Requirement::PoolAtLeast(3)],
                &[
                    Effect::PlayerBurnsPool(2),
                    Effect::PutOnTarget,
                    Effect::Layer(Modifier::ImmuneToDirectedActions(&["dom", "pre"])),
                    Effect::Layer(Modifier::BearerDamageAggravatedOnInfernal),
                    Effect::Layer(Modifier::InfernalCannotBlockOrStrikeBearer),
                    Effect::Layer(Modifier::NonInfernalBound),
                ],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

/// "Master: unique location. When this card is played or the controller of
/// this card changes, the controller chooses a vampire in his or her
/// uncontrolled region. For each blood counter you transfer to the chosen
/// vampire during your influence phase, move one counter from the blood
/// bank to the Tomb. At the end of your influence phase, if the total
/// number of counters on the chosen vampire and on the Tomb equals or
/// exceeds that vampire's capacity, you may move the vampire to the ready
/// region. Burn this card (and the counters on it) when this vampire leaves
/// the uncontrolled region." (3 pool.) Only a transfer to the chosen
/// vampire counts, a card's blood not (the 1999 text; LSJ 20030312 "Card
/// text is correct", over LSJ 19970814 and TOM 19960618); the
/// Tomb's counters never go on the vampire (LSJ 20040419, LSJ 20040518);
/// the move in the phase's end part (RT 20080809).
pub static TOMB_OF_RAMESES_III: CardDef = CardDef {
    name: "Tomb of Rameses III",
    modes: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutInPlay,
                Effect::ChooseUncontrolledTarget,
                Effect::RechoosesOnControlChange,
                Effect::Layer(Modifier::CounterPerOwnTransfer),
                Effect::Layer(Modifier::ChosenUncontrolledBound),
            ],
        )
    }],
    ..CARD
};

/// "You may use a master phase action to look at one vampire in another
/// Methuselah's uncontrolled region. Any minion who is not Toreador may
/// burn Nosferatu Hosting as a Ⓓ action." (1 pool; Nosferatu.) As often
/// as master phase actions last; the exact clan bars the burn.
pub static NOSFERATU_HOSTING: CardDef = CardDef {
    name: "Nosferatu Hosting",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Seat, &[Requirement::NotSelf]),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::MasterPhaseActionLeft],
                &[
                    Effect::SpendMasterPhaseAction,
                    Effect::LookAtTargetSeatUncontrolled,
                ],
            )
        },
        ModeDef {
            requires: &[Requirement::ActorNotClan("Toreador")],
            ..BURN_ACTION
        },
    ],
    ..CARD
};

/// "Put this card on an Banu Haqim controlled by another Methuselah. That
/// Banu Haqim cannot attempt to bleed you. This card can be burned by
/// another Banu Haqim as a Ⓓ action." No redirection to its player either
/// (Minor Boon's, PIB 20130711); the burn an action requiring a Banu Haqim
/// (LSJ 20080604).
pub static OATH_OF_LOYALTY: CardDef = CardDef {
    name: "Oath of Loyalty",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Banu Haqim"),
                Requirement::NotControlled,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostCannotBleed),
            ],
        )
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorClan("Banu Haqim"), Requirement::NotHost],
        ..BURN_ACTION
    }],
    ..CARD
};

/// "Put this card on a ready Toreador antitribu. The vampire with this
/// card does not unlock as normal. During his or her controller's unlock
/// phase, he or she burns 1 blood to unlock or is burned. If the vampire
/// goes into torpor, this card is burned." (2 pool.) Kindred Society
/// Games' shape: paid by the phase's end or burned (rules-qa 126.106).
pub static OBSESSION: CardDef = CardDef {
    name: "Obsession",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Toreador antitribu"),
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[Requirement::HostBloodAtLeast(1)],
        &[Effect::HostBurnBloodToUnlock],
    )],
    riders: &[
        Rider {
            hook: Hook::UnlockPhaseEnd,
            scope: RiderScope::Every,
            requires: &[Requirement::HostControllerActive],
            effects: &[Effect::BurnHostUnlessUnlockPaid],
        },
        Rider {
            hook: Hook::HostToTorpor,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "Only one Out of Control can be played in a game. Burn a Brujah
/// antitribu with capacity 5 or less." (2 pool.)
pub static OUT_OF_CONTROL: CardDef = CardDef {
    name: "Out of Control",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Brujah antitribu"),
                Requirement::TargetCapacityAtMost(5),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::NotPlayedThisGame],
            &[Effect::BurnTargetMinion],
        )
    }],
    ..CARD
};

/// "Master: unique location. Lock to give a press, only usable to end
/// combat, to a minion you control."
pub static POLICE_DEPARTMENT: CardDef = CardDef {
    name: "Police Department",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::CombatPress],
        Actor::ForOwnCombatant,
        &[Requirement::CardUnlocked, Requirement::ContinuePressStands],
        &[Effect::LockSelf, Effect::Press],
    )],
    ..CARD
};

/// "Master: unique location. As a master phase action, you may burn 1 pool
/// to move 3 blood counters from the blood bank to this card or move 1
/// blood counter from this card to your pool. Any Sabbat vampire
/// controlled by another Methuselah can take a Ⓓ action to move all the
/// blood on the 'base to his or her controller's blood pool. Burn this card
/// when the last blood counter on it is removed." (1 pool.) Not by its
/// controller's own vampires (RTR 19980928); the raid requires a Sabbat
/// vampire (LSJ 20080604).
pub static POWERBASE_NEW_YORK: CardDef = CardDef {
    name: "Powerbase: New York",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[
                Requirement::MasterPhaseActionLeft,
                Requirement::PoolAtLeast(1),
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::PayPool(1),
                Effect::AddCounter(3),
            ],
        ),
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[
                Requirement::MasterPhaseActionLeft,
                Requirement::CountersAtLeast(1),
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::CounterToPool,
                Effect::BurnSelfWithoutCounters,
            ],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::CountersToPool,
            ],
        ),
    ],
    ..CARD
};

/// "Put this card on a Toreador. Lock that Toreador. The Toreador suffering
/// the Tragic Love Affair does not unlock during the unlock phase. The
/// Toreador's controller may burn 1 pool during his or her master phase to
/// transfer this card to another Toreador. A Methuselah can burn the Edge
/// to burn this card." Any Methuselah's Toreador; moved, its new host not
/// locked (rules-qa 49.4).
pub static TRAGIC_LOVE_AFFAIR: CardDef = CardDef {
    name: "Tragic Love Affair",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Toreador"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::LockTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        )
    }],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Toreador"),
                    Requirement::NotHost,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Host,
                &[Requirement::PoolAtLeast(1)],
                &[Effect::PayPool(1), Effect::MoveSelfToTarget],
            )
        },
        mode_of(
            &[Window::AnyImpulse],
            Actor::Methuselah,
            &[Requirement::HasEdge],
            &[Effect::BurnEdge, Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "Unique. Requires both Ministry and Tremere. Put this card in play.
/// Each Ministry is considered to have a level of Blood Sorcery [tha] equal
/// to their level of Serpentis [ser]. Each Tremere is considered to have a
/// level of Serpentis equal to theirs level of Blood Sorcery." Lowered too
/// (LSJ 20080205).
pub static TREATY_OF_LAIBACH: CardDef = CardDef {
    name: "Treaty of Laibach",
    modes: &[master_in_play(
        &[
            Requirement::ControlsReadyClan("Ministry", 1),
            Requirement::ControlsReadyClan("Tremere", 1),
        ],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDisciplineAs {
                clan: "Ministry",
                discipline: "tha",
                from: "ser",
            }),
            Effect::Layer(Modifier::ClanDisciplineAs {
                clan: "Tremere",
                discipline: "ser",
                from: "tha",
            }),
        ],
    )],
    ..CARD
};

stealth_location!(
    TWISTED_FOREST,
    "Twisted Forest",
    "Gangrel antitribu",
    "\"Master: unique location. Lock to give a Gangrel antitribu you control +1 stealth.\" (2 pool; Gangrel antitribu.)"
);

/// "Put this card on a Nosferatu antitribu. This vampire is considered a
/// Pander, and any Nosferatu antitribu can enter combat with them as a Ⓓ
/// action. This vampire can burn this card as a Ⓓ action that costs 2
/// blood." A Pander, no longer a Nosferatu antitribu (LSJ 19970703); the
/// latest clan card governs, the earlier back as it burns (LSJ 20000328);
/// the rush requires a Nosferatu antitribu (LSJ 20080604).
pub static UNACCEPTABLE_APPEARANCE: CardDef = CardDef {
    name: "Unacceptable Appearance",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Nosferatu antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::TargetClanOverride("Pander")],
        )
    }],
    abilities: &[
        ModeDef {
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
                &[Requirement::ActorClan("Nosferatu antitribu")],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::PayBlood(2),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Unique Master. Put this card in play. Every Nosferatu burns 1
/// additional blood to unlock during his or her controller's unlock phase.
/// Any Methuselah can burn this card by burning 1 pool and spending four
/// transfers during his or her influence phase." Extortion's toll: with
/// the blood it unlocks, without it stays locked (LSJ 20020604).
pub static WHISPERS_OF_THE_NICTUKU: CardDef = CardDef {
    name: "Whispers of the Nictuku",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanBloodToUnlock {
                clan: "Nosferatu",
                n: 1,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Methuselah,
        &[Requirement::PoolAtLeast(1)],
        &[
            Effect::SpendTransfers(4),
            Effect::PayPool(1),
            Effect::BurnSelf,
        ],
    )],
    ..CARD
};

/// "Put this card on a Tzimisce. Put 1 poison counter on this card each
/// time this vampire plays a card requiring Vicissitude [vic]. If the
/// number of poison counters on this card is greater than this vampire's
/// capacity, burn this vampire at the end of the current action or
/// combat." Burned after the bleed it used [vic] for (LSJ 19970228); again
/// after a replaced burn (LSJ 20001122).
pub static VICISSITUDE_POISONING: CardDef = CardDef {
    name: "Vicissitude Poisoning",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Tzimisce"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostBurnedAtCountersOverCapacity),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostPlaysCard,
        scope: RiderScope::Every,
        requires: &[Requirement::PlayedRequiresDiscipline("vic")],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// "Unique location. When this card is played, you can move a vampire from
/// your ash heap to this card, face down. You can use a master phase action
/// to add 1 blood to this vampire. If the blood on the vampire equals the
/// vampire's capacity, put the vampire in the ready region at the end of
/// the master phase and burn this card. Any minion can burn this card and
/// move the vampire on it to the ash heap as a Ⓓ action." (3 pool.) Any
/// vampire of the ash heap, chosen as played (LSJ 20020413), out of play
/// while held (LSJ 20040812); its blood the card's counters (LSJ 20040518).
pub static PERE_LACHAISE: CardDef = CardDef {
    name: "Père Lachaise, France",
    lines: &[0, 0],
    modes: &[
        LOCATION,
        ModeDef {
            terms: Some(Terms::OwnAshVampire),
            ..master_in_play(
                &[Requirement::OwnAshVampire],
                &[Effect::PutInPlay, Effect::HoldNamedAshVampire],
            )
        },
    ],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::AddCounterIfHeldVampire(1),
            ],
        ),
        BURN_ACTION,
    ],
    riders: &[Rider {
        hook: Hook::MasterPhaseEnd,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HeldVampireToReadyAtCapacity],
    }],
    ..CARD
};

/// "Choose a location controlled by another Methuselah. This card contests
/// the chosen location as if it were the same card, even if the other
/// location is not unique. If the last copy of that location would be
/// yielded, instead burn this card and take control of the other card, face
/// up." (2 pool; Lasombra.) Only the chosen copy (LSJ 20010613); yielded
/// itself, nothing gained (LSJ 19980223); taken unlocked (LSJ 19970703),
/// on an oust too (LSJ 19980811).
pub static POLITICAL_SEIZURE: CardDef = CardDef {
    name: "Political Seizure",
    modes: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::NotControlled,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutInPlay, Effect::ContestTargetCard],
        )
    }],
    ..CARD
};

/// "Requires a ready archbishop, cardinal or regent. Put X Master:
/// Discipline cards from your hand into play. These cards represent
/// clanless Sabbat vampires of 1 capacity with those respective Disciplines
/// and do not count as Master: Discipline cards while in play. These
/// vampires are not unique, must hunt the turn they are created, have -1
/// stealth on all actions and cannot attempt bleeds or political actions."
/// (X pool.) X 0 too (LSJ 20030502); the cards named as played (LSJ
/// 20001103); an Agent of Power gives none, not unique, kept at the
/// discard phase (LSJ 20071001-1, LSJ 20100422).
pub static SHOCK_TROOPS: CardDef = CardDef {
    name: "Shock Troops",
    modes: &[ModeDef {
        terms: Some(Terms::XHandCards(CardFilter::Labeled(
            CardType::Master,
            Label::Discipline,
        ))),
        ..master_in_play(
            &[Requirement::ControlsReadyTitled(&[
                TitleClass::Archbishop,
                TitleClass::Cardinal,
                TitleClass::Regent,
            ])],
            &[Effect::NamedHandCardsToCreatedVampires { sect: Sect::Sabbat }],
        )
    }],
    ..CARD
};

/// "Master: trifle. Play on a vampire who has committed diablerie since
/// your last turn. Any vampire can enter combat with this vampire as a Ⓓ
/// action. Vampires with Auspex [aus] get +1 stealth on that action."
/// Since the end of your last turn (LSJ 20020429); not with a vampire of
/// the bearer's controller (rules-qa 17.3).
pub static ROGUE: CardDef = CardDef {
    name: "Rogue",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetDiablerieSinceYourLastTurn,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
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
                Effect::If {
                    on: On::Acting,
                    requires: &[Requirement::TargetDiscipline("aus")],
                    then: &Effect::AddStealth(1),
                },
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    trifle: true,
    ..CARD
};

/// "Unique master. Path. Put this card on a vampire you control. This
/// vampire gets +1 stealth, -1 bleed, and can inflict 1 damage on any
/// minion as a Ⓓ action. During this vampire's unlock phase, his or her
/// controller must discard a master card or lock this vampire. Burn this
/// card if this vampire commits diablerie. A vampire can have only one
/// path." (1 pool.) "Must [discard or lock]" (PIB 20140313); a path, not
/// with a Sabbat one (RTR 20250612; rules-qa 124.166); burned as the
/// diablerie is committed, an Amaranth's too.
pub static PATH_OF_THE_VOID: CardDef = CardDef {
    name: "Path of the Void",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetFollowsNoPath,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                stealth_on_bearer(1),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::BurnsAsBearerDiablerizes),
                Effect::Layer(Modifier::PathCard),
            ],
        )
    }],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DamageTarget(1),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::DiscardOfElseLockHost(CardFilter::Type(
            CardType::Master,
        ))],
    }],
    ..CARD
};

/// "Master: out-of-turn. Trifle. Play when a vampire diablerizes a vampire of
/// more than twice his or her capacity (before the blood hunt referendum, if
/// any). Usable on your own turn. Move the victim from the ash heap to his or
/// her owner's ready region, and move all blood from the diablerist to him
/// or her. Remove the diablerist from the game." The diablerist's capacity
/// before its diablerie (LSJ 20090415); the victim back with nothing it had
/// (LSJ 20081120); no blood hunt then, the diablerist gone.
pub static SUBDUED_BY_THE_BLOOD: CardDef = CardDef {
    name: "Subdued by the Blood",
    out_of_turn: true,
    trifle: true,
    modes: &[mode_of(
        &[Window::ActionAfterDiablerie],
        Actor::Methuselah,
        &[Requirement::DiablerizedAboveTwiceDiablerist],
        &[Effect::DiablerieUndone],
    )],
    ..CARD
};
