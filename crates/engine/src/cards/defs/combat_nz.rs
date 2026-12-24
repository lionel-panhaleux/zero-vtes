//! Card definitions: `combat_nz` shard.

use super::*;

/// "Only usable before range is determined. [pot] This vampire gets a
/// strength of 2 this combat. [POT] … strength of 3 this combat."
pub static TORN_SIGNPOST: CardDef = CardDef {
    name: "Torn Signpost",
    modes: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Combatant,
            &[],
            &[Effect::SetStrength(2)],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::Combatant,
            &[],
            &[Effect::SetStrength(3)],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: hand strike at +2 damage. [POT] Strike: hand strike at
/// +3 damage."
pub static ROUNDHOUSE: CardDef = CardDef {
    name: "Roundhouse",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 3 })],
        ),
    ],
    ..CARD
};

/// "[tha] Strike, ranged: steal 1 blood or life (becoming blood). [THA]
/// … steal 2 blood or life."
pub static THEFT_OF_VITAE: CardDef = CardDef {
    name: "Theft of Vitae",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: true,
            })],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 2,
                ranged: true,
            })],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: dodge. [CEL] Additional strike (limited)."
pub static SIDE_STRIKE: CardDef = CardDef {
    name: "Side Strike",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        mode_of(
            &[Window::CombatAdditionalStrike],
            Actor::Combatant,
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
    ],
    ..CARD
};

/// "A vampire can play only one Soak each round. [for] Prevent 2
/// non-aggravated damage. [FOR] Prevent 4 non-aggravated damage."
pub static SOAK: CardDef = CardDef {
    name: "Soak",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Combatant,
                &[Requirement::NonAggravatedDamagePending],
                &[Effect::PreventNonAggravated(2)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Combatant,
                &[Requirement::NonAggravatedDamagePending],
                &[Effect::PreventNonAggravated(4)],
            )
        },
    ],
    ..CARD
};

/// "Only usable at the end of a round of combat. Not usable by a vampire
/// being burned or going to torpor. A vampire can play only one Taste of
/// Vitae each round. This vampire gains blood equal to the amount of blood
/// lost by the opposing vampire to damage this round."
pub static TASTE_OF_VITAE: CardDef = CardDef {
    name: "Taste of Vitae",
    modes: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..mode_of(
            &[Window::CombatEndOfRound],
            Actor::Combatant,
            &[
                Requirement::ActorVampire,
                Requirement::OpponentVampire,
                Requirement::ActorReady,
            ],
            &[Effect::GainBloodLostByOpponent],
        )
    }],
    ..CARD
};

/// "[aus] Press, only usable to continue combat. If another round of combat
/// occurs, this vampire gets 1 optional maneuver that round. [AUS] Only
/// usable if both combatants are still ready and combat would end.
/// Instead, start a new round." (1 blood.)
pub static TELEPATHIC_TRACKING: CardDef = CardDef {
    name: "Telepathic Tracking",
    modes: &[
        mode_of(
            &[Window::CombatPress],
            Actor::Combatant,
            &[Requirement::NoContinuePress],
            &[Effect::Press, Effect::NextRoundManeuver],
        ),
        mode_of(
            &[Window::CombatWouldEnd],
            Actor::Combatant,
            &[
                Requirement::BothCombatantsReady,
                Requirement::CombatWouldEnd,
            ],
            &[Effect::NewRound],
        ),
    ],
    ..CARD
};

/// "[cel] Maneuver. [CEL] Additional strike (limited)."
pub static PURSUIT: CardDef = CardDef {
    name: "Pursuit",
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
    ],
    ..CARD
};

/// "Not usable during the first round. [tha] Strike: 1R aggravated damage.
/// [THA] Strike: 2R aggravated damage."
pub static WALK_OF_FLAME: CardDef = CardDef {
    name: "Walk of Flame",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "A vampire can play only one Quickness each round. [cel] Additional
/// strike (limited). [CEL] Additional strike that does not count against
/// the limit."
pub static QUICKNESS: CardDef = CardDef {
    name: "Quickness",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[],
                &[Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatAdditionalStrike],
                &[],
                &[Effect::AdditionalStrikes {
                    n: 1,
                    limited: false,
                }],
            )
        },
    ],
    ..CARD
};

/// "A vampire can play only one Rego Motum each round. [tha] Prevent 2
/// damage from the opposing minion's strike. [THA] Prevent 4 damage from
/// the opposing minion's strike." (1 blood.)
pub static REGO_MOTUM: CardDef = CardDef {
    name: "Rego Motum",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatDamagePrevention],
                &[Requirement::StrikeDamagePending],
                &[Effect::PreventStrike {
                    n: 2,
                    aggravated: true,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatDamagePrevention],
                &[Requirement::StrikeDamagePending],
                &[Effect::PreventStrike {
                    n: 4,
                    aggravated: true,
                }],
            )
        },
    ],
    ..CARD
};

/// "[tha] Strike: 1R damage. This damage cannot be prevented by cards
/// requiring Fortitude [for]. The opposing vampire's strikes with weapons
/// inflict no damage this round. [THA] As above, but for 2R damage." The
/// weapons are nullified as it resolves (ANK 20170519).
pub static SOUL_BURN: CardDef = CardDef {
    name: "Soul Burn",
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
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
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
                Effect::FortitudeProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
    ],
    ..CARD
};

/// "[for] Prevent 1 damage. [FOR] Burn 1 blood to prevent all damage from
/// the opposing minion's strikes this round." The blood is the effect's,
/// not a cost (ANK 20210226): the card is not playable without it, nor
/// with no damage to prevent (LSJ 20001114).
pub static ROLLING_WITH_THE_PUNCHES: CardDef = CardDef {
    name: "Rolling with the Punches",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[],
            &[Effect::Prevent(1)],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[
                Requirement::ActorBloodAtLeast(1),
                Requirement::StrikeDamagePending,
            ],
            &[
                Effect::BurnActorBlood(1),
                Effect::PreventOpposingStrikesThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[pro] Strike: hand strike, aggravated. [PRO] Strike: hand strike at +1
/// damage and put this card on the opposing minion. During their unlock
/// phase, the attached minion burns 1 blood or life. Minions can burn this
/// card as a +1 stealth action." (Tzimisce.) The card goes on as the strike
/// lands; an ally at no life is burned.
pub static SCULPT_THE_FLESH: CardDef = CardDef {
    name: "Sculpt the Flesh",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::AggravatedStrike,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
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
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..CARD
};

/// "[obl] Strike: put this card on the opposing minion with 2 counters. The
/// attached minion burns 1 counter from this card instead of unlocking as
/// normal. If this card has no counters, burn it. [OBL] Strike: send the
/// opposing vampire to torpor or burn the opposing ally." The [OBL] vampire
/// is wounded (LSJ 20090622-2).
pub static TOUCH_OF_OBLIVION: CardDef = CardDef {
    name: "Touch of Oblivion",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::PutOnOpponentOnHit {
                    counters: 2,
                    only_one: false,
                },
                Effect::Layer(Modifier::CounterInsteadOfUnlock),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::TorporOrBurn)],
        ),
    ],
    ..CARD
};

/// "[obl] Strike: combat ends. [OBL] Strike: combat ends. After combat
/// ends, put this card on this vampire. This vampire can burn this card to
/// get +1 stealth." Not if the combat continues or a new one begins (RTR
/// 20020501, LSJ 19980109).
pub static PASS_THROUGH_SHADOW: CardDef = CardDef {
    name: "Pass Through Shadow",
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
                Effect::PutOnActorAfterCombat,
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[Requirement::ActorActing, Requirement::StealthNeeded],
        &[Effect::BurnSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "[pot] Strike: hand strike at +2 damage. [POT] As above, with 1 optional
/// maneuver, only usable to get to close range." (1 blood.) Played at the
/// maneuver, it commits the round's initial strike (window review; LSJ
/// 20021028: not while the strike cannot be used). [POT] only then: at the
/// strike it would be [pot] for 1 blood (rules-qa 48.4).
pub static SLAM: CardDef = CardDef {
    name: "Slam",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 2 })],
        ),
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToClose],
            &[Effect::CommittedStrike(StrikeKind::Hand { bonus: 2 })],
        ),
    ],
    ..CARD
};

/// "A vampire can play only one Pack Alpha each round. [ani] Only usable
/// before range is determined. Employ an animal retainer from your hand
/// (requirements and cost apply as normal). [ANI] Burn an animal retainer
/// employed by this vampire to put this card on this vampire. This minion
/// gets +1 strength. A minion can have only one Pack Alpha." The retainer
/// is named as the card is played (LSJ 20100130); not an action, so an
/// employ action's riders do not apply (LSJ 20090115-1).
pub static PACK_ALPHA: CardDef = CardDef {
    name: "Pack Alpha",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            terms: Some(Terms::EmployFromHand(CardFilter::HasLabel(Label::Animal))),
            ..combat(&[Window::CombatBeforeRange], &[], &[Effect::EmployNamed])
        },
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                    Requirement::TargetOnActor,
                ],
            ),
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatUntimed],
                Actor::Combatant,
                &[Requirement::ActorWithout(Holding::Named("Pack Alpha"))],
                &[
                    Effect::BurnTargetCard,
                    Effect::PutOnActor,
                    Effect::Layer(Modifier::Bearer {
                        stat: Stat::Strength,
                        n: 1,
                        during: &[],
                        who: Bearer::Any,
                    }),
                ],
            )
        },
    ],
    ..CARD
};

/// "[ani] Strike: dodge. [ANI] As above, with 1 additional ranged strike:
/// burn weapon." The superior version needs a weapon to burn; its
/// additional strike burns one of the opposing minion's weapons, at any
/// range, unless dodged.
pub static VORACIOUS_VERMIN: CardDef = CardDef {
    name: "Voracious Vermin",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::OpposingWeapon],
            &[
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikeOnly {
                    kind: StrikeKind::BurnWeapon,
                    limited: false,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round. Put this
/// card with 5 counters on it on this minion; it becomes a melee weapon
/// equipment that can strike: strength+1 damage. For each damage inflicted
/// by this strike (even if prevented), burn 1 counter from this card. Burn
/// this card if it has no counters. A minion can have only one Weighted
/// Walking Stick." Damage not inflicted (Blood Rage) burns no counter (LSJ
/// 20100519); full damage while any counter is left (ANK 20201229-2).
pub static WEIGHTED_WALKING_STICK: CardDef = CardDef {
    name: "Weighted Walking Stick",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[
            Requirement::FirstRound,
            Requirement::ActorWithout(Holding::Named("Weighted Walking Stick")),
        ],
        &[
            Effect::PutOnActor,
            Effect::EnterWithCounters(5),
            Effect::BecomesWeapon,
        ],
    )],
    abilities: &[weapon_strike(
        &[],
        &[
            Effect::Strike(StrikeKind::Melee {
                bonus: 1,
                aggravated: false,
            }),
            Effect::CountersPerDamage,
        ],
    )],
    ..CARD
};

/// "[obf] Only usable at long range. Strike: combat ends. [OBF] Strike:
/// combat ends." (1 blood.)
pub static NO_TRACE: CardDef = CardDef {
    name: "No Trace",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "[obl] Additional strike (limited). [OBL] Maneuver."
pub static SHADOW_SHIFT: CardDef = CardDef {
    name: "Shadow Shift",
    modes: &[
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "[pro] Damage from this vampire's hand strikes is aggravated this round.
/// [PRO] Press." (1 blood.) Played after both strikes are chosen, it still
/// reaches this round's strike, not once it has resolved (RTR 19960112).
pub static WOLF_CLAWS: CardDef = CardDef {
    name: "Wolf Claws",
    modes: &[
        combat(&[Window::CombatUntimed], &[], &[Effect::AggravatedHands]),
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
    ],
    ..CARD
};

/// "[tha] Strike: dodge. [THA] As above, with 1 additional strike: dodge
/// (limited)."
pub static WIND_DANCE: CardDef = CardDef {
    name: "Wind Dance",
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
                Effect::AdditionalStrikeOnly {
                    kind: StrikeKind::Dodge,
                    limited: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Frenzy. Only usable before range is determined. [ani] Only usable during
/// the first round. This combat, the opposing minion cannot maneuver to close
/// range, press to continue combat or use equipment. [ANI] This combat, combat
/// cards cost the opposing vampire +1 blood. A vampire can play only one
/// Terror Frenzy at superior each combat." (1 blood.) Played on the opposing
/// minion, whom it affects (LSJ 20051113, ANK 20220409); the surcharge reaches
/// cards played at the end of a round (ANK 20191221).
pub static TERROR_FRENZY: CardDef = CardDef {
    name: "Terror Frenzy",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[
                Effect::Frenzy,
                Effect::OpposingRestraint { equipment: true },
            ],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::Frenzy, Effect::OpposingCombatCardsCost(1)],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round. [for]
/// This combat, this vampire can prevent 1 damage each round. This combat,
/// frenzy cards cannot be used on this vampire; cancel the effects of
/// frenzy cards that have already been used on this vampire this combat.
/// [FOR] As above, but this vampire can prevent 2 damage each round."
/// (Salubri; 1 blood.)
pub static TRANQUILITY_SHIELD: CardDef = CardDef {
    name: "Tranquility Shield",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::PreventEachRound(1), Effect::FrenzyShield],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::PreventEachRound(2), Effect::FrenzyShield],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round. A
/// vampire can play only one Weather Control each combat. [tha] Both
/// combatants and each retainer on them take 1 unpreventable environmental
/// damage before range is determined each round this combat. [THA] As
/// above, but the amount of damage inflicted is increased by 1 in each
/// subsequent round." Dealt as the before-range step ends, after both
/// minions' before-range effects (ANK 20170930), even if the combat ends
/// then (LSJ 19971110, ANK 20190725).
pub static WEATHER_CONTROL: CardDef = CardDef {
    name: "Weather Control",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound],
                &[Effect::WeatherDamage { escalate: false }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::FirstRound],
                &[Effect::WeatherDamage { escalate: true }],
            )
        },
    ],
    ..CARD
};

