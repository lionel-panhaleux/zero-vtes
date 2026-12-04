//! Card definitions: `master_am` shard.

use super::*;

/// "You can lock this card to give <any minion of the kind> +1 stealth":
/// the acting minion of any Methuselah, while stealth is needed.
macro_rules! any_stealth_location {
    ($name:ident, $printed:expr, $requires:expr, $doc:expr) => {
        #[doc = $doc]
        pub static $name: CardDef = CardDef {
            name: $printed,
            modes: &[LOCATION],
            abilities: &[mode_of(
                &[Window::ActionDuring, Window::ReactionDuringAction],
                Actor::Controller,
                $requires,
                &[Effect::LockSelf, Effect::AddStealth(1)],
            )],
            ..CARD
        };
    };
}

/// "Move any amount of blood from a vampire you control to your pool." The
/// amount is announced as it is played, from 0 to what the vampire has
/// (rules-qa 38.1), what is left taken at resolution (LSJ 20100216); its
/// cost (Villein, Secure Haven) paid as the pool is gained, no oust in
/// between (LSJ 20020620).
pub static MINION_TAP: CardDef = CardDef {
    name: "Minion Tap",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::Controlled],
        ),
        terms: Some(Terms::UpToTargetBlood),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::MoveBloodTargetToPoolX],
        )
    }],
    ..CARD
};

/// "Out-of-turn. Only usable if a minion is bleeding you and the bleed
/// amount is 4 or more, after blocks are declined. Burn the acting minion.
/// (The action is not successful.)"
pub static ARCHON_INVESTIGATION: CardDef = CardDef {
    name: "Archon Investigation",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::ActionBlocksDeclined],
        Actor::Methuselah,
        &[
            Requirement::NotOwnTurn,
            Requirement::DirectedAtYou,
            Requirement::IsBleed,
            Requirement::BleedAmountAtLeast(4),
            Requirement::BlocksDeclined,
        ],
        &[Effect::BurnActingMinion, Effect::ActionFails],
    )],
    ..CARD
};

/// "Requires an Anarch. Put this card on an Anarch. Allies cannot block
/// this Anarch. Cards requiring Dominate [dom] or Presence [pre] cost other
/// minions +1 blood while this Anarch is acting, attempting to block or in
/// combat." A Methuselah's card requiring a sect wants a ready vampire of
/// it; the surcharge no longer applies once its block attempt failed, so
/// not to an action card paid at resolution (LSJ 20080818).
pub static LIBERTAS: CardDef = CardDef {
    name: "Libertas",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire, ANARCH]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadySect(&[Sect::Anarch])],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::AlliesCannotBlockBearer),
                Effect::Layer(Modifier::DisciplineSurchargeAround(&["dom", "pre"], 1)),
            ],
        )
    }],
    ..CARD
};

/// "Put this card in play. A Methuselah not controlling a ready Anarch burns
/// 1 pool during their unlock phase. Vampires can call a referendum to burn
/// this card as a +1 stealth political action." The burn's ready Anarch is
/// read as the unlock phase ends, resolved as the active Methuselah passes
/// (LSJ 20080106, LSJ 20100723; rules-qa 88.5); copies burn cumulatively
/// (LSJ 19980225). Any Methuselah's vampire may call the
/// referendum: a political action (one per minion per turn, NRA per copy)
/// whose +1 stealth is the card's own text, with no calling card to vote
/// with (rules-qa 6.2).
pub static ANARCH_REVOLT: CardDef = CardDef {
    name: "Anarch Revolt",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhaseEnd,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::UnlockBurnPoolUnlessReady {
            sect: Sect::Anarch,
            pool: 1,
        }],
    }],
    ..CARD
};

/// "Put this card on a ready vampire you control. This vampire gets +1
/// intercept during bleed actions directed at you. This vampire can prevent
/// 1 damage each combat. If this vampire is in torpor, burn this card." The
/// prevention is an in-play ability of the host (once per combat per copy,
/// no as-played window); the burn fires as the host goes to torpor.
pub static GUARDIAN_ANGEL: CardDef = CardDef {
    name: "Guardian Angel",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostInterceptOnBleedAtYou(1)),
            ],
        )
    }],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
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

/// "Unique. Put this card on a ready vampire. After this vampire goes to
/// torpor, their controller burns 3 pool. During each Methuselah's unlock
/// phase, if this vampire is in torpor, that Methuselah burns 1 pool." Any
/// ready vampire, any controller; the 3 pool burn fires where the torpor
/// happens (rules-qa 6.4) and may oust its controller mid-combat; the
/// unlock rider is every Methuselah's own, read at their unlock phase.
pub static FAME: CardDef = CardDef {
    name: "Fame",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::HostToTorpor,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::TheirControllerBurnsPool(3)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Every,
            requires: &[Requirement::HostInTorpor],
            effects: &[Effect::BurnPool(1)],
        },
    ],
    ..CARD
};

/// "Unique. Put this card in play. Add 1 counter to this card each time
/// you lock it. You can lock this card to get +2 hand size until the end
/// of the turn. You can lock this card during your unlock phase to gain 1
/// pool if you have the Edge. You can lock this card to add 1 blood to a
/// vampire in your uncontrolled region. Burn this card if it has 3
/// counters." Three lock abilities of the controller: two untimed (any
/// impulse but the as-played window, ANK 20200616), one in their own
/// unlock phase; each lock adds a counter, the third burns the card as
/// its effect resolves.
pub static DREAMS_OF_THE_SPHINX: CardDef = CardDef {
    name: "Dreams of the Sphinx",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::AddCounter(1),
                Effect::HandSizeBonusUntilEndOfTurn(2),
                Effect::BurnSelfAtCounters(3),
            ],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::HasEdge],
            &[
                Effect::LockSelf,
                Effect::AddCounter(1),
                Effect::GainPool(1),
                Effect::BurnSelfAtCounters(3),
            ],
        ),
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[]),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[
                    Effect::LockSelf,
                    Effect::AddCounter(1),
                    Effect::BloodToUncontrolledTarget(1),
                    Effect::BurnSelfAtCounters(3),
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique location. You can lock this card to discard a card (draw up
/// afterward)." An untimed lock ability of the controller (any impulse
/// but the as-played window: RTR 20040501, ANK 20200616); the card to
/// discard is announced with the use and replaced.
pub static THE_BARRENS: CardDef = CardDef {
    name: "Barrens, The",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf],
        )
    }],
    ..CARD
};

/// "Unique. Trifle. Put this card in play. You can lock this card to add 2
/// blood to a ready vampire you control. During your discard phase, your
/// predator takes control of The Coven." An untimed lock ability of the
/// controller (usable before a forced hunt, and in the prevention window
/// before damage lands, not midway through it: PIB 20121031); the control
/// change fires as the controller passes out of their discard phase (LSJ
/// 20100723), to the predator of the controller at that time.
pub static THE_COVEN: CardDef = CardDef {
    name: "Coven, The",
    trifle: true,
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::BloodToTarget(2)],
        )
    }],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PredatorTakesControl],
    }],
    ..CARD
};

/// "Put this card on a vampire you control. During their master phase, this
/// vampire's controller can move 1 blood from this vampire to their pool or
/// from their pool to this vampire."
pub static BLOOD_DOLL: CardDef = CardDef {
    name: "Blood Doll",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::Controlled],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: blood_shuttle!(Window::MasterPhase),
    ..CARD
};

hunting_ground!(ACADEMIC_HUNTING_GROUND, "Academic Hunting Ground");

hunting_ground!(ASYLUM_HUNTING_GROUND, "Asylum Hunting Ground");

hunting_ground!(
    BIOTECH_COMPANY_HUNTING_GROUND,
    "Biotech Company Hunting Ground"
);

hunting_ground!(LIBRARY_HUNTING_GROUND, "Library Hunting Ground");

/// "Requires a ready Anarch. Unique location. Hunting ground. During your
/// unlock phase, a ready Anarch you control can gain 1 blood, and, if you
/// control a ready baron, another ready Anarch you control can gain 1 blood
/// as well. A vampire can gain blood from only one hunting ground each
/// turn." Two picks, each once per unlock phase; the second needs a ready
/// baron and cannot be the first's vampire (fed this turn).
pub static CARFAX_ABBEY: CardDef = CardDef {
    name: "Carfax Abbey",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadySect(&[Sect::Anarch])],
        &[Effect::PutInPlay],
    )],
    abilities: &[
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
                &[],
                &[Effect::HuntingGroundBlood(1)],
            )
        },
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
                &[Requirement::ControlsReadyTitled(&[TitleClass::Baron])],
                &[Effect::HuntingGroundBlood(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique location. +1 hand size." A hand-size layer of its controller,
/// suspended while the card is contested (ANK 20221028: a second copy
/// enters contest without modifying the hand size).
pub static ELDER_LIBRARY: CardDef = CardDef {
    name: "Elder Library",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::HandSize(1))],
    )],
    ..CARD
};

/// "Master: out-of-turn. Requires a ready imbued. Unlock an imbued, or
/// equip a ready imbued you control with an equipment from your hand
/// (requirements must be met; pay cost as normal). Not usable during
/// combat." Any time its player holds the impulse in another Methuselah's
/// turn, outside combat (owner, rules-qa 103.6), after a successful block
/// before combat too (LSJ 20060410); not an action:
/// the equipment's requirements alone, no action reduction (LSJ 20100725,
/// LSJ 20090115-1), nor the second equip of section 3 (LSJ 20080815); not
/// played by a minion (ANK 20201229).
pub static ANGEL_OF_BERLIN: CardDef = CardDef {
    name: "Angel of Berlin",
    out_of_turn: true,
    modes: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetImbued]),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Methuselah,
                &[
                    Requirement::NotOwnTurn,
                    Requirement::NotInCombat,
                    Requirement::ControlsReadyImbued,
                ],
                &[Effect::UnlockTarget],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetImbued,
                    Requirement::ActorReady,
                ],
            ),
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::Any,
                blood_share: false,
            }),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Methuselah,
                &[
                    Requirement::NotOwnTurn,
                    Requirement::NotInCombat,
                    Requirement::ControlsReadyImbued,
                ],
                &[Effect::EquipNamed],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

/// "Unique location. Search your library (shuffle afterward) for up to three
/// non-unique equipment cards and put them on this location, face up and out
/// of play. If you would draw a card from your library, you can draw one of
/// those cards instead. If this location has no cards on it, burn it."
/// (Ravnos.) The cards are chosen one at a time as it resolves, once its
/// replacement is drawn (rules-qa 12.4), before it enters contest (spec
/// §1.13.2); it is burned at once holding none, and as its last card is drawn
/// (rules-qa 11.3). Each card drawn from the library may be one of them
/// instead (rules-qa 9.4).
pub static BLACK_MARKET_CACHE: CardDef = CardDef {
    name: "Black Market Cache",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[
            Effect::PutInPlay,
            Effect::SearchStore {
                n: 3,
                filter: CardFilter::NonUniqueEquipment,
                from: StoreFrom::Library,
            },
        ],
    )],
    riders: &[Rider {
        hook: Hook::WouldDraw,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelfWithoutStored],
    }],
    ..CARD
};

/// "Trifle. Add 1 blood to a ready vampire."
pub static LIFE_IN_THE_CITY: CardDef = CardDef {
    name: "Life in the City",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..CARD
};

/// "Lock a minion." (1 pool.) Any minion in play, a locked one included:
/// playing it to no effect is legal (and cycles the card).
pub static MISDIRECTION: CardDef = CardDef {
    name: "Misdirection",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::LockTarget],
        )
    }],
    ..CARD
};

/// "Unique location. +2 transfers." (Its controller's influence phase.)
pub static INFORMATION_HIGHWAY: CardDef = CardDef {
    name: "Information Highway",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::Transfers(2))],
    )],
    ..CARD
};

stealth_location!(
    THE_LABYRINTH,
    "Labyrinth, The",
    "Nosferatu",
    "\"Unique location. You can lock this card to give a Nosferatu you \
     control +1 stealth.\""
);

stealth_location!(
    ELYSIAN_FIELDS,
    "Elysian Fields",
    "Lasombra",
    "\"Unique location. You can lock this location to give a Lasombra you \
     control +1 stealth.\""
);

stealth_location!(
    BACKWAYS,
    "Backways",
    "Gangrel",
    "\"Unique location. Lock to give a Gangrel you control +1 stealth.\""
);

/// "Unique location. Lock to give an Assamite you control +1 intercept."
/// To the Banu Haqim (the clan's V5 name) of its controller attempting to
/// block, while intercept is needed (Oskar Anasov's shape).
pub static MARKET_SQUARE: CardDef = CardDef {
    name: "Market Square",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::AttemptingClan("Banu Haqim"),
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Out-of-turn. Cancel a minion card as it is played, and its cost is not
/// paid. (If it was an action card, the acting minion does not lock. If it
/// was a strike card, the minion chooses another strike.)" (1 pool.) An
/// owner-added legacy card. A canceled action card declares no action: its
/// minion may take the same action again.
pub static DIRECT_INTERVENTION: CardDef = CardDef {
    name: "Direct Intervention",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[Requirement::NotOwnTurn, Requirement::PlayedCardIsMinionCard],
        &[Effect::CancelPlayed { refund: true }],
    )],
    ..CARD
};

vote_location!(
    ELYSIUM_THE_PALACE_OF_VERSAILLES,
    "Elysium: The Palace of Versailles",
    "\"Unique location. You can lock this location during the polling step \
     of a political action to give each titled Camarilla vampire you control \
     +1 vote.\" Each such vampire, read live for the rest of the \
     referendum; one that has cast adds the vote to its cast.",
    &[
        Requirement::PollingStep,
        Requirement::CardUnlocked,
        Requirement::YouControlThisCard,
    ],
    [&[
        Effect::LockSelf,
        Effect::GrantVotes(VoteGrant {
            voters: Voters::TitledSect(Sect::Camarilla),
            n: 1,
        }),
    ]]
);

discipline_master!(CELERITY, "Celerity", "cel");

discipline_master!(DOMINATE, "Dominate", "dom");

influence_location!(
    ARCANE_LIBRARY,
    "Arcane Library",
    "Tremere",
    "\"Unique location. You can lock this card during your influence phase \
     to add 1 blood to a Tremere in your uncontrolled region.\""
);

influence_location!(
    ART_MUSEUM,
    "Art Museum",
    "Toreador",
    "\"Unique location. You can lock this location during your influence \
     phase to add 1 blood to a Toreador in your uncontrolled region.\""
);

influence_location!(
    ECOTERRORISTS,
    "Ecoterrorists",
    "Gangrel",
    "\"Unique location. Lock during your influence phase to add 1 blood to \
     a Gangrel in your uncontrolled region.\""
);

/// "Trifle. Reveal the top card of your crypt. If it is a Hecata, draw it
/// and add 1 blood to it; otherwise, move it to the bottom of your crypt."
/// (Hecata: played with a ready Hecata.) Not with an empty crypt (RTR
/// 20000501, LSJ 20070411-2).
pub static FAMILY_GATHERING: CardDef = CardDef {
    name: "Family Gathering",
    trifle: true,
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::CryptNotEmpty],
        &[Effect::RevealCryptTop {
            clan: "Hecata",
            blood: 1,
            if_younger: false,
            shuffle: false,
        }],
    )],
    ..CARD
};

/// "Unique. Put this card in play. During your unlock phase, you can give
/// your prey control of the Anarch Troublemaker and either lock up to two
/// vampires they control or burn an equipment on one of their minions."
/// A locked vampire is a legal choice (PIB 20121031).
pub static ANARCH_TROUBLEMAKER: CardDef = CardDef {
    name: "Anarch Troublemaker",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::GiveToPrey, Effect::LockPreyVampires(2)],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnPreyMinion,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::GiveToPrey, Effect::BurnTargetCard],
            )
        },
    ],
    ..CARD
};

/// "Unique location. You can lock this location and burn 1 pool during
/// your unlock phase to exchange one card from your hand for one card in
/// your ash heap requiring an Anarch. You can lock this location before
/// range is determined to end a combat involving an Anarch you control and
/// another Anarch." Only cards whose requirements name Anarch or baron
/// (ANK 20250320), both named as it is used (LSJ 20000222); end-of-combat
/// cards can still be played (RTR 20001020).
pub static GARIBALDI_MEUCCI_MUSEUM: CardDef = CardDef {
    name: "Garibaldi-Meucci Museum",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::PoolAtLeast(1),
                Requirement::AnarchCardInAshAndHand,
            ],
            &[
                Effect::LockSelf,
                Effect::PayPool(1),
                Effect::ExchangeForAnarchCard,
            ],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::SectCombatWithYours(Sect::Anarch),
            ],
            &[Effect::LockSelf, Effect::EndCombat],
        ),
    ],
    ..CARD
};

/// "Unique. Requires a ready Anarch. Put this card in play. You can lock this
/// card to give an Anarch you control +1 intercept. You can lock this card
/// after an Anarch successfully hunts to add 1 blood to that Anarch." A hunt
/// gaining no blood (a diseased hunter) is not successful (LSJ 20050720-2), one
/// at capacity is (rules-qa 89.1, 89.26); the bonus does not make the hunt one
/// requiring an Anarch (ANK 20220317).
pub static ANARCH_FREE_PRESS: CardDef = CardDef {
    name: "Anarch Free Press, The",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Anarch])],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::YourAttemptNeedsIntercept,
                Requirement::AttemptingSectIn(&[Sect::Anarch]),
            ],
            &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActionHuntSucceeded,
                Requirement::ActingSectIn(&[Sect::Anarch]),
            ],
            &[Effect::LockSelf, Effect::BloodToActing(1)],
        ),
    ],
    ..CARD
};

/// "Unique location. You can lock this card to give a minion you control
/// +2 intercept. Not usable during the first action in a minion phase."
/// An action canceled as its card was played is not the first action; one
/// canceled after it was played is (LSJ 20100505, ANK 20210124).
pub static CHANNEL_10: CardDef = CardDef {
    name: "Channel 10",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::NotFirstActionOfPhase,
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(2)],
    )],
    ..CARD
};

/// "Unique location. You can lock this card as a vampire you control
/// announces an undirected action to give that vampire +1 stealth, even if
/// stealth is not yet needed."
pub static CREEPSHOW_CASINO: CardDef = CardDef {
    name: "Creepshow Casino",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        waives_needed: true,
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OtherActingControlled,
                Requirement::ActingVampire,
                Requirement::ActionUndirected,
            ],
            &[Effect::LockSelf, Effect::AddStealth(1)],
        )
    }],
    ..CARD
};

/// "Unique location. An Anarch can burn 1 blood once as they announce a
/// bleed action to get +1 bleed during that action." Any Anarch, whoever
/// controls the location; not an action requiring an Anarch (ANK
/// 20220317).
pub static CLUB_ILLUSION: CardDef = CardDef {
    name: "Club Illusion",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[
                Requirement::IsBleed,
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..CARD
};

/// "Put this card in play. During a bleed action, an Assamite you control
/// can discard a combat card to get +1 bleed." (Banu Haqim.) Once per
/// action per copy (ANK 20221102-2), by the bleeding minion (ANK
/// 20220502), before resolution (ANK 20231124, LSJ 19970718), not as
/// the action is announced (rules-qa 66.1).
pub static HAQIMS_LAW_RETRIBUTION: CardDef = CardDef {
    name: "Haqim's Law: Retribution",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Combat),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[
                Requirement::IsBleed,
                Requirement::YouControlThisCard,
                Requirement::ActorClan("Banu Haqim"),
            ],
            &[bleed(1, false)],
        )
    }],
    ..CARD
};

/// "Put this card on a ready vampire. Minions can enter combat with this
/// vampire as a +1 stealth Ⓓ action. This vampire can burn this card as a
/// +1 stealth Ⓓ action." Not with a minion of one's own (rules-qa 17.3).
pub static HAVEN_UNCOVERED: CardDef = CardDef {
    name: "Haven Uncovered",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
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
                &[],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Unique location. You can lock this card and burn 1 pool or 1 blood from
/// a ready Tremere you control during your master phase to move a Tremere
/// from torpor to their controller's ready region." (Tremere.) Any
/// Methuselah's Tremere; once each master phase.
pub static CHANTRY: CardDef = CardDef {
    name: "Chantry",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetClan("Tremere"),
                    Requirement::TargetInTorpor,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::PoolAtLeast(1)],
                &[
                    Effect::LockSelf,
                    Effect::PayPool(1),
                    Effect::TargetLeavesTorpor,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetClan("Tremere"),
                    Requirement::TargetInTorpor,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::OwnReadyClanWithBlood("Tremere"),
                ],
                &[
                    Effect::LockSelf,
                    Effect::OwnClanBurnsBlood("Tremere"),
                    Effect::TargetLeavesTorpor,
                ],
            )
        },
    ],
    ..CARD
};

/// "Put this card in play. Each ready minion you control can enter combat
/// with a minion controlled by your prey as a Ⓓ action. You gain 1 pool
/// after a ready minion controlled by your prey is burned or sent to
/// torpor. During your influence phase, burn this card and burn 1 pool for
/// each ready minion controlled by your prey." Copies stack (LSJ
/// 20061018).
pub static FRONTAL_ASSAULT: CardDef = CardDef {
    name: "Frontal Assault",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::BurnAtInfluencePerPreyReady],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ControlledByPrey, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::YouControlThisCard],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::ReadyMinionBurnedOrTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ControllerGainsPoolIfPrey(1)],
    }],
    ..CARD
};

/// "Master: unique location. Requires a ready imbued. When an imbued
/// successfully performs an action, lock this card to move 1 blood from the
/// blood bank to an imbued in your uncontrolled region." Any Methuselah's
/// imbued; after the action's resolution.
pub static THE_CHURCH_OF_VINDICATED_FAITH: CardDef = CardDef {
    name: "Church of Vindicated Faith, The",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadyImbued],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[Requirement::TargetImbued]),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActionSuccessful,
                Requirement::ActingImbued,
            ],
            &[Effect::LockSelf, Effect::BloodToUncontrolledTarget(1)],
        )
    }],
    ..CARD
};

any_stealth_location!(
    ANARCH_RAILROAD,
    "Anarch Railroad",
    &[
        Requirement::CardUnlocked,
        Requirement::ActingSectIn(&[Sect::Anarch]),
        Requirement::StealthNeeded,
    ],
    "\"Unique location. You can lock this card to give an Anarch +1 \
     stealth.\" Any Methuselah's Anarch."
);

any_stealth_location!(
    FORTUNE_TELLER_SHOP,
    "Fortune Teller Shop",
    &[
        Requirement::CardUnlocked,
        Requirement::ActingClan("Ravnos"),
        Requirement::StealthNeeded,
    ],
    "\"Unique location. You can lock this card to give a Ravnos +1 \
     stealth.\" Any Methuselah's Ravnos."
);

/// "Unique location. You can lock this card to give a minion you control
/// +1 intercept. You can lock this card and burn 1 pool to give a minion
/// controlled by another Methuselah +1 intercept." Used holding the impulse,
/// by sequencing: another Methuselah's attempt first, then the impulse
/// passes (ANK 20200607); no additional cost for a card in play (ANK
/// 20221120).
pub static KRCG_NEWS_RADIO: CardDef = CardDef {
    name: "KRCG News Radio",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::YourAttemptNeedsIntercept,
            ],
            &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
        ),
        ModeDef {
            windows: &[Window::ActionStealthIntercept],
            actor: Actor::Controller,
            requires: &[
                Requirement::CardUnlocked,
                Requirement::OthersAttemptNeedsIntercept,
                // A last pool too: a cost (Default readings; rules-qa 101.3).
                Requirement::PoolAtLeast(1),
            ],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::LockSelf,
                Effect::PayPool(1),
                Effect::AttemptingIntercept(1),
            ],
        },
    ],
    ..CARD
};

/// "Unique location. After a vampire with capacity 3 or less goes to
/// torpor, put 1 hostage counter on them. Vampires with any hostage
/// counters cannot be moved to the ready region or be diablerized. Lock
/// during your master phase to add X blood to a ready vampire you control,
/// where X is the number of vampires with any hostage counters. During any
/// unlock phase, any ready vampire can burn 2 blood to burn any vampire's
/// hostage counters. After this card leaves play, burn all the hostage
/// counters." The burn once each turn (ANK 20200729), table-wide; a
/// hostage is no target for leaving torpor, rescue or diablerie.
pub static CARVERS_MEAT_PACKING: CardDef = CardDef {
    name: "Carver's Meat Packing and Storage",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::BloodPerHostage],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetHostage]),
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::AnyReadyVampire,
                &[Requirement::ActorBloodAtLeast(2)],
                &[Effect::HostBurnBlood(2), Effect::BurnTargetHostages],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::ReadyMinionBurnedOrTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostageOnTorpor(3)],
    }],
    ..CARD
};

