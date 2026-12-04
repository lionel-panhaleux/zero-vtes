//! Card definitions: `equipment` shard.

use super::*;

/// The one vehicle a minion can have (the vehicles' shared clause).
const ONE_VEHICLE: &[Requirement] = &[Requirement::ActorWithout(Holding::Label(Label::Vehicle))];

/// "Vehicle. This minion gets +1 intercept. A minion can have only one
/// vehicle."
pub static SPORT_BIKE: CardDef = CardDef {
    name: "Sport Bike",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Intercept,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    ..CARD
};

/// "Vehicle. The action to equip with this vehicle is with an additional +1
/// stealth. This minion gets +1 stealth during hunt, recruit and employ
/// actions. If this minion is blocked by a prince or an archbishop (during
/// any action), burn this vehicle. A minion can have only one vehicle." The
/// equip stealth counts when it is taken from another minion too (LSJ
/// 20060222); the burn applies as the block resolves, before anything else
/// (ANK 20220116). Hartmut Stover is an archbishop (Reign of Stanislava).
pub static UNLICENSED_TAXICAB: CardDef = CardDef {
    name: "Unlicensed Taxicab",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::AddStealth(1),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[ActionKind::Hunt, ActionKind::Recruit, ActionKind::Employ],
                who: Bearer::Any,
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[Requirement::BlockerTitleIn(&[
            TitleClass::Prince,
            TitleClass::Archbishop,
        ])],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Unique. This Ravnos gets +1 bleed. Once each combat, this Ravnos can
/// strike: dodge." A minion that is not Ravnos may take it from another
/// minion (ANK 20180719-3) and gets nothing from it (rules-qa 9.1).
pub static TREASURED_SAMADJI: CardDef = CardDef {
    name: "Treasured Samadji",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Clan("Ravnos"),
            }),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::HostClan("Ravnos")],
            &[Effect::Strike(StrikeKind::Dodge)],
        )
    }],
    ..CARD
};

/// "Unique. The bearer gets -2 stealth during bleed actions. This vampire
/// can bleed as a Ⓓ action that costs 1 blood; this action gets +3 bleed if
/// the target Methuselah controls no ready unlocked minions." The granted
/// bleed is a bleed (one a turn) and this copy's action; its cost and the
/// +3 are read at resolution, and it fizzles if the Codex is no longer on
/// the acting vampire then (RTR 19960221).
pub static CODEX_OF_THE_EDENIC_GROUNDSKEEPERS: CardDef = CardDef {
    name: "Codex of the Edenic Groundskeepers",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: -2,
                during: &[ActionKind::Bleed],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::PayBlood(1),
            Effect::BleedIfTargetHasNoReadyUnlocked(3),
        ],
    )],
    ..CARD
};

/// "Electronic equipment. The minion with this equipment may bleed at +1 bleed
/// as a Ⓓ action. No other equipment can increase the bleed amount of this
/// action." An owner-added legacy card. The granted bleed is a bleed (one a
/// turn) and this copy's action; it fizzles if the phone is no longer on the
/// acting minion (RTR 19960221).
pub static CAMERA_PHONE: CardDef = CardDef {
    name: "Camera Phone",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            bleed(1, false),
            Effect::NoOtherEquipmentBleed,
        ],
    )],
    ..CARD
};

/// "Electronic. The bearer gets +1 bleed. A minion can have only one Laptop
/// Computer." An owner-added legacy card.
pub static LAPTOP_COMPUTER: CardDef = CardDef {
    name: "Laptop Computer",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::ActorWithout(Holding::Named("Laptop Computer"))],
        &[
            Effect::DeclareAction(ActionKind::Equip),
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

/// "Vehicle. This Anarch gets +1 bleed. Allies and younger vampires get -1
/// intercept against this Anarch. Vampires can burn this card as a Ⓓ action
/// that costs 1 pool; if that action is successful, this Anarch is locked
/// and does not unlock as normal during their next unlock phase. A minion
/// can have only one vehicle." The Anarch clauses read the current bearer
/// (rules-qa 9.1); the burn is directed at the card's controller.
pub static STOLEN_POLICE_CRUISER: CardDef = CardDef {
    name: "Stolen Police Cruiser",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Sect(Sect::Anarch),
            }),
            Effect::Layer(Modifier::YoungerInterceptAgainstBearer {
                n: -1,
                who: Bearer::Sect(Sect::Anarch),
            }),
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
            Effect::LockHostSkipNextUnlock(Bearer::Sect(Sect::Anarch)),
        ],
    )],
    ..CARD
};

/// "Unique. The bearer with Auspex [aus] gets +1 intercept. The bearer with
/// superior Auspex [AUS] can burn 1 blood during an action to get an
/// additional +1 intercept." The burn follows the "during X" template:
/// once per action (rules-qa 9.6), only while the bearer attempts to block
/// and the intercept is needed (rules-qa 3.2, 9.6).
pub static BOWL_OF_CONVERGENCE: CardDef = CardDef {
    name: "Bowl of Convergence",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Intercept,
                n: 1,
                during: &[],
                who: Bearer::Discipline("aus"),
            }),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::HostDiscipline("AUS"),
                Requirement::HostBloodAtLeast(1),
                Requirement::InterceptNeeded,
            ],
            &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
        )
    }],
    ..CARD
};

/// The equip action of an equipment with nothing else on its mode.
const EQUIP: ModeDef = mode_of(
    &[Window::ActionDeclareEquip],
    Actor::ActingCandidate,
    &[],
    &[Effect::DeclareAction(ActionKind::Equip)],
);

/// "Weapon: gun. Strike: 2R damage, with 1 optional maneuver each combat."
pub static MAGNUM_44: CardDef = CardDef {
    name: ".44 Magnum",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Weapon: gun. Strike: 2R damage, with 1 optional maneuver each combat.
/// After the bearer strikes with this gun, they get 1 optional additional
/// strike (limited), only usable to strike with this gun, this round."
pub static AK_47: CardDef = CardDef {
    name: "AK-47",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::AdditionalStrikeWithSource,
            ],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Weapon: gun. Strike: 4R damage, with 1 optional maneuver each combat."
pub static ASSAULT_RIFLE: CardDef = CardDef {
    name: "Assault Rifle",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 4,
                ranged: true,
                aggravated: false,
            })],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Weapon. Strike: 2R aggravated damage."
pub static FLAMETHROWER: CardDef = CardDef {
    name: "Flamethrower",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique weapon. Strike: 1R aggravated damage."
pub static IVORY_BOW: CardDef = CardDef {
    name: "Ivory Bow",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique melee weapon. Strength+1 aggravated damage each strike. Only
/// usable by a minion with True Faith or an imbued. Vampires opposing this
/// minion with True Faith or this imbued cannot use maneuvers to go to
/// close range." Equipped by any minion (LSJ 20030607); the strike and the
/// bar hold while an imbued or a True Faith bearer has it, read live.
pub static THE_CRUSADER_SWORD: CardDef = CardDef {
    name: "Crusader Sword, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::OpposingVampiresNoCloseManeuver {
                or_holding: Holding::Named("True Faith"),
            }),
        ],
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[Requirement::AnyOf(&[
            &[Requirement::ActorImbued],
            &[Requirement::ActorHolds(Holding::Named("True Faith"))],
        ])],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique melee weapon. Strength damage each strike. Imbued inflict +X
/// damage each strike with this weapon. Using Cleave with this weapon will
/// not burn this weapon." (Avenger; X conviction.) X chosen as announced,
/// 0 allowed (LSJ 20030502), paid as it resolves and kept on the card;
/// equipped from its bearer by anyone (ANK 20180719-3). Cleave reads its
/// name.
pub static LIVING_WOOD_STAFF: CardDef = CardDef {
    name: "Living Wood Staff",
    modes: &[ModeDef {
        terms: Some(Terms::XConvictions),
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 0,
                aggravated: false,
            }),
            Effect::ImbuedStrikesPlusX,
            Effect::SparedByCleave,
        ],
    )],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+1 aggravated damage." (Tzimisce.)
/// Equipping from hand needs a Tzimisce; taken from another minion it
/// needs none (ANK 20180719-3), and the strike names no clan.
pub static FEMUR_OF_TOOMLER: CardDef = CardDef {
    name: "Femur of Toomler",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+1 aggravated damage." (Banu
/// Haqim; as Femur of Toomler.)
pub static KALIS_FANG: CardDef = CardDef {
    name: "Kali's Fang",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Weapon: gun. Strike: 2R damage, only usable at long range. If the
/// bearer blocks, they can, before range is determined, set the range for
/// the first round of the resulting combat to long, and their initial
/// strike that round must be with this weapon." The range set skips the
/// determine range step and no other effect resets it (RTR 19970630, ANK
/// 20180720).
pub static SNIPER_RIFLE: CardDef = CardDef {
    name: "Sniper Rifle",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[
                Requirement::ActorHasBlocked,
                Requirement::FirstRound,
                Requirement::SourceHeldWhenBlocking,
            ],
            &[Effect::SetRange(Range::Long), Effect::CommitStrike],
        ),
    ],
    ..CARD
};

/// "Melee weapon. Strike: strength+1 damage, with 1 optional press, only
/// usable to continue combat, each combat." (Salubri.) The press is had as
/// the strike is chosen, kept though the strike is dodged or does not
/// resolve, once each combat per Blade (rules-qa 10.4).
pub static RIGHTEOUS_BLADE: CardDef = CardDef {
    name: "Righteous Blade",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            }),
            Effect::ContinuePressEachCombat,
        ],
    )],
    ..CARD
};

/// "Weapon. Strike: 3 unpreventable damage and put this card on the
/// opposing vampire; it becomes a card with \"Cards requiring a Discipline
/// cost this vampire +1 blood. After this vampire successfully hunts, burn
/// this card\"." (1 pool.) Not against an ally (ANK 20220818, ANK
/// 20221102); at close range (a strike not said ranged, rules-qa 21.1);
/// dodged, the card stays where it is (ANK 20220923); once used, a typeless
/// card, no weapon (ANK 20220818): its second mode, never played.
pub static ENHANCED_COAGULANT: CardDef = CardDef {
    name: "Enhanced Coagulant",
    lines: &[0, 0],
    modes: &[
        EQUIP,
        mode_of(
            &[],
            Actor::Host,
            &[],
            &[Effect::Layer(Modifier::HostDisciplineCardsCost(1))],
        ),
    ],
    abilities: &[weapon_strike(
        &[Requirement::OpponentVampire],
        &[
            Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: false,
                aggravated: false,
            }),
            Effect::UnpreventableStrike,
            Effect::BecomesOnOpponent,
        ],
    )],
    riders: &[Rider {
        hook: Hook::SuccessfulHunt,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Only one Flaming Candle can be played or equipped in a game. This
/// vampire can burn 1 blood and the Flaming Candle as they announce an
/// action to make that action unblockable by vampires." Equipped from hand
/// or from the library once a game; moved or equipped from another minion
/// afterwards (ANK 20221103).
pub static FLAMING_CANDLE: CardDef = CardDef {
    name: "Flaming Candle",
    modes: &[ModeDef {
        requires: &[Requirement::NotPlayedThisGame],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::BurnSelf,
            Effect::VampiresCannotBlock,
        ],
    )],
    ..CARD
};

/// "Unique. This vampire gets +1 level of Blood Sorcery [tha]. Rescuing a
/// vampire from torpor costs this vampire -1 blood. Once each turn, this
/// vampire can unlock after rescuing a vampire from torpor." (1 pool.) The
/// discount is the action's, whoever pays (PIB 20110918, LSJ
/// 20020304-2); the level adds no capacity.
pub static RITUAL_GOBLET: CardDef = CardDef {
    name: "Ritual Goblet",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerDisciplineLevel("tha")),
            Effect::Layer(Modifier::RescueDiscount {
                not_clan: None,
                n: 1,
                gain: 0,
            }),
        ],
        ..EQUIP
    }],
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::RescuedFromTorpor],
        Limit::PerTurn,
        &[Effect::UnlockActing],
    )],
    ..CARD
};

/// "Once each combat, the bearer can prevent 2 damage from gun strikes or 1
/// damage from any other source. A minion can have only one Kevlar Vest."
/// The branch is chosen once each combat; the gun points may be spent over
/// several strikes of the combat, only against gun-strike damage; a gun's
/// damage other than its strike is not "from gun strikes" (rules-qa 10.3;
/// LSJ 20081210).
pub static KEVLAR_VEST: CardDef = CardDef {
    name: "Kevlar Vest",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::ActorWithout(Holding::Named("Kevlar Vest"))],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::GunStrikeDamagePending],
                &[Effect::PreventGunStrikeAllowance(2)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::NonGunDamagePending],
                &[Effect::PreventNonGun(1)],
            )
        },
    ],
    ..CARD
};

/// "Unique. Move the top 2 cards of your library to this equipment, face
/// down and out of play (you can look at the cards at any time). While this
/// Ravnos is ready, if you would draw a card from your library, you can
/// draw one of these cards instead. During your unlock phase, you can move
/// the top card of your library to this equipment." (Ravnos.) The two cards
/// come as it is equipped — not when it is taken by another minion — and
/// before a second copy enters contest (ANK 20221028); it stores any number
/// (PIB 20110712-2). A minion that is not Ravnos may take it from another
/// minion (ANK 20180719-3) and draws nothing from it: "this Ravnos" is read
/// on the current bearer, as Treasured Samadji's (rules-qa 9.1). The unlock
/// move is once per unlock phase, the bearer ready or not (rules-qa 6.6,
/// 11.2).
pub static SHILMULO_TAROT: CardDef = CardDef {
    name: "Shilmulo Tarot",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::StoreTopCards(2),
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Controller,
        &[],
        &[Effect::StoreTopCards(1)],
    )],
    riders: &[Rider {
        hook: Hook::WouldDraw,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostClan("Ravnos"), Requirement::HostReady],
        effects: &[],
    }],
    ..CARD
};

/// "Unique. If the bearer is ready during your unlock phase, you can draw
/// up to 3 cards without discarding and then move the same number of cards
/// from your hand to the bottom of your library." The number is picked as
/// the ability is used and capped by the library as it resolves; the cards
/// moved back are chosen one at a time, the last one chosen the bottom
/// card (rules-qa 9.5, 11.1).
pub static HEART_OF_NIZCHETUS: CardDef = CardDef {
    name: "Heart of Nizchetus",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        terms: Some(Terms::Count { min: 1, max: 3 }),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[Requirement::HostReady],
            &[Effect::DrawThenBottom],
        )
    }],
    ..CARD
};

