//! Card definitions: `combat_am` shard.

use super::*;

/// "[cel] Maneuver or press. [CEL] Maneuver with 1 optional press." The
/// effect matching the step applies (a maneuver in determine range, a
/// press in the press step).
pub static FLASH: CardDef = CardDef {
    name: "Flash",
    modes: &[
        mode_of(
            &[Window::CombatDetermineRange, Window::CombatPress],
            Actor::Combatant,
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        mode_of(
            &[Window::CombatDetermineRange],
            Actor::Combatant,
            &[],
            &[Effect::Maneuver, Effect::OptionalPress],
        ),
    ],
    ..CARD
};

/// "[pro] Strike: 2 aggravated damage. [PRO] Strike: 2R aggravated
/// damage." (2 blood.)
pub static BODY_FLARE: CardDef = CardDef {
    name: "Body Flare",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: false,
                aggravated: true,
            })],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "[pre] Strike: combat ends. [PRE] As above, and unlock this vampire
/// before combat ends." (1 blood.)
pub static MAJESTY: CardDef = CardDef {
    name: "Majesty",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: true })],
        ),
    ],
    ..CARD
};

/// "[cel] Additional strike (limited). [CEL] 2 additional strikes
/// (limited)." (1 blood.)
pub static BLUR: CardDef = CardDef {
    name: "Blur",
    modes: &[
        mode_of(
            &[Window::CombatAdditionalStrike],
            Actor::Combatant,
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        mode_of(
            &[Window::CombatAdditionalStrike],
            Actor::Combatant,
            &[],
            &[Effect::AdditionalStrikes {
                n: 2,
                limited: true,
            }],
        ),
    ],
    ..CARD
};

/// "Grapple. Only usable at close range before strikes are chosen. A
/// vampire can play only one Immortal Grapple each round. [pot] Strikes
/// that are not hand strikes cannot be used this round (by either
/// combatant). [POT] As above, with 1 optional press. If another round of
/// combat occurs, that round is at close range (skip the determine range
/// step for that round)."
pub static IMMORTAL_GRAPPLE: CardDef = CardDef {
    name: "Immortal Grapple",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeStrikes],
                Actor::Combatant,
                &[Requirement::RangeClose],
                &[Effect::OnlyHandStrikes],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeStrikes],
                Actor::Combatant,
                &[Requirement::RangeClose],
                &[
                    Effect::OnlyHandStrikes,
                    Effect::OptionalPress,
                    Effect::NextRoundClose,
                ],
            )
        },
    ],
    ..CARD
};

/// "[for] Prevent X+1 damage. [FOR] As above, with 1 optional press." X is
/// the blood cost, chosen as the card is played (rules-qa 3.5); it may
/// exceed what is needed, and the card needs damage to prevent (rulings).
pub static HIDDEN_STRENGTH: CardDef = CardDef {
    name: "Hidden Strength",
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Combatant,
                &[Requirement::DamagePending],
                &[Effect::PreventXPlus(1)],
            )
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Combatant,
                &[Requirement::DamagePending],
                &[Effect::PreventXPlus(1), Effect::OptionalPress],
            )
        },
    ],
    ..CARD
};

/// "[for] Prevent 1 damage. [FOR] Press, or prevent 1 damage with 1
/// optional press." In the press step only the press applies.
pub static INDOMITABILITY: CardDef = CardDef {
    name: "Indomitability",
    modes: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Combatant,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        mode_of(
            &[Window::CombatDamagePrevention, Window::CombatPress],
            Actor::Combatant,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1), Effect::OptionalPress, Effect::Press],
        ),
    ],
    ..CARD
};

/// "[pro] Damage from this vampire's hand strikes is aggravated this round.
/// [PRO] Maneuver." (1 blood.) The basic mode has no printed step: any
/// impulse before the strike resolution it affects (rules-qa 2.2).
pub static CLAWS_OF_THE_DEAD: CardDef = CardDef {
    name: "Claws of the Dead",
    modes: &[
        mode_of(
            &[Window::CombatUntimed],
            Actor::Combatant,
            &[],
            &[Effect::AggravatedHands],
        ),
        mode_of(
            &[Window::CombatDetermineRange],
            Actor::Combatant,
            &[],
            &[Effect::Maneuver],
        ),
    ],
    ..CARD
};

/// "[pro] Strike: dodge. [PRO] Strike: combat ends. After combat ends, if
/// this vampire was blocked, they can burn 1 blood to continue the action
/// with +1 stealth as if unblocked, even if stealth is not yet needed. A
/// vampire can play only one Form of Mist at superior each action."
pub static FORM_OF_MIST: CardDef = CardDef {
    name: "Form of Mist",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::CombatStrikeDeclaration],
                Actor::Combatant,
                &[],
                &[
                    Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                    Effect::ContinueAfterCombat {
                        blood: 1,
                        stealth: 1,
                    },
                ],
            )
        },
    ],
    ..CARD
};

const CLEAVE_WEAPON: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::MeleeWeapon),
        Requirement::TargetOnActor,
    ],
);

/// "[ven] Choose a melee weapon this imbued has or spend 1 conviction [1
/// CONVICTION] to put this card on this imbued to represent a melee weapon
/// that does strength damage each strike. This melee weapon inflicts +1
/// additional damage this action. If the opposing minion is (or becomes)
/// immune to non-aggravated damage, he or she loses that immunity for
/// handling damage from this weapon. Burn the melee weapon at the end of
/// the action." No printed timing: any time in combat (rules-qa 2.2). The
/// +1 is the strike's own damage (TOM 19960225), for the action (LSJ
/// 20060412); put on as a weapon it is an equipment (LSJ 20060608); a
/// weapon out of play as the action ends stays (LSJ 20100211-2).
pub static CLEAVE: CardDef = CardDef {
    name: "Cleave",
    modes: &[
        ModeDef {
            target: CLEAVE_WEAPON,
            ..combat(
                &[Window::CombatUntimed],
                &[Requirement::ActorImbued],
                &[Effect::CleaveWeapon],
            )
        },
        combat(
            &[Window::CombatUntimed],
            &[Requirement::ActorImbued],
            &[
                Effect::ConvictionCost(1),
                Effect::PutOnActor,
                Effect::BecomesWeapon,
                Effect::CleaveWeapon,
            ],
        ),
    ],
    abilities: &[weapon_strike(
        &[],
        &[Effect::Strike(StrikeKind::Melee {
            bonus: 0,
            aggravated: false,
        })],
    )],
    lines: &[0, 0],
    ..CARD
};

/// "[mar] Requires an imbued with 5 conviction [5 CONVICTION]. Only usable
/// before range is determined on the first round. If two consecutive
/// rounds of combat occur at close range and this imbued remains ready,
/// this imbued burns 5 conviction [5 CONVICTION] during the press step of
/// that second round to burn himself or herself and the opposing monster.
/// Otherwise, this imbued burns 1 conviction [1 CONVICTION] when combat
/// ends." Not if the combat ends before that press step (LSJ 20010312,
/// LSJ 20001027); the 5 a requirement, not a cost.
pub static EXPIATE: CardDef = CardDef {
    name: "Expiate",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[
            Requirement::ActorImbued,
            Requirement::FirstRound,
            Requirement::ActorConvictionAtLeast(5),
        ],
        &[Effect::Expiate],
    )],
    ..CARD
};

/// "[pro] Strike: combat ends. [PRO] As above, and unlock this vampire
/// before combat ends."
pub static EARTH_MELD: CardDef = CardDef {
    name: "Earth Meld",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: true })],
        ),
    ],
    ..CARD
};

/// "[tha] Press, only usable to continue combat. [THA] Maneuver."
pub static APPORTATION: CardDef = CardDef {
    name: "Apportation",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::NoContinuePress],
            &[Effect::Press],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "[obl] Additional strike (limited). [OBL] Strike: dodge, with 1
/// additional strike (limited)."
pub static ARMS_OF_AHRIMAN: CardDef = CardDef {
    name: "Arms of Ahriman",
    modes: &[
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable at close range. [tha] Strike: hand strike. Damage from this
/// strike cannot be prevented by cards requiring Fortitude [for]. The
/// opposing vampire's strikes with weapons inflict no damage this round.
/// [THA] As above, and this hand strike is at +1 damage." The +1 is the
/// hand strike's own damage (TOM 19960225); dodged, it does nothing to the
/// weapons (LSJ 20040928).
pub static BLOOD_RAGE: CardDef = CardDef {
    name: "Blood Rage",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Carrion Crows each combat. [ani] This combat, the opposing minion takes
/// 1R environmental damage each round during normal strike resolution.
/// [ANI] As above, but for 2R environmental damage." Dealt even against a
/// dodge; a strike: combat ends comes first (RTR 19941109, TOM 19951216).
pub static CARRION_CROWS: CardDef = CardDef {
    name: "Carrion Crows",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::EnvironmentalDamage { n: 1, close: false }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::EnvironmentalDamage { n: 2, close: false }],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. [tha] This round, this vampire
/// can strike, ranged: steal 1 blood or life (becoming blood). [THA] As
/// above, but for 2 blood or life (becoming blood)." Usable more than once
/// in the round (ANK 20220207).
pub static HUNGER_OF_MARDUK: CardDef = CardDef {
    name: "Hunger of Marduk",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::RoundStrike(StrikeKind::StealBlood {
                n: 1,
                ranged: true,
            })],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::RoundStrike(StrikeKind::StealBlood {
                n: 2,
                ranged: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Bear's Skin each combat. [ani][pro] This round, this vampire gets +1
/// strength and can prevent 1 damage. [ANI][PRO] This combat, this vampire
/// gets +1 strength and can prevent 1 damage each round."
pub static BEARS_SKIN: CardDef = CardDef {
    name: "Bear's Skin",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisRound(1), Effect::PreventThisRound(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisCombat(1), Effect::PreventEachRound(1)],
            )
        },
    ],
    ..CARD
};

/// "Requires an Anarch. [ani] Strike: hand strike at +1 damage. This strike
/// cannot be dodged. [cel] Strike: dodge, with 1 additional strike
/// (limited). [pot] Strike: hand strike at +2 damage." A dodge against the
/// [ani] strike may be played, with no effect (LSJ 20030902-2); the [cel]
/// additional strike is not optional: not playable once the round's limited
/// one is used (ANK 20220204).
pub static DUST_UP: CardDef = CardDef {
    name: "Dust Up",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::UndodgeableStrike,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorSectIn(&[Sect::Anarch])],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Form of the Wolf each combat. [pro] This vampire gets +1 strength this
/// combat. [PRO] As above, and this vampire gains 1 optional press this
/// combat." The press is usable this round only (TOM 19960521).
pub static FORM_OF_THE_WOLF: CardDef = CardDef {
    name: "Form of the Wolf",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisCombat(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisCombat(1), Effect::PressThisRound],
            )
        },
    ],
    ..CARD
};

/// "[ani] Strike: 1R damage, with 1 optional maneuver. [ANI] As above, with
/// 1 optional press." Played at the maneuver, it commits the round's
/// initial strike.
pub static AID_FROM_BATS: CardDef = CardDef {
    name: "Aid from Bats",
    modes: &[
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[
                Effect::CommittedStrike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable at close range. [tha] Strike: hand strike at +1 damage.
/// Damage from this strike cannot be prevented by cards requiring Fortitude
/// [for]. The opposing vampire's strikes with weapons inflict no damage this
/// round. [THA] As above, but at +2 damage." (1 blood.) The +1 is the hand
/// strike's own damage (TOM 19960225); dodged, it does nothing to the
/// weapons (LSJ 20040928); a weapon's damage to its own bearer is not the
/// opponent's strike (LSJ 19980216).
pub static BLOOD_FURY: CardDef = CardDef {
    name: "Blood Fury",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 2 }),
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [cel] Additional strike (limited). [for] Prevent 2
/// damage. [tha] Strike, ranged: steal 1 blood or life (becoming blood),
/// with 1 optional maneuver." Played, it requires the Discipline used (LSJ
/// 20011204-3); the steal takes what is there, none from a vampire with no
/// blood (RTR 20010711); the prevention needs damage to prevent (LSJ
/// 20001114). Played at the maneuver, [tha] commits the round's strike.
pub static DIVERSION: CardDef = CardDef {
    name: "Diversion",
    modes: &[
        combat(
            &[Window::CombatAdditionalStrike],
            &[ANARCH],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[ANARCH, Requirement::DamagePending],
            &[Effect::Prevent(2)],
        ),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[ANARCH],
            &[Effect::CommittedStrike(StrikeKind::StealBlood {
                n: 1,
                ranged: true,
            })],
        ),
    ],
    ..CARD
};

/// "[cel] Additional strike (limited). [CEL] Burn X blood to get X
/// additional strikes (limited)." (1 blood.) X is chosen as the card is
/// played, up to the blood left after the card's cost; the burn is an
/// effect no cost reduction reaches (ANK 20210226).
pub static LIGHTNING_REFLEXES: CardDef = CardDef {
    name: "Lightning Reflexes",
    modes: &[
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[],
                &[
                    Effect::ActorBurnsBloodX,
                    Effect::AdditionalStrikesX { limited: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "[aus] Strike: hand strike or use a melee weapon strike. This strike is
/// at +2 damage. [AUS] Burn 1 blood to cancel the opposing minion's strike
/// card as it is played, and its cost is not paid (the minion chooses a
/// strike again)." (Salubri.) [aus] splits in two: the hand strike, or a
/// melee weapon of this vampire's (its own strike and riders). The blood of
/// [AUS] is an effect (ANK 20210226).
pub static ANTICIPATION: CardDef = CardDef {
    name: "Anticipation",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedStrikeByOpponent,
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

/// "Only usable before range is determined. [pro] This combat, if a damage
/// is successfully inflicted on this vampire in a given round, any
/// additional damage inflicted on this vampire in the same round is
/// automatically prevented. Aggravated damage cannot be prevented this way.
/// [PRO] As above, but aggravated damage is prevented this way as well."
/// [pro] leaves aggravated damage alone, even treated as normal (LSJ
/// 20040812-2); [PRO]'s point let through is its controller's pick (LSJ
/// 20021001).
pub static FLESH_OF_MARBLE: CardDef = CardDef {
    name: "Flesh of Marble",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::FleshOfMarble { aggravated: false }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::FleshOfMarble { aggravated: true }],
        ),
    ],
    ..CARD
};

/// "Only usable at close range at the end of a round during which this
/// vampire successfully inflicted more damage than the opposing vampire.
/// Not usable by a vampire being burned or going to torpor. [pot] Put this
/// card on the opposing vampire and send them to torpor. The attached
/// vampire gets -1 strength. They can burn 3 blood to burn this card. A
/// vampire can have only one Disarm. [POT] As above, but the attached
/// vampire gets -2 strength." Played after the presses, even when the round
/// ended early (RTR 20030519), before or after the other end-of-round
/// cards (LSJ 20021113, ANK 20180910-1); environmental damage does not
/// count (LSJ 20010812). The card itself goes on the vampire (rules-qa
/// 47.1).
pub static DISARM: CardDef = CardDef {
    name: "Disarm",
    modes: &[
        combat(
            &[Window::CombatEndOfRound],
            &DISARM_REQUIRES,
            &[
                Effect::PutOnOpponent,
                strength_on_bearer(-1),
                Effect::OpponentToTorporOrBurned,
            ],
        ),
        combat(
            &[Window::CombatEndOfRound],
            &DISARM_REQUIRES,
            &[
                Effect::PutOnOpponent,
                strength_on_bearer(-2),
                Effect::OpponentToTorporOrBurned,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[Requirement::HostBloodAtLeast(3)],
        &[Effect::HostBurnBlood(3), Effect::BurnSelf],
    )],
    ..CARD
};

const DISARM_REQUIRES: [Requirement; 6] = [
    Requirement::RangeClose,
    Requirement::ActorReady,
    Requirement::OpponentVampire,
    Requirement::OpponentPresent,
    Requirement::InflictedMoreThisRound,
    Requirement::OpponentWithout(Holding::Named("Disarm")),
];

/// "Only usable before range is determined. A vampire can play only one
/// Angel's Gift each round. [COMBAT] Equip this vampire with a melee weapon
/// from your hand (requirements and cost apply as normal). [COMBAT] This
/// round, this vampire gets 1 optional maneuver, only usable to get to
/// close range." (Salubri.) Two ways to play it. The weapon is named as the
/// card is played (LSJ 20100130); not an action, its requirements are the
/// weapon's own (LSJ 20100725).
pub static ANGELS_GIFT: CardDef = CardDef {
    name: "Angel's Gift",
    modes: &[
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::MeleeWeapon,
                blood_share: false,
            }),
            limit: Some(Limit::PerRound),
            ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EquipNamed])
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OptionalCloseManeuver],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Contraband each combat. [obf] Equip this vampire with a non-unique
/// equipment from your hand (requirements and cost apply as normal). [OBF]
/// As above, and this vampire can pay up to half the cost rounded down of
/// that equipment with their blood." (Ravnos.) Named as it is played (LSJ
/// 20100130); not an action — no action's cost reduction applies (LSJ
/// 20090115-1, ANK 20170309), others do (ANK 20230824); the equipment is
/// not played by the vampire (ANK 20201229).
pub static CONTRABAND: CardDef = CardDef {
    name: "Contraband",
    modes: &[
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::NonUniqueEquipment,
                blood_share: false,
            }),
            limit: Some(Limit::PerCombat),
            ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EquipNamed])
        },
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::NonUniqueEquipment,
                blood_share: true,
            }),
            limit: Some(Limit::PerCombat),
            ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EquipNamed])
        },
    ],
    ..CARD
};

/// "Only usable by an unlocked vampire not involved in the combat.
/// [aus][for] Prevent 1 damage to a minion or retainer in combat.
/// [AUS][FOR] Burn X blood to prevent X+1 damage to a minion or retainer in
/// combat." Any Methuselah's vampire (ANK 20181101), in torpor too (LSJ
/// 20020416); the X blood is an effect, not a cost (ANK 20210226); no
/// damage to prevent, not playable (LSJ 20001114). Each version splits by
/// the kind of target: a minion, or a retainer.
pub static MARTYRS_RESILIENCE: CardDef = CardDef {
    name: "Martyr's Resilience",
    lines: &[0, 0, 1, 1],
    modes: &[
        martyr(TargetKind::Minion, None, &[Effect::PreventOnTarget(1)]),
        martyr(TargetKind::Card, None, &[Effect::PreventOnTarget(1)]),
        martyr(
            TargetKind::Minion,
            Some(Terms::XBlood),
            &[Effect::ActorBurnsBloodX, Effect::PreventOnTargetXPlus(1)],
        ),
        martyr(
            TargetKind::Card,
            Some(Terms::XBlood),
            &[Effect::ActorBurnsBloodX, Effect::PreventOnTargetXPlus(1)],
        ),
    ],
    ..CARD
};

const fn martyr(kind: TargetKind, terms: Option<Terms>, effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        windows: &[Window::CombatDamagePrevention],
        actor: Actor::UnlockedOutOfCombat,
        requires: &[],
        target: Some(TargetSpec {
            kind,
            filter: &[Requirement::TargetInCombatWithDamage],
        }),
        terms,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// "Requires an Anarch. Only usable at close range. [obf] Strike: burn
/// equipment or retainer with first strike. [pro] Strike: hand strike,
/// aggravated. [ser] Strike: steal 2 blood or life (becoming blood)." The
/// equipment or retainer is the opposing minion's, named with the strike;
/// with first strike it burns before the opposing strike resolves, so a
/// weapon burned so loses its strike (rulebook "First Strike"); a retainer
/// through a dodge, not an equipment (rulebook "Dodge"). [ser] may
/// target a minion with less than 2 (RTR 20010711).
pub static DONNYBROOK: CardDef = CardDef {
    name: "Donnybrook",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::AnyOf(&[
                        &[Requirement::TargetCard(CardFilter::Type(
                            CardType::Equipment,
                        ))],
                        &[Requirement::TargetCard(CardFilter::Type(
                            CardType::Retainer,
                        ))],
                    ]),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[ANARCH, Requirement::RangeClose],
                &[
                    Effect::Strike(StrikeKind::BurnEquipment { damage: 0 }),
                    Effect::FirstStrike,
                ],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[ANARCH, Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::AggravatedStrike,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[ANARCH, Requirement::RangeClose],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 2,
                ranged: false,
            })],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. Only one Hell-for-Leather can be played at a given