/// "Unique location. Hunting ground. During your unlock phase, a ready
/// Salubri you control can gain 1 blood. You can lock this card to cancel a
/// frenzy card as it is played on a Salubri you control (cost is still
/// paid). A vampire can gain blood from only one hunting ground each
/// turn." (Salubri.) The cancel follows the cancel rules: in the as-played
/// window, where nothing but wakes may be used (LSJ 20061207); the card is
/// still played (ANK 20190104) and replaced normally (LSJ 20080630); a
/// limited effect canceled leaves the limit untouched (LSJ 20030224).
pub static MEDITATIVE_GROVE: CardDef = CardDef {
    name: "Meditative Grove",
    modes: &[LOCATION],
    abilities: &[
        hunting_ground_pick!(
            1,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Salubri"),
                Requirement::NotHuntingGroundFed,
            ]
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::PlayedFrenzyOnYour("Salubri"),
            ],
            &[Effect::LockSelf, Effect::CancelPlayed { refund: false }],
        ),
    ],
    ..CARD
};

/// "Unique location. You can burn this card if a minion is bleeding you to
/// reduce the bleed amount by 2."
pub static DUMMY_CORPORATION: CardDef = CardDef {
    name: "Dummy Corporation",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Controller,
        &[Requirement::DirectedAtYou, Requirement::IsBleed],
        &[Effect::BurnSelf, Effect::ReduceBleed(2)],
    )],
    ..CARD
};

/// "Unique. Put this card in play. Once each turn, you can burn 1 pool to
/// get +3 votes during the polling step of any referendum." (Ministry.) Not
/// if the cost ousts the player (LSJ 20081105); "each turn": each player's
/// turn (ANK 20180719-4), one use for or against (rules-qa 62.32).
pub static FERRAILLE: CardDef = CardDef {
    name: "Ferraille",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::AnyPollingStep],
                &[
                    Effect::PayPool(1),
                    Effect::MethuselahVotes { n: 3, favor: true },
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::AnyPollingStep],
                &[
                    Effect::PayPool(1),
                    Effect::MethuselahVotes { n: 3, favor: false },
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique location. You can lock this card during the polling step of any
/// referendum to get +2 votes. You can lock this card after a minion with a
/// contract for which an Assamite you control is chosen leaves the ready
/// region to gain 1 pool." (1 pool; Banu Haqim.) The contract's host
/// leaving is enough: burned with it, or its controller ousted (PIB
/// 20150512, ANK 20180129-2).
pub static THE_BLACK_THRONE: CardDef = CardDef {
    name: "Black Throne, The",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[Requirement::AnyPollingStep, Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 2, favor: true },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[Requirement::AnyPollingStep, Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 2, favor: false },
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::ContractHostLeaves,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::GainPool(1)],
    }],
    ..CARD
};

/// "Unique. Put this card in play. You can lock this card to give a Ravnos
/// with capacity 5 or more you control +1 intercept." (1 pool; Ravnos.)
pub static KUMPANIA: CardDef = CardDef {
    name: "Kumpania",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::AttemptingClan("Ravnos"),
            Requirement::AttemptingCapacityAtLeast(5),
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Unique. Put this card on a ready vampire. Recruit ally actions cost this
/// vampire -1 blood or pool." Any Methuselah's.
pub static CHARISMA: CardDef = CardDef {
    name: "Charisma",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostRecruitDiscount(1)),
            ],
        )
    }],
    ..CARD
};

/// "Only one Giant's Blood can be played in a game. Choose a vampire. The
/// chosen vampire gains enough blood to reach full capacity." Not an
/// uncontrolled one (LSJ 20061109).
pub static GIANTS_BLOOD: CardDef = CardDef {
    name: "Giant's Blood",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::NotPlayedThisGame],
            &[Effect::BloodToTargetFull],
        )
    }],
    ..CARD
};

/// "Remove a vampire with capacity 8 or more from the game. Their
/// controller gains pool equal to the vampire's capacity. Their controller
/// can burn 2 pool to cancel this card as it is played."
pub static GOLCONDA_INNER_PEACE: CardDef = CardDef {
    name: "Golconda: Inner Peace",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtLeast(8),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::CancelableForPoolByTargetController(2),
                Effect::RemoveTargetForPool,
            ],
        )
    }],
    ..CARD
};

/// "Move up to 3 blood from a ready vampire you control to a younger
/// vampire of the same clan in your uncontrolled region." The vampire
/// giving is the card's actor (not locked: no action).
pub static GROOMING_THE_PROTEGE: CardDef = CardDef {
    name: "Grooming the Protégé",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::Younger, Requirement::SameClanAsActor],
        ),
        terms: Some(Terms::BloodRange { min: 1, max: 3 }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::AnyReadyVampire,
            &[Requirement::ActorBloodAtLeast(1)],
            &[Effect::MoveBloodXToUncontrolledTarget],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. Gangrel you control get +1 strength.
/// Non-Ravnos minions can burn this card as a Ⓓ action." (1 pool; Gangrel.)
pub static GANGREL_REVEL: CardDef = CardDef {
    name: "Gangrel Revel",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Gangrel",
                stat: Stat::Strength,
                n: 1,
                own: true,
                titled: Titled::Any,
                during: &[],
            }),
        ],
    )],
    abilities: &[burn_this_by(&[Requirement::ActorNotClan("Ravnos")])],
    ..CARD
};

/// "Unique. Put this card in play. Assamites get +1 stealth when bleeding.
/// Minions can burn this card as a Ⓓ action; Tremere get +1 stealth during
/// that action." (2 pool; Banu Haqim.) Every Assamite, whoever controls it.
pub static KHABAR_COMMUNITY: CardDef = CardDef {
    name: "Khabar: Community, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Banu Haqim",
                stat: Stat::Stealth,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[ActionKind::Bleed],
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
                clan: "Tremere",
                n: 1,
            },
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Unique. Put this card in play. You can lock this card to give a minion
/// you control 1 press, only usable to continue combat. Minions can burn
/// this card as a Ⓓ action."
pub static MOB_CONNECTIONS: CardDef = CardDef {
    name: "Mob Connections",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::CombatPress],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::OwnMinionInCombat],
            &[Effect::LockSelf, Effect::ContinuePressForOwnCombatant],
        ),
        burn_this_by(&[]),
    ],
    ..CARD
};

/// "Unique Nod fragment. Put this card in play. You can lock this card to
/// draw 2 cards (discard down afterward). Vampires can steal this card as a
/// Ⓓ action." Whenever its controller holds the impulse, during an action
/// too (ANK 20200616).
pub static FRAGMENT_OF_THE_BOOK_OF_NOD: CardDef = CardDef {
    name: "Fragment of the Book of Nod",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::DrawThenDiscardDown(2)],
        ),
        steal_this(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Put this card in play. During each Methuselah's master phase, that
/// Methuselah locks one of the oldest Brujah they control (if any). Brujah
/// get +1 strength and 1 optional maneuver each combat. Non-Ventrue minions
/// can burn this card as a Ⓓ action." (1 pool; Brujah.) Their pick among
/// the oldest (LSJ 19980224), a locked one too (LSJ 20010508); mandatory in
/// each master phase, ordered among its effects, in the one it is played
/// in too (rules-qa 33.1).
pub static BRUJAH_DEBATE: CardDef = CardDef {
    name: "Brujah Debate",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Brujah",
                stat: Stat::Strength,
                n: 1,
                own: false,
                titled: Titled::Any,
                during: &[],
            }),
            Effect::Layer(Modifier::ClanCombatManeuver("Brujah")),
        ],
    )],
    abilities: &[burn_this_by(&[Requirement::ActorNotClan("Ventrue")])],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::LockOldestOfClan("Brujah")],
    }],
    ..CARD
};

/// "Archetype. Put this card on a ready vampire you control. Once each turn
/// after a combat involving this vampire ends, this vampire can burn 1
/// blood to unlock if the opposing minion is not ready." Used after the
/// combat, ordered among the after-combat effects (ANK 20230314); "each
/// turn": each player's (ANK 20180719-4).
pub static MONSTER: CardDef = CardDef {
    name: "Monster",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            Requirement::ActorReady,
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
                Requirement::HostCombatOpponentNotReady,
                Requirement::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBloodToUnlock],
        )
    }],
    ..CARD
};

/// "Archetype. Trifle. Put this card on a vampire you control. Once each
/// turn, after an action (successful or not) is resolved during which this
/// vampire used 3 or more Disciplines to play cards, this vampire can
/// either burn 1 blood to unlock or gain 1 blood." Canceled cards count
/// (ANK 20220411); a canceled action has no resolution (ANK 20220411); one
/// use each turn, the unlock or the blood.
pub static DABBLER: CardDef = CardDef {
    name: "Dabbler",
    trifle: true,
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[
                    Requirement::HostUsedDisciplines(3),
                    Requirement::HostBloodAtLeast(1),
                ],
                &[Effect::HostBurnBloodToUnlock],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[Requirement::HostUsedDisciplines(3)],
                &[Effect::AddHostBlood(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique. Put this card in play. After a vampire in combat with a
/// Lasombra you control leaves the ready region, you can add 1 counter to
/// this card. During a bleed action or the polling step of any referendum,
/// a Lasombra you control can burn 1 counter from this card to get +2 bleed
/// or +2 votes." (Lasombra.) The bleed only during the bleed action before
/// resolution (ANK 20231124, LSJ 19970718). An abstaining Lasombra can
/// burn a counter for votes it cannot cast, a legal no-op (rules-qa 73.4).
pub static DEAD_POOL: CardDef = CardDef {
    name: "Dead Pool",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    // "During a bleed action or the polling step": once in it (rules-qa
    // 58.7).
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::AnyReadyVampire,
                &[
                    Requirement::ActorActing,
                    Requirement::IsBleed,
                    Requirement::ActorClan("Lasombra"),
                    Requirement::CountersAtLeast(1),
                    Requirement::YouControlThisCard,
                ],
                &[Effect::RemoveCounter(1), bleed(2, false)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::AnyReadyVampire,
                &[
                    Requirement::AnyPollingStep,
                    Requirement::ActorClan("Lasombra"),
                    Requirement::CountersAtLeast(1),
                    Requirement::YouControlThisCard,
                ],
                &[Effect::RemoveCounter(1), Effect::AddVotes(2)],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::CombatOpponentOfOwnClanLeft("Lasombra"),
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// "Unique location. After an Assamite you control successfully bleeds a
/// Methuselah, put the pool lost by that Methuselah on this card. During
/// the polling step of a political action, you can burn X counters from
/// this card to give a vampire you control +X votes." (1 pool; Banu Haqim.)
/// An abstaining vampire can take them, a legal no-op (rules-qa 73.4).
pub static ALAMUT: CardDef = CardDef {
    name: "Alamut",
    modes: &[LOCATION],
    // "During the polling step": once in it (rules-qa 58.7).
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetVampire],
        ),
        terms: Some(Terms::XCounters),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[
                Requirement::PollingStep,
                Requirement::CountersAtLeast(1),
                Requirement::YouControlThisCard,
            ],
            &[Effect::RemoveCountersX, Effect::AddVotesX],
        )
    }],
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::CountersFromOwnBleed("Banu Haqim")],
    }],
    ..CARD
};

/// "Unique location. You can lock this location after resolution of a
/// successful action requiring Hecata or Oblivion [obl] to add 1 blood to a
/// Hecata you control." (Hecata.) Anyone's action; one granted by a card
/// requiring Hecata counts (LSJ 20080604).
pub static CAPPADOCIAN_CRYPT: CardDef = CardDef {
    name: "Cappadocian Crypt",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetClan("Hecata")],
        ),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActionSuccessful,
                Requirement::ActionRequiresClanOrDiscipline("Hecata", "obl"),
            ],
            &[Effect::LockSelf, Effect::BloodToTarget(1)],
        )
    }],
    ..CARD
};

/// "Unique location. Mithraic Mysteries. If you do not control /Mithras/
/// during your influence phase, you can search your crypt for 1 copy of
/// him, reveal it, and move it to your uncontrolled region (shuffle
/// afterward). During your unlock phase, you can add 1 blood to /Mithras/
/// or a Mithraic Mysteries member (the target must be controlled)." (1
/// pool.)
pub static THE_MITHRAEUM: CardDef = CardDef {
    name: "Mithraeum, London, The",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Controller,
            &[Requirement::NoVampireNamedButInCrypt("Mithras")],
            &[Effect::CryptNamedToUncontrolled("Mithras")],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetMithraic],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::BloodToTarget(1)],
            )
        },
    ],
    ..CARD
};

/// "Trifle. Put this card on a vampire you control who is not /Mithras/.
/// This vampire is a Mithraic Mysteries member. This vampire gets +1 vote
/// while you control /Mithras/. This vampire gets +1 intercept during
/// actions directed at /Mithras/ or a Mithraic Mysteries card or member. A
/// vampire can have only one Mithraic Cultist."
pub static MITHRAIC_CULTIST: CardDef = CardDef {
    name: "Mithraic Cultist",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetNotNamed("Mithras"),
                Requirement::TargetWithout(Holding::Named("Mithraic Cultist")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::MithraicMember),
                Effect::Layer(Modifier::HostVotesWhileControlling {
                    name: "Mithras",
                    n: 1,
                }),
                Effect::Layer(Modifier::HostInterceptVsMithraic(1)),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Followers of Set you control can put 1 corruption
/// counter on an ally or younger vampire controlled by your prey as a Ⓓ
/// action. If the action is successful and the number of your corruption
/// counters on the minion equals or exceeds their capacity or cost, you can
/// burn those counters to steal that minion." (3 pool.) The action requires
/// a Follower of Set (LSJ 20080604).
pub static CAVE_OF_APPLES: CardDef = CardDef {
    name: "Cave of Apples",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ControlledByPrey, Requirement::AllyOrYounger],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorClan("Ministry")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::CorruptTargetMayStealAtCapacity,
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Operation Antigen. An Operation Antigen ally you
/// control can lock this location to attempt to enter combat with a
/// vampire as a +1 stealth Ⓓ action. You can lock this location to add
/// enough life to an Operation Antigen ally you control to reach their
/// starting life. You can lock this location and burn 2 pool to cancel an
/// action card that targets an Operation Antigen card you control as it is
/// played; its cost is not paid." (2 pool.) Locked as the action is
/// declared, even if it fails (ANK 20221102); the cancel follows the cancel
/// rules (as-played window, LSJ 20061207; still played, ANK 20190104;
/// replaced normally, LSJ 20080630), reaches employ, recruit and political
/// action cards (ANK 20200813-2), not a card played by Piper (RTR
/// 20001020).
pub static MOBILE_HQ: CardDef = CardDef {
    name: "Mobile HQ, Operation Antigen",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::NotControlled,
                    Requirement::ActorReady,
                    Requirement::TargetVampire,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[
                    Requirement::YouControlThisCard,
                    Requirement::CardUnlocked,
                    Requirement::ActorAllyCard(OPERATION_ANTIGEN),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::LockSelf,
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyCard(OPERATION_ANTIGEN),
                    Requirement::TargetAllyHurt,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::NotInDamageResolution,
                ],
                &[Effect::LockSelf, Effect::BloodToTargetToStart(u8::MAX)],
            )
        },
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::PoolAtLeast(2),
                Requirement::PlayedActionCardAtYour(crate::library::Label::OperationAntigen),
            ],
            &[
                Effect::LockSelf,
                Effect::PayPool(2),
                Effect::CancelPlayed { refund: true },
            ],
        ),
    ],
    ..CARD
};

/// An Operation Antigen card.
const OPERATION_ANTIGEN: CardFilter = CardFilter::HasLabel(crate::library::Label::OperationAntigen);

/// "Unique location. +1 hand size. Minions you control can unlock after
/// resolution of a successful action to equip with a non-electronic,
/// non-vehicle, non-weapon equipment card from your hand; a minion can
/// unlock only once this way each turn. Non-electronic, non-vehicle,
/// non-weapon equipment cards cost minions you control -1 blood or pool to
/// equip." (2 pool.) The card's type read in hand (locations in play
/// included, ANK 20220824); the reduction always (ANK 20221026).
pub static BRITISH_MUSEUM: CardDef = CardDef {
    name: "British Museum, London, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::HandSize(1)),
            Effect::Layer(Modifier::PlainEquipDiscount(1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Controller,
        &[
            Requirement::ActionSuccessful,
            Requirement::OtherActingControlled,
            Requirement::PlainEquipFromHandOncePerTurn,
        ],
        &[Effect::UnlockActing],
    )],
    ..CARD
};

/// "Unique location. You can lock this location to reduce the cost of an
/// action card a vampire you control plays by 1 blood (this location is not
/// locked if that card is canceled as it is played). Vampires can steal this
/// location as a Ⓓ action." Any action card's blood, not its pool (ANK
/// 20181007); not for an ally playing as a vampire (ANK 20200605); from the
/// announcement to just before the cost is paid, announced with the card if
/// it is otherwise unaffordable (ANK 20230620, ANK 20170605, LSJ 20090705,
/// LSJ 20030917, ANK 20230621) — as the action resolves too (rules-qa
/// 36.1). A card played otherwise than as an action (Piper's ally) takes it
/// too (ANK 20230824, RTR 20070707; rules-qa 36.5).
pub static THE_LINE: CardDef = CardDef {
    name: "Line, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::CostSource(CostSource::Line)),
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OwnActionCardCosts(CostSource::Line),
            ],
            &[Effect::LockSelf, Effect::ReduceActionBlood(1)],
        ),
        steal_this(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Unique location. During your master phase, you can put a ghoul (ally or
/// retainer) from your hand on this location, face up and out of play.
/// Tzimisce you control can play cards from this location as if from your
/// hand (requirements and cost apply as normal)." Put there, a card is
/// replaced; played from there, not (rules-qa 37.1).
pub static FLESHFORGE_CHAMBER: CardDef = CardDef {
    name: "Fleshforge Chamber",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::PlayableFromStore("Tzimisce")],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::HasLabel(crate::library::Label::Ghoul),
        }),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::StorePickedFromHand],
        )
    }],
    ..CARD
};

/// "Unique location. Lock to get +1 hand size this turn. Lock during your
/// influence phase to get +1 transfer." (Gangrel or Gangrel antitribu:
/// either clan, ANK 20190203.) The hand size lock is untimed (rules-qa
/// 7.7); the transfer lock may come at any moment of the phase (RTR
/// 20180303). One lock, so one of the two a turn.
pub static ENNOIAS_THEATER: CardDef = CardDef {
    name: "Ennoia's Theater",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::HandSizeBonusUntilEndOfTurn(1)],
        ),
        mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::GainTransfers(1)],
        ),
    ],
    ..CARD
};

/// "Unique. Put this card in play; it becomes a unique mortal ally with 1
/// life, 0 strength and 0 bleed. During your unlock phase, you can burn
/// Jake to add up to 4 blood to a ready vampire with no blood." Not an ally
/// in the ash heap (LSJ 20071014); his starting life is 1 (LSJ
/// 20030520-2). Any Methuselah's vampire; the amount chosen as the burn is
/// used (1 to 4, excess over capacity draining).
pub static JAKE_WASHINGTON: CardDef = CardDef {
    name: "Jake Washington",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::BecomesAlly(crate::library::Body {
            life: 1,
            strength: 0,
            bleed: 0,
        })],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::BloodAtMost(0),
            ],
        ),
        terms: Some(Terms::Count { min: 1, max: 4 }),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::BurnSelf, Effect::BloodToTargetX],
        )
    }],
    ..CARD
};

/// "Only one Ashur Tablets can be played each turn. Put this card in play.
/// If you control three copies of this card, remove all copies in play
/// (even controlled by other Methuselahs) from the game to gain 3 pool and
/// choose up to thirteen library cards from your ash heap; move one of the
/// chosen cards to your hand and shuffle the others into your library."
/// Playable with an empty ash heap (PIB 20130119); the cards chosen only
/// as the third copy enters play (LSJ 20091030); the one to hand is shown
/// (LSJ 20081129).
pub static ASHUR_TABLETS: CardDef = CardDef {
    name: "Ashur Tablets",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisTurn],
        &[Effect::PutInPlay, Effect::AshurTablets],
    )],
    ..CARD
};

/// "Out-of-turn. Boon. Give pool to a Methuselah with no pool to keep them
/// in the game, and put this card in play. During each of their unlock
/// phases, you can steal 1 pool from that Methuselah. You gain any victory
/// point gained by that Methuselah instead of them, until you are being
/// ousted or until you have gained 1 victory point from this card. Burn
/// this card after you have gained 1 victory point from this card."
/// Played in the decision point before an oust, on another Methuselah's
/// turn; the pool given covers what they owe (RTR 19970630);
/// several Boons reserve a series of VPs (RTR 19951017), half points going
/// to the Boon player (RTR 19991206); a prey ousted with the target by the
/// same effect scores for the Boon player, the target keeping the 6 pool
/// (LSJ 20021029); a Boon on one's predator gives nothing as one is ousted
/// (RTR 20000501).
pub static LIFE_BOON: CardDef = CardDef {
    name: "Life Boon",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Seat,
            &[
                Requirement::NotSelf,
                Requirement::TargetSeatOusting,
                Requirement::CanSaveTarget,
            ],
        ),
        terms: Some(Terms::BoonPool),
        ..mode_of(
            &[Window::Ousting],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[Effect::PutInPlay, Effect::GiveBoonPool],
        )
    }],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Controller,
        &[Requirement::BoonTargetActive],
        &[Effect::StealPoolFromBoonTarget],
    )],
    ..CARD
};

/// "Unique location. +1 hand size. Lock to give a vampire with capacity 8 or
/// more +1 stealth." Any acting vampire, another Methuselah's included; "you"
/// in card text is its controller, who locks it (rules-qa 49.5). Used when
/// stealth is needed, holding the impulse in the stealth and intercept
/// rotation (KRCG News Radio; rules-qa 50.4): not "even if stealth is not yet
/// needed" (Creepshow Casino). The hand size is suspended while contested (ANK
/// 20221028, Elder Library).
pub static MONASTERY_OF_SHADOWS: CardDef = CardDef {
    name: "Monastery of Shadows",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::HandSize(1))],
    )],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::ActingCapacityAtLeast(8),
            Requirement::StealthNeeded,
        ],
        &[Effect::LockSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "Put this card on a ready justicar or Inner Circle member and lock
/// them. During this vampire's unlock phase, they burn 5 blood. If they
/// cannot burn the blood, they are burned; otherwise, their controller
/// moves this card to another justicar or Inner Circle member, or burns
/// this card if there are no others." All or nothing on the 5 blood, in
/// torpor too; the move does not lock, may go to the same Methuselah's
/// other one (rules-qa 49.4) or to one in torpor (ANK 20210109). The card
/// stays its player's: the rider fires in the host's controller's unlock
/// phase.
pub static FEAR_OF_MEKHET: CardDef = CardDef {
    name: "Fear of Mekhet",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetTitleIn(&[TitleClass::Justicar, TitleClass::InnerCircle]),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::LockTarget],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::HostBurnsBloodOrBurnedThenMoves(5)],
    }],
    ..CARD
};

/// "Unique location. You can lock this location to lock a Toreador. If you
/// control the Prince of Paris, you can lock this location to lock a
/// minion. Minions can steal this location as a Ⓓ action." (Toreador.) Its
/// controller's, holding the impulse: any time, between two actions of
/// another's turn too, as the active Methuselah passes it (ANK 20210608;
/// rules-qa 51.4); a minion attempting to block locked by it fails its
/// block (LSJ 20010702).
pub static THE_LOUVRE: CardDef = CardDef {
    name: "Louvre, Paris, The",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetClan("Toreador")]),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf, Effect::LockTarget],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[]),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::ControlsPrinceOf("Paris"),
                ],
                &[Effect::LockSelf, Effect::LockTarget],
            )
        },
        steal_this(&[Requirement::OthersControlThisCard]),
    ],
    ..CARD
};