/// "Location. While in play, this card does not count as equipment. This
/// vampire gets +1 bleed. They can burn this card before range is determined
/// to end combat. A vampire can have only one Living Manse." (Tzimisce; 1
/// blood.) Equipped as equipment, then a location: no "cannot use equipment"
/// bars its burn (rules-qa 17.4), no equipment target reaches it, and an
/// action at it is directed at its controller (LSJ 20090324).
pub static LIVING_MANSE: CardDef = CardDef {
    name: "Living Manse",
    modes: &[ModeDef {
        requires: &[Requirement::ActorWithout(Holding::Named("Living Manse"))],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Vampire,
            }),
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[],
        &[Effect::BurnSelf, Effect::EndCombat],
    )],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+1 aggravated damage. Once each
/// combat, this Salubri can burn 1 blood to cancel a grapple or aim card as
/// it is played by the opposing minion, and its cost is not paid. Once each
/// turn, if the opposing vampire is burned during this weapon's strike
/// resolution and the bearer remains ready, the bearer can unlock at the
/// end of combat." (Salubri; 2 pool.) The cancel follows the cancel rules
/// (in the as-played window, nothing but wakes around it: LSJ 20061207).
pub static SWORD_OF_THE_ARCHANGEL: CardDef = CardDef {
    name: "Sword of the Archangel",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: true,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CardAsPlayed],
                Actor::Host,
                &[
                    Requirement::HostClan("Salubri"),
                    Requirement::HostBloodAtLeast(1),
                    Requirement::PlayedLabeledByOpponent(&[Label::Grapple, Label::Aim]),
                ],
                &[
                    Effect::HostBurnBlood(1),
                    Effect::CancelPlayed { refund: true },
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurn),
            ..mode_of(
                &[Window::CombatWouldEnd],
                Actor::Host,
                // Not while the bearer is unlocked (rules-qa 48.7).
                &[
                    Requirement::HostReady,
                    Requirement::WeaponBurnedOpponent,
                    Requirement::HostLocked,
                ],
                &[Effect::UnlockHost],
            )
        },
    ],
    ..CARD
};

/// "Unique. Vampires with capacity 8 or more cannot attempt to block the
/// bearer." (1 pool.) The capacity read live, as the attempt would be.
pub static SIGNET_OF_KING_SAUL: CardDef = CardDef {
    name: "Signet of King Saul, The",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BigVampiresCannotBlockBearer(8)),
        ],
    )],
    ..CARD
};

/// "Unique equipment. The Harbinger of Skulls with this equipment gets +1
/// stealth." (1 pool; Harbinger of Skulls.)
pub static EREBUS_MASK: CardDef = CardDef {
    name: "Erebus Mask",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[],
                who: Bearer::Clan("Harbinger of Skulls"),
            }),
        ],
    )],
    ..CARD
};

/// "Unique. This vampire gets superior Necromancy [NEC]. This vampire can
/// move a library card from your ash heap to your hand as an action that
/// costs 1 blood (discard down afterward)." (1 pool.) The card named as
/// the action is declared (LSJ 20010627), any copy fetched (LSJ 20050228);
/// the Fragment gone from the vampire, no effect (RTR 19960221).
pub static SARGON_FRAGMENT: CardDef = CardDef {
    name: "Sargon Fragment, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("nec")),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[
            Requirement::ActorIsHost,
            Requirement::ActorVampire,
            Requirement::OwnAshNotEmpty,
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(1),
                Effect::AshCardToHandNamed,
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. If this vampire is burned, draw the top card from
/// your crypt. If it is younger, put the Soul Gem on him or her and move
/// him or her to your ready region with blood from the blood bank equal to
/// his or her capacity; otherwise, move that card to your uncontrolled
/// region (and burn the Soul Gem). If bearer is diablerized, the
/// diablerizing vampire cannot take the Soul Gem." Not when removed from
/// the game (LSJ 20000113); the new vampire a new one (LSJ 20100213); one
/// unable to have equipment keeps it all the same (LSJ 20100527); an empty
/// crypt: the Gem burns.
pub static SOUL_GEM_OF_ETRIUS: CardDef = CardDef {
    name: "Soul Gem of Etrius",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::NotTakenByDiablerie,
        ],
        ..EQUIP
    }],
    riders: &[Rider {
        hook: Hook::BearerBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SoulGemDraw],
    }],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The Tremere antitribu with this
/// location gets an optional maneuver or press each combat." (Tremere
/// antitribu; 1 pool.) One use over the combat, a maneuver or a press
/// (rules-qa 14.2); a bearer of another clan gets nothing (rules-qa 9.1).
pub static RUINS_OF_CEORIS: CardDef = CardDef {
    name: "Ruins of Ceoris",
    modes: &[EQUIP],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatBeforeRange, Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::HostClan("Tremere antitribu")],
                &[Effect::OptionalManeuver],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatCard),
            ..mode_of(
                &[Window::CombatPress],
                Actor::Host,
                &[Requirement::HostClan("Tremere antitribu")],
                &[Effect::OptionalPress],
            )
        },
    ],
    ..CARD
};

/// "Weapon, gun. Strike: 2R damage." (1 pool.) No maneuver of its own.
pub static DESERT_EAGLE: CardDef = CardDef {
    name: "Desert Eagle",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Unique. The bearer gets +1 hunt." (1 pool.)
pub static AARONS_FEEDING_RAZOR: CardDef = CardDef {
    name: "Aaron's Feeding Razor",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerHunt(1)),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Vehicle. Each time you draw to replace a card this minion played as an
/// acting minion, you may draw an additional card (discard afterward). A
/// minion may have only one vehicle." (1 pool.) The action card (a canceled
/// one not: rules-qa 73.2) and every card the bearer plays while acting in
/// the action — its combats included, a canceled one too —; a delayed
/// replacement brings its extra card when it is drawn (PIB 20110718);
/// optional, after the normal replacement is seen (LSJ 20050224-4).
pub static LEARJET: CardDef = CardDef {
    name: "Learjet",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::ExtraDrawOnReplace),
        ],
    )],
    ..CARD
};

/// "Unique melee weapon. Strength+2 damage each strike. Damage inflicted on
/// a Kiasyd by this weapon is aggravated. Bearer gets -1 stealth on each
/// action. If bearer blocks an action, the acting minion burns 1 blood or
/// life (before combat begins, if any)." The burn comes before any other
/// effect (ANK 20210627) and needs no strike with the weapon (LSJ
/// 19971215); an acting ally burned by it ends the action, the blocker
/// unlocked (RBK resolve-the-action).
pub static BANSHEE_IRONWAIL: CardDef = CardDef {
    name: "Banshee Ironwail",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: -1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 2,
                aggravated: false,
            }),
            Effect::AggravatedAgainstClan("Kiasyd"),
        ],
    )],
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ActingBurnsBloodOrLife(1)],
    }],
    ..CARD
};

/// "Unique equipment. During your unlock phase, if bearer is ready, you can
/// ask any Methuselah a yes-or-no question pertaining to the game. He or
/// she must answer "yes" or "no" truthfully." The question changes nothing
/// the engine keeps: its equip action alone (rules-qa 68.11).
pub static MONOCLE_OF_CLARITY: CardDef = CardDef {
    name: "Monocle of Clarity",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    ..CARD
};

/// "Unique equipment. The vampire with this equipment may burn this card to
/// prevent 2 points of damage in combat or to gain 2 blood (ignore excess
/// blood)." The prevention not kept for later (ANK 20200318), all of fewer
/// points (RTR 20041202); the blood to its capacity.
pub static BLOOD_TEARS_OF_KEPHRAN: CardDef = CardDef {
    name: "Blood Tears of Kephran",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::ActorVampire, Requirement::DamagePending],
            &[Effect::BurnSelf, Effect::Prevent(2)],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::ActorVampire],
            &[Effect::BurnSelf, Effect::AddHostBlood(2)],
        ),
    ],
    ..CARD
};

/// "Unique equipment. When the vampire with this card announces an action,
/// he or she may burn this card to prevent vampires from blocking that
/// action. If he or she does so, this vampire cannot play cards requiring
/// Disciplines until the action is complete." (1 pool.) An action declared
/// with a Discipline too (LSJ 20100402).
pub static CONCOCTION_OF_VITALITY: CardDef = CardDef {
    name: "Concoction of Vitality",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::ActingIsHost, Requirement::HostVampire],
        &[
            Effect::BurnSelf,
            Effect::VampiresCannotBlock,
            Effect::NoDisciplineCardsThisAction,
        ],
    )],
    ..CARD
};

/// "While in play, this equipment card represents a location and does not
/// count as equipment. Haven. Unique. Lock as an action directed at this
/// Lasombra is announced to have that action fail. Lock to give this
/// Lasombra +1 stealth. A vampire can have only one haven." (2 blood.) The
/// failure after the acting Methuselah's own as-announced effects (LSJ
/// 20081105), before the other modifiers and reactions (ANK 20190425); the
/// failed action reached resolution (NRA; ANK 20211015, RTR 20180719), was
/// not blocked (LSJ 20070219), and takes its after-resolution cards (ANK
/// 20221205). A location once in play (LSJ 20080114); one haven a vampire,
/// Secure Haven included (rules-qa 89.10).
pub static ZAIRE_RIVER_FERRY: CardDef = CardDef {
    name: "Zaire River Ferry",
    modes: &[ModeDef {
        requires: &[Requirement::ActorWithout(ONE_HAVEN)],
        ..EQUIP
    }],
    abilities: &[
        mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::Controller,
            &[
                Requirement::CardUnlocked,
                Requirement::ActionTargetsHost,
                Requirement::HostClan("Lasombra"),
            ],
            &[Effect::LockSelf, Effect::ActionFails],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                Requirement::CardUnlocked,
                Requirement::ActorActing,
                Requirement::StealthNeeded,
                Requirement::HostClan("Lasombra"),
            ],
            &[Effect::LockSelf, Effect::AddStealth(1)],
        ),
    ],
    ..CARD
};

/// "While in play, this equipment card represents a location and does not
/// count as equipment. Unique. Non-action modifier cards costing blood cost
/// this vampire half as much blood to play, rounded down (multiplication
/// and division are handled first, followed by addition and subtraction)."
/// (2 blood.) Halved before any other change (RTR 20070707); a dual card
/// played as a reaction is halved, an X cost once X is chosen (rules-qa
/// 70.17).
pub static THE_ANKARA_CITADEL: CardDef = CardDef {
    name: "Ankara Citadel, Turkey, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HalvesBloodCosts),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Weapon: gun. 1R damage each strike, with two optional maneuvers each
/// combat." (2 pool.) Each maneuver chooses the gun's strike (LSJ
/// 20021028), as .44 Magnum's.
pub static DEER_RIFLE: CardDef = CardDef {
    name: "Deer Rifle",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::TwicePerCombat),
            ..GUN_MANEUVER
        },
    ],
    ..CARD
};

/// "Equipment. The anarch with this equipment gets +1 stealth on actions
/// that require an anarch. Titled non-Anarch vampires get +1 strength in
/// combat with this minion. A minion may have only one Anarch Manifesto."
/// Read live on the bearer: a minion that is not Anarch gets no stealth
/// (Grey Thorne, Vivienne Géroux: ANK 20230417).
pub static AN_ANARCH_MANIFESTO: CardDef = CardDef {
    name: "Anarch Manifesto, An",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::ActorWithout(Holding::Named(
            "Anarch Manifesto, An",
        ))],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::StealthOnAnarchActions(1)),
            Effect::Layer(Modifier::TitledNonAnarchStrengthVsBearer(1)),
        ],
    )],
    ..CARD
};

/// "Unique. This Sabbat vampire can draw 5 cards as an action (discard down
/// afterward). This infernal minion can add 3 blood to a vampire in your
/// uncontrolled region as a +1 stealth action. An opposing minion can
/// strike: steal this equipment." The bearer's sect and nature read as it
/// acts — the card makes it neither (PIB 20150809); each action once a
/// turn, apart (LSJ 20100909); the Fragment gone by resolution, no effect
/// (RTR 19960221). The steal at close range, unless dodged, if still on
/// the opposing minion, as Fast Hands'.
pub static KAYMAKLI_FRAGMENT: CardDef = CardDef {
    name: "Kaymakli Fragment",
    modes: &[EQUIP],
    abilities: &[
        ModeDef {
            requires: &[
                Requirement::ActorIsHost,
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            ..printed_action(
                None,
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::DrawThenDiscardDown(5),
                ],
            )
        },
        ModeDef {
            requires: &[Requirement::ActorIsHost, Requirement::ActorInfernal],
            ..printed_action(
                target(TargetKind::Uncontrolled, &[]),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::BloodToUncontrolledTarget(3),
                ],
            )
        },
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::OpposingCombatant,
            &[],
            &[Effect::Strike(StrikeKind::StealEquipment)],
        ),
    ],
    ..CARD
};

/// "Weapon, gun. 3R damage each strike, only usable once each combat." (2
/// pool.) A second copy allows a second use (ANK 20230316).
pub static SAWED_OFF_SHOTGUN: CardDef = CardDef {
    name: "Sawed-Off Shotgun",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Equipment. The minion with this equipment may prevent 1 damage each
/// combat." (1 pool.)
pub static FLAK_JACKET: CardDef = CardDef {
    name: "Flak Jacket",
    modes: &[EQUIP],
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

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. During your master phase, the vampire
/// with this location gains 1 blood." (2 blood.) Mandatory each of its
/// controller's master phases (rules-qa 33.1).
pub static PALATIAL_ESTATE: CardDef = CardDef {
    name: "Palatial Estate",
    modes: &[EQUIP],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostVampire],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "Unique. This vampire gets superior Serpentis [SER]. If an ally opposing
/// this vampire in combat would be burned, instead steal and lock the
/// ally; if the ally has lost their last life, they gain 1 life." (1
/// pool.) Requirements do not apply to an ally taken in play (TOM
/// 19960226-1).
pub static BOOK_OF_GOING_FORTH_BY_NIGHT: CardDef = CardDef {
    name: "Book of Going Forth by Night, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("ser")),
            Effect::Layer(Modifier::HostStealsOpposingAllyOnBurn(1)),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Unique. This vampire gets superior Potence [POT]. This vampire can move a
/// vampire from your ash heap to your uncontrolled region as an action." The
/// vampire named as the action is declared (default readings), moved if
/// still there; the equipment gone by resolution, the action fizzles (RTR
/// 19960221); its Potence not usable while equipment is barred (RTR
/// 20010711).
pub static HAND_OF_CONRAD: CardDef = CardDef {
    name: "Hand of Conrad",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("pot")),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[
            Requirement::ActorIsHost,
            Requirement::ActorVampire,
            Requirement::OwnAshVampire,
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AshVampireToUncontrolled,
            ],
        )
    }],
    ..CARD
};