/// Discipline each combat. [ani] Strike: dodge, with 1 additional strike
/// (limited). [cel] Additional strike that does not count against the
/// limit. [obt] Only usable if this Anarch is ready and the opposing
/// minion is not. The opposing minion's controller burns 2 pool." Each
/// mode is its Discipline: once per combat each, per Anarch. [cel] may
/// come before or after a limited additional strike (LSJ 20001206). The
/// opposing minion is not ready once the round's damage sent it to torpor
/// or burned it: [obt] is played in the end-of-round window that still
/// opens (rules-qa 44.1, 75.3).
pub static HELL_FOR_LEATHER: CardDef = CardDef {
    name: "Hell-for-Leather",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[ANARCH],
                &[
                    Effect::Strike(StrikeKind::Dodge),
                    Effect::AdditionalStrikes {
                        n: 1,
                        limited: true,
                    },
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[ANARCH],
                &[Effect::AdditionalStrikes {
                    n: 1,
                    limited: false,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatEndOfRound],
                &[
                    ANARCH,
                    Requirement::ActorReady,
                    Requirement::OpponentNotReady,
                ],
                &[Effect::OpposingControllerBurnsPool(2)],
            )
        },
    ],
    ..CARD
};

/// "[aus][pre] Burn 1 blood to cancel a strike card (the minion chooses a
/// strike again) or a grapple card as it is played by the opposing minion,
/// and its cost is not paid. A vampire can play only one Charismatic Aura
/// at basic each round. [AUS][PRE] Strike: combat ends." The cancel follows
/// the cancel rules (LSJ 20061207; LSJ 20080630; ANK 20190104; LSJ
/// 20030224); the blood is an effect, not reduced, and must be there to
/// play it (ANK 20210226).
pub static CHARISMATIC_AURA: CardDef = CardDef {
    name: "Charismatic Aura",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CardAsPlayed],
                &[
                    Requirement::PlayedStrikeOrGrappleByOpponent,
                    Requirement::ActorBloodAtLeast(1),
                ],
                &[
                    Effect::BurnActorBlood(1),
                    Effect::CancelPlayed { refund: true },
                ],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "[pre] Strike: combat ends. [PRE] As above, and after combat ends, if the
/// range is close, this vampire inflicts 1 unpreventable damage on the
/// opposing minion." (1 blood.) The vampire's damage, not environmental
/// (RTR 19970630); none if the strike is dodged (LSJ 19980526) or the combat
/// continues (RTR 20020501); after combat, so no combat card prevents it
/// (LSJ 20010205) and no blood it costs counts as combat blood (LSJ
/// 20031123).
pub static CATATONIC_FEAR: CardDef = CardDef {
    name: "Catatonic Fear",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::DamageAfterCombatIfClose(1),
            ],
        ),
    ],
    ..CARD
};

/// "[obf] or [pre] Strike: combat ends. [OBF] or [PRE] As above, and after
/// combat ends, if the range is close, stun the opposing minion." (1
/// blood; Path of Cathari.) Not if dodged (LSJ 20070124) or if the combat
/// continues (RTR 20020501); locked again if unlocked meanwhile (LSJ
/// 20040601).
pub static KISS_OF_CATHARI: CardDef = CardDef {
    name: "Kiss of Cathari",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::StunAfterCombatIfClose,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] or [tha] Maneuver, only usable to get to close range. [OBF] or
/// [THA] As above, and once this round, this vampire can burn 1 blood to
/// get 1 additional maneuver, only usable to get to close range." (Path of
/// Caine.) The blood paid as it is used (rules-qa 54.6).
pub static DANCE_WITH_THE_DEVIL: CardDef = CardDef {
    name: "Dance with the Devil",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToClose],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToClose],
            &[Effect::Maneuver, Effect::CloseManeuverForBlood(1)],
        ),
    ],
    ..CARD
};

/// "Only usable if both combatants are still ready. A vampire can play only
/// one Hunting the Quarry each combat. [cel] or [tha] Only usable if combat
/// is about to end. Put this card on the opposing minion. You still control
/// this card. Vampires you control can burn this card to attempt to enter
/// combat with the attached minion as a +1 stealth Ⓓ action. [CEL] or
/// [THA] Only usable if combat would end. Instead, this vampire burns 1
/// blood to start a new round." (Path of Caine.) After it, no "would end"
/// effect (ANK 20191219); after the presses (RTR 20030519); the card
/// burned as its action is declared (rules-qa 54.4).
pub static HUNTING_THE_QUARRY: CardDef = CardDef {
    name: "Hunting the Quarry",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatWouldEnd],
                &[
                    Requirement::BothCombatantsReady,
                    Requirement::CombatWouldEnd,
                ],
                &[Effect::PutOnOpposingKeepControl, Effect::StillYours],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatWouldEnd],
                &[
                    Requirement::BothCombatantsReady,
                    Requirement::CombatWouldEnd,
                    Requirement::ActorBloodAtLeast(1),
                ],
                &[Effect::BurnActorBlood(1), Effect::NewRound],
            )
        },
    ],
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
            &[Requirement::ActorVampire, Requirement::YouControlThisCard],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BurnSourceOnDeclare,
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Do not replace until your next unlock phase. Prevent 1 damage from the
/// opposing minion's strike." Replaced before cards unlock (ANK 20200129,
/// LSJ 20091208, RTR 19951017); not with no damage to prevent (LSJ
/// 20001114).
pub static GLANCING_BLOW: CardDef = CardDef {
    name: "Glancing Blow",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[combat(
        &[Window::CombatDamagePrevention],
        &[Requirement::StrikeDamagePending],
        &[Effect::PreventStrike {
            n: 1,
            aggravated: true,
        }],
    )],
    ..CARD
};

/// "Only usable before range is determined in combat with a vampire. A
/// vampire can play only one Morbidity each round. [obl] or [tha] Put this
/// card in play and move up to 2 blood from the opposing vampire to this
/// card. After combat ends, move all the blood from this card to the
/// opposing vampire and burn this card. [OBL] or [THA] As above, and combat
/// cards cost the opposing vampire +1 blood." (Path of Death and the
/// Soul.) As much as it has, up to 2; back after all of the combat
/// (rules-qa 55.2).
pub static MORBIDITY: CardDef = CardDef {
    name: "Morbidity",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::OpponentVampire],
                &[Effect::OpposingBloodOntoCard {
                    n: 2,
                    back_after_combat: true,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::OpponentVampire],
                &[
                    Effect::OpposingBloodOntoCard {
                        n: 2,
                        back_after_combat: true,
                    },
                    Effect::OpposingCombatCardsCost(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "Requires an Anarch. Do not replace until after combat. Strike: hand
/// strike or use a melee weapon strike. [for] This strike is at +1 damage,
/// with 1 optional maneuver. [pot] This strike is at +2 damage. [vic] This
/// strike is at +1 damage, with 1 optional press. If another round of
/// combat occurs, that round is at close range (skip the determine range
/// step for that round)." Each Discipline splits in two, the hand strike or
/// a melee weapon of the actor's (as Anticipation [aus]); [for] played at
/// the maneuver commits the strike, not while it cannot be used (LSJ
/// 20021028); the press this round only (TOM 19960521); the damage of the
/// strike's kind (RTR 19970630, TOM 19960225), none on a strike dealing none
/// (RTR 19960221); a range already set first has priority (PIB 20120214).
pub static LAM_INTO: CardDef = CardDef {
    name: "Lam Into",
    lines: &[0, 0, 1, 1, 2, 2],
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Hand { bonus: 1 })],
        ),
        ModeDef {
            target: LAM_INTO_WEAPON,
            ..combat(
                &[
                    Window::CombatStrikeDeclaration,
                    Window::CombatDetermineRange,
                ],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::CommittedWeaponStrikePlus(1)],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::PressThisRound,
                Effect::NextRoundClose,
            ],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[
                    Effect::WeaponStrikePlus(1),
                    Effect::PressThisRound,
                    Effect::NextRoundClose,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is chosen if you have a weapon card in your
/// hand. [obf] Equip this vampire with that weapon (and pay cost to equip
/// as normal). [OBF] As above, but usable when choosing a strike." Named as
/// it is played (LSJ 20100130, ANK 20180925-2); not an action — no
/// action's cost reduction applies (LSJ 20090115-1, ANK 20170309), others
/// do (ANK 20230824); the weapon is not played by the vampire (ANK
/// 20201229); requirements apply (LSJ 20100725); a unique weapon contests
/// (LSJ 19980319).
pub static DISGUISED_WEAPON: CardDef = CardDef {
    name: "Disguised Weapon",
    modes: &[
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::HasLabel(crate::library::Label::Weapon),
                blood_share: false,
            }),
            ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EquipNamed])
        },
        ModeDef {
            terms: Some(Terms::EquipFromHand {
                filter: CardFilter::HasLabel(crate::library::Label::Weapon),
                blood_share: false,
            }),
            ..combat(
                &[Window::CombatBeforeRange, Window::CombatStrikeDeclaration],
                &[],
                &[Effect::EquipNamed],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round. [ani]
/// Put this card in play with 3 counters. This vampire cannot use equipment
/// this combat. Each time a card is played this combat, reset the number of
/// counters on this card to 3. During the press step of each round this
/// combat, this card automatically burns 1 of those counters to give this
/// vampire 1 mandatory press to continue combat. Burn this card at the end
/// of combat. [ANI] As above, but the presses are optional."
pub static CONQUER_THE_BEAST: CardDef = CardDef {
    name: "Conquer the Beast",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::BeastPresses { optional: false }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::BeastPresses { optional: true }],
        ),
    ],
    ..CARD
};

/// "[ani] Strike: 1R damage. [ANI] Strike: ranged; destroy equipment with
/// first strike." (Animalism.) [ANI] needs an equipment to destroy (RTR
/// 19980928): one of the opposing minion's, named with the strike (as
/// Donnybrook, rules-qa 44.9) — Weighted Walking Stick included (rules-qa
/// 22.4), a location in play not (rules-qa 17.4); burned before the
/// opposing strike resolves, a weapon so burned striking for nothing.
pub static CANINE_HORDE: CardDef = CardDef {
    name: "Canine Horde",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::AnyOf(&[
                        &[Requirement::TargetCard(CardFilter::Type(
                            CardType::Equipment,
                        ))],
                        &[Requirement::TargetCard(CardFilter::MeleeWeapon)],
                    ]),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::RangedBurnEquipment),
                    Effect::FirstStrike,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable on the first round of combat. [obf] Maneuver. [OBF]
/// Strike: dodge."
pub static BEHIND_YOU: CardDef = CardDef {
    name: "Behind You!",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::FirstRound],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::FirstRound],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
    ],
    ..CARD
};

/// "Not usable in combat with an ally or an older vampire. [ani][for]
/// Strike: combat ends. [ANI][FOR] Only usable before range is determined.
/// Combat ends." (Combo, 1 blood.) Equal capacity is not older; the
/// end-of-round window still opens (rules-qa 19.5).
pub static ALPHA_GLINT: CardDef = CardDef {
    name: "Alpha Glint",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampireNotOlder],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::OpponentVampireNotOlder],
            &[Effect::EndCombat],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Focus the Blood each combat. Put this card and 1 blood on this Assamite.
/// This vampire can burn this card to reduce the cost of a combat card they
/// play by 1 blood." (Banu Haqim.) The card itself on the vampire (copies
/// stack across combats), the blood from the bank to the vampire; burned as
/// the reduced card's cost is paid, announced with it (rules-qa 36.1),
/// for a card played as a combat card (62.2), in any later combat.
pub static FOCUS_THE_BLOOD: CardDef = CardDef {
    name: "Focus the Blood",
    modes: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..combat(
            &[Window::CombatBeforeRange],
            &[Requirement::ActorVampire],
            &[
                Effect::PutOnActorNowStacking,
                Effect::BloodToActing(1),
                Effect::Layer(Modifier::CostSource(CostSource::FocusBlood)),
            ],
        )
    }],
    ..CARD
};

/// "Only usable before range is determined. This minion equips with a
/// non-unique weapon card from your hand (requirements and cost apply as
/// normal). The weapon cannot cost 3 or more pool or inflict (with a regular
/// strike) aggravated damage or 4 or more damage." The weapon named as it
/// is played, shown and paid at resolution, still in hand (LSJ 20100130);
/// not an equip action: the minion may still equip that turn (LSJ
/// 20080815), no action-keyed reduction (LSJ 20090115-1).
pub static CONCEALED_WEAPON: CardDef = CardDef {
    name: "Concealed Weapon",
    modes: &[ModeDef {
        terms: Some(Terms::EquipFromHand {
            filter: CardFilter::ConcealableWeapon,
            blood_share: false,
        }),
        ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EquipNamed])
    }],
    ..CARD
};

/// "[cel] Press. [CEL] For the remainder of the combat, each time you replace
/// a card (including when you draw to replace this card), draw an additional
/// card and discard down to your hand size." The discard any card (TOM
/// 19950924); copies add up, drawn at once (TOM 19950921-2); as many as the
/// library has (LSJ 20060620); it ends with the combat. Several cards replaced
/// at once (Blood Weakens' held ones, Target Vitals' cancel discards), one at
/// a time, each time as many discarded as were drawn extra (ANK 20180925-1;
/// rules-qa 63.11).
pub static INFERNAL_PURSUIT: CardDef = CardDef {
    name: "Infernal Pursuit",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::ExtraDrawPerReplacementThisCombat],
        ),
    ],
    ..CARD
};

/// "[pro] For the remainder of this round, this vampire's hand damage is
/// aggravated. [PRO] As above, but for the remainder of this combat." (1
/// blood.) Before the strike resolves to reach it, after both strikes are
/// chosen too (RTR 19960112), as Wolf Claws.
pub static BONE_SPUR: CardDef = CardDef {
    name: "Bone Spur",
    modes: &[
        combat(&[Window::CombatUntimed], &[], &[Effect::AggravatedHands]),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AggravatedHandsThisCombat],
        ),
    ],
    ..CARD
};

/// "Only usable before range is chosen. [aus] The opposing minion's
/// controller plays with an open hand for the remainder of combat. [AUS]
/// You get +2 hand size for the remainder of this combat. A vampire can
/// play only one Aura Reading at superior each combat." The extra hand
/// size ends with the combat, the excess discarded (as Rage of Apedemak).
pub static AURA_READING: CardDef = CardDef {
    name: "Aura Reading",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::OpponentOpenHandThisCombat],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::HandSizeThisCombat(2)],
            )
        },
    ],
    ..CARD
};

/// "[dem] Strike: send the opposing vampire to torpor. [DEM] As above, and
/// the opposing vampire does not unlock as normal during their next unlock
/// phase." At close range only (RBK resolve-strike, LSJ 20000110), the
/// vampire wounded (LSJ 20090622-2); an infernal one may still be unlocked
/// for a pool (LSJ 20050114). Not chosen against an ally: a strike naming
/// the object it acts on cannot be chosen when none exists (advanced rules
/// §4.3.3).
pub static COMA: CardDef = CardDef {
    name: "Coma",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampire],
            &[Effect::Strike(StrikeKind::Torpor { skip_unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampire],
            &[Effect::Strike(StrikeKind::Torpor { skip_unlock: true })],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. Maneuver."
pub static FAKE_OUT: CardDef = CardDef {
    name: "Fake Out",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[combat(
        &[Window::CombatDetermineRange],
        &[],
        &[Effect::Maneuver],
    )],
    ..CARD
};

/// "Requires a ready unlocked Blood Brother of the same circle as another
/// one you control in combat. [san] Only usable at the end of a round if
/// the minion opposing the Blood Brother you control is still ready and
/// combat is about to end. After this round, this Blood Brother locks and
/// enters combat with the opposing minion. The first round of combat, the
/// opposing minion cannot play any strike cards. [SAN] As [san] above, and
/// this Blood Brother gets an optional maneuver on the first round of
/// combat." After the presses, the round ended early too (RTR 20030519):
/// the "would end" window; the new combat as Psyche!'s, still in the
/// action.
pub static COORDINATE_ATTACKS: CardDef = CardDef {
    name: "Coordinate Attacks",
    modes: &[
        mode_of(
            &[Window::CombatWouldEnd],
            Actor::OwnOutOfCombat,
            COORDINATE_REQUIRES,
            &[Effect::CoordinateAttack {
                maneuver: false,
                bar: FirstRoundBar::StrikeCards,
            }],
        ),
        mode_of(
            &[Window::CombatWouldEnd],
            Actor::OwnOutOfCombat,
            COORDINATE_REQUIRES,
            &[Effect::CoordinateAttack {
                maneuver: true,
                bar: FirstRoundBar::StrikeCards,
            }],
        ),
    ],
    ..CARD
};

const COORDINATE_REQUIRES: &[Requirement] = &[
    Requirement::ActorUnlocked,
    Requirement::SameCircleAsOwnCombatant { sanguinus: true },
    Requirement::OwnCombatantsOpponentReady,
    Requirement::CombatWouldEnd,
    Requirement::NoCombatQueued,
];

/// "[vic] Strike: 1R aggravated damage. If this strike is used at close
/// range, this striking vampire also takes 1 environmental aggravated
/// damage. [VIC] Strike: 2R aggravated damage … 2 environmental aggravated
/// damage." (1 blood.) The damage to the striker environmental (LSJ
/// 19970801).
pub static BREATH_OF_THE_DRAGON: CardDef = CardDef {
    name: "Breath of the Dragon",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 1,
                    close_only: true,
                    aggravated: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 2,
                    close_only: true,
                    aggravated: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[vic] Maneuver. [VIC] Burn 1 blood to make the damage from this
/// vampire's hand strikes aggravated this round." The blood an effect, not
/// reduced, and the card unplayable without it (ANK 20210226); before the
/// strikes resolve, both chosen too (RTR 19960112).
pub static CHIROPTERAN_MARAUDER: CardDef = CardDef {
    name: "Chiropteran Marauder",
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatUntimed],
            &[Requirement::ActorBloodAtLeast(1)],
            &[Effect::BurnActorBlood(1), Effect::AggravatedHands],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [vic] This vampire gets +1
/// strength this combat. [VIC] As above, and this vampire can prevent 1
/// damage each round." (1 blood.)
pub static HORRID_FORM: CardDef = CardDef {
    name: "Horrid Form",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1), Effect::PreventEachRound(1)],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Inner Essence each combat. [vic] Once this combat, this vampire can
/// reduce the cost of a combat card they play by 1 blood. [VIC] As above,
/// and this vampire gains 1 blood." The card in the ash heap, its discount
/// on the vampire for the combat (owner, rules-qa 68.12): spent as Focus
/// the Blood's (rules-qa 36.1), or gone as the combat ends.
pub static INNER_ESSENCE: CardDef = CardDef {
    name: "Inner Essence",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[
                    Effect::LastingOnActor,
                    Effect::BurnAtCombatEnd,
                    Effect::Layer(Modifier::CostSource(CostSource::FocusBlood)),
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[
                    Effect::LastingOnActor,
                    Effect::BurnAtCombatEnd,
                    Effect::BloodToActing(1),
                    Effect::Layer(Modifier::CostSource(CostSource::FocusBlood)),
                ],
            )
        },
    ],
    ..CARD
};