/// "Unique. Requires a justicar or Inner Circle member. Put this card in
/// play with 4 counters. During a political action performed by a
/// Camarilla vampire you control or its polling step, you can burn 1
/// counter from this card to give the acting vampire +1 stealth or to give
/// each non-Camarilla vampire -1 vote. If this card has no counters, burn
/// it." Unique, a "during" ability: one use each political action — any,
/// a card's or a granted one (Anarch Revolt), not a blood hunt — the
/// stealth (when needed) or the vote penalty, which reaches votes already
/// cast, a vampire's votes stopping at 0 (ANK 20251125; rules-qa 51.2).
pub static CAMARILLA_CONCLAVE: CardDef = CardDef {
    name: "Camarilla Conclave",
    modes: &[master_in_play(
        &[Requirement::ControlsReadyTitled(&[
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ])],
        &[Effect::PutInPlay, Effect::EnterWithCounters(4)],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Controller,
                &[
                    Requirement::CountersAtLeast(1),
                    Requirement::IsPolitical,
                    Requirement::OtherActingControlled,
                    Requirement::ActingVampire,
                    Requirement::ActingSectIn(&[Sect::Camarilla]),
                    Requirement::StealthNeeded,
                ],
                &[
                    Effect::RemoveCounter(1),
                    Effect::AddStealth(1),
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[
                    Requirement::CountersAtLeast(1),
                    Requirement::PollingStep,
                    Requirement::OtherActingControlled,
                    Requirement::ActingVampire,
                    Requirement::ActingSectIn(&[Sect::Camarilla]),
                ],
                &[
                    Effect::RemoveCounter(1),
                    Effect::NonCamarillaVotesMinus(1),
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
    ],
    ..CARD
};

static BLACK_FOREST_BASE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::CallerGainsPool(2),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Unique location. Requires a ready Sabbat vampire. Once each turn, a
/// Sabbat vampire can call a referendum to have their controller gain 2
/// pool as a +1 stealth political action. Changeling allies can burn this
/// location as a +1 stealth Ⓓ action." Any Methuselah's Sabbat vampire;
/// once each turn by any (ANK 20180719-4: each player's turn), counted as
/// attempted, blocked or not (LSJ 20091224); an action requiring a Sabbat
/// vampire (LSJ 20080604). The burn directed at the location's controller
/// (LSJ 20090324), any Methuselah's changeling ally's (Mylan Horseed).
pub static BLACK_FOREST_BASE: CardDef = CardDef {
    name: "Black Forest Base",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadySect(&[Sect::Sabbat])],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::ActionDeclarePolitical],
                Actor::ActingCandidate,
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
                ],
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::AddStealth(1),
                    Effect::CallReferendum(&BLACK_FOREST_BASE_REFERENDUM),
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorSubtype(Label::Changeling)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::AddStealth(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Only one Día de los Muertos can be played in a game. The first
/// referendum a Sabbat vampire you control calls on this turn passes
/// automatically (skip the polling step)." (1 pool.) The first called this
/// turn, Día played before it (rules-qa 52.3); no "during a political
/// action" or "during a referendum" effect is played in it, and a margin
/// it passes by is none (LSJ 19980107).
pub static DIA_DE_LOS_MUERTOS: CardDef = CardDef {
    name: "Día de los Muertos",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGame],
        &[Effect::AutoPassFirstSabbatReferendum],
    )],
    ..CARD
};

/// "Unique. Put this card in play. After a vampire who follows the Path of
/// Cathari you control bleeds, if the bleed is successful (for 1 or more),
/// add 1 counter to this card; otherwise, burn 1 counter from this card.
/// After a vampire who follows the Path of Cathari you control performs an
/// action, you can burn 2 counters from this card to unlock them." (Path
/// of Cathari.) A blocked bleed is unsuccessful; both in one window, the
/// controller's order: the unlock may take the bleed's counter first, or
/// come before the one burned (rules-qa 53.6).
pub static FORWARD_MOMENTUM: CardDef = CardDef {
    name: "Forward Momentum",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    // "After … performs an action, you can": once after it (rules-qa 16.1).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::OtherActingControlled,
                Requirement::ActingFollowsPath("Cathari"),
                Requirement::CountersWithBleedGainAtLeast(2),
            ],
            &[
                Effect::TakeBleedGain,
                Effect::RemoveCounter(2),
                Effect::UnlockActing,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::OwnBleedEnds,
        scope: RiderScope::Controller,
        requires: &[Requirement::ActingFollowsPath("Cathari")],
        effects: &[Effect::BleedOutcomeCounters],
    }],
    ..CARD
};

/// "Unique location. Sabbat vampires you control get +1 hunt." (2 pool.)
/// Hunts of other kinds too, the blood from their target (RTR 20030519),
/// from the bank for one with none (Psychophagia; rules-qa 53.8).
pub static HUNGRY_COYOTE: CardDef = CardDef {
    name: "Hungry Coyote, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::OwnSectHunt(Sect::Sabbat, 1)),
        ],
    )],
    ..CARD
};

/// "Unique. Put this card on a ready vampire you control. This vampire gets
/// +1 strength. This vampire gets +1 stealth during diablerie actions. This
/// vampire cannot recruit allies or employ retainers." (1 pool.) Its
/// recruit and employ action cards (rules-qa 54.8).
pub static DEPRAVITY: CardDef = CardDef {
    name: "Depravity",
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
                Effect::PutOnTarget,
                strength_on_bearer(1),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: 1,
                    during: &[ActionKind::Diablerie],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::HostCannotRecruitOrEmploy),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Hunting ground. During your unlock phase, a ready
/// vampire you control who follows the Path of Death and the Soul can gain
/// 1 blood, or a wraith or zombie ally you control can gain 1 life, not to
/// exceed its starting life. A vampire can gain blood from only one hunting
/// ground each turn." (2 pool; Path of Death and the Soul.) One of the two
/// each phase.
pub static BURIAL_SITE_HUNTING_GROUND: CardDef = CardDef {
    name: "Burial Site Hunting Ground",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        hunting_ground_pick!(
            1,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::NotHuntingGroundFed,
                Requirement::TargetFollowsPath("Death and the Soul"),
            ]
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(WRAITH_OR_ZOMBIE_LABELS),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[],
                &[Effect::HuntingGroundLife(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique location. After a zombie (ally or retainer) you control is
/// burned, you can add 1 counter to this location. During a bleed action,
/// you can burn 1 counter from this location to give a zombie ally you
/// control +1 bleed." (Path of Death and the Soul.) The counter its
/// controller's choice, never worse to add (rules-qa 55.6).
pub static CURSED_ABATTOIR: CardDef = CardDef {
    name: "Cursed Abattoir",
    modes: &[LOCATION],
    // "During a bleed action": once in it (6.6).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Controller,
            &[
                Requirement::CountersAtLeast(1),
                Requirement::IsBleed,
                Requirement::OtherActingControlled,
                Requirement::ActingAllyOf(ZOMBIE),
            ],
            &[Effect::RemoveCounter(1), PLUS_ONE_BLEED],
        )
    }],
    riders: &[Rider {
        hook: Hook::OwnZombieBurned,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::MayAddCounter],
    }],
    ..CARD
};

/// "Unique location. Lock to move blood, equipment and/or retainers between
/// any two ready vampires you control. Cannot be used during an action."
/// (2 pool.) Untimed, not in response to an effect (LSJ 20010110, LSJ
/// 20050111); between two actions of another Methuselah's turn too (ANK
/// 20210608); not during an action, its blood hunt and after-resolution
/// damage included (ANK 20171124, LSJ 20090722-2, LSJ 20030618), nor
/// between an action's combats (ANK 20170918-2). From one vampire to the
/// other each use; more blood than the receiver can hold goes to the bank
/// (ANK 20170804); no card onto a vampire barred from it (LSJ 19980831).
pub static HEIDELBERG_CASTLE: CardDef = CardDef {
    name: "Heidelberg Castle, Germany",
    modes: &[LOCATION],
    abilities: &[ModeDef {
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
                Requirement::NoActionUnderway,
                Requirement::ControlsReadyVampires(2),
            ],
            &[
                Effect::LockSelf,
                Effect::MoveBetweenVampires(Moves {
                    retainers: true,
                    sect: None,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Location. This card comes into play with 1 counter for each Anarch you
/// control. After an Anarch comes into play under your control, or after a
/// vampire you control becomes Anarch, add 1 counter to this card. An
/// Anarch you control can use these counters to pay some or all of the
/// blood or pool cost of an equipment they equip." Anarch Convert: a
/// counter as he enters play, before his ability, and a second as he makes
/// a non-Anarch vampire Anarch (ANK 20210410).
pub static HACKERSPACE: CardDef = CardDef {
    name: "Hackerspace",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwnAnarch,
            Effect::Layer(Modifier::CostSource(CostSource::Hackerspace)),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::XCounters),
        ..mode_of(
            &[Window::ActionDuring, Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::CountersAtLeast(1),
                Requirement::OwnActionCardCosts(CostSource::Hackerspace),
            ],
            &[Effect::PayActionWithCountersX],
        )
    }],
    riders: &[Rider {
        hook: Hook::OwnAnarchArrives,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

discipline_master!(AUSPEX, "Auspex", "aus");

/// "Unique. Put this card on a Ventrue with capacity 8 or more. This Ventrue
/// gets +1 intercept and +1 vote. This Ventrue can force any vampire to
/// yield a contested title as a +1 stealth Ⓓ action." Any Methuselah's
/// Ventrue, as Charisma's; the action requires a Ventrue with capacity 8
/// or more, read live (LSJ 20080604). The vote is no title.
pub static EPHOR: CardDef = CardDef {
    name: "Ephor",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Ventrue"),
                Requirement::TargetCapacityAtLeast(8),
            ],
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
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Votes,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetTitleContested,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[
                Requirement::ActorIsHost,
                Requirement::ActorClan("Ventrue"),
                Requirement::ActorCapacityAtLeast(8),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TargetYieldsTitle,
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Lock this card to move a library
/// card from your prey's ash heap to this card, face down. You may look at
/// that card at any time. You may play the card from the Fragments as if
/// playing it from your hand (requirements and cost, if any, apply as
/// normal). When that card is burned, remove it from the game instead. Only
/// 1 card can be on this card at a time. Any vampire with a capacity above
/// 4 can steal the Fragments (and any card on it) for his or her controller
/// as a Ⓓ action." Locked at any impulse, during an action too (ANK
/// 20200616), the card picked seen by all (ANK 20200523); played from it,
/// not replaced (LSJ 20081126); the card leaving with the Fragments is
/// burned (LSJ 20021128). The card stays its owner's: removed to their
/// removed cards, returned to their hand (rules-qa 60.19).
pub static ERCIYES_FRAGMENTS: CardDef = CardDef {
    name: "Erciyes Fragments, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::PlayableFromStore(""),
            Effect::StoredRemovedWhenBurned,
        ],
    )],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::StoreEmpty,
                Requirement::PreyAshNotEmpty,
            ],
            &[Effect::LockSelf, Effect::StoreFromPreyAsh],
        ),
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::ActorCapacityAtLeast(5),
        ]),
    ],
    ..CARD
};

hunting_ground!(CORPORATE_HUNTING_GROUND, "Corporate Hunting Ground");

/// "Do not replace until your discard phase. Burn 7 cards from the top of
/// your library to gain 3 pool." Not playable with fewer than 7 cards in
/// the library (LSJ 20070901); replaced as this turn's discard phase begins
/// (rules-qa 8.4).
pub static LIQUIDATION: CardDef = CardDef {
    name: "Liquidation",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::LibraryAtLeast(7)],
        &[Effect::BurnLibraryTop(7), Effect::GainPool(3)],
    )],
    ..CARD
};

/// "Master: unique location. Requires a ready anarch. Lock when an anarch
/// announces a hunting action. If that action is successful, the anarch
/// gains an additional blood." Any Methuselah's anarch (rules-qa 49.5),
/// the lock its controller's option (rules-qa 63.12); a hunt bonus of the
/// action — a blocked hunt gains nothing, nor one at capacity (LSJ
/// 20050720-2: successful, but no blood to add to).
pub static HOSPITAL_FOOD: CardDef = CardDef {
    name: "Hospital Food",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Anarch])],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::IsHunt,
            Requirement::ActingSectIn(&[Sect::Anarch]),
        ],
        &[Effect::LockSelf, Effect::HuntBonusThisAction(1)],
    )],
    ..CARD
};

/// "Master: Discipline. Trifle. Put this card on a Laibon or on a vampire with
/// Protean [pro]. This vampire gains one level of Abombwe [abo]. Capacity
/// increases by 1: the vampire is one generation older. Cannot be placed on a
/// vampire with superior Abombwe [ABO]." Any Methuselah's vampire (as the other
/// Discipline cards); its requirements ignored when put on rather than played
/// (LSJ 20051116-2: Childe of the Revolution's search).
pub static ABOMBWE: CardDef = CardDef {
    name: "Abombwe",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::AnyOf(&[
                    &[Requirement::ActorSectIn(&[Sect::Laibon])],
                    &[Requirement::TargetDiscipline("pro")],
                ]),
                Requirement::TargetNotSuperior("abo"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("abo")),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a vampire with capacity above 6. This vampire
/// cannot have or use any ranged weapons except the Ivory Bow. (If he or
/// she currently has any, they are burned.)" (1 pool.) Any Methuselah's
/// vampire; every weapon with a ranged strike (LSJ 20060825).
pub static ANACHRONISM: CardDef = CardDef {
    name: "Anachronism",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtLeast(7),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::NoRangedWeaponsExcept("Ivory Bow")),
                Effect::BurnRangedWeaponsOnTarget {
                    except: "Ivory Bow",
                },
            ],
        )
    }],
    ..CARD
};

/// "Put this card in play with 1 blood for each Giovanni you control.
/// During your master phase, you can move 1 blood from this card to a
/// Giovanni you control. Burn this card if it has no blood. Any non-Ventrue
/// minion can burn this card as a Ⓓ action." (Giovanni.) Its blood kept as
/// counters (Ravnos Carnival's shape); once each master phase ("during",
/// rules-qa 6.6).
pub static ACQUIRED_VENTRUE_ASSETS: CardDef = CardDef {
    name: "Acquired Ventrue Assets",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwn {
                clans: &["Giovanni"],
                allies: &[],
            },
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Giovanni"),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::CountersAtLeast(1)],
                &[
                    Effect::CounterToTargetBlood,
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
        burn_this_by(&[Requirement::ActorNotClan("Ventrue")]),
    ],
    ..CARD
};

/// "Unique master. Put this card into play. During your unlock phase, lock
/// this card or burn 1 pool. You may lock this card to cancel a
/// non-out-of-turn master card played by another Methuselah as that card
/// is played. That card has no effect (no cost is paid), and that
/// Methuselah gains another master phase action." The cancel at once, as
/// the card is played (LSJ 20061207); still played (ANK 20190104).
pub static BLEEDING_THE_VINE: CardDef = CardDef {
    name: "Bleeding the Vine",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::PlayedCardIsMaster,
            Requirement::PlayedByOtherSeat,
            Requirement::PlayedNotOutOfTurn,
        ],
        &[
            Effect::LockSelf,
            Effect::CancelPlayed { refund: true },
            Effect::CanceledGetsMasterAction,
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::LockOrBurnPool(1)],
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Move 3 blood from the blood bank
/// to the Blood Puppy. During your unlock phase, you can move a blood from
/// the Puppy to your pool, move a blood from the blood bank to the Puppy,
/// or burn the Puppy to move all its blood to your pool. Any minion can
/// burn the Puppy and all the blood on it as a Ⓓ action." Its blood kept
/// as counters; one of the three each unlock phase ("during", rules-qa
/// 6.6).
pub static BLOOD_PUPPY: CardDef = CardDef {
    name: "Blood Puppy",
    modes: &[master_in_play(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(3)],
    )],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[Effect::CounterToPool],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::AddCounter(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[],
            &[Effect::CountersToPool, Effect::BurnSelf],
        ),
        burn_this_by(&[]),
    ],
    ..CARD
};

/// "Unique master. Put this card in play. If any of your vampires are
/// blocked, burn Millicent and your acting vampire (without combat). During
/// your discard phase, your predator takes control of Millicent." The burn
/// ordered with the other "if blocked" effects, before any other card
/// (ANK 20220116).
pub static MILLICENT_SMITH: CardDef = CardDef {
    name: "Millicent Smith, Puritan Vampire Hunter",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    riders: &[
        Rider {
            hook: Hook::OwnVampireBlocked,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnSelf, Effect::BurnActingMinion],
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

hunting_ground!(BASE_HUNTING_GROUND, "Base Hunting Ground");

/// "Master: unique location. Lock to add 1 blood from the blood bank to a
/// Laibon in your uncontrolled region." (3 pool.) Untimed: any moment its
/// controller has the impulse.
pub static MBARE_MARKET_HARARE: CardDef = CardDef {
    name: "Mbare Market, Harare",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::BloodToUncontrolledTarget(1)],
        )
    }],
    ..CARD
};

discipline_master!(DEMENTATION, "Dementation", "dem");

/// "Master. Move the top card from your crypt to your uncontrolled
/// region." Not with an empty crypt (RTR 20000501, LSJ 20070411-2).
pub static EFFECTIVE_MANAGEMENT: CardDef = CardDef {
    name: "Effective Management",
    modes: &[master_in_play(
        &[Requirement::CryptNotEmpty],
        &[Effect::CryptTopToUncontrolled],
    )],
    ..CARD
};

/// "Trifle. Put this card on a ready Blood Brother you control. This Blood
/// Brother gets +1 level of Sanguinus [san]." No capacity with it (as Ritual
/// Goblet's level).
pub static BLOOD_BUFF: CardDef = CardDef {
    name: "Blood Buff",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Blood Brother"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerDisciplineLevel("san")),
            ],
        )
    }],
    ..CARD
};

/// "Master: unique location. Lock to give any minion +1 intercept for the
/// current action." Its controller's, with the impulse (ANK 20200607): any
/// Methuselah's minion attempting to block, once it needs intercept (D15),
/// for the rest of the action.
pub static LONDON_EVENING_STAR: CardDef = CardDef {
    name: "London Evening Star, Tabloid Newspaper",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::AnyAttemptNeedsIntercept,
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Out-of-turn. Cancel a minion card as it is played, its cost is not
/// paid, and put this card in play. That card cannot be played again this
/// turn. The next card played that would cancel another Methuselah's
/// minion card as it is played is canceled, its cost is not paid, and this
/// card is burned instead." Another Methuselah's card, as Direct
/// Intervention's; the cancel played immediately (LSJ 20061207); the card
/// still played (ANK 20190104).
pub static DARK_INFLUENCES: CardDef = CardDef {
    name: "Dark Influences",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[Requirement::NotOwnTurn, Requirement::PlayedCardIsMinionCard],
        &[
            Effect::CancelPlayed { refund: true },
            Effect::BarCanceledThisTurn,
            Effect::PutInPlay,
            Effect::CancelShield,
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Boon. Only usable if another Methuselah is being
/// bled by a minion you do not control and the bleed amount is 1 or more,
/// after blocks are declined. Put this card in play. You burn pool for this
/// bleed instead of the target Methuselah (and the bleed is still
/// successful), or this card if you don't burn at least 1 pool. If you are
/// about to be successfully bled, you can burn this card to have that
/// Methuselah burn pool instead of you (and the bleed is still
/// successful)." Not on a bleed already taken by another (RTR 19970630,
/// LSJ 19990218); then only "would be successful" plays (LSJ 20090205).
pub static MAJOR_BOON: CardDef = CardDef {
    name: "Major Boon",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::ActionBlocksDeclined],
        Actor::Methuselah,
        &[Requirement::BoonableBleed],
        &[Effect::PutInPlay, Effect::TakeBleedForTarget],
    )],
    abilities: &[mode_of(
        &[Window::ActionWouldBeSuccessful],
        Actor::Controller,
        &[Requirement::BleedAtYouUnboonedForOne],
        &[Effect::BurnSelf, Effect::BleedToRemembered],
    )],
    ..CARD
};

discipline_master!(FORTITUDE, "Fortitude", "for");

/// "Unique location. During your discard phase, you may lock this card and
/// burn 1 pool to unlock a vampire you control."
pub static METRO_UNDERGROUND: CardDef = CardDef {
    name: "Metro Underground",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::TargetLocked,
            ],
        ),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::PoolAtLeast(1)],
            &[Effect::LockSelf, Effect::PayPool(1), Effect::UnlockTarget],
        )
    }],
    ..CARD
};

hunting_ground!(FETISH_CLUB_HUNTING_GROUND, "Fetish Club Hunting Ground");

/// "Unique location. Requires a ready cardinal or regent. Hunting ground.
/// During your unlock phase, you may move 1 blood from the blood bank to
/// each of the two oldest ready vampires you control. A vampire can gain
/// blood from only one hunting ground card each turn." (3 pool.) Two ready
/// vampires needed (PIB 20130221); the oldest by capacity (rulebook
/// "Capacity"), a tie its controller's pick (rules-qa 69.1); one fed by
/// another hunting ground this turn gains nothing and still counts.
pub static GURCHON_HALL: CardDef = CardDef {
    name: "Gurchon Hall",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::ControlsReadyTitled(&[
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[Requirement::ControlsReadyVampires(2)],
        &[Effect::HuntingGroundTwoOldest],
    )],
    ..CARD
};

/// "Move any number of blood counters from your pool to 1 or more vampires
/// you control." Each vampire up to its capacity (rulebook: no more blood
/// than capacity), in torpor too; the last pool counter moved ousts.
pub static GIRD_MINIONS: CardDef = CardDef {
    name: "Gird Minions",
    modes: &[master_in_play(&[], &[Effect::PoolToVampires])],
    ..CARD
};

/// "Unique master. Requires a ready anarch. Put this card in play. When a
/// minion opposing an anarch in combat leaves the ready region, the
/// controller of that anarch may move a counter from the bank to a vampire
/// in his or her uncontrolled region. Any vampire may call a referendum to
/// burn this card as a +1 stealth political action." Whoever controls the
/// card, the Anarch's controller; both Anarchs of a combat leaving, both
/// controllers (ANK 20180627-2).
pub static FLAMES_OF_INSURRECTION: CardDef = CardDef {
    name: "Flames of Insurrection",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Anarch])],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    riders: &[Rider {
        hook: Hook::CombatOpponentOfAnarchLeft,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AnarchControllerMayBloodToUncontrolled(1)],
    }],
    ..CARD
};

/// "Unique. Put this card in play. During each Methuselah's unlock phase,
/// that Methuselah burns 1 pool unless they burn a vampire they control
/// with capacity 4 or more to burn this card." The active Methuselah's
/// choice as the rider resolves, in torpor or not.
pub static ANTEDILUVIAN_AWAKENING: CardDef = CardDef {
    name: "Antediluvian Awakening",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnPoolUnlessBurnVampire { pool: 1, cap: 4 }],
    }],
    ..CARD
};

/// "Master. All Methuselahs move any crypt cards in their uncontrolled
/// regions to their crypts. Any blood counters on them are moved to the
/// Methuselah's pool, and any cards on them are burned. Each Methuselah
/// shuffles his or her crypt and then moves as many cards from his or her
/// crypt to his or her uncontrolled region as he or she shuffled in. Only
/// one Kaymakli Nightmares may be played per game." All of them (LSJ
/// 20080229); a created vampire is no crypt card — it would go to the
/// crypt, so it is burned instead (LSJ 20041201-2) and not counted.
pub static KAYMAKLI_NIGHTMARES: CardDef = CardDef {
    name: "Kaymakli Nightmares",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGame],
        &[Effect::KaymakliNightmares],
    )],
    ..CARD
};

/// "Unique master. Put this card on a ready Toreador antitribu. This
/// vampire gets +2 strength." (2 pool.) Any Methuselah's (D11, rules-qa 49.5).
pub static THE_ART_OF_PAIN: CardDef = CardDef {
    name: "Art of Pain, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::TargetClan("Toreador antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Strength,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Unique. Put this card on a vampire with capacity 7 or more who entered
/// your ready region during your last influence phase. This vampire gets +2
/// bleed and +2 votes. Any vampire can call a referendum to burn this card
/// as a +1 stealth political action." (2 pool.) Not on one merged then,
/// merging not entering play (LSJ 20030519-2); its votes bonus votes
/// (Leadership Vacuum's count: ANK 20211009, LSJ 20040518-2).
pub static LEGENDARY_VAMPIRE: CardDef = CardDef {
    name: "Legendary Vampire",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtLeast(7),
                Requirement::TargetEnteredInYourLastInfluencePhase,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Votes,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    ..CARD
};

/// "Master. Search your library for a Gehenna event card. Show it to all
/// players and add it to your hand. Discard down to your hand size
/// afterward. Only one Fortschritt Library may be played per game." The
/// library shuffled afterward (rulebook "Search").
pub static FORTSCHRITT_LIBRARY: CardDef = CardDef {
    name: "Fortschritt Library",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[
            Requirement::NotPlayedThisGame,
            Requirement::LibraryAtLeast(1),
        ],
        &[Effect::SearchLibraryToHand {
            filter: CardFilter::Labeled(CardType::Event, Label::Gehenna),
            shown: true,
        }],
    )],
    ..CARD
};

/// "Master: unique location. You may lock this location to move a library
/// card from your ash heap to this location, face down. You may use a
/// master phase action to move a card from this location to the top of
/// your library. Any vampire may burn this location as a Ⓓ action."
/// (Harbinger of Skulls.) Locked at any impulse, as the Fragments; the card
/// picked seen by all (ANK 20200523).
pub static MAABARA: CardDef = CardDef {
    name: "Maabara",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::OwnAshNotEmpty],
            &[Effect::LockSelf, Effect::StoreFromOwnAsh],
        ),
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::StoreNotEmpty],
            &[Effect::SpendMasterPhaseAction, Effect::StoredToLibraryTop],
        ),
        burn_this_by(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Unique location. Lock to give a striking vampire you control +X
/// strength for that strike (usable after both combatants have chosen
/// their strike), where X is the number of votes the vampire has (e.g., a
/// prince gets +2 strength)." (2 pool; Ventrue.) A priscus's ballots give
/// none (RTR 19970630).
pub static ISLAND_OF_YIAROS: CardDef = CardDef {
    name: "Island of Yiaros",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::CombatBeforeResolution],
        Actor::ForOwnCombatant,
        &[Requirement::CardUnlocked, Requirement::ActorVampire],
        &[Effect::LockSelf, Effect::StrengthThisRoundVotes],
    )],
    ..CARD
};