/// "Unique weapon. Strike: 3 damage. If the bearer is ready during your
/// unlock phase, this weapon inflicts 3 unpreventable damage on a ready
/// minion you control. The bearer cannot hunt. The bearer can enter combat
/// with a minion as a +1 stealth Ⓓ action. The bearer gets 1 press
/// (mandatory), only usable to continue combat during the first round, and
/// can prevent 1 damage each combat." The unlock damage is the weapon's,
/// on a ready minion its controller picks, the bearer too (LSJ
/// 20090304-1); entering combat or preventing with it is no strike with it
/// (LSJ 19971215); the granted action fizzles once the Chainsaw left the
/// actor (RTR 19960221).
pub static TALBOTS_CHAINSAW: CardDef = CardDef {
    name: "Talbot's Chainsaw",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HostCannotHunt),
            Effect::Layer(Modifier::HostFirstRoundMandatoryPress(1)),
        ],
    )],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: false,
                aggravated: false,
            })],
        ),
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
                    Effect::AddStealth(1),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostReady],
        effects: &[Effect::ControllerChoosesMinionDamaged(3)],
    }],
    ..CARD
};

/// "Unique equipment. The vampire with this equipment has superior
/// Obfuscate [OBF]. The vampire with this equipment may burn it to get +2
/// intercept for the current action." (1 pool.) The superior Obfuscate is
/// not optional (RTR 19980707, LSJ 19980722); an ally bearer gets no
/// intercept from it.
pub static CHANGELING_SKIN_MASK: CardDef = CardDef {
    name: "Changeling Skin Mask",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("obf")),
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[Requirement::ActorVampire, Requirement::InterceptNeeded],
        &[Effect::BurnSelf, Effect::AddIntercept(2)],
    )],
    ..CARD
};

/// "Unique. The bearer gets +1 bleed and +1 strength. The bearer can enter
/// combat with a minion as a Ⓓ action. This vampire gets superior Potence
/// [POT] and superior Chimerstry [CHI], and combat cards cost this vampire 1
/// fewer blood. While the bearer is ready, this equipment cannot be moved or
/// stolen. If this equipment is burned, it inflicts 5 unpreventable
/// environmental damage on the bearer. During your unlock phase, burn 1
/// pool or burn this equipment." (3 pool.) The rush fizzles once the Eye
/// left the actor (RTR 19960221); the Disciplines and discount a vampire's
/// only; the unlock payment its controller's choice.
pub static EYE_OF_HAZIMEL: CardDef = CardDef {
    name: "Eye of Hazimel",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Strength,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("pot")),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("chi")),
            Effect::Layer(Modifier::BearerCombatCostOff(1)),
            Effect::PinnedWhileBearerReady,
            Effect::BurnedDamagesBearer {
                n: 5,
                who: Bearer::Any,
            },
        ],
        ..EQUIP
    }],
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
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelfUnlessPool(1)],
    }],
    ..CARD
};

/// "Electronic equipment. This minion gets an optional maneuver each
/// combat."
pub static IR_GOGGLES: CardDef = CardDef {
    name: "IR Goggles",
    modes: &[EQUIP],
    abilities: &[MANEUVER_EACH_COMBAT],
    ..CARD
};

/// "Unique equipment. Only usable by a vampire with capacity above 5. This
/// vampire can bleed at +1 bleed as a Ⓓ action. During each of your unlock
/// phases, put a counter on this card if it has 3 or fewer counters. The
/// first 2 counters each grant this vampire one level of Dominate [dom].
/// The next 2 each grant this vampire one level of Fortitude [for]. Remove
/// all counters from this card if another minion gains control of it."
/// Equipped by any vampire: "only usable by" bars the bleed only, the
/// levels go to any bearer (LSJ 20030607, ANK 20180801); the counters
/// whatever the bearer's Disciplines (LSJ 20070320-2); its action fizzles
/// off the acting minion (RTR 19960221).
pub static SEAL_OF_VEDDARTHA: CardDef = CardDef {
    name: "Seal of Veddartha",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerCounterLevels(&["dom", "dom", "for", "for"])),
            Effect::CountersClearOnNewBearer,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ActorCapacityAtLeast(6)],
        &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CountersAtMost(3)],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// "In play, this is a unique location and does not count as equipment.
/// When your predator or prey puts a minion in play in any phase except the
/// unlock phase, that minion is locked. If that minion is a younger
/// vampire, he or she burns 1 blood." Equipment while not in play, both as
/// played, a location in play (LSJ 20080114, RTR 20111202); an action at it
/// directed at its controller (LSJ 20090324); younger than its bearer.
pub static GRAN_MADRE_DI_DIO: CardDef = CardDef {
    name: "Gran Madre di Dio, Italy",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::LocksEnteringFromNeighbours),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Electronic. The bearer gets 1 optional maneuver during the first round
/// of combat. You can move any aim card the bearer uses to this card, face
/// up and out of play (even if it is canceled). The bearer can play an aim
/// card on this equipment as if from your hand; it is then removed from the
/// game." Its player asked each time (owner, 2026-10-18); burned
/// with the goggles (LSJ 20021128); played from it, no "do not replace"
/// (LSJ 20081126), cancelable as played (LSJ 20060106); not discarded or
/// burned for another effect (LSJ 20050118): not in hand.
pub static LIGHT_INTENSIFYING_GOGGLES: CardDef = CardDef {
    name: "Light Intensifying Goggles",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::BearerAimStore,
        ],
        ..EQUIP
    }],
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[Requirement::FirstRound],
        Limit::PerCombat,
        &[Effect::Maneuver],
    )],
    ..CARD
};

/// "Unique weapon. Strike: 2R aggravated damage. Not usable against a
/// vampire with Celerity [cel], an ally, or a retainer. Burn after use."
/// (1 pool.) Not burned if combat ends before it resolves (LSJ
/// 20001127-2); dodged, it was used and burns (rules-qa 84.2); Celerity
/// read live as it is chosen.
pub static WAXEN_POETICA: CardDef = CardDef {
    name: "Waxen Poetica",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[
            Requirement::OpponentVampire,
            Requirement::OpponentLacksDiscipline("cel"),
        ],
        &[
            Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            }),
            Effect::BurnAfterStrike,
        ],
    )],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+1 damage. If the opposing minion
/// is a werewolf, the bearer can make a ranged strike to burn 4 life from
/// that werewolf." Life burned, not damage (no prevention); a strike,
/// dodged as any.
pub static ARGENT_BATON: CardDef = CardDef {
    name: "Argent Baton",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        ),
        weapon_strike(
            &[Requirement::OpponentSubtype(Label::Werewolf)],
            &[Effect::Strike(StrikeKind::BurnLife { n: 4 })],
        ),
    ],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The vampire with this location may
/// burn X blood before range is determined on the first round of a combat
/// to get X optional maneuvers for that combat." X as 1 blood for 1
/// maneuver, as often as paid; a vampire's only; equipped as equipment,
/// a location in play (LSJ 20080114), moved to another minion of a new
/// controller (RTR 19960112).
pub static RUINS_OF_VILLERS_ABBEY: CardDef = CardDef {
    name: "Ruins of Villers Abbey, Belgium",
    modes: &[EQUIP],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[
            Requirement::FirstRound,
            Requirement::HostVampire,
            Requirement::HostBloodAtLeast(1),
        ],
        &[Effect::HostBurnBlood(1), Effect::CombatManeuver],
    )],
    ..CARD
};

/// "Vehicle. When a minion equips with the Helicopter, lock it. After
/// resolving a successful action, this minion may lock the Helicopter to
/// unlock. A minion may have only one vehicle." (3 pool.) The Helicopter
/// locked, equipped however (LSJ 20100119), not put on by another effect
/// (LSJ 20090415).
pub static HELICOPTER: CardDef = CardDef {
    name: "Helicopter",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EntersLocked,
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            Requirement::CardUnlocked,
            Requirement::ActingIsHost,
            Requirement::ActionSuccessful,
        ],
        &[Effect::LockSelf, Effect::UnlockHost],
    )],
    ..CARD
};

/// "Weapon. Strike: 2R aggravated damage, only usable once per combat. If
/// the opposing minion inflicts any damage on this minion at long range
/// (even if it is prevented), this weapon is burned and the bearer takes 2
/// aggravated (non-strike) damage." (2 pool.) Any strike damage at long
/// range, prevented or ignored (LSJ 20040802), the range set long by a
/// card included (LSJ 20100709); a second copy, a second use (ANK
/// 20230316).
pub static IMPROVISED_FLAMETHROWER: CardDef = CardDef {
    name: "Improvised Flamethrower",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BackfiresAtLong(2)),
        ],
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        )
    }],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. When attempting to rescue a vampire
/// from torpor, the vampire with this location gets +1 stealth and burns 1
/// less blood if successful." (1 blood.) A location once in play (LSJ
/// 20080114); the discount the action's, whoever pays (PIB 20110918, LSJ
/// 20020304-2).
pub static CATACOMBS: CardDef = CardDef {
    name: "Catacombs",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(RESCUE_STEALTH),
            Effect::Layer(RESCUE_DISCOUNT),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Unique equipment. Requires a ready Black Hand vampire. The vampire with
/// this equipment may bleed at +2 bleed as a Ⓓ action that costs 1 blood.
/// While bearer is ready, Gehenna cards cost an additional pool." (1 pool.)
/// The granted bleed fizzles if the Rubrics is no longer on the acting
/// vampire at resolution (RTR 19960221); every Methuselah's Gehenna cards,
/// its controller's too.
pub static GUARDED_RUBRICS: CardDef = CardDef {
    name: "Guarded Rubrics",
    modes: &[ModeDef {
        requires: &[Requirement::ActorBlackHand],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::LabelPoolSurcharge {
                label: Label::Gehenna,
                pool: 1,
                while_host_ready: true,
            }),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorBloodAtLeast(1)],
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                bleed(2, false),
            ],
        )
    }],
    ..CARD
};

/// "During any Methuselah's unlock phase, you can look at the top card of
/// that Methuselah's library; if it is a master card, this vampire can burn
/// 1 blood to burn it." Once per phase per copy (rules-qa 6.6): the look,
/// then, on a master, the burn offered (`Interrupt::MayBurnLookedMaster`) —
/// nothing about the card shown before the look. A locked or torpid bearer
/// still uses it; an ally has no blood to burn.
pub static WEIRDING_STONE: CardDef = CardDef {
    name: "Weirding Stone",
    modes: &[EQUIP],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Host,
        &[Requirement::LookedLibraryNotEmpty(LibraryOf::Active)],
        &[
            Effect::LookAtLibraryTop {
                of: LibraryOf::Active,
                n: 1,
            },
            Effect::MayBurnLookedMaster(1),
        ],
    )],
    ..CARD
};

/// "Melee weapon. Strike: strength+1 damage, with 1 optional maneuver each
/// combat, only usable to get to close range." (Salubri antitribu.) The
/// guns' maneuver (`GUN_MANEUVER`), to close range: it commits the weapon's
/// strike, so not while it cannot be used (LSJ 20021028).
pub static BLADE_OF_BELLONA: CardDef = CardDef {
    name: "Blade of Bellona",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::ManeuverToClose],
                &[Effect::Maneuver, Effect::CommitStrike],
            )
        },
    ],
    ..CARD
};

/// "Melee weapon. Do not replace until after this action. Strength+1 damage
/// each strike. If the action to equip with the Baseball Bat is successful,
/// unlock the acting minion at the end of the turn." (1 pool.) Replaced at
/// once when put on otherwise (LSJ 20080702-2).
pub static BASEBALL_BAT: CardDef = CardDef {
    name: "Baseball Bat",
    delayed_replacement: Some(Until::EndOfAction),
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EquipActionUnlocksEndOfTurn,
        ],
    )],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Weapon. Requires an anarch. Ranged strike: burn 1 blood from the opposing
/// vampire and reduce his or her capacity by 1 (capacity cannot be reduced
/// below 1). That reduction lasts until that vampire's controller uses a
/// master phase action to lock that vampire. Burn this weapon after use."
/// Not burned if the combat ends before it resolves (LSJ 20001127-2). Its
/// reduction is a stand-in on the vampire (mode 1, never played), the weapon
/// burned.
pub static ELIXIR_OF_DISTILLATION: CardDef = CardDef {
    name: "Elixir of Distillation",
    modes: &[
        ModeDef {
            requires: &[ANARCH],
            ..EQUIP
        },
        mode_of(
            &[Window::ActionDeclareEquip],
            Actor::ActingCandidate,
            &[Requirement::ActorSectIn(&[])],
            &[Effect::Layer(Modifier::HostCapacityDown(1))],
        ),
    ],
    abilities: &[
        weapon_strike(
            &[Requirement::CardMode(0)],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: true }),
                Effect::DistillOnHit(1),
            ],
        ),
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[
                Requirement::CardMode(1),
                Requirement::MasterPhaseActionLeft,
                Requirement::HostUnlocked,
            ],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::LockHost,
                Effect::BurnSelf,
            ],
        ),
    ],
    lines: &[0, 0],
    ..CARD
};

/// "Unique equipment. The minion with this equipment may prevent 1 damage
/// from an opposing minion's strike each round. If used to prevent damage
/// from a hand strike made by a vampire with capacity 6 or less, that
/// vampire burns 2 blood." (Osebo.) The blood burned at once, before the
/// striker heals (LSJ 20090528-1); equipped by any minion from another
/// (ANK 20180719-3).
pub static BLOOD_SHIELD: CardDef = CardDef {
    name: "Blood Shield",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::StrikeDamagePending],
            &[
                Effect::PreventStrike {
                    n: 1,
                    aggravated: true,
                },
                Effect::OpposingHandStrikerBurns { n: 2, cap: 6 },
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. Requires a Laibon. You may use a master phase action
/// to search your library or ash heap for an Aye or an Orun and put that
/// card on this Laibon." Put on by Nkishi, not in the normal fashion: no
/// trifle's extra action.
pub static NKISHI: CardDef = CardDef {
    name: "Nkishi",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::MasterPhaseActionLeft,
        ],
        &[
            Effect::SpendMasterPhaseAction,
            Effect::SearchOntoHost(ORUN_AND_AYE),
        ],
    )],
    ..CARD
};