/// "Requires an Anarch. [cel] Maneuver or press. [pre] Cancel an aim,
/// frenzy, or grapple card as it is played by the opposing minion, and its
/// cost is not paid. [tha] Strike: hand strike at +1 damage. This damage
/// cannot be prevented by cards requiring Fortitude [for]. The opposing
/// vampire's strikes with weapons inflict no damage this round." One
/// Discipline as played (LSJ 20011204-3, PIB 20130704). [pre]: the cancel
/// rules (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ 20030224). [tha]:
/// Blood Rage's strike, +1 its own damage (TOM 19960225), no protection at
/// long range, where the hand strike does not land (ANK 20230823); the
/// opponent cannot play Fortitude prevention against it (LSJ 20050628).
pub static BOLLIX: CardDef = CardDef {
    name: "Bollix",
    modes: &[
        mode_of(
            &[Window::CombatDetermineRange, Window::CombatPress],
            Actor::Combatant,
            &[ANARCH],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CardAsPlayed],
            &[ANARCH, Requirement::PlayedAimFrenzyGrappleByOpponent],
            &[Effect::CancelPlayed { refund: true }],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[ANARCH],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: steal weapon. [CEL] Strike: steal weapon with first
/// strike." (1 blood.) Not with no weapon to steal (RTR 19980928): the
/// weapon named with the strike; at close range (rules-qa 21.1), unless
/// dodged, it moves to this vampire if still on the opposing minion and
/// this vampire can hold it. With first strike, a strike with that weapon
/// has no effect once it is gone (spec §4.10.4).
pub static FAST_HANDS: CardDef = CardDef {
    name: "Fast Hands",
    modes: &[
        ModeDef {
            target: FAST_HANDS_WEAPON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpposingWeapon],
                &[Effect::Strike(StrikeKind::StealEquipment)],
            )
        },
        ModeDef {
            target: FAST_HANDS_WEAPON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpposingWeapon],
                &[
                    Effect::Strike(StrikeKind::StealEquipment),
                    Effect::FirstStrike,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined on the first round. Frenzy.
/// [ani] During this combat, opposing vampire gets +1 strength, but he or
/// she cannot use maneuvers to maneuver to long range, cannot use presses
/// to end combat and cannot use equipment. A vampire may play only one
/// Drawing Out the Beast each combat. [ANI] As above, and the opposing
/// vampire takes 1 unpreventable damage during the press step each round."
/// Not against an ally (PIB 20121028); the press-step damage environmental
/// (RTR 19970630), not in a round the combat ended early (LSJ 20010312,
/// LSJ 20001027); a frenzy card (Tranquility Shield cancels it).
pub static DRAWING_OUT_THE_BEAST: CardDef = CardDef {
    name: "Drawing Out the Beast",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound, Requirement::OpponentVampire],
                &[Effect::Frenzy, Effect::DrawOutBeast { damage: false }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound, Requirement::OpponentVampire],
                &[Effect::Frenzy, Effect::DrawOutBeast { damage: true }],
            )
        },
    ],
    ..CARD
};

/// "[tha] Maneuver. [vis] Strike: 2R damage, with 1 optional maneuver.
/// [VIS] Only usable before range is determined. This vampire sets the
/// range for this round." (1 blood.) Played at the maneuver, the [vis]
/// strike commits the round's initial strike (LSJ 20021028); [VIS] for
/// close or long range (`lines`), another effect setting
/// the range first keeping it (RTR 19970630, PIB 20120214).
pub static BRICK_BY_BRICK: CardDef = CardDef {
    name: "Brick by Brick",
    lines: &[0, 1, 2, 2],
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::SetRange(Range::Close)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::SetRange(Range::Long)],
        ),
    ],
    ..CARD
};

/// "Requires a ready anarch. Do not replace until after combat. Maneuver or
/// press or burn 1 blood to cancel a combat card played by the opposing minion
/// that would restrict this anarch's choice of strikes this round as it is
/// played." One card, two plays (`lines`). The cancel: the canceled card's
/// cost still paid (ANK 20260216), its "do not replace" canceled with it (LSJ
/// 20080630); the blood not reduced by cost reductions, and needed to play it
/// (ANK 20210226); played at once, in the as-played window (LSJ 20061207).
/// What it cancels: LSJ 20050221, LSJ 20050224-2
/// (`Engine::restricts_strikes_of`).
pub static GROUNDFIGHTING: CardDef = CardDef {
    name: "Groundfighting",
    lines: &[0, 0],
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[ANARCH],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CardAsPlayed],
            &[
                ANARCH,
                Requirement::ActorBloodAtLeast(1),
                Requirement::PlayedRestrictsStrikesByOpponent,
            ],
            &[
                Effect::BurnActorBlood(1),
                Effect::CancelPlayed { refund: false },
            ],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. Strike: hand strike or use a melee
/// weapon strike. This strike is at +1 damage." Not another strike card
/// as the hand strike (LSJ 20010627); +1 damage to a strike dealing none
/// adds none (RTR 19960221) and inherits its properties (RTR 19970630).
pub static LUCKY_BLOW: CardDef = CardDef {
    name: "Lucky Blow",
    lines: &[0, 0],
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(1)],
            )
        },
    ],
    ..CARD
};

/// "Only usable at close range. [aus] Strike: dodge. [obe] Strike: hand
/// strike. Combat ends immediately after the resolution of this strike.
/// [OBE] As [obe] above, with first strike." Still a hand strike, ending
/// combat after its resolution (LSJ 20011210-1), dodged or not (LSJ
/// 20011210-2), its damage prevented as usual (LSJ 20011210-3).
pub static ANESTHETIC_TOUCH: CardDef = CardDef {
    name: "Anesthetic Touch",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::CombatEndsAfterStrike {
                    unless_dodged: false,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::CombatEndsAfterStrike {
                    unless_dodged: false,
                },
                Effect::FirstStrike,
            ],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: burn the opposing ally. [OBT] Strike: send the opposing
/// vampire to torpor." At close range only (RBK resolve-strike, LSJ
/// 20000110); [OBT]'s vampire wounded (LSJ 20090622-2). Each chosen only
/// against the kind it names (advanced rules §4.3.3).
pub static ENTOMBMENT: CardDef = CardDef {
    name: "Entombment",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentAlly],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::BurnOpposingAllyOnHit,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampire],
            &[Effect::Strike(StrikeKind::Torpor { skip_unlock: false })],
        ),
    ],
    ..CARD
};

/// "Ranged strike: put this card on this minion; it becomes a weapon
/// equipment that can strike: 2R aggravated damage, not usable the round it
/// is put in play. Burn after use or at the end of combat." Put on as the
/// strike resolves, dodged too (rules-qa 76.10, 122.62); one that never
/// resolves, combat ended by the opposing strike (ANK 20200203-1), leaves
/// it in the ash heap.
pub static MOLOTOV_COCKTAIL: CardDef = CardDef {
    name: "Molotov Cocktail",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[
            Effect::Strike(StrikeKind::CardEffect { ranged: true }),
            Effect::PutOnSelfAsStrikeResolves,
            Effect::BecomesWeapon,
            Effect::BurnAtCombatEnd,
        ],
    )],
    abilities: &[weapon_strike(
        &[Requirement::NotPlacedThisRound],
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

/// "Only usable before range is determined. A vampire can play only one
/// Dark Steel each combat. [obt][pot] The opposing minion takes 1
/// environmental damage each round of combat during normal strike
/// resolution at close range. This vampire gets 1 optional maneuver this
/// round, only usable to get to close range. [OBT][POT] As above, but for 2
/// environmental damage." Dealt against a dodge; a strike: combat ends or a
/// combatant sent to torpor first comes first (RTR 19941109, ANK 20200422).
pub static DARK_STEEL: CardDef = CardDef {
    name: "Dark Steel",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::EnvironmentalDamage { n: 1, close: true },
                    Effect::OptionalCloseManeuver,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::EnvironmentalDamage { n: 2, close: true },
                    Effect::OptionalCloseManeuver,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round. A
/// vampire can play only one Mythic Form each combat. [pro] This combat,
/// this vampire gets +1 strength and can prevent 1 non-aggravated damage
/// each round. [PRO] As above, but with 1 optional maneuver this round, and
/// this vampire can strike: 2R aggravated damage once each round this
/// combat." (3 blood.) Never aggravated damage (LSJ 20040812-2).
pub static MYTHIC_FORM: CardDef = CardDef {
    name: "Mythic Form",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound],
                &[
                    Effect::StrengthThisCombat(1),
                    Effect::PreventNonAggravatedEachRound(1),
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound],
                &[
                    Effect::StrengthThisCombat(1),
                    Effect::PreventNonAggravatedEachRound(1),
                    Effect::OptionalManeuver,
                    Effect::StrikeOnceEachRound(StrikeKind::Damage {
                        n: 2,
                        ranged: true,
                        aggravated: true,
                    }),
                ],
            )
        },
    ],
    ..CARD
};

/// "A vampire can play only one Death Seeker each round. Cancel a combat
/// card played by the opposing minion as it is played, and its cost is not
/// paid." The cancel rules (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ
/// 20030224); a canceled strike chosen again (LSJ 20100206); an
/// end-of-round card too, counted in that round (ANK 20180910-2).
pub static DEATH_SEEKER: CardDef = CardDef {
    name: "Death Seeker",
    modes: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedCardType(CardType::Combat),
                Requirement::PlayedByOpposingMinion,
            ],
            &[Effect::CancelPlayed { refund: true }],
        )
    }],
    ..CARD
};

/// "[pot] Strike: hand strike or use a melee weapon strike. This strike is
/// at +2 damage. [POT] Only usable when the opposing vampire is going into
/// torpor; not usable by a vampire being burned or going into torpor. Burn
/// the opposing vampire instead of sending that vampire to torpor." The
/// +2 inherits the base damage's properties, none on a strike without
/// damage (RTR 19960221, RTR 19970630, TOM 19960225). [POT] after the
/// preventions, the damage as it stands sending the opponent to torpor
/// (`Window::CombatGoingToTorpor`); an effect stopping the torpor played
/// first bars it (RTR 20010711).
pub static DECAPITATE: CardDef = CardDef {
    name: "Decapitate",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        combat(
            &[Window::CombatGoingToTorpor],
            &[
                Requirement::OpponentVampire,
                Requirement::OpponentGoingToTorpor,
                Requirement::ActorNotGoingDown,
            ],
            &[Effect::BurnOpponentInsteadOfTorpor],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [nec] Set the range for this
/// round to long. [NEC] As above, with 1 optional press, only usable to end
/// combat." (1 blood.) Once set, not reset that round, other pre-range
/// cards still playable (RTR 19970630, ANK 20180720); an earlier setter
/// has priority (PIB 20120214): not offered once the range is set, its
/// [NEC] press with it (rules-qa 84.1); the press this round only (TOM
/// 19960521).
pub static COLD_AURA: CardDef = CardDef {
    name: "Cold Aura",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::SetRange(Range::Long)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::SetRange(Range::Long), Effect::EndPressThisRound],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: strength ranged damage. This strike cannot be dodged. Not
/// usable against a minion with flight [FLIGHT]. [POT] As above, but for
/// strength+1 ranged damage." (1 blood.) A dodge may be played, with no
/// effect (LSJ 20030902-2); at long range aimed at a retainer of a minion
/// with flight (LSJ 20060509).
pub static EARTHSHOCK: CardDef = CardDef {
    name: "Earthshock",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 0 }),
                Effect::UndodgeableStrike,
                Effect::NotAgainstFlight,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 1 }),
                Effect::UndodgeableStrike,
                Effect::NotAgainstFlight,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [pot] This round, this vampire
/// gets +2 strength. [tem] This round, the opposing minion cannot maneuver.
/// [TEM] This round, the opposing minion cannot strike during the initial
/// strike step (other strike resolution effects are not affected)." (2
/// blood.) Played, it requires the Discipline used (LSJ 20011204-3); under
/// [TEM] no strike's maneuver either (LSJ 20001126); additional strikes
/// stay.
pub static LAPSE: CardDef = CardDef {
    name: "Lapse",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisRound(2)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::OpposingNoManeuverThisRound],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::OpposingNoInitialStrikeThisRound],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [pot] For the remainder of
/// combat, all damaging strikes that require Potence [pot] made by this
/// vampire inflict +1 damage. [POT] As above, but those strikes inflict +2
/// damage." A strike card played using Potence, or a strike from a card in
/// play played using it (Heroic Might: LSJ 20081120-2); the extra damage of
/// the strike's type (RTR 19970630).
pub static INCREASED_STRENGTH: CardDef = CardDef {
    name: "Increased Strength",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::DisciplineStrikeDamageThisCombat {
                discipline: "pot",
                n: 1,
            }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::DisciplineStrikeDamageThisCombat {
                discipline: "pot",
                n: 2,
            }],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [ani][pro] For the remainder of
/// combat, this vampire is immune to frenzy cards. A vampire may play only
/// one Call the Wild Hunt each combat. [ANI][PRO] As above, and during the
/// initial strike resolution phase of this round, you may burn X animals
/// from your hand to inflict X ranged damage on the opposing minion." Not
/// against a frenzy card played before (LSJ 20040210); X chosen as it is
/// played, the animals discarded together, replaced after (LSJ 20060215);
/// environmental, dodge or not (LSJ 20060217).
pub static CALL_THE_WILD_HUNT: CardDef = CardDef {
    name: "Call the Wild Hunt",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::FrenzyImmuneThisCombat],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            terms: Some(Terms::XAnimalsInHand),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::FrenzyImmuneThisCombat,
                    Effect::DiscardChosenX(CardFilter::HasLabel(Label::Animal)),
                    Effect::EnvironmentalDamageThisRoundX,
                ],
            )
        },
    ],
    ..CARD
};

/// "[jud] [2 CONVICTION] Only usable before range is determined. For the
/// remainder of combat, the opposing monster cannot maneuver or press to
/// continue, and strikes other than strikes to end combat cost the opposing
/// monster an additional blood or life." A strike granted later pays too
/// (LSJ 20090529), paid as declared, an ally's last life burning it (LSJ
/// 20090703); a strike card's cost, reductions applying (LSJ 20070829-1);
/// one committed earlier may be declined (LSJ 20071017). No frenzy:
/// Tranquility Shield leaves it.
pub static IMPRISON: CardDef = CardDef {
    name: "Imprison",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[Requirement::OpponentMonster],
        &[Effect::OpposingImprisoned],
    )],
    ..CARD
};

/// "[mar] [1 CONVICTION] Only usable before range is determined. For the
/// remainder of combat, the amount of damage inflicted on this imbued by
/// hand strikes, melee weapon strikes, or retainers is also inflicted on
/// the striking minion or damage-dealing retainer, even if this imbued
/// prevents the damage." The amount, as normal damage (owner, rules-qa
/// 102.15).
pub static INFLICT: CardDef = CardDef {
    name: "Inflict",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[],
        &[Effect::ReflectsDamageThisCombat],
    )],
    ..CARD
};

/// "Only usable as the opposing minion plays a card that requires a
/// Discipline. The opposing minion's controller reveals the top two cards of
/// his or her library (before drawing to replace). If another copy of the
/// same combat card is revealed, the played card is canceled (cost is still
/// paid), the opposing minion takes 1 unpreventable damage, and all
/// revealed copies are burned. A minion may play only one Botched Move each
/// combat." Any combat card, an end-of-round one too (LSJ 20070214); the
/// damage environmental (RTR 19970630); not a cancel Dark Influences reads
/// (LSJ 20081120-2); the card replaced after it resolves.
pub static BOTCHED_MOVE: CardDef = CardDef {
    name: "Botched Move",
    modes: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedByOpposingMinion,
                Requirement::PlayedCardType(CardType::Combat),
                Requirement::PlayedRequiresAnyDiscipline,
            ],
            &[Effect::RevealTopForCopy { n: 2, damage: 1 }],
        )
    }],
    ..CARD
};

/// "Frenzy. Only usable before range is determined. A vampire can play only
/// one Dam the Heart's River each combat. [qui] This combat, each strike or
/// damaging effect made against the opposing minion inflicts +1 damage.
/// [QUI] As above, and this combat, strikes cost the opposing minion 1
/// additional blood or life, and they can choose not to strike." The
/// opposing minion frenzied (ANK 20220409); environmental damage too, a
/// retainer's and an effect's in combat (Botched Move) included (ANK
/// 20181128); a non-damaging strike none (RTR 19960221), the extra damage
/// of its kind (RTR 19970630); a strike card's toll in its cost, reductions
/// applying (LSJ 20070829-1), another strike's as chosen, an ally's last
/// life burning it, a toll it cannot pay leaving no strike (LSJ 20090703,
/// rules-qa 84.6); a strike granted later pays too (LSJ 20090529); one
/// committed earlier may still be declined (LSJ 20071017).
pub static DAM_THE_HEARTS_RIVER: CardDef = CardDef {
    name: "Dam the Heart's River",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingTakesMoreThisCombat(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::OpposingTakesMoreThisCombat(1),
                    Effect::OpposingStrikeTollThisCombat(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "[pot] Strike: 2R damage. [dai] Strike: 1R aggravated damage. [DAI]
/// Strike: 2R aggravated damage." (1 blood.) Played, it requires the
/// Discipline used (LSJ 20011204-3, PIB 20130704).
pub static CONFLAGRATION: CardDef = CardDef {
    name: "Conflagration",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. Strike: dodge."
pub static DODGE: CardDef = CardDef {
    name: "Dodge",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[Effect::Strike(StrikeKind::Dodge)],
    )],
    ..CARD
};

/// "Only usable during the first round of combat. [chi] Maneuver. [CHI]
/// This vampire burns 1 blood to cancel the opposing minion's strike card
/// as it is played, and its cost is not paid (the minion chooses another
/// strike). A vampire can play only one Hall of Mirrors at superior each
/// combat." Anticipation [AUS]'s cancel; the blood an effect (ANK
/// 20210226).
pub static HALL_OF_MIRRORS: CardDef = CardDef {
    name: "Hall of Mirrors",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::FirstRound],
            &[Effect::Maneuver],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CardAsPlayed],
                &[
                    Requirement::FirstRound,
                    Requirement::PlayedStrikeByOpponent,
                    Requirement::ActorBloodAtLeast(1),
                ],
                &[
                    Effect::BurnActorBlood(1),
                    Effect::CancelPlayed { refund: true },
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Blight each combat. [nec] The opposing minion gets -1 strength this
/// combat. [NEC] As above, and this combat, the opposing minion cannot use
/// additional strikes or presses to continue combat." Additional-strike
/// cards not offered (LSJ 20011214-5); a press to end combat still is.
pub static BLIGHT: CardDef = CardDef {
    name: "Blight",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingStrengthMinus(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::OpposingStrengthMinus(1),
                    Effect::OpposingNoAdditionalStrikes,
                ],
            )
        },
    ],
    ..CARD
};

/// "[val][REFLEX] Cancel a grapple card played by the opposing minion as it
/// is played. [val] Strike: use a melee weapon strike at +2 damage. [VAL]
/// Strike: use a melee weapon strike at +3 damage." Fae Contortion's
/// cancel, its cost still paid (no "cost is not paid"); the cancel rules
/// (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ 20030224); the damage of
/// the strike's kind (RTR 19970630), none on a strike dealing none (RTR
/// 19960221); after a weapon's maneuver, still that weapon (ANK 20180704).
pub static BLESSED_BLADE: CardDef = CardDef {
    name: "Blessed Blade",
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedByOpposingMinion,
                Requirement::PlayedCard(CardFilter::HasLabel(Label::Grapple)),
            ],
            &[Effect::CancelPlayed { refund: false }],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(3)],
            )
        },
    ],
    ..CARD
};

/// "[vic] Strike: burn the opposing ally or burn 3 blood from the opposing
/// younger vampire. If the opposing vampire has no blood after the resolution
/// of this strike, combat ends. [VIC] Only usable before range is determined
/// in combat with a younger vampire. This vampire cannot strike this round.
/// As their initial strike next round, this vampire can strike: diablerize
/// the opposing younger vampire." (2 blood.) [VIC]'s strike a choice, a
/// stand-in on the vampire offering it, burned as the combat ends (owner,
/// 2026-11-02: rules-qa 107.30).
pub static LIQUEFY_THE_MORTAL_COIL: CardDef = CardDef {
    name: "Liquefy the Mortal Coil",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::LiquefyOnHit(3),
            ],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[
                Requirement::CombatOpponentYounger,
                Requirement::ActorCanDiablerize,
            ],
            &[Effect::StrikeDiablerizesNextRound],
        ),
    ],
    abilities: &[weapon_strike(
        &[Requirement::CardMode(1), Requirement::DiablerieStrikeRound],
        &[
            Effect::Strike(StrikeKind::CardEffect { ranged: false }),
            Effect::DiablerizeOnHit,
        ],
    )],
    ..CARD
};