/// "Frenzy. Only usable before range is determined. A vampire can play only
/// one Rage of Apedemak each combat. [ani] or [pot] This combat, you get +1
/// hand size and this vampire's hand strikes inflict +1 damage. [ANI] or
/// [POT] As above, but this vampire's hand strikes inflict +2 damage."
/// (Path of Caine.) The excess discarded as the combat ends (spec §1.6.3).
pub static RAGE_OF_APEDEMAK: CardDef = CardDef {
    name: "Rage of Apedemak",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::HandSizeThisCombat(1),
                    Effect::HandStrikeDamageThisCombat(1),
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::HandSizeThisCombat(1),
                    Effect::HandStrikeDamageThisCombat(2),
                ],
            )
        },
    ],
    ..CARD
};

/// "[pot] or [tha] Strike: hand strike at +2 damage. [POT] or [THA] As
/// above, and damage from this strike cannot be prevented by cards
/// requiring Fortitude [for]." (Path of Caine.) Not even for cycling (LSJ
/// 20050628).
pub static SOULGRINDER: CardDef = CardDef {
    name: "Soulgrinder",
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
                Effect::FortitudeProofStrike,
            ],
        ),
    ],
    ..CARD
};

/// "A vampire can have only one Wall of Filth": not played by one that has
/// one (spec §1.1.3).
const WALL_OF_FILTH_ONE: &[Requirement] =
    &[Requirement::ActorWithout(Holding::Named("Wall of Filth"))];

/// "Only usable before range is determined. [pro] or [tha] Put this card on
/// this vampire. This vampire can burn this card to prevent 2
/// non-aggravated damage in combat. A vampire can have only one Wall of
/// Filth. [PRO] or [THA] As above, but to prevent 2 damage in combat."
/// (Path of Caine.) All of fewer points (RTR 20041202); the unused points
/// lost (ANK 20200318).
pub static WALL_OF_FILTH: CardDef = CardDef {
    name: "Wall of Filth",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            WALL_OF_FILTH_ONE,
            &[Effect::PutOnActorNow],
        ),
        combat(
            &[Window::CombatBeforeRange],
            WALL_OF_FILTH_ONE,
            &[Effect::PutOnActorNow],
        ),
    ],
    abilities: &[
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[
                Requirement::BasicVersion,
                Requirement::NonAggravatedDamagePending,
            ],
            &[Effect::BurnSelf, Effect::PreventNonAggravated(2)],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[Requirement::SuperiorVersion, Requirement::DamagePending],
            &[Effect::BurnSelf, Effect::Prevent(2)],
        ),
    ],
    ..CARD
};

/// "Aim. Only usable as this minion chooses a strike. A minion can play only
/// one aim each strike. If any damage from this strike is successfully
/// inflicted on the opposing minion, they take +2 damage from this strike,
/// and they cannot press this round. They can discard two combat cards to
/// cancel this card as it is played." The strike chosen after it, a
/// committed one included while it can still be used (LSJ 20080409);
/// of the strike's kind (RTR 19970630); deferred until base strike damage
/// survives prevention (LSJ 20070930, LSJ 20090709); no effect on a strike
/// dealing none (RTR 19960221); canceled, its cost paid (PIB 20121031).
pub static TARGET_VITALS: CardDef = CardDef {
    name: "Target Vitals",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::NoAimYet],
        &[
            Effect::AimExtraDamage {
                n: 2,
                no_press: true,
            },
            Effect::CancelableByDiscardingCombat(2),
        ],
    )],
    ..CARD
};

/// "[for] Prevent 1 damage. [FOR] Maneuver, and this vampire can prevent 1
/// damage later this round." The later prevention any time damage is
/// pending on it this round.
pub static UNFLINCHING_PERSISTENCE: CardDef = CardDef {
    name: "Unflinching Persistence",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        combat(
            &[Window::CombatDetermineRange],
            &[],
            &[Effect::Maneuver, Effect::PreventThisRound(1)],
        ),
    ],
    ..CARD
};

/// "[pro] Maneuver. [PRO] As above, and once this round, this vampire may
/// burn 1 blood for an additional maneuver."
pub static QUICK_MELD: CardDef = CardDef {
    name: "Quick Meld",
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatDetermineRange],
            &[],
            &[Effect::Maneuver, Effect::ManeuverForBlood(1)],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined during the first round of
/// combat. Put this card in play with 3 counters. Each time a card is
/// played this combat, reset the number of counters on this card to 3.
/// During the press step of each round this combat, this Trap automatically
/// burns 1 counter from itself to provide 1 press to continue combat
/// (either combatant can press to end combat). Burn this card at the end of
/// combat." Any card played in the combat, by anyone, resets it.
pub static TRAP: CardDef = CardDef {
    name: "Trap",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[Requirement::FirstRound],
        &[Effect::TrapPresses],
    )],
    ..CARD
};

const STREET_CRED_TARGET: Option<TargetSpec> = Some(TargetSpec {
    kind: TargetKind::Uncontrolled,
    filter: &[Requirement::Younger],
});

/// "Only usable at the end of a round of combat in which this vampire
/// successfully inflicted more damage than the opposing minion. [pot] Move
/// 1 blood from the blood bank to a younger vampire in your uncontrolled
/// region. A vampire can play only 1 Street Cred each turn. [POT] As
/// above, but move 2 blood." Damage from its strikes, as Disarm reads it.
pub static STREET_CRED: CardDef = CardDef {
    name: "Street Cred",
    modes: &[
        ModeDef {
            target: STREET_CRED_TARGET,
            limit: Some(Limit::PerTurn),
            ..combat(
                &[Window::CombatEndOfRound],
                &[Requirement::InflictedMoreThisRound],
                &[Effect::BloodToUncontrolledTarget(1)],
            )
        },
        ModeDef {
            target: STREET_CRED_TARGET,
            limit: Some(Limit::PerTurn),
            ..combat(
                &[Window::CombatEndOfRound],
                &[Requirement::InflictedMoreThisRound],
                &[Effect::BloodToUncontrolledTarget(2)],
            )
        },
    ],
    ..CARD
};

/// "[aus] Strike: 1R damage. Any effect which would make damage from this
/// strike aggravated leaves the damage normal instead. If this striking
/// vampire is Black Hand, the damage from this strike is unpreventable.
/// [AUS] As above, but for 2R damage." Normal at its source: Rötschreck
/// has nothing to answer, Dawn Operation leaves it normal; Black Hand read
/// as the strike resolves.
pub static PSYCHIC_ASSAULT: CardDef = CardDef {
    name: "Psychic Assault",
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
                Effect::NeverAggravatedStrike,
                Effect::UnpreventableIfBlackHand,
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
                Effect::NeverAggravatedStrike,
                Effect::UnpreventableIfBlackHand,
            ],
        ),
    ],
    ..CARD
};

/// "[pre] Strike: dodge. [PRE] Strike: combat ends."
pub static STAREDOWN: CardDef = CardDef {
    name: "Staredown",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: dodge. [CEL] Strike: this vampire burns 1 blood to end
/// combat." The blood burned as the strike is chosen, not offered without
/// it (ANK 20200703-2).
pub static PRETERNATURAL_EVASION: CardDef = CardDef {
    name: "Preternatural Evasion",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
            &[
                Effect::BurnActorBlood(1),
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Additional strike (limited). [CEL] Strike: combat ends. If this
/// vampire was blocked while performing an action, the action continues as
/// if unblocked." (2 blood.) The continuation mandatory and free, as the
/// after-combat window closes; not after a combat the action's resolution
/// began (RTR 19970630), lost if the combat continues (RTR 20020501);
/// modifiers, reactions and declines stand (ANK 20190116).
pub static TORRENT: CardDef = CardDef {
    name: "Torrent",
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
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[]),
            ],
        ),
    ],
    ..CARD
};

/// "Before range is determined, put this card on this minion. This card
/// represents an equipment card and doesn't count as a combat card while
/// in play. This equipment is a weapon, gun. Ammo cards cannot be used with
/// this gun. It does 1R damage each strike, with an optional maneuver each
/// combat. Bearer takes 1 damage during strike resolution when striking
/// with this gun, but only once each combat. This card is kept as normal
/// equipment and is not discarded after combat." The bearer's damage
/// environmental (LSJ 19970801), none if the strike never resolves (LSJ
/// 20100310); its maneuver commits the strike (LSJ 20021028).
pub static ZIP_GUN: CardDef = CardDef {
    name: "Zip Gun",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[],
        &[
            Effect::PutOnActor,
            Effect::BecomesWeapon,
            Effect::BecomesGun,
            Effect::NoAmmo,
        ],
    )],
    abilities: &[
        weapon_strike(
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::BearerDamageOncePerCombat(1),
            ],
        ),
        GUN_MANEUVER,
    ],
    ..CARD
};

/// "[cel] Press. [CEL] Only usable if both combatants are still ready and
/// combat is about to end. Queue a combat with the opposing minion. (Not
/// usable if there is already a combat queued. This can interrupt the
/// resolution of an effect that ends a combat.)" The new combat begins as
/// this one ends, still part of the action (LSJ 20021213); this combat's
/// after-combat effects are lost, unlocks aside (LSJ 19980109, RTR
/// 20020501); no "would end" replacement after it (ANK 20191219); cards
/// replaced after combat are replaced before the new one (LSJ 20001122).
pub static PSYCHE: CardDef = CardDef {
    name: "Psyche!",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatWouldEnd],
            &[
                Requirement::BothCombatantsReady,
                Requirement::CombatWouldEnd,
                Requirement::NoCombatQueued,
            ],
            &[Effect::QueueCombatWithOpponent],
        ),
    ],
    ..CARD
};

/// "Only usable at long range. [pot] Strike: 3R damage. [POT] As above,
/// with an optional press." The press usable this round only (TOM
/// 19960521).
pub static THROWN_SEWER_LID: CardDef = CardDef {
    name: "Thrown Sewer Lid",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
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
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// Spiritual Guidance's and Reality Mirror's windows: every combat step a
/// combat card is played in, not another card's as-played window (owner,
/// 2026-11-17: rules-qa 122.215).
const ASH_PLAY_WINDOWS: &[Window] = &[
    Window::CombatBeforeRange,
    Window::CombatDetermineRange,
    Window::CombatBeforeStrikes,
    Window::CombatStrikeDeclaration,
    Window::CombatStrikeAnnounced,
    Window::CombatBeforeResolution,
    Window::CombatDamagePrevention,
    Window::CombatGoingToTorpor,
    Window::CombatDamageLanding,
    Window::CombatAdditionalStrike,
    Window::CombatPress,
    Window::CombatEndOfRound,
    Window::CombatWouldEnd,
    Window::CombatUntimed,
];

/// "A vampire can play only one Spiritual Guidance each combat. Play a
/// combat card from your ash heap as if from your hand. If that card would
/// be burned, instead remove it from the game." (Giovanni.) The card is
/// played as it resolves, its requirements and cost as normal: the
/// player's next decision, forced, the impulse not going around (owner,
/// rules-qa 67.4). Timed by the card it plays, in the step it is played
/// in, and offered only where one is playable: no legal no-op, an
/// exception to rules-qa 17.4 (owner, 2026-11-17: rules-qa 122.215).
pub static SPIRITUAL_GUIDANCE: CardDef = CardDef {
    name: "Spiritual Guidance",
    modes: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..combat(ASH_PLAY_WINDOWS, &[], &[Effect::PlayCombatFromAsh])
    }],
    ..CARD
};

/// "[cel] Strike: dodge. [CEL] Prevent 1 damage. A vampire can play only
/// one Sideslip at superior each round." Not without damage to prevent
/// (LSJ 20001114).
pub static SIDESLIP: CardDef = CardDef {
    name: "Sideslip",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatDamagePrevention],
                &[Requirement::DamagePending],
                &[Effect::Prevent(1)],
            )
        },
    ],
    ..CARD
};

/// "Requires a ready Blood Brother of the same circle as another one in
/// combat. Usable by a vampire not involved in the combat. [san] Only
/// usable before range is chosen. The other Blood Brother gets an
/// additional strike (limited) each round. [SAN] As [san] above, but with
/// two additional strikes (limited) each round." (1 blood.) Its player's
/// Blood Brother in the combat, every round after the normal pair (as
/// Renegade Garou's).
pub static OCTOPOD: CardDef = CardDef {
    name: "Octopod",
    modes: &[
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::OwnOutOfCombat,
            &[Requirement::SameCircleAsOwnCombatant { sanguinus: true }],
            &[Effect::AdditionalStrikesEachRound(1)],
        ),
        mode_of(
            &[Window::CombatBeforeRange],
            Actor::OwnOutOfCombat,
            &[Requirement::SameCircleAsOwnCombatant { sanguinus: true }],
            &[Effect::AdditionalStrikesEachRound(2)],
        ),
    ],
    ..CARD
};

/// "Requires a ready unlocked Blood Brother of the same circle as another
/// one you control in combat. Only usable before range is determined. The
/// range this round is automatically close, and the Blood Brother in combat
/// gets an optional press, only usable to continue combat." (1 blood.) The
/// press this round only (TOM 19960521); the range set as Sniper Rifle's.
pub static THREES_A_CROWD: CardDef = CardDef {
    name: "Three's a Crowd",
    modes: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::OwnOutOfCombat,
        &[
            Requirement::ActorUnlocked,
            Requirement::SameCircleAsOwnCombatant { sanguinus: false },
        ],
        &[
            Effect::SetRange(Range::Close),
            Effect::ContinuePressThisRound,
        ],
    )],
    ..CARD
};

/// "[for] Prevent 1 damage. [FOR] Prevent 2 damage." Not with no damage to
/// prevent (LSJ 20001114); fewer points pending, all prevented (RTR
/// 20041202).
pub static SKIN_OF_ROCK: CardDef = CardDef {
    name: "Skin of Rock",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(2)],
        ),
    ],
    ..CARD
};