/// "Equipment. If the bearer is a ready Laibon, you get +1 hand size. This
/// Laibon may discard up to 3 cards from your hand as a +1 stealth action.
/// A minion may have only one Reliquary: Trinket." The action requires a
/// Laibon (LSJ 20080604) and fizzles off the acting minion (RTR 19960221);
/// how many chosen as it is taken, which as it resolves.
pub static RELIQUARY_TRINKET: CardDef = CardDef {
    name: "Reliquary: Trinket",
    modes: &[ModeDef {
        requires: &[Requirement::ActorWithout(Holding::Named(
            "Reliquary: Trinket",
        ))],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HandSizeWhileBearer {
                n: 1,
                who: Bearer::Sect(Sect::Laibon),
            }),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::DiscardUpTo(3),
            ],
        )
    }],
    ..CARD
};

/// "Weapon. 1 aggravated damage each strike." (2 pool.) A weapon not a gun:
/// close range.
pub static BLOW_TORCH: CardDef = CardDef {
    name: "Blow Torch",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: false,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique equipment. The vampire with this equipment has superior Celerity
/// [CEL]. This vampire gets one optional maneuver each combat." (2 pool.)
/// Neither usable while the equipment is barred (RTR 20010711); neither for
/// an ally (D16).
pub static DRUM_OF_XIPE_TOTEC: CardDef = CardDef {
    name: "Drum of Xipe Totec",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("cel")),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::HostVampire],
        ..crate::cards::vampires::MANEUVER_EACH_COMBAT
    }],
    ..CARD
};

/// "Equipment. Haven. Only usable by an anarch. If the anarch with this
/// card is ready, he or she can burn 2 blood to cause an action directed at
/// him or her to fail. A minion may have only one haven." A non-Anarch may
/// equip it, a haven without the effect (LSJ 20030607); not while a block
/// is attempted or after one (ANK 20260316, LSJ 20041022); the failed
/// action reached resolution (ANK 20211015), was not blocked (LSJ 20070219).
pub static BODY_BAG: CardDef = CardDef {
    name: "Body Bag",
    modes: &[ModeDef {
        requires: &[Requirement::ActorWithout(ONE_HAVEN)],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::ReactionDuringAction],
        Actor::Host,
        &[
            Requirement::ActorSectIn(&[Sect::Anarch]),
            Requirement::HostReady,
            Requirement::HostBloodAtLeast(2),
            Requirement::ActionTargetsHost,
            Requirement::NoBlockAttempt,
        ],
        &[Effect::HostBurnBlood(2), Effect::ActionFails],
    )],
    ..CARD
};

/// "Equipment. Put 4 blood counters on this card. During your unlock phase,
/// if the vampire with this equipment is ready, you may move 1 blood from
/// this card to this vampire. Burn this card when it has no counters." (1
/// pool.) Once each unlock phase ("during", rules-qa 6.6); an ally bearer
/// gets nothing (D16).
pub static COOLER: CardDef = CardDef {
    name: "Cooler",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EnterWithCounters(4),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetIsHost,
                Requirement::TargetVampire,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Controller,
            &[Requirement::CountersAtLeast(1)],
            &[
                Effect::CounterToTargetBlood,
                Effect::BurnSelfWithoutCounters,
            ],
        )
    }],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+2 damage. The vampire with this
/// card has superior Potence [POT] and superior Presence [PRE]. Each strike
/// the bearer makes at close range must be with this weapon if possible.
/// Bearer cannot use maneuvers to go to long range." Read live; equipped
/// from its bearer by a minion lacking the requirements (ANK 20180719-3).
pub static SWORD_OF_TROILE: CardDef = CardDef {
    name: "Sword of Troile",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("pot")),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("pre")),
            Effect::Layer(Modifier::CloseStrikesWithThis),
            Effect::Layer(Modifier::BearerNoManeuverToLong),
        ],
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 2,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Unique melee weapon. Strike: strength damage. Vampires must spend twice
/// the normal amount of blood to heal the damage from this weapon's
/// strikes." Short of blood, the target pays what it can and goes to torpor
/// empty (LSJ 20090901, LSJ 20030522-2); aggravated damage, not mended
/// by default, doubled for one that heals it (Repair the Undead Flesh; LSJ
/// 20031219, LSJ 20100527).
pub static SWORD_OF_NULN: CardDef = CardDef {
    name: "Sword of Nuln",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::MendingCost(2)),
        ],
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 0,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Melee weapon. Strike: strength+1 damage, only usable once each round.
/// Once each combat, if this weapon is used to strike at close range and
/// the opponent doesn't dodge the strike, the bearer gets an optional press
/// this round, only usable to continue combat. At close range, a vampire
/// with Potence [pot] may destroy this weapon as a strike with first strike
/// that costs 1 blood." Each copy its own uses (ANK 20230316); the
/// destroying vampire the bearer's opponent.
pub static MEAT_HOOK: CardDef = CardDef {
    name: "Meat Hook",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::ContinuePressOnHitOnce),
        ],
        ..EQUIP
    }],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..weapon_strike(
                &[],
                &[Effect::Strike(StrikeKind::Melee {
                    bonus: 1,
                    aggravated: false,
                })],
            )
        },
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::OpposingCombatant,
            &[
                Requirement::ActorVampire,
                Requirement::ActorHasDiscipline("pot"),
                Requirement::RangeClose,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::ActorBurnsBlood(1),
                Effect::Strike(StrikeKind::BurnEquipment { damage: 0 }),
                Effect::FirstStrike,
            ],
        ),
    ],
    ..CARD
};

/// "Weapon. Strike: combat ends. Ranged: if the opposing minion is a
/// vampire, he or she is locked and does not unlock as normal on his or her
/// next unlock phase. If the bearer is a vampire and the grenade is used at
/// close range, the bearer is also locked and does not unlock as normal on
/// his or her next unlock phase. Burn this weapon after use." Dodged, no
/// lock, still burned (RTR 20041202, LSJ 20060808); burned against another
/// combat ends, not if the combat ended before it resolved (LSJ
/// 20001127-2); after combat, none if it goes on (RTR 20020501).
pub static FLASH_GRENADE: CardDef = CardDef {
    name: "Flash Grenade",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            Effect::StunsAfterCombat,
            Effect::BurnAfterStrike,
        ],
    )],
    ..CARD
};

/// "Vehicle. Haven. This minion gets an optional press to end combat on the
/// first round of combat. If the bearer is an anarch, any vampire
/// attempting an action directed at this anarch doesn't unlock as normal
/// on his or her next unlock phase (even if the action isn't successful).
/// Any werewolf may burn this equipment and enter combat with this minion
/// as a +1 stealth Ⓓ action. A minion may have only one haven and only one
/// vehicle." Read as the action is announced, the bearer's sect live
/// (rules-qa 111.34). The werewolf's action burns it as it succeeds, then
/// enters combat with its former bearer.
pub static HIGHWAY_HAVEN_RV: CardDef = CardDef {
    name: "Highway Haven: RV",
    modes: &[ModeDef {
        requires: &[
            Requirement::ActorWithout(ONE_HAVEN),
            Requirement::ActorWithout(Holding::Label(Label::Vehicle)),
        ],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerFirstRoundEndPress),
            Effect::Layer(Modifier::ActingAtAnarchBearerSkipsUnlock),
        ],
        ..EQUIP
    }],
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
            &[Requirement::ActorSubtype(Label::Werewolf)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BurnSource,
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. This vampire can look at the top three cards of any
/// Methuselah's library and burn up to one of those as a +1 stealth action
/// that costs 1 blood. If that action is successful, this vampire unlocks at
/// the end of the turn. This vampire gains 1 blood when a Gehenna event is
/// played." Another Methuselah's library chosen, the action is directed at
/// them (default readings: Ⓓ only indicative); the Tapestry gone by
/// resolution, the action fizzles (RTR 19960221).
pub static TAPESTRY_OF_BLOOD: CardDef = CardDef {
    name: "Tapestry of Blood",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorIsHost, Requirement::ActorVampire],
        ..printed_action(
            target(TargetKind::Seat, &[]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::LookAtTargetLibraryTopBurnOne(3),
                Effect::ActorLasting(Lasting::UnlockAtEndOfTurn, Expiry::EndOfTurn),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[Requirement::HostVampire],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The vampire with this location may
/// steal up to 2 blood from an uncontrolled minion in your predator's
/// uncontrolled region as a +1 stealth Ⓓ action." Directed at the
/// predator; the uncontrolled minion and the amount (0 to 2) named as the
/// action is announced, an empty one too, what it has taken (D1, D14).
pub static SAN_LORENZO: CardDef = CardDef {
    name: "San Lorenzo de El Escorial, Spain",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorIsHost, Requirement::ActorVampire],
        ..printed_action(
            target(
                TargetKind::Seat,
                &[
                    Requirement::TargetPredator,
                    Requirement::TargetHasUncontrolled,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealFromTargetSeatSlot(2),
            ],
        )
    }],
    ..CARD
};

/// "Vehicle. During your master phase, you may show a non-location
/// equipment card from your hand to the other players and place it face
/// down on the Delivery Truck if it doesn't already have one. You may look
/// at the card at any time. Any minion you control may equip that card
/// (face up) as a +1 stealth action (requirements and cost apply as
/// normal). A minion may have only one vehicle." Shown, the card is known
/// to all; an equip action (TOM 19960130), the Truck's, not the card's
/// (ANK 20180817), the card's requirements not the action's (ANK 20180817,
/// LSJ 20100303).
pub static DELIVERY_TRUCK: CardDef = CardDef {
    name: "Delivery Truck",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::EquipmentWithout(&[]),
            }),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Controller,
                &[Requirement::StoreEmpty],
                &[Effect::StorePickedFromHand],
            )
        },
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
    ],
    ..CARD
};

/// "Vehicle. If the bearer is acting, you can lock this vehicle to give a
/// blocking minion -1 intercept for the current action. A minion can have
/// only one vehicle." As a minion attempts to block (Form of the Bat's
/// window); once, by the lock.
pub static LAMBRETA: CardDef = CardDef {
    name: "Lambreta",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[mode_of(
        &[Window::ActionBlockAttempt],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::CardUnlocked],
        &[Effect::LockSelf, Effect::AttemptingIntercept(-1)],
    )],
    ..CARD
};

/// "Unique. Choose Animalism [ani], Obfuscate [obf] or Presence [pre]. This
/// Ravnos gets +1 strength and +1 level of the chosen Discipline. This
/// equipment cannot be moved or stolen. If this equipment is burned, send
/// this vampire to torpor." (1 pool; Ravnos.) The Discipline chosen as it
/// is played (rules-digest D1), one mode each (`lines`); a non-Ravnos
/// bearer gets neither bonus (D31).
pub static VIAL_OF_ZAPATHASURAS_VITAE: CardDef = CardDef {
    name: "Vial of Zapathasura's Vitae",
    lines: &[0, 0, 0],
    modes: &[
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Strength,
                    n: 1,
                    during: &[],
                    who: Bearer::Clan("Ravnos"),
                }),
                Effect::Layer(Modifier::BearerClanDisciplineLevel {
                    clan: "Ravnos",
                    discipline: "ani",
                }),
                Effect::PinnedAlways,
                Effect::BurnedSendsBearerToTorpor,
            ],
            ..EQUIP
        },
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Strength,
                    n: 1,
                    during: &[],
                    who: Bearer::Clan("Ravnos"),
                }),
                Effect::Layer(Modifier::BearerClanDisciplineLevel {
                    clan: "Ravnos",
                    discipline: "obf",
                }),
                Effect::PinnedAlways,
                Effect::BurnedSendsBearerToTorpor,
            ],
            ..EQUIP
        },
        ModeDef {
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Strength,
                    n: 1,
                    during: &[],
                    who: Bearer::Clan("Ravnos"),
                }),
                Effect::Layer(Modifier::BearerClanDisciplineLevel {
                    clan: "Ravnos",
                    discipline: "pre",
                }),
                Effect::PinnedAlways,
                Effect::BurnedSendsBearerToTorpor,
            ],
            ..EQUIP
        },
    ],
    ..CARD
};

/// "Unique. This vampire can burn 1 blood to play a card requiring Temporis
/// [tem] as if they had basic Temporis. This equipment can be used only once
/// each turn." A vampire only, basic only (ANK 20180111), not having
/// Temporis (LSJ 19980303); once in each Methuselah's turn (ANK
/// 20180719-4); the blood burned as the card is played, beyond its cost.
pub static AMULET_OF_TEMPORAL_PERCEPTION: CardDef = CardDef {
    name: "Amulet of Temporal Perception",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerPaysToPlayAsBasic {
                discipline: "tem",
                blood: 1,
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Melee weapon. You can put a second Dagger from your hand or ash heap on
/// this minion after they equip this Dagger from your hand. Damage inflicted
/// on a Kiasyd by this weapon is aggravated. Strike: strength+1 damage.
/// Alternatively, ranged strike: strength damage and, after strike
/// resolution, put this weapon out of play until the end of the action. Burn
/// this weapon if any damage from it is prevented." (1 pool.) Equipped from
/// hand by any route (LSJ 20100421); out of play, Cleave's end-of-action
/// burn misses it unless the active Methuselah returns it first (LSJ
/// 20100211-2).
pub static DAGGER: CardDef = CardDef {
    name: "Dagger",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::MaySecondCopyFromHandOrAsh,
        ],
        ..EQUIP
    }],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Melee {
                    bonus: 1,
                    aggravated: false,
                }),
                Effect::AggravatedAgainstClan("Kiasyd"),
                Effect::BurnIfDamagePrevented,
            ],
        ),
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 0 }),
                Effect::AggravatedAgainstClan("Kiasyd"),
                Effect::BurnIfDamagePrevented,
                Effect::OutOfPlayUntilActionEnd,
            ],
        ),
    ],
    ..CARD
};

/// "Weapon: gun. Strike: 1R damage, with 1 optional maneuver each combat.
/// This maneuver cannot be used during the first round. Once each round, if
/// the bearer strikes with this gun, they get 1 optional additional strike
/// (limited) this round, only usable to strike with this gun." (2 pool.)
/// AK-47's additional strike; no maneuver while its strike is barred (LSJ
/// 20021028).
pub static FOLDABLE_MACHINE_GUN: CardDef = CardDef {
    name: "Foldable Machine Gun",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::AdditionalStrikeWithSource,
            ],
        ),
        ModeDef {
            requires: &[Requirement::NotFirstRound],
            ..GUN_MANEUVER
        },
    ],
    ..CARD
};