/// "Requires a Laibon. [ani] Only usable before range is determined. Choose
/// a retainer on this Laibon. This combat, this Laibon is immune to frenzy
/// cards and the opposing minion takes 1 damage during strike resolution
/// if the retainer is ready. A vampire can play only one Bestial Vengeance
/// each combat. [ANI] As above, but for 2 damage." The damage environmental
/// (RTR 19970630), each round while the retainer stays, burned by the
/// strike resolving with it or not (LSJ 20090616), at long range (LSJ
/// 20090610), past a dodge, not past a combat ending first (RTR 19941109).
pub static BESTIAL_VENGEANCE: CardDef = CardDef {
    name: "Bestial Vengeance",
    modes: &[bestial_vengeance(1), bestial_vengeance(2)],
    ..CARD
};

const fn bestial_vengeance(n: u8) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerCombat),
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                Requirement::TargetOnActor,
            ],
        ),
        ..combat(
            &[Window::CombatBeforeRange],
            &[Requirement::ActorSectIn(&[Sect::Laibon])],
            match n {
                1 => &[
                    Effect::FrenzyImmuneThisCombat,
                    Effect::EnvironmentalDamageWhileTarget(1),
                ],
                _ => &[
                    Effect::FrenzyImmuneThisCombat,
                    Effect::EnvironmentalDamageWhileTarget(2),
                ],
            },
        )
    }
}

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Frenzy (this vampire). Not usable if the opposing minion
/// has flight [FLIGHT]. Strike: dodge with an optional press. [ABO] As
/// above, and this vampire locks an Aye on him or her to unlock." The press
/// this round only (TOM 19960521); a frenzy card on him: one that targets,
/// selects or affects him (LSJ 20051113).
pub static DEVIL_CHANNEL_FEET: CardDef = CardDef {
    name: "Devil-Channel: Feet",
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Frenzy,
                Effect::Strike(StrikeKind::Dodge),
                Effect::NotAgainstFlight,
                Effect::PressThisRound,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Frenzy,
                Effect::Strike(StrikeKind::Dodge),
                Effect::NotAgainstFlight,
                Effect::PressThisRound,
                Effect::LockHeldToUnlock(Holding::Named("Aye")),
            ],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Strike: hand strike at +1 damage. [ABO] Strike: burn the
/// opposing animal or mortal, or strike: hand strike at +X damage, where X
/// is the number of Orun on this vampire." The extra damage of the hand
/// strike's kind (TOM 19960225); the burn at close range, a card effect
/// strike (advanced rules §4.3.3).
pub static INVOKE_POISON_GLANDS: CardDef = CardDef {
    name: "Invoke Poison Glands",
    lines: &[0, 1, 2, 2],
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::AnyOf(&[
                &[Requirement::OpponentSubtype(Label::Animal)],
                &[Requirement::OpponentSubtype(Label::Mortal)],
            ])],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::BurnOpposingAllyOnHit,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::HandStrikeBonusPerHeld(Holding::Named("Orun")),
            ],
        ),
    ],
    ..CARD
};

/// "[for] This vampire treats aggravated damage as normal damage this
/// round. [FOR] As above, but for the remainder of the action if you lock
/// an Aye on him or her." [FOR] needs an unlocked Aye to play; the Aye
/// locked meanwhile, it resolves as [for].
pub static JUA_VEMA: CardDef = CardDef {
    name: "Jua Vema",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AggravatedAsNormal {
                lock: None,
                outside_combat: false,
            }],
        ),
        combat(
            &[Window::CombatUntimed],
            &[Requirement::ActorHoldsUnlocked(Holding::Named("Aye"), 1)],
            &[Effect::AggravatedAsNormal {
                lock: Some(Holding::Named("Aye")),
                outside_combat: false,
            }],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. Press."
pub static BOXED_IN: CardDef = CardDef {
    name: "Boxed In",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[combat(&[Window::CombatPress], &[], &[Effect::Press])],
    ..CARD
};

/// "Press, only usable to continue combat."
pub static DEAD_END_ALLEY: CardDef = CardDef {
    name: "Dead-End Alley",
    modes: &[combat(
        &[Window::CombatPress],
        &[Requirement::NoContinuePress],
        &[Effect::Press],
    )],
    ..CARD
};

/// "[pro] Maneuver. [PRO] Press."
pub static FORM_OF_THE_GHOST: CardDef = CardDef {
    name: "Form of the Ghost",
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
    ],
    ..CARD
};

/// "Only usable at long range. Not usable during the first round of combat.
/// [obt] Strike: 1R aggravated damage. [OBT] As above, and if the opposing
/// vampire would go to torpor during the resolution of this strike, instead
/// they are burned." (2 blood.) [OBT]: no torpor, so no Undead Persistence
/// (LSJ 20040608); read on the round's damage as it lands (Decapitate's
/// burn).
pub static AHRIMANS_DEMESNE: CardDef = CardDef {
    name: "Ahriman's Demesne",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong, Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong, Requirement::NotFirstRound],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::BurnOpponentInsteadOfTorpor,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable by a vampire who can commit diablerie. Only usable when the
/// opposing vampire should go to torpor. Diablerize the opposing vampire
/// instead. Not usable by a vampire being burned or going to torpor."
/// Decapitate's moment; an effect stopping the torpor played first bars it
/// (RTR 20010711); no ally uses it (RTR 19970630, LSJ 20080717). The
/// diablerie resolves in the combat, its window and blood hunt in it too,
/// the combat suspended (rules-qa 113.10).
pub static AMARANTH: CardDef = CardDef {
    name: "Amaranth",
    modes: &[combat(
        &[Window::CombatGoingToTorpor],
        &[
            Requirement::ActorCanDiablerize,
            Requirement::OpponentVampire,
            Requirement::OpponentGoingToTorpor,
            Requirement::ActorNotGoingDown,
        ],
        &[Effect::DiablerizeOpponentInsteadOfTorpor],
    )],
    ..CARD
};

/// "Requires a ready anarch. Only usable before range is determined on the
/// first round. A minion can play only 1 Improvised Tactics each combat.
/// [aus] During the press step each round, draw one card. Discard down to
/// your hand size afterward. [pot] At long range, each round, this minion
/// may strike for 2R damage each strike. [pro] Once each round, this
/// vampire may burn 1 blood to get one maneuver." The card in the ash heap,
/// its effect on the minion for the combat (rules-qa 68.12); no draw in a
/// round the combat ended early (LSJ 20010312); the [pro] blood an effect,
/// not a cost (ANK 20210226).
pub static IMPROVISED_TACTICS: CardDef = CardDef {
    name: "Improvised Tactics",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::FirstRound,
                ],
                &[
                    Effect::LastingOnActor,
                    Effect::BurnAtCombatEnd,
                    Effect::Layer(Modifier::DrawEachPressStep),
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::FirstRound,
                ],
                &[Effect::LastingOnActor, Effect::BurnAtCombatEnd],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[
                    Requirement::ActorSectIn(&[Sect::Anarch]),
                    Requirement::FirstRound,
                ],
                &[Effect::LastingOnActor, Effect::BurnAtCombatEnd],
            )
        },
    ],
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[Requirement::CardMode(1), Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatDetermineRange],
                Actor::Host,
                &[Requirement::CardMode(2), Requirement::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::Maneuver],
            )
        },
    ],
    ..CARD
};

/// "Ammo. Only usable before resolution of a gun's strike. For the
/// remainder of combat, once each round when the bearer strikes with this
/// gun, the bearer gets an optional additional strike (limited), only
/// usable to strike with this gun. No more than one ammo card can be used
/// on a gun each combat." After strikes are declared, before they resolve
/// (RTR 19990105); the user's own gun (LSJ 20020425); the round it is
/// played too.
pub static CASELESS_ROUNDS: CardDef = CardDef {
    name: "Caseless Rounds",
    modes: &[combat(
        &[Window::CombatBeforeResolution],
        &[Requirement::StrikingWithUnloadedGun],
        &[Effect::LoadGun(Ammo::CaselessRounds)],
    )],
    ..CARD
};

/// "Only usable before range is determined. Put this card on a gun on this
/// minion and put an ammo card from your hand on this card. When using this
/// gun, you may use the effect of the ammo card as if it were played from
/// your hand (requirements and cost apply as normal)." The ammo stays on it,
/// one use a combat by the one-ammo rule; it leaves play with the gun, the
/// card on it burned with it (LSJ 20021128).
pub static MAGAZINE: CardDef = CardDef {
    name: "Magazine",
    modes: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::HasLabel(Label::Gun)),
                Requirement::TargetOnActor,
            ],
        ),
        ..combat(
            &[Window::CombatBeforeRange],
            &[Requirement::HandHas(CardFilter::HasLabel(Label::Ammo), 1)],
            &[Effect::PutOnTargetCardStoring(CardFilter::HasLabel(
                Label::Ammo,
            ))],
        )
    }],
    abilities: &[mode_of(
        &[Window::CombatBeforeResolution],
        Actor::Combatant,
        &[Requirement::StrikingWithItsGun],
        &[Effect::LoadGunFromStore],
    )],
    ..CARD
};

/// "Requires a ready vampire in combat with an acting minion. Only usable
/// before range is determined. Give this card to the controller of the
/// acting minion and move a combat card from that Methuselah's ash heap to
/// this card. The chosen combat card costs that Methuselah's vampires an
/// additional blood. That Methuselah may burn this card by discarding a
/// copy of the chosen combat card during his or her discard phase. A
/// Methuselah can have only 1 Chiram's Hold." Leaving play, the card on it
/// burns (LSJ 20021128); its player chooses the card; none in that ash
/// heap, not played (D14, rules-qa 60.17); allies not taxed (D16).
pub static CHIRAMS_HOLD: CardDef = CardDef {
    name: "Chiram's Hold",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[
            Requirement::ActorVampire,
            Requirement::OpponentIsActing,
            Requirement::HoldRecipient(Recipient::ActingController),
        ],
        &[
            Effect::GiveHold {
                to: Recipient::ActingController,
                of: CardType::Combat,
            },
            Effect::Layer(Modifier::StoredCardsCostBlood(1)),
        ],
    )],
    abilities: &[HOLD_DISCARD],
    ..CARD
};

/// "[cel][pot] Strike: dodge or strike: hand strike at +1 damage.
/// [CEL][POT] Strike: dodge, with 1 additional strike: hand strike at +2
/// damage (limited)." The basic level splits in two (`lines`).
pub static MEIA_LUA: CardDef = CardDef {
    name: "Meia Lua",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikeOnly {
                    kind: StrikeKind::Hand { bonus: 2 },
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[obl] or [tha] Strike: 2R damage on the opposing minion and 1R damage
/// on all retainers on the opposing minion. [OBL] or [THA] Strike: 3R
/// damage on the opposing minion and 2R damage on all retainers on the
/// opposing minion." (1 blood.) The retainers' damage with the strike's,
/// through a dodge (rulebook "Dodge": "Retainers are not protected").
pub static HALITO_NEGRO: CardDef = CardDef {
    name: "Hálito Negro",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::RetainerDamageWithStrike {
                    n: 1,
                    aggravated: false,
                    own: false,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::RetainerDamageWithStrike {
                    n: 2,
                    aggravated: false,
                    own: false,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Grapple. [pot] Strike: hand strike at +2 damage. [POT] As above, and at
/// the end of the round, if the range is close and this vampire has
/// successfully inflicted more damage than the opposing minion, put this
/// card on the opposing minion. The attached minion gets -2 strength. They
/// can burn 2 blood or 1 life to burn this card." Disarm's comparison
/// (environmental damage not counted), the card itself put on (rules-qa
/// 47.1); a vampire burns blood, an ally life.
pub static CHAVE_DE_BRACO: CardDef = CardDef {
    name: "Chave de Braço",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 2 }),
                Effect::PutOnOpponentAtRoundEndIfMore,
                strength_on_bearer(-2),
            ],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::HostVampire, Requirement::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::BurnSelf],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[Requirement::HostAlly, Requirement::HostBloodAtLeast(1)],
            &[Effect::HostBurnLife(1), Effect::BurnSelf],
        ),
    ],
    ..CARD
};

const ABSORBABLE_HELD: &[Requirement] = &[
    MASTER_DISCIPLINE_CARD,
    Requirement::TargetDisciplineNotSuperiorOnActor,
];

/// "[dom] Strike: dodge. [myt] Strike: ranged. Steal 1 blood. [MYT] Strike:
/// ranged. Steal 1 blood and steal 1 master: Discipline card from the
/// opposing vampire (put it on this striking vampire)." Played against a
/// vampire with no blood (RTR 20010711); the card named with the strike
/// and taken as it lands, if still there and the Discipline still not
/// superior on the striker (LSJ 20011205-2); with none to take, [MYT] is
/// the blood steal alone. Modes: [dom], [myt], [MYT] taking a card, [MYT]
/// with none to take.
pub static ABSORB_THE_MIND: CardDef = CardDef {
    name: "Absorb the Mind",
    lines: &[0, 1, 2, 2],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: true,
            })],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetOnOpposingCombatant,
                    MASTER_DISCIPLINE_CARD,
                    Requirement::TargetDisciplineNotSuperiorOnActor,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpponentVampire],
                &[
                    Effect::Strike(StrikeKind::StealBlood { n: 1, ranged: true }),
                    Effect::StealTargetCardOnHit,
                ],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentHoldsNoCard(ABSORBABLE_HELD)],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable at close range. [dom] Strike: burn the opposing non-wraith
/// ally or a non-wraith retainer on the opposing minion. [DOM] Strike: hand
/// strike. Damage from this strike is reduced to zero. Combat ends
/// immediately after this strike resolves, unless it is dodged. Only usable
/// in combat with a non-wraith ally or a younger vampire." [DOM] a hand
/// strike resolving with the opposing strike, which does its damage (LSJ
/// 20071112). [dom] splits: the ally, or the retainer named with the strike.
pub static AUTONOMIC_MASTERY: CardDef = CardDef {
    name: "Autonomic Mastery",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[
                Requirement::RangeClose,
                Requirement::OpponentAlly,
                Requirement::OpponentNotSubtype(Label::Wraith),
            ],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::BurnOpposingAllyOnHit,
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Retainer)),
                    Requirement::TargetCardNot(CardFilter::HasLabel(Label::Wraith)),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::RangeClose],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 0 })],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[
                Requirement::RangeClose,
                Requirement::AnyOf(&[
                    &[
                        Requirement::OpponentAlly,
                        Requirement::OpponentNotSubtype(Label::Wraith),
                    ],
                    &[Requirement::CombatOpponentYounger],
                ]),
            ],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::StrikeDamageZero,
                Effect::CombatEndsAfterStrike {
                    unless_dodged: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "A vampire can have only one Black Beast": not played by one that has
/// one (rules-qa 99.1).
const BLACK_BEAST_ONE: &[Requirement] = &[
    Requirement::ActorWithout(Holding::Named("Black Beast, The")),
    Requirement::OpponentVampire,
    Requirement::OpponentSectIn(&[Sect::Camarilla]),
];

/// "Only usable before range is determined in combat with a Camarilla
/// vampire. Put this card on this vampire. In combat with a Camarilla
/// vampire, this vampire gets +1 strength and can burn this card to get 1
/// press, only usable to continue combat. A vampire can have only one Black
/// Beast." (Salubri antitribu.) The card stays, read in each later combat
/// against a vampire of the Camarilla then.
pub static THE_BLACK_BEAST: CardDef = CardDef {
    name: "Black Beast, The",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        BLACK_BEAST_ONE,
        &[
            Effect::PutOnActorNow,
            Effect::Layer(Modifier::BearerStrengthVsSect {
                sect: Sect::Camarilla,
                n: 1,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::CombatPress],
        Actor::Host,
        &[
            Requirement::OpponentVampire,
            Requirement::OpponentSectIn(&[Sect::Camarilla]),
            Requirement::NoContinuePress,
        ],
        &[Effect::BurnSelf, Effect::Press],
    )],
    ..CARD
};

const BLISS_CANCEL: &[Requirement] = &[Requirement::PlayedFrenzy];

/// "[dom][pre] [COMBAT][REACTION] Cancel a frenzy card as it is played.
/// Usable by a vampire not involved in the current combat, if any.
/// [DOM][PRE] [COMBAT] Strike: combat ends." In combat by a combatant or
/// any Methuselah's vampire out of it (ANK 20181101), in torpor too (LSJ
/// 20020416); out of combat a reaction. The canceled card's cost paid (ANK
/// 20260216). Modes: a combatant's, an out-of-combat vampire's, the
/// reaction, the strike.
pub static BLISS: CardDef = CardDef {
    name: "Bliss",
    lines: &[0, 0, 0, 1],
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            BLISS_CANCEL,
            &[Effect::CancelPlayed { refund: false }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::OutOfCombatVampire,
            BLISS_CANCEL,
            &[Effect::CancelPlayed { refund: false }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            BLISS_CANCEL,
            &[Effect::CancelPlayed { refund: false }],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "[ani] Strike: hand strike at +1 damage. [val] Only usable at close range
/// before strikes are chosen. Opposing minion takes 1 unpreventable damage
/// during strike resolution each round this combat when the range is close.
/// A vampire may play only one Blissful Agony at [val] each combat. [VAL]
/// Strike: combat ends. Choose a minion controlled by a Methuselah other
/// than the opposing vampire's controller. The opposing vampire enters
/// combat with that minion." (1 blood.) [val] environmental (RTR 19970630),
/// through a dodge, none once combat ends first (RTR 19941109). [VAL] not
/// against an ally (PIB 20111105) nor with a combat queued (RTR 20020501),
/// the minion chosen with the strike, the striker too (owner, 2026-11-10);
/// dodged or the combat continued, no new combat (LSJ 20051020, RTR
/// 20020501); the opposing vampire goes first (LSJ 20011214-3), none if it
/// is no longer ready (LSJ 20100604-1), and no combat queued after it (LSJ
/// 19971003); played by both, the acting Methuselah picks which resolves
/// first (PIB 20120225, LSJ 20011215).
pub static BLISSFUL_AGONY: CardDef = CardDef {
    name: "Blissful Agony",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatBeforeStrikes],
                &[Requirement::RangeClose],
                &[Effect::ResolutionDamageEachRoundIfClose(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::ActorReady,
                    Requirement::TargetNotOfOpposingController,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpponentVampire, Requirement::NoCombatQueued],
                &[
                    Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                    Effect::OpponentEntersCombatWithTarget,
                ],
            )
        },
    ],
    ..CARD
};

/// Clockwerx's equipment: on a ready Blood Brother of the same circle.
const CLOCKWERX_TARGET: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
        Requirement::TargetOnReadyMinion,
        Requirement::TargetOnSameCircle { sanguinus: true },
        Requirement::ActorMayHoldTarget,
    ],
);

/// "[san] Only usable before range is determined. Move an equipment from a
/// ready Blood Brother of the same circle to this Blood Brother in combat.
/// [SAN] As above, but usable any time during combat." Any Methuselah's
/// Blood Brother; a move, not an equip (no cost, no requirement). No
/// printed circle, a circle of one (LSJ 20020609).
pub static CLOCKWERX: CardDef = CardDef {
    name: "Clockwerx",
    modes: &[
        ModeDef {
            target: CLOCKWERX_TARGET,
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::TargetCardToActor],
            )
        },
        ModeDef {
            target: CLOCKWERX_TARGET,
            ..combat(&[Window::CombatUntimed], &[], &[Effect::TargetCardToActor])
        },
    ],
    ..CARD
};

/// "[pot] Strike: hand strike at +2 damage. [thn] Strike: 2 aggravated
/// damage. [THN] Strike: 3 aggravated damage." (2 blood.) [thn] not a hand
/// strike (LSJ 20020211), at close range (rules-qa 21.1).
pub static COMPRESS: CardDef = CardDef {
    name: "Compress",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: false,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: false,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Darkness Within each combat. [obt] Put this card in play. Move 1 blood
/// or life from the opposing minion to this card even at long range each
/// round this combat during normal strike resolution. After combat ends,
/// move half the blood rounded up from this card to this vampire and burn
/// this card. [OBT] As above, with 1 optional maneuver." (1 blood.) Taken
/// in strike resolution before damage is mended, none once a combat ends
/// strike resolves (LSJ 20051123), ordered against the steals by the
/// acting Methuselah (LSJ 20020301).
pub static DARKNESS_WITHIN: CardDef = CardDef {
    name: "Darkness Within",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[Effect::DrainToCardEachRound],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[Effect::DrainToCardEachRound, Effect::OptionalManeuver],
            )
        },
    ],
    ..CARD
};