/// "[for] Prevent all damage from the opponent's strike. [FOR] As above,
/// and prevent all damage from the opponent's strikes for the remainder of
/// this round." (1 blood.) Not with no damage to prevent (LSJ 20001114).
pub static SKIN_OF_STEEL: CardDef = CardDef {
    name: "Skin of Steel",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeDamagePending],
            &[Effect::PreventStrikeDamage],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeDamagePending],
            &[
                Effect::PreventStrikeDamage,
                Effect::PreventOpposingStrikesThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: combat ends. [OBT] As above, and the opposing minion
/// burns 1 blood or life after combat ends (even at long range)." (1
/// blood.) Not if the combat continues (RTR 20020501) or the strike is
/// dodged (LSJ 19980526); no damage (LSJ 20080226); after combat, so no
/// "blood lost" trigger sees it (LSJ 20031123).
pub static OUBLIETTE: CardDef = CardDef {
    name: "Oubliette",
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
                Effect::BurnAfterCombat(1),
            ],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: combat ends. [OBT] As above, and if this vampire was
/// blocked while performing a non-bleed non-political action, the action
/// continues as if unblocked." (1 blood.) Torrent [CEL]'s continuation:
/// not after a combat the action's resolution began (RTR 19970630), lost
/// if the combat continues (RTR 20020501); modifiers, reactions and
/// declines stand (RTR 19941109, ANK 20190116); the action card back from
/// the ash heap (LSJ 20070808-1).
pub static SHADOW_BODY: CardDef = CardDef {
    name: "Shadow Body",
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
                Effect::ContinueFreeAfterCombat(&[ActionKind::Bleed, ActionKind::Political]),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if the opposing ally is being burned. Each vampire you
/// control gains X blood, where X is the cost to recruit the ally." By a
/// vampire going to torpor or about to be burned too (LSJ 20100721): the
/// end-of-round window of the round the ally burned in; X its card's pool
/// or blood cost; vampires in torpor gain too, up to capacity.
pub static ORGY_OF_BLOOD: CardDef = CardDef {
    name: "Orgy of Blood",
    modes: &[combat(
        &[Window::CombatEndOfRound],
        &[Requirement::OpposingAllyBurned],
        &[Effect::OrgyOfBlood],
    )],
    ..CARD
};

/// "Only usable before range is determined. For the remainder of combat,
/// damage from this Gargoyle's hand strikes is aggravated. A vampire may
/// play only one Raking Talons each combat."
pub static RAKING_TALONS: CardDef = CardDef {
    name: "Raking Talons",
    modes: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::AggravatedHandsThisCombat],
        )
    }],
    ..CARD
};

/// "Only usable at close range at the end of a round during which this
/// minion successfully inflicted more damage than the opposing vampire.
/// Not usable by a minion being burned or going to torpor. Put this card on
/// the opposing vampire; this minion inflicts 1 damage on them. The
/// attached vampire cannot hunt; if they must hunt, they go to torpor
/// instead. Any vampire(s) can burn this card with two +1 stealth actions.
/// A vampire can have only one Pulled Fangs." Minions' damage only, not
/// environmental (TOM 19950304, LSJ 20010812); after the presses, a round
/// ended early too (RTR 20030519), either side of other end-of-round cards
/// (LSJ 20021113); two actions by whomever (ANK 20170202-2).
pub static PULLED_FANGS: CardDef = CardDef {
    name: "Pulled Fangs",
    modes: &[combat(
        &[Window::CombatEndOfRound],
        &[
            Requirement::RangeClose,
            Requirement::ActorReady,
            Requirement::OpponentVampire,
            Requirement::OpponentPresent,
            Requirement::InflictedMoreThisRound,
            Requirement::OpponentWithout(Holding::Named("Pulled Fangs")),
        ],
        &[
            Effect::PutOnOpponent,
            Effect::Layer(Modifier::HostHuntsToTorpor { lock: false }),
            Effect::DamageOpponentNow(1),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::BurnCard),
            Effect::AddStealth(1),
            Effect::AddCounter(1),
            Effect::BurnSelfAtCounters(2),
        ],
    )],
    ..CARD
};

/// "Only usable at long range. [qui] Strike: 1R aggravated damage. [QUI]
/// Strike: 2R aggravated damage." (1 blood.)
pub static TASTE_OF_DEATH: CardDef = CardDef {
    name: "Taste of Death",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Sanguine Entrapment each round. [cel][qui] The opposing minion cannot
/// strike: dodge this round. [CEL][QUI] The opposing minion cannot strike:
/// combat ends this round."
pub static SANGUINE_ENTRAPMENT: CardDef = CardDef {
    name: "Sanguine Entrapment",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingNoDodgeThisRound],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingNoCombatEndsThisRound],
            )
        },
    ],
    ..CARD
};

/// "[for] Prevent all damage from the opposing minion's strike. [FOR] As
/// above, and each round of this combat, this vampire may burn 1 blood to
/// prevent all damage from the opposing minion's initial strike for that
/// round." (1 blood.) Not with no damage to prevent (LSJ 20001114); the
/// burn an effect, not reduced, and the card not playable without the
/// blood for it beyond the cost paid (ANK 20210226).
pub static SUPERIOR_METTLE: CardDef = CardDef {
    name: "Superior Mettle",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::StrikeDamagePending],
            &[Effect::PreventStrikeDamage],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[
                Requirement::StrikeDamagePending,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[
                Effect::PreventStrikeDamage,
                Effect::MayBurnToPreventInitialStrikes(1),
            ],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: 1R damage, with an optional maneuver. [POT] Strike: 2R
/// damage, with an optional maneuver." Aid from Bats' commit at the
/// maneuver; no maneuver without the strike (LSJ 20021028).
pub static THROWN_GATE: CardDef = CardDef {
    name: "Thrown Gate",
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
            &[Effect::CommittedStrike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [ser] This vampire gets +1
/// strength this combat. [pot][ser] As [ser] above, and this vampire can
/// prevent 1 damage each round. [POT][SER] As [pot][ser] above, with 1
/// optional press this round." (1 blood.) Horrid Form's.
pub static TYPHONIC_BEAST: CardDef = CardDef {
    name: "Typhonic Beast",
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
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::StrengthThisCombat(1),
                Effect::PreventEachRound(1),
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Strike: dodge. [tem] Maneuver, or strike: dodge, with 1 optional
/// maneuver. [TEM] Only usable before range is determined. This vampire
/// inflicts 2 damage on the opposing minion. A vampire can play only one
/// Outside the Hourglass at superior each round." [obf] without Temporis
/// too (rules-qa 25.2: "outferior"). [TEM]: the vampire's damage, not
/// environmental (PIB 20120426), prevented and mended with the other
/// pre-range damage as those effects are done (ANK 20170930), Weather
/// Control's in the same window, still if the combat ends
/// early (ANK 20180104).
pub static OUTSIDE_THE_HOURGLASS: CardDef = CardDef {
    name: "Outside the Hourglass",
    lines: &[0, 1, 1, 2],
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Dodge)],
        ),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::PreRangeDamage(2)],
            )
        },
    ],
    ..CARD
};

/// "Only usable at long range. [pot] Strike: 3R damage, and prevent 1
/// damage from the opposing minion's strike during this strike resolution.
/// If the opposing minion has Celerity [cel], he or she can burn 1 blood to
/// prevent all damage from this strike. [POT] As above, but for 4R damage
/// and prevent 2 damage from the opposing minion's strike." The prevention
/// covers fewer points if fewer land (RTR 20041202), none carried over (ANK
/// 20200318); the burn is no cost (ANK 20210226).
pub static STUNT_CYCLE: CardDef = CardDef {
    name: "Stunt Cycle",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::ShieldFromOpposingStrike(1),
                Effect::OpposingCelerityMayBurnToPrevent(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 4,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::ShieldFromOpposingStrike(2),
                Effect::OpposingCelerityMayBurnToPrevent(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire is ready and the opposing minion is not.
/// Put this card on this vampire. This vampire gets +2 bleed. Burn this
/// card if this vampire is about to leave the ready region. A vampire can
/// have only one Righteous Aura." Burned before it leaves (ANK 20180511-1).
pub static RIGHTEOUS_AURA: CardDef = CardDef {
    name: "Righteous Aura",
    modes: &[combat(
        &[Window::CombatEndOfRound],
        &[
            Requirement::ActorVampire,
            Requirement::ActorReady,
            Requirement::OpponentNotReady,
            Requirement::ActorWithout(Holding::Named("Righteous Aura")),
        ],
        &[
            Effect::PutOnActorNow,
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 2,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::ByLeavesReady,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// "[nec] Strike: dodge. [NEC] Strike: combat ends."
pub static SPIRITUAL_INTERVENTION: CardDef = CardDef {
    name: "Spiritual Intervention",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "[tha] Press, only usable to continue combat. [vis] Press, or prevent 1
/// damage. [VIS] Prevent 2 damage." Played, it requires the Discipline
/// used (LSJ 20011204-3, PIB 20130704); fewer points pending, all of them
/// (RTR 20041202), none carried over (ANK 20200318); not with no damage to
/// prevent (LSJ 20001114). In the press step only the press applies.
pub static STONESTRENGTH: CardDef = CardDef {
    name: "Stonestrength",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::NoContinuePress],
            &[Effect::Press],
        ),
        mode_of(
            &[Window::CombatDamagePrevention, Window::CombatPress],
            Actor::Combatant,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1), Effect::Press],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Combatant,
            &[Requirement::DamagePending],
            &[Effect::Prevent(2)],
        ),
    ],
    ..CARD
};

/// "Only usable at close range before strikes are chosen. A vampire can
/// play only one Thin Blood each round. [qui] The opposing vampire burns 1
/// blood. [QUI] The opposing vampire burns 2 blood." (1 blood.) A burn,
/// not damage; with no blood left, a legal no-op.
pub static THIN_BLOOD: CardDef = CardDef {
    name: "Thin Blood",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeStrikes],
                Actor::Combatant,
                &[Requirement::RangeClose, Requirement::OpponentVampire],
                &[Effect::OpposingBurnsBlood(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeStrikes],
                Actor::Combatant,
                &[Requirement::RangeClose, Requirement::OpponentVampire],
                &[Effect::OpposingBurnsBlood(2)],
            )
        },
    ],
    ..CARD
};

/// "[ven] [3 CONVICTION] Strike: strength+1 aggravated ranged damage. Even
/// if the strike is dodged, burn any electronic equipment (e.g., IR
/// Goggles, Laptop Computer, or Phased Motion Detector) on either
/// combatant." The convictions its cost (RTR 20111202); the burn as the
/// strike resolves.
pub static SMITE: CardDef = CardDef {
    name: "Smite",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[
            Effect::Strike(StrikeKind::RangedStrength { bonus: 1 }),
            Effect::AggravatedStrike,
            Effect::BurnElectronicOnCombatants,
        ],
    )],
    ..CARD
};

/// "Only usable before range is determined on the first round. [dom]
/// Opposing minion takes 1 additional damage in the first round of combat
/// during normal strike resolution. [DOM] Opposing minion cannot play any
/// strike cards for the duration of this combat." (2 blood.) [dom]
/// environmental, even against a dodge, not once combat ended first (RTR
/// 19941109, ANK 20200422), two plays adding up (no limit printed); [DOM]
/// a card merely granting a strike stays, one played at the maneuver for
/// its strike does not (ANK 20210928-2).
pub static THOUGHTS_BETRAYED: CardDef = CardDef {
    name: "Thoughts Betrayed",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::EnvironmentalDamageThisRound(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::OpposingNoStrikeCardsThisCombat],
        ),
    ],
    ..CARD
};

/// "[tha] Strike: dodge. [vis] Prevent half the damage (round up) done by
/// the opponent's strike. (Doing this twice would prevent all damage from
/// the strike.) [VIS] As [vis] above, and prevent half the damage (round
/// up) done by each strike of the opponent for the remainder of combat. A
/// vampire may play only one Rockheart at superior each combat." [VIS]
/// half of the current strike only (PIB 20120116); not with no damage to
/// prevent (LSJ 20001114); half of the strike's damage as it was struck.
pub static ROCKHEART: CardDef = CardDef {
    name: "Rockheart",
    modes: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        mode_of(
            &[Window::CombatDamagePrevention],
            Actor::Combatant,
            &[Requirement::StrikeDamagePending],
            &[Effect::PreventHalfStrike],
        ),
        ModeDef {
            limit: Some(Limit::PerCombatThisMode),
            ..mode_of(
                &[Window::CombatDamagePrevention],
                Actor::Combatant,
                &[Requirement::StrikeDamagePending],
                &[
                    Effect::PreventHalfStrike,
                    Effect::HalveOpposingStrikesThisCombat,
                ],
            )
        },
    ],
    ..CARD
};

/// "[pre][ser] Strike: combat ends. [PRE][SER] As above, and if the range is
/// close, this vampire burns 1 blood to put this card on the opposing
/// minion and lock them. The attached minion does not unlock as normal.
/// Burn this card during their unlock phase." After combat, the burn too
/// (RTR 19970630, ANK 20180420-1), mandatory (ANK 20180420-2) and not a
/// cost a reduction lowers (ANK 20210226), so not playable without the
/// blood (ANK 20210226); not if dodged (RTR 20041202) or the combat
/// continues (RTR 20020501); locked again if unlocked meanwhile (LSJ
/// 20040601). The card itself goes on the minion.
pub static SERPENTS_NUMBING_KISS: CardDef = CardDef {
    name: "Serpent's Numbing Kiss",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorBloodAtLeast(1)],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::PutOnOpponentAfterCombat {
                    blood: 1,
                    lock: true,
                    close_only: true,
                    only_one: false,
                },
                Effect::Layer(Modifier::HostDoesNotUnlock),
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

/// "[cel] Only usable before strikes are chosen. This vampire's strikes may
/// not be dodged this round. [CEL] As above, but usable after strikes have
/// been chosen." A dodge may still be played, to no effect (LSJ
/// 20030902-2, LSJ 20060808-1).
pub static SANGUINARY_WIND: CardDef = CardDef {
    name: "Sanguinary Wind",
    modes: &[
        combat(
            &[Window::CombatBeforeStrikes],
            &[],
            &[Effect::UndodgeableThisRound],
        ),
        combat(
            &[Window::CombatBeforeStrikes, Window::CombatBeforeResolution],
            &[],
            &[Effect::UndodgeableThisRound],
        ),
    ],
    ..CARD
};