/// "Weapon. The bearer may use this weapon only if it has a blood on it.
/// Strike: 3R aggravated damage. This minion may inflict 3 aggravated damage
/// on another minion as a Ⓓ action. Burn after either use. Any Gargoyle
/// enslaved to this vampire may move 1 blood to this card as a +1 stealth
/// action." (Tremere or Tremere antitribu, ANK 20190203.) Not burned by a
/// blocked action (LSJ 19971215) nor by a strike that never resolved (LSJ
/// 20001127-2); its action fizzles without it (RTR 19960221); the
/// Gargoyle its controller's, enslaved to its bearer's clan (rules-qa 84.9).
pub static JAR_OF_SKIN_EATERS: CardDef = CardDef {
    name: "Jar of Skin Eaters",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[Requirement::CountersAtLeast(1)],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::BurnAfterStrike,
            ],
        ),
        ModeDef {
            requires: &[Requirement::ActorIsHost, Requirement::CountersAtLeast(1)],
            ..printed_action(
                target(TargetKind::Minion, &[Requirement::OtherThanActor]),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AggravatedDamageTarget(3),
                    Effect::BurnSource,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorSlaveOfHostClan],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorBloodToSourceCard(1),
            ],
        ),
    ],
    ..CARD
};

/// "Unique melee weapon. Strike: strength+1 damage. Damage inflicted on a
/// Kiasyd by this weapon is aggravated. Once each combat, the bearer can
/// cancel a grapple card played by the opposing minion as it is played, its
/// cost is not paid, and the bearer's initial strike this round must be or
/// have been with this weapon (not usable otherwise)." The cancel rules
/// (LSJ 20061207, LSJ 20080630, ANK 20190104); usable only while that
/// strike can be the Axe's, and then committed to it (LSJ 20001126, LSJ
/// 20090528-2-2).
pub static JOUMLONS_AXE: CardDef = CardDef {
    name: "Joumlon's Axe",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Melee {
                    bonus: 1,
                    aggravated: false,
                }),
                Effect::AggravatedAgainstClan("Kiasyd"),
            ],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CardAsPlayed],
                Actor::Host,
                &[
                    Requirement::PlayedLabeledByOpponent(&[Label::Grapple]),
                    Requirement::InitialStrikeIsOrMayBeThis,
                ],
                &[Effect::CancelPlayed { refund: true }, Effect::CommitStrike],
            )
        },
    ],
    ..CARD
};

/// "Unique. Add 1 counter to this card after this Salubri performs a
/// successful action. Burn these counters if this card is moved. You can
/// remove this ready Salubri from the game to move these counters to your
/// pool, except during an action." None for the equip that brings it, a
/// take from another minion included (LSJ 20100207-2, ANK 20180719-3);
/// "this Salubri" its current bearer (rules-qa 9.1); locked too, in any
/// Methuselah's turn.
pub static JOURNAL_OF_HRORSH: CardDef = CardDef {
    name: "Journal of Hrorsh",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::CountersClearOnNewBearer,
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[
            Requirement::NoActionUnderway,
            Requirement::HostReady,
            Requirement::HostClan("Salubri"),
        ],
        &[Effect::CountersToPool, Effect::RemoveHostFromGame],
    )],
    riders: &[Rider {
        hook: Hook::HostActionSuccessful,
        scope: RiderScope::Every,
        requires: &[
            Requirement::HostClan("Salubri"),
            Requirement::EnteredBeforeThisAction,
        ],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

/// "This Nagaraja", the current bearer (rules-qa 9.1, ANK 20180719-3).
const SCALPEL_HOST: &[Requirement] =
    &[Requirement::ActorIsHost, Requirement::ActorClan("Nagaraja")];

/// "Unique. This Nagaraja gets +1 hunt. This Nagaraja can inflict 1
/// unpreventable damage on a mortal (ally or retainer) to gain 2 blood as a
/// Ⓓ action." Any hunt, a card's too (RTR 20030519); the action fizzles
/// without the Scalpel (RTR 19960221); the blood gained even if the mortal
/// burns.
pub static RITUAL_SCALPEL: CardDef = CardDef {
    name: "Ritual Scalpel",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Hunt,
                n: 1,
                during: &[],
                who: Bearer::Clan("Nagaraja"),
            }),
        ],
        ..EQUIP
    }],
    abilities: &[
        ModeDef {
            requires: SCALPEL_HOST,
            ..printed_action(
                target(
                    TargetKind::Minion,
                    &[Requirement::TargetAllyOf(&[Label::Mortal])],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::UnpreventableDamageTarget(1),
                    Effect::AddHostBlood(2),
                ],
            )
        },
        ModeDef {
            requires: SCALPEL_HOST,
            ..printed_action(
                target(
                    TargetKind::Card,
                    &[Requirement::TargetCard(CardFilter::Labeled(
                        CardType::Retainer,
                        Label::Mortal,
                    ))],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::TargetRetainerBurnsLife(1),
                    Effect::AddHostBlood(2),
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique Nod fragment. +2 hand size. Any vampire can steal this equipment
/// as a Ⓓ action." Its controller's hand size, any bearer (ANK
/// 20180719-3); stolen onto the acting vampire, never by its own Methuselah
/// (rules-qa 90.4).
pub static SHAAL_FRAGMENT: CardDef = CardDef {
    name: "Shaal Fragment",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HandSize(2)),
        ],
        ..EQUIP
    }],
    abilities: &[steal_this(&[
        Requirement::ActorVampire,
        Requirement::OthersControlThisCard,
    ])],
    ..CARD
};

/// Tinglestripe's strikes: one a round between them.
const TINGLESTRIPE_2R: ModeDef = ModeDef {
    limit: Some(Limit::PerRoundCard),
    ..weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: false,
        })],
    )
};

/// "Weapon. This weapon can be used to strike only once each round. [myt]
/// Strike: 2R damage. [MYT] As above, or strike: 1R damage, with 1 optional
/// maneuver each combat." The level it was equipped with (RTR 19941109);
/// the maneuver the 1R strike's, choosing it (LSJ 20090528-2-2), not while
/// it is barred (LSJ 20021028).
pub static TINGLESTRIPE: CardDef = CardDef {
    name: "Tinglestripe",
    modes: &[EQUIP, EQUIP],
    abilities: &[
        TINGLESTRIPE_2R,
        ModeDef {
            limit: Some(Limit::PerRoundCard),
            ..weapon_strike(
                &[Requirement::SuperiorVersion],
                &[Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                })],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::SuperiorVersion],
                &[Effect::Maneuver, Effect::CommitStrikeOf(1)],
            )
        },
    ],
    ..CARD
};

/// "Only usable by a vampire with capacity 4 or more. The bearer can lock
/// this card during the polling step of any referendum before votes and
/// ballots are cast to get +1 vote. A vampire can have only one Agate
/// Talisman." Equipped by any minion, locked only by a vampire of capacity
/// 4 or more (LSJ 20030607); "only one" a vampire's, an ally or an imbued
/// may have two (rules-digest D4).
pub static AGATE_TALISMAN: CardDef = CardDef {
    name: "Agate Talisman",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::AnyOf(&[
            &[Requirement::ActorAllyCard(CardFilter::Any)],
            &[Requirement::ActorImbued],
            &[Requirement::ActorWithout(Holding::Named("Agate Talisman"))],
        ])],
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[mode_of(
        &[Window::Referendum],
        Actor::Host,
        &[
            Requirement::AnyPollingStep,
            Requirement::NoVotesCast,
            Requirement::CardUnlocked,
            Requirement::ActorCapacityAtLeast(4),
        ],
        &[Effect::LockSelf, Effect::HostVotes(1)],
    )],
    ..CARD
};

/// "Melee weapon. Strike: strength+2 damage."
pub static BANG_NAKH_TIGERS_CLAWS: CardDef = CardDef {
    name: "Bang Nakh — Tiger's Claws",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 2,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Weapon, gun. Strike: 1R damage. Or, if bearer has another Beretta 9mm,
/// strike: 2R damage, with an optional maneuver each combat (a minion may
/// use only one Beretta 9mm to maneuver each round)." The maneuver the 2R
/// strike's, committing to it (LSJ 20090528-2-2), not while it is barred
/// (LSJ 20021028); one commitment a round keeps the other copy's maneuver
/// for another round.
pub static BERETTA_9MM: CardDef = CardDef {
    name: "Beretta 9mm",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        weapon_strike(
            &[Requirement::ActorHoldsAtLeast(
                Holding::Named("Beretta 9mm"),
                2,
            )],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..mode_of(
                &[Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::ActorHoldsAtLeast(
                    Holding::Named("Beretta 9mm"),
                    2,
                )],
                &[Effect::Maneuver, Effect::CommitStrikeOf(1)],
            )
        },
    ],
    ..CARD
};

/// "Weapon, gun. Strike: 4R damage, only usable once each round and only at
/// long range." Each copy its own use (ANK 20230316).
pub static MARK_V: CardDef = CardDef {
    name: "Mark V",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..weapon_strike(
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 4,
                ranged: true,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Unique melee weapon. Strike: strength aggravated damage."
pub static SENGIR_DAGGER: CardDef = CardDef {
    name: "Sengir Dagger",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 0,
            aggravated: true,
        })],
    )],
    ..CARD
};

/// "Unique equipment. The vampire with this equipment has superior Blood
/// Sorcery [THA]. Any Tremere or Tremere antitribu may enter combat with
/// the minion with this equipment as a Ⓓ action." The Discipline a
/// vampire's only (rules-digest D16); the action requires the clan (LSJ
/// 20080604), another Methuselah's bearer (rules-qa 17.3, 52.6).
pub static VENEFICORUM_ARTUM_SANGUIS: CardDef = CardDef {
    name: "Veneficorum Artum Sanguis",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("tha")),
        ],
        ..EQUIP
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
                Requirement::AnyOf(&[
                    &[Requirement::ActorClan("Tremere")],
                    &[Requirement::ActorClan("Tremere antitribu")],
                ]),
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Unique melee weapon. Only usable by a vampire with capacity 6 or more.
/// Damage this weapon inflicts on Brujah or Brujah antitribu is aggravated.
/// Frenzy cards cannot be used on this vampire with capacity 6 or more.
/// Strike: strength+1 damage." Equipped by any minion, its strike and
/// shield a capacity 6+ vampire's only, read live (LSJ 20030607); its
/// bearer's own Dam the Heart's River is played on the opponent (ANK
/// 20220409).
pub static BLADE_OF_ENOCH: CardDef = CardDef {
    name: "Blade of Enoch",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerFrenzyImmune {
                capacity_at_least: 6,
            }),
        ],
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[Requirement::ActorCapacityAtLeast(6)],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            }),
            Effect::AggravatedAgainstClan("Brujah"),
            Effect::AggravatedAgainstClan("Brujah antitribu"),
        ],
    )],
    ..CARD
};

/// "Weapon. Strike: 5R damage. If the bomb is used in combat, the bearer
/// takes 5 damage as well. The minion with this weapon may burn a location
/// as a Ⓓ action. Burn the Bomb after use." The bearer's damage
/// environmental (LSJ 19970801); burned with no damage if combat ends
/// before its strike (LSJ 19981006); its action blocked, no strike forced
/// and the Bomb kept (LSJ 19971215); it fizzles off the actor (RTR
/// 19960221); at another's location, directed at them (LSJ 20090324).
pub static BOMB: CardDef = CardDef {
    name: "Bomb",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 5,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::BearerDamageOncePerCombat(5),
                Effect::BurnAfterStrike,
            ],
        ),
        ModeDef {
            requires: &[Requirement::ActorIsHost],
            ..printed_action(
                target(
                    TargetKind::Card,
                    &[Requirement::TargetCard(CardFilter::Location)],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::BurnTargetCard,
                    Effect::BurnSource,
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique melee weapon. Strike: Send the opposing vampire to torpor. This
/// card is transferred to that vampire, and he or she doesn't unlock as
/// normal during the unlock phase as long as he or she remains in torpor."
/// Close range, no damage to add to nor prevent (RTR 19960221, LSJ
/// 19980219); dodged or ended, it stays (ANK 20220923); the victim wounded
/// (LSJ 20090622-2); burned on a victim unable to hold it, the hold
/// lasting anyway (LSJ 19980831); an infernal victim may still pay (LSJ
/// 20050114).
pub static ROWAN_RING: CardDef = CardDef {
    name: "Rowan Ring",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[Requirement::OpponentVampire],
        &[
            Effect::Strike(StrikeKind::Torpor { skip_unlock: false }),
            Effect::TransfersToTorporedOpponent,
        ],
    )],
    ..CARD
};

/// "Melee weapon. Strike: strength damage. If more than 1 damage is
/// inflicted on an opposing vampire by this weapon in a given combat, that
/// vampire is sent to torpor. In that case, this card is transferred to
/// that vampire, and he or she doesn't unlock as normal during the unlock
/// phase as long as he or she remains in torpor." Inflicted: not dodged,
/// prevented or immune to it counting, over the combat's rounds (owner,
/// 2026-11-12: plain "inflicted", no ruling reading it as "successfully";
/// rules-qa 116.74); the transfer and the hold as Rowan Ring's (LSJ
/// 19980831, LSJ 20050114).
pub static WOODEN_STAKE: CardDef = CardDef {
    name: "Wooden Stake",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 0,
                aggravated: false,
            }),
            Effect::TorporAtWeaponDamage(2),
            Effect::TransfersToTorporedOpponent,
        ],
    )],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The vampire with this location has
/// superior Dementation [DEM]. At the end of your master phase, if you did
/// not play a master card from your hand this phase, this vampire burns 1
/// blood." Equipment in hand, both as played, a location in play (LSJ
/// 20080114), out of an equipment bar's reach (advanced rules §1.3.1); the
/// Discipline and the burn a vampire's only.
pub static WINCHESTER_MANSION: CardDef = CardDef {
    name: "Winchester Mansion",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("dem")),
        ],
        ..EQUIP
    }],
    riders: &[Rider {
        hook: Hook::MasterPhaseEnd,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostVampire, Requirement::NoMasterCardPlayed],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "Electronic. During an action, if a vampire plays an action modifier
/// card requiring Chimerstry [chi], Obfuscate [obf] or Obtenebration [obt],
/// the bearer gets +1 intercept, even if intercept is not yet needed. A
/// minion can have only one Phased Motion Detector." Once each action (ANK
/// 20230116), the bearer blocking or not (LSJ 20100329).
pub static PHASED_MOTION_DETECTOR: CardDef = CardDef {
    name: "Phased Motion Detector",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::ActorWithout(Holding::Named(
            "Phased Motion Detector",
        ))],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerInterceptOnModifier(&["chi", "obf", "obt"])),
        ],
    )],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. During your influence phase, this