/// "Do not replace until your unlock phase. [mal] [COMBAT] Cancel a strike
/// card played by the opposing minion as it is played (no cost is paid).
/// The opposing minion cannot choose another strike and gets no strike
/// instead. [mal] is not a Discipline. [MAL] [REACTION] Cancel an action
/// card as it is played and lock the acting minion." (1 blood.) Replaced
/// before the unlocks (ANK 20200629-2); any action card (ANK 20200813-2),
/// the canceled minion free to try again (RBK cancel-a-card).
pub static EVIL_EYE: CardDef = CardDef {
    name: "Evil Eye",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            &[Requirement::PlayedStrikeByOpponent],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::OpposingGetsNoStrike,
            ],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[Requirement::PlayedCard(CardFilter::ActionCard)],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::LockCanceledActor,
            ],
        ),
    ],
    ..CARD
};

/// "[aus][val] Strike: 2R aggravated damage to all vampires, demon allies
/// and demon retainers in combat. If this striking vampire is burned during
/// the resolution of this strike, you gain 2 pool. [AUS][VAL] As above, but
/// the damage done to this striking vampire is normal, not aggravated."
/// The opposing minion's dodge spares it only, not its retainers (owner,
/// 2026-11-10) nor the striker, whose damage is its own strike's.
pub static EYE_OF_UNFORGIVING_HEAVEN: CardDef = CardDef {
    name: "Eye of Unforgiving Heaven",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Area {
                    n: 2,
                    self_normal: false,
                }),
                Effect::PoolIfStrikerBurned(2),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Area {
                    n: 2,
                    self_normal: true,
                }),
                Effect::PoolIfStrikerBurned(2),
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Only usable at long range. Burn 1 blood to strike: 1R aggravated
/// damage. [dai] Strike: 1 aggravated damage. [DAI] Strike: 1R aggravated
/// damage." The blood an effect no cost reduction reaches, needed to play
/// it (ANK 20210226).
pub static FLAMES_OF_THE_NETHERWORLD: CardDef = CardDef {
    name: "Flames of the Netherworld",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[
                Requirement::RangeLong,
                Requirement::ActorVampire,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::ActorBurnsBlood(1),
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: false,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "[cel] X is 0. Strike: dodge. [str] This vampire gets X additional
/// strikes (limited) each round. Those additional strikes can only be hand
/// strikes. [str] is not a Discipline. [STR] As [str] above, and this
/// vampire gets +1 strength for the remainder of this combat." (X blood.) X
/// is the cost, chosen as played; the strikes granted again after each
/// later round's normal pair, as Octopod's (rules-qa 68.4).
pub static FRACTURA: CardDef = CardDef {
    name: "Fractura",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[],
                &[Effect::AdditionalHandStrikesEachRoundX],
            )
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[],
                &[
                    Effect::AdditionalHandStrikesEachRoundX,
                    Effect::StrengthThisCombat(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. [thn] X is the number of
/// Groaning Corpses already played this combat. The opposing minion takes 1
/// environmental damage each round this combat during normal strike
/// resolution at close range. [THN] As above, but for 2 environmental
/// damage. A vampire can play only one Groaning Corpse at superior each
/// combat." (X blood.) X counts either combatant's copies, canceled ones
/// too. Through a dodge; none once a combat ends strike resolves or a
/// combatant goes to torpor by first strike (RTR 19941109, ANK 20200422).
pub static GROANING_CORPSE: CardDef = CardDef {
    name: "Groaning Corpse",
    modes: &[
        ModeDef {
            terms: Some(Terms::NamePlayedThisCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::EnvironmentalDamage { n: 1, close: true }],
            )
        },
        ModeDef {
            terms: Some(Terms::NamePlayedThisCombat),
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::EnvironmentalDamage { n: 2, close: true }],
            )
        },
    ],
    ..CARD
};

/// "[dai] Strike: 2R damage. [str] Strike: 1R aggravated damage. [str] is
/// not a Discipline. [STR] As [str] above, and the damage is
/// unpreventable." (1 blood.) Unpreventable, still aggravated; Nephandus
/// still reduces it (LSJ 20100519).
pub static HEXE: CardDef = CardDef {
    name: "Hexe",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Strike: hand strike at +1 damage. [vis] As [tha] above, and once
/// this round this vampire can burn 1 blood to get 1 press, only usable to
/// continue combat. [VIS] As [vis] above, but at +2 damage." The blood an
/// effect, no cost reduction lowers it (ANK 20210226).
pub static LEAD_FIST: CardDef = CardDef {
    name: "Lead Fist",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::ContinuePressForBloodThisRound(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 2 }),
                Effect::ContinuePressForBloodThisRound(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable at close range. [ani] Strike: hand strike at +1 damage.
/// [val] Strike: combat ends, and inflict 1 unpreventable damage on the
/// opposing minion after combat ends. [VAL] As [val] above, and this
/// vampire can burn 1 blood to unlock before combat ends." (1 blood.) The
/// vampire's damage (RTR 19970630), none if dodged (LSJ 19980526) or the
/// combat continues (RTR 20020501), after combat so no combat card prevents
/// it (LSJ 20100204-2); the unlock until the combat's end, after the
/// end-of-round effects too (ANK 20180618), the combat continued too (RTR
/// 20020501).
pub static LOVING_AGONY: CardDef = CardDef {
    name: "Loving Agony",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::DamageAfterCombatIfClose(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::DamageAfterCombatIfClose(1),
                Effect::UnlockForBloodThisCombat(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable at close range. [cel] Strike: combat ends. [val] Strike:
/// combat ends, and put this card on the opposing minion. The attached
/// minion cannot act or block. Burn this card at the end of the turn.
/// [VAL] As [val] above, and if this vampire was blocked while performing
/// a non-bleed action, the action continues as if unblocked." (1 blood.)
/// Put on after combat, not if dodged (RTR 20041202) or the combat
/// continues (RTR 20020501); the action continued as Torrent's.
pub static MORPHEAN_BLOW: CardDef = CardDef {
    name: "Morphean Blow",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::PutOnOpponentAfterCombat {
                    blood: 0,
                    lock: false,
                    close_only: true,
                    only_one: false,
                },
                Effect::Layer(Modifier::OnlyActions(&[])),
                Effect::Layer(Modifier::HostCannotBlock),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::PutOnOpponentAfterCombat {
                    blood: 0,
                    lock: false,
                    close_only: true,
                    only_one: false,
                },
                Effect::Layer(Modifier::OnlyActions(&[])),
                Effect::Layer(Modifier::HostCannotBlock),
                Effect::ContinueFreeAfterCombat(&[ActionKind::Bleed]),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::EndOfTurn,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[for] Prevent 3 damage. [FOR] As above, and if any of the damage was
/// from the opposing minion's melee weapon, that weapon is destroyed." (1
/// blood.) Fewer points pending: all prevented, the rest lost (RTR 20041202,
/// ANK 20200318, LSJ 20001114); none pending, not playable (LSJ 20001114).
/// The weapon burned as it resolves, its strike damage pending on the user.
pub static ARMOR_OF_VITALITY: CardDef = CardDef {
    name: "Armor of Vitality",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(3)],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::BurnOpposingMeleeWeaponIfItHit, Effect::Prevent(3)],
        ),
    ],
    ..CARD
};

/// "Maneuver, only usable to go to long range. If the opposing minion's
/// strike successfully inflicts any damage on this minion this round, the
/// opposing minion gets an optional press." After prevention, any of its
/// strikes this round (rules-qa 29.3); the press this round only (TOM
/// 19960521).
pub static BACKSTEP: CardDef = CardDef {
    name: "Backstep",
    modes: &[combat(
        &[Window::CombatDetermineRange],
        &[Requirement::ManeuverToLong],
        &[
            Effect::Maneuver,
            Effect::RoundPressByDamage(DamagePress::OpposingIfHit),
        ],
    )],
    ..CARD
};

/// "Do not replace until after combat. [pot] Strike: hand strike at +1
/// damage or use a melee weapon strike at +2 damage. [POT] Strike: hand
/// strike at +2 damage or use a melee weapon strike at +3 damage." Each
/// Discipline splits in two (as Lam Into); the damage of the strike's kind
/// (RTR 19970630, TOM 19960225), none on a strike dealing none (RTR
/// 19960221).
pub static BRUTE_FORCE: CardDef = CardDef {
    name: "Brute Force",
    lines: &[0, 0, 1, 1],
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(3)],
            )
        },
    ],
    ..CARD
};

/// "[tha] Strike: 1R aggravated damage. This striking vampire also takes 1
/// aggravated damage. [THA] Strike: 2R aggravated damage. This striking
/// vampire also takes 2 aggravated damage." Environmental, at any range
/// (LSJ 19970801, ANK 20221212), taken though the strike is dodged.
pub static BURST_OF_SUNLIGHT: CardDef = CardDef {
    name: "Burst of Sunlight",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 1,
                    close_only: false,
                    aggravated: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 2,
                    close_only: false,
                    aggravated: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Ammo. Only usable before resolution of a gun's strike. This gun inflicts
/// +2 aggravated damage each strike for the remainder of this combat. Burn
/// the gun after strike resolution. No more than one ammo card can be used
/// on a gun each combat." After strikes are declared (RTR 19990105), the
/// user's own gun (LSJ 20020425); the base damage stays normal (LSJ
/// 20030419-2); combat ended before the strike resolves, the gun kept (LSJ
/// 19981006, LSJ 20001127-2).
pub static DRAGONS_BREATH_ROUNDS: CardDef = CardDef {
    name: "Dragon's Breath Rounds",
    modes: &[combat(
        &[Window::CombatBeforeResolution],
        &[Requirement::StrikingWithUnloadedGun],
        &[Effect::LoadGun(Ammo::AggravatedDamage { n: 2 })],
    )],
    ..CARD
};

/// "Play after range is determined. Only usable at close range. Not usable
/// if this minion played a Haymaker last round. This minion's initial strike
/// this round will be strike: hand strike at +1 damage, and the opposing
/// minion's initial strike this round gets first strike. If either minion
/// inflicts more damage than the other this round, that minion gets an
/// optional press this round." The +1 of the hand strike's kind (TOM
/// 19960225); "inflicts": not dodged, counted even if prevented or immune
/// to it (owner, 2026-11-12; rules-qa 116.44, 116.138).
pub static HAYMAKER: CardDef = CardDef {
    name: "Haymaker",
    modes: &[ModeDef {
        limit: Some(Limit::NotAfterLastRound),
        ..combat(
            &[Window::CombatBeforeStrikes],
            &[Requirement::RangeClose],
            &[
                Effect::CommitInitialStrike(StrikeKind::Hand { bonus: 1 }),
                Effect::OpposingInitialFirstStrike,
                Effect::RoundPressByDamage(DamagePress::MoreDamage),
            ],
        )
    }],
    ..CARD
};

/// "Maneuver, only usable to go to long range. If this minion has flight
/// [FLIGHT] and the opposing minion does not, play before range is
/// determined to set the range for the round to long. A minion may play only
/// one High Ground each round." One card, two plays (`lines`); the range,
/// once set, not set again that round (RTR 19970630, ANK 20180720), an
/// earlier setter first (PIB 20120214).
pub static HIGH_GROUND: CardDef = CardDef {
    name: "High Ground",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatDetermineRange],
                &[Requirement::ManeuverToLong],
                &[Effect::Maneuver],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[
                    Requirement::ActorHasDiscipline("flight"),
                    Requirement::OpponentLacksDiscipline("flight"),
                ],
                &[Effect::SetRange(Range::Long)],
            )
        },
    ],
    ..CARD
};

/// "[chi] Maneuver, only usable to get to long range. [CHI] Strike: dodge,
/// with 1 optional press, only usable to end combat." The press this round
/// only (TOM 19960521).
pub static AMRIA: CardDef = CardDef {
    name: "Amria",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToLong],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge), Effect::EndPressThisRound],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. [chi] This vampire can prevent 1
/// damage each round this combat. [CHI] This vampire can prevent 2 damage
/// each round this combat." (1 blood.) Any time in combat, before damage
/// too (LSJ 20010315); each round's points fresh, none carried (ANK
/// 20200318), fewer pending all prevented (RTR 20041202).
pub static APPARITION: CardDef = CardDef {
    name: "Apparition",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::PreventEachRound(1)],
        ),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::PreventEachRound(2)],
        ),
    ],
    ..CARD
};

/// "Only usable before resolution of a melee weapon's strike. [qui] Damage
/// from this weapon's strikes is aggravated this round. Burn this weapon at
/// the end of this round. [QUI] As above, and this weapon inflicts +1
/// aggravated damage each strike this round." (1 blood.) After strikes are
/// chosen, before they resolve (RTR 19990105, RTR 19960112), the player's
/// own weapon (LSJ 20020425); out of play at the round's end, not burned
/// (LSJ 20100211-2); burned if the strike was dodged too.
pub static BAALS_BLOODY_TALONS: CardDef = CardDef {
    name: "Baal's Bloody Talons",
    modes: &[
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::StrikingWithMeleeWeapon],
            &[Effect::StrikingWeaponThisRound {
                n: 0,
                aggravated: true,
                hardened: false,
                burn: true,
            }],
        ),
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::StrikingWithMeleeWeapon],
            &[Effect::StrikingWeaponThisRound {
                n: 1,
                aggravated: true,
                hardened: false,
                burn: true,
            }],
        ),
    ],
    ..CARD
};

/// "[ser] Strike: hand strike. If any damage from this strike is
/// successfully inflicted on an opposing ally, burn that ally after action
/// resolution. [SER] As above, and if any damage from this strike is
/// successfully inflicted on an opposing vampire, the opposing vampire goes
/// to torpor during their next unlock phase." (1 blood.) Successfully:
/// not dodged, prevented nor immune (rules-qa 116.138); the vampire's
/// torpor an effect-only card on it, its unlock-phase rider read as it
/// resolves (rules-qa 6.1).
pub static COBRA_FANGS: CardDef = CardDef {
    name: "Cobra Fangs",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::BurnOpposingAllyLaterIfHit,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::BurnOpposingAllyLaterIfHit,
                Effect::OpposingVampireTorporAtUnlockIfHit,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostGoesToTorpor, Effect::BurnSelf],
    }],
    ..CARD
};

/// "Do not replace until your unlock phase. [aus][cel] Strike: dodge, and
/// this vampire may prevent 1 damage from a retainer. [AUS][CEL] Only
/// usable before range is determined. This round, this vampire cannot
/// strike, and strikes and damage from retainers have no effect on this
/// vampire and any non-retainer cards on him or her." Replaced before the
/// unlocks (ANK 20200629-2); no strike's maneuver (LSJ 20001126),
/// additional strikes still gained, uselessly (LSJ 19970814-2).
pub static EYES_OF_BLADES: CardDef = CardDef {
    name: "Eyes of Blades",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::PreventRetainerDamageThisRound(1),
            ],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::ActorNoStrikeThisRound,
                Effect::StrikesNoEffect { coin: false },
            ],
        ),
    ],
    ..CARD
};

/// Fata Amria on its vampire.
const FATA_AMRIA_ON: [Effect; 2] = [
    Effect::Layer(Modifier::BearerCannotPlaySuperior),
    Effect::Layer(Modifier::MayBurnInsteadOfUnlock { held: false }),
];

/// "[chi] [COMBAT] Strike: put this card on the opposing vampire; this
/// strike cannot be dodged. The attached vampire cannot play cards
/// requiring any superior Disciplines. They can burn this card during their
/// unlock phase instead of unlocking as normal. [CHI] [REACTION] As above,
/// but put this card on the acting vampire after resolution of a successful
/// action directed at you (or a card you control)." (1 blood.) A dodge
/// played, to no effect (LSJ 20030902-2); burned at unlock even unlocked,
/// not when not unlocking as normal (LSJ 20010814-3, LSJ 20020109); the
/// reaction after resolution, after the combats (PIB 20150915).
pub static FATA_AMRIA: CardDef = CardDef {
    name: "Fata Amria",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentVampire],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::UndodgeableStrike,
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                FATA_AMRIA_ON[0],
                FATA_AMRIA_ON[1],
            ],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ReactingMinion,
            &[
                Requirement::ActionSuccessful,
                Requirement::DirectedAtYou,
                Requirement::ActingVampire,
            ],
            &[Effect::PutOnActingNow, FATA_AMRIA_ON[0], FATA_AMRIA_ON[1]],
        ),
    ],
    ..CARD
};

/// "[ani] Strike: 2R damage. [ANI] Strike: combat ends." (1 blood.)
pub static FLESH_BOND: CardDef = CardDef {
    name: "Flesh Bond",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "Strike: prevent 2 damage from the opposing minion's next hand strike
/// this round (including any currently-resolving hand strike). If another
/// round of combat occurs, this minion gets first strike on his or her
/// initial strike that round." Up to 2 (RTR 20041202), the rest lost with
/// the round (ANK 20200318).
pub static FOREARM_BLOCK: CardDef = CardDef {
    name: "Forearm Block",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[
            Effect::Strike(StrikeKind::CardEffect { ranged: true }),
            Effect::ShieldFromNextHandStrike(2),
            Effect::FirstStrikeNextRound,
        ],
    )],
    ..CARD
};

/// "[obf] Strike: dodge, with an optional maneuver. [OBF] Only usable before
/// range is determined. For each strike made against this vampire, flip a
/// coin. If it's tails, the strike has no effect on this vampire. This
/// lasts until heads is flipped or combat ends. A vampire can play only one
/// Gemini's Mirror at superior each combat." (1 blood.) The maneuver
/// commits the dodge, not usable while it cannot strike (LSJ 20021028);
/// the vampire and its blood only (LSJ 20031118).
pub static GEMINIS_MIRROR: CardDef = CardDef {
    name: "Gemini's Mirror",
    modes: &[
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Dodge)],
        ),
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[Effect::StrikesNoEffect { coin: true }],
            )
        },
    ],
    ..CARD
};

/// "Only usable in combat with an ally or younger vampire. [ser] Strike:
/// dodge, with 1 optional press, only usable to end combat. [SER] Cancel
/// the opposing minion's strike card as it is played, and its cost is not
/// paid (the minion chooses another strike). A vampire can play only one
/// The Jones at superior each round." Younger by capacity (D30); the
/// canceled card played (ANK 20190104), replaced normally (LSJ 20080630);
/// the press this round only (TOM 19960521).
pub static THE_JONES: CardDef = CardDef {
    name: "Jones, The",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[MORTAL_FLESH],
            &[Effect::Strike(StrikeKind::Dodge), Effect::EndPressThisRound],
        ),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CardAsPlayed],
                &[MORTAL_FLESH, Requirement::PlayedStrikeByOpponent],
                &[Effect::CancelPlayed { refund: true }],
            )
        },
    ],
    ..CARD
};

/// "Only usable if this Banu Haqim has been chosen for a contract on the
/// opposing minion. Strike: hand strike at +3 damage." The +3 of the hand
/// strike's kind (TOM 19960225); the contract read live, Shakar: the Hunt's
/// Black Hand included.
pub static THE_KHABAR_HONOR: CardDef = CardDef {
    name: "Khabar: Honor, The",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::ActorChosenForContractOnOpponent],
        &[Effect::Strike(StrikeKind::Hand { bonus: 3 })],
    )],
    ..CARD
};

/// "[chi] The opposing minion's weapons inflict no damage on this vampire
/// this combat. [CHI] Only usable at long range. Strike: 1R unpreventable
/// aggravated damage." (2 blood.) None inflicted, not an immunity.
pub static MAYAPARISATYA: CardDef = CardDef {
    name: "Mayaparisatya",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::OpposingWeaponsHarmlessThisCombat],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: 1R damage, with an optional maneuver. [CEL] Strike: 3R