/// "[for] Prevent 1 damage. [thn] Press. [THN] Only usable if both
/// combatants are still ready and combat would end. Instead, burn 1 blood
/// to start a new round." The blood an effect, not a cost: no reduction
/// (ANK 20210226), unaffordable not playable; after the presses (RTR
/// 20030519), not after Psyche! (ANK 20191219); no damage to prevent, not
/// playable (LSJ 20001114). Hunting the Quarry's [CEL].
pub static RELENTLESS_REAPER: CardDef = CardDef {
    name: "Relentless Reaper",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatWouldEnd],
            &[
                Requirement::BothCombatantsReady,
                Requirement::CombatWouldEnd,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::NewRound],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: hand strike at +1 damage. [thn] Strike: hand strike at +2
/// damage. [THN] As [thn] above, and the opposing vampire takes 1
/// unpreventable environmental damage during the press step this round (only
/// effective if this strike was made at close range)." Not if dodged (ANK
/// 20200517), not strike damage (ANK 20201228-2), not if the combat ends
/// first (LSJ 20010312).
pub static NECROSIS: CardDef = CardDef {
    name: "Necrosis",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 1 })],
        ),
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
                Effect::PressDamageIfClose {
                    n: 1,
                    each_round: false,
                    vampire_only: true,
                },
            ],
        ),
    ],
    ..CARD
};

/// "Grapple. Play when you successfully inflict damage from a hand strike.
/// After strike resolution, if this minion is still ready, the opposing
/// minion takes 1 additional damage. The opposing minion cannot press this
/// round. A minion may play only one Shoulder Drop each strike." After the
/// strikes, before another pair or the press step (ANK 20171226); damage
/// that was fully prevented is not successfully inflicted (rules-qa
/// 116.138).
pub static SHOULDER_DROP: CardDef = CardDef {
    name: "Shoulder Drop",
    modes: &[ModeDef {
        limit: Some(Limit::PerExchange),
        ..combat(
            &[Window::CombatAdditionalStrike],
            &[Requirement::HandStrikeInflicted],
            &[Effect::GrappleDamage(1)],
        )
    }],
    ..CARD
};

/// "Requires a Laibon with three or more Aye. Only usable before range is
/// determined. Set the range for this round. Skip the determine range step
/// this round." Set, no other effect resets it that round (RTR 19970630);
/// a range already set by another effect first prevails (PIB 20120214).
pub static NEEBI: CardDef = CardDef {
    name: "Neebi",
    lines: &[0, 0],
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorHoldsAtLeast(Holding::Named("Aye"), 3),
            ],
            &[Effect::SetRange(Range::Close)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[
                Requirement::ActorSectIn(&[Sect::Laibon]),
                Requirement::ActorHoldsAtLeast(Holding::Named("Aye"), 3),
            ],
            &[Effect::SetRange(Range::Long)],
        ),
    ],
    ..CARD
};

/// The requirements both Supernatural Resistance modes share.
const SUPERNATURAL_RESISTANCE_REQUIRES: [Requirement; 5] = [
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::ActorHoldsAtLeast(Holding::Named("Orun"), 3),
    Requirement::ActorHoldsUnlocked(Holding::Named("Orun"), 1),
    Requirement::PlayedRequiresAnyDiscipline,
    Requirement::PlayedRequiresNone(&["cel", "pot"]),
];

/// "Requires a Laibon with three or more Orun. Lock an Orun on this Laibon
/// to cancel an action card targeting this Laibon or a strike card as it
/// is played. Not usable to cancel a card that doesn't require a Discipline
/// or that requires Celerity [cel] or Potence [pot]." Only a card played
/// from hand (RTR 20001020), any action card (ANK 20200813-2); at once, a
/// wake only before it (LSJ 20021011).
pub static SUPERNATURAL_RESISTANCE: CardDef = CardDef {
    name: "Supernatural Resistance",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                SUPERNATURAL_RESISTANCE_REQUIRES[0],
                SUPERNATURAL_RESISTANCE_REQUIRES[1],
                SUPERNATURAL_RESISTANCE_REQUIRES[2],
                SUPERNATURAL_RESISTANCE_REQUIRES[3],
                SUPERNATURAL_RESISTANCE_REQUIRES[4],
                Requirement::PlayedActionTargetsActor,
            ],
            &[
                Effect::LockActorHeld(Holding::Named("Orun"), 1),
                Effect::CancelPlayed { refund: false },
            ],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::AnyReadyVampire,
            &[
                SUPERNATURAL_RESISTANCE_REQUIRES[0],
                SUPERNATURAL_RESISTANCE_REQUIRES[1],
                SUPERNATURAL_RESISTANCE_REQUIRES[2],
                SUPERNATURAL_RESISTANCE_REQUIRES[3],
                SUPERNATURAL_RESISTANCE_REQUIRES[4],
                Requirement::PlayedStrikeByOpponent,
            ],
            &[
                Effect::LockActorHeld(Holding::Named("Orun"), 1),
                Effect::CancelPlayed { refund: false },
            ],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Strike: hand strike at +1 damage. This combat, this minion
/// cannot cancel frenzy cards nor press to end. [ABO] As above, but strike:
/// burn equipment." The extra damage of the strike's kind (TOM 19960225);
/// the equipment named with the strike, at close range (rules-qa 21.1).
pub static TAMING_THE_BEAST: CardDef = CardDef {
    name: "Taming the Beast",
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::NoFrenzyCancelNorEndPress,
            ],
        ),
        ModeDef {
            target: target(
                TargetKind::Card,
                &[
                    Requirement::TargetCard(CardFilter::Type(CardType::Equipment)),
                    Requirement::TargetOnOpposingCombatant,
                ],
            ),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[],
                &[
                    Effect::Strike(StrikeKind::BurnEquipment { damage: 0 }),
                    Effect::NoFrenzyCancelNorEndPress,
                ],
            )
        },
    ],
    ..CARD
};

/// "[pot] Strike: hand strike or use a melee weapon strike. This strike is
/// at +2 damage. [POT] Strike: hand strike or use a melee weapon strike.
/// This strike is at +3 damage." (1 blood.) Each level splits in two, the
/// hand strike or a melee weapon of this vampire's; the bonus inherits the
/// base damage's properties, none on a strike without damage (RTR
/// 19960221, RTR 19970630, TOM 19960225).
pub static PUSHING_THE_LIMIT: CardDef = CardDef {
    name: "Pushing the Limit",
    lines: &[0, 0, 1, 1],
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
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Hand { bonus: 3 })],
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

/// "[pot] Strike: hand strike or use a melee weapon strike. This strike is
/// at +1 damage. [POT] Strike: hand strike or use a melee weapon strike.
/// This strike is at +2 damage." As Pushing the Limit's (RTR 19960221, RTR
/// 19970630, TOM 19960225).
pub static UNDEAD_STRENGTH: CardDef = CardDef {
    name: "Undead Strength",
    lines: &[0, 0, 1, 1],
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
    ],
    ..CARD
};

/// "[pot] Strike: 2R damage. [POT] Strike: 3R damage." (1 blood.)
pub static SACRAMENT_OF_CARNAGE: CardDef = CardDef {
    name: "Sacrament of Carnage",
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
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "[ani] Strike: hand strike at +1 damage. [ANI] As above, and this strike
/// cannot be dodged." A dodge against it may be played, with no effect
/// (LSJ 20030902-2, LSJ 20060808-1); the +1 inherits the base damage's
/// properties (TOM 19960225).
pub static SCORPION_STING: CardDef = CardDef {
    name: "Scorpion Sting",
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
                Effect::UndodgeableStrike,
            ],
        ),
    ],
    ..CARD
};

/// "[vic] Strike: 2R damage, with 1 optional press. [VIC] As above, but for
/// 3R damage." (1 blood.) The press this round only (TOM 19960521).
pub static STARVATION_OF_MARENA: CardDef = CardDef {
    name: "Starvation of Marena",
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
                Effect::PressThisRound,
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
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[for] This vampire treats aggravated damage as normal damage for the
/// remainder of this round. [FOR] As above, and prevent 1 damage." [FOR]
/// only with damage to prevent (LSJ 20001114).
pub static SKIN_OF_NIGHT: CardDef = CardDef {
    name: "Skin of Night",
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
            &[Window::CombatUntimed, Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[
                Effect::AggravatedAsNormal {
                    lock: None,
                    outside_combat: false,
                },
                Effect::Prevent(1),
            ],
        ),
    ],
    ..CARD
};

/// "Ammo. Only usable before resolution of a gun's strike. This gun
/// inflicts +2 damage at close range and -2 damage at long range each
/// strike for the remainder of this combat. No more than one ammo card can
/// be used on a gun each combat." The added damage the strike's own (TOM
/// 19960225); after strikes are declared (RTR 19990105); the user's own gun
/// (LSJ 20020425).
pub static SCATTERSHOT: CardDef = CardDef {
    name: "Scattershot",
    modes: &[combat(
        &[Window::CombatBeforeResolution],
        &[Requirement::StrikingWithUnloadedGun],
        &[Effect::LoadGun(Ammo::DamageByRange { close: 2, long: -2 })],
    )],
    ..CARD
};

/// "[for] Only usable when this vampire should go into torpor. Instead,
/// this vampire gets an optional press, will not go to torpor until combat
/// ends but is still considered wounded and can be burned as normal. If
/// three rounds of combat pass with no cards played, combat ends. This
/// vampire is sent into torpor after combat. [FOR] Prevent 2 damage." Not
/// twice: the first averts the torpor (LSJ 20030214), as any card played
/// first does (RTR 20010711); the press this round only (TOM 19960521); no
/// prevention without damage (LSJ 20001114).
pub static UNDEAD_PERSISTENCE: CardDef = CardDef {
    name: "Undead Persistence",
    modes: &[
        combat(
            &[Window::CombatGoingToTorpor],
            &[Requirement::ActorGoingToTorpor],
            &[
                Effect::OptionalPress,
                Effect::TorporAfterCombat {
                    quiet_rounds: Some(3),
                },
            ],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(2)],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. Retainers on the opposing
/// minion lose their abilities this combat. The opposing minion cannot
/// maneuver to close or press to continue this combat." (Samedi.) Still
/// retainers, damaged as such (spec §5.6); not a frenzy card.
pub static OLID_LOA: CardDef = CardDef {
    name: "Olid Loa",
    modes: &[combat(
        &[Window::CombatBeforeRange],
        &[],
        &[
            Effect::OpposingRetainersLoseTextThisCombat,
            Effect::OpposingNoCloseNorContinue,
        ],
    )],
    ..CARD
};

/// "Strike: hand strike at +2 damage, and the opposing minion cannot strike
/// for the remainder of the round (this doesn't affect the current strike
/// resolution). If this strike is dodged, this striking minion takes 1
/// damage during strike resolution and the opposing minion gets an optional
/// press." (Flight.) The bar as the strike lands; with first strike it
/// voids the opposing held strike (LSJ 20011214); additional strikes gained
/// uselessly (LSJ 19970814-2); the self damage environmental (LSJ
/// 19970801), the press this round only (TOM 19960521).
pub static POUNCE: CardDef = CardDef {
    name: "Pounce",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[
            Effect::Strike(StrikeKind::Hand { bonus: 2 }),
            Effect::OpposingNoStrikeRestOfRound,
            Effect::IfDodgedSelfDamageAndOpposingPress(1),
        ],
    )],
    ..CARD
};

/// "Only usable against a vampire or werewolf": the opposing minion.
const VAMPIRE_OR_WEREWOLF: Requirement = Requirement::AnyOf(&[
    &[Requirement::OpponentVampire],
    &[Requirement::OpponentSubtype(Label::Werewolf)],
]);

/// "Frenzy. Only usable against a vampire or werewolf. [cel][pre] Strike:
/// X-2 ranged damage, where X is this vampire's capacity minus the target's
/// capacity or cost. If more than 4 damage is inflicted with this strike,
/// ignore the excess. [CEL][PRE] As above, with an optional maneuver." X
/// read as the strike resolves, none below 0; [CEL][PRE] committed at the
/// maneuver as Thrown Gate's.
pub static SCOURGE_OF_ALECTO: CardDef = CardDef {
    name: "Scourge of Alecto",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ActorVampire, VAMPIRE_OR_WEREWOLF],
            &[
                Effect::Frenzy,
                Effect::Strike(StrikeKind::CapacityGap { minus: 2, cap: 4 }),
            ],
        ),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[Requirement::ActorVampire, VAMPIRE_OR_WEREWOLF],
            &[
                Effect::Frenzy,
                Effect::CommittedStrike(StrikeKind::CapacityGap { minus: 2, cap: 4 }),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [ani] Choose one of this
/// vampire's melee weapons. For the remainder of combat, this vampire
/// inflicts +1 damage each strike with that weapon. A vampire can play only
/// one Sword of the Righteous each combat. [val] As [ani] above, and the
/// damage this vampire inflicts with the weapon is aggravated. [VAL] As
/// [val] above, and this vampire may prevent 1 damage this round." (1
/// blood.) Bound to that weapon card; none on a strike dealing none (RTR
/// 19960221); the added damage inherits (TOM 19960225).
pub static SWORD_OF_THE_RIGHTEOUS: CardDef = CardDef {
    name: "Sword of the Righteous",
    modes: &[
        ModeDef {
            target: LAM_INTO_WEAPON,
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[Effect::WeaponDamageThisCombat {
                    n: 1,
                    aggravated: false,
                }],
            )
        },
        ModeDef {
            target: LAM_INTO_WEAPON,
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[Effect::WeaponDamageThisCombat {
                    n: 1,
                    aggravated: true,
                }],
            )
        },
        ModeDef {
            target: LAM_INTO_WEAPON,
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::ActorVampire],
                &[
                    Effect::WeaponDamageThisCombat {
                        n: 1,
                        aggravated: true,
                    },
                    Effect::PreventThisRound(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "[pot] Strike: hand strike or use a melee weapon strike. This strike is
/// at +1 damage. [val] As [pot] above, and this strike cannot be dodged.
/// [VAL] As [val] above, but this strike is at +2 damage." (1 blood.) Each
/// level splits in two, the hand strike or a melee weapon of the actor's
/// (as Anticipation [aus]); a dodge may be played, to no effect (LSJ
/// 20030902-2).
pub static VENGEANCE_OF_SAMIEL: CardDef = CardDef {
    name: "Vengeance of Samiel",
    lines: &[0, 0, 1, 1, 2, 2],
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
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 1 }),
                Effect::UndodgeableStrike,
            ],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(1), Effect::UndodgeableStrike],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 2 }),
                Effect::UndodgeableStrike,
            ],
        ),
        ModeDef {
            target: MELEE_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(2), Effect::UndodgeableStrike],
            )
        },
    ],
    ..CARD
};