/// minion may equip with a non-location, non-unique equipment card from
/// your hand (requirements and cost apply as normal). This is not an action
/// and cannot be blocked." (2 blood.) Once each influence phase (rules-qa
/// 6.6); an equip, Synner-G's and Vulture's (PIB 20150105-2).
pub static PIER_13_PORT_OF_BALTIMORE: CardDef = CardDef {
    name: "Pier 13, Port of Baltimore",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        terms: Some(Terms::EquipFromHand {
            filter: CardFilter::EquipmentCardWithout(&[Label::Unique, Label::Location]),
            blood_share: false,
        }),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[],
            &[Effect::EquipNamed],
        )
    }],
    ..CARD
};

/// "Unique. The bearer cannot have or be the target of cards requiring
/// Malkavian, Malkavian antitribu, Dementation [dem] or Serpentis [ser]
/// (any of these are burned)." A card printing the requirement, whatever
/// mode is played (rules-qa 17.4); the bearer's own put on himself
/// (Mummify) not played, aimed elsewhere playable (LSJ 20080212).
pub static MARTINELLIS_RING: CardDef = CardDef {
    name: "Martinelli's Ring",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerShunsRequiring {
                disciplines: &["dem", "ser"],
                clans: &["Malkavian", "Malkavian antitribu"],
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Melee weapon. Strike: hand strike at +1 damage. (This strike is both a
/// hand strike and a melee weapon strike). Bearer may prevent 1 damage from
/// each melee weapon strike made against him or her." Its strike a hand
/// strike's in all (TOM 19960225, LSJ 20071020), a weapon strike's for
/// Brute Force, Immortal Grapple allowing it (LSJ 20080702-1, LSJ
/// 20090114); preventing forces no strike with it (LSJ 19971215).
pub static BUNDI: CardDef = CardDef {
    name: "Bundi",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(&[], &[Effect::Strike(StrikeKind::Hand { bonus: 1 })]),
        ModeDef {
            limit: Some(Limit::PerExchange),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Host,
                &[Requirement::MeleeWeaponStrikeDamagePending],
                &[Effect::PreventMeleeWeaponStrike(1)],
            )
        },
    ],
    ..CARD
};

/// "Weapon. Gun. 1R damage each strike, with an optional maneuver each
/// combat. When bearer strikes with this gun, he or she gets an optional
/// additional strike (limited) this round, only usable to strike with this
/// gun." (3 pool.) AK-47's shape; no maneuver while its strike is barred
/// (LSJ 20021028).
pub static KPIST_M45: CardDef = CardDef {
    name: "Kpist m/45",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::AdditionalStrikeWithSource,
            ],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Melee weapon. Strike: strength+1 damage. A Ravnos can use this weapon
/// to strike: burn weapon with first strike." (Ravnos.) "A Ravnos": the
/// current bearer (rules-qa 9.1; ANK 20180719-3); never with no weapon to
/// burn (RTR 19980928).
pub static TALITH: CardDef = CardDef {
    name: "Talith",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        ),
        ModeDef {
            target: FAST_HANDS_WEAPON,
            ..weapon_strike(
                &[Requirement::HostClan("Ravnos")],
                &[
                    Effect::Strike(StrikeKind::BurnEquipment { damage: 0 }),
                    Effect::FirstStrike,
                ],
            )
        },
    ],
    ..CARD
};

/// "Melee weapon. Strike: strength damage, only usable at close range. If
/// the opposing vampire would go to torpor during the strike resolution
/// step of this strike and the bearer remains ready, the bearer may burn
/// this card to burn the opposing vampire instead. This is not considered
/// diablerie." (1 pool.) The burn is no part of the strike: a dodged
/// Garrote still offers it (ANK 20210612, LSJ 20020416-2); a Ghoul Retainer
/// using it is no bearer striking with it (TOM 19951114, LSJ 20080210).
pub static GARROTE: CardDef = CardDef {
    name: "Garrote",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 0,
                aggravated: false,
            })],
        ),
        mode_of(
            &[Window::CombatGoingToTorpor],
            Actor::Host,
            &[
                Requirement::StrikingWithSource,
                Requirement::OpponentVampire,
                Requirement::OpponentGoingToTorpor,
                Requirement::ActorNotGoingDown,
            ],
            &[Effect::BurnSelf, Effect::BurnOpponentInsteadOfTorpor],
        ),
    ],
    ..CARD
};

/// "Unique. This Ravnos can add 2 blood to a younger Ravnos in your
/// uncontrolled region as a +1 stealth action that costs 1 blood. Cards
/// requiring Chimerstry [chi] cost this Ravnos 1 fewer blood." (Ravnos, 2
/// pool.) "This Ravnos": the current bearer, for both (rules-qa 9.1; ANK
/// 20180719-3); the action fizzles without the card on its actor (RTR
/// 19960221); younger by capacity (rules-digest D30).
pub static KARAVALANISHA_VRANA: CardDef = CardDef {
    name: "Karavalanisha Vrana",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HostDisciplineBloodOff {
                discipline: "chi",
                n: 1,
                who: Bearer::Clan("Ravnos"),
            }),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorIsHost, Requirement::ActorClan("Ravnos")],
        ..printed_action(
            target(
                TargetKind::Uncontrolled,
                &[Requirement::Younger, Requirement::TargetClan("Ravnos")],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BloodToUncontrolledTarget(2),
            ],
        )
    }],
    ..CARD
};

/// "Vehicle. After a combat between this acting minion and a blocking
/// minion, you may lock the Ambulance to continue the action as if
/// unblocked. If the action is blocked again, burn this card. This minion
/// may lock the Ambulance to attempt to burn an incapacitated imbued as a
/// +1 stealth Ⓓ action. A minion may have only one vehicle." (1 pool.) Its
/// minion ready and never in torpor this action (ANK 20220218, LSJ
/// 20090325-2), the combat its own (rules-qa 17.3; ANK 20200114), the
/// action as if unblocked, modifiers, reactions and declines standing
/// (RTR 19941109, ANK 20190116, LSJ 20070808-1); burned at the next block
/// before any other effect (ANK 20220116); the burn action its own, not the
/// rulebook's: no equipment taken, no conviction avenging it (rules-qa
/// 121.3), fizzling without the Ambulance (RTR 19960221).
pub static AMBULANCE: CardDef = CardDef {
    name: "Ambulance",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[Effect::DeclareAction(ActionKind::Equip)],
    )],
    abilities: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                Requirement::ActorActing,
                Requirement::CombatFromBlock,
                Requirement::NoSlaveTookCombat,
                Requirement::ActorReady,
                Requirement::ActorStayedReady,
                Requirement::CardUnlocked,
            ],
            &[
                Effect::LockSelf,
                Effect::ContinueAfterResolution,
                Effect::BurnSourceIfBlocked,
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetImbued, Requirement::TargetIncapacitated],
            ),
            requires: &[Requirement::CardUnlocked],
            ..printed_action(
                None,
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::LockSelf,
                    Effect::BurnTargetMinion,
                ],
            )
        },
    ],
    ..CARD
};

/// "Melee weapon. Strike: strength+1 damage. Or strike: prevent 3 damage to
/// this striking minion from the opposing minion's next hand or melee
/// weapon strike this round (including any currently-resolving hand or
/// melee weapon strike). Only usable once each round." (1 pool.) Once a
/// round per copy, either strike (ANK 20230316); the prevention at long
/// range too (ANK 20260522), all of fewer points (RTR 20041202), the
/// surplus lost (ANK 20200318).
pub static NIGHTSTICK: CardDef = CardDef {
    name: "Nightstick",
    modes: &[EQUIP],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerRoundCard),
            ..weapon_strike(
                &[],
                &[Effect::Strike(StrikeKind::Melee {
                    bonus: 1,
                    aggravated: false,
                })],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRoundCard),
            ..weapon_strike(
                &[],
                &[
                    Effect::Strike(StrikeKind::CardEffect { ranged: true }),
                    Effect::GuardNextHandOrMeleeStrike(3),
                ],
            )
        },
    ],
    ..CARD
};

/// "Unique. Search your library (shuffle afterward) and/or ash heap for up
/// to four cards requiring Serpentis [ser] and put them on this card, face
/// down and out of play (you can look at the cards at any time). This
/// Ministry can play cards from this equipment as if from your hand
/// (requirements and cost apply as normal). Burn this equipment if it has
/// no cards on it." (Ministry, 1 pool.) Searched as it is equipped, before
/// its contest (ANK 20221028, LSJ 20090428-1), not when merely put in play
/// (LSJ 20090506); its cards played not replaced (LSJ 20081126), cancelable
/// as played (LSJ 20060106), burned as it leaves play (LSJ 20021128).
pub static MOKOLE_BLOOD: CardDef = CardDef {
    name: "Mokolé Blood",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::SearchStore {
                n: 4,
                filter: CardFilter::Discipline("ser"),
                from: StoreFrom::LibraryAndAsh,
            },
            Effect::BearerStore(Bearer::Clan("Ministry")),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Unique melee weapon. Strength+1 aggravated damage each strike. Bearer
/// takes 1 damage during strike resolution when this weapon is used, but
/// only once each combat." The bearer's damage environmental (LSJ
/// 19970801).
pub static BLACK_GLOVES: CardDef = CardDef {
    name: "Black Gloves",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: true,
            }),
            Effect::BearerDamageOncePerCombat(1),
        ],
    )],
    ..CARD
};

/// "Melee weapon. Strength+1 damage each strike, only usable once each
/// combat." Per copy (ANK 20230316).
pub static BRASS_KNUCKLES: CardDef = CardDef {
    name: "Brass Knuckles",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Unique equipment. While the bearer has Blood Sorcery [tha], he or she
/// is considered to have superior Blood Sorcery [THA]. Each time the bearer
/// with Blood Sorcery commits diablerie, each other ready vampire you
/// control gains 1 blood, and each one younger than the victim may receive
/// a master: Discipline card from your ash heap, hand, or library (shuffle
/// afterward)."
pub static CODEX_OF_THE_DAMNED: CardDef = CardDef {
    name: "Codex of the Damned",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorIfHas("tha")),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::OwnReadyVampiresGainOnDiablerie,
                n: 1,
                during: &[],
                who: Bearer::Discipline("tha"),
            }),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::OwnYoungerVampiresMasterOnDiablerie,
                n: 1,
                during: &[],
                who: Bearer::Discipline("tha"),
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Weapon, Gun. 3R damage each strike, only usable once each round." Per
/// copy (ANK 20230316).
pub static COMBAT_SHOTGUN: CardDef = CardDef {
    name: "Combat Shotgun",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Unique. This Malkavian antitribu gets +1 bleed and +1 stealth during
/// bleed actions." Not optional (RTR 19980707, LSJ 19980722); a bearer of
/// another clan gets nothing (rules-qa 9.1).
pub static ENCHANTED_MARIONETTE: CardDef = CardDef {
    name: "Enchanted Marionette",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Clan("Malkavian antitribu"),
            }),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Stealth,
                n: 1,
                during: &[ActionKind::Bleed],
                who: Bearer::Clan("Malkavian antitribu"),
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Equipment. If the action to equip with the Leather Jacket is
/// successful, unlock the acting minion at the end of the turn. Bearer may
/// burn Leather Jacket to prevent all the damage from the opposing minion's
/// strike. A minion may have only one Leather Jacket." Not with no damage
/// to prevent (LSJ 20001114); never a second, stolen either (LSJ 19980206).
pub static LEATHER_JACKET: CardDef = CardDef {
    name: "Leather Jacket",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[Requirement::ActorWithout(Holding::Named("Leather Jacket"))],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EquipActionUnlocksEndOfTurn,
        ],
    )],
    abilities: &[mode_of(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[Requirement::StrikeDamagePending],
        &[Effect::BurnSelf, Effect::PreventStrikeDamage],
    )],
    ..CARD
};

/// "Requires a ready Sabbat vampire. This equipment card represents a
/// location and does not count as equipment while in play. Unique. The
/// Sabbat vampire with this location may move 2 blood from the blood bank
/// to any other ready Sabbat vampire as a +1 stealth action." Any
/// Methuselah's (D11); an action requiring a Sabbat vampire (LSJ
/// 20080604).
pub static LOCAL_1111: CardDef = CardDef {
    name: "Local 1111",
    modes: &[ModeDef {
        requires: &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[
            Requirement::ActorIsHost,
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                    Requirement::TargetSect(Sect::Sabbat),
                    Requirement::OtherThanActor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(2),
            ],
        )
    }],
    ..CARD
};

/// "While in play, this equipment card represents a location and does not
/// count as equipment. Unique. Actions directed at this Lasombra cost 1
/// additional pool. If this location is burned, this Lasombra takes 2
/// unpreventable environmental damage. This card cannot be contested. If a
/// card would contest this location, instead it is burned." The incoming
/// copy burns (advanced rules §1.13); the cost paid as the action resolves (LSJ
/// 20030214-2); a bearer of another clan neither pays nor takes (rules-qa
/// 9.1).
pub static SAN_NICOLAS_DE_LOS_SERVITAS: CardDef = CardDef {
    name: "San Nicolás de los Servitas",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::DirectedAtBearerCostsPool {
                n: 1,
                who: Bearer::Clan("Lasombra"),
            }),
            Effect::BurnedDamagesBearer {
                n: 2,
                who: Bearer::Clan("Lasombra"),
            },
            Effect::IncomingCopyBurns,
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Weapon, gun. 1R damage each strike, with an optional maneuver each
/// combat." No maneuver while its strike is barred (LSJ 20021028).
pub static SATURDAY_NIGHT_SPECIAL: CardDef = CardDef {
    name: "Saturday-Night Special",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Unique equipment. The vampire with this equipment is immune to frenzy
/// cards (including Brujah Frenzy, Drawing Out the Beast, Frenzy, Rötschreck
/// and Terror Frenzy)." A play mask: a frenzy card already played is not
/// read again (LSJ 20040210).
pub static SIRES_INDEX_FINGER: CardDef = CardDef {
    name: "Sire's Index Finger",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerFrenzyImmune {
                capacity_at_least: 0,
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Weapon. 1R aggravated damage each strike, only usable once per combat,
/// and only usable at long range. The minion with this equipment may lock
/// to give an acting minion -1 stealth for the current action." The lock
/// before resolution, no block attempt needed (LSJ 20020612), again once
/// unlocked (LSJ 20011023-2), committing no strike (LSJ 19971215).
pub static STARSHELL_GRENADE_LAUNCHER: CardDef = CardDef {
    name: "Starshell Grenade Launcher",
    modes: &[EQUIP],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..weapon_strike(
                &[Requirement::RangeLong],
                &[Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                })],
            )
        },
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[Requirement::HostUnlocked],
            &[Effect::LockHost, Effect::ReduceStealth(1)],
        ),
    ],
    ..CARD
};