discipline_master!(ANIMALISM, "Animalism", "ani");

/// "Put this card on a Toreador. If this Toreador is blocked, the blocking
/// minion's controller burns 1 pool before block resolution." Any
/// Methuselah's Toreador, in torpor too (no "ready"); copies add up (LSJ
/// 19980225); burned even if the action then ends (RTR 19991206).
pub static ACHING_BEAUTY: CardDef = CardDef {
    name: "Aching Beauty",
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

/// "Unique location. Each non-titled Toreador antitribu you control gets +1
/// vote. Any vampire can burn this card as a Ⓓ action that costs 1 blood."
pub static FOUNDATION_EXHIBIT: CardDef = CardDef {
    name: "Foundation Exhibit",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Toreador antitribu",
                stat: Stat::Votes,
                n: 1,
                own: true,
                titled: Titled::Untitled,
                during: &[],
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::PayBlood(1),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Unique location. Lock during your unlock phase to remove a ready minion
/// you control from the game and gain X pool, where X is their capacity or
/// cost." Ordered among the unlock-phase effects as the player wishes (ANK
/// 20170625); an X-cost ally's the X set when it was recruited (ANK
/// 20170716).
pub static KHOBAR_TOWERS: CardDef = CardDef {
    name: "Khobar Towers, Al-Khubar",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::RemoveTargetForPool],
        )
    }],
    ..CARD
};

/// "Each other Methuselah secretly chooses a number between 1 and 5
/// inclusive; you choose a number between 1 and 6 inclusive. Each
/// Methuselah holds a hand out with the chosen number of counters in it.
/// Reveal the choices simultaneously. Each Methuselah gains the amount of
/// pool they chose unless another Methuselah chose exactly 1 less than
/// they did, in which case, they burn that amount of pool instead."
/// (Malkavian.) Each pick hidden from the others until the last; the
/// gains and burns at once.
pub static GAME_OF_MALKAV: CardDef = CardDef {
    name: "Game of Malkav",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::GameOfMalkav],
    )],
    ..CARD
};

/// "Unique master. Put this card in play. Lock to cancel the votes and
/// ballots of any vampire during the referendum of a political action."
/// (1 pool.) The vampire made to abstain, as Quentin's text reads it.
pub static DEMONSTRATION: CardDef = CardDef {
    name: "Demonstration",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::NotAbstaining],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::PollingStep],
            &[
                Effect::LockSelf,
                Effect::Abstain {
                    lock: false,
                    burn: 0,
                },
            ],
        )
    }],
    ..CARD
};

/// "Only one Festivo dello Estinto can be played in a game. Put this card in
/// play. Sabbat vampires get -1 stealth during hunt actions. Sabbat
/// vampires successfully hunting gain enough blood from the blood bank to
/// reach full capacity. During your unlock phase, burn this card." (1
/// pool.) Every Methuselah's; card hunts too, from the bank, not the hunt's
/// target (RTR 20030519); a hunt gaining no blood is not successful (LSJ
/// 20050720-2).
pub static FESTIVO_DELLO_ESTINTO: CardDef = CardDef {
    name: "Festivo dello Estinto",
    modes: &[master_in_play(
        &[Requirement::NotPlayedThisGame],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::SectStat {
                sect: Sect::Sabbat,
                stat: Stat::Stealth,
                n: -1,
                during: &[ActionKind::Hunt],
            }),
            Effect::Layer(Modifier::SectHuntToCapacity(Sect::Sabbat)),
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

/// "Master: trifle. Put this card on any Black Hand vampire. This vampire
/// may lock this card to prevent 1 damage in combat or to gain a blood. This
/// card doesn't unlock as normal. This vampire may burn a blood to unlock
/// this card during his or her unlock phase." Any Methuselah's vampire
/// (D11); its controller chooses to use it (ANK 20210309-3); the master
/// card stays its player's (rules-qa 7.5).
pub static CORPORAL_RESERVOIR: CardDef = CardDef {
    name: "Corporal Reservoir",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorBlackHand],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::CardDoesNotUnlock),
            ],
        )
    }],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::CardUnlocked, Requirement::DamagePending],
            &[Effect::LockSelf, Effect::Prevent(1)],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::AddHostBlood(1)],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::CardLocked, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockSelf],
        ),
    ],
    ..CARD
};

/// "Master: unique location. Each of your predator and prey burns 1 pool
/// during his or her unlock phase for each Hunting Ground he or she
/// controls. Any minion may burn this card as a Ⓓ action." Read as it
/// applies; in a two-player game the one rival once; any Methuselah's
/// minion may burn it, its controller's undirected (rules-qa 6.8).
pub static ARCANUM_CHAPTERHOUSE: CardDef = CardDef {
    name: "Arcanum Chapterhouse, Alexandria",
    modes: &[LOCATION],
    abilities: &[burn_this_by(&[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::PredatorOrPrey,
        requires: &[],
        effects: &[Effect::BurnPoolPerHuntingGround],
    }],
    ..CARD
};

/// "Master. Take control of a ready Malkavian that another Methuselah
/// controls until your next unlock phase." Back as that unlock phase begins,
/// before any unlock (ANK 20200629-2), whatever its clan by then (ANK
/// 20221208-2), as it is, in torpor too (LSJ 20010119); removed from the
/// game if its Methuselah was ousted, or if its holder is (ANK 20181110).
pub static MALKAVIAN_DEMENTIA: CardDef = CardDef {
    name: "Malkavian Dementia",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Malkavian"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::TakeControlOfTargetUntilUnlock],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Unlocked Malkavians can take
/// actions in any Methuselah's minion phase (follow normal sequencing
/// rules). Any minion can burn this card as an action that any unlocked
/// Malkavian (in addition to the normally eligible blockers) can attempt to
/// block." Any Methuselah's Malkavians (D11), as the Methuselah whose phase
/// it is ends it (Enkil Cog's moment, rules-qa 49.6); in torpor too, to
/// leave it (RTR 19950509); with no blood, a hunt (LSJ 20060508); no
/// non-Malkavian takes such an action over (LSJ 19981007); a locked
/// Malkavian woken may block its burn (LSJ 20041022-2).
pub static MADNESS_NETWORK: CardDef = CardDef {
    name: "Madness Network",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay, Effect::ClanBlocksItsBurn("Malkavian")],
    )],
    abilities: &[
        mode_of(
            &[Window::OthersMinionPhaseEnd],
            Actor::UnlockedOutOfCombat,
            &[Requirement::ActorClan("Malkavian")],
            &[Effect::ActorTakesAnyAction],
        ),
        burn_this_by(&[]),
    ],
    ..CARD
};

/// "Unique master. Choose a Methuselah and put this card in play under the
/// control of the chosen Methuselah. The controller of this card burns 1
/// pool during each of his or her unlock phases. Each time a new Methuselah
/// gets the Edge, the current controller of this card chooses any
/// Methuselah, and that chosen Methuselah takes control of this card." Any
/// Methuselah, its player too (D11); only a Methuselah getting the Edge who
/// had not it moves it (LSJ 19971006).
pub static CURSE_OF_NITOCRIS: CardDef = CardDef {
    name: "Curse of Nitocris",
    modes: &[ModeDef {
        target: target(TargetKind::Seat, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutInPlay, Effect::TargetSeatTakesCard],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::BurnPool(1)],
        },
        Rider {
            hook: Hook::GainsEdgeAnew,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ControllerGivesCard],
        },
    ],
    ..CARD
};

hunting_ground!(INSTITUTION_HUNTING_GROUND, "Institution Hunting Ground");

/// "Master: unique location. Lock during your unlock phase to burn a
/// vampire in torpor with no blood." (Harbinger of Skulls; 1 pool.) Any
/// Methuselah's vampire (D11); the lock its limit.
pub static CREMATORIUM: CardDef = CardDef {
    name: "Crematorium",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetInTorpor,
                Requirement::BloodAtMost(0),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::BurnTargetMinion],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. Once each action, if a Giovanni you
/// control is about to successfully bleed your prey, you can remove seven
/// cards in your ash heap from the game to give that action +1 bleed."
/// Only as the bleed would succeed (LSJ 20050422, rules-qa 24.2), not
/// counted against the limit (no "(limited)"); a redirected bleed is not
/// against the prey (rules-qa 50.3).
pub static DIS_PATER: CardDef = CardDef {
    name: "Dis Pater",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionWouldBeSuccessful],
            Actor::Controller,
            &[
                Requirement::OwnActing,
                Requirement::ActingClan("Giovanni"),
                Requirement::IsBleed,
                Requirement::BleedAgainstPrey,
                Requirement::AshAtLeast(7),
            ],
            &[Effect::RemoveOwnAshCards(7), bleed(1, false)],
        )
    }],
    ..CARD
};

hunting_ground!(MORGUE_HUNTING_GROUND, "Morgue Hunting Ground");

/// "Master: unique location. Weapons cost an additional pool." Every
/// Methuselah's weapon, a blood-cost one adding 1 pool, through the cost
/// layers (Concealed Weapon reads the cost so raised: LSJ 20040701).
pub static CENTRALIZED_BACKGROUND_CHECK: CardDef = CardDef {
    name: "Centralized Background Check",
    modes: &[ModeDef {
        effects: &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::LabelPoolSurcharge {
                label: Label::Weapon,
                pool: 1,
                while_host_ready: false,
            }),
        ],
        ..LOCATION
    }],
    ..CARD
};

/// "Unique. Put this card on a Red List Anarch vampire. This vampire is
/// infernal, Bahari, and gets +2 votes. During this vampire's minion phase,
/// their controller can unlock a ready Anarch they control." Not a card
/// requiring an Anarch (ANK 20220718: no Mata Hari); any Methuselah's
/// vampire; Bahari a bare trait (no pool card reads it); the unlock once
/// in the phase (the "during" template, rules-qa 58.7), the vampire in
/// torpor too (D25).
pub static INFAMOUS_INSURGENT: CardDef = CardDef {
    name: "Infamous Insurgent",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetRedList,
                Requirement::TargetAnarch,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerInfernal),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Votes,
                    n: 2,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetAnarch,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::OwnMinionPhase],
            &[Effect::UnlockTarget],
        )
    }],
    ..CARD
};

/// "Master. Contract. Trifle. Put this card on any ready minion and choose a
/// Black Hand vampire. That Black Hand vampire may enter combat with the
/// minion with this card as a +1 stealth Ⓓ action unless they are
/// controlled by the same Methuselah." The vampire chosen as it is played
/// (rules-qa 28.5), any Methuselah's, in play; the trifle's action even if
/// it contests (RBK contested-cards).
pub static HAND_CONTRACT: CardDef = CardDef {
    name: "Hand Contract",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::TargetTakesContracts],
        ),
        terms: Some(Terms::AnyBlackHandVampire),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::BlackHandVampireInPlay],
            &[Effect::PutOnTarget, Effect::ChooseTermsMinion],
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

/// "Unique. Put this card in play with 1 counter for each Tremere and
/// Gargoyle you control. During an action, you can burn 1 counter from this
/// card to give a slave Gargoyle you control +1 bleed or +1 strength. Add 1
/// counter on this card after a Tremere or Gargoyle enters play during your
/// influence phase. Burn this card if it has no counters." (Tremere.) The
/// bleed only to a slave Gargoyle performing a bleed, before resolution,
/// before or after blocks are declined (ANK 20231124; owner: rules-qa
/// 84.4); the strength to any slave Gargoyle of its controller's at any
/// moment of an action, acting or blocking, in combat too (owner: 84.4),
/// for the action; once each action, either (the "during" template);
/// torpid ones counted (D28).
pub static ALVUSIA: CardDef = CardDef {
    name: "Alvusia",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwn {
                clans: &["Tremere", "Gargoyle"],
                allies: &[],
            },
        ],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionDuring, Window::ActionBlocksDeclined],
                Actor::AnyReadyVampire,
                &[
                    Requirement::ActorActing,
                    Requirement::IsBleed,
                    Requirement::ActorClan("Gargoyle"),
                    Requirement::ActorSlave,
                    Requirement::CountersAtLeast(1),
                    Requirement::YouControlThisCard,
                ],
                &[
                    Effect::RemoveCounter(1),
                    bleed(1, false),
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::AnyReadyVampire,
                &[
                    Requirement::ActionUnderway,
                    Requirement::ActorClan("Gargoyle"),
                    Requirement::ActorSlave,
                    Requirement::CountersAtLeast(1),
                    Requirement::YouControlThisCard,
                ],
                &[
                    Effect::RemoveCounter(1),
                    Effect::ActorLasting(Lasting::Strength(1), crate::state::Expiry::Action),
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::OwnVampireEntersInInfluence,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounterForEnteringClan(&["Tremere", "Gargoyle"])],
    }],
    ..CARD
};

/// "Master: unique location. Trifle. Any minion may equip with any
/// non-location equipment card in any Methuselah's ash heap as an
/// undirected +1 stealth equip action (he or she must meet the requirements
/// of the card, if any). That action costs 1 additional pool if the minion
/// chooses a card from his or her controller's ash heap. Otherwise, the
/// action costs 1 less pool or blood (but never less than zero)." Any
/// Methuselah's minion; the card named as the action is announced (rules-qa
/// 32.12's choice), gone by resolution: no effect; not a card playable
/// once a game (LSJ 20040518); an equip action (rules-qa 78.28); a cost it
/// cannot pay: no effect, the card left (rules-qa 38.5); another
/// Methuselah's card stays theirs (to their ash heap if burned); the
/// trifle's action even if it contests (RBK contested-cards).
pub static FILCHWARES_PAWN_SHOP: CardDef = CardDef {
    name: "Filchware's Pawn Shop",
    trifle: true,
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::EquipFound),
            Effect::AddStealth(1),
            Effect::EquipFromAnyAsh,
        ],
    )],
    ..CARD
};

/// "Master. Put this card in play. A vampire you control may search your
/// library for a master: archetype and move 1 blood from the bank and that
/// card to himself or herself as a +1 stealth action that costs X pool
/// where X is the number of copies of that card on minions you control
/// (requirements and cost apply as normal)." The archetype chosen at
/// resolution among those it can take and pay for (rules-qa 9.3), X counted
/// then; the blood gained even with none to take (PIB 20110914).
pub static GUIDE_AND_MENTOR: CardDef = CardDef {
    name: "Guide and Mentor",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::YouControlThisCard],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchArchetypeOntoActor,
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Unique. Only usable when a ready titled vampire
/// controlled by another Methuselah is burned or sent to torpor. Usable
/// during your turn. Put this card in play and put X counters on this card
/// where X is the number of votes that vampire has. That Methuselah burns X
/// pool during each of his or her unlock phases. During his or her unlock
/// phase, if he or she controls a ready vampire with a capacity of 8 or
/// more or with a title, burn this card." The votes as it was ready, bonus
/// ones counted, conditional ones and priscus ballots not (ANK 20211009);
/// X fixed, counters changed later aside (ANK 20221024); the burn read
/// before the pool each unlock phase.
pub static LEADERSHIP_VACUUM: CardDef = CardDef {
    name: "Leadership Vacuum",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Seat,
            &[Requirement::NotSelf, Requirement::TargetSeatLostTitled],
        ),
        ..mode_of(
            &[Window::ReadyTitledLeft],
            Actor::Methuselah,
            &[],
            &[Effect::PutInPlay, Effect::RememberTargetSeatsVotes],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::ActiveIsAgainst],
        effects: &[
            Effect::BurnSelfIfActiveControlsReadyCapacityOrTitled(8),
            Effect::ActiveBurnsPoolFixedX,
        ],
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Lock to discard one card if you
/// control a ready Sabbat vampire. Lock to draw two cards if you control a
/// ready Black Hand vampire. During your discard phase, control of The
/// Admonitions passes counter-clockwise until it is controlled by a
/// Methuselah who controls a ready Sabbat vampire (or is burned if there
/// are none)." Untimed lock abilities, not as a card is played (RTR
/// 20040501, The Barrens'); drawn as far as the library holds (LSJ
/// 20060620), the hand then over its size discarded down; the only
/// Methuselah with a Sabbat vampire keeps it (LSJ 20031121).
pub static THE_ADMONITIONS: CardDef = CardDef {
    name: "Admonitions, The",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Any,
            }),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::ControlsReadySect(&[Sect::Sabbat]),
                ],
                &[Effect::LockSelf],
            )
        },
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ControlsReadyBlackHand,
            ],
            &[Effect::LockSelf, Effect::DrawThenDiscardDown(2)],
        ),
    ],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PassesToSect(Sect::Sabbat)],
    }],
    ..CARD
};

/// "Master: location. You may lock this card during your master phase to
/// transfer equipment and/or move blood between any two ready Sabbat
/// vampires you control." (1 pool.) From one to the other each use, as
/// Heidelberg Castle's; more blood than the receiver holds to the bank.
pub static COMMUNAL_HAVEN_CATHEDRAL: CardDef = CardDef {
    name: "Communal Haven: Cathedral",
    modes: &[LOCATION],
    abilities: &[ModeDef {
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
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ControlsReadyOfSect(Sect::Sabbat, 2),
            ],
            &[
                Effect::LockSelf,
                Effect::MoveBetweenVampires(Moves {
                    retainers: false,
                    sect: Some(Sect::Sabbat),
                }),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a ready vampire you control. When
/// attempting to rescue a vampire from torpor, this vampire gets +1 stealth
/// and burns 1 less blood if successful. This vampire cannot commit
/// diablerie." The discount is the action's, whoever pays (PIB 20110918,
/// LSJ 20020304-2); barred from diablerie, never compelled to it (advanced
/// rules §3.7.8).
pub static HUMANITAS: CardDef = CardDef {
    name: "Humanitas",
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
                Effect::PutOnTarget,
                Effect::Layer(RESCUE_STEALTH),
                Effect::Layer(RESCUE_DISCOUNT),
                Effect::Layer(Modifier::HostCannotDiablerize),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a vampire you control. Other Methuselahs'
/// actions targeting this vampire cost an additional blood. This vampire
/// can burn this card to cause an action targeting him or her to fail. A
/// vampire may have only one Chanjelin Ward." The cost on any one of the
/// action's targets (LSJ 20080809-2, RTR 20081119), blood only: no ally's
/// action at him offered (73.5, D3). The failure not while a block is
/// attempted nor after one succeeded (ANK 20260316, LSJ 20041022); the
/// failed action reached resolution (NRA), was not blocked, and takes its
/// after-resolution cards (ANK 20211015, LSJ 20070219, ANK 20221205); in
/// torpor too (D25).
pub static CHANJELIN_WARD: CardDef = CardDef {
    name: "Chanjelin Ward",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetWithout(Holding::Named("Chanjelin Ward")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::TargetedCostsBlood(1)),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Host,
        &[Requirement::ActionTargetsHost, Requirement::NoBlockAttempt],
        &[Effect::BurnSelf, Effect::ActionFails],
    )],
    ..CARD
};

/// "Only one Great Symposium can be played in a game. Search your crypt for
/// a Kiasyd (shuffle afterward), reveal them, and move them to your
/// uncontrolled region, then distribute 3 blood from the blood bank among
/// one or more Kiasyd in your uncontrolled region." One Kiasyd (ANK
/// 20210304); the search may fail, the blood still distributed (LSJ
/// 20100306), none with no Kiasyd there.
pub static GREAT_SYMPOSIUM: CardDef = CardDef {
    name: "Great Symposium",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGame],
        &[
            Effect::CryptClanToUncontrolled {
                clan: Some("Kiasyd"),
                blood: 0,
                younger: false,
                max_level: None,
                scarce: false,
                with: None,
            },
            Effect::BankBloodAmongUncontrolled {
                n: 3,
                clan: "Kiasyd",
            },
        ],
    )],
    ..CARD
};

/// "Master. Take control of a minion controlled by a Methuselah with 3 or
/// fewer pool. Not usable to take control of a vampire with capacity 7 or
/// more. Only one From a Sinking Ship can be played in a game." (1 pool.)
/// Another Methuselah's minion, an ally or a vampire in torpor too, the
/// pool and capacity read live; one in the game, every Methuselah's. No
/// copy of a vampire its player controls (rules-qa 58.19).
pub static FROM_A_SINKING_SHIP: CardDef = CardDef {
    name: "From a Sinking Ship",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::TargetControllerPoolAtMost(3),
                Requirement::TargetAllyOrCapacityAtMost(6),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::NotPlayedThisGame],
            &[Effect::StealTargetVampire],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play with 1 counter for each Follower of Set
/// and mummy you control. During an action, you can burn 1 counter from
/// this card to give a mummy you control +1 bleed or +1 strength. Burn this
/// card if it has no counters." The counters counted as it enters, each
/// minion once; one use each action, either (a "during" ability), the bleed
/// on the mummy's own bleed before resolution, the strength to a mummy of
/// yours for the rest of the action.
pub static IN_MEMORY_OF_THE_TWO_LANDS: CardDef = CardDef {
    name: "In Memory of the Two Lands",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCountersPerOwn {
                clans: &["Ministry"],
                allies: &[Label::Mummy],
            },
        ],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Controller,
                &[
                    Requirement::OwnActing,
                    Requirement::ActingAllyOf(&[Label::Mummy]),
                    Requirement::IsBleed,
                    Requirement::CountersAtLeast(1),
                ],
                &[
                    Effect::RemoveCounter(1),
                    PLUS_ONE_BLEED,
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetAllyOf(&[Label::Mummy]),
                ],
            ),
            limit: Some(Limit::PerActionCard),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::ActionUnderway, Requirement::CountersAtLeast(1)],
                &[
                    Effect::RemoveCounter(1),
                    Effect::TargetLasting(Lasting::Strength(1), Expiry::Action),
                    Effect::BurnSelfWithoutCounters,
                ],
            )
        },
    ],
    ..CARD
};

/// "Master: archetype. Put this card on a vampire you control. If your prey
/// loses pool when it is neither your turn nor your prey's turn, you may
/// lock this card to move 1 blood from the blood bank to this vampire. A
/// vampire can have only one archetype." Any loss of pool, a cost paid
/// included (`Seat::lose_pool`); offered as the loss settles
/// (`Engine::settle_pool_losses`).
pub static CONNIVER: CardDef = CardDef {
    name: "Conniver",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::PreyLosesPool,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::LockSelf, Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master: unique trifle. Put this card in play. If you have fewer than 3
/// pool, you may use a master phase action to burn this card and gain 4
/// pool." The trifle's extra action is the library's flag.
pub static FAILSAFE: CardDef = CardDef {
    name: "Failsafe",
    trifle: true,
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Controller,
        &[
            Requirement::MasterPhaseActionLeft,
            Requirement::PoolAtMost(2),
        ],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::BurnSelf,
            Effect::GainPool(4),
        ],
    )],
    ..CARD
};

/// "Master. Requires a ready Black Hand vampire. Remove 7 cards in your ash
/// heap from the game to search your library for a minion card. Show it to
/// all players and move it to your hand. Discard afterward." Fortschritt
/// Library's search; a minion card any library card but a master or an
/// event (rules-qa 60.3); the seven the player's picks.
pub static DROP_POINT_NETWORK: CardDef = CardDef {
    name: "Drop Point Network",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[
            Requirement::ControlsReadyBlackHand,
            Requirement::AshAtLeast(7),
            Requirement::LibraryAtLeast(1),
        ],
        &[
            Effect::RemoveOwnAshCards(7),
            Effect::SearchLibraryToHand {
                filter: CardFilter::MinionCard,
                shown: true,
            },
        ],
    )],
    ..CARD
};

/// "Unique master. Put this card on a ready Black Hand vampire. During an
/// action, this Black Hand vampire can lock to give any other Sabbat
/// vampire +1 bleed or 2 additional votes for the current action. During
/// an action, this Black Hand vampire can lock to give any other Black Hand
/// vampire +1 intercept." (1 pool.) Any Methuselah's vampires; the +1 bleed
/// the acting one's, before resolution (ANK 20231124, LSJ 19970718); once
/// each lock; Black Hand read live.
pub static CENSUS_TAKER: CardDef = CardDef {
    name: "Census Taker",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::ActorBlackHand,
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
        mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[
                Requirement::HostUnlocked,
                Requirement::ActorBlackHand,
                Requirement::HostNotInvolved,
                Requirement::IsBleed,
                Requirement::ActingVampire,
                Requirement::ActingSectIn(&[Sect::Sabbat]),
            ],
            &[Effect::LockHost, bleed(1, false)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::ActorSectIn(&[Sect::Sabbat]),
                    Requirement::NotHost,
                ],
            ),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[
                    Requirement::HostUnlocked,
                    Requirement::ActorBlackHand,
                    Requirement::PollingStep,
                ],
                &[Effect::LockHost, Effect::TargetVotes(2)],
            )
        },
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostUnlocked,
                Requirement::ActorBlackHand,
                Requirement::HostNotInvolved,
                Requirement::AnyAttemptNeedsIntercept,
                Requirement::AttemptingBlackHand,
            ],
            &[Effect::LockHost, Effect::AttemptingIntercept(1)],
        ),
    ],
    ..CARD
};