/// "[aus] Press, only usable to end combat. [AUS] Strike: dodge."
pub static READ_INTENTIONS: CardDef = CardDef {
    name: "Read Intentions",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
    ],
    ..CARD
};

/// "[pot] Press. [POT] Press, and if another round of combat starts, you get
/// +2 hand size for the remainder of combat." (1 blood.) Whatever press
/// starts it; the excess discarded as the combat ends (as Aura Reading).
pub static RELENTLESS_PURSUIT: CardDef = CardDef {
    name: "Relentless Pursuit",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatPress],
            &[],
            &[Effect::Press, Effect::HandSizeIfNewRound(2)],
        ),
    ],
    ..CARD
};

const OBT_PRO_OR_VIC: Requirement = Requirement::AnyOf(&[
    &[Requirement::PlayedRequiresDiscipline("obt")],
    &[Requirement::PlayedRequiresDiscipline("pro")],
    &[Requirement::PlayedRequiresDiscipline("vic")],
]);

/// "[pro] [COMBAT] Cancel a combat card requiring Obtenebration [obt],
/// Protean [pro] or Vicissitude [vic] as it is played, and its cost is not
/// paid. The opposing minion cannot play that card again this action. [PRO]
/// [REACTION] As above, but cancel an action modifier card requiring any of
/// those Disciplines." Requiring: played with it (PIB 20130704); the card
/// still played (ANK 20190104, LSJ 19980212); a strike card so canceled
/// restricts an anarch's strikes (Groundfighting, LSJ 20050224-2).
pub static SHAPE_MASTERY: CardDef = CardDef {
    name: "Shape Mastery",
    modes: &[
        combat(
            &[Window::CardAsPlayed],
            &[
                Requirement::PlayedCardType(CardType::Combat),
                OBT_PRO_OR_VIC,
            ],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::BarCanceledForActorThisAction,
            ],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            &[
                Requirement::PlayedCardType(CardType::ActionModifier),
                OBT_PRO_OR_VIC,
            ],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::BarCanceledForActorThisAction,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable in combat with an ally or younger vampire. Not usable
/// against a mummy, wraith, or zombie. [dom] Maneuver or press. [DOM]
/// Strike: burn the opposing ally." (1 blood.) The strike chosen only
/// against an ally (advanced rules §4.3.3), at close range (rules-qa 21.1).
pub static STILL_THE_MORTAL_FLESH: CardDef = CardDef {
    name: "Still the Mortal Flesh",
    modes: &[
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[
                MORTAL_FLESH,
                Requirement::OpponentNotSubtype(Label::Mummy),
                Requirement::OpponentNotSubtype(Label::Wraith),
                Requirement::OpponentNotSubtype(Label::Zombie),
            ],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[
                Requirement::OpponentAlly,
                Requirement::OpponentNotSubtype(Label::Mummy),
                Requirement::OpponentNotSubtype(Label::Wraith),
                Requirement::OpponentNotSubtype(Label::Zombie),
            ],
            &[
                Effect::Strike(StrikeKind::CardEffect { ranged: false }),
                Effect::BurnOpposingAllyOnHit,
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: dodge. [CEL] Strike: hand strike and dodge. Only usable if
/// both strike: hand strike and strike: dodges could be chosen
/// (individually). Only usable at close range. Not usable as an additional
/// strike, and this vampire cannot use any additional strikes this round."
/// Both a hand strike and a dodge (LSJ 20010919), the dodge facing a first
/// strike too (ANK 20180913-1); no additional-strike card that round (LSJ
/// 20011214-5).
pub static STUTTER_STEP: CardDef = CardDef {
    name: "Stutter-Step",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose, Requirement::InitialStrike],
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::StrikeAlsoDodges,
                Effect::NoAdditionalStrikesThisRound { opposing: false },
            ],
        ),
    ],
    ..CARD
};

/// "Aim. Only usable as this minion chooses a strike. A minion can play only
/// one aim each strike. You can target a retainer on the opposing minion
/// with this strike (instead of the opposing minion). Or you can target the
/// opposing minion directly as usual, but if any damage from this strike is
/// successfully inflicted, this strike inflicts +1 damage. The opposing
/// minion can discard two combat cards to cancel this card as it is
/// played." One card, two plays (`lines`); a committed strike aimed while it
/// can be used (LSJ 20080409); canceled, the default target (ANK 20200311),
/// its cost paid (PIB 20121031); the +1 of the strike's kind (RTR 19970630),
/// deferred until base strike damage lands (LSJ 20070930), none on a strike
/// dealing none (RTR 19960221). The third mode aims at the opposing Winged
/// Second, a target "as a retainer could be".
pub static TARGET_RETAINER: CardDef = CardDef {
    name: "Target Retainer",
    lines: &[0, 0, 0],
    modes: &[
        ModeDef {
            target: OPPOSING_RETAINER,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::NoAimYet],
                &[
                    Effect::AimAtTargetRetainer,
                    Effect::CancelableByDiscardingCombat(2),
                ],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NoAimYet],
            &[
                Effect::AimExtraDamage {
                    n: 1,
                    no_press: false,
                },
                Effect::CancelableByDiscardingCombat(2),
            ],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetOpposingSecond]),
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::NoAimYet],
                &[
                    Effect::AimAtTargetRetainer,
                    Effect::CancelableByDiscardingCombat(2),
                ],
            )
        },
    ],
    ..CARD
};

/// "[for] Only usable when this vampire should go to torpor. This vampire
/// will not go to torpor until after combat ends (although he or she is
/// still wounded and can be burned by aggravated damage). [FOR] Press or
/// prevent 1 damage." The first card averting the torpor bars the others
/// (RTR 20010711); a strike sending it to torpor leaves it wounded (LSJ
/// 20090622-2); no prevention without damage (LSJ 20001114).
pub static UNDYING_TENACITY: CardDef = CardDef {
    name: "Undying Tenacity",
    modes: &[
        combat(
            &[Window::CombatGoingToTorpor],
            &[Requirement::ActorGoingToTorpor],
            &[Effect::TorporAfterCombat { quiet_rounds: None }],
        ),
        mode_of(
            &[Window::CombatDamagePrevention, Window::CombatPress],
            Actor::Combatant,
            &[Requirement::DamagePending],
            &[Effect::Prevent(1), Effect::Press],
        ),
    ],
    ..CARD
};

const OATH_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::TargetTookBloodFromActor,
    ],
);

/// "Play when a vampire gains blood from a Taste of Vitae or steals blood
/// from this vampire. Put an oath counter on that vampire. This vampire may
/// put another oath counter on that vampire as a Ⓓ action. A vampire with 2
/// oath counters from this vampire cannot block or enter combat with this
/// vampire. A vampire can play only one Oath each round." In combat as the
/// gain lands (Slake the Thirst's windows, LSJ 20100206-2), out of it as a
/// reaction after the stealing action resolves; the Ⓓ action this vampire's
/// for good, the card in the ash heap (`LastingOnActor`, rules-digest D33);
/// its block bar `GameState::shuns`, as Reginald Moore's; no combat between
/// the two in any way, the giver's block ending the action with none
/// (`GameState::sworn_apart`; owner, 2026-11-12; LSJ 20090210).
pub static THE_OATH: CardDef = CardDef {
    name: "Oath, The",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: OATH_TARGET,
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatUntimed, Window::CombatEndOfRound],
                &[],
                &[Effect::LastingOnActor, Effect::OathCounterOnTarget],
            )
        },
        ModeDef {
            target: OATH_TARGET,
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ReactingMinion,
                &[],
                &[Effect::LastingOnActor, Effect::OathCounterOnTarget],
            )
        },
    ],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetHasOathFromActor,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::OathCounterOnTarget,
        ],
    )],
    ..CARD
};

/// "Do not replace until after combat. Strike: hand strike (at strength
/// damage) with first strike. If more than 1 damage is inflicted with this
/// strike, ignore the excess." One to prevent (LSJ 20071117); the cap
/// after every addition.
pub static QUICK_JAB: CardDef = CardDef {
    name: "Quick Jab",
    delayed_replacement: Some(Until::AfterCombat),
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[],
        &[
            Effect::Strike(StrikeKind::Hand { bonus: 0 }),
            Effect::FirstStrike,
            Effect::StrikeDamageAtMost(1),
        ],
    )],
    ..CARD
};

/// "Only usable at the end of a round of combat in which the opposing
/// minion inflicted 2 or more damage or any aggravated damage (even if
/// prevented). A vampire can play only one Revelation of Wrath each round.
/// [ser] Put 1 corruption counter on the opposing minion. [SER] As above,
/// and put 1 additional corruption counter if the opposing minion
/// inflicted 3 or more damage or 2 or more aggravated damage this round."
/// After the presses, a round ended early too (RTR 20030519); no
/// environmental damage (ANK 20200925); by a vampire going to torpor or
/// about to burn (ANK 20201122); no control taken (ANK 20211105).
pub static REVELATION_OF_WRATH: CardDef = CardDef {
    name: "Revelation of Wrath",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatEndOfRound],
                &[
                    Requirement::OpponentPresent,
                    Requirement::OpponentInflictedThisRound {
                        damage: 2,
                        aggravated: 1,
                    },
                ],
                &[Effect::CorruptOpposing { more_if: None }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatEndOfRound],
                &[
                    Requirement::OpponentPresent,
                    Requirement::OpponentInflictedThisRound {
                        damage: 2,
                        aggravated: 1,
                    },
                ],
                &[Effect::CorruptOpposing {
                    more_if: Some((3, 2)),
                }],
            )
        },
    ],
    ..CARD
};

/// Scorpion's Touch's strike: on the opposing minion as it lands, -1
/// strength from the next resolution on.
const SCORPIONS_TOUCH_HAND: ModeDef = combat(
    &[Window::CombatStrikeDeclaration],
    &[],
    &[
        Effect::Strike(StrikeKind::Hand { bonus: 0 }),
        Effect::PutOnOpponentOnHit {
            counters: 0,
            only_one: true,
        },
        strength_on_bearer(-1),
    ],
);

const SCORPIONS_TOUCH_WEAPON: ModeDef = ModeDef {
    target: MELEE_WEAPON_STRIKE,
    ..combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::ActorMayUseEquipment],
        &[
            Effect::WeaponStrikePlus(0),
            Effect::PutOnOpponentOnHit {
                counters: 0,
                only_one: true,
            },
            strength_on_bearer(-1),
        ],
    )
};

/// "[qui] Strike: hand strike or use a melee weapon strike and put this
/// card on the opposing minion. The attached minion gets -1 strength (this
/// does not affect the current strike resolution). Any vampire can burn
/// this card as a +1 stealth action. A minion can have only one Scorpion's
/// Touch. [QUI] As above, and the attached minion burns 1 blood or life
/// during their unlock phase." (1 blood.) One card, two strikes each level
/// (`lines`); a first strike's later opposing resolution weakened (PIB
/// 20110830); its own hand strike, no other strike card (LSJ 20010627); a
/// second still played, not put on (spec §1.1.3).
pub static SCORPIONS_TOUCH: CardDef = CardDef {
    name: "Scorpion's Touch",
    lines: &[0, 0, 1, 1],
    modes: &[
        SCORPIONS_TOUCH_HAND,
        SCORPIONS_TOUCH_WEAPON,
        SCORPIONS_TOUCH_HAND,
        SCORPIONS_TOUCH_WEAPON,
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
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::CardMode(2)],
            effects: &[Effect::HostBurnBlood(1)],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[Requirement::CardMode(3)],
            effects: &[Effect::HostBurnBlood(1)],
        },
    ],
    ..CARD
};

/// "Only usable during the first round of combat. [qui] Maneuver. [QUI]
/// Only usable before range is determined. Burn 1 blood to set the range
/// for this round." The blood an effect, no reduction (ANK 20210226), not
/// playable without it, an ally none; an earlier setter keeps the range
/// (PIB 20120214, RTR 19970630). Close or long (`lines`).
pub static SELECTIVE_SILENCE: CardDef = CardDef {
    name: "Selective Silence",
    lines: &[0, 1, 1],
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::FirstRound],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[
                Requirement::FirstRound,
                Requirement::ActorVampire,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::ActorBurnsBlood(1), Effect::SetRange(Range::Close)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[
                Requirement::FirstRound,
                Requirement::ActorVampire,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::ActorBurnsBlood(1), Effect::SetRange(Range::Long)],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [cel][obf] This vampire gets
/// first strike this round. [CEL][OBF] As above, and this vampire's strikes
/// cannot be dodged this round." (1 blood.) A dodge played, to no effect
/// (LSJ 20030902-2, LSJ 20060808-1).
pub static SHADOW_FEINT: CardDef = CardDef {
    name: "Shadow Feint",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::FirstStrikeThisRound],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::FirstStrikeThisRound, Effect::UndodgeableThisRound],
        ),
    ],
    ..CARD
};