/// damage." (1 blood.) The maneuver commits the strike, not usable while
/// it cannot be (LSJ 20021028).
pub static MERCURYS_ARROW: CardDef = CardDef {
    name: "Mercury's Arrow",
    modes: &[
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "[cel] Additional strike (limited). [CEL] Strike: dodge, with an
/// additional strike (limited)." Barred whole under a ban on additional
/// strikes, the dodge too (LSJ 20011214-5).
pub static ACROBATICS: CardDef = CardDef {
    name: "Acrobatics",
    modes: &[
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[vic] Damage from this vampire's hand strikes is aggravated this round.
/// [VIC] As above, and this vampire gets +1 strength this combat." (2
/// blood.) Before the strike resolves, after both are chosen too (RTR
/// 19960112).
pub static BODY_ARSENAL: CardDef = CardDef {
    name: "Body Arsenal",
    modes: &[
        combat(&[Window::CombatUntimed], &[], &[Effect::AggravatedHands]),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AggravatedHands, Effect::StrengthThisCombat(1)],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: hand strike at +1 damage, aggravated. [POT] Strike: hand
/// strike at +2 damage, aggravated." (3 blood.) All of it aggravated (LSJ
/// 20020122).
pub static BURNING_WRATH: CardDef = CardDef {
    name: "Burning Wrath",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::AggravatedStrike,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 2 }),
                Effect::AggravatedStrike,
            ],
        ),
    ],
    ..CARD
};

/// "Do not replace until after combat. Press, only usable to end combat.
/// Alternatively, burn 1 blood to cancel a grapple card (such as Immortal
/// Grapple or Mighty Grapple) as it is played (no cost is paid for that
/// card)." One card, two plays (`lines`), as Groundfighting; a grapple card
/// prints "Grapple." (rules-qa 89.8), the opposing minion's (Fae
/// Contortion); the blood an effect, not reduced, needed to play it, an
/// ally none (ANK 20210226); the cancel rules (LSJ 20061207, LSJ 20080630,
/// ANK 20190104, LSJ 20030224, LSJ 20060106).
pub static DISENGAGE: CardDef = CardDef {
    name: "Disengage",
    lines: &[0, 0],
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::ActorVampire,
                Requirement::ActorBloodAtLeast(1),
                Requirement::PlayedByOpposingMinion,
                Requirement::PlayedCard(CardFilter::HasLabel(Label::Grapple)),
            ],
            &[
                Effect::BurnActorBlood(1),
                Effect::CancelPlayed { refund: true },
            ],
        ),
    ],
    ..CARD
};

/// "[pro] Maneuver or press. [PRO] Maneuver, with an optional press." As
/// Flash; the optional press this round's only (TOM 19960521).
pub static DISSOLUTION: CardDef = CardDef {
    name: "Dissolution",
    modes: &[
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CombatDetermineRange],
            &[],
            &[Effect::Maneuver, Effect::OptionalPress],
        ),
    ],
    ..CARD
};

/// "Not usable on the first round of combat. [tha] Strike: ranged; steal 2
/// blood. [THA] Strike: ranged; steal 4 blood." Up to what there is (RTR
/// 20010711); an ally's life as its blood (Theft of Vitae).
pub static DRAIN_ESSENCE: CardDef = CardDef {
    name: "Drain Essence",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 2,
                ranged: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 4,
                ranged: true,
            })],
        ),
    ],
    ..CARD
};

/// "Grapple. [pot] Press, only usable to continue combat. [POT] Strike:
/// hand strike or use a melee weapon strike. This strike is at +1 damage,
/// with an optional press only usable to continue combat." The weapon's
/// strike at +1 of its kind, none on a strike dealing none (RTR 19960221,
/// RTR 19970630, TOM 19960225); the press this round only (TOM 19960521).
pub static MIGHTY_GRAPPLE: CardDef = CardDef {
    name: "Mighty Grapple",
    lines: &[0, 1, 1],
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::NoContinuePress],
            &[Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::ContinuePressThisRound,
            ],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(1), Effect::ContinuePressThisRound],
            )
        },
    ],
    ..CARD
};

/// "[vic] Strike: 1 damage and put this card on the opposing minion. The
/// attached minion gets -1 strength (after the current strike resolution
/// step). The attached minion can burn this card as a +1 stealth action
/// that costs 2 blood (allies cannot pay blood costs). [VIC] As above, but
/// the attached minion gets -2 strength." Close range; on if prevented,
/// not if dodged (LSJ 19990106-2).
pub static BONECRAFT: CardDef = CardDef {
    name: "Bonecraft",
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
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                strength_on_bearer(-1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                strength_on_bearer(-2),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(2)],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::PayBlood(2),
            Effect::BurnSource,
        ],
    )],
    ..CARD
};

/// "Only usable by a blocking vampire. Only usable on the first round of
/// combat. [cel] This vampire gets first strike on his or her initial
/// strike this round. [CEL] As above, with an additional strike (limited)."
/// (2 blood.) Any time before strike resolution, after both strikes are
/// chosen too (LSJ 20000215); the additional strike without it.
pub static BACKSTAB: CardDef = CardDef {
    name: "Backstab",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[
                Requirement::ActorHasBlocked,
                Requirement::ActorVampire,
                Requirement::FirstRound,
            ],
            &[Effect::InitialFirstStrikeThisRound],
        ),
        combat(
            &[Window::CombatUntimed, Window::CombatAdditionalStrike],
            &[
                Requirement::ActorHasBlocked,
                Requirement::ActorVampire,
                Requirement::FirstRound,
            ],
            &[
                Effect::InitialFirstStrikeThisRound,
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[vic] Strike: strength+1 ranged damage. If this striking minion takes 4
/// or more damage this combat, they go to torpor. [VIC] As above, with 1
/// optional press, only usable to continue combat, and once each round
/// this combat, this vampire can strike, ranged: steal 2 blood or life
/// (becoming blood)." The damage taken since its play (LSJ 20010610), after
/// prevention (rules-qa 78.19); a steal of less takes what there is (RTR
/// 20010711); the press this round (TOM 19960521).
pub static KRAKENS_KISS: CardDef = CardDef {
    name: "Kraken's Kiss",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 1 }),
                Effect::TorporAtCombatDamage(4),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::RangedStrength { bonus: 1 }),
                Effect::TorporAtCombatDamage(4),
                Effect::ContinuePressThisRound,
                Effect::StrikeOnceEachRound(StrikeKind::StealBlood { n: 2, ranged: true }),
            ],
        ),
    ],
    ..CARD
};

/// "[vic] Strike: combat ends, and unlock the opposing minion (at any
/// range) before combat ends. [VIC] Strike: combat ends." The unlock as
/// the strike resolves, kept if the combat goes on or another begins (RTR
/// 19970630, RTR 20020501, LSJ 20030717).
pub static MELD_WITH_THE_LAND: CardDef = CardDef {
    name: "Meld with the Land",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::UnlockOpponentWithCombatEnds,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire would be burned. Usable by a vampire in
/// torpor. [dem] Instead, remove this vampire from the game (diablerie, if
/// any, is canceled) and put this card in play. You can lock this card
/// during a bleed action to give an acting vampire with Dementation [dem]
/// +1 bleed. A Methuselah can have only one Abandoning the Flesh." Not
/// against a blood hunt's burn (LSJ 20070417); removed, not burned: no
/// Soul Gem of Etrius (LSJ 20021010); a diablerie canceled is unsuccessful
/// (rules-qa 121.20). The bleed before resolution (ANK 20231124, LSJ
/// 19970718), any Methuselah's acting vampire (D11).
pub static ABANDONING_THE_FLESH: CardDef = CardDef {
    name: "Abandoning the Flesh",
    modes: &[mode_of(
        &[Window::VampireWouldBurn],
        Actor::BurningVampire,
        &[Requirement::OnePerMethuselah],
        &[Effect::RemoveActorFromGame, Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Controller,
        &[
            Requirement::CardUnlocked,
            Requirement::IsBleed,
            Requirement::ActingVampire,
            Requirement::ActingHasDiscipline("dem"),
        ],
        &[Effect::LockSelf, PLUS_ONE_BLEED],
    )],
    ..CARD
};

/// "[pre] Prevent 1 damage. [val] Only usable before range is determined.
/// This vampire may prevent 1 damage from the opposing minion's strikes each
/// round. Frenzy cards cannot be played on this vampire; cancel the effects
/// of any Frenzy cards that have already been played on this vampire this
/// combat. [VAL] As [val] above, but this vampire may prevent 2 damage from
/// the opposing minion's strikes each round." (1 blood.) Optional, unused
/// points lost each round, fewer pending all prevented (ANK 20200318, LSJ
/// 20001114, RTR 20041202).
pub static ARMOR_OF_CAINES_FURY: CardDef = CardDef {
    name: "Armor of Caine's Fury",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::PreventStrikeEachRound(1), Effect::FrenzyShield],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::PreventStrikeEachRound(2), Effect::FrenzyShield],
        ),
    ],
    ..CARD
};

/// "[for] Only usable by a vampire being burned; he or she is sent into
/// torpor instead. [thn] Prevent all damage. This vampire unlocks and goes
/// to torpor (ending combat). [THN] As [thn] above, and this vampire gains
/// 2 blood from the blood bank." [thn]: the torpor in the damage step,
/// Amaranth and Decapitate first, Undying Tenacity deferring it (LSJ
/// 20011214-4, LSJ 20020211); not without damage (LSJ 20001114). [for]
/// after Amaranth: the diablerie unsuccessful (LSJ 19970224); an ally
/// burned anyway (ANK 20170412); not against a blood hunt (LSJ 20070417).
pub static ASHES_TO_ASHES: CardDef = CardDef {
    name: "Ashes to Ashes",
    modes: &[
        combat(
            &[Window::CombatGoingToTorpor],
            &[Requirement::ActorBeingBurned],
            &[Effect::TorporInsteadOfBurn],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[
                Effect::Prevent(u8::MAX),
                Effect::UnlockActor,
                Effect::ActorToTorpor,
            ],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[
                Effect::Prevent(u8::MAX),
                Effect::UnlockActor,
                Effect::ActorGainsBlood(2),
                Effect::ActorToTorpor,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable in combat with an ally or younger vampire. Only usable
/// before range is determined. [pot] This vampire gets +1 strength for the
/// remainder of combat. [myt] If any damage is successfully inflicted from
/// this vampire's hand strikes this round, send the opposing vampire to
/// torpor or burn the opposing ally. [MYT] As [myt] above, and the opposing
/// vampire burns 1 blood if any damage is successfully inflicted." (2
/// blood.) Successfully inflicted: not dodged, prevented or immune (rules-qa
/// 116.138).
pub static BASILISKS_TOUCH: CardDef = CardDef {
    name: "Basilisk's Touch",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[MORTAL_FLESH],
            &[Effect::StrengthThisCombat(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[MORTAL_FLESH],
            &[Effect::HandHitsSendDownThisRound { burn_blood: 0 }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[MORTAL_FLESH],
            &[Effect::HandHitsSendDownThisRound { burn_blood: 1 }],
        ),
    ],
    ..CARD
};

/// "[ani] Maneuver. [spi] Press, or maneuver with an optional press. [SPI]
/// Only usable at long range. Strike: combat ends. If this vampire was
/// blocked while performing an action other than bleeding, the action
/// continues as if unblocked." (1 blood.) The optional press this round
/// only (TOM 19960521); the continuation lost if the combat continues (RTR
/// 20020501).
pub static CHAMELEONS_COLORS: CardDef = CardDef {
    name: "Chameleon's Colors",
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::OptionalPress, Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[ActionKind::Bleed]),
            ],
        ),
    ],
    ..CARD
};

/// "Requires a ready minion with flight. Press. If another round of combat
/// occurs, this minion gets an optional maneuver during that round."
pub static CIRCLE: CardDef = CardDef {
    name: "Circle",
    modes: &[combat(
        &[Window::CombatPress],
        &[],
        &[Effect::Press, Effect::NextRoundManeuver],
    )],
    ..CARD
};

const ARCHES: &[Requirement] = &[
    Requirement::ActorVampire,
    Requirement::ActorBlockedThisCombat,
    Requirement::ActionDirected,
    Requirement::RangeLong,
];

/// "Requires a ready vampire who has blocked a directed action. Only usable
/// in the resulting combat. Only usable at long range. [tha] Strike: 2R
/// damage, with an optional press. [vis] Strike: 4R damage. This strike
/// cannot be dodged. [VIS] As [vis] above, with first strike." The block's
/// own combat only (rules-qa 122.74); a dodge played, no effect (LSJ
/// 20030902-2); the press this round (TOM 19960521).
pub static COLLAPSE_THE_ARCHES: CardDef = CardDef {
    name: "Collapse the Arches",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            ARCHES,
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::PressThisRound,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            ARCHES,
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 4,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UndodgeableStrike,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            ARCHES,
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 4,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UndodgeableStrike,
                Effect::FirstStrike,
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Maneuver, only usable to go to long range. [vis] Maneuver or
/// press. [VIS] Only usable before range is determined. Opposing minion
/// takes 1R damage each round of combat during the press step. A vampire
/// can play only one Crawling Chamber at superior each combat."
/// Environmental (RTR 19970630), none in a round the combat ended early
/// (LSJ 20010312).
pub static CRAWLING_CHAMBER: CardDef = CardDef {
    name: "Crawling Chamber",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToLong],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::PressStepDamageEachRound(1)],
            )
        },
    ],
    ..CARD
};

/// "[thn] Strike: hand strike, and put this card on the opposing minion.
/// You still control this card. When this striking vampire announces an
/// action, you may burn this card to prevent this minion from blocking. A
/// minion may have only one Creeping Infection. [THN] As [thn] above, and
/// this striking vampire gets +1 bleed when bleeding this minion's
/// controller." (1 blood.) Put on as the strike lands, prevented too, not
/// dodged (rules-qa 21.1, 47.1); a second still played, not put on (99.2).
pub static CREEPING_INFECTION: CardDef = CardDef {
    name: "Creeping Infection",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: true,
                },
                Effect::StillYours,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: true,
                },
                Effect::StillYours,
                Effect::Layer(Modifier::ByBleedAgainstHostController(1)),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[Requirement::YouControlThisCard, Requirement::ActingIsBy],
        &[Effect::HostCannotBlockThisAction, Effect::BurnSelf],
    )],
    ..CARD
};

/// "[obt] Press, only usable to end combat. [myt] Maneuver or press. [MYT]
/// Only usable if the opposing minion strikes with a weapon that inflicts
/// ranged damage. That weapon inflicts no damage. The opposing minion takes
/// 1R environmental damage during normal strike resolution." The damage
/// lands through a dodge; not if the combat ends first (RTR 19941109, TOM
/// 19951216, PIB 20140324, ANK 20200422).
pub static DARKLING_TRICKERY: CardDef = CardDef {
    name: "Darkling Trickery",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::OpposingStrikingWithRangedWeapon],
            &[
                Effect::OpposingWeaponStrikeHarmless,
                Effect::EnvironmentalDamageThisRound(1),
            ],
        ),
    ],
    ..CARD
};

/// "Requires a vampire with a capacity above 5. Do not replace until after
/// combat. Play before strikes are chosen. [pot] Burn up to four cards in
/// your hand. For each card you burn this way, this vampire gets +1
/// strength for the remainder of combat. Do not replace these cards until
/// after combat. [POT] As above, but this vampire gets +2 strength for the
/// remainder of combat for each card you burn this way." (3 blood.) X chosen
/// as it is played, the cards picked as it resolves (Call the Wild Hunt's
/// LSJ 20060215).
pub static THE_DEATH_OF_MY_CONSCIENCE: CardDef = CardDef {
    name: "Death of My Conscience, The",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[
        ModeDef {
            terms: Some(Terms::XHandCardsUpTo(4)),
            ..combat(
                &[Window::CombatBeforeStrikes],
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorCapacityAtLeast(6),
                ],
                &[
                    Effect::BurnChosenFromHandX,
                    Effect::StrengthThisCombatPerX(1),
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XHandCardsUpTo(4)),
            ..combat(
                &[Window::CombatBeforeStrikes],
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorCapacityAtLeast(6),
                ],
                &[
                    Effect::BurnChosenFromHandX,
                    Effect::StrengthThisCombatPerX(2),
                ],
            )
        },
    ],
    ..CARD
};

const DRUM: &[&str] = &["for", "vis"];

/// "Only usable at long range. [cel]: Strike: 1R damage. [mel]: Strike: 2R
/// damage, only preventable by cards requiring Fortitude [for] or
/// Visceratika [vis]. [MEL]: As [mel] above, and the damage is aggravated."
/// (1 blood.) No other prevention card this round, even to cycle (LSJ
/// 20050628).
pub static DEATH_OF_THE_DRUM: CardDef = CardDef {
    name: "Death of the Drum",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::PreventableOnlyByStrike(DRUM),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::PreventableOnlyByStrike(DRUM),
            ],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Frenzy. This vampire burns 1 blood to get an additional
/// strike (limited) this round, only usable to make a hand strike. [ABO]
/// Frenzy. This vampire gets an additional strike (limited) this round,
/// only usable to make a hand strike." The blood an effect, not reduced,
/// needed to play it (ANK 20210226).
pub static DEVIL_CHANNEL_BACK: CardDef = CardDef {
    name: "Devil-Channel: Back",
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatAdditionalStrike],
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
            &[
                Effect::Frenzy,
                Effect::ActorBurnsBlood(1),
                Effect::AdditionalHandStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[
                Effect::Frenzy,
                Effect::AdditionalHandStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Frenzy. Play before range is determined. For the remainder
/// of the combat, this vampire's hand damage is aggravated. [ABO] As above,
/// with an optional press this round." (1 blood.)
pub static DEVIL_CHANNEL_HANDS: CardDef = CardDef {
    name: "Devil-Channel: Hands",
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::Frenzy, Effect::AggravatedHandsThisCombat],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::Frenzy,
                Effect::AggravatedHandsThisCombat,
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Press, only usable to end combat. [thn] Strike: dodge, with an
/// optional press. [THN] As [thn] above, with an optional maneuver." The
/// press and maneuver this round (TOM 19960521): [THN]'s maneuver is its
/// play at the maneuver committing the dodge (rules-qa 78.23).
pub static DUST_TO_DUST: CardDef = CardDef {
    name: "Dust to Dust",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge), Effect::PressThisRound],
        ),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[
                Effect::CommittedStrike(StrikeKind::Dodge),
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: 1R damage. [myt] Strike: 2R damage. [MYT] Strike: 3R
/// damage."
pub static EARTH_SWORDS: CardDef = CardDef {
    name: "Earth Swords",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "[tha] Press. [vis] Strike: combat ends. [VIS] Strike: combat ends. If
/// this vampire was blocked while performing an action, the action
/// continues as if unblocked." (1 blood.) Lost if the combat continues (RTR
/// 20020501).
pub static FLOW_WITHIN_THE_MOUNTAIN: CardDef = CardDef {
    name: "Flow Within the Mountain",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[]),
            ],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: destroy equipment. [POT] As above, with 1 damage." Not
/// without an equipment to destroy (RTR 19980928); [pot] no damaging
/// strike, [POT] one (LSJ 19970225).
pub static FRACTURED_ARMAMENT: CardDef = CardDef {
    name: "Fractured Armament",
    modes: &[
        ModeDef {
            target: OPPOSING_EQUIPMENT,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 0 })],
            )
        },
        ModeDef {
            target: OPPOSING_EQUIPMENT,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 1 })],
            )
        },
    ],
    ..CARD
};

const BROTHERS_BLOOD_ON: Requirement = Requirement::SameCircleAsOwnCombatant { sanguinus: true };