/// "Master. Trifle. Put this card on a Sabbat vampire in your uncontrolled
/// region who is not Black Hand. While this Sabbat vampire is controlled,
/// he or she is Black Hand. This card remains in play, even when the
/// vampire is in the uncontrolled region. A minion may have only one
/// Cadet." Not Black Hand if not Sabbat (LSJ 20070322), read live.
pub static CADET: CardDef = CardDef {
    name: "Cadet",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::ActorNotBlackHand,
                Requirement::SlotWithout("Cadet"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostBlackHandWhileSabbat),
            ],
        )
    }],
    ..CARD
};

/// "Master. Choose a prince or primogen, or burn 3 pool to choose a
/// justicar. The chosen vampire loses his or her title." (Ventrue
/// antitribu.)
pub static FRAMING_AN_ANCIENT_GRUDGE: CardDef = CardDef {
    name: "Framing an Ancient Grudge",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetTitleIn(&[
                    TitleClass::Prince,
                    TitleClass::Primogen,
                ])],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::TargetLosesTitle],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetTitleIn(&[TitleClass::Justicar])],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[Requirement::PoolAtLeast(3)],
                &[Effect::PlayerBurnsPool(3), Effect::TargetLosesTitle],
            )
        },
    ],
    lines: &[0, 0],
    ..CARD
};

/// "Unique. Put this card in play. Samedi you control with capacity 4 or
/// more get +1 bleed against your prey for each vampire in torpor they
/// control." "They": your prey (owner, 2026-11-02: rules-qa 107.34).
pub static BLESSINGS_OF_THE_LOA: CardDef = CardDef {
    name: "Blessings of the Loa",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanBleedPerPreyTorpor {
                clan: "Samedi",
                min: 4,
            }),
        ],
    )],
    ..CARD
};

/// "Master. Choose a vampire you control and an ally or younger vampire
/// controlled by your prey. While the first chosen vampire is acting this
/// turn, the other chosen minion cannot block or play reaction cards."
pub static BLIND_SPOT: CardDef = CardDef {
    name: "Blind Spot",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetVampire],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::ChooseBlindSpot],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. You can lock this card and burn 1 pool to
/// have an action directed at a Pander you control fail. During your master
/// phase, choose a Pander; once this turn, the chosen Pander can enter combat
/// with a minion as a Ⓓ action. Sabbat vampires can burn this card as a Ⓓ
/// action." Its two actions are not cross-restrictive (LSJ 20100909).
pub static JOSEPH_PANDER: CardDef = CardDef {
    name: "Joseph Pander",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::DirectedAtOwnClan("Pander"),
                Requirement::NoBlockAttempt,
                Requirement::PoolAtLeast(1),
            ],
            &[Effect::LockSelf, Effect::PayPool(1), Effect::ActionFails],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetClan("Pander")]),
            limit: Some(Limit::PerPhaseEach),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[],
                &[Effect::ChooseTargetByAbility],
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
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        burn_this_by(&[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ]),
    ],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ClearChosen],
    }],
    ..CARD
};

/// "Unique master. Requires a ready anarch. Put this card on any minion. When
/// this minion enters combat, he or she moves this card and 1 blood (or life)
/// to the opposing minion. If the opposing minion is an anarch, that anarch
/// can move this card onto any minion instead (but it must move)." Read as
/// any minion of that anarch's controller.
pub static BLOOD_TURNIP: CardDef = CardDef {
    name: "Blood Turnip",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::ControlsReadySect(&[Sect::Anarch])],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::MovesAsCombatBegins),
            ],
        )
    }],
    ..CARD
};

/// "Unique. Put this card on a vampire controlled by another Methuselah and
/// choose a circle. While this vampire is in torpor, Blood Brothers of the
/// chosen circle get +1 bleed against this vampire's controller. Any minion
/// can burn this card as a Ⓓ action." No circle, a circle of one (LSJ
/// 20020609).
pub static ACHILLES_HEEL: CardDef = CardDef {
    name: "Achilles' Heel",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::NotControlled, Requirement::TargetVampire],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::ChooseCardCircle,
                Effect::Layer(Modifier::CircleBleedWhileHostTorpid),
            ],
        )
    }],
    abilities: &[burn_this_by(&[])],
    ..CARD
};

/// "Master: trifle. Put this card on a Laibon. This Laibon may lock this
/// card to cancel a Frenzy card played on him or her as it is played. This
/// Laibon may burn a blood and lock three of his or her Aye to be able to
/// play reaction cards and attempt to block as if unlocked for the current
/// action. If this Laibon burns a minion, equipment, or location in play,
/// he or she burns one Aye. Burn this card if this Laibon has more Orun and
/// Aye than his or her capacity." A frenzy card on him: one that targets,
/// selects or affects him (LSJ 20051113); canceled, still played (ANK
/// 20190104); nothing applies off a Laibon (ANK 20221208).
pub static AYE: CardDef = CardDef {
    name: "Aye",
    trifle: true,
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetSect(Sect::Laibon)]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BurnOneOnBurning(Sect::Laibon)),
                Effect::Layer(Modifier::BurnOverCapacity(ORUN_AND_AYE, Sect::Laibon)),
            ],
        )
    }],
    abilities: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::PlayedFrenzyOnHost,
                Requirement::ActorSectIn(&[Sect::Laibon]),
            ],
            &[Effect::LockSelf, Effect::CancelPlayed { refund: false }],
        ),
        mode_of(
            &[Window::Wake, Window::CardAsPlayed],
            Actor::Host,
            &[
                Requirement::HostMayWake,
                Requirement::HostBloodAtLeast(1),
                Requirement::HostHoldsUnlocked(Holding::Named("Aye"), 3),
                Requirement::ActorSectIn(&[Sect::Laibon]),
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::LockHostHeld(Holding::Named("Aye"), 3),
                Effect::Wake,
            ],
        ),
    ],
    ..CARD
};

/// "Put this card in play. Each Laibon gets +X stealth when hunting and
/// gains X+1 additional blood from the bank if successful, where X is the
/// number of Aye he or she has. Burn this card during your next unlock
/// phase. Only one Guinea-Bissau Carnival may be played in a game." Every
/// Methuselah's Laibon, X its own Aye.
pub static GUINEA_BISSAU_CARNIVAL: CardDef = CardDef {
    name: "Guinea-Bissau Carnival",
    modes: &[master_in_play(
        &[Requirement::NotPlayedThisGame],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::SectHuntPerHeld {
                sect: Sect::Laibon,
                held: Holding::Named("Aye"),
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

/// "Master. Put this card on an Ishtarri you control. This Ishtarri gets an
/// optional maneuver or press each combat. A minion can have only one
/// Ishtarri Warlord." (Ishtarri; 1 pool.) One use over the combat, a
/// maneuver or a press (rules-qa 14.2); a bearer no longer Ishtarri gets
/// nothing (rules-qa 9.1).
pub static ISHTARRI_WARLORD: CardDef = CardDef {
    name: "Ishtarri Warlord",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Ishtarri"),
                Requirement::TargetWithout(Holding::Named("Ishtarri Warlord")),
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
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatBeforeRange, Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::HostClan("Ishtarri")],
                &[Effect::OptionalManeuver],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatPress],
                Actor::Host,
                &[Requirement::HostClan("Ishtarri")],
                &[Effect::OptionalPress],
            )
        },
    ],
    ..CARD
};

/// "Unique master. Put this card in play. You may lock this card to reduce
/// a bleed against you by 1. During your influence phase, you may lock this
/// card and burn the Edge to gain 4 transfers. Any vampire may burn this
/// card as a Ⓓ action that costs 1 blood." (Akunanse.)
pub static MAPATANO_UTANDO: CardDef = CardDef {
    name: "Mapatano Utando",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::DirectedAtYou,
                Requirement::IsBleed,
            ],
            &[Effect::LockSelf, Effect::ReduceBleed(1)],
        ),
        mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked, Requirement::HasEdge],
            &[Effect::LockSelf, Effect::BurnEdge, Effect::GainTransfers(4)],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::PayBlood(1),
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Master. Put this card on a Laibon with no Orun and no Mundane. Cards
/// that require Disciplines cost this vampire 1 additional blood. Burn this
/// card if this vampire gets an Orun. Alternatively, when a minion with no
/// Orun plays an action card requiring a Discipline or Virtue, play this
/// card to your ash heap as an out-of-turn master to cancel that card as it
/// is played." Only a card played from hand (RTR 20001020); any action
/// card, recruit, employ and political included (ANK 20200813-2); its cost
/// still paid.
pub static MUNDANE: CardDef = CardDef {
    name: "Mundane",
    out_of_turn: true,
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetSect(Sect::Laibon),
                    Requirement::TargetWithout(Holding::Named("Orun")),
                    Requirement::TargetWithout(Holding::Named("Mundane")),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[
                    Effect::PutOnTarget,
                    Effect::Layer(Modifier::HostDisciplineCardsCost(1)),
                    Effect::Layer(Modifier::BurnWhileHostHolds(Holding::Named("Orun"))),
                ],
            )
        },
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Methuselah,
            &[
                Requirement::NotOwnTurn,
                Requirement::PlayedCard(CardFilter::ActionCard),
                Requirement::PlayedRequiresAnyDisciplineOrVirtue,
                Requirement::PlayedByMinionWithout(Holding::Named("Orun")),
            ],
            &[Effect::CancelPlayed { refund: false }],
        ),
    ],
    ..CARD
};

/// "Master. Trifle. Choose a ready non-Sabbat vampire you control. That
/// vampire becomes Sabbat. (His or her clan is not affected.)" An actual
/// sect change (LSJ 20100811); a title of the old sect idle while it lasts
/// (LSJ 20060904).
pub static INTO_THE_FIRE: CardDef = CardDef {
    name: "Into the Fire",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetSectNot(Sect::Sabbat),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::TargetBecomesSect(Sect::Sabbat)],
        )
    }],
    ..CARD
};

/// "Trifle. Put this card on a ready non-titled, non-Anarch vampire you
/// control to make them Anarch. If this vampire changes sects, burn this
/// card." An actual sect change, the card burning at another or an override
/// (LSJ 20100811), as Field Training's.
pub static GALARICS_LEGACY: CardDef = CardDef {
    name: "Galaric's Legacy",
    trifle: true,
    modes: &[ModeDef {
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
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::TargetBecomesSect(Sect::Anarch),
                Effect::Layer(Modifier::SectBound(Sect::Anarch)),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a ready Toreador. You may burn this card
/// to give this Toreador +1 stealth for the current action." Any
/// Methuselah's Toreador (D11); its controller burns it while it acts.
pub static CARNIVALE: CardDef = CardDef {
    name: "Carnivale",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetClan("Toreador"), Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::StealthNeeded],
        &[Effect::BurnSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "Master: unique trifle. Put this card in play. Lock during the
/// referendum of a political action to give 3 additional votes to a
/// vampire with a capacity above 6. During your discard phase, your
/// predator takes control of Esgrima." As The Coven's; its trifle's master
/// phase action gained even if contested (RBK contested-cards).
pub static ESGRIMA: CardDef = CardDef {
    name: "Esgrima",
    trifle: true,
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtLeast(7),
            ],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::IsPolitical,
                Requirement::PollingStep,
            ],
            &[Effect::LockSelf, Effect::TargetVotes(3)],
        )
    }],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PredatorTakesControl],
    }],
    ..CARD
};

/// "Master: out-of-turn. Burn 1 pool to cancel a Gehenna card as it is
/// played. Alternatively, if there are at least two Gehenna cards in play,
/// you may play this card during your minion phase to unlock a vampire with
/// a capacity above 7." The canceled card still played, its "do not
/// replace" ended (LSJ 20080630, LSJ 20011023, ANK 20190104); the pool paid
/// (RBK cancel-a-card). Any Methuselah's vampire, an unlocked one a legal
/// no-op (D14, rules-qa 57.10).
pub static EMERGENCY_PREPARATIONS: CardDef = CardDef {
    name: "Emergency Preparations",
    out_of_turn: true,
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::Methuselah,
            &[
                Requirement::NotOwnTurn,
                Requirement::PlayedCard(CardFilter::HasLabel(Label::Gehenna)),
            ],
            &[
                Effect::PlayerBurnsPool(1),
                Effect::CancelPlayed { refund: true },
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetCapacityAtLeast(8),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Methuselah,
                &[Requirement::OwnMinionPhase, Requirement::GehennaInPlay(2)],
                &[Effect::UnlockTarget],
            )
        },
    ],
    ..CARD
};

/// "Master: archetype. Put this card on a vampire you control. Once per
/// turn, when this vampire successfully performs an action to enter combat
/// with another, he or she gains 1 blood from the blood bank when the combat
/// ends, if he or she is still ready. A vampire can have only one
/// archetype." After that combat, among the after-resolution effects.
pub static BRAVO: CardDef = CardDef {
    name: "Bravo",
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
                Requirement::ActionEntersCombat,
                Requirement::ActionNotFizzled,
                Requirement::ActionHadCombat,
                Requirement::HostReady,
            ],
            &[Effect::AddHostBlood(1)],
        )
    }],
    ..CARD
};

/// "Master: archetype. Put this card on a vampire you control. During your
/// influence phase, if this vampire successfully performed an action this
/// turn and none of your other minions attempted any actions this turn, he
/// or she gains 1 blood from the blood bank, if he or she is ready. A
/// vampire can have only one archetype." The minions controlled then (LSJ
/// 20060616-1); a fizzle a success (LSJ 20070411); once in the phase.
pub static LONER: CardDef = CardDef {
    name: "Loner",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::ActorSucceededThisTurn,
                Requirement::NoOtherOwnAttemptedThisTurn,
            ],
            &[Effect::AddHostBlood(1)],
        )
    }],
    ..CARD
};

/// "Unique master. Only usable if you have one or more victory points. Put
/// this card in play. You may lock this card during your unlock phase to
/// gain 1 pool."
pub static MOMENTUMS_EDGE: CardDef = CardDef {
    name: "Momentum's Edge",
    modes: &[master_in_play(
        &[Requirement::VictoryPointsAtLeast(1)],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[Effect::LockSelf, Effect::GainPool(1)],
    )],
    ..CARD
};

/// "Master: unique location. Requires a ready Sabbat vampire. Lock this
/// card to add one counter to a location you control that uses counters."
/// Blood or pool counters alike (PIB 20110712-1, LSJ 20040518-2); any
/// time, its controller's.
pub static CHURCH_OF_THE_ORDER_OF_ST_BLAISE: CardDef = CardDef {
    name: "Church of the Order of St. Blaise",
    modes: &[master_in_play(
        &[Requirement::ControlsReadySect(&[Sect::Sabbat])],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::Controlled,
                Requirement::TargetUsesCounters,
                Requirement::TargetCounterRoom,
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::AddCounterToTargetCard(1)],
        )
    }],
    ..CARD
};

/// "Master: archetype. Trifle. Put this card on a vampire you control.
/// During your prey's unlock phase, you may choose a minion controlled by
/// your prey. If that minion is blocked this turn, you may lock this card
/// to move 1 blood from the blood bank to this vampire. A vampire can have
/// only one archetype." The choice lasts the turn; offered as the block is
/// made (Conniver's `MayLockForBlood`).
pub static CURMUDGEON: CardDef = CardDef {
    name: "Curmudgeon",
    trifle: true,
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Controller,
            &[Requirement::ActiveIsPrey],
            &[Effect::CardChoosesTarget],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::ChosenMinionBlocked,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::LockSelf, Effect::AddHostBlood(1)],
        },
        Rider {
            hook: Hook::EndOfTurn,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ClearChosen],
        },
    ],
    ..CARD
};

/// "Master. Choose an unlocked vampire you control. Lock that vampire.
/// Search your crypt for an advancement card of that vampire (or the base
/// vampire if an advancement is chosen) and put that card under or over the
/// chosen vampire, as appropriate." The crypt only, shuffled; none found,
/// the vampire still locks.
pub static GIFT_OF_EXPERIENCE: CardDef = CardDef {
    name: "Gift of Experience",
    modes: &[ModeDef {
        windows: &[Window::MasterPhase],
        actor: Actor::Methuselah,
        requires: &[],
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetUnlocked,
                Requirement::TargetUnmerged,
            ],
        ),
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[Effect::LockTargetMergeFromCrypt],
    }],
    ..CARD
};

/// "Master. Only usable if you have at least 1 victory point. Lose 1
/// victory point and put this card in play. During your unlock phase, move
/// 1 pool from your prey's pool to your pool. If you are ousted, your
/// predator gains an additional victory point. At the end of the game, if
/// you have not been ousted, you gain an additional victory point." A
/// withdrawal gives the predator its victory point too (RTR 20040501).
pub static GAMBIT_ACCEPTED: CardDef = CardDef {
    name: "Gambit Accepted",
    modes: &[master_in_play(
        &[Requirement::VictoryPointsAtLeast(1)],
        &[
            Effect::LoseVictoryPoints(1),
            Effect::PutInPlay,
            Effect::Layer(Modifier::PredatorVpIfOusted(1)),
            Effect::Layer(Modifier::VpAtGameEndIfStanding(1)),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PreyPoolToController(1)],
    }],
    ..CARD
};

/// "Master: out-of-turn. Frenzy. Only usable before range is chosen. Choose
/// a vampire in combat. In this round, that vampire cannot use equipment
/// and cannot use presses to end combat. This round has a press, only
/// usable to continue combat." Equipment used before it stands (TOM
/// 19960326); the press the round's, no minion's, so a minion that cannot
/// press still gets it (LSJ 20040521); applied before any other press
/// (ANK 20200525-1). Never on its player's own turn (rulebook
/// "Out-of-turn").
pub static FRENZY: CardDef = CardDef {
    name: "Frenzy",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetCombatant],
        ),
        ..mode_of(
            &[Window::CombatBeforeRange],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[Effect::Frenzy, Effect::FrenzyRound],
        )
    }],
    ..CARD
};

/// "Master: unique location. When a vampire you control blocks a Camarilla
/// vampire, you may lock this card instead of locking the blocking
/// vampire." Offered as the block succeeds, the card unlocked.
pub static ELYSIUM_SFORZESCO_CASTLE: CardDef = CardDef {
    name: "Elysium: Sforzesco Castle",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::LocksInsteadOfBlockerOfCamarilla),
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Only usable when control of a vampire you control
/// is about to change or when a vampire you control is about to enter
/// combat. Control of that vampire does not change, and that vampire gains
/// 1 blood." The change's cost and bids are still paid (LSJ 20040518), a
/// Corruption's counters burned (LSJ 20070222-2); a temporary control
/// ending is no change it stops (LSJ 20040518): `crate::control`. About to
/// enter combat, the combat goes on: only the blood.
pub static THE_DIAMOND_THUNDERBOLT: CardDef = CardDef {
    name: "Diamond Thunderbolt, The",
    out_of_turn: true,
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Controlled,
                    Requirement::TargetControlAboutToChange,
                ],
            ),
            ..mode_of(
                &[Window::ControlAboutToChange],
                Actor::Methuselah,
                &[Requirement::NotOwnTurn],
                &[Effect::StopControlChange, Effect::BloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Controlled,
                    Requirement::TargetAboutToEnterCombat,
                ],
            ),
            ..mode_of(
                &[
                    Window::ActionBlocked,
                    Window::ActionBlocksDeclined,
                    Window::ActionQueuedCombat,
                ],
                Actor::Methuselah,
                &[Requirement::NotOwnTurn],
                &[Effect::BloodToTarget(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique location. You can lock this location to discard a card. During
/// your influence phase, you can lock this location to get +1 transfer.
/// Vampires can steal this location as a Ⓓ action." The Barrens' and
/// Ennoia's Theater's locks, one a turn.
pub static DOUBLE_SPIRAL_CORPORATION: CardDef = CardDef {
    name: "Double Spiral Corporation",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Any,
            }),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[Effect::LockSelf],
            )
        },
        mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::GainTransfers(1)],
        ),
        steal_this(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Unique location. Hunting ground. During your unlock phase, a ready
/// vampire you control with no blood can gain 1 blood. A vampire can gain
/// blood from only one hunting ground each turn. Vampires can steal this
/// location as a Ⓓ action."
pub static CIRCULATORY_SYSTEM_OUTLET: CardDef = CardDef {
    name: "Circulatory System Outlet",
    modes: &[LOCATION],
    abilities: &[
        hunting_ground_pick!(
            1,
            &[
                Requirement::TargetVampire,
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::NotHuntingGroundFed,
                Requirement::BloodAtMost(0),
            ]
        ),
        steal_this(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Unique location. During your discard phase, you can lock this location
/// to move up to two combat cards requiring Potence [pot] from your ash heap
/// to the bottom of your library in any order." (Brujah.) Printed
/// requirements (rules-digest D29), picked one at a time.
pub static ACADEMIA_DE_CAMPEOES: CardDef = CardDef {
    name: "Academia de Campeões, São Paulo",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Controller,
        &[Requirement::CardUnlocked],
        &[
            Effect::LockSelf,
            Effect::AshToLibraryTop {
                n: 2,
                filter: CardFilter::TypeRequiring(CardType::Combat, "pot"),
                cut: false,
                bottom: true,
                up_to: true,
            },
        ],
    )],
    ..CARD
};

/// "Unique location. Requires a ready primogen. After a primogen you
/// control performs a successful action, you can lock this location to
/// unlock that primogen. Titled Camarilla vampires can steal this location
/// as a Ⓓ action." (1 pool.) A fizzled action is successful (rules-digest
/// §3.2).
pub static THE_ART_HOLE: CardDef = CardDef {
    name: "Art Hole, New York, The",
    modes: &[ModeDef {
        requires: &[Requirement::ControlsReadyTitled(&[TitleClass::Primogen])],
        ..LOCATION
    }],
    abilities: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::OwnActing,
                Requirement::ActingTitleIn(&[TitleClass::Primogen]),
                Requirement::ActionSuccessful,
            ],
            &[Effect::LockSelf, Effect::UnlockActing],
        ),
        steal_this(&[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Camarilla]),
            Requirement::ActorTitleIn(&[TitleClass::Any]),
        ]),
    ],
    ..CARD
};

/// "Unique location. During an action directed at you (or a card you
/// control), you can lock this location to give a Nosferatu you control +1
/// intercept; if that Nosferatu blocks, you get +1 hand size during the
/// resulting combat." (1 pool; Nosferatu.) Market Square's shape.
pub static DESTILARIA_ESTRELA_DA_PARAIBA: CardDef = CardDef {
    name: "Destilaria Estrela da Paraíba",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::DirectedAtYou,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::AttemptingClan("Nosferatu"),
        ],
        &[
            Effect::LockSelf,
            Effect::AttemptingIntercept(1),
            Effect::IfAttemptingBlocks(BlockRider::HandSize(1)),
        ],
    )],
    ..CARD
};

/// "Unique location. During a political action, any Methuselah can lock
/// this location to give an acting vampire they control +1 stealth; other
/// Methuselahs must give you 1 pool to use this effect." (1 pool.) The pool
/// paid to use it (`PayPoolToCardController`); while stealth is needed.
pub static CONVENTO_DA_PENHA: CardDef = CardDef {
    name: "Convento da Penha, Vila Velha",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::IsPolitical,
                Requirement::OwnActing,
                Requirement::ActingVampire,
                Requirement::StealthNeeded,
            ],
            &[Effect::LockSelf, Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Methuselah,
            &[
                Requirement::CardUnlocked,
                Requirement::OthersControlThisCard,
                Requirement::PoolAtLeast(1),
                Requirement::IsPolitical,
                Requirement::OwnActing,
                Requirement::ActingVampire,
                Requirement::StealthNeeded,
            ],
            &[
                Effect::LockSelf,
                Effect::PayPoolToCardController(1),
                Effect::AddStealth(1),
            ],
        ),
    ],
    ..CARD
};

/// "Unique location. You can lock this location if a minion you control
/// successfully blocks; during the resulting combat, neither combatant can
/// use equipment and during the first round of that combat, both combatants
/// take 1R environmental damage during normal strike resolution." As the
/// block is made, before its combat.
pub static BAR_ULTIMO_TRAGO: CardDef = CardDef {
    name: "Bar Último Trago, Campina Grande",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionBlocked],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::BlockerYours],
        &[
            Effect::LockSelf,
            Effect::BlockRiderBoth(BlockRider::NoEquipment),
            Effect::BlockRiderBoth(BlockRider::EnvironmentalFirstRound(1)),
        ],
    )],
    ..CARD
};