/// "Only usable before resolution of a melee weapon's strike. [qui]
/// Non-aggravated damage from this weapon's strikes cannot be prevented
/// except by equipment or by other strikes this round. [QUI] As above, and
/// this weapon's strikes inflict +1 damage this round." After strikes are
/// chosen (RTR 19990105), the player's own weapon (LSJ 20020425); the +1 of
/// the strike's kind (RTR 19970630), none on a strike dealing none (RTR
/// 19960221).
pub static STRIKE_AT_THE_TRUE_FLESH: CardDef = CardDef {
    name: "Strike at the True Flesh",
    modes: &[
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::StrikingWithMeleeWeapon],
            &[Effect::StrikingWeaponThisRound {
                n: 0,
                aggravated: false,
                hardened: true,
                burn: false,
            }],
        ),
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::StrikingWithMeleeWeapon],
            &[Effect::StrikingWeaponThisRound {
                n: 1,
                aggravated: false,
                hardened: true,
                burn: false,
            }],
        ),
    ],
    ..CARD
};

/// "[chi][for] This combat, if any damage is successfully inflicted on this
/// vampire in a round, the opposing minion cannot press that round.
/// [CHI][FOR] As above, and if any damage is successfully inflicted on this
/// vampire in a round, the opposing minion cannot use additional strikes
/// that round." No additional-strike card played (LSJ 20011214-5).
pub static SYMPATHETIC_AGONY: CardDef = CardDef {
    name: "Sympathetic Agony",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AgonyThisCombat { additional: false }],
        ),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[Effect::AgonyThisCombat { additional: true }],
        ),
    ],
    ..CARD
};

/// "Aim. Play when choosing a strike. The opposing minion may discard two
/// combat cards [COMBAT] to cancel this card. If any damage from this
/// strike is successfully inflicted on the opposing minion, he or she gets
/// -1 strength this action, and you may destroy a weapon he or she has. A
/// minion may play only one aim each strike." A committed strike aimed
/// while it can be used (LSJ 20080409); canceled, its cost paid (PIB
/// 20121031).
pub static TARGET_HAND: CardDef = CardDef {
    name: "Target Hand",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::NoAimYet],
        &[
            Effect::AimOnHit(crate::cards::AimHit::StrengthThisAction(-1)),
            Effect::AimOnHit(crate::cards::AimHit::MayBurnWeapon),
            Effect::CancelableByDiscardingCombat(2),
        ],
    )],
    ..CARD
};

/// "Aim. Play when choosing a strike. The strike does +2 damage. The
/// opposing minion may discard a combat card [COMBAT] to cancel this card.
/// If any damage from this strike is successfully inflicted on the opposing
/// minion, he or she cannot use any additional strikes or presses this
/// round, and you may set the range for the next round. A minion may play
/// only one aim each strike." The +2 of the strike's kind (RTR 19970630),
/// none on a dodge or a combat ends (RTR 19960221, PIB 20130319); no
/// additional-strike card (LSJ 20011214-5); an earlier range setter first
/// (PIB 20120214).
pub static TARGET_HEAD: CardDef = CardDef {
    name: "Target Head",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::NoAimYet],
        &[
            Effect::AimStrikePlus(2),
            Effect::AimOnHit(crate::cards::AimHit::NoAdditionalNorPress),
            Effect::AimOnHit(crate::cards::AimHit::MaySetNextRange),
            Effect::CancelableByDiscardingCombat(1),
        ],
    )],
    ..CARD
};

/// "Aim. Play when choosing a strike. The opposing minion may discard two
/// combat cards [COMBAT] to cancel this card. If any damage from this
/// strike is successfully inflicted on the opposing minion, he or she may
/// use maneuvers or presses only if they require Obfuscate [obf], Blood
/// Sorcery [tha] or Flight [FLIGHT] this action. A minion may play only one
/// aim each strike." "Require": the card played using one (D29), Flight
/// its trait (rulebook "Flight").
pub static TARGET_LEG: CardDef = CardDef {
    name: "Target Leg",
    modes: &[combat(
        &[Window::CombatStrikeDeclaration],
        &[Requirement::NoAimYet],
        &[
            Effect::AimOnHit(crate::cards::AimHit::ManeuversPressesOnlyRequiring(&[
                "obf", "tha", "flight",
            ])),
            Effect::CancelableByDiscardingCombat(2),
        ],
    )],
    ..CARD
};

/// "[pre] Strike: combat ends. [PRE] As above, and put this card on the
/// opposing minion (ranged). The striking vampire gets +1 bleed against
/// this minion's controller. This minion may burn this card as a +1
/// stealth action. A minion can have only one Unholy Penance." (1 blood.)
/// Put on after combat (RTR 19970630), at any range, not if dodged, nor if
/// the combat continues (RTR 20020501); a second still played, not put on
/// (spec §1.1.3).
pub static UNHOLY_PENANCE: CardDef = CardDef {
    name: "Unholy Penance",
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
                Effect::PutOnOpponentAfterCombat {
                    blood: 0,
                    lock: false,
                    close_only: false,
                    only_one: true,
                },
                Effect::Layer(Modifier::ByBleedAgainstHostController(1)),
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

/// "[cel] Press. [CEL] Additional strike (limited)."
pub static NIMBLE_FEET: CardDef = CardDef {
    name: "Nimble Feet",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatAdditionalStrike],
            &[],
            &[Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            }],
        ),
    ],
    ..CARD
};

/// "[for] Prevent 1 damage. [FOR] Prevent 3 non-aggravated damage." Not
/// aggravated damage, even treated as normal (LSJ 20040812-2, PIB
/// 20130327); fewer prevented whole, none carried over (RTR 20041202, ANK
/// 20200318); not with no damage (LSJ 20001114).
pub static RESILIENCE: CardDef = CardDef {
    name: "Resilience",
    modes: &[
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::DamagePending],
            &[Effect::Prevent(1)],
        ),
        combat(
            &[Window::CombatDamagePrevention],
            &[Requirement::NonAggravatedDamagePending],
            &[Effect::PreventNonAggravated(3)],
        ),
    ],
    ..CARD
};

/// "[obt] Maneuver. [OBT] Only usable before range is determined. Burn 2
/// blood to set the range for this round." As Selective Silence [QUI]: the
/// blood an effect, no reduction, needed, an ally none (ANK 20210226); an
/// earlier setter keeps the range (PIB 20120214, RTR 19970630). Close or
/// long (`lines`).
pub static SHADOW_STEP: CardDef = CardDef {
    name: "Shadow Step",
    lines: &[0, 1, 1],
    modes: &[
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(2)],
            &[Effect::ActorBurnsBlood(2), Effect::SetRange(Range::Close)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(2)],
            &[Effect::ActorBurnsBlood(2), Effect::SetRange(Range::Long)],
        ),
    ],
    ..CARD
};

/// "[obt] Strike: strength ranged damage, with 1 optional maneuver. [OBT]
/// As above, with 1 optional press." The maneuver commits the strike, none
/// while it cannot be used (LSJ 20021028); the press this round (TOM
/// 19960521).
pub static SHADOW_STRIKE: CardDef = CardDef {
    name: "Shadow Strike",
    modes: &[
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::RangedStrength {
                bonus: 0,
            })],
        ),
        combat(
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[
                Effect::CommittedStrike(StrikeKind::RangedStrength { bonus: 0 }),
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is chosen. [ani] The opposing minion gets -1
/// strength this round. A vampire may play only one Song of Serenity each
/// combat. [ANI] As above, but for the remainder of combat." The limit
/// binds both levels ("as above"), as Blight.
pub static SONG_OF_SERENITY: CardDef = CardDef {
    name: "Song of Serenity",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingStrengthMinusThisRound(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingStrengthMinus(1)],
            )
        },
    ],
    ..CARD
};

/// "Only one Reality Mirror can be played in a game. Play a combat card
/// from the opposing minion's controller's ash heap as if from your hand.
/// If the card requires a Discipline this vampire does not have, you can
/// play the card as if this vampire had the basic level of 1 of the
/// Discipline(s) required (if any)." The card played at once, the next
/// decision, as Spiritual Guidance's (rules-qa 67.4), staying its owner's;
/// timed by it and offered only where one is playable, as Spiritual
/// Guidance (owner, 2026-11-17: LSJ 20061207; rules-qa 122.215); no other
/// restriction bypassed (LSJ 20020426).
pub static REALITY_MIRROR: CardDef = CardDef {
    name: "Reality Mirror",
    modes: &[combat(
        ASH_PLAY_WINDOWS,
        &[Requirement::NotPlayedThisGame],
        &[Effect::PlayCombatFromOpposingAsh],
    )],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Skin Trap each round. [vic] The opposing minion cannot
/// dodge this round. [VIC] As above, and the opposing minion cannot strike
/// this round unless they burn 1 blood immediately (allies cannot burn
/// blood)." The burn chosen as it resolves, an effect, not a cost.
pub static SKIN_TRAP: CardDef = CardDef {
    name: "Skin Trap",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingNoDodgeThisRound],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::OpposingNoDodgeThisRound,
                    Effect::OpposingBurnsOrNoStrikeThisRound(1),
                ],
            )
        },
    ],
    ..CARD
};

const RANGED_WEAPON_STRIKE: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetOnActor,
        Requirement::TargetCard(CardFilter::RangedWeapon),
        Requirement::TargetWeaponStrikeUsable,
    ],
);

/// "[cel] Strike: 1R damage or use a ranged weapon strike. This strike
/// cannot be dodged. [CEL] As above, with an additional strike (limited)."
/// Only a weapon whose strike is ranged (LSJ 20050224-3), a gun its own
/// maneuver committed included (LSJ 20050304); a dodge may still be chosen,
/// to no effect (LSJ 20030902-2).
pub static PROJECTILE: CardDef = CardDef {
    name: "Projectile",
    lines: &[0, 0, 1, 1],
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
                Effect::UndodgeableStrike,
            ],
        ),
        ModeDef {
            target: RANGED_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[Effect::WeaponStrikePlus(0), Effect::UndodgeableStrike],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::UndodgeableStrike,
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
        ModeDef {
            target: RANGED_WEAPON_STRIKE,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::ActorMayUseEquipment],
                &[
                    Effect::WeaponStrikePlus(0),
                    Effect::UndodgeableStrike,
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

/// "Not usable on the first round of combat. [cel] Strike: combat ends, and
/// inflict 1 damage to the opposing minion once combat ends if the range is
/// close (damage not preventable). [CEL] As above, but inflict 2 damage."
/// Resolved at close range (LSJ 19970915), not dodged (LSJ 19980526), lost
/// if the combat continues (RTR 20020501); after combat: no combat
/// prevention (LSJ 20100204-2, LSJ 20031123); Dam the Heart's River and
/// Target Vitals add to it (ANK 20170111).
pub static RIPOSTE: CardDef = CardDef {
    name: "Riposte",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::DamageAfterCombatIfClose(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::DamageAfterCombatIfClose(2),
            ],
        ),
    ],
    ..CARD
};

/// "[tha] Strike: 2R damage. [vis] Strike: 2R damage, with an optional
/// maneuver. [VIS] Strike: 3R damage, with an optional maneuver." No
/// maneuver where the strike is barred (LSJ 20021028).
pub static STONE_QUILLS: CardDef = CardDef {
    name: "Stone Quills",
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
            &[
                Window::CombatStrikeDeclaration,
                Window::CombatDetermineRange,
            ],
            &[],
            &[Effect::CommittedStrike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. [ani] This vampire gets +1
/// strength this round. [spi] As [ani] above, but for the remainder of
/// combat. [SPI] As [spi] above, with an optional press this round." No
/// limit: copies add up.
pub static STRENGTH_OF_THE_BEAR: CardDef = CardDef {
    name: "Strength of the Bear",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisRound(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1)],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::StrengthThisCombat(1), Effect::PressThisRound],
        ),
    ],
    ..CARD
};

/// "Maneuver, only usable to go to close range, and this minion gets +1
/// strength on his or her initial strike this round. A minion may play only
/// one Swoop each round." (Flight.)
pub static SWOOP: CardDef = CardDef {
    name: "Swoop",
    modes: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToClose],
            &[Effect::Maneuver, Effect::InitialStrikeStrengthThisRound(1)],
        )
    }],
    ..CARD
};

const TOREADORS_BANE_FOE: [Requirement; 1] = [Requirement::AnyOf(&[
    &[Requirement::OpponentClan("Toreador")],
    &[Requirement::OpponentClan("Toreador antitribu")],
    &[Requirement::OpponentAlly],
    &[Requirement::CombatOpponentYounger],
])];

/// "Only usable in combat with a Toreador, Toreador antitribu, ally or
/// younger vampire. [pre] Strike: combat ends. [mel] Strike: combat ends.
/// After combat ends, if this vampire was blocked while performing a
/// non-bleed non-political action, the action continues as if unblocked.
/// [MEL] As [mel] above, but usable to continue a bleed or political
/// action." Not after a combat a successful action began (RTR 19970630),
/// lost if the combat continues (RTR 20020501); modifiers, reactions and
/// declines stand (ANK 20190116); the action card back from the ash heap
/// (LSJ 20070808-1).
pub static TOREADORS_BANE: CardDef = CardDef {
    name: "Toreador's Bane",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &TOREADORS_BANE_FOE,
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &TOREADORS_BANE_FOE,
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[ActionKind::Bleed, ActionKind::Political]),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &TOREADORS_BANE_FOE,
            &[
                Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
                Effect::ContinueFreeAfterCombat(&[]),
            ],
        ),
    ],
    ..CARD
};

/// "[cel] Strike: dodge. [CEL] Strike: dodge, with an optional press." The
/// press this round only (TOM 19960521).
pub static VAMPIRIC_SPEED: CardDef = CardDef {
    name: "Vampiric Speed",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge), Effect::PressThisRound],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Frenzy. Only usable before range is determined on the first