/// "Requires a ready Blood Brother of the same circle as another one in
/// combat. [san] This vampire can burn his or her own blood to heal or
/// prevent destruction from damage taken by a member of this circle in
/// combat. [SAN] Put this card on this vampire. The vampire with this card
/// can burn his or her own blood to heal or prevent destruction from damage
/// taken by a member of this circle in combat. A vampire may have only one
/// Brother's Blood." Played before any damage too, healing and preventing
/// destruction together (LSJ 20100527); its player's Blood Brother in the
/// combat, by one out of it (rules-qa 68.4); [san] for this combat (68.12).
/// Heal: 1 normal point mended; prevent destruction: 1 aggravated point on
/// a wounded combatant paid (rulebook "Aggravated damage"), the wound
/// standing.
pub static BROTHERS_BLOOD: CardDef = CardDef {
    name: "Brother's Blood",
    modes: &[
        mode_of(
            &[Window::CombatUntimed],
            Actor::OwnOutOfCombat,
            &[BROTHERS_BLOOD_ON],
            &[Effect::LastingOnActor, Effect::BurnAtCombatEnd],
        ),
        mode_of(
            &[Window::CombatUntimed],
            Actor::OwnOutOfCombat,
            &[
                BROTHERS_BLOOD_ON,
                Requirement::ActorWithout(Holding::Named("Brother's Blood")),
            ],
            &[Effect::PutOnActorNow],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::HostOutOfCombat,
            &[
                BROTHERS_BLOOD_ON,
                Requirement::HostBloodAtLeast(1),
                Requirement::OwnCombatantDamagePending { aggravated: false },
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::MendOwnCombatant { aggravated: false },
            ],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::HostOutOfCombat,
            &[
                BROTHERS_BLOOD_ON,
                Requirement::HostBloodAtLeast(1),
                Requirement::OwnCombatantDamagePending { aggravated: true },
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::MendOwnCombatant { aggravated: true },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [san] Lock this Blood Brother
/// and any number of ready unlocked members you control of this circle.
/// Once each round before range is determined, or whenever your combatant
/// leaves the ready region, you may choose one of these ready Blood
/// Brothers to become the combatant instead (and combat continues). [SAN]
/// As above, and each of these Blood Brothers gets an optional press this
/// combat." The picks as it is played (a circle of one, LSJ 20020609); the
/// press this round only (TOM 19960521); Amelia's burn on the last
/// opposing minion (ANK 20200420-1).
pub static FREE_FIGHT: CardDef = CardDef {
    name: "Free Fight",
    modes: &[
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::OthersUnlocked)),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorClan("Blood Brother")],
                &[Effect::FreeFight],
            )
        },
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::OthersUnlocked)),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorClan("Blood Brother")],
                &[Effect::FreeFight, Effect::PressThisRound],
            )
        },
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Only usable before range is determined. This vampire has +1
/// strength for the remainder of combat. A vampire can play only one
/// Invoking the Beast each combat. [ABO] As above, with an optional press
/// this round." The limit binds the strength modes, not the reflex; a
/// canceled Invoking the Beast was played (ANK 20190104); the press this
/// round only (TOM 19960521).
pub static INVOKING_THE_BEAST: CardDef = CardDef {
    name: "Invoking the Beast",
    modes: &[
        ABO_REFLEX,
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisCombat(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::StrengthThisCombat(1), Effect::PressThisRound],
            )
        },
    ],
    ..CARD
};

/// "[obf] Maneuver, only usable to go to long range. [spi] Maneuver. [SPI]
/// Strike: combat ends."
pub static LEAPFROG: CardDef = CardDef {
    name: "Leapfrog",
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToLong],
            &[Effect::Maneuver],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "Ammo. Only usable before resolution of a gun's strike. The gun inflicts
/// +1 damage each strike for the remainder of this combat. No more than one
/// ammo card can be used on a gun each combat." The user's own gun (LSJ
/// 20020425), after strikes are chosen (RTR 19990105); the damage of the
/// strike's kind (TOM 19960225).
pub static MANSTOPPER_ROUNDS: CardDef = CardDef {
    name: "Manstopper Rounds",
    modes: &[combat(
        &[Window::CombatBeforeResolution],
        &[Requirement::StrikingWithUnloadedGun],
        &[Effect::LoadGun(Ammo::DamageByRange { close: 1, long: 1 })],
    )],
    ..CARD
};

const HEAVENS_GATE_SAVE: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::TargetAllyWouldBurn]);

/// "Only usable by a ready unlocked vampire not involved in the combat.
/// [nec] Prevent 1 damage to an ally in combat. [obe] Only usable if an
/// ally would be burned in combat. Instead, they gain 1 life if they have
/// no life, and they cannot enter (or be involved in) combat, perform
/// actions, or block this turn; end combat. [OBE] As [obe] above, but add 2
/// life if they have no life, not to exceed their starting life." Any
/// Methuselah's vampire (ANK 20181101); [nec] needs damage to prevent (LSJ
/// 20001114); [obe] Left for Dead's moment, never a burn as the combat
/// ends (LSJ 20070507), before Charigger's replacement (ANK 20230816); no
/// combat with the ally after, Psyche! and Bum's Rush included (ANK
/// 20220429).
pub static HEAVENS_GATE: CardDef = CardDef {
    name: "Heaven's Gate",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetInCombatWithDamage,
                    Requirement::TargetAlly,
                ],
            ),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::UnlockedOutOfCombat,
                &[Requirement::ActorReady],
                &[Effect::PreventOnTarget(1)],
            )
        },
        ModeDef {
            target: HEAVENS_GATE_SAVE,
            ..mode_of(
                &[Window::AllyWouldBurnInCombat],
                Actor::UnlockedOutOfCombat,
                &[Requirement::ActorReady],
                &[
                    Effect::SaveFromCombatBurn,
                    Effect::TargetLifeIfNone {
                        n: 1,
                        to_start: false,
                    },
                    Effect::SidelineTargetThisTurn,
                    Effect::EndCombat,
                ],
            )
        },
        ModeDef {
            target: HEAVENS_GATE_SAVE,
            ..mode_of(
                &[Window::AllyWouldBurnInCombat],
                Actor::UnlockedOutOfCombat,
                &[Requirement::ActorReady],
                &[
                    Effect::SaveFromCombatBurn,
                    Effect::TargetLifeIfNone {
                        n: 2,
                        to_start: true,
                    },
                    Effect::SidelineTargetThisTurn,
                    Effect::EndCombat,
                ],
            )
        },
    ],
    ..CARD
};

/// "[for] Prevent all damage from the opponent's strikes this round. [thn]
/// Prevent all damage to a ghoul (ally or retainer) in combat. Usable by a
/// vampire not involved in the combat. [THN] Only usable at the end of a
/// round in which this vampire successfully inflicted damage on the
/// opposing vampire. Put this card on the opposing vampire. The vampire
/// with this card cannot block the vampire playing this card." Prevention
/// needs damage to prevent (LSJ 20001114); [thn] by the combatant or any
/// Methuselah's vampire out of the combat, locked or in torpor; [THN] after
/// the presses, also in a round ended early (RTR 20030519), "successfully"
/// as rules-qa 116.138.
pub static INFECTION: CardDef = CardDef {
    name: "Infection",
    lines: &[0, 1, 1, 1, 1, 2],
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeDamagePending],
            &[
                Effect::PreventStrikeDamage,
                Effect::PreventOpposingStrikesThisRound,
            ],
        ),
        ModeDef {
            target: INFECTION_GHOUL_ALLY,
            ..combat(
                &[Window::CombatDamagePrevention],
                &[],
                &[Effect::PreventOnTarget(u8::MAX)],
            )
        },
        ModeDef {
            target: INFECTION_GHOUL_RETAINER,
            ..combat(
                &[Window::CombatDamagePrevention],
                &[],
                &[Effect::PreventOnTarget(u8::MAX)],
            )
        },
        ModeDef {
            target: INFECTION_GHOUL_ALLY,
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::OutOfCombatVampire,
                &[],
                &[Effect::PreventOnTarget(u8::MAX)],
            )
        },
        ModeDef {
            target: INFECTION_GHOUL_RETAINER,
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::OutOfCombatVampire,
                &[],
                &[Effect::PreventOnTarget(u8::MAX)],
            )
        },
        combat(
            &[Window::CombatEndOfRound],
            &[
                Requirement::OpponentVampire,
                Requirement::OpponentPresent,
                Requirement::InflictedThisRound,
            ],
            &[
                Effect::PutOnOpponent,
                Effect::Layer(Modifier::HostCannotBlockBy),
            ],
        ),
    ],
    ..CARD
};

const INFECTION_GHOUL_ALLY: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetInCombatWithDamage,
        Requirement::TargetAllyOf(&[Label::Ghoul]),
    ],
);

const INFECTION_GHOUL_RETAINER: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetInCombatWithDamage,
        Requirement::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Ghoul)),
    ],
);

/// "Only usable at long range. Strike: dodge, with an optional press." The
/// press this round only (TOM 19960521).
pub static BACKFLIP: CardDef = CardDef {
    name: "Backflip",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::RangeLong],
        &[Effect::Strike(StrikeKind::Dodge), Effect::PressThisRound],
    )],
    ..CARD
};

/// "[nec] Strike: hand strike at +1 damage. [NEC] As above, and the damage
/// from this strike cannot be prevented by cards requiring Fortitude
/// [for]." The +1 of the hand strike's kind (TOM 19960225); no Fortitude
/// prevention card, not even to cycle (LSJ 20050628).
pub static DEAD_HAND: CardDef = CardDef {
    name: "Dead Hand",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::FortitudeProofStrike,
            ],
        ),
    ],
    ..CARD
};

/// "A vampire can play only one Fear of the Void Below each combat. [obf]
/// Maneuver. [dai] Only usable before range is determined. This combat,
/// each round defaults to long range, and this vampire gets 1 optional
/// press each round, only usable to end combat. [DAI] As [dai] above, and
/// the opposing minion's controller discards 1 card at random each round
/// during normal strike resolution." (1 blood.) The range long at once
/// (LSJ 20100709); a range set by another effect wins (PIB 20120214).
pub static FEAR_OF_THE_VOID_BELOW: CardDef = CardDef {
    name: "Fear of the Void Below",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver])
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::LongRangeDefaultThisCombat,
                    Effect::EndPressEachRoundThisCombat,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::LongRangeDefaultThisCombat,
                    Effect::EndPressEachRoundThisCombat,
                    Effect::OpposingDiscardsAtRandomEachRound(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "[pro] Press. [PRO] Maneuver."
pub static GLEAM_OF_RED_EYES: CardDef = CardDef {
    name: "Gleam of Red Eyes",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "Grapple. Only usable at close range. [ser] Strike: hand strike, with 1
/// optional press, only usable to continue combat. [SER] As above, and if
/// another round of combat occurs, that round is at close range (skip the
/// determine range step for that round) and strikes that are not hand
/// strikes cannot be used that round (by either combatant)." (1 blood.)
/// The press this round only (TOM 19960521); a range set first wins (PIB
/// 20120214).
pub static GRASP_OF_THE_PYTHON: CardDef = CardDef {
    name: "Grasp of the Python",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::ContinuePressThisRound,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::ContinuePressThisRound,
                Effect::NextRoundClose,
                Effect::NextRoundOnlyHandStrikes,
            ],
        ),
    ],
    ..CARD
};

/// "[ser] Only usable if the opposing minion's strike inflicts aggravated
/// damage on this vampire. This vampire treats all aggravated damage from
/// that strike as normal damage. [dai] Prevent all aggravated damage from
/// the opposing minion's strike. [DAI] Burn 1 blood to be immune to
/// aggravated damage this round." [dai] needs damage to prevent (LSJ
/// 20001114); [DAI]'s burn an effect, needed, not reduced (ANK 20210226).
pub static IGNORE_THE_SEARING_FLAMES: CardDef = CardDef {
    name: "Ignore the Searing Flames",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeAggravatedDamagePending],
            &[Effect::StrikeAggravatedAsNormal],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeAggravatedDamagePending],
            &[Effect::PreventStrikeAggravated],
        ),
        combat(
            &[Window::CombatUntimed],
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
            &[Effect::BurnActorBlood(1), Effect::ImmuneAggravatedThisRound],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Immense Size each combat. [vic] The opposing minion cannot play grapple
/// cards (this includes cards named Immortal Grapple and Mighty Grapple)
/// this combat. [VIC] As above, with 1 optional press." Grapple cards print
/// "Grapple." (rules-qa 89.8); the press this round only (TOM 19960521).
pub static IMMENSE_SIZE: CardDef = CardDef {
    name: "Immense Size",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingBarredLabelThisCombat(Label::Grapple)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::OpposingBarredLabelThisCombat(Label::Grapple),
                    Effect::PressThisRound,
                ],
            )
        },
    ],
    ..CARD
};

/// "A vampire may play only one Leathery Hide each round. Prevent four
/// non-aggravated damage from the opposing minion's strike." Never
/// aggravated damage treated as normal (LSJ 20040812-2, PIB 20130327).
pub static LEATHERY_HIDE: CardDef = CardDef {
    name: "Leathery Hide",
    modes: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeNormalDamagePending],
            &[Effect::PreventStrike {
                n: 4,
                aggravated: false,
            }],
        )
    }],
    ..CARD
};

/// "[nec] Strike: put this card on the opposing minion. If the attached
/// minion is a mortal, they are burned. During the attached minion's
/// unlock phase, they take 1 unpreventable environmental damage. They can
/// burn this card as a +1 stealth action. [NEC] As above, and this strike
/// inflicts 1 damage on the opposing minion." (1 blood.) Put on only if the
/// strike lands (rules-qa 21.1, 47.1).
pub static MERCY_FOR_SETH: CardDef = CardDef {
    name: "Mercy for Seth",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                Effect::Layer(Modifier::HostBurnedIfMortal),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                Effect::Layer(Modifier::HostBurnedIfMortal),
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
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DamageHost(1)],
    }],
    ..CARD
};

const BLOOD_TO_WATER_WINDOWS: &[Window] =
    &[Window::CombatBeforeStrikes, Window::CombatBeforeResolution];

/// "Only usable at close range, before strike resolution. Not usable during
/// the first round of combat. [tha] If the opposing minion is an ally, he or
/// she is burned. Otherwise, the opposing vampire burns 3 blood. [THA]
/// Opposing vampire burns 5 blood." (2 blood.) After range is chosen, before
/// or after strikes (ANK 20200703, LSJ 20031008); a burn, no damage; [THA]
/// names a vampire, not offered against an ally.
pub static BLOOD_TO_WATER: CardDef = CardDef {
    name: "Blood to Water",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            BLOOD_TO_WATER_WINDOWS,
            &[
                Requirement::RangeClose,
                Requirement::NotFirstRound,
                Requirement::OpponentAlly,
            ],
            &[Effect::OpponentToTorporOrBurned],
        ),
        combat(
            BLOOD_TO_WATER_WINDOWS,
            &[
                Requirement::RangeClose,
                Requirement::NotFirstRound,
                Requirement::OpponentVampire,
            ],
            &[Effect::OpposingBurnsBlood(3)],
        ),
        combat(
            BLOOD_TO_WATER_WINDOWS,
            &[
                Requirement::RangeClose,
                Requirement::NotFirstRound,
                Requirement::OpponentVampire,
            ],
            &[Effect::OpposingBurnsBlood(5)],
        ),
    ],
    ..CARD
};

/// "Not usable on the first round of combat. [tha] Strike: hand strike at
/// +2 damage. [THA] Strike: hand strike at +4 damage." (1 blood.) The bonus
/// inherits the hand strike's properties (TOM 19960225).
pub static CAULDRON_OF_BLOOD: CardDef = CardDef {
    name: "Cauldron of Blood",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Hand { bonus: 4 })],
        ),
    ],
    ..CARD
};

/// "[tha] Strike: 2R damage, and this vampire can burn X blood to get +X
/// (ranged) damage. Not usable on the first round of combat. [THA] As above,
/// but for 4R + X ranged damage." (1 blood.) X chosen as it is played, an
/// effect no reduction reaches (rules-digest D1, D20).
pub static ELDRITCH_GLIMMER: CardDef = CardDef {
    name: "Eldritch Glimmer",
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::NotFirstRound, Requirement::ActorVampire],
                &[
                    Effect::Strike(StrikeKind::Damage {
                        n: 2,
                        ranged: true,
                        aggravated: false,
                    }),
                    Effect::ActorBurnsBloodX,
                    Effect::StrikePlusX,
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::NotFirstRound, Requirement::ActorVampire],
                &[
                    Effect::Strike(StrikeKind::Damage {
                        n: 4,
                        ranged: true,
                        aggravated: false,
                    }),
                    Effect::ActorBurnsBloodX,
                    Effect::StrikePlusX,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is chosen. [pot] This vampire gets +1 strength
/// for the remainder of the combat. [POT] As above, but with +2 strength."
/// (1 blood.)
pub static FISTS_OF_DEATH: CardDef = CardDef {
    name: "Fists of Death",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(2)],
        ),
    ],
    ..CARD
};

/// "Ammo. Only usable before resolution of a gun's strike. This gun inflicts
/// +2 damage each strike for the remainder of this combat. Not usable the
/// first time the gun is used in a given combat. No more than 1 ammo card
/// can be used on a gun card each combat." From the gun's second use (RTR
/// 19941109), after strikes are declared (RTR 19990105), on the striker's
/// own gun (LSJ 20020425); the +2 the gun's damage (TOM 19960225).
pub static GLASER_ROUNDS: CardDef = CardDef {
    name: "Glaser Rounds",
    modes: &[combat(
        &[Window::CombatBeforeResolution],
        &[
            Requirement::StrikingWithUnloadedGun,
            Requirement::StrikingWeaponUsedBefore,
        ],
        &[Effect::LoadGun(Ammo::DamageByRange { close: 2, long: 2 })],
    )],
    ..CARD
};

/// "[aus][for] Only usable when damage is successfully inflicted on this
/// vampire. Look at the opposing minion's controller's hand, and this
/// vampire gets an optional press this round. A vampire can play only one
/// Lessons in the Steel each round. [AUS][FOR] As above, and that Methuselah
/// discards a card of your choice." Damage landed this round, not dodged,
/// prevented or immune (rules-qa 116.44).
pub static LESSONS_IN_THE_STEEL: CardDef = CardDef {
    name: "Lessons in the Steel",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatUntimed],
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorDamagedThisRound,
                ],
                &[Effect::PeekOpponentControllersHand, Effect::PressThisRound],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatUntimed],
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorDamagedThisRound,
                ],
                &[
                    Effect::PeekOpponentControllersHand,
                    Effect::PressThisRound,
                    Effect::OpposingControllerDiscardsChosen,
                ],
            )
        },
    ],
    ..CARD
};

/// "[pre] Strike: ranged. Burn a retainer employed by the opposing minion
/// (usable at close range). [PRE] Play before range is determined. This
/// vampire burns 1 blood to burn a retainer employed by the opposing
/// minion." The retainer named with the play (rules-digest D1), burned through
/// a dodge (rulebook "Dodge"); [PRE]'s blood an effect no reduction reaches,
/// needed to play it (ANK 20210226).
pub static MASK_EMPATHY: CardDef = CardDef {
    name: "Mask Empathy",
    modes: &[
        ModeDef {
            target: OPPOSING_RETAINER,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[Effect::Strike(StrikeKind::RangedBurnEquipment)],
            )
        },
        ModeDef {
            target: OPPOSING_RETAINER,
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
                &[Effect::ActorBurnsBlood(1), Effect::BurnTargetCard],
            )
        },
    ],
    ..CARD
};

/// "A vampire may play only one Masque of Judas each combat. Only usable
/// against an ally or a younger vampire. [aus][obf] Maneuver with an
/// optional press. [AUS][OBF] Only usable before range is determined. The
/// opposing minion's controller discards 2 cards at random. Those cards are
/// not replaced until after combat." (1 blood.) The press this round only
/// (TOM 19960521).
pub static MASQUE_OF_JUDAS: CardDef = CardDef {
    name: "Masque of Judas",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatDetermineRange],
                &[MORTAL_FLESH],
                &[Effect::Maneuver, Effect::OptionalPress],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[MORTAL_FLESH],
                &[Effect::OpposingControllerDiscardsAtRandomHeld(2)],
            )
        },
    ],
    ..CARD
};

const DURGA_SYN_EQUIPMENT: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
        Requirement::TargetOnOpposingCombatant,
    ],
);

/// "[chi] Strike: steal equipment. [CHI] As above, with first strike." (2
/// blood.) Any equipment, none to steal not offered (RTR 19980928).
pub static BLESSING_OF_DURGA_SYN: CardDef = CardDef {
    name: "Blessing of Durga Syn",
    modes: &[
        ModeDef {
            target: DURGA_SYN_EQUIPMENT,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[Effect::Strike(StrikeKind::StealEquipment)],
            )
        },
        ModeDef {
            target: DURGA_SYN_EQUIPMENT,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::StealEquipment),
                    Effect::FirstStrike,
                ],
            )
        },
    ],
    ..CARD
};