/// "Master: Discipline. Trifle. Unique. Put this card on a vampire you
/// control and choose a Discipline. This vampire gains 1 level of that
/// Discipline. Burn this card during your discard phase." The Discipline
/// chosen as played, after the target (rules-qa 68.8); put on by a search
/// instead, chosen then, unique still (LSJ 20071001-1, LSJ 20100422); the
/// trifle's action gained even contested (RBK contested-cards).
pub static AGENT_OF_POWER: CardDef = CardDef {
    name: "Agent of Power",
    trifle: true,
    modes: &[ModeDef {
        terms: Some(Terms::AnyDiscipline),
        target: target(
            TargetKind::Minion,
            &[Requirement::Controlled, Requirement::TargetVampire],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ChosenDisciplineLevel),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Move a vampire in your ash heap with superior Fortitude [FOR] and
/// superior Necromancy [NEC] who was burned from play to your ready region
/// (with no blood)." Burned while controlled only, not uncontrolled or
/// contested (ANK 20210813); its printed Disciplines; chosen as played.
pub static BLESSED_RESILIENCE: CardDef = CardDef {
    name: "Blessed Resilience",
    modes: &[ModeDef {
        terms: Some(Terms::OwnAshBurnedVampire {
            superior: &["FOR", "NEC"],
            yours_since_last_turn: false,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::OwnAshBurnedVampire {
                superior: &["FOR", "NEC"],
                yours_since_last_turn: false,
            }],
            &[Effect::AshVampireToReady],
        )
    }],
    ..CARD
};

/// "Put this card on an Ahrimane you control with any cards requiring
/// Spiritus [spi] from your hand (before replacing), face down and out of
/// play (you can look at the cards at any time). This Ahrimane can play
/// these cards as if from your hand. Burn this card if it has no cards on
/// it. A vampire can have only one Blessing of the Beast." (Ahrimane.) Gift
/// of Proteus' shape: the number announced as played, from the hand before
/// the replacement (PIB 20150428, LSJ 20100206-2); played from it, not
/// replaced (LSJ 20081126), cancelable as played (LSJ 20060106); never
/// discarded or burned for another effect (LSJ 20050118).
pub static BLESSING_OF_THE_BEAST: CardDef = CardDef {
    name: "Blessing of the Beast",
    modes: &[ModeDef {
        terms: Some(Terms::HandCards(CardFilter::Discipline("spi"))),
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Ahrimane"),
                Requirement::TargetWithout(Holding::Named("Blessing of the Beast")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::StoreFromHandX(CardFilter::Discipline("spi")),
                Effect::BearerStore(Bearer::Clan("Ahrimane")),
            ],
        )
    }],
    ..CARD
};

/// "Put this card on a Salubri antitribu you control. This Salubri
/// antitribu gains one level of Valeren [val] and gets +1 strength.
/// Capacity increases by 1: the Salubri antitribu is one generation older.
/// A vampire can have only one Blooding by the Code." (Salubri antitribu;
/// 1 pool.) Playable on superior Valeren (LSJ 20051012): the level capped,
/// the capacity and strength still gained.
pub static BLOODING_BY_THE_CODE: CardDef = CardDef {
    name: "Blooding by the Code",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Salubri antitribu"),
                Requirement::TargetWithout(Holding::Named("Blooding by the Code")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerClanDisciplineLevel {
                    clan: "Salubri antitribu",
                    discipline: "val",
                }),
                Effect::Layer(Modifier::BearerCapacity {
                    n: 1,
                    who: Bearer::Clan("Salubri antitribu"),
                }),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Strength,
                    n: 1,
                    during: &[],
                    who: Bearer::Clan("Salubri antitribu"),
                }),
            ],
        )
    }],
    ..CARD
};

/// "Master: archetype. Put this card on a Sabbat vampire you control. Once
/// per turn, when this vampire successfully bleeds his or her prey, he or
/// she gains 1 blood from the bank. A vampire can have only one
/// archetype." As the bleed succeeds, after-resolution cards following
/// (ANK 20190113); each Methuselah's turn (ANK 20180719-4).
pub static CAPITALIST: CardDef = CardDef {
    name: "Capitalist",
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
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[Requirement::OncePerTurn],
        effects: &[Effect::BearerBloodIfBledPrey(1)],
    }],
    ..CARD
};

/// "Archetype. Put this card on a vampire you control. Once each turn,
/// this vampire can burn 1 blood to unlock after performing a successful
/// action costing blood. A vampire can have only one archetype." The cost
/// as modified (PIB 20150725, LSJ 20100429), whoever paid it (LSJ
/// 20100315); each Methuselah's turn (ANK 20180719-4); its controller's
/// choice (ANK 20210309-3); after-resolution cards may follow (ANK
/// 20190113).
pub static CAVALIER: CardDef = CardDef {
    name: "Cavalier",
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
                Requirement::ActionCostBlood,
                Requirement::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBloodToUnlock],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. During your unlock phase, a Salubri
/// antitribu you control can gain 1 blood. If a Salubri antitribu burns a
/// ready vampire or sends a vampire to torpor in combat or as a Ⓓ action,
/// that Salubri antitribu can unlock after the end of the minion phase."
/// (Salubri antitribu; 2 pool.) Any Methuselah's Salubri antitribu, its
/// controller choosing, after that minion phase; unique has no bearing on
/// the burn option (LSJ 20100203-2).
pub static CODE_OF_SAMIEL: CardDef = CardDef {
    name: "Code of Samiel",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::UnlockAfterMinionPhaseForClan("Salubri antitribu")),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetClan("Salubri antitribu"),
            ],
        ),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Controller,
            &[Requirement::OwnTurn],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..CARD
};

/// "Unique. Put this card in play. You can lock this card during your
/// minion phase to unlock a ready Daughter of Cacophony. Titled vampires
/// can call a referendum to burn this card as a +1 stealth political
/// action." (Daughter of Cacophony; 2 pool.) Any Methuselah's Daughter; the
/// burn action requires a titled vampire (LSJ 20080604); unique has no
/// bearing on the burn option (LSJ 20100203-2).
pub static COMMAND_PERFORMANCE: CardDef = CardDef {
    name: "Command Performance",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetClan("Daughter of Cacophony"),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::OwnMinionPhase],
                &[Effect::LockSelf, Effect::UnlockTarget],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorTitleIn(&[TitleClass::Any]),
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

/// "Search your crypt to find a Samedi. Show it to all players and place
/// it in your uncontrolled region with 1 blood from the bank." (1 pool.)
/// The printed clan in the crypt: not Lisandro Giovanni (PIB 20150530).
pub static CORONERS_CONTACT: CardDef = CardDef {
    name: "Coroner's Contact",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::CryptNotEmpty],
        &[Effect::CryptClanToUncontrolled {
            clan: Some("Samedi"),
            blood: 1,
            younger: false,
            max_level: None,
            scarce: false,
            with: None,
        }],
    )],
    ..CARD
};

/// "Master: trifle. When drawing to replace this card, you may take your
/// choice of one of the cards from your research area instead of drawing
/// from your library." Its own replacement only, held ones too (rules-qa
/// 73.1, `Seat::research_holds`); with nothing there, the usual draw.
pub static DEVELOPMENT: CardDef = CardDef {
    name: "Development",
    trifle: true,
    replace_from_research: true,
    modes: &[mode_of(&[Window::MasterPhase], Actor::Methuselah, &[], &[])],
    ..CARD
};

/// "Unique master. Put this card on a ready Samedi you control. During
/// your unlock phase, this Samedi gains 1 blood from the bank, and he or
/// she may lock to gain an additional blood. Any other Samedi may move
/// this card to himself or herself as a +1 stealth action." (Samedi; 1
/// pool.) "Your": the card's controller's, wherever it moved (it stays
/// theirs); the move any Methuselah's Samedi's, directed at the card's
/// controller when another's; an action requiring a Samedi (LSJ 20080604).
pub static HOUNGAN: CardDef = CardDef {
    name: "Houngan",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Samedi"),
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
        ModeDef {
            limit: Some(Limit::PerPhaseEach),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::Host,
                &[Requirement::CardControllerActive, Requirement::HostUnlocked],
                &[Effect::LockHost, Effect::AddHostBlood(1)],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorClan("Samedi"), Requirement::NotHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::DirectedAtSourceController,
                Effect::MoveSourceToActor,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master: trifle. Put this card on an infernal vampire. This vampire may
/// play cards that require Maleficia [mal] (not a Discipline). With two of
/// these cards, he or she may play cards that require superior Maleficia
/// [MAL]. Burn this card if this vampire is not infernal." Any Methuselah's
/// infernal vampire; no Discipline for what counts Disciplines
/// (`cards::is_discipline`); burned once not infernal, read live.
pub static MALEFICIA: CardDef = CardDef {
    name: "Maleficia",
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
                Effect::Layer(Modifier::BearerDisciplineLevel("mal")),
                Effect::Layer(Modifier::InfernalBound),
            ],
        )
    }],
    ..CARD
};

/// "Master: unique location. During your minion phase, you may lock this
/// card to search your library for a weapon and move it to your hand
/// (shuffle and discard afterward)." (Brujah.) Not shown: no "show" printed
/// (PIB 20121028); any time in the phase, inside actions too (rules-qa 26.5).
pub static ALS_ARMY_APPARATUS: CardDef = CardDef {
    name: "Al's Army Apparatus",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::OwnMinionPhase,
            Requirement::LibraryAtLeast(1),
        ],
        &[
            Effect::LockSelf,
            Effect::SearchLibraryToHand {
                filter: CardFilter::HasLabel(Label::Weapon),
                shown: false,
            },
        ],
    )],
    ..CARD
};

/// "Master: unique location. Only usable when a Camarilla vampire you
/// control is in combat with another Camarilla vampire. You may lock this
/// card before range is determined to end combat. Any Camarilla vampire can
/// call a referendum to burn this card as a +1 stealth political action."
/// End-of-round and end-of-combat cards still played after (RTR 20001020);
/// the burn is an action requiring a Camarilla vampire (LSJ 20080604).
pub static ELYSIUM_THE_ARBORETUM: CardDef = CardDef {
    name: "Elysium: The Arboretum",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::SectCombatWithYours(Sect::Camarilla),
            ],
            &[Effect::LockSelf, Effect::EndCombat],
        ),
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Camarilla]),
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

/// "Master. Only usable if your prey controls the Edge or the Edge is
/// uncontrolled. Your prey may take the Edge if it is uncontrolled. You
/// gain 2 pool. Only one Instability may be played each turn." Read again
/// as it resolves (D13); one each turn, any Methuselah's (D27).
pub static INSTABILITY: CardDef = CardDef {
    name: "Instability",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[
            Requirement::PreyHasEdgeOrNoneHas,
            Requirement::NotPlayedThisTurn,
        ],
        &[Effect::PreyMayTakeFreeEdge, Effect::GainPool(2)],
    )],
    ..CARD
};

/// "Master. If you have 5 or fewer pool, gain 3 pool. Otherwise, gain 1
/// pool. In either case, put this card in play. You cannot use transfers
/// to move counters to or from your uncontrolled minions. If you control
/// the Edge during your unlock phase, burn this card." The pool read as it
/// resolves; the Edge as the unlock phase rider resolves (rules-qa 6.1).
pub static KINGS_RISING: CardDef = CardDef {
    name: "King's Rising",
    modes: &[master_in_play(
        &[],
        &[
            Effect::GainPoolByOwnPool {
                at_most: 5,
                then: 3,
                otherwise: 1,
            },
            Effect::PutInPlay,
            Effect::Layer(Modifier::NoTransferCounterMoves),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HasEdge],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Master: out-of-turn. Only usable when a minion you control is bleeding.
/// You may play this card during your turn. Cancel a minion card that would
/// change the target of the bleed as it is played (no cost is paid). If
/// more than 1 pool is bled in this action, ignore the excess." (1 pool.)
/// The pool burned capped, the bleed amount kept (LSJ 20030211); a card
/// played as if from hand canceled too (LSJ 20060106).
pub static CONTINGENCY_PLANNING: CardDef = CardDef {
    name: "Contingency Planning",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Methuselah,
        &[
            Requirement::OwnActing,
            Requirement::IsBleed,
            Requirement::PlayedCardIsMinionCard,
            Requirement::PlayedCardRedirectsBleed,
        ],
        &[
            Effect::CancelPlayed { refund: true },
            Effect::ActionLayer(Modifier::BleedBurnCap(1)),
        ],
    )],
    ..CARD
};

/// "Master: unique location. Gain 4 pool when you put this card into play
/// or gain control of it. Any vampire can steal this location for his or
/// her controller as a Ⓓ action. Burn 4 pool when you lose control of the
/// High Museum (including when it is burned or becomes contested)." Control
/// read live: contested, no one's; a contest won back is control gained.
pub static HIGH_MUSEUM_OF_ART_ATLANTA: CardDef = CardDef {
    name: "High Museum of Art, Atlanta",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[
            Effect::PutInPlay,
            Effect::GainPool(4),
            Effect::Layer(Modifier::ControlToll { gain: 4, loss: 4 }),
        ],
    )],
    abilities: &[steal_this(&[Requirement::ActorVampire])],
    ..CARD
};

/// "Master. Put this card on any ready vampire and put X+1 counters on this
/// card. If this vampire is sent to torpor in combat, the opposing minion's
/// controller moves up to 2 counters from this card to his or her pool. If
/// this vampire is burned in combat or by diablerie, the controller of the
/// opposing minion or diablerist takes all of the counters from this card.
/// Burn this card when it has no counters." (X pool.) X may be 0, never
/// less (LSJ 20030502): 1 counter; any Methuselah's vampire (D11).
pub static BOUNTY: CardDef = CardDef {
    name: "Bounty",
    modes: &[ModeDef {
        terms: Some(Terms::XPool),
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::EnterWithCountersPerX { per: 1, plus: 1 },
            ],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::HostToTorpor,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::CountersToVanquisher { up_to: Some(2) }],
        },
        Rider {
            hook: Hook::BearerBurned,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::CountersToVanquisher { up_to: None }],
        },
    ],
    ..CARD
};

/// "Master. Each other Methuselah holds 1 to 4 counters in his or her hand.
/// Guess the number of counters in each Methuselah's hand. If you guess
/// correctly, you gain that much pool from his or her pool. If you guess
/// incorrectly, that Methuselah gains that much pool from the blood bank."
/// (Malkavian.) All held before any guess; a wrong guess pays the number
/// held.
pub static MALKAVIAN_PRANK: CardDef = CardDef {
    name: "Malkavian Prank",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::GuessSecretNumbers(4)],
    )],
    ..CARD
};

/// "Master. Choose a vampire with capacity of 6 or less. Each Methuselah
/// bids pool for control of that vampire. The highest bid goes to the
/// vampire's controller; that bidder then takes control of the vampire. If
/// the controller wins, half the winning bid (rounded up) goes to the blood
/// bank." (Ventrue; 1 pool.) Open bidding conducted by the player (LSJ
/// 19990104); the controller may bid twice their pool (LSJ 19990825).
pub static HOSTILE_TAKEOVER: CardDef = CardDef {
    name: "Hostile Takeover",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtMost(6),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::AuctionControlOfTarget],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Boon. Only usable when a vampire controlled by
/// another Methuselah is going into torpor. Put this card on that vampire
/// to prevent that vampire from going to torpor (combat still ends, if
/// any). This vampire cannot bleed you. Burn this card if this vampire
/// rescues a vampire you control from torpor." The torpor waits on it
/// (`crate::control`), in combat as the combat ends (RTR 19950509-2); no
/// redirection to its player either (PIB 20130711).
pub static MINOR_BOON: CardDef = CardDef {
    name: "Minor Boon",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::NotControlled,
                Requirement::TargetGoingToTorpor,
            ],
        ),
        ..mode_of(
            &[Window::GoingToTorpor],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[
                Effect::SaveFromTorpor,
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostCannotBleed),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostRescuesYours,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Discipline. Put this card on a vampire. This vampire gets +1 level of
/// Chimerstry [chi] and +1 capacity. Cannot be put on a vampire with
/// superior Chimerstry [CHI]." Any Methuselah's vampire (rules-qa 111.39,
/// 113.108).
pub static CHIMERSTRY: CardDef = CardDef {
    name: "Chimerstry",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetNotSuperior("chi"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::DisciplineLevel("chi")),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. Lock after resolution of a successful action directed
/// at you (or a card you control) to inflict 1 environmental damage on the
/// acting minion." Not by a Methuselah the action ousted (ANK 20180326).
pub static THE_CROCODILE_TEMPLE: CardDef = CardDef {
    name: "Crocodile Temple, The",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::DirectedAtYou,
            Requirement::ActionSuccessful,
        ],
        &[Effect::LockSelf, Effect::DamageActingNow(1)],
    )],
    ..CARD
};

/// "Gain 5 pool if you control a ready Ministry, or add 5 blood to a
/// Ministry with capacity 9 or more in your uncontrolled region." (4 pool.)
/// Its cost paid as the pool is gained, playable at 4 pool, not at 3 (LSJ
/// 20020620, LSJ 20080612, ANK 20210714-2); the first branch playable with
/// no ready Ministry, a legal no-op (D14).
pub static THE_ETERNALS_OF_SIRIUS: CardDef = CardDef {
    name: "Eternals of Sirius, The",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::GainPoolIfReadyClan {
                n: 5,
                clan: "Ministry",
            }],
        ),
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[
                    Requirement::TargetClan("Ministry"),
                    Requirement::TargetCapacityAtLeast(9),
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::BloodToUncontrolledTarget(5)],
            )
        },
    ],
    ..CARD
};

/// "Master. Put this card on any minion. While it is not this minion's
/// turn, using an effect to unlock this minion or to allow this minion to
/// block as if unlocked costs an additional pool. This minion may burn this
/// card and unlock as a Ⓓ action." (1 pool.) Any Methuselah's minion (D11);
/// the toll paid by the effect's user, not offered unpayable (D3), copies
/// adding up (`GameState::unlock_toll_on`).
pub static BURDEN_THE_MIND: CardDef = CardDef {
    name: "Burden the Mind",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostUnlockToll(1)),
            ],
        )
    }],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorIsHost],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::BurnSource,
            Effect::UnlockActor,
        ],
    )],
    ..CARD
};

/// "Contract. Trifle. Lock a ready Independent or Anarch Banu Haqim you
/// control to put this card on a younger vampire. Every Independent or
/// Anarch Banu Haqim is considered chosen for this contract. Any Independent
/// or Anarch Banu Haqim can enter combat with the attached vampire as a +1
/// stealth Ⓓ action." The action requires the clan and the sects (LSJ
/// 20080604); younger than the locking Banu Haqim; its rush never at
/// one's own vampire (rules-qa 17.3).
pub static HAQIMS_LAW_JUDGMENT: CardDef = CardDef {
    name: "Haqim's Law: Judgment",
    trifle: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::TargetTakesContracts,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::MasterForMinion,
            &[
                Requirement::ActorClan("Banu Haqim"),
                Requirement::ActorSectIn(IND_OR_ANARCH),
            ],
            &[
                Effect::LockActor,
                Effect::PutOnTarget,
                Effect::ClanSectChosenForContract {
                    clan: "Banu Haqim",
                    sects: IND_OR_ANARCH,
                },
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
                Requirement::ActorClan("Banu Haqim"),
                Requirement::ActorSectIn(IND_OR_ANARCH),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Boon. Only usable when a minion you control would
/// successfully block. The action resolves as if unblocked instead. Put
/// this card on the acting minion. This minion cannot block your minions.
/// Burn this card if you block this minion again, or when this minion's
/// controller has less than 6 pool." Before the blocker locks or any "if
/// blocked" effect: nothing sees a successful block (RTR 20080808); no
/// further attempt.
pub static LESSER_BOON: CardDef = CardDef {
    name: "Lesser Boon",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetIsActing]),
        ..mode_of(
            &[Window::BlockWouldSucceed],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn, Requirement::BlockerYours],
            &[
                Effect::BlockVoided,
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostCannotBlockCardController),
                Effect::Layer(Modifier::BurnWhileHostControllerPoolBelow(6)),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelfIfControllerBlocks],
    }],
    ..CARD
};

hunting_ground!(
    AMUSEMENT_PARK_HUNTING_GROUND,
    "Amusement Park Hunting Ground"
);

influence_location!(
    GANG_TERRITORY,
    "Gang Territory",
    "Brujah antitribu",
    "\"Unique location. During your influence phase, you can lock this \
     location to add 1 blood to a Brujah antitribu in your uncontrolled \
     region.\""
);

/// "Unique master. Put this card in play. Lock to give a Nosferatu
/// antitribu you control +1 intercept." To its controller's Nosferatu
/// antitribu attempting to block while intercept is needed, for the rest
/// of the action (Market Square's shape).
pub static INFORMATION_NETWORK: CardDef = CardDef {
    name: "Information Network",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::AttemptingClan("Nosferatu antitribu"),
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    ..CARD
};

/// "Master. Take control of an ally controlled by another Methuselah until
/// the end of your turn." (Toreador antitribu.) Its requirements do not
/// apply (TOM 19960226-1); back after the discard phase's effects, not if
/// lost meanwhile (ANK 20210313); removed from the game when either
/// Methuselah is ousted (ANK 20181110, LSJ 20081105).
pub static THE_ART_OF_LOVE: CardDef = CardDef {
    name: "Art of Love, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetAlly, Requirement::NotControlled],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::TakeControlOfTargetUntilEndOfTurn],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Cancel a blood hunt called on a Gangrel
/// antitribu. You may play this card during your turn." Once the blood
/// hunt passed, before the burn (LSJ 20081203-2), by any Methuselah, the
/// vampire's own included, in their own turn too.
pub static GANGREL_CONSPIRACY: CardDef = CardDef {
    name: "Gangrel Conspiracy",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetHuntedToBurn,
                Requirement::TargetClan("Gangrel antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Methuselah,
            &[],
            &[Effect::SaveFromHuntBurn { cancels: true }],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a vampire with a capacity above 6 controlled
/// by another Methuselah. This vampire cannot hunt as normal. He or she may
/// hunt by stealing 1 blood from another vampire as a Ⓓ action." Kyoko
/// Shinsegawa's hunt: once each turn (RBK), card hunts kept with their own
/// text (LSJ 20090606), capped at the target's blood, unsuccessful with
/// none (LSJ 20050720-2), the excess to the bank (LSJ 20010809-1), never
/// with no other vampire (LSJ 19970224), its hunt bonus taken from the
/// target (RTR 20180511); any other vampire, in torpor too.
pub static LEGACY_OF_CAINE: CardDef = CardDef {
    name: "Legacy of Caine",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtLeast(7),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::Layer(Modifier::HostCannotHunt)],
        )
    }],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::OtherThanActor],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HuntAction,
                Effect::StealBloodFromTarget(1),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a vampire with a capacity below 5. The
/// vampire with this card burns 1 additional blood for each bleeding action
/// he or she successfully performs (after resolving the action)." Any
/// Methuselah's vampire, its capacity read as played; a bleed of 0 too (the
/// action succeeded, rules-qa 24.4); ordered by the acting Methuselah among
/// the after-resolution effects (ANK 20180206).
pub static THE_DAMNED: CardDef = CardDef {
    name: "Damned, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtMost(4),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostBurnsBloodAfterSuccessfulBleed(1)),
            ],
        )
    }],
    ..CARD
};

/// "Master. Choose a ready Sabbat vampire you control. Once this turn, when
/// the chosen Sabbat vampire performs a successful action, he or she may
/// burn a blood to unlock after resolving that action." A fizzle is a
/// success (ANK 20220218); spent on use, a declined one kept for a later
/// action this turn; Sabbat read as it is used (rules-digest D13).
pub static DANSE_MACABRE: CardDef = CardDef {
    name: "Danse Macabre",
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
            &[Effect::TargetLasting(
                Lasting::MayUnlockForBloodAfterSuccess {
                    blood: 1,
                    sect: Sect::Sabbat,
                },
                Expiry::EndOfTurn,
            )],
        )
    }],
    ..CARD
};

/// "Master: unique location. Lock to give a vampire you control +1
/// intercept for the current action. If Club Zombie is unlocked at the
/// start of your turn, a ready vampire you control gains 1 blood during
/// your unlock phase." The intercept to its controller's vampire
/// attempting to block while needed (Market Square's shape); unlocked as
/// the turn begins, read before anything unlocks (Bartholomew's moment),
/// the gain mandatory, a ready vampire chosen as it resolves, a full one
/// legal; no hunting ground.
pub static CLUB_ZOMBIE: CardDef = CardDef {
    name: "Club Zombie",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::YourAttemptNeedsIntercept,
            Requirement::AttemptingVampire,
        ],
        &[Effect::LockSelf, Effect::AttemptingIntercept(1)],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardUnlockedAtTurnStart],
        effects: &[Effect::ControllerChoosesVampireGainsBlood(1)],
    }],
    ..CARD
};

/// "Unique. Put this card on a Tzimisce. If this Tzimisce blocks, they can
/// play combat cards during the resulting combat as if they had the
/// superior level of all their Disciplines." (Tzimisce; 1 pool.) Any
/// Methuselah's Tzimisce; the combat its block began only (not a Psyche!
/// or queued one); the Disciplines it has, a lacking one still barred
/// (Tremere Convocation's reading).
pub static HAVEN_AFFINITY: CardDef = CardDef {
    name: "Haven Affinity",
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
                Effect::Layer(Modifier::BlockerPlaysSuperiorCombat),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a Tremere antitribu you control and
/// choose a Discipline. The vampire with this card can play cards that
/// require that Discipline as though he or she has the superior version of
/// that Discipline." (Tremere antitribu; 1 pool.) The Discipline chosen as
/// played, after the target (rules-qa 68.8), one already superior a legal
/// no-op; the vampire need not have it; its play only, its level for other
/// readers unchanged.
pub static INFERNAL_PACT: CardDef = CardDef {
    name: "Infernal Pact",
    modes: &[ModeDef {
        terms: Some(Terms::Discipline),
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::TargetClan("Tremere antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::BearerPlaysChosenAsSuperior),
            ],
        )
    }],
    ..CARD
};