/// round. During this combat, the opposing vampire cannot use maneuvers to
/// maneuver to close range and cannot use presses to continue combat. [ABO]
/// As above, and this vampire gets an optional maneuver this round." A
/// frenzy card on the opposing vampire (LSJ 20051113), lifted by
/// Tranquility Shield; "the opposing vampire": not against
/// an ally (Drawing Out the Beast's wording).
pub static WHISTLING_UP_THE_BEAST: CardDef = CardDef {
    name: "Whistling Up the Beast",
    modes: &[
        ABO_REFLEX,
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound, Requirement::OpponentVampire],
            &[
                Effect::Frenzy,
                Effect::OpposingRestraint { equipment: false },
            ],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound, Requirement::OpponentVampire],
            &[
                Effect::Frenzy,
                Effect::OpposingRestraint { equipment: false },
                Effect::OptionalManeuver,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A minion can play only one
/// Rigor Mortis each round. [pre] The opposing minion cannot use any
/// additional strikes this round. [thn] As [pre] above, with an optional
/// press. [THN] As [thn] above, and once each round this combat, you may
/// cancel a maneuver used by the opposing minion." No card providing an
/// additional strike playable (LSJ 20011214-5); a canceled maneuver's
/// strike stays committed (LSJ 20050228-3, ANK 20230111), its press goes
/// (ANK 20230114).
pub static RIGOR_MORTIS: CardDef = CardDef {
    name: "Rigor Mortis",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::NoAdditionalStrikesThisRound { opposing: true }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::NoAdditionalStrikesThisRound { opposing: true },
                    Effect::PressThisRound,
                ],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::NoAdditionalStrikesThisRound { opposing: true },
                    Effect::PressThisRound,
                    Effect::MayCancelOpposingManeuverEachRound,
                ],
            )
        },
    ],
    ..CARD
};

/// "[ani] Strike: 1R damage. [thn] Strike: hand strike. Place this card on
/// the opposing minion. The minion with this card has -1 strength. Burn
/// this card during his or her controller's next discard phase. [THN] As
/// [thn] above, and the minion with this card cannot play cards that
/// require any Disciplines." Placed if the strike lands (rules-qa 21.1,
/// 47.1); the -1 not on the strike resolving with it (LSJ 20020211).
pub static WITHERING: CardDef = CardDef {
    name: "Withering",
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
            &[
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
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
                Effect::Strike(StrikeKind::Hand { bonus: 0 }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: false,
                },
                strength_on_bearer(-1),
                Effect::Layer(Modifier::BearerCannotPlayDisciplines),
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

/// "Play when the opposing minion burns blood or life due to damage. Put
/// this card on the opposing minion. This Salubri antitribu gets +1
/// intercept when attempting to block the minion with this card. If the
/// vampire with this card is Tremere or Baali, this Salubri antitribu can
/// enter combat with him or her as a Ⓓ action. The minion with this card
/// may burn it as a +1 stealth action. A vampire can play only one
/// Tracker's Mark each combat." (Salubri antitribu.) Offered in the window
/// right after a damage resolution where the opposing minion burned blood
/// or life, any damage, not later (owner, rules-qa 124.235); "this Salubri
/// antitribu" its player (`CardInPlay::by`), read live; the entry an action
/// requiring a Salubri antitribu (LSJ 20080604).
pub static TRACKERS_MARK: CardDef = CardDef {
    name: "Tracker's Mark",
    modes: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..combat(
            &[Window::CombatUntimed],
            &[
                Requirement::OpponentPresent,
                Requirement::OpponentJustLostToDamage,
            ],
            &[
                Effect::PutOnOpponent,
                Effect::Layer(Modifier::ByInterceptVsBearer(1)),
            ],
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
                    Requirement::AnyOf(&[
                        &[Requirement::TargetClan("Tremere")],
                        &[Requirement::TargetClan("Baali")],
                    ]),
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[
                    Requirement::ActingIsBy,
                    Requirement::ActorClan("Salubri antitribu"),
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

/// "Only usable before range is determined in combat with a vampire. A vampire
/// can play only one Vitae Block each combat. [ani] This vampire gets 1
/// optional press this round. [obe] Put this card in play and move up to 2
/// blood from the opposing vampire to this card. During your unlock phase,
/// move all the blood from this card to the opposing vampire and burn this
/// card. [OBE] As [obe] above, but move up to 3 blood to this card." As much
/// as the vampire has; the card its player's, in play on no minion; back to
/// that vampire, in torpor too.
pub static VITAE_BLOCK: CardDef = CardDef {
    name: "Vitae Block",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::OpponentVampire],
                &[Effect::PressThisRound],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::OpponentVampire],
                &[Effect::OpposingBloodOntoCard {
                    n: 2,
                    back_after_combat: false,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[Requirement::OpponentVampire],
                &[Effect::OpposingBloodOntoCard {
                    n: 3,
                    back_after_combat: false,
                }],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::CountersToChosenAsBlood, Effect::BurnSelf],
    }],
    ..CARD
};

/// "Do not replace until after combat. [FLIGHT] Maneuver. A minion may play
/// only one Roll each round. If this minion is still ready when you would
/// draw to replace this card, you may move this card from your ash heap to
/// your hand instead." Read as the replacement comes due, Roll still in the
/// ash heap; canceled, replaced at once (LSJ 20080630); held by the
/// Meddling, still retaken then (LSJ 20100527); beside Visit from the
/// Capuchin's replacement, its player chooses (ANK 20200905, ANK
/// 20200905 over LSJ 20080723).
pub static ROLL: CardDef = CardDef {
    name: "Roll",
    delayed_replacement: Some(Until::AfterCombat),
    retake_from_ash: Some(Retake::IfMinionReady),
    modes: &[ModeDef {
        limit: Some(Limit::PerRound),
        ..combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver])
    }],
    ..CARD
};

const ANIMAL_RETAINERS: Option<Terms> = Some(Terms::XOwnAshCards(CardFilter::Labeled(
    CardType::Retainer,
    Label::Animal,
)));

/// "[ani] [COMBAT] Discard X cards. [spi] [COMBAT][REACTION] Move X animal
/// retainers from your ash heap to this vampire, with life from the blood
/// bank equal to their starting amounts. After this minion phase ends, burn
/// those retainers. [SPI] As [spi] above, but the retainers are not burned
/// until after the end of your next minion phase." X 0 allowed (LSJ
/// 20030502); the retainers named as played (D1), put in play: no
/// requirement, the inferior version (LSJ 20100204); on after a "strike:
/// combat ends", Dog Pack voids it (ANK 20190412).
pub static SUMMON_SPIRIT_BEAST: CardDef = CardDef {
    name: "Summon Spirit Beast",
    lines: &[0, 1, 1, 2, 2],
    modes: &[
        ModeDef {
            terms: Some(Terms::XBlood),
            ..combat(
                &[Window::CombatUntimed],
                &[],
                &[Effect::DiscardChosenX(CardFilter::Any)],
            )
        },
        ModeDef {
            terms: ANIMAL_RETAINERS,
            ..combat(
                &[Window::CombatUntimed],
                &[Requirement::ActorVampire],
                &[Effect::AshRetainersOnActor {
                    next_own_phase: false,
                }],
            )
        },
        ModeDef {
            terms: ANIMAL_RETAINERS,
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::ActorVampire],
                &[Effect::AshRetainersOnActor {
                    next_own_phase: false,
                }],
            )
        },
        ModeDef {
            terms: ANIMAL_RETAINERS,
            ..combat(
                &[Window::CombatUntimed],
                &[Requirement::ActorVampire],
                &[Effect::AshRetainersOnActor {
                    next_own_phase: true,
                }],
            )
        },
        ModeDef {
            terms: ANIMAL_RETAINERS,
            ..mode_of(
                &[Window::ReactionDuringAction],
                Actor::ReactingMinion,
                &[Requirement::ActorVampire],
                &[Effect::AshRetainersOnActor {
                    next_own_phase: true,
                }],
            )
        },
    ],
    ..CARD
};

/// "[cel] Maneuver or press. [CEL] Only usable during the choose-strike
/// step, and only if this vampire would choose his or her strike first.
/// Instead, the opposing minion chooses his or her strike first."
pub static RAPID_THOUGHT: CardDef = CardDef {
    name: "Rapid Thought",
    modes: &[
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::ChoosesStrikeFirst],
            &[Effect::OpponentChoosesStrikeFirst],
        ),
    ],
    ..CARD
};

const SHARED_STRENGTH_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[Requirement::TargetVampire, Requirement::TargetCombatant],
);

/// "Only usable by a ready vampire not involved in combat. [for] Choose a
/// vampire in combat. For the remainder of combat, that vampire may play
/// cards that require Fortitude [for] as if he or she has the basic level
/// of Fortitude. [FOR] As above, but the chosen vampire may play cards as
/// if he or she has the superior level of Fortitude [FOR]." (1 blood.) Any
/// Methuselah's vampire out of the combat (Bliss, ANK 20181101); "as if":
/// it does not have the Discipline (LSJ 19980303).
pub static SHARED_STRENGTH: CardDef = CardDef {
    name: "Shared Strength",
    modes: &[
        ModeDef {
            target: SHARED_STRENGTH_TARGET,
            ..mode_of(
                &[Window::CombatUntimed],
                Actor::OutOfCombatVampire,
                &[Requirement::ActorReady],
                &[Effect::TargetLasting(
                    Lasting::PlaysDisciplineAs {
                        discipline: "for",
                        superior: false,
                    },
                    Expiry::Combat,
                )],
            )
        },
        ModeDef {
            target: SHARED_STRENGTH_TARGET,
            ..mode_of(
                &[Window::CombatUntimed],
                Actor::OutOfCombatVampire,
                &[Requirement::ActorReady],
                &[Effect::TargetLasting(
                    Lasting::PlaysDisciplineAs {
                        discipline: "for",
                        superior: true,
                    },
                    Expiry::Combat,
                )],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined. [qui] This vampire gets first
/// strike with hand and melee-weapon strikes this round. [QUI] As above,
/// with an optional maneuver." (1 blood.)
pub static SILENCE_OF_DEATH: CardDef = CardDef {
    name: "Silence of Death",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::HandMeleeFirstStrikeThisRound],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::HandMeleeFirstStrikeThisRound,
                Effect::OptionalManeuver,
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Skin of the Adder each combat. [ser] This vampire can prevent 1 damage
/// each round. [SER] As above, and this vampire's hand strikes inflict +1
/// damage this combat." (1 blood.)
pub static SKIN_OF_THE_ADDER: CardDef = CardDef {
    name: "Skin of the Adder",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::PreventEachRound(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerCombat),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[
                    Effect::PreventEachRound(1),
                    Effect::HandStrikeDamageThisCombat(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable by a ready vampire not involved in combat. [dom] Cancel a
/// frenzy card as it is played (no cost is paid). [DOM] As above, and the
/// target of the frenzy card gets an optional press, only usable to end
/// combat." The cancel rules (LSJ 20061207, LSJ 20080630, ANK 20190104, LSJ
/// 20030224, LSJ 20060106); the press this round only (TOM 19960521).
pub static TRANQUILITY: CardDef = CardDef {
    name: "Tranquility",
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::OutOfCombatVampire,
            &[Requirement::ActorReady, Requirement::PlayedFrenzy],
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::OutOfCombatVampire,
            &[Requirement::ActorReady, Requirement::PlayedFrenzy],
            &[
                Effect::CancelPlayed { refund: true },
                Effect::CanceledFrenzyTargetEndPress,
            ],
        ),
    ],
    ..CARD
};

/// "[obf] Press, only usable to end combat. [OBF] Press."
pub static VANISH_FROM_THE_MINDS_EYE: CardDef = CardDef {
    name: "Vanish from the Mind's Eye",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
    ],
    ..CARD
};

/// "Only usable at close range. [dem] Strike: 1 damage. This damage cannot
/// be prevented by equipment or cards requiring Fortitude [for]. The
/// opposing vampire's strikes with weapons inflict no damage this round.
/// [DEM] As above, with 1 optional press, only usable to end combat."
/// Dodged, the weapons unaffected (LSJ 20040928); a weapon's damage to its
/// own bearer stays (LSJ 19980216); the press this round only (TOM
/// 19960521).
pub static PERSONAL_SCOURGE: CardDef = CardDef {
    name: "Personal Scourge",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::FortitudeProofStrike,
                Effect::EquipmentProofStrike,
                Effect::NullifyOpposingWeapons,
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::FortitudeProofStrike,
                Effect::EquipmentProofStrike,
                Effect::NullifyOpposingWeapons,
                Effect::EndPressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: destroy equipment. [POT] Strike: destroy equipment with
/// first strike." Not without an equipment to destroy (RTR 19980928).
pub static SHATTERING_BLOW: CardDef = CardDef {
    name: "Shattering Blow",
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
                &[
                    Effect::Strike(StrikeKind::BurnEquipment { damage: 0 }),
                    Effect::FirstStrike,
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable before range is determined on the first round. [tha] Any
/// strike requiring Blood Sorcery [tha] that is not usable during the first
/// round of combat can be played by this vampire during the first round.
/// [THA] As above, with an optional press to continue." (2 blood.) A strike
/// card played with [tha] (rules-digest D29); the press this round only
/// (TOM 19960521).
pub static SHOTGUN_RITUAL: CardDef = CardDef {
    name: "Shotgun Ritual",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[Effect::ActorLasting(
                Lasting::FirstRoundSorceryStrikes,
                Expiry::Round,
            )],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[Requirement::FirstRound],
            &[
                Effect::ActorLasting(Lasting::FirstRoundSorceryStrikes, Expiry::Round),
                Effect::ContinuePressThisRound,
            ],
        ),
    ],
    ..CARD
};

/// "[ani] Strike: 2 damage. [ANI] Strike: 2 aggravated damage." (2 blood.)
pub static SONG_IN_THE_DARK: CardDef = CardDef {
    name: "Song in the Dark",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: false,
                aggravated: false,
            })],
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
    ],
    ..CARD
};

const PUTREFACTION_STEALTH: Effect = stealth_on_bearer(-1);

/// "[pre] Strike: combat ends. [thn] Strike: 1 damage. Put this card on
/// the opposing minion. The minion with this card has -1 stealth. He or she
/// may choose not to unlock as normal and burn this card during his or her
/// unlock phase. A minion may have only one Putrefaction. [THN] As [thn]
/// above, and this minion takes 1 unpreventable damage when he or she
/// strikes in combat or takes an action. The minion with this card may
/// choose not to strike during the Choose Strike step of combat." (1
/// blood.) The burn also by a minion held from unlocking (RTR 20070707,
/// advanced rules §5.2.2); not striking not with a strike committed aside
/// (LSJ 20090528-2-2); the damage environmental (RTR 19970630).
pub static PUTREFACTION: CardDef = CardDef {
    name: "Putrefaction",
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
                Effect::Strike(StrikeKind::Damage {
                    n: 1,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::PutOnOpponentOnHit {
                    counters: 0,
                    only_one: true,
                },
                PUTREFACTION_STEALTH,
                Effect::Layer(Modifier::MayBurnInsteadOfUnlock { held: true }),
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
                    only_one: true,
                },
                PUTREFACTION_STEALTH,
                Effect::Layer(Modifier::MayBurnInsteadOfUnlock { held: true }),
                Effect::Layer(Modifier::HostDamagedWhenStriking(1)),
                Effect::Layer(Modifier::BearerMayDeclineStrike),
            ],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostAnnouncesAction,
        scope: RiderScope::Controller,
        requires: &[Requirement::CardMode(2)],
        effects: &[Effect::DamageHost(1)],
    }],
    ..CARD
};