/// "Unique melee weapon. Only usable by a Brujah antitribu. The bearer gets
/// 1 optional additional strike (limited) each round. Strike: strength+1
/// damage." The additional strike with or without the Sword's (LSJ
/// 20030213-2); neither for a bearer of another clan (rules-qa 9.1).
pub static SWORD_OF_JUDGMENT: CardDef = CardDef {
    name: "Sword of Judgment",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[Requirement::HostClan("Brujah antitribu")],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatAdditionalStrike],
                Actor::Host,
                &[Requirement::HostClan("Brujah antitribu")],
                &[Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                }],
            )
        },
    ],
    ..CARD
};

/// "Equipment. The vampire with this Vial may burn it before range is
/// chosen in a round of combat to get +1 strength and an additional strike
/// (limited) each round for the remainder of combat. If he or she does so,
/// he or she cannot use other equipment cards for the remainder of combat."
/// Barred as Form of the Bat's: its equipment's Disciplines go too
/// (rules-qa 76.16).
pub static VIAL_OF_GAROU_BLOOD: CardDef = CardDef {
    name: "Vial of Garou Blood",
    modes: &[EQUIP],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[Requirement::HostVampire],
        &[
            Effect::BurnSelf,
            Effect::StrengthThisCombat(1),
            Effect::AdditionalStrikesEachRound(1),
            Effect::NoEquipmentThisCombat,
        ],
    )],
    ..CARD
};

/// "Weapon. 2R aggravated damage each strike. If White Phosphorus Grenade
/// is used at close range, the minion with this equipment takes 1
/// aggravated damage. Burn after use." The bearer's damage environmental
/// (LSJ 19970801); kept, and no damage, if combat ends before it resolves
/// (LSJ 20001127-2).
pub static WHITE_PHOSPHORUS_GRENADE: CardDef = CardDef {
    name: "White Phosphorus Grenade",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            }),
            Effect::StrikeSelfDamage {
                n: 1,
                close_only: true,
                aggravated: true,
            },
            Effect::BurnAfterStrike,
        ],
    )],
    ..CARD
};

/// "Melee weapon. Requires a Laibon. Strength+1 damage each strike.
/// Alternatively, inflict strength ranged damage as a strike and, after
/// strike resolution, turn this weapon face down (out of play) until the
/// end of the action." (1 pool.) Its ranged strike a melee weapon's damage
/// (LSJ 20051220), a ranged weapon (LSJ 20060825); face down, Cleave's and
/// Baal's Bloody Talons' burns miss it (LSJ 20100211-2).
pub static KERRIE: CardDef = CardDef {
    name: "Kerrie",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        ..EQUIP
    }],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            })],
        ),
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 0 }),
                Effect::OutOfPlayUntilActionEnd,
            ],
        ),
    ],
    ..CARD
};

/// "Weapon. 1R damage each strike. Only usable at long range. Only usable
/// once each round. If any damage from this strike is successfully
/// inflicted on an opposing vampire, that vampire does not unlock as normal
/// on his or her next unlock phase." (1 pool.) Successfully inflicted:
/// neither dodged, prevented nor immune (rules-qa 116.138); an infernal may
/// still pay to unlock (LSJ 20050114); each copy once (ANK 20230316).
pub static SPIKE_THROWER: CardDef = CardDef {
    name: "Spike-Thrower",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..weapon_strike(
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::AimOnHit(crate::cards::AimHit::VampireSkipsNextUnlock),
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. Requires a ready Laibon. This Laibon gets +1 bleed and
/// 2 additional votes. Reaction cards that require Auspex [aus] cost an
/// additional blood while this Laibon is acting." (2 pool.) Read on the
/// current bearer (rules-qa 9.1); the reaction's played mode (rules-qa
/// 38.4), a card of two types only as a reaction (PIB 20150924-2).
pub static KDUVAS_MASK: CardDef = CardDef {
    name: "Kduva's Mask",
    modes: &[ModeDef {
        requires: &[Requirement::ActorSectIn(&[Sect::Laibon])],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Sect(Sect::Laibon),
            }),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Votes,
                n: 2,
                during: &[],
                who: Bearer::Sect(Sect::Laibon),
            }),
            Effect::Layer(Modifier::BearerActingReactionSurcharge {
                disciplines: &["aus"],
                n: 1,
                who: Bearer::Sect(Sect::Laibon),
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Melee weapon. Strength+1 damage each strike. Damage inflicted on a
/// Kiasyd by this weapon is aggravated. If all of the damage done by this
/// strike is prevented by a card or cards that require Fortitude [for],
/// burn this weapon after strike resolution." Every point prevented, by
/// [for] cards only, as played (rules-qa 38.4); immunity prevents nothing
/// (rules-qa 116.138); a dodge prevents nothing.
pub static POKER: CardDef = CardDef {
    name: "Poker",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            }),
            Effect::AggravatedAgainstClan("Kiasyd"),
            Effect::BurnIfAllPreventedByCardsRequiring("for"),
        ],
    )],
    ..CARD
};

/// "Unique equipment. During your unlock phase, choose Abombwe [abo],
/// Animalism [ani] or Fortitude [for]. Until your next unlock phase, the
/// Akunanse with this equipment has an additional level of the chosen
/// Discipline. The Akunanse with this equipment gets +1 bleed and gains 1
/// capacity: he or she is one generation older." (1 pool.) The choice its
/// controller's, mandatory, each unlock phase (rules-digest D10); none
/// before the first; a non-Akunanse bearer gets nothing (rules-qa 9.1, ANK
/// 20180719-3).
pub static RELIQUARY_AKUNANSE_REMAINS: CardDef = CardDef {
    name: "Reliquary: Akunanse Remains",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerClanChosenDisciplineLevel("Akunanse")),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Clan("Akunanse"),
            }),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::Clan("Akunanse"),
            }),
        ],
        ..EQUIP
    }],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ChooseCardDiscipline(&["abo", "ani", "for"])],
    }],
    ..CARD
};

/// "Equipment. During your unlock phase, if the bearer is a ready Laibon,
/// you may look at the top card of any Methuselah's library. If the card
/// does not require a Discipline, show it to all players, and this Laibon
/// may burn a blood to allow you to look at that Methuselah's hand." Once
/// in the phase (rules-digest D7); any Methuselah, oneself too; "require a
/// Discipline" read on the card printed (D29); the bearer read live (9.1).
pub static RELIQUARY_BIAGUE: CardDef = CardDef {
    name: "Reliquary: Biague",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerPhaseEach),
        target: target(TargetKind::Seat, &[]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::ActorSectIn(&[Sect::Laibon]),
            ],
            &[Effect::LookTopRevealIfNoDisciplineMayPeek],
        )
    }],
    ..CARD
};

/// "Equipment. Put this equipment on any minion (this is a +1 stealth Ⓓ
/// action if the minion is controlled by another Methuselah). This acting
/// vampire gets +2 intercept when attempting to block the bearer of this
/// equipment." Still an equip action (ANK 20230408); on the playing minion
/// when put or equipped by another card (LSJ 20090824).
pub static BLOODSTONE: CardDef = CardDef {
    name: "Bloodstone",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[]),
        ..mode_of(
            &[Window::ActionDeclareEquip],
            Actor::ActingCandidate,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::EquipOntoTarget,
                Effect::Layer(Modifier::ByInterceptVsBearer(2)),
            ],
        )
    }],
    ..CARD
};

/// "Weapon, gun. 3R damage each strike, with an optional maneuver each
/// combat."
pub static SUBMACHINE_GUN: CardDef = CardDef {
    name: "Submachine Gun",
    modes: &[EQUIP],
    abilities: &[
        weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "Unique. This vampire gets superior Daimoinon [DAI] and is infernal.
/// Cards requiring Daimoinon [dai] cost this vampire -2 blood. If this
/// vampire is locked during your master phase, burn this equipment." A
/// master-phase due read live through the phase, ordered by its Methuselah
/// among the phase's effects: no passing with him locked and the Textbook
/// kept; unlocked before it resolves, kept (LSJ 20100421, LSJ 20050412).
/// Nothing on an ally, Herald of Topheth's [dai] cards included (LSJ
/// 20101230; rules-digest D16).
pub static THE_TEXTBOOK_DAMNATION: CardDef = CardDef {
    name: "Textbook Damnation, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerSuperiorDiscipline("dai")),
            Effect::Layer(Modifier::BearerInfernal),
            Effect::Layer(Modifier::HostDisciplineBloodOff {
                discipline: "dai",
                n: 2,
                who: Bearer::Vampire,
            }),
        ],
        ..EQUIP
    }],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Controller,
        requires: &[Requirement::HostVampire, Requirement::HostLocked],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "Equipment. The vampire with this equipment is considered a Camarilla
/// vampire." Not optional (RTR 19980707); an override, the latest applying,
/// over a sect change too (LSJ 20100811, ANK 20190619; rules-qa 111.54).
pub static WRIT_OF_ACCEPTANCE: CardDef = CardDef {
    name: "Writ of Acceptance",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerConsideredSect(Sect::Camarilla)),
        ],
        ..EQUIP
    }],
    ..CARD
};

const ORB_OF_ULAIN_DISCIPLINES: &[&str] = &["aus", "chi", "dom", "pre", "ser"];

/// "Unique. This ally cannot be the target of directed actions requiring
/// Auspex [aus], Chimerstry [chi], Dominate [dom], Presence [pre] or
/// Serpentis [ser]. Reaction cards requiring any of those Disciplines cost 1
/// additional blood while this ally is acting." Nothing on a vampire
/// bearer (rules-digest D16, read live).
pub static ORB_OF_ULAIN: CardDef = CardDef {
    name: "Orb of Ulain",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::AllyImmuneToDirectedActions(
                ORB_OF_ULAIN_DISCIPLINES,
            )),
            Effect::Layer(Modifier::BearerActingReactionSurcharge {
                disciplines: ORB_OF_ULAIN_DISCIPLINES,
                n: 1,
                who: Bearer::Ally,
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Vehicle. Haven. During your unlock phase, move 1 blood from this
/// vampire to the Polaris Coach or burn the Polaris Coach. While this
/// vampire is acting, he or she may burn one counter from the Polaris Coach
/// to get +1 stealth for the current action. During undirected actions and
/// actions that are not directed at this vampire, he or she cannot block or
/// play reaction cards. A minion may have only one haven and only one
/// vehicle." (1 blood.) "Directed at this vampire": a directed action
/// targeting him (Body Bag's reading); an ally bearer gets none of it and
/// burns it (rules-digest D16).
pub static POLARIS_COACH: CardDef = CardDef {
    name: "Polaris Coach",
    modes: &[ModeDef {
        requires: &[
            Requirement::ActorWithout(ONE_HAVEN),
            Requirement::ActorWithout(Holding::Label(Label::Vehicle)),
        ],
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerBlocksAndReactsOnlyWhenTargeted),
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::ActorVampire,
            Requirement::CountersAtLeast(1),
            Requirement::StealthNeeded,
        ],
        &[Effect::RemoveCounter(1), Effect::AddStealth(1)],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnsBloodOrBurnSelf {
            n: 1,
            to_card: true,
        }],
    }],
    ..CARD
};

/// "If the action to equip with the Powder is successful, unlock the acting
/// minion during the next discard phase. The bearer can burn this equipment
/// before range is determined in a round of combat. If they do so, the
/// opposing minion cannot use cards requiring Protean [pro] or Vicissitude
/// [vic] until the end of combat and if the opposing minion is a werewolf,
/// they get -2 strength until the end of combat." An equip action by
/// another card too (rules-qa 78.28).
pub static POWDER_OF_RIGIDITY: CardDef = CardDef {
    name: "Powder of Rigidity",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EquipActionUnlocksAtDiscard,
        ],
        ..EQUIP
    }],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[],
        &[
            Effect::BurnSelf,
            Effect::OpposingBarredDisciplines(&["pro", "vic"]),
            Effect::OpposingWerewolfStrengthMinus(2),
        ],
    )],
    ..CARD
};

/// "Equipment. Choose a minion your prey controls. The chosen minion cannot
/// block the minion with this equipment." Chosen as played, kept; stolen,
/// it bars blocking the new bearer (TOM 19960114, LSJ 20020514); equipped
/// by another card one is chosen then, put in play none (LSJ 20090506).
/// The equip is directed at the prey, the chosen its target (owner,
/// 2026-11-19; rules-digest §3.4); a search's equip is its own action's.
pub static INCRIMINATING_VIDEOTAPE: CardDef = CardDef {
    name: "Incriminating Videotape",
    modes: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::ControlledByPrey]),
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::ChooseTarget,
            Effect::Layer(Modifier::ChosenCannotBlockBearer),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// Chalice of Kinship's titles: a priscus, cardinal or regent.
const PRISCUS_CARDINAL_REGENT: Requirement = Requirement::ActorTitleIn(&[
    TitleClass::Priscus,
    TitleClass::Cardinal,
    TitleClass::Regent,
]);

/// "Unique equipment. Requires a ready priscus, cardinal or regent. The
/// priscus, cardinal or regent with this equipment can give each other ready
/// Sabbat vampire you control 1 blood from the blood bank as a +1 stealth
/// action." An action requiring the title (LSJ 20080604); fizzles without
/// the Chalice on its actor (RTR 19960221).
pub static CHALICE_OF_KINSHIP: CardDef = CardDef {
    name: "Chalice of Kinship",
    modes: &[ModeDef {
        requires: &[PRISCUS_CARDINAL_REGENT],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[Requirement::ActorIsHost, PRISCUS_CARDINAL_REGENT],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToOwnVampires {
                    filter: &[
                        Requirement::ActorReady,
                        Requirement::TargetSect(Sect::Sabbat),
                        Requirement::OtherThanActor,
                    ],
                    n: 1,
                    every_methuselah: false,
                },
            ],
        )
    }],
    ..CARD
};

/// "Melee weapon. 3 damage each strike. This weapon is only usable once each
/// combat." Per copy (ANK 20230316); a melee weapon by its type line.
pub static GAS_POWERED_CHAINSAW: CardDef = CardDef {
    name: "Gas-Powered Chainsaw",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: false,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Weapon. 3R damage as a strike. If Grenade is used at close range, the
/// minion with this weapon takes 1 damage. Burn after use." The bearer's
/// damage environmental (LSJ 19970801); none, kept, if combat ends before it
/// resolves (LSJ 20001127-2, LSJ 20010806-1, LSJ 19981006).
pub static GRENADE: CardDef = CardDef {
    name: "Grenade",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            }),
            Effect::StrikeSelfDamage {
                n: 1,
                close_only: true,
                aggravated: false,
            },
            Effect::BurnAfterStrike,
        ],
    )],
    ..CARD
};