/// "Not usable during the first round of combat. [qui] Damage from this
/// vampire's next hand or melee weapon strike is aggravated. [QUI] Damage
/// from this vampire's hand and melee weapon strikes is aggravated this
/// combat." (1 blood.) Before strike resolution, the current strike's (RTR
/// 19960112).
pub static BLOOD_AGONY: CardDef = CardDef {
    name: "Blood Agony",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[Requirement::NotFirstRound],
            &[Effect::AggravatedNextHandOrMeleeStrike],
        ),
        combat(
            &[Window::CombatUntimed],
            &[Requirement::NotFirstRound],
            &[
                Effect::AggravatedHandsThisCombat,
                Effect::AggravatedMeleeThisCombat,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable at long range. [qui] Strike: 2R unpreventable damage.
/// [QUI] Strike: 3R unpreventable damage." (1 blood.)
pub static BLOOD_SWEAT: CardDef = CardDef {
    name: "Blood Sweat",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Strike: dodge, with an optional press. [vis] Strike: combat
/// ends. Unlock both combatants. [VIS] Strike: combat ends. Unlock this
/// vampire." (1 blood.) The unlocks before combat ends, kept if the combat
/// goes on or another begins (RTR 19970630, RTR 20020501, LSJ 20030717);
/// the press this round only (TOM 19960521).
pub static BOND_WITH_THE_MOUNTAIN: CardDef = CardDef {
    name: "Bond with the Mountain",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge), Effect::PressThisRound],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: true }),
                Effect::UnlockOpponentWithCombatEnds,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: true })],
        ),
    ],
    ..CARD
};

/// "[qui] Strike: 1R damage. If the opposing minion is an ally, this strike
/// inflicts +1 damage. [QUI] As above, but for 2R damage."
pub static COAGULATE_BLOOD: CardDef = CardDef {
    name: "Coagulate Blood",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::StrikePlusVsAlly(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::StrikePlusVsAlly(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable when this vampire is being diablerized. Usable by a locked
/// vampire. Usable by a vampire in torpor. [ani] The diablerie is canceled
/// and the diablerist burns 1 blood. [ANI] Burn both the diablerist and
/// this vampire. (The diablerie is still considered successful.)" (1
/// blood.) Before the diablerie's steps, as Abandoning the Flesh (rules-qa
/// 122.1, 122.2; LSJ 20030616); [ANI]: the victim burned once, as the
/// diablerie, no blood hunt (LSJ 20011008).
pub static CRIMSON_FURY: CardDef = CardDef {
    name: "Crimson Fury",
    modes: &[
        mode_of(
            &[Window::VampireWouldBurn],
            Actor::BurningVampire,
            &[Requirement::BeingDiablerized, Requirement::MayBeLocked],
            &[Effect::CancelDiablerie {
                diablerist_burns: 1,
            }],
        ),
        mode_of(
            &[Window::VampireWouldBurn],
            Actor::BurningVampire,
            &[Requirement::BeingDiablerized, Requirement::MayBeLocked],
            &[Effect::BurnDiablerist],
        ),
    ],
    ..CARD
};

/// "A vampire can play only one Dagon's Call each combat. [qui] Strike:
/// hand strike, and the opposing minion takes 1 unpreventable environmental
/// damage during the press step each round this combat (only effective if
/// this strike was made at close range). [QUI] As above, and this hand
/// strike is at +1 damage." (1 blood.) Dodged, no press damage (LSJ
/// 20010612); none once the combat ends early (LSJ 20010312); Dam the
/// Heart's River on both (PIB 20150520); the +1 the hand strike's (TOM
/// 19960225).
pub static DAGONS_CALL: CardDef = CardDef {
    name: "Dagon's Call",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                    Effect::PressDamageIfClose {
                        n: 1,
                        each_round: true,
                        vampire_only: false,
                    },
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                    Effect::PressDamageIfClose {
                        n: 1,
                        each_round: true,
                        vampire_only: false,
                    },
                ],
            )
        },
    ],
    ..CARD
};

/// "[dom][for] Cancel an action card a younger vampire plays that requires
/// Presence [pre] as it is played. No cost is paid. Do not lock the acting
/// vampire; that vampire cannot attempt the same action again this turn.
/// [DOM][FOR] Cancel an action modifier or combat card a younger vampire
/// plays that requires Presence [pre] as it is played. No cost is paid."
/// Younger by capacity, a vampire only (rules-digest D30); the mode played
/// with [pre] (D29).
pub static DENIAL_OF_APHRODITES_FAVOR: CardDef = CardDef {
    name: "Denial of Aphrodite's Favor",
    lines: &[0, 1, 1],
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCard(CardFilter::ActionCard),
                Requirement::PlayedByYoungerVampire,
                Requirement::PlayedRequiresDiscipline("pre"),
            ],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::BarCanceledForActorThisTurn,
            ],
        ),
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedCardType(CardType::Combat),
                Requirement::PlayedByYoungerVampire,
                Requirement::PlayedRequiresDiscipline("pre"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardType(CardType::ActionModifier),
                Requirement::PlayedByYoungerVampire,
                Requirement::PlayedRequiresDiscipline("pre"),
            ],
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [qui] The opposing minion gets
/// -1 strength this combat. [QUI] The opposing minion gets -2 strength this
/// combat." (1 blood.)
pub static DISEASE: CardDef = CardDef {
    name: "Disease",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::OpposingStrengthMinus(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::OpposingStrengthMinus(2)],
        ),
    ],
    ..CARD
};

/// "Only usable at long range. Not usable the first round of combat. [qui]
/// Strike: 2R aggravated damage. [QUI] As above, and this vampire can burn
/// X blood and randomly discard X cards to inflict X additional
/// non-aggravated damage this strike." (1 blood.) X announced with the
/// strike, 0 allowed (LSJ 20030502), the discards replaced.
pub static ERUPTION_OF_VITAE: CardDef = CardDef {
    name: "Eruption of Vitae",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong, Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        ),
        ModeDef {
            terms: Some(Terms::XBloodWithinHand),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[
                    Requirement::RangeLong,
                    Requirement::NotFirstRound,
                    Requirement::ActorVampire,
                ],
                &[
                    Effect::Strike(StrikeKind::Damage {
                        n: 2,
                        ranged: true,
                        aggravated: true,
                    }),
                    Effect::ActorBurnsBloodX,
                    Effect::ActorDiscardsXAtRandom,
                    Effect::StrikePlusNormalX,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable at long range. [qui] Strike: 1R unpreventable damage.
/// [QUI] Strike: 2R unpreventable damage."
pub static EXUDING_BLOOD: CardDef = CardDef {
    name: "Exuding Blood",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
            ],
        ),
    ],
    ..CARD
};

/// "[chi] Strike: 2R damage; only usable at long range. [CHI] As above,
/// and prevent all damage from opponent's strikes for the remainder of this
/// round." (2 blood.) The prevention the striker's, though dodged.
pub static FAR_FATUUS: CardDef = CardDef {
    name: "Far Fatuus",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::PreventOpposingStrikesThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[qui] Strike: 1R damage. [QUI] Strike: ranged. Play a non-ranged
/// strike that requires Quietus [qui] from your hand and use that strike as
/// if it were ranged (if the chosen strike is a hand strike, the hand
/// strike's damage is not ranged and this strike is not a hand strike)."
/// The hand or melee weapon portion still only at close range (RTR
/// 20010711); [QUI] offered only with such a strike to play (rules-digest
/// D14).
pub static BLOOD_OF_THE_COBRA: CardDef = CardDef {
    name: "Blood of the Cobra",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        ModeDef {
            terms: Some(Terms::StrikeFromHand("qui")),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::CardEffect { ranged: true }),
                    Effect::PlayStrikeFromHandAsRanged("qui"),
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Imposing Phantasm each combat. [chi] This vampire gets +1 strength this
/// combat. After combat ends, if the opposing minion is ready, the opposing
/// minion gains blood or life equal to the amount they lost to damage this
/// combat. [CHI] As above, with 1 additional strike (limited) this round."
/// (1 blood.) Counted from the play (rules-qa 122.97's precedent), whoever
/// controls it then (ANK 20220525); lost to a Psyche! (rules-qa 65.1).
pub static IMPOSING_PHANTASM: CardDef = CardDef {
    name: "Imposing Phantasm",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::StrengthThisCombat(1),
                    Effect::OpposingRegainsLostAfterCombat,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::StrengthThisCombat(1),
                    Effect::OpposingRegainsLostAfterCombat,
                    Effect::AdditionalStrikes {
                        n: 1,
                        limited: true,
                    },
                ],
            )
        },
    ],
    ..CARD
};

/// "[for] Prevent all damage from the opposing minion's strike. If the
/// strike was made with a melee weapon, that weapon is destroyed. [FOR]
/// Play after range is determined and before strikes are chosen. If the
/// opposing minion inflicts damage with a hand strike this round (even if
/// the damage is prevented), he or she takes an equal amount of damage
/// during strike resolution as well." (2 blood.) Not with no strike damage
/// pending (LSJ 20001114); the damage back normal, environmental,
/// preventable (RTR 19970630, LSJ 19970801).
pub static KING_OF_THE_MOUNTAIN: CardDef = CardDef {
    name: "King of the Mountain",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeDamagePending],
            &[
                Effect::BurnOpposingMeleeWeaponIfItHit,
                Effect::PreventStrikeDamage,
            ],
        ),
        combat(
            &[Window::CombatBeforeStrikes],
            &[],
            &[Effect::ReflectsHandDamageThisRound],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [chi] Equip this vampire with
/// the first weapon you find in your library (working down from the top;
/// shuffle afterward; if the requirements are not met, it is burned). This
/// weapon does not contest any card in play. Do not pay the cost for this
/// weapon. At the end of this combat, burn the weapon if it is still in
/// play. [CHI] As above, but shuffle the equipment into your library at the
/// end of combat if it is still in play." (2 blood.) Paid with no weapon
/// found (TOM 19951212-1); requirements unmet, burned (RTR 20010711); not
/// canceled as played, no window (RTR 20001020); its fate wherever it is
/// (LSJ 20001019), a new combat queued or not (LSJ 20020313); an empty
/// library not searched (rules-qa 122.213).
pub static HORRID_REALITY: CardDef = CardDef {
    name: "Horrid Reality",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::LibraryAtLeast(1)],
            &[Effect::EquipFirstWeaponFound {
                shuffle_back: false,
            }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::LibraryAtLeast(1)],
            &[Effect::EquipFirstWeaponFound { shuffle_back: true }],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [chi] Combat ends. Move the
/// bottom card from your crypt to your ready region. That minion does not
/// contest any other minions or titles in play. That vampire gains blood
/// equal to half their capacity rounded down. That vampire and the opposing
/// minion enter combat. Remove that minion from the game at the end of
/// combat (if they are still in play). [CHI] As above, but that vampire
/// gains blood equal to their capacity." (2 blood.) Not with an empty crypt
/// (RTR 20000501, LSJ 20070411-2) nor another combat queued (RTR 20020501);
/// no Psyche! between the two (LSJ 19971003).
pub static ILLUSIONS_OF_THE_KINDRED: CardDef = CardDef {
    name: "Illusions of the Kindred",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::CryptNotEmpty, Requirement::NoCombatQueued],
            &[Effect::IllusionaryCombat { full: false }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::CryptNotEmpty, Requirement::NoCombatQueued],
            &[Effect::IllusionaryCombat { full: true }],
        ),
    ],
    ..CARD
};

/// "[pro] This vampire treats all aggravated damage from the opposing
/// minion's strike as normal damage. [PRO] Prevent all aggravated damage from
/// the opposing minion's strike." Both with the strike's aggravated damage
/// pending (LSJ 20010818, LSJ 20001114); [pro]'s points still aggravated for
/// prevention (RTR 20111202, PIB 20130327).
pub static ADAPTABILITY: CardDef = CardDef {
    name: "Adaptability",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeAggravatedDamagePending],
            &[Effect::StrikeAggravatedAsNormal],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeAggravatedDamagePending],
            &[Effect::PreventStrikeAggravated],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: dodge. [OBT] As above, with 1 additional strike (limited)."
pub static ARMS_OF_THE_ABYSS: CardDef = CardDef {
    name: "Arms of the Abyss",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[pro] Strike: 3 aggravated damage if at close range or 1R aggravated
/// damage if at long range. The same amount of aggravated damage is
/// inflicted on this striking minion and on all retainers employed by either
/// combatant. [PRO] As above, but this striking minion takes no damage from
/// this card, although his or her retainers still do." (4 blood.) Each level
/// split by the range, set before strikes; the striker's damage
/// environmental, through a dodge (LSJ 19970801, as Burst of Sunlight); the
/// retainers' through a dodge (rules-qa 126.12).
pub static BODY_OF_SUN: CardDef = CardDef {
    name: "Body of Sun",
    lines: &[0, 0, 1, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: false,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 3,
                    close_only: false,
                    aggravated: true,
                },
                Effect::RetainerDamageWithStrike {
                    n: 3,
                    aggravated: true,
                    own: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::StrikeSelfDamage {
                    n: 1,
                    close_only: false,
                    aggravated: true,
                },
                Effect::RetainerDamageWithStrike {
                    n: 1,
                    aggravated: true,
                    own: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: false,
                    aggravated: true,
                }),
                Effect::RetainerDamageWithStrike {
                    n: 3,
                    aggravated: true,
                    own: true,
                },
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: true,
                }),
                Effect::RetainerDamageWithStrike {
                    n: 1,
                    aggravated: true,
                    own: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: steal 1 blood from the opposing ally. Only usable during
/// combat with an ally. [OBT] Strike: steal 1 blood from the opposing
/// minion." An ally's life taken as blood (rules-qa 73.5); against a vampire
/// with no blood too (RTR 20010711).
pub static CALL_THE_LAMPREY: CardDef = CardDef {
    name: "Call the Lamprey",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentAlly],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: false,
            })],
        ),
    ],
    ..CARD
};

/// "Strike: hand strike or use a melee weapon strike. This strike is at +1
/// damage." Split in two, the hand strike or a melee weapon of this
/// vampire's; the +1 the strike's kind (RTR 19960221, RTR 19970630, TOM
/// 19960225).
pub static CHANNELING_THE_BEAST: CardDef = CardDef {
    name: "Channeling the Beast",
    lines: &[0, 0],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(1)],
            )
        },
    ],
    ..CARD
};

/// "[obf] Press. [OBF] Strike: dodge."
pub static FADE_FROM_VIEW: CardDef = CardDef {
    name: "Fade from View",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
    ],
    ..CARD
};

/// "[vic] Strike: 1 damage and put this card on the opposing minion. The
/// attached minion gets -1 stealth. The attached minion can burn this card
/// as a +1 stealth action. [VIC] As above, but the attached minion minion
/// gets -2 stealth." On if prevented, not if dodged (LSJ 19990106-2); the
/// burn action under the penalty too (LSJ 19970224); no cost, so an ally
/// may burn it.
pub static FLESHCRAFT: CardDef = CardDef {
    name: "Fleshcraft",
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
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                stealth_on_bearer(-1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                stealth_on_bearer(-2),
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

/// "Only usable at close range before strikes are chosen. A vampire can
/// play only one Blood of Acid each round. [vic] During each strike
/// resolution this round, the opposing minion takes environmental damage
/// equal to the amount of damage they successfully inflict on this vampire.
/// [VIC] As above, but the damage is aggravated." (2 blood.) The opposing
/// strikes' damage left after their preventions (environmental damage not
/// counted: RTR 19970630; nor a retainer's, rules-qa 121.133), then its own
/// prevention, all of it landing at once (ANK 20170427, LSJ 20040805, ANK
/// 20200517-2), torpor or not (PIB 20150426).
pub static BLOOD_OF_ACID: CardDef = CardDef {
    name: "Blood of Acid",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeStrikes],
                &[Requirement::RangeClose],
                &[Effect::ReflectsLandedStrikeDamageThisRound { aggravated: false }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeStrikes],
                &[Requirement::RangeClose],
                &[Effect::ReflectsLandedStrikeDamageThisRound { aggravated: true }],
            )
        },
    ],
    ..CARD
};

/// "[vic] Only usable in combat with an ally. Strike: combat ends. [VIC]
/// Only usable before range is determined. This round, this vampire is
/// immune to non-aggravated damage, cannot strike and gets 1 optional press,
/// only usable to end combat." Immune: none inflicted, unpreventable too
/// (LSJ 20010627); no strike's maneuver (LSJ 20001126), additional strikes
/// gained uselessly (LSJ 19970814-2); the press this round (TOM 19960521).
pub static BLOODFORM: CardDef = CardDef {
    name: "Bloodform",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpponentAlly],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::ActorNoStrikeThisRound,
                Effect::ActorLasting(Lasting::ImmuneNonAggravated, Expiry::Round),
                Effect::EndPressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is chosen. [pot] This vampire gets +1 strength
/// for the remainder of combat. [POT] As above, but increase strength by 1
/// each round for the remainder of combat (e.g., this vampire will get +2
/// strength on the next round)." (1 blood.)
pub static FIRE_IN_THE_BLOOD: CardDef = CardDef {
    name: "Fire in the Blood",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthGrowingThisCombat(1)],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: hand strike or use a melee weapon strike. This strike is
/// at +2 damage. Not usable first round of combat. [POT] Strike: hand or use
/// a melee weapon strike. This strike is at +3 damage. Not usable first
/// round of combat." As Pushing the Limit's (RTR 19960221, RTR 19970630, TOM
/// 19960225).
pub static GROWING_FURY: CardDef = CardDef {
    name: "Growing Fury",
    lines: &[0, 0, 1, 1],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[
                    Requirement::NotFirstRound,
                    Requirement::ActorMayUseEquipment,
                ],
                &[Effect::WeaponStrikePlus(2)],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Hand { bonus: 3 })],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[
                    Requirement::NotFirstRound,
                    Requirement::ActorMayUseEquipment,
                ],
                &[Effect::WeaponStrikePlus(3)],
            )
        },
    ],
    ..CARD
};

/// "[tha] Choose a weapon possessed by the opposing minion. Strike: ranged;
/// X damage, where X is the amount of damage the chosen weapon would
/// inflict as a strike. [THA] As above, with +1R damage." X its regular
/// strike's against a generic opponent, strength 1 (RTR 19980623, LSJ
/// 20020702), of the weapon named as it is played (LSJ 19970224), never
/// aggravated, the weapon not used (LSJ 20010806-1).
pub static MACHINE_BLITZ: CardDef = CardDef {
    name: "Machine Blitz",
    modes: &[
        ModeDef {
            target: OPPOSING_WEAPON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpposingWeapon],
                &[Effect::Strike(StrikeKind::ChosenWeaponDamage { plus: 0 })],
            )
        },
        ModeDef {
            target: OPPOSING_WEAPON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpposingWeapon],
                &[Effect::Strike(StrikeKind::ChosenWeaponDamage { plus: 1 })],
            )
        },
    ],
    ..CARD
};

/// "Strike: combat ends. Only usable if this vampire has more blood than the
/// opposing vampire. Opposing vampire gains 1 blood (even at long range)."
/// (2 blood.) The blood compared as played, before its cost (LSJ
/// 20000821); gained after combat (RTR 19970630), not if dodged, nor if
/// the combat continues or a new one begins (RTR 20020501).
pub static MERCY_FOR_THE_WEAK: CardDef = CardDef {
    name: "Mercy for the Weak",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[
            Requirement::OpponentVampire,
            Requirement::ActorMoreBloodThanOpponent,
        ],
        &[
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            Effect::OpposingGainsBloodAfterCombat(1),
        ],
    )],
    ..CARD
};

/// "[tha] Press, only usable to end combat. [THA] Maneuver."
pub static MOVEMENT_OF_THE_MIND: CardDef = CardDef {
    name: "Movement of the Mind",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "[ser] Strike: combat ends. This vampire unlocks and goes into torpor;
/// put this card on the vampire. This vampire cannot attempt a leave torpor
/// action. Burn this card if the vampire leaves torpor. [SER] As above, but
/// this vampire may attempt a leave torpor action." The unlock with the
/// strike, kept if the combat goes on; the torpor and the card after
/// combat, lost then (RTR 19970630, RTR 20020501, LSJ 20020505); no leave
/// torpor action, a card's included, a rescue allowed (LSJ 19980126).
pub static MUMMIFY: CardDef = CardDef {
    name: "Mummify",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: true }),
                Effect::ActorToTorporAfterCombat,
                Effect::PutOnActorAfterCombat,
                Effect::Layer(Modifier::HostNoLeaveTorporAction),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: true }),
                Effect::ActorToTorporAfterCombat,
                Effect::PutOnActorAfterCombat,
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostLeavesTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};