/// "Only usable by an unlocked vampire not involved in the current combat.
/// Only usable during the press step if both combatants are still ready.
/// Choose a younger vampire of the same clan who is involved in the combat.
/// The chosen vampire gets a mandatory press, only usable to continue
/// combat. If the chosen combatant is still ready after the combat ends, he
/// or she gains 1 blood from the blood bank. Only one Save Face may be
/// played each combat." Any Methuselah's vampire (ANK 20181101), in torpor
/// too (LSJ 20020416).
pub static SAVE_FACE: CardDef = CardDef {
    name: "Save Face",
    modes: &[ModeDef {
        limit: Some(Limit::OnePerCombat),
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetCombatant,
                Requirement::TargetVampire,
                Requirement::YoungerThanPlayer,
                Requirement::SameClanAsPlayer,
            ],
        ),
        ..mode_of(
            &[Window::CombatPress],
            Actor::UnlockedOutOfCombat,
            &[Requirement::BothCombatantsReady],
            &[
                Effect::TargetMandatoryContinuePress,
                Effect::TargetGainsAfterCombat(1),
            ],
        )
    }],
    ..CARD
};

/// "Only usable at long range. [obt] Strike: 3R damage. [OBT] Strike: 4R
/// damage." (1 blood.)
pub static SHADOW_PARASITE: CardDef = CardDef {
    name: "Shadow Parasite",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 3,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong],
            &[Effect::Strike(StrikeKind::Damage {
                n: 4,
                ranged: true,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "[ser] Strike: steal 1 blood or life (becoming blood). [SER] Strike:
/// steal 2 blood or life (becoming blood)." A minion with less: what it
/// has (RTR 20010711).
pub static TONGUE_OF_THE_SERPENT: CardDef = CardDef {
    name: "Tongue of the Serpent",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 1,
                ranged: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::StealBlood {
                n: 2,
                ranged: false,
            })],
        ),
    ],
    ..CARD
};

/// "Not usable during the first round of combat. [nec] Strike: 1R damage.
/// [NEC] Strike: 1R aggravated damage."
pub static TORMENT_THE_SOUL: CardDef = CardDef {
    name: "Torment the Soul",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: true,
                aggravated: true,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable when the opposing vampire goes into torpor. Not usable by a
/// vampire being burned or going to torpor. Combat ends. You may look at
/// the opposing vampire's controller's hand." (1 blood.) Not by one burned
/// (RTR 19950622); the torpor lands (LSJ 20030710); no Amaranth nor Undead
/// Persistence after it (LSJ 20010524).
pub static TORTURED_CONFESSION: CardDef = CardDef {
    name: "Tortured Confession",
    modes: &[combat(
        &[Window::CombatGoingToTorpor],
        &[
            Requirement::OpponentVampire,
            Requirement::OpponentGoingToTorpor,
            Requirement::ActorNotGoingDown,
        ],
        &[
            Effect::CombatEndsAsDamageLands,
            Effect::PeekOpponentControllersHand,
        ],
    )],
    ..CARD
};

/// "[qui] Strike: 2 unpreventable damage. If the opposing minion is an
/// ally, this strike inflicts +1 unpreventable damage. [QUI] As above, but
/// for 3 unpreventable damage." (2 blood.)
pub static VASCULAR_EXPLOSION: CardDef = CardDef {
    name: "Vascular Explosion",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
                Effect::StrikePlusVsAlly(1),
            ],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 3,
                    ranged: false,
                    aggravated: false,
                }),
                Effect::UnpreventableStrikeDamage,
                Effect::StrikePlusVsAlly(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable before range is determined. A vampire can play only one
/// Wave of Lethargy each round. [qui] Cards providing maneuvers and/or
/// presses cost the opposing vampire 1 additional blood to play this round.
/// [QUI] As above, and strike cards cost the opposing vampire 1 additional
/// blood to play this round." (1 blood.) Cards only, not abilities (LSJ
/// 20011023); a later optional maneuver or press counted (LSJ 20060725);
/// +1 once (ANK 20241106).
pub static WAVE_OF_LETHARGY: CardDef = CardDef {
    name: "Wave of Lethargy",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingCardsCostThisRound {
                    strike_cards: false,
                }],
            )
        },
        ModeDef {
            limit: Some(Limit::PerRound),
            ..combat(
                &[Window::CombatBeforeRange],
                &[],
                &[Effect::OpposingCardsCostThisRound { strike_cards: true }],
            )
        },
    ],
    ..CARD
};

const PUTRESCENCE_ON: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetCombatant,
        Requirement::TargetClan("Nosferatu"),
    ],
);

/// "Put this card on a Nosferatu in combat. The Nosferatu with this card has
/// -1 strength each combat. You may play this card even if you are not
/// involved in the current combat." Either combatant Nosferatu, by a
/// combatant or any Methuselah's minion out of the combat (ANK 20181101),
/// in torpor too (LSJ 20020416); copies stack. Modes: a combatant's, an
/// out-of-combat minion's.
pub static NOSFERATU_PUTRESCENCE: CardDef = CardDef {
    name: "Nosferatu Putrescence",
    lines: &[0, 0],
    modes: &[
        ModeDef {
            target: PUTRESCENCE_ON,
            ..combat(
                &[Window::CombatUntimed],
                &[],
                &[Effect::PutOnTarget, strength_on_bearer(-1)],
            )
        },
        ModeDef {
            target: PUTRESCENCE_ON,
            ..mode_of(
                &[Window::CombatUntimed],
                Actor::OutOfCombatMinion,
                &[],
                &[Effect::PutOnTarget, strength_on_bearer(-1)],
            )
        },
    ],
    ..CARD
};

/// "Press, only usable to end combat."
pub static OPEN_GRATE: CardDef = CardDef {
    name: "Open Grate",
    modes: &[combat(
        &[Window::CombatPress],
        &[Requirement::ContinuePressStands],
        &[Effect::Press],
    )],
    ..CARD
};

/// "[aus] Strike: dodge. [AUS] Only usable by the acting vampire after the
/// opposing minion has chosen his or her strike. Cancel this acting
/// vampire's strike and choose a new one." (1 blood.) The whole strike card
/// canceled, its cost spent, the card not back (RTR 20040501, LSJ
/// 19980319); the same strike again allowed (LSJ 20000425); a maneuver used
/// still binds the new strike (LSJ 20000914).
pub static PRIMAL_INSTINCTS: CardDef = CardDef {
    name: "Primal Instincts",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        combat(
            &[Window::CombatBeforeResolution],
            &[Requirement::ActorActingInCombat, Requirement::ActorVampire],
            &[Effect::RechooseOwnStrike],
        ),
    ],
    ..CARD
};

/// "[obf] Press, only usable to end combat. [OBF] Strike: dodge."
pub static QUICK_EXIT: CardDef = CardDef {
    name: "Quick Exit",
    modes: &[
        combat(
            &[Window::CombatPress],
            &[Requirement::ContinuePressStands],
            &[Effect::Press],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
    ],
    ..CARD
};

/// "[pot] Only usable as damage from a hand or melee weapon strike is
/// resolved; only usable if this vampire inflicts 3 or more damage. He or
/// she inflicts an additional point of damage. Only one Twisting the Knife
/// may be played by a vampire during a strike phase. [POT] As above, with an
/// optional press." (1 blood.) After the preventions, 3 or more
/// successfully inflicted (LSJ 20020215; rules-qa 116.138); the point the
/// minion's, not the strike's nor environmental (LSJ 20020108, LSJ
/// 20030104), preventable on its own (LSJ 20070930).
pub static TWISTING_THE_KNIFE: CardDef = CardDef {
    name: "Twisting the Knife",
    modes: &[
        ModeDef {
            limit: Some(Limit::PerExchange),
            ..combat(
                &[Window::CombatDamageLanding],
                &[Requirement::StrikeInflictsAtLeast(3)],
                &[Effect::InflictExtraDamage(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerExchange),
            ..combat(
                &[Window::CombatDamageLanding],
                &[Requirement::StrikeInflictsAtLeast(3)],
                &[Effect::InflictExtraDamage(1), Effect::PressThisRound],
            )
        },
    ],
    ..CARD
};

/// "Only usable at close range. Choose a weapon possessed by the opposing
/// minion. Strike: X damage, where X is the pool cost of the chosen
/// weapon." The weapon named as played; X its printed pool cost (none: 0),
/// read if the weapon left meanwhile.
pub static UP_YOURS: CardDef = CardDef {
    name: "Up Yours!",
    modes: &[ModeDef {
        target: OPPOSING_WEAPON,
        ..combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeClose, Requirement::OpposingWeapon],
            &[Effect::Strike(StrikeKind::ChosenWeaponPoolCost)],
        )
    }],
    ..CARD
};

/// "Only usable if this vampire would be burned. Usable by a vampire in
/// torpor. Usable by a locked vampire. [vic] Instead, this vampire goes to
/// torpor. [VIC] As above, and this vampire gains 2 blood." As Abandoning
/// the Flesh: not against a blood hunt (LSJ 20070417), its controller's
/// only (LSJ 19970224); a diablerie so saved unsuccessful, no blood hunt
/// (LSJ 19970224; LSJ 20100228).
pub static REFORM_BODY: CardDef = CardDef {
    name: "Reform Body",
    modes: &[
        mode_of(
            &[Window::VampireWouldBurn],
            Actor::BurningVampire,
            &[Requirement::MayBeLocked],
            &[Effect::TorporInsteadOfBurning],
        ),
        mode_of(
            &[Window::VampireWouldBurn],
            Actor::BurningVampire,
            &[Requirement::MayBeLocked],
            &[Effect::TorporInsteadOfBurning, Effect::ActorGainsBlood(2)],
        ),
    ],
    ..CARD
};

/// "Only usable before range is chosen. [pro] This vampire gets an
/// additional strike (limited) with +1 strength during this round of
/// combat. [PRO] As above, with an optional press." (2 blood.) The +1 on the
/// additional strike only (LSJ 19970331); the press this round (TOM
/// 19960521).
pub static SHADOW_OF_THE_WOLF: CardDef = CardDef {
    name: "Shadow of the Wolf",
    modes: &[
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[Effect::AdditionalStrikeWithStrength {
                strength: 1,
                limited: true,
            }],
        ),
        combat(
            &[Window::CombatBeforeRange],
            &[],
            &[
                Effect::AdditionalStrikeWithStrength {
                    strength: 1,
                    limited: true,
                },
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};

const WEAKNESS_BURNABLE: &[Requirement] = &[MASTER_DISCIPLINE_CARD];

const WEAKNESS_ON: Option<TargetSpec> = target(
    TargetKind::Card,
    &[
        Requirement::TargetOnOpposingCombatant,
        MASTER_DISCIPLINE_CARD,
    ],
);

/// "[qui] Strike: burn one Master Discipline card on the opposing vampire
/// (Remove excess blood). [QUI] As above, and the opposing vampire also
/// takes one damage." (1 blood.) The card named with the strike, burned as
/// it lands at close range if still there (Spontaneous Power counting, LSJ
/// 20011205-2), the excess drained; [QUI]'s damage a damaging strike's,
/// with none to burn the damage alone (as Absorb the Mind [MYT],
/// RTR 20010711). Modes: [qui], [QUI], [QUI] with none to burn.
pub static WEAKNESS: CardDef = CardDef {
    name: "Weakness",
    lines: &[0, 1, 1],
    modes: &[
        ModeDef {
            target: WEAKNESS_ON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpponentVampire],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 0 })],
            )
        },
        ModeDef {
            target: WEAKNESS_ON,
            ..combat(
                &[Window::CombatStrikeDeclaration],
                &[Requirement::OpponentVampire],
                &[Effect::Strike(StrikeKind::BurnEquipment { damage: 1 })],
            )
        },
        combat(
            &[Window::CombatStrikeDeclaration],
            &[
                Requirement::OpponentVampire,
                Requirement::OpponentHoldsNoCard(WEAKNESS_BURNABLE),
            ],
            &[Effect::Strike(StrikeKind::Damage {
                n: 1,
                ranged: false,
                aggravated: false,
            })],
        ),
    ],
    ..CARD
};

/// "[pot] Strike: 4R damage; only usable at long range. Not usable first
/// round of combat. [POT] As above, with an optional press." The press this
/// round (TOM 19960521).
pub static WELL_AIMED_CAR: CardDef = CardDef {
    name: "Well-Aimed Car",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong, Requirement::NotFirstRound],
            &[Effect::Strike(StrikeKind::Damage {
                n: 4,
                ranged: true,
                aggravated: false,
            })],
        ),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[Requirement::RangeLong, Requirement::NotFirstRound],
            &[
                Effect::Strike(StrikeKind::Damage {
                    n: 4,
                    ranged: true,
                    aggravated: false,
                }),
                Effect::PressThisRound,
            ],
        ),
    ],
    ..CARD
};