/// "Master. Do not replace until your influence phase. Each Methuselah
/// (including you) discards 5 cards of his or her choice, then draws back
/// up to his or her hand size. Only one Lupine Assault may be played in a
/// game." Clockwise from its player, each drawing up once theirs are made;
/// a hand of fewer, all of it; a canceled one counted (rules-digest D27).
pub static LUPINE_ASSAULT: CardDef = CardDef {
    name: "Lupine Assault",
    delayed_replacement: Some(Until::InfluencePhase),
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[Requirement::NotPlayedThisGame],
        &[Effect::EachMethuselahDiscardsThenDrawsUp(5)],
    )],
    ..CARD
};

/// "Do not replace until your next discard phase. Play Rock-Paper-Scissors
/// with another Methuselah. If you tie, you each discard 1 card at random.
/// Otherwise, the loser discards their hand." (Malkavian antitribu; 1
/// pool.) The other Methuselah chosen as played; the picks hidden,
/// revealed together; the discards replaced.
pub static CRACKING_THE_WALL: CardDef = CardDef {
    name: "Cracking the Wall",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[ModeDef {
        target: target(TargetKind::Seat, &[Requirement::NotSelf]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::RockPaperScissors(RpsStakes::Hands {
                tie_random: 1,
            })],
        )
    }],
    ..CARD
};

/// "Play Rock-Paper-Scissors with another Methuselah. The winner steals 2
/// pool from the loser. Each time you tie, play again, but for 1
/// additional pool." (Malkavian antitribu.) Either may win; a steal as
/// much as the loser has, the last pool ousting (rules-qa 116.54).
pub static MALKAVIAN_GAME: CardDef = CardDef {
    name: "Malkavian Game",
    modes: &[ModeDef {
        target: target(TargetKind::Seat, &[Requirement::NotSelf]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::RockPaperScissors(RpsStakes::Pool {
                stake: 2,
                raise: 1,
            })],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Only usable when an ally would be burned in
/// combat. Combat ends. Put this card on that ally; that ally is not
/// burned. Put 1 life on the ally from the blood bank if he or she has no
/// life. Lock the ally. This ally does not unlock as normal. If he or she
/// enters combat, he or she is burned. Burn this card during his or her
/// next unlock phase." Any Methuselah's ally the combat's damage would
/// burn, by any Methuselah but the active one; not a burn as the combat
/// ends (Escaped Mental Patient, LSJ 20070507); its burn never happens
/// (FBI Special Affairs Division: PIB 20121028); no effect begins a new
/// combat with it (LSJ 20020509); burned in its controller's next unlock
/// phase, after the unlocks.
pub static LEFT_FOR_DEAD: CardDef = CardDef {
    name: "Left for Dead",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetAllyWouldBurn]),
        ..mode_of(
            &[Window::AllyWouldBurnInCombat],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[
                Effect::SaveFromCombatBurn,
                Effect::EndCombat,
                Effect::PutOnTarget,
                Effect::TargetLifeIfNone {
                    n: 1,
                    to_start: false,
                },
                Effect::LockTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
                Effect::Layer(Modifier::HostBarredFromNewCombat),
            ],
        )
    }],
    riders: &[
        Rider {
            hook: Hook::HostEntersCombat,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnHostMinion],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Every,
            requires: &[Requirement::HostControllerActive],
            effects: &[Effect::BurnSelf],
        },
    ],
    ..CARD
};

/// "Unique master. Put this card on a Laibon with capacity above 4. This
/// Laibon has +1 bleed and gets an additional vote in any referendum he or
/// she calls." Any Methuselah's Laibon (D11), checked as played; "this
/// Laibon" the bearer while Laibon (rules-qa 9.1).
pub static ANCESTOR_SPIRIT: CardDef = CardDef {
    name: "Ancestor Spirit",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetSect(Sect::Laibon),
                Requirement::TargetCapacityAtLeast(5),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: 1,
                    during: &[],
                    who: Bearer::Sect(Sect::Laibon),
                }),
                Effect::Layer(Modifier::HostVoteWhenCalling(&[Bearer::Sect(Sect::Laibon)])),
            ],
        )
    }],
    ..CARD
};

/// "Unique location. You can lock this card during the polling step of a
/// political action to get +1 vote for each ready Daughter of Cacophony you
/// control. If you control no ready Daughters of Cacophony, you can lock and
/// burn this location during the polling step of a political action to get
/// +1 vote." The Methuselah's own votes, cast on one side (Ventrue
/// Headquarters, rules-qa 1.1); the Daughters counted again through the
/// polling (owner, 2026-11-19), none a legal no-op.
pub static BASTILLE_OPERA_HOUSE: CardDef = CardDef {
    name: "Bastille Opera House",
    modes: &[LOCATION],
    abilities: &[
        bastille_votes(true),
        bastille_votes(false),
        bastille_burn(true),
        bastille_burn(false),
    ],
    ..CARD
};

const fn bastille_votes(favor: bool) -> ModeDef {
    mode_of(
        &[Window::Referendum],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::PollingStep],
        if favor {
            &[
                Effect::LockSelf,
                Effect::MethuselahVotesPerReadyClan {
                    clan: "Daughter of Cacophony",
                    favor: true,
                },
            ]
        } else {
            &[
                Effect::LockSelf,
                Effect::MethuselahVotesPerReadyClan {
                    clan: "Daughter of Cacophony",
                    favor: false,
                },
            ]
        },
    )
}

const fn bastille_burn(favor: bool) -> ModeDef {
    mode_of(
        &[Window::Referendum],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::PollingStep,
            Requirement::ControlsNoReadyClan("Daughter of Cacophony"),
        ],
        if favor {
            &[
                Effect::LockSelf,
                Effect::BurnSelf,
                Effect::MethuselahVotes { n: 1, favor: true },
            ]
        } else {
            &[
                Effect::LockSelf,
                Effect::BurnSelf,
                Effect::MethuselahVotes { n: 1, favor: false },
            ]
        },
    )
}

/// "Master: out-of-turn. Frenzy. Choose an Osebo in combat. That Osebo gets
/// an additional strike each round this combat that does not count against
/// the limit. During the press step each round this combat, that Osebo
/// burns 1 blood." (Osebo.) Either combatant, never on its player's own turn
/// (rulebook "Out-of-turn"); the strike mandatory (PIB 20121028); no burn
/// in a round the combat ended before its press step (LSJ 20010312, LSJ
/// 20001027).
pub static BATTLE_FRENZY: CardDef = CardDef {
    name: "Battle Frenzy",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCombatant,
                Requirement::TargetClan("Osebo"),
            ],
        ),
        ..mode_of(
            &[Window::CombatUntimed],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[
                Effect::Frenzy,
                Effect::FrenzyStrikesEachRound { press_burn: 1 },
            ],
        )
    }],
    ..CARD
};

/// "Unique. Put this card on a Daughter of Cacophony. While this Daughter of
/// Cacophony is unlocked or acting, each unlocked or acting Daughter of
/// Cacophony gets +1 vote." (1 pool; Daughter of Cacophony.) Any
/// Methuselah's, read live.
pub static CONDUCTOR: CardDef = CardDef {
    name: "Conductor",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Daughter of Cacophony"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ClanVotesUnlockedOrActing {
                    clan: "Daughter of Cacophony",
                    n: 1,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Contract. Choose any Samedi and put this card on any minion. The chosen
/// Samedi can enter combat with this minion as a +1 stealth Ⓓ action. This
/// card cannot be put on a Nosferatu or a Giovanni." (Samedi.) The Samedi
/// chosen as played, any Methuselah's, "chosen for the contract" (LSJ
/// 20070708, LSJ 20071109); the action requires a Samedi (LSJ 20080604);
/// another Methuselah's minion (rules-qa 17.3).
pub static DIRTY_CONTRACT: CardDef = CardDef {
    name: "Dirty Contract",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetTakesContracts,
                Requirement::TargetNotOfClan("Nosferatu"),
                Requirement::TargetNotOfClan("Giovanni"),
            ],
        ),
        terms: Some(Terms::AnyVampireOfClan("Samedi")),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::ChooseTermsMinion],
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
            &[Requirement::ActorIsChosen, Requirement::ActorClan("Samedi")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a Gangrel or Gangrel antitribu you control.
/// This vampire is now Ahrimane and Sabbat. This vampire gains one level of
/// Spiritus [spi]. This vampire is now sterile." While the card is on it
/// (Derange, RTR 20201130; rules-qa 104.3); with another clan and sect
/// override, the latest applies.
pub static FERAL_SPIRIT: CardDef = CardDef {
    name: "Feral Spirit",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::AnyOf(&[
                    &[Requirement::TargetClan("Gangrel")],
                    &[Requirement::TargetClan("Gangrel antitribu")],
                ]),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::TargetClanAndSect {
                    clan: "Ahrimane",
                    sect: Sect::Sabbat,
                },
                Effect::Layer(Modifier::BearerDisciplineLevel("spi")),
                Effect::Layer(Modifier::HostSterile),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. This card costs X pool, where X is the number of Gluttons
/// in your ash heap. Put this card in play. You may lock this card to unlock
/// a ready Ishtarri you control. That Ishtarri burns 1 blood. Any vampire
/// may burn this card as a Ⓓ action." (Ishtarri.) X read as the cost is
/// paid; any time (rules-qa 7.7); an Ishtarri with no blood (LSJ 19970707)
/// or unlocked (advanced rules §5.2.4) a legal pick.
pub static GLUTTON: CardDef = CardDef {
    name: "Glutton",
    x_counts: Some(XCount::CopiesInOwnAsh),
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetClan("Ishtarri"),
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[
                    Effect::LockSelf,
                    Effect::UnlockTarget,
                    Effect::TargetBurnsBlood(1),
                ],
            )
        },
        burn_this_by(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Master: unique location. Hunting ground. Lock during your unlock phase
/// to add 1 blood to this card if it has fewer than 3 blood. Lock during
/// your unlock phase to move all the blood on this card to a ready Laibon
/// you control. A vampire can gain blood from only one hunting ground card
/// each turn." (1 pool; Akunanse.) At 3, the add a legal no-op; the move
/// feeds the Laibon from this hunting ground even with none (rules-qa 6.5),
/// the excess over capacity draining.
pub static JUNGLE_HUNTING_GROUND: CardDef = CardDef {
    name: "Jungle Hunting Ground",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::AddCounterBelow(3)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::Controlled,
                    Requirement::ActorReady,
                    Requirement::TargetSect(Sect::Laibon),
                    Requirement::NotHuntingGroundFed,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[
                    Effect::LockSelf,
                    Effect::CountersToTargetBloodFed { all: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique master. Put this card on a ready Harbinger of Skulls you control.
/// The Harbinger of Skulls with this card can burn up to 2 blood from a
/// ready vampire as a +1 stealth Ⓓ action. Any Sabbat vampire can burn this
/// card as a Ⓓ action." (Harbinger of Skulls; burn option.) Each action
/// requires its clan or sect (LSJ 20080604), once each by the same minion a
/// turn (LSJ 20100909); the amount chosen as it resolves (rules-qa 62.4).
pub static LAZARENE_INQUISITOR: CardDef = CardDef {
    name: "Lazarene Inquisitor",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetClan("Harbinger of Skulls"),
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
        ModeDef {
            requires: &[Requirement::ActorClan("Harbinger of Skulls")],
            ..printed_action(
                target(
                    TargetKind::Minion,
                    &[Requirement::TargetVampire, Requirement::ActorReady],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::TargetBurnsBloodUpTo(2),
                ],
            )
        },
        burn_this_by(&[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ]),
    ],
    ..CARD
};

/// "Out-of-turn. Only usable during your influence phase. Not usable if you
/// played a Hanging Fermata during your last turn. No cards named Choir are
/// burned during this influence phase." Counted against its player's next
/// master phase (advanced rules §6.6.2, as Proxy Kissed).
pub static HANGING_FERMATA: CardDef = CardDef {
    name: "Hanging Fermata",
    out_of_turn: true,
    modes: &[mode_of(
        &[Window::InfluencePhaseOwn],
        Actor::Methuselah,
        &[Requirement::NotPlayedByYouLastTurn],
        &[Effect::SpareNamedAtInfluence("Choir")],
    )],
    ..CARD
};

/// "Move 1 blood from each ready Gangrel antitribu you control to a Gangrel
/// antitribu in your uncontrolled region." (Gangrel antitribu.) The exact
/// clan both ends, ready only (D28); the uncontrolled one may exceed its
/// capacity (rules-qa 28.3).
pub static BAY_AND_HOWL: CardDef = CardDef {
    name: "Bay and Howl",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::TargetClan("Gangrel antitribu")],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::OwnReadyOfClanBloodToUncontrolledTarget(
                "Gangrel antitribu",
            )],
        )
    }],
    ..CARD
};

hunting_ground!(CAMPGROUND_HUNTING_GROUND, "Campground Hunting Ground");

/// "Master: unique location. You get 1 additional vote during each
/// political action." (Gangrel antitribu.) Its controller's own vote,
/// either side, once each political action's referendum (rules-qa 122.206).
pub static CITY_GANGREL_CONNECTIONS: CardDef = CardDef {
    name: "City Gangrel Connections",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerReferendumCard),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::PollingStep],
                &[Effect::MethuselahVotes { n: 1, favor: true }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerReferendumCard),
            ..mode_of(
                &[Window::Referendum],
                Actor::Controller,
                &[Requirement::PollingStep],
                &[Effect::MethuselahVotes { n: 1, favor: false }],
            )
        },
    ],
    ..CARD
};

/// "Master. Discard your hand and draw a new one. Do not replace this card
/// until after you discard your hand." The hand discarded and replaced card
/// for card, then this card replaced as a played card is (rules-qa 122.40);
/// a short library draws what it has (LSJ 20060620).
pub static DEAL_WITH_THE_DEVIL: CardDef = CardDef {
    name: "Deal with the Devil",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::DiscardOwnHandReplaced],
    )],
    ..CARD
};

/// "Master: unique location. Hunting ground. During your unlock phase, you
/// may move 1 blood from the blood bank to a ready vampire you control. Any
/// other Methuselah may give you a pool during his or her unlock phase to
/// lock this card to move 1 blood from the blood bank to a ready vampire he
/// or she controls. A vampire can gain blood from only one hunting ground
/// card each turn." (4 pool.) The controller's own use needs no lock.
pub static KINGSTON_PENITENTIARY: CardDef = CardDef {
    name: "Kingston Penitentiary, Ontario",
    modes: &[LOCATION],
    abilities: &[
        hunting_ground_pick!(1, HUNTING_GROUND_PICK),
        ModeDef {
            target: target(TargetKind::Minion, HUNTING_GROUND_PICK),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::Methuselah,
                &[
                    Requirement::OwnTurn,
                    Requirement::OthersControlThisCard,
                    Requirement::CardUnlocked,
                    Requirement::PoolAtLeast(1),
                ],
                &[
                    Effect::LockSelf,
                    Effect::PayPoolToCardController(1),
                    Effect::HuntingGroundBlood(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "Put this card in play and name a Methuselah who controls a vampire who
/// is also in your uncontrolled region. The vampire's controller burns 1
/// pool during his or her unlock phase. He or she can burn an additional
/// pool to attempt to guess the name of the vampire. If the guess is
/// correct, this card is burned." The Methuselah named as played (RTR
/// 19980928), one vampire chosen (LSJ 19990419), hidden from the others
/// (owner's reading, rules-qa Batch 125); each copy its burn and its guess
/// each turn, burned with its vampire, asleep while it is contested, the
/// burn following its control (RTR 19941109).
pub static BETRAYER: CardDef = CardDef {
    name: "Betrayer",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::TargetCopyControlledByOther],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutInPlay,
                Effect::ChooseInPlayCopyOfTarget,
                Effect::Layer(Modifier::ChosenHidden),
                Effect::Layer(Modifier::AgainstFollowsChosen),
                Effect::Layer(Modifier::BurnsWithChosen),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::ActiveIsAgainst],
        effects: &[Effect::BurnPool(1), Effect::GuessChosenForPool(1)],
    }],
    ..CARD
};

/// "Unique. Put this card in play. During your unlock phase, you can burn
/// the top card of your library to move 1 blood from a ready locked vampire
/// to a ready Giovanni. If the card you burned is a master card, burn this
/// card as well. Burn this card if another Methuselah controls a werewolf."
/// (Giovanni; 2 pool.) Any Methuselah's vampires (D11), two of them; the
/// blood moves with a master burned too ("as well"); a werewolf an ally of
/// the subtype (rules-qa 124.4), read live.
pub static GLASS_WALKER_PACT: CardDef = CardDef {
    name: "Glass Walker Pact",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::BurnIfOthersControlSubtype(Label::Werewolf)),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::TargetLocked,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::LibraryAtLeast(1)],
            &[
                Effect::BurnOwnLibraryTopBurnSelfIf(CardType::Master),
                Effect::TargetBloodToReadyOfClan {
                    clan: "Giovanni",
                    n: 1,
                },
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card in play. During your turn, you may lock this card
/// and burn X locations you control to gain X pool." X from 0, the
/// locations picked one at a time, on a minion or not (rules-digest D14).
pub static INSURANCE_SCAM: CardDef = CardDef {
    name: "Insurance Scam",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Controller,
        &[Requirement::OwnTurn, Requirement::CardUnlocked],
        &[Effect::LockSelf, Effect::BurnOwnLocationsForPool],
    )],
    ..CARD
};

/// "Master: out-of-turn. Requires a ready justicar or Inner Circle member.
/// This card is playable during your minion phase. Only usable when a
/// vampire is about to be burned by a blood hunt. Cancel that blood hunt."
/// Gangrel Conspiracy's moment (LSJ 20081203-2), any vampire, its
/// player's own minion phase too.
pub static ABSOLUTION_OF_THE_DIABOLIST: CardDef = CardDef {
    name: "Absolution of the Diabolist",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::TargetHuntedToBurn],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Methuselah,
            &[Requirement::ControlsReadyTitled(&[
                TitleClass::Justicar,
                TitleClass::InnerCircle,
            ])],
            &[Effect::SaveFromHuntBurn { cancels: true }],
        )
    }],
    ..CARD
};

/// "Master. Gain 1 pool."
pub static ASCENDANCE: CardDef = CardDef {
    name: "Ascendance",
    modes: &[mode_of(
        &[Window::MasterPhase],
        Actor::Methuselah,
        &[],
        &[Effect::GainPool(1)],
    )],
    ..CARD
};

/// "Master: out-of-turn. Cancel a blood hunt called on a Black Hand
/// vampire you control. You may play this card during your turn." Gangrel
/// Conspiracy's moment (LSJ 20081203-2).
pub static EBONY_FOX_HUNT: CardDef = CardDef {
    name: "Ebony Fox Hunt",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetHuntedToBurn,
                Requirement::Controlled,
                Requirement::TargetBlackHand,
            ],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Methuselah,
            &[],
            &[Effect::SaveFromHuntBurn { cancels: true }],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a Black Hand vampire. Vampires must burn 1
/// blood to attempt to block this Black Hand vampire. A vampire can have
/// only one Dominion." A cost (adv. §3.3.3), the Black Hand read live.
pub static DOMINION: CardDef = CardDef {
    name: "Dominion",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetBlackHand,
                Requirement::TargetWithout(Holding::Named("Dominion")),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::VampireBlockersOfHostToll {
                    n: 1,
                    black_hand: true,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card in play. Brujah princes and Brujah justicars get
/// +1 stealth on bleed actions. Any minion may burn this card as a Ⓓ
/// action; Ventrue and Malkavians get -1 stealth on that action." Every
/// Methuselah's (rules-digest D11), the clans as printed (not antitribu),
/// the effective title read live.
pub static CARTHAGE_REMEMBERED: CardDef = CardDef {
    name: "Carthage Remembered",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanStat {
                clan: "Brujah",
                stat: Stat::Stealth,
                n: 1,
                own: false,
                titled: Titled::In(&[TitleClass::Prince, TitleClass::Justicar]),
                during: &[ActionKind::Bleed],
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
                clan: "Ventrue",
                n: -1,
            },
            Effect::StealthForClan {
                clan: "Malkavian",
                n: -1,
            },
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Master: location. Each Sabbat vampire you control gets +1 intercept
/// when attempting to block actions directed against Sabbat vampires you
/// control. A Methuselah may have only one Communal Haven: Temple in
/// play." An action targeting such a vampire; a bleed is at the
/// Methuselah.
pub static COMMUNAL_HAVEN_TEMPLE: CardDef = CardDef {
    name: "Communal Haven: Temple",
    modes: &[master_in_play(
        &[Requirement::OnePerMethuselah],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::OwnSectInterceptVsTargetingOwnSect {
                sect: Sect::Sabbat,
                n: 1,
            }),
        ],
    )],
    ..CARD
};

/// "Master: archetype. Put this card on a Sabbat vampire you control. Once
/// per turn, when this vampire calls a referendum and it passes, he or she
/// gains 1 blood from the blood bank. A vampire can have only one
/// archetype." After the referendum's effects (LSJ 20090115-2), in torpor
/// too (rules-digest D25); once a turn by the rulebook's one political
/// action a minion a turn.
pub static GURU: CardDef = CardDef {
    name: "Guru",
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            Requirement::TargetSect(Sect::Sabbat),
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::OwnReferendumPassedAfterEffects,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master: archetype. Trifle. Put this card on a Sabbat vampire you
/// control. Once per turn, when a minion opposing this vampire in combat
/// dodges or ends combat as a strike, this vampire gains 1 blood from the
/// blood bank. A vampire can have only one archetype." The strike
/// resolved; any turn (rules-digest D32); in torpor too (D25).
pub static CREEP_SHOW: CardDef = CardDef {
    name: "Creep Show",
    trifle: true,
    modes: &[archetype(
        &[
            Requirement::Controlled,
            Requirement::TargetVampire,
            Requirement::TargetSect(Sect::Sabbat),
            NO_ARCHETYPE,
        ],
        &[Effect::PutOnTarget],
    )],
    riders: &[Rider {
        hook: Hook::CombatOpponentEvades,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Master. Burn a weapon that costs more than 2 pool or inflicts (with a
/// regular strike) aggravated damage or more than 3 damage. The bearer of
/// the weapon takes 1 damage. This damage cannot be prevented." Any
/// Methuselah's; the damage its own strike's against a generic opponent
/// (RTR 19980623, adv. §4.10.3); the damage read before the burn.
pub static ILLEGAL_SEARCH_AND_SEIZURE: CardDef = CardDef {
    name: "Illegal Search and Seizure",
    modes: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[Requirement::TargetWeaponSeizable {
                pool_above: 2,
                damage_above: 3,
            }],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::UnpreventableDamageTargetCardHost(1),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Political actions cost 1
/// additional blood. Any vampire can call a referendum to burn this card
/// as a +1 stealth political action." Every Methuselah's political action,
/// its own burn included, a surcharge paid as it resolves (rules-qa 42.6,
/// 117.2); an ally playing as a vampire pays life (73.5).
pub static BUREAUCRATIC_OVERLOAD: CardDef = CardDef {
    name: "Bureaucratic Overload",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ActionKindToll {
                kind: ActionKind::Political,
                n: 1,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    ..CARD
};

/// "Unique master. Put this card into play. During your unlock phase, put
/// 1 counter on this card from the blood bank. When this card has 5
/// counters on it, it is burned and you gain 5 pool. Any Methuselah can
/// use a master phase action and discard a master card from his or her
/// hand to take control of the Brothers Grimm. You may cancel that (and
/// keep the Brothers Grimm) by discarding a master card from your hand."
/// Another Methuselah's take (rules-digest D12); its costs spent though
/// kept; the counters stay with the card; the pool its controller's then
/// (rules-qa 32.7).
pub static BROTHERS_GRIMM: CardDef = CardDef {
    name: "Brothers Grimm",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[
                Requirement::MasterPhaseActionLeft,
                Requirement::OthersControlThisCard,
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::TakeControlOfSourceUnlessKept,
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[
            Effect::AddCounter(1),
            Effect::AtCountersBurnAndGain { at: 5, pool: 5 },
        ],
    }],
    ..CARD
};

/// "Master. Put this card on an uncontrolled minion in your prey's
/// uncontrolled region. This card remains in play. No transfers can be used
/// to move blood to or from that card. Any minion may burn this card as a
/// +1 stealth Ⓓ action." Named by position as played (LSJ 20040728); only
/// transfers barred, influenced out it stays on, the bar back with
/// Banishment (LSJ 20010211); merging allowed (LSJ 20030422).
pub static BRAINWASH: CardDef = CardDef {
    name: "Brainwash",
    modes: &[ModeDef {
        terms: Some(Terms::PreySlot),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[Requirement::PreyHasUncontrolled],
            &[
                Effect::PutOnNamedSlot,
                Effect::Layer(Modifier::NoTransfersOnSlot),
            ],
        )
    }],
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

/// "Master: unique location. Any minion you control may burn 1 blood on
/// an uncontrolled minion in your prey's uncontrolled region as a Ⓓ
/// action." The minion named by position as announced (D1), re-checked as
/// it resolves; an empty one a legal no-op (D14).
pub static CAIRO_INTL_AIRPORT: CardDef = CardDef {
    name: "Cairo Int'l Airport",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Seat,
            &[Requirement::TargetPrey, Requirement::TargetHasUncontrolled],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::YouControlThisCard],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnFromTargetSeatSlot(1),
            ],
        )
    }],
    ..CARD
};

/// "Master. Put this card on a ready vampire. This vampire doesn't unlock
/// as normal. During his or her controller's unlock phase, that vampire
/// either puts Society Games on a younger locked vampire or burns 1 blood
/// to unlock. If the vampire choses to move Society Games but there is no
/// locked younger vampire, Society Games is burned." Any Methuselah's;
/// each copy its own (RTR 19951017, adv. §1.15): unpaid by the phase's end,
/// it moves; an unlocked host may pay too, keeping the card (rules-qa
/// 126.106; D14); one paid and the other moved, the vampire unlocks
/// (rules-qa 126.105).
pub static KINDRED_SOCIETY_GAMES: CardDef = CardDef {
    name: "Kindred Society Games",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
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
    riders: &[Rider {
        hook: Hook::UnlockPhaseEnd,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::MoveToYoungerLockedUnlessUnlockPaid],
    }],
    ..CARD
};

/// "Master: unique location. You may lock this card to give a Malkavian
/// you control +X stealth until the end of the turn, where X is the amount
/// of blood the Malkavian burns. You may only increase your stealth to 1
/// greater than the blocking minion's current intercept. Any minion can
/// burn this location as a Ⓓ action." The acting Malkavian (the clan),
/// while stealth is needed (rules-digest D15); X from 1, chosen as used;
/// again whenever unlocked, the same action too (TOM 19960109).
pub static FOREST_OF_SHADOWS: CardDef = CardDef {
    name: "Forest of Shadows",
    modes: &[LOCATION],
    abilities: &[
        ModeDef {
            terms: Some(Terms::XBloodToOneAboveIntercept),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Controller,
                &[
                    Requirement::CardUnlocked,
                    Requirement::OtherActingControlled,
                    Requirement::OtherActingClan("Malkavian"),
                    Requirement::StealthNeeded,
                ],
                &[Effect::LockSelf, Effect::ActingBurnsXForStealthThisTurn],
            )
        },
        burn_this_by(&[]),
    ],
    ..CARD
};