/// "Vehicle. The minion with this vehicle gets an optional press each combat.
/// A minion may have only 1 vehicle."
pub static HAWG: CardDef = CardDef {
    name: "Hawg",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        ONE_VEHICLE,
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HostCombatPress(1)),
        ],
    )],
    ..CARD
};

/// Inscription on a ready vampire, with a [tha] card of the hand besides
/// itself.
const fn inscription(superior: bool) -> ModeDef {
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclareEquip],
            Actor::ActingCandidate,
            &[Requirement::HandHas(CardFilter::Discipline("tha"), 2)],
            if superior {
                &[
                    Effect::DeclareAction(ActionKind::Equip),
                    Effect::EquipOntoTarget,
                    Effect::StoreOneFromHandPaid(CardFilter::Discipline("tha")),
                    Effect::BearerUsesStoredAsIf {
                        discipline: "tha",
                        superior: true,
                    },
                ]
            } else {
                &[
                    Effect::DeclareAction(ActionKind::Equip),
                    Effect::EquipOntoTarget,
                    Effect::StoreOneFromHandPaid(CardFilter::Discipline("tha")),
                    Effect::BearerUsesStoredAsIf {
                        discipline: "tha",
                        superior: false,
                    },
                ]
            },
        )
    }
}

/// "Equipment. [tha] Put this equipment on a ready vampire and put a card
/// that requires Blood Sorcery [tha] from your hand on it (face up, out of
/// play; this acting vampire pays the cost of that card). The vampire with
/// this equipment can burn this equipment to use the basic Blood Sorcery
/// ability of that card. [THA] As above, but the vampire can use the
/// superior Blood Sorcery [THA] ability of the card." Its equipper needs
/// only [tha], its bearer every other requirement of the card (LSJ 20031116,
/// ANK 20230822, ANK 20230816-2); still an equip (ANK 20230408, LSJ
/// 20050313); the card used only when it could be played (PIB 20121014), not
/// played normally, its "do not replace" ignored (ANK 20180627-1).
pub static INSCRIPTION: CardDef = CardDef {
    name: "Inscription",
    modes: &[inscription(false), inscription(true)],
    ..CARD
};

/// "Melee weapon. Strength+1 damage each strike."
pub static MEAT_CLEAVER: CardDef = CardDef {
    name: "Meat Cleaver",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Equipment. The vampire with this equipment may burn this card to gain 1
/// level of any one Discipline until your next unlock phase. The vampire
/// cannot choose a Discipline he or she already has at the superior level."
/// Any impulse (ANK 20200616), a vampire bearer only, no capacity with it.
pub static VIAL_OF_ELDER_VITAE: CardDef = CardDef {
    name: "Vial of Elder Vitae",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        terms: Some(Terms::AnyDiscipline),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::HostVampire],
            &[Effect::HostChosenLevelUntilUnlock, Effect::BurnSelf],
        )
    }],
    ..CARD
};

/// "Unique. The bearer gets +1 intercept during actions requiring Dominate
/// [dom] or Presence [pre]." (Banu Haqim.) Not optional (RTR 19980707, LSJ
/// 19980722); the action's played mode (rules-digest D29); any bearer.
pub static THE_ANCESTORS_TALISMAN: CardDef = CardDef {
    name: "Ancestor's Talisman, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::HostInterceptOnActionsRequiring {
                disciplines: &["dom", "pre"],
                n: 1,
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// Baleful Doll's burn: the bearer unlocked first (PIB 20151009); the
/// chosen vampire gone, for no effect (LSJ 20011105: "The target need only
/// exist when the card is played").
const DOLL_BURN: ModeDef = mode_of(
    &[Window::UnlockPhaseOwn],
    Actor::Host,
    &[Requirement::HostUnlocked],
    &[
        Effect::LockHost,
        Effect::BurnSelf,
        Effect::ChosenBurnsBlood(3),
    ],
);

/// "[nec] Choose a vampire controlled by your prey. The bearer can lock
/// themselves and burn this equipment during their unlock phase to burn 3
/// blood from the chosen vampire. [NEC] As above, but choose a vampire
/// controlled by any Methuselah." (1 blood.) Chosen as equipped, the equip
/// directed at its controller when another's (rules-qa 125.106, 125.107).
pub static BALEFUL_DOLL: CardDef = CardDef {
    name: "Baleful Doll",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ControlledByPrey],
            ),
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::ChooseTarget,
            ],
            ..EQUIP
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::ChooseTarget,
            ],
            ..EQUIP
        },
    ],
    abilities: &[DOLL_BURN],
    ..CARD
};

/// Canopic Jar's burn: blocking its chosen minion, before block resolution.
const JAR_BURN: ModeDef = mode_of(
    &[Window::ActionBlocked],
    Actor::Host,
    &[Requirement::ActorHasBlocked, Requirement::ActingIsChosen],
    &[
        Effect::BurnSelf,
        Effect::CancelBlockCombat,
        Effect::UnlockHost,
    ],
);

/// "[ser] Choose a ready minion. The bearer gets +1 intercept against the
/// chosen minion. If the bearer blocks the chosen minion, the bearer can
/// burn this equipment before block resolution to cancel combat and unlock.
/// [SER] As above, and the chosen minion burns 1 blood or life after this
/// equipment is burned." Any Methuselah's minion, chosen as equipped; the
/// action stays blocked (Hard Case's cancel); [SER]'s burn after any burn
/// of the Jar (rules-qa 125.142's shape).
pub static CANOPIC_JAR: CardDef = CardDef {
    name: "Canopic Jar",
    modes: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::ActorReady]),
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::ChooseTarget,
                Effect::Layer(Modifier::HostInterceptVsChosen(1)),
            ],
            ..EQUIP
        },
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::ActorReady]),
            effects: &[
                Effect::DeclareAction(ActionKind::Equip),
                Effect::ChooseTarget,
                Effect::Layer(Modifier::HostInterceptVsChosen(1)),
                Effect::BurnedChosenBurnsBlood(1),
            ],
            ..EQUIP
        },
    ],
    abilities: &[JAR_BURN],
    ..CARD
};

/// "Unique. This vampire can burn this card during your master phase to
/// lock any vampire. The locked vampire does not unlock as normal during
/// their next unlock phase." (Ministry, 1 pool.) A vampire bearer only (LSJ
/// 19990824); a locked vampire too (LSJ 19980316); any Methuselah's.
pub static MUMMYS_TONGUE: CardDef = CardDef {
    name: "Mummy's Tongue",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[Requirement::HostVampire],
            &[Effect::BurnSelf, Effect::Stun],
        )
    }],
    ..CARD
};

/// "Weapon. End combat as a strike, only usable at long range. Burn after
/// use." Burned against another combat ends, not once the combat ended
/// before it (LSJ 20001127-2, LSJ 20010806-1); burned if the combat goes on
/// (RTR 20020501, LSJ 20040602).
pub static SMOKE_GRENADE: CardDef = CardDef {
    name: "Smoke Grenade",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[Requirement::RangeLong],
        &[
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            Effect::BurnAfterStrike,
        ],
    )],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment when in play. Unique. Once during each political action, the
/// vampire with this location can burn X blood to gain X additional
/// votes." (3 blood.) A political action's referendum, never a blood hunt;
/// X chosen with the use (Bela Kardoza's); nothing on an ally.
pub static LYNDHURST_ESTATE: CardDef = CardDef {
    name: "Lyndhurst Estate, New York",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[Requirement::PollingStep, Requirement::HostVampire],
            &[Effect::ActorBurnsBloodX, Effect::AddVotesX],
        )
    }],
    ..CARD
};

/// "Weapon. 6R damage each strike; only usable after the first round of
/// combat; only usable at long range." (2 pool.) No gun, no melee weapon
/// (rules-qa 127.236).
pub static RPG_LAUNCHER: CardDef = CardDef {
    name: "RPG Launcher",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[Requirement::NotFirstRound, Requirement::RangeLong],
        &[Effect::Strike(StrikeKind::Damage {
            n: 6,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. Allies cannot block this vampire." (2
/// blood.) On an ally, nothing ("this vampire").
pub static SACRE_COEUR_CATHEDRAL: CardDef = CardDef {
    name: "Sacré-Cœur Cathedral, France",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::AlliesCannotBlockBearer),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "Choose an Banu Haqim in your ash heap or burn 1 pool to choose an Banu
/// Haqim in your uncontrolled region. Remove the chosen Banu Haqim from the
/// game or burn this equipment. Once each turn, except during combat, if
/// the Banu Haqim bearer is ready, they can burn 1 blood to give you +2
/// hand size until the end of the turn." (Banu Haqim.) Chosen as it enters
/// play, however (Shambling Hordes' "remove … or burn this", LSJ
/// 20030701-2); once each turn per copy (LSJ 20080205, LSJ 20080909); a
/// non-Banu Haqim bearer gets nothing (ANK 20180719-3).
pub static RELIQUARY_SHANGO_REMAINS: CardDef = CardDef {
    name: "Reliquary: Shango Remains",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::EntryRemoveClanVampireOrBurn {
                clan: "Banu Haqim",
                uncontrolled_pool: 1,
            },
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                Requirement::HostReady,
                Requirement::HostClan("Banu Haqim"),
                Requirement::NotInCombat,
                Requirement::HostBloodAtLeast(1),
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::HandSizeBonusUntilEndOfTurn(2),
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. Before range is chosen in a round of combat, you may
/// put the Shackles on any minion opposing the vampire with this card; you
/// still controls this card, however. Combat ends. The Shackled minion does
/// not unlock as normal during his or her unlock phases; he or she burns 2
/// blood during each of your unlock phases. Any minion may burn this card
/// as a Ⓓ action." (Gangrel; 2 pool.) Never on the Gangrel (TOM
/// 19951212-2); onto a minion with no equipment, burned (LSJ 19980831); an
/// equipment after (LSJ 20100527), burnable then only (LSJ 20080715), on
/// whoever takes it (LSJ 19990602, PIB 20130226); its user's controller's
/// (RTR 19960708), its last one's once the user is gone (RTR 19960112); an
/// ally burns nothing (RTR 19971201).
pub static SHACKLES_OF_ENKIDU: CardDef = CardDef {
    name: "Shackles of Enkidu",
    lines: &[0, 0],
    modes: &[
        EQUIP,
        mode_of(
            &[],
            Actor::Host,
            &[],
            &[
                Effect::KeepsCardType,
                Effect::ControllerFollowsUser,
                Effect::Layer(Modifier::HostDoesNotUnlock),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[Requirement::CardMode(0), Requirement::HostVampire],
            &[Effect::BecomeOnOpposing, Effect::EndCombat],
        ),
        mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::CardMode(1)],
            &[
                Effect::DeclareAction(ActionKind::BurnCard),
                Effect::BurnSource,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(1), Requirement::HostVampire],
        effects: &[Effect::HostBurnBlood(2)],
    }],
    ..CARD
};

/// "Melee weapon. Strength+1 damage each strike."
pub static BASTARD_SWORD: CardDef = CardDef {
    name: "Bastard Sword",
    modes: &[EQUIP],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 1,
            aggravated: false,
        })],
    )],
    ..CARD
};

/// "Weapon. 3 damage as a strike, only usable once each combat." Per copy
/// (ANK 20230316); no melee weapon, its type line printing none (rules-qa
/// 127.236).
pub static CHAINSAW: CardDef = CardDef {
    name: "Chainsaw",
    modes: &[EQUIP],
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..weapon_strike(
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: false,
                aggravated: false,
            })],
        )
    }],
    ..CARD
};

/// "Unique melee weapon. Strength+1 damage as a strike. If this weapon
/// successfully inflicts damage on an opponent in combat, add a soul counter
/// to it at the end of that round. This weapon does one additional point of
/// damage each strike for each soul counter on this card. Remove all soul
/// counters from this card if another minion gains control of it." The
/// counters its strikes' only (LSJ 19980112); a torpid opponent kept in
/// combat counted (LSJ 20020509); one counter a round.
pub static THE_CRIMSON_SENTINEL: CardDef = CardDef {
    name: "Crimson Sentinel, The",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::CountersClearOnNewBearer,
        ],
        ..EQUIP
    }],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            }),
            Effect::StrikePlusSourceCounters,
            Effect::CounterAtRoundEndIfHit,
        ],
    )],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The vampire with this location gets +1
/// stealth on any action requiring Animalism [ani] or Protean [pro]." +1
/// once, the played mode's Disciplines (rules-digest D29).
pub static DARTMOOR_ENGLAND: CardDef = CardDef {
    name: "Dartmoor, England",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerStealthOnActionsRequiring {
                disciplines: &["ani", "pro"],
                n: 1,
                who: Bearer::Vampire,
            }),
        ],
        ..EQUIP
    }],
    ..CARD
};

/// "This equipment card represents a location and does not count as
/// equipment while in play. Unique. The vampire with this location may move
/// 1 blood to this card as an action; no more than 3 blood may be put on
/// this card. This vampire gets +X bleed, where X is the amount of blood on
/// this card." Vampires only (LSJ 20000505, LSJ 20000506), read live while
/// held (LSJ 20000509); none past 3, Church of the Order of St. Blaise's
/// included (LSJ 20040518).
pub static INVERARAY_SCOTLAND: CardDef = CardDef {
    name: "Inveraray, Scotland",
    modes: &[ModeDef {
        effects: &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::BearerPerCounter {
                stat: Stat::Bleed,
                who: Bearer::Vampire,
            }),
            Effect::CountersCap(3),
        ],
        ..EQUIP
    }],
    abilities: &[ModeDef {
        requires: &[
            Requirement::ActorIsHost,
            Requirement::ActorVampire,
            Requirement::CountersAtMost(2),
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::ActorBloodToSourceCard(1),
            ],
        )
    }],
    ..CARD
};

/// "Unique equipment. Toreador and Toreador antitribu cannot block this
/// minion." Every Methuselah's, the clan read live.
pub static CLOAK_OF_THE_ABALONE: CardDef = CardDef {
    name: "Cloak of the Abalone",
    modes: &[mode_of(
        &[Window::ActionDeclareEquip],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Equip),
            Effect::Layer(Modifier::ClanCannotBlockBearer("Toreador")),
            Effect::Layer(Modifier::ClanCannotBlockBearer("Toreador antitribu")),
        ],
    )],
    ..CARD
};