/// "Unique master. Put this card in play. When any other Methuselah is
/// ousted, the current turn ends (after the current action is concluded,
/// if any), and this card is burned. The predator of the ousted Methuselah
/// (if more than one was ousted, go clockwise from the left of the
/// Methuselah whose turn just ended) takes the next turn." After the
/// action's after-resolution plays; the minion phase ends, no discard
/// phase (LSJ 20090731); several ousted: LSJ 20050808's table.
pub static LAST_STAND: CardDef = CardDef {
    name: "Last Stand",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::TurnEndsOnOtherOust),
        ],
    )],
    ..CARD
};

/// "Master: out-of-turn. Boon. Only usable when you are being ousted.
/// Other Methuselahs may bid pool to keep you in the game. If one does, put
/// this card in play. As a master phase action, the high bidder may steal
/// up to 2 pool from you. You may burn this card by giving that Methuselah
/// 6 pool during your master phase." In the decision point before the
/// oust, not on its player's turn; a starting bid keeping them in (ANK
/// 20190827), only the high bidder paying, to them (LSJ 20031121-1); no
/// bid, played to no effect (LSJ 20040601). The auction's procedure:
/// clockwise from their left, +1 raises, a pass final (rules-qa 126.75).
pub static EXTREMIS_BOON: CardDef = CardDef {
    name: "Extremis Boon",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Seat,
            &[Requirement::TargetSelf, Requirement::TargetSeatOusting],
        ),
        ..mode_of(
            &[Window::Ousting],
            Actor::Methuselah,
            &[Requirement::NotOwnTurn],
            &[Effect::PutInPlay, Effect::BoonAuction],
        )
    }],
    abilities: &[
        ModeDef {
            terms: Some(Terms::Count { min: 1, max: 2 }),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[
                    Requirement::UserIsAgainst,
                    Requirement::MasterPhaseActionLeft,
                ],
                &[
                    Effect::SpendMasterPhaseAction,
                    Effect::StealPoolFromControllerX,
                ],
            )
        },
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[Requirement::PoolAtLeast(6)],
            &[Effect::GivePoolToAgainst(6), Effect::BurnSelf],
        ),
    ],
    ..CARD
};

/// "Master: out-of-turn. Put this card on a vampire who successfully hunts.
/// This vampire does not gain any blood from the hunt. This vampire doesn't
/// unlock as normal during his or her unlock phase. During this vampire's
/// next unlock phase, burn this card." Played after the hunt resolved, the
/// blood it left taken back (rules-qa 126.123); copies by other Methuselahs
/// after the same action, all burned in the vampire's next unlock phase
/// (TOM 19950921); not on a hunt that gained nothing (LSJ 20050720-2).
pub static MASQUERADE_ENDANGERED: CardDef = CardDef {
    name: "Masquerade Endangered",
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
            &[
                Effect::PutOnTarget,
                Effect::TargetLosesHuntBlood,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[Requirement::HostControllerActive],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Master. Burn a scarce vampire in torpor or move a ready scarce vampire to
/// his or her controller's uncontrolled region, with all cards and counters on
/// him or her (which are out of play as long as the vampire remains out of
/// play)."
pub static MISTRUST: CardDef = CardDef {
    name: "Mistrust",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetScarce,
                    Requirement::TargetInTorpor,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::BurnTargetMinion],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetScarce,
                    Requirement::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::TargetToControllersUncontrolled],
            )
        },
    ],
    ..CARD
};

/// "Contract. Choose an Banu Haqim and put this card on a ready minion. The
/// chosen Banu Haqim can enter combat with the attached minion as a +1
/// stealth Ⓓ action." Dirty Contract's readings: the Banu Haqim chosen as
/// played, any Methuselah's, "chosen for the contract"; the action requires
/// a Banu Haqim (LSJ 20080604); another Methuselah's minion (rules-qa 17.3).
pub static CONTRACT: CardDef = CardDef {
    name: "Contract",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::ActorReady, Requirement::TargetTakesContracts],
        ),
        terms: Some(Terms::AnyVampireOfClan("Banu Haqim")),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::ChooseTermsMinion],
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
                Requirement::ActorIsChosen,
                Requirement::ActorClan("Banu Haqim"),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Unique location. During your master phase, you can move 1 counter from
/// your pool to this card. Lock and burn X counters from this card during
/// your influence phase to steal a vampire controlled by your prey with
/// capacity less than X. Any vampire can burn this card as a Ⓓ action."
/// (2 pool.) Once per phase each (phase windows); X named as used, above
/// the target's capacity; the vampire stolen for good, torpid too.
pub static GRAND_TEMPLE_OF_SET: CardDef = CardDef {
    name: "Grand Temple of Set",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Controller,
            &[],
            &[Effect::PoolToCounter(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ControlledByPrey,
                    Requirement::NotControlled,
                    Requirement::TargetCapacityBelowCounters,
                ],
            ),
            terms: Some(Terms::XCountersAboveTargetCapacity),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[Requirement::CardUnlocked],
                &[
                    Effect::LockSelf,
                    Effect::RemoveCountersX,
                    Effect::StealTargetVampire,
                ],
            )
        },
        VAMPIRES_BURN_THIS,
    ],
    ..CARD
};

/// "Unique location. Any Banu Haqim can add 1 blood to this card as an
/// action. During your influence phase, you can move any amount of blood
/// from this card to an Banu Haqim in your uncontrolled region." (1 pool.)
/// The blood from the bank, one per action, at 0 stealth (LSJ 19991004,
/// LSJ 20000929), directed at the controller when another's Banu Haqim
/// takes it (rules-qa 6.8); the move once per influence phase (LSJ
/// 19970916), over capacity too (rules-qa 28.3).
pub static HEARTBLOOD_OF_THE_CLAN: CardDef = CardDef {
    name: "Heartblood of the Clan",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorClan("Banu Haqim")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DirectedAtSourceController,
                Effect::AddCounter(1),
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[Requirement::TargetClan("Banu Haqim")],
            ),
            terms: Some(Terms::XCounters),
            ..mode_of(
                &[Window::InfluencePhaseOwn],
                Actor::Controller,
                &[Requirement::CountersAtLeast(1)],
                &[Effect::CountersXToUncontrolledTarget],
            )
        },
    ],
    ..CARD
};

/// "Master: unique location. Lock to give a vampire who successfully hunts
/// an additional blood from the blood bank. (Ignore excess blood.)" (2
/// pool.) Any Methuselah's vampire, a card's hunt too, from the bank (RTR
/// 20030519); a hunt gaining no blood is not successful (LSJ 20050720-2).
pub static INBASE_DISCOTEK_FRANKFURT: CardDef = CardDef {
    name: "Inbase Discotek, Frankfurt",
    modes: &[LOCATION],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Controller,
        &[Requirement::CardUnlocked, Requirement::ActionHuntSucceeded],
        &[Effect::LockSelf, Effect::BloodToActing(1)],
    )],
    ..CARD
};

/// "Unique location. Lock during the polling step of a political action to
/// get +1 vote, with an additional +1 vote if the card named Ventrue
/// Headquarters is not in play." (1 pool.) The Methuselah's own votes, cast
/// as it locks; any Methuselah's Ventrue Headquarters, read as it locks, a
/// contested one not in play.
pub static THE_MAUSOLEUM_VENICE: CardDef = CardDef {
    name: "Mausoleum, Venice, The",
    modes: &[LOCATION],
    abilities: &[
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[
                Requirement::PollingStep,
                Requirement::CardUnlocked,
                Requirement::YouControlThisCard,
                Requirement::NamedInPlay("Ventrue Headquarters"),
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 1, favor: true },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[
                Requirement::PollingStep,
                Requirement::CardUnlocked,
                Requirement::YouControlThisCard,
                Requirement::NamedInPlay("Ventrue Headquarters"),
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 1, favor: false },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[
                Requirement::PollingStep,
                Requirement::CardUnlocked,
                Requirement::YouControlThisCard,
                Requirement::NoneNamedInPlay("Ventrue Headquarters"),
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 2, favor: true },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Methuselah,
            &[
                Requirement::PollingStep,
                Requirement::CardUnlocked,
                Requirement::YouControlThisCard,
                Requirement::NoneNamedInPlay("Ventrue Headquarters"),
            ],
            &[
                Effect::LockSelf,
                Effect::MethuselahVotes { n: 2, favor: false },
            ],
        ),
    ],
    ..CARD
};

/// "Put this card in play and choose a Methuselah. While this card is in
/// play, the chosen Methuselah's hand size is reduced by one. Any vampire
/// may burn this card as a Ⓓ action." Any Methuselah, its player too (as
/// Hand Intervention's, rules-qa 70.1); gone with the card (PIB 20121028).
pub static AGGRESSIVE_TACTICS: CardDef = CardDef {
    name: "Aggressive Tactics",
    modes: &[ModeDef {
        target: target(TargetKind::Seat, &[]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutInPlay,
                Effect::RememberTargetSeat,
                Effect::Layer(Modifier::HandSizeForChosen(-1)),
            ],
        )
    }],
    abilities: &[burn_this_by(&[Requirement::ActorVampire])],
    ..CARD
};

/// "Put this card on any ready Brujah. Toreador cannot attempt to block
/// the actions of that vampire. This card may be burned by any Toreador as
/// a Ⓓ action." (1 pool; Brujah.) Any Methuselah's Brujah; every
/// Methuselah's Toreador, the clan read live; the burn an action requiring
/// a Toreador (LSJ 20080604).
pub static ARTISTICALLY_INEPT: CardDef = CardDef {
    name: "Artistically Inept",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Brujah"),
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::ClanCannotBlockBearer("Toreador")),
            ],
        )
    }],
    abilities: &[burn_this_by(&[Requirement::ActorClan("Toreador")])],
    ..CARD
};

/// "Put this card on a Gangrel antitribu. The vampire with this card gets
/// -1 stealth." Any Methuselah's, torpid too.
pub static BESTIAL_VISAGE: CardDef = CardDef {
    name: "Bestial Visage",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gangrel antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, stealth_on_bearer(-1)],
        )
    }],
    ..CARD
};

/// "Master: out-of-turn. Frenzy. Only usable when a ready Brujah
/// controlled by another Methuselah takes an action that remains
/// unblocked. The Brujah's action is unsuccessful. Choose a ready unlocked
/// minion in play; the minion and the Brujah cannot have the same
/// controller. The Brujah enters combat with that minion, locking him or
/// her." A ready acting Brujah only (RTR 19980623); none to choose, not
/// played (RTR 19980928); no modifier or reaction before the combat (TOM
/// 19950829) but the chosen's to its coming combat, unlocked if it ends
/// the action (Obedience, LSJ 20090531); the action failed (LSJ 20011016),
/// the minion no blocker (RTR 19950906).
pub static BRUJAH_FRENZY: CardDef = CardDef {
    name: "Brujah Frenzy",
    out_of_turn: true,
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::ActorReady,
                Requirement::TargetUnlocked,
                Requirement::TargetNotOfActingController,
            ],
        ),
        ..mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::Methuselah,
            &[
                Requirement::NotOwnTurn,
                Requirement::ActingOtherController,
                Requirement::ActingClan("Brujah"),
                Requirement::ActingReady,
                Requirement::BlocksDeclined,
            ],
            &[Effect::FailsIntoCombatWithTarget],
        )
    }],
    ..CARD
};

/// "Put this card in play. Ministries do not unlock as normal. Each
/// Ministry may burn 1 blood to unlock during each of his or her
/// controller's unlock phases. This card may be burned by any vampire as a
/// Ⓓ action; Ministries get -1 stealth when attempting that action." (2
/// pool.) Every Methuselah's Ministries, the clan read live; an infernal
/// one's pool still unlocks it (LSJ 20050114); with another card's hold,
/// unlocked once every hold is paid (rules-qa 121.105).
pub static CHILDREN_OF_OSIRIS: CardDef = CardDef {
    name: "Children of Osiris",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanDoesNotUnlock("Ministry")),
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::Controlled,
                    Requirement::TargetVampire,
                    Requirement::TargetClan("Ministry"),
                    Requirement::TargetLocked,
                    Requirement::BloodAtLeast(1),
                ],
            ),
            limit: Some(Limit::PerPhaseEachTarget),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Methuselah,
                &[],
                &[Effect::TargetBurnsBloodToUnlock],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::StealthForClan {
                    clan: "Ministry",
                    n: -1,
                },
                Effect::BurnSource,
            ],
        ),
    ],
    ..CARD
};

/// "Move 1 blood from each ready Pander you control to a Pander in your
/// uncontrolled region." (Pander.) As Bay and Howl's.
pub static CONVERGENCE: CardDef = CardDef {
    name: "Convergence",
    modes: &[ModeDef {
        target: target(
            TargetKind::Uncontrolled,
            &[Requirement::TargetClan("Pander")],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::OwnReadyOfClanBloodToUncontrolledTarget("Pander")],
        )
    }],
    ..CARD
};

/// "Put this card in play. Each Ventrue burns 1 blood during his or her
/// controller's unlock phase, and each Ventrue who cannot burn a blood is
/// locked instead. Any vampire can burn this card as a +1 stealth Ⓓ
/// action." Every Methuselah's Ventrue, torpid too, in their own unlock
/// phase.
pub static CULTIVATED_BLOOD_SHORTAGE: CardDef = CardDef {
    name: "Cultivated Blood Shortage",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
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
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ActiveClanBurnsBloodElseLocked {
            clan: "Ventrue",
            n: 1,
        }],
    }],
    ..CARD
};

/// "Put this card on a Lasombra. The vampire with this card does not
/// unlock as normal. During his or her controller's unlock phase, this
/// vampire may burn 1 blood to unlock. This vampire cannot cast votes or
/// ballots. He or she may burn this card as a Ⓓ action." Any Methuselah's
/// Lasombra; an infernal one's pool still unlocks it (LSJ 20050114).
pub static DETECTION: CardDef = CardDef {
    name: "Detection",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Lasombra"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::HostDoesNotUnlock),
                Effect::Layer(Modifier::CastsNoVotes),
            ],
        )
    }],
    abilities: &[
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostLocked, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnBloodToUnlock],
        ),
        burn_this_by(&[Requirement::ActorIsHost]),
    ],
    ..CARD
};

/// "Put this card on a Gangrel. This vampire gets -1 bleed."
pub static GANGREL_ATAVISM: CardDef = CardDef {
    name: "Gangrel Atavism",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Gangrel"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Bleed,
                    n: -1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card in play. Any Giovanni burns 1 additional
/// blood when attempting to block an action. This card may be burned by any
/// minion as a Ⓓ action." A cost of the attempt (advanced rules §3.3.3).
pub static GIOVANNI_DISCRIMINATION: CardDef = CardDef {
    name: "Giovanni Discrimination",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ClanBlockToll {
                clan: "Giovanni",
                n: 1,
            }),
        ],
    )],
    abilities: &[burn_this_by(&[])],
    ..CARD
};

/// "Only usable if you have at least one unlocked Ravnos in play. Lock one
/// of your Ravnos. Move the top card in the crypt of any Methuselah to that
/// Methuselah's ash heap. If the card you place in the ash heap is a
/// prince, gain 2 pool." (2 pool; Ravnos.) Any crypt, one's own too (TOM
/// 19960419); not at an empty one (RTR 20000501, LSJ 20070411-2).
pub static GOODNIGHT_SWEET_PRINCE: CardDef = CardDef {
    name: "Goodnight, Sweet Prince",
    modes: &[ModeDef {
        target: target(TargetKind::Seat, &[Requirement::TargetCryptNotEmpty]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::AnyReadyVampire,
            &[Requirement::ActorUnlocked],
            &[
                Effect::LockActor,
                Effect::BurnTargetCryptTop {
                    only_vampire_with: None,
                    pool_if: Some((TitleClass::Prince, 2)),
                },
            ],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on any ready vampire. This vampire gets +1
/// stealth when attempting to commit diablerie. This vampire may not cast
/// votes or ballots during a referendum to call a blood hunt on this
/// vampire."
pub static HUNT_CLUB: CardDef = CardDef {
    name: "Hunt Club, The",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: 1,
                    during: &[ActionKind::Diablerie],
                    who: Bearer::Any,
                }),
                Effect::Layer(Modifier::CastsNoVotesInBloodHuntOnBearer),
            ],
        )
    }],
    ..CARD
};

/// "Put this card on a Tremere antitribu with a title. The vampire with
/// this card cannot cast votes or ballots." The title read as played.
pub static INFAMOUS_WARLOCK: CardDef = CardDef {
    name: "Infamous Warlock",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Tremere antitribu"),
                Requirement::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[Effect::PutOnTarget, Effect::Layer(Modifier::CastsNoVotes)],
        )
    }],
    ..CARD
};

/// "Lock all ready Tremere." Every Methuselah's.
pub static LETTER_FROM_VIENNA: CardDef = CardDef {
    name: "Letter from Vienna",
    modes: &[master_in_play(&[], &[Effect::LockReadyOfClan("Tremere")])],
    ..CARD
};

/// "Choose a ready Malkavian. Put this card on the vampire. Each time the
/// Malkavian takes an action, his or her controller flips a coin. If the
/// result is heads, continue with the action. If the result is tails, the
/// action fails: his or her controller burns 1 pool and locks the
/// Malkavian." (2 pool.) Flipped as the as-announced window closes (Evan
/// Klein's, rules-qa 16.6); failed, not blocked (LSJ 20070219), its NRA
/// and caps counted (ANK 20211015, RTR 20180719).
pub static ALTERNATE_PERSONALITY: CardDef = CardDef {
    name: "Malkavian Derangement: Alternate Personality",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Malkavian"),
                Requirement::ActorReady,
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
        hook: Hook::HostActionAnnounced,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::CoinFlipActionFails { toll_pool: 1 }],
    }],
    ..CARD
};

/// "Put this card on a Malkavian antitribu. This vampire cannot perform
/// actions. Vampires can burn this card as a Ⓓ action." No action of any
/// kind (rules-qa 113.39's reading).
pub static PARANOIA: CardDef = CardDef {
    name: "Malkavian Derangement: Paranoia",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetClan("Malkavian antitribu"),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::Layer(Modifier::OnlyActions(&[])),
            ],
        )
    }],
    abilities: &[burn_this_by(&[Requirement::ActorVampire])],
    ..CARD
};

/// "Put this card in play. Any minion attempting a political action gets
/// -1 stealth. This card may be burned by any minion who is not Tremere as
/// a Ⓓ action." (1 pool; Malkavian.)
pub static MALKAVIAN_SEVEN_MISERIES: CardDef = CardDef {
    name: "Malkavian Seven Miseries, The",
    modes: &[master_in_play(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::EveryMinionStat {
                stat: Stat::Stealth,
                n: -1,
                during: &[ActionKind::Political],
            }),
        ],
    )],
    abilities: &[burn_this_by(&[Requirement::ActorNotClan("Tremere")])],
    ..CARD
};

/// "Choose a card you control. Starting to your left and proceeding
/// clockwise, other Methuselahs may bid pool for control of that card.
/// Highest bidder takes control of the card. You collect pool from the two
/// highest bidders." (Malkavian.) A vampire too (LSJ 20000717), its cards
/// following (ANK 20221207); the player never bids (LSJ 20030604); the new
/// controller's requirements not checked (TOM 19960226-1); an equipment
/// moved onto the winner's minion (LSJ 20030606).
pub static MALKAVIAN_TIME_AUCTION: CardDef = CardDef {
    name: "Malkavian Time Auction",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::Controlled, Requirement::TargetHasNoCardInPlay],
            ),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::AuctionAmongOthers],
            )
        },
        ModeDef {
            target: target(TargetKind::Card, &[Requirement::Controlled]),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Methuselah,
                &[],
                &[Effect::AuctionAmongOthers],
            )
        },
    ],
    ..CARD
};

/// "Unique master. Put this card in play. Lock to look at and reorder the
/// top 4 cards of your library. Any vampire may steal this card for his or
/// her controller as a Ⓓ action." Whenever its controller holds the
/// impulse (as the Fragment of the Book of Nod, ANK 20200616).
pub static THE_MARRAKESH_CODEX: CardDef = CardDef {
    name: "Marrakesh Codex, The",
    modes: &[master_in_play(&[], &[Effect::PutInPlay])],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[
                Effect::LockSelf,
                Effect::ReorderTopOfLibrary {
                    n: 4,
                    may_bottom: false,
                },
            ],
        ),
        steal_this(&[Requirement::ActorVampire]),
    ],
    ..CARD
};

/// "Master: unique location. Lock to unlock any card you control that is not
/// a minion. If you do so, neither that card nor this location unlock as
/// normal on your next unlock phase." (1 pool.) Whenever its controller holds
/// the impulse, during an action too (LSJ 20081126); a locked card, so never
/// itself (rules-qa 48.7's engine exception: an unlock to no effect).
pub static HOUSE_OF_SORROW: CardDef = CardDef {
    name: "House of Sorrow",
    modes: &[LOCATION],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::Controlled,
                Requirement::TargetLocked,
                Requirement::TargetCardNot(CardFilter::Type(CardType::Ally)),
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Controller,
            &[Requirement::CardUnlocked],
            &[Effect::LockSelf, Effect::UnlockTargetCardBothSkipNext],
        )
    }],
    ..CARD
};

/// "Unique master. Put this card on a vampire of capacity 1, and put three
/// cards from your hand, ash heap or library on this card, face up but out of
/// play. This vampire may play other copies of these cards as if he or she
/// had the Discipline required (if any) at superior." Any Methuselah's
/// vampire; the three chosen as it resolves, after its replacement (LSJ
/// 20100630), a search (ANK 20220903); at either level (LSJ 20090508), one
/// requirement a play (LSJ 20011217, 20100317), not having it (LSJ
/// 19980303); burned with the card (LSJ 20021128).
pub static INCEPTOR: CardDef = CardDef {
    name: "Inceptor",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtMost(1),
            ],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Methuselah,
            &[],
            &[
                Effect::PutOnTarget,
                Effect::SearchStore {
                    n: 3,
                    filter: CardFilter::Any,
                    from: StoreFrom::HandAshOrLibrary,
                },
                Effect::Layer(Modifier::BearerPlaysStoredNamesAsIf),
            ],
        )
    }],
    ..CARD
};
