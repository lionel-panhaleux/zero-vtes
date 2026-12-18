//! Card definitions: `action_modifier_nz` shard.

use super::*;

/// "[pre] Allies cannot block this action. [PRE] Only usable during a bleed
/// action. As above, with +2 bleed (limited)." (Requires a Ravnos.)
pub static VISIONS_OF_GEHENNA: CardDef = CardDef {
    name: "Visions of Gehenna",
    modes: &[
        modifier(&[], &[Effect::AlliesCannotBlock]),
        modifier(
            &[Requirement::IsBleed],
            &[Effect::AlliesCannotBlock, bleed(2, true)],
        ),
    ],
    ..CARD
};

const HAS_CAST_VOTES: Option<TargetSpec> = target(TargetKind::Minion, &[Requirement::HasCastVotes]);

/// "Only usable during the polling step of a political action. [cel][pre]
/// Choose a vampire who has cast votes or ballots in this referendum. The
/// chosen vampire is locked and abstains (this cancels the chosen vampire's
/// votes and ballots). [CEL][PRE] As above, and the chosen vampire burns 1
/// blood." Action Modifier/Reaction: the acting minion, or a reacting one.
pub static SCALPEL_TONGUE: CardDef = CardDef {
    name: "Scalpel Tongue",
    modes: &[
        ModeDef {
            target: HAS_CAST_VOTES,
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingOrReactingMinion,
                &[Requirement::PollingStep],
                &[Effect::Abstain {
                    lock: true,
                    burn: 0,
                }],
            )
        },
        ModeDef {
            target: HAS_CAST_VOTES,
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingOrReactingMinion,
                &[Requirement::PollingStep],
                &[Effect::Abstain {
                    lock: true,
                    burn: 1,
                }],
            )
        },
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. This
/// Lasombra gets +3 votes." Action Modifier/Reaction.
pub static OMINOUS_CHORUS: CardDef = CardDef {
    name: "Ominous Chorus",
    modes: &[polling_mode!(
        Actor::ActingOrReactingMinion,
        &[Requirement::PollingStep],
        &[Effect::AddVotes(3)]
    )],
    ..CARD
};

/// "[pre] Only usable during the polling step of a political action. This
/// vampire gets +3 votes. [PRE] Allies and younger vampires get -1
/// intercept." The superior half is playable any time during the action
/// before resolution (LSJ 20020612).
pub static PERFECT_PARAGON: CardDef = CardDef {
    name: "Perfect Paragon",
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(3)]
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[],
            &[Effect::YoungerIntercept(-1)],
        ),
    ],
    ..CARD
};

/// "Do not replace until your next unlock phase. [obf] Only usable during a
/// bleed action. +1 bleed (limited). [OBF] Only usable during the polling
/// step of a political action. This vampire gets +2 votes."
pub static OLD_FRIENDS: CardDef = CardDef {
    name: "Old Friends",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[bleed(1, true)],
        ),
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::AddVotes(2)]
        ),
    ],
    ..CARD
};

/// "Only usable during the polling step of a political action. Methuselahs
/// casting (including controlling a minion casting) votes or ballots
/// against the referendum burn 1 pool once results are tallied." Reaches
/// votes cast before it was played; 1 pool per Scorn per Methuselah (RTR
/// 19951110).
pub static SCORN_OF_ADONIS: CardDef = CardDef {
    name: "Scorn of Adonis",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[Requirement::PollingStep],
        &[Effect::TallyPenaltyAgainst(1)]
    )],
    ..CARD
};

const ANY_VAMPIRE: Option<TargetSpec> = target(TargetKind::Minion, &[Requirement::TargetVampire]);

/// "Only usable during the polling step of a political action. [aus] Cancel
/// the referendum. If you played a political action card to call this
/// referendum, return it to its owner's hand (discard down afterward).
/// [AUS] Force a vampire to abstain (this can cancel their votes and
/// ballots)."
pub static TELEPATHIC_VOTE_COUNTING: CardDef = CardDef {
    name: "Telepathic Vote Counting",
    modes: &[
        polling_mode!(
            Actor::ActingMinion,
            &[Requirement::PollingStep],
            &[Effect::CancelReferendum {
                unlock_acting: false,
                forbid_repeat: false,
            }]
        ),
        ModeDef {
            target: ANY_VAMPIRE,
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingMinion,
                &[Requirement::PollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }],
            )
        },
    ],
    ..CARD
};

/// "Only usable after resolution of a political action whose referendum
/// passed. [pre] This vampire gains 1 blood for each vote by which the
/// referendum passed. [PRE] As above, but move up to 2 of those blood to
/// your pool instead of this vampire."
pub static VOTER_CAPTIVATION: CardDef = CardDef {
    name: "Voter Captivation",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::IsPolitical, Requirement::ReferendumPassed],
            &[Effect::GainBloodPerMargin],
        ),
        ModeDef {
            terms: Some(Terms::UpToMargin(2)),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::IsPolitical, Requirement::ReferendumPassed],
                &[Effect::GainBloodPerMargin],
            )
        },
    ],
    ..CARD
};

/// "[obf] [ACTION MODIFIER] +1 stealth. [OBF] [COMBAT] Maneuver."
pub static SWALLOWED_BY_THE_NIGHT: CardDef = CardDef {
    name: "Swallowed by the Night",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        combat(&[Window::CombatDetermineRange], &[], &[Effect::Maneuver]),
    ],
    ..CARD
};

/// "[cel] [COMBAT] Press, or maneuver with 1 optional press. [CEL] [ACTION
/// MODIFIER] +1 stealth." (1 blood.) The optional press is for the round
/// it is had in (TOM 19960521).
pub static RESIST_EARTHS_GRASP: CardDef = CardDef {
    name: "Resist Earth's Grasp",
    modes: &[
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::OptionalPress, Effect::Press],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Only usable if a minion attempts to block. [obl] The blocking minion
/// gets -1 intercept. [OBL] Burn 1 blood to have that attempt fail; the
/// blocking minion cannot attempt to block this action again." The blood
/// is an effect (ANK 20210226).
pub static STYGIAN_SHROUD: CardDef = CardDef {
    name: "Stygian Shroud",
    modes: &[
        on_attempt!(&[], &[Effect::AttemptingIntercept(-1)]),
        on_attempt!(
            &[Requirement::ActorBloodAtLeast(1)],
            &[Effect::BurnActorBlood(1), Effect::AttemptFails]
        ),
    ],
    ..CARD
};

/// "[obf][pre] Only usable during a bleed action. +1 bleed (limited).
/// [OBF][PRE] Only usable if a minion attempts to block. That attempt fails
/// and the blocking minion cannot attempt to block this action again. The
/// blocking minion's controller can burn 1 pool to cancel this card as it
/// is played."
pub static TRUE_LOVES_FACE: CardDef = CardDef {
    name: "True Love's Face",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        on_attempt!(&[], &[Effect::CancelableForPool(1), Effect::AttemptFails]),
    ],
    ..CARD
};

/// "[obl] +1 stealth. [OBL] As above, and minions without Oblivion must
/// burn 1 blood to attempt to block (allies cannot burn blood)." One
/// already attempting pays or resigns its attempt (LSJ 20031121-2).
pub static WHERE_THE_VEIL_THINS: CardDef = CardDef {
    name: "Where the Veil Thins",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(1), Effect::VeilThins("obl")]),
    ],
    ..CARD
};

/// "Only usable by a ready unlocked vampire other than the acting minion.
/// Only one Veil the Legions can be played each action. [obf] The acting
/// minion gets +1 stealth. [OBF] As above, and this vampire can burn X
/// blood to give the next X actions minions you control perform this turn
/// +1 stealth. Only one Veil the Legions can be played at superior each
/// turn." An action canceled after it is announced still counts as one of
/// the next X (LSJ 20070526).
pub static VEIL_THE_LEGIONS: CardDef = CardDef {
    name: "Veil the Legions",
    modes: &[
        ModeDef {
            limit: Some(Limit::OnePerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::OtherOwnMinion,
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorUnlocked,
                    Requirement::StealthNeeded,
                ],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::OnePerAction),
            terms: Some(Terms::XBlood),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::OtherOwnMinion,
                &[
                    Requirement::ActorVampire,
                    Requirement::ActorUnlocked,
                    Requirement::StealthNeeded,
                    Requirement::NoSuperiorVeilThisTurn,
                ],
                &[Effect::AddStealth(1), Effect::StealthForNextActions],
            )
        },
    ],
    ..CARD
};

/// "Only usable as the action is announced. [dom] Choose a younger vampire.
/// The chosen vampire cannot block this action. [DOM] As above, but choose
/// any vampire."
pub static SEDUCTION: CardDef = CardDef {
    name: "Seduction",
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

/// "Only usable as the action is announced. [dom] Choose a locked vampire.
/// The chosen vampire cannot block this action. [DOM] During this action,
/// minions cannot unlock." (1 blood.) Wakes still work; unlocks after
/// resolution do not (PIB 20150703).
pub static THE_SLEEPING_MIND: CardDef = CardDef {
    name: "Sleeping Mind, The",
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::TargetLocked],
            ),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetCannotBlock],
            )
        },
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::NoUnlockThisAction],
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [dom] Choose a minion. The
/// chosen minion cannot play reaction cards this action. [DOM] As above,
/// and the next reaction card played this action costs +1 blood or life."
/// (Salubri, 1 blood.)
pub static UNLEASHING_THE_BESTIAL_SOUL: CardDef = CardDef {
    name: "Unleashing the Bestial Soul",
    modes: &[
        ModeDef {
            target: target(TargetKind::Minion, &[]),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetNoReactions],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, &[]),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetNoReactions, Effect::NextReactionCosts(1)],
            )
        },
    ],
    ..CARD
};

/// "[obl] +1 stealth. [OBL] Only usable after resolution of a successful
/// action. Put this card on this vampire. Minions without Auspex [aus]
/// cannot perform actions directed at this vampire. During your unlock
/// phase, burn this card."
pub static SHADOW_CLOAK: CardDef = CardDef {
    name: "Shadow Cloak",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[
                Effect::PutOnActor,
                Effect::Layer(Modifier::DirectedOnlyBy(&["aus"])),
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

/// "[obf] +1 stealth. [OBF] Only usable if a bleed would be successful.
/// Instead, the bleed burns no pool, is unsuccessful, and this card is put on
/// this vampire. The next time this vampire is about to successfully bleed the
/// same Methuselah, burn this card and this vampire gets +2 bleed." [OBF] is
/// played in the would-be-successful window, after every other modifier and
/// reaction; only cards of that timing follow it, even canceled (LSJ 19980105,
/// LSJ 20110502, LSJ 20050607); only for a bleed of 1 or more (PIB 20150612).
/// Every copy remembering the prey burns as a later bleed resolves against it
/// (ANK 20200609), after every card (LSJ 19980105).
pub static SPYING_MISSION: CardDef = CardDef {
    name: "Spying Mission",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionWouldBeSuccessful],
            Actor::ActingMinion,
            &[Requirement::IsBleed, Requirement::BleedAmountAtLeast(1)],
            &[Effect::ActionFails, Effect::PutOnActorRemembering],
        ),
    ],
    riders: &[Rider {
        hook: Hook::HostAboutToBleedRemembered,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf, bleed(2, false)],
    }],
    ..CARD
};

/// "[obl] +1 stealth. [OBL] Only usable after resolution of a successful
/// directed action. Put this card on this vampire. During an action
/// directed at the same Methuselah or same set of Methuselahs, this vampire
/// can burn this card to get +1 stealth." Played after resolution, after
/// any combat, still during the action (PIB 20150915, LSJ 19981028, ANK
/// 20190425); the vampire's controller is not part of the remembered set
/// (LSJ 20100527).
pub static SHADOW_CAST: CardDef = CardDef {
    name: "Shadow Cast",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful, Requirement::ActionDirected],
            &[Effect::PutOnActorRemembering],
        ),
    ],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::StealthNeeded,
            Requirement::DirectedAtRemembered,
        ],
        &[Effect::BurnSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "Only usable during a bleed action. [pre][pro] +1 bleed (limited), or +1
/// stealth and +1 bleed (limited). [PRE][PRO] As above, and if the bleed is
/// successful, this vampire can burn 2 of your corruption counters from a
/// minion controlled by the target Methuselah to unlock." Each printed mode
/// splits in two (`lines`): the bleed alone, or with the
/// stealth — only when stealth is needed. Not usable to unlock if the
/// target is ousted by the bleed (ANK 20220210).
pub static REVELATION_OF_THE_SERPENT: CardDef = CardDef {
    name: "Revelation of the Serpent",
    lines: &[0, 0, 1, 1],
    modes: &[
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[LIMITED_BLEED],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::IsBleed, Requirement::StealthNeeded],
            &[Effect::AddStealth(1), LIMITED_BLEED],
        ),
        mode_of(
            &[Window::ActionDuring],
            Actor::ActingMinion,
            &[Requirement::IsBleed],
            &[LIMITED_BLEED, Effect::UnlockForCorruption(2)],
        ),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::IsBleed, Requirement::StealthNeeded],
            &[
                Effect::AddStealth(1),
                LIMITED_BLEED,
                Effect::UnlockForCorruption(2),
            ],
        ),
    ],
    ..CARD
};

/// "[dom][pro] [ACTION MODIFIER] +1 stealth. Allies get -1 intercept.
/// [DOM][PRO] [COMBAT] Only usable before range is determined. This round,
/// this vampire gets +1 strength and 1 optional maneuver, and can prevent 1
/// damage. A vampire can play only one Obedient Flesh each round." (1
/// blood.)
pub static OBEDIENT_FLESH: CardDef = CardDef {
    name: "Obedient Flesh",
    modes: &[
        stealth(&[
            Effect::AddStealth(1),
            Effect::ActionLayer(Modifier::InterceptMod {
                younger_than: 0,
                n: -1,
            }),
        ]),
        ModeDef {
            limit: Some(Limit::PerRound),
            ..mode_of(
                &[Window::CombatBeforeRange],
                Actor::Combatant,
                &[Requirement::ActorVampire],
                &[
                    Effect::StrengthThisRound(1),
                    Effect::OptionalManeuver,
                    Effect::PreventThisRound(1),
                ],
            )
        },
    ],
    ..CARD
};

/// "[pro] [ACTION MODIFIER] +1 stealth. [PRO] [COMBAT] Strike: combat
/// ends." (1 blood.)
pub static RAPID_CHANGE: CardDef = CardDef {
    name: "Rapid Change",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [dom] +1 bleed (limited). [DOM] +2
/// bleed (limited)."
pub static THREATS: CardDef = CardDef {
    name: "Threats",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsBleed], &[bleed(2, true)]),
    ],
    ..CARD
};

/// "Only usable as an action to recruit or employ a wraith or zombie is
/// announced. [obl] +1 stealth, even if stealth is not yet needed. [OBL] As
/// above, and if the action is successful, this vampire can burn 1 blood to
/// unlock after action resolution."
pub static PATHS_IN_TWO_WORLDS: CardDef = CardDef {
    name: "Paths in Two Worlds",
    modes: &[
        ModeDef {
            waives_needed: true,
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[WRAITH_OR_ZOMBIE],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            waives_needed: true,
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[WRAITH_OR_ZOMBIE],
                &[Effect::AddStealth(1), Effect::UnlockForBloodIfSuccessful(1)],
            )
        },
    ],
    ..CARD
};

const WRAITH_OR_ZOMBIE: Requirement =
    Requirement::RecruitingSubtype(&[Label::Wraith, Label::Zombie]);

/// "[cel] or [for] +1 stealth. [CEL] or [FOR] Only usable if a minion
/// attempts to block. That attempt fails and the blocking minion cannot
/// attempt to block this action again." (1 blood; Path of Power and the
/// Inner Voice.) Played, it requires the Discipline used (LSJ 20011204-3).
pub static RELENTLESSNESS: CardDef = CardDef {
    name: "Relentlessness",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::StealthNeeded],
            &[Effect::AddStealth(1)],
        ),
        on_attempt!(&[], &[Effect::AttemptFails]),
    ],
    ..CARD
};

/// "Requires an archbishop, priscus, cardinal or regent. Only usable during
/// the polling step of a political action before votes and ballots are
/// cast. Non-Sabbat vampires cannot cast votes or ballots during this
/// referendum." Not in a referendum passing automatically (PIB 20150105):
/// it has no polling step.
pub static PRIVATE_AUDIENCE: CardDef = CardDef {
    name: "Private Audience",
    modes: &[mode_of(
        &[Window::Referendum],
        Actor::ActingMinion,
        &[
            Requirement::ActorTitleIn(&[
                TitleClass::Archbishop,
                TitleClass::Priscus,
                TitleClass::Cardinal,
                TitleClass::Regent,
            ]),
            Requirement::PollingStep,
            Requirement::NoVotesCast,
        ],
        &[Effect::BarNonSectVotes(Sect::Sabbat)],
    )],
    ..CARD
};

/// "[pot] or [pre] Minions must burn 1 blood or life to attempt to block
/// this action. [POT] or [PRE] As above, and minions get -1 intercept."
/// (Path of Power and the Inner Voice.) Any time during the action before
/// resolution, no block attempt needed (LSJ 20020612); a minion already
/// attempting pays nothing (LSJ 20031121-2); played, it requires the
/// Discipline used (LSJ 20011204-3).
pub static UNTHINKABLE_HUMILIATION: CardDef = CardDef {
    name: "Unthinkable Humiliation",
    modes: &[
        modifier(&[], &[Effect::BlockToll(1)]),
        modifier(
            &[],
            &[
                Effect::BlockToll(1),
                Effect::ActionLayer(Modifier::InterceptMod {
                    younger_than: u8::MAX,
                    n: -1,
                }),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [obf] or [pre] Minions must
/// burn 1 blood to attempt to block this action. [OBF] or [PRE] As above,
/// and choose a vampire. The chosen vampire cannot block this action." (1
/// blood; Path of Cathari.) Blood only: an ally cannot attempt
/// (spec §5.5.1); a minion already attempting pays nothing (LSJ 20031121-2).
pub static SEEDS_OF_TERROR: CardDef = CardDef {
    name: "Seeds of Terror",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::BlockTollBlood(1)],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetVampire]),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::BlockTollBlood(1), Effect::TargetCannotBlock],
            )
        },
    ],
    ..CARD
};

/// "[cel] or [pre] +1 stealth. [CEL] or [PRE] +1 bleed (limited), or +1
/// stealth and +1 bleed (limited)." (Path of Cathari.) The superior mode
/// splits in two (`lines`), with the stealth only when
/// needed; the bleed only on a bleed.
pub static SUBVERSION: CardDef = CardDef {
    name: "Subversion",
    lines: &[0, 1, 1],
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[Requirement::IsBleed, Requirement::StealthNeeded],
            &[Effect::AddStealth(1), LIMITED_BLEED],
        ),
    ],
    ..CARD
};

/// "[cel] or [obf] Strike: dodge. [CEL] or [OBF] +1 stealth." (Path of
/// Cathari.) A combat card at basic, an action modifier at superior.
pub static SWIFT_COVER: CardDef = CardDef {
    name: "Swift Cover",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "[vic] [ACTION MODIFIER] +1 stealth. [VIC] [COMBAT] Strike: dodge."
pub static PLASMIC_FORM: CardDef = CardDef {
    name: "Plasmic Form",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Combatant,
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
    ],
    ..CARD
};

/// "[obf] +1 stealth. [thn] +1 stealth, and put this card on this vampire.
/// During any action after this one, this vampire can burn this card to get
/// +1 stealth. [THN] As [thn] above, but for +2 stealth this action." Each
/// stealth only when needed (rules-qa 3.2); several copies, each its own.
pub static UNDER_MY_SKIN: CardDef = CardDef {
    name: "Under My Skin",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(1), Effect::PutOnActor]),
        stealth(&[Effect::AddStealth(2), Effect::PutOnActor]),
    ],
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            Requirement::ActorActing,
            Requirement::StealthNeeded,
            Requirement::EnteredBeforeThisAction,
        ],
        &[Effect::BurnSelf, Effect::AddStealth(1)],
    )],
    ..CARD
};

/// "[aus] [REACTION] Only usable if a younger vampire is acting. +1
/// intercept. [dai] [REACTION] +1 intercept, with an additional +1
/// intercept if the acting minion has any corruption counters. [DAI]
/// [ACTION MODIFIER] Only usable during a bleed action. +2 bleed (limited).
/// Minions with any corruption counters get -1 intercept." One type as
/// played (PIB 20150924-2); anyone's counters, read live; the malus for
/// the action, any Methuselah's minions.
pub static SENSE_THE_SIN: CardDef = CardDef {
    name: "Sense the Sin",
    modes: &[
        intercept(
            &[Requirement::ActingYounger, Requirement::InterceptNeeded],
            &[Effect::AddIntercept(1)],
        ),
        intercept(
            &[Requirement::InterceptNeeded],
            &[
                Effect::AddIntercept(1),
                Effect::If {
                    on: On::Acting,
                    requires: &[Requirement::TargetCorrupted],
                    then: &Effect::AddIntercept(1),
                },
            ],
        ),
        modifier(
            &[Requirement::IsBleed],
            &[
                bleed(2, true),
                Effect::ActionLayer(Modifier::CorruptedInterceptMod(-1)),
            ],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] [ACTION MODIFIER] Only usable as the action is announced.
/// +1 stealth, even if stealth is not yet needed. [ABO] [ACTION
/// MODIFIER][COMBAT] Only usable when this vampire burns a minion
/// controlled by your prey, either in combat or as a Ⓓ action. Your prey
/// burns two pool. A vampire may play only one Predator's Transformation at
/// superior each action." The reflex by any ready vampire it is played on,
/// locked too, its cost paid (ANK 20260216); [ABO] at the end of the
/// round of the burn, or after the directed action's resolution (ANK
/// 20220507: an action that ends up burning an ally counts). Modes: the
/// reflex, the stealth, [ABO] in combat, [ABO] after an action.
pub static PREDATORS_TRANSFORMATION: CardDef = CardDef {
    name: "Predator's Transformation",
    lines: &[0, 1, 2, 2],
    modes: &[
        ABO_REFLEX,
        ModeDef {
            waives_needed: true,
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..combat(
                &[Window::CombatEndOfRound],
                &[Requirement::ActorBurnedPreyMinion],
                &[Effect::PreyBurnsPool(2)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActorBurnedPreyMinion],
                &[Effect::PreyBurnsPool(2)],
            )
        },
    ],
    ..CARD
};

/// "Only usable during a bleed action. [nec] Remove thirteen cards in the
/// target Methuselah's ash heap from the game to get +1 bleed (limited).
/// [aus][nec] As [nec] above, but remove only seven cards. [AUS][NEC] As
/// [aus][nec] above, but for +2 bleed (limited)." The player chooses the
/// cards (LSJ 20090710), removed as it resolves (PIB 20120525).
pub static TROCHOMANCY: CardDef = CardDef {
    name: "Trochomancy",
    modes: &[
        modifier(
            &[Requirement::IsBleed, Requirement::BleedTargetAshAtLeast(13)],
            &[Effect::RemoveBleedTargetAshCards(13), bleed(1, true)],
        ),
        modifier(
            &[Requirement::IsBleed, Requirement::BleedTargetAshAtLeast(7)],
            &[Effect::RemoveBleedTargetAshCards(7), bleed(1, true)],
        ),
        modifier(
            &[Requirement::IsBleed, Requirement::BleedTargetAshAtLeast(7)],
            &[Effect::RemoveBleedTargetAshCards(7), bleed(2, true)],
        ),
    ],
    ..CARD
};

/// "[nec] [ACTION MODIFIER] +1 stealth. [NEC] [REACTION] +1 intercept." (1
/// blood.)
pub static SPECTRAL_DIVINATION: CardDef = CardDef {
    name: "Spectral Divination",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
    ],
    ..CARD
};

/// "[obf][pot] [COMBAT] Maneuver, only usable to get to close range, or
/// press, only usable to continue combat. [OBF][POT] [ACTION MODIFIER] Only
/// usable after a combat resulting from a block. Not usable if the blocking
/// minion is ready. This vampire burns 1 blood to continue the action as if
/// unblocked." The basic version splits in two (`lines`); the
/// superior one after combat, ordered among the after-combat effects (ANK
/// 20230314), not by a slave that took the combat (ANK 20200114), its blood
/// an effect (ANK 20210226); not once its vampire went to torpor in the
/// action (ANK 20220218, LSJ 20090325-2: Warsaw Station).
pub static SHADOW_BOXING: CardDef = CardDef {
    name: "Shadow Boxing",
    lines: &[0, 0, 1],
    modes: &[
        combat(
            &[Window::CombatDetermineRange],
            &[Requirement::ManeuverToClose],
            &[Effect::Maneuver],
        ),
        combat(
            &[Window::CombatPress],
            &[Requirement::NoContinuePress],
            &[Effect::Press],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::CombatFromBlock,
                Requirement::BlockerNotReady,
                Requirement::NoSlaveTookCombat,
                Requirement::ActorReady,
                Requirement::ActorStayedReady,
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::ContinueAfterResolution],
        ),
    ],
    ..CARD
};

/// "Only usable when the action is announced. [san] Lock X other ready
/// Blood Brothers you control of the same circle as this one to give this
/// Blood Brother +X stealth (even if stealth is not yet needed). If the
/// action is successful, you may unlock one of those Blood Brothers. [SAN]
/// As above, but unlock an additional one of those Blood Brothers if the
/// action is successful." The Blood Brothers picked as it is played, Pass
/// ending the picks (X = 0 a legal no-op, rules-qa 17.4).
pub static SHELL_GAME: CardDef = CardDef {
    name: "Shell Game",
    modes: &[
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::OthersUnlocked)),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::ActorClan("Blood Brother")],
                &[
                    Effect::LockPicks,
                    Effect::StealthPerPick,
                    Effect::UnlockPicksIfSuccessful(1),
                ],
            )
        },
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::OthersUnlocked)),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::ActorClan("Blood Brother")],
                &[
                    Effect::LockPicks,
                    Effect::StealthPerPick,
                    Effect::UnlockPicksIfSuccessful(2),
                ],
            )
        },
    ],
    ..CARD
};

/// "Only usable after this Blood Brother gains blood. [san] [COMBAT] Choose
/// another ready Blood Brother of the same circle. The chosen Blood Brother
/// gains the same amount of blood. [SAN] [ACTION MODIFIER] As above, but
/// usable as an action modifier." The gain read between decisions
/// (LSJ 20100206-2), a strike's as the strikes end, an end-of-round one
/// (Taste of Vitae) at the round's end; [SAN] in combat too, and
/// during an action after its resolution (LSJ 20100325); again on the same
/// gain (LSJ 20100206-2); several gains, the one it answers chosen (LSJ
/// 20100203). The chosen any Methuselah's.
pub static SLAKE_THE_THIRST: CardDef = CardDef {
    name: "Slake the Thirst",
    // [SAN]: as the combat card, or as an action modifier.
    lines: &[0, 1, 1],
    modes: &[
        ModeDef {
            target: SLAKE_TARGET,
            terms: Some(Terms::ActorGain),
            ..combat(
                &[Window::CombatUntimed, Window::CombatEndOfRound],
                &[Requirement::ActorGainedBlood],
                &[Effect::TargetGainsActorGain],
            )
        },
        ModeDef {
            target: SLAKE_TARGET,
            terms: Some(Terms::ActorGain),
            ..combat(
                &[Window::CombatUntimed, Window::CombatEndOfRound],
                &[Requirement::ActorGainedBlood],
                &[Effect::TargetGainsActorGain],
            )
        },
        ModeDef {
            target: SLAKE_TARGET,
            terms: Some(Terms::ActorGain),
            windows: &[
                Window::ActionDuring,
                Window::ActionAfterResolution,
                Window::ActionAfterDiablerie,
            ],
            ..modifier(
                &[Requirement::ActorGainedBlood],
                &[Effect::TargetGainsActorGain],
            )
        },
    ],
    ..CARD
};

const SLAKE_TARGET: Option<TargetSpec> = target(
    TargetKind::Minion,
    &[
        Requirement::TargetVampire,
        Requirement::ActorReady,
        Requirement::TargetSameCircle { sanguinus: true },
    ],
);

/// "[san] Only usable as a bleed action is announced. Choose X ready Blood
/// Brothers you control with 1 or more blood of the same circle as this
/// Blood Brother, including this Blood Brother. Each chosen Blood Brother
/// burns 1 blood. +X bleed (limited). [SAN] As above, but usable any time
/// before the action is resolved."
pub static WALK_OF_CAINE: CardDef = CardDef {
    name: "Walk of Caine",
    modes: &[
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::WithBloodSelfIncluded)),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[
                    Requirement::IsBleed,
                    Requirement::ActorClan("Blood Brother"),
                ],
                &[Effect::PicksBurnBlood, Effect::BleedPerPick],
            )
        },
        ModeDef {
            terms: Some(Terms::CirclePicks(CirclePick::WithBloodSelfIncluded)),
            windows: &[Window::ActionAsAnnounced, Window::ActionDuring],
            ..modifier(
                &[
                    Requirement::IsBleed,
                    Requirement::ActorClan("Blood Brother"),
                ],
                &[Effect::PicksBurnBlood, Effect::BleedPerPick],
            )
        },
    ],
    ..CARD
};

/// "[obt] +1 stealth. [OBT] +2 stealth." (1 blood.)
pub static SHADOW_PLAY: CardDef = CardDef {
    name: "Shadow Play",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(2)]),
    ],
    ..CARD
};

/// "[obt] +1 stealth, not usable during a bleed action. [OBT] +1 stealth."
pub static SHROUD_OF_NIGHT: CardDef = CardDef {
    name: "Shroud of Night",
    modes: &[
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::NotBleed],
            ..stealth(&[Effect::AddStealth(1)])
        },
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "[dom][obt] +1 stealth. [DOM][OBT] As above, and this vampire can
/// strike: combat ends during the first round of the resulting combat if
/// they are blocked." (Memory Rift [pre]'s rider.)
pub static SHROUD_OF_ABSENCE: CardDef = CardDef {
    name: "Shroud of Absence",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::CombatEndsFirstRound),
        ]),
    ],
    ..CARD
};

/// "[obt] +1 stealth. [OBT] As above, and minions without Obtenebration
/// [obt] must burn 1 blood to attempt to block (allies cannot burn blood)."
/// (1 blood.) One already attempting pays or resigns its attempt (LSJ
/// 20031121-2), as under Where the Veil Thins.
pub static TENEBROUS_FORM: CardDef = CardDef {
    name: "Tenebrous Form",
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[Effect::AddStealth(1), Effect::VeilThins("obt")]),
    ],
    ..CARD
};

/// "Requires an Anarch. [obt] Only usable if this Anarch is blocked, before
/// block resolution. The blocking minion burns 2 blood or life. [pot] Only
/// usable during a bleed action. +1 bleed that does not count against the
/// limit. [pre] Only usable during a bleed action. +1 bleed (limited), or
/// +1 stealth and +1 bleed (limited)." (1 blood.) [pre] splits in two
/// (`lines`): the bleed alone, or with the stealth — when
/// stealth is needed (ANK 20171023, RTR 19941109: during a bleed only).
/// [pot]'s unlimited bleed goes with a limited one, before or after (LSJ
/// 20100218, RTR 20180511-2); played, it requires the Discipline used
/// (LSJ 20011204-3, PIB 20130704).
pub static POWER_OF_ONE: CardDef = CardDef {
    name: "Power of One",
    lines: &[0, 1, 2, 2],
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[ANARCH],
            &[Effect::BlockerBurnsBloodOrLife(2)],
        ),
        modifier(&[ANARCH, Requirement::IsBleed], &[bleed(1, false)]),
        modifier(&[ANARCH, Requirement::IsBleed], &[LIMITED_BLEED]),
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::ActingMinion,
            &[ANARCH, Requirement::IsBleed, Requirement::StealthNeeded],
            &[Effect::AddStealth(1), LIMITED_BLEED],
        ),
    ],
    ..CARD
};

const NI_DIEU_ANI: Effect = Effect::IfBlocks(BlockRider::OpponentNoManeuver);

const NI_DIEU_FOR: Effect = Effect::VampireBlockToll(1);

const NI_DIEU_VIC: Effect = Effect::IfBlocks(BlockRider::Strength(1));

const fn ni_dieu(effects: &'static [Effect]) -> ModeDef {
    mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[ANARCH],
        effects,
    )
}

/// "Requires an Anarch. Only usable as the action is announced. More than
/// one Discipline can be used to play this card. [ani] If this action is
/// blocked, the opposing minion cannot maneuver during the resulting
/// combat. [for] Vampires must burn 1 blood to attempt to block this
/// action. [vic] If this action is blocked, this Anarch gets +1 strength
/// during the resulting combat." Modes: [ani], [for], [vic], then each
/// larger set (LSJ 20011204-3, PIB 20130704); before the modifiers not
/// played as the action is announced (ANK 20190425), the action card
/// replaced first (ANK 20181208). [for]: vampires only — an ally attempts
/// for free.
pub static NI_DIEU_NI_MAITRE: CardDef = CardDef {
    name: "Ni Dieu ni Maître",
    modes: &[
        ni_dieu(&[NI_DIEU_ANI]),
        ni_dieu(&[NI_DIEU_FOR]),
        ni_dieu(&[NI_DIEU_VIC]),
        ni_dieu(&[NI_DIEU_ANI, NI_DIEU_FOR]),
        ni_dieu(&[NI_DIEU_ANI, NI_DIEU_VIC]),
        ni_dieu(&[NI_DIEU_FOR, NI_DIEU_VIC]),
        ni_dieu(&[NI_DIEU_ANI, NI_DIEU_FOR, NI_DIEU_VIC]),
    ],
    ..CARD
};

/// "Requires an Anarch. Only usable after resolution of a successful
/// directed action. Put this card in play. You can burn this card during
/// the polling step of a political action to get +2 votes." The votes the
/// Methuselah's, for or against.
pub static PROPAGANDA_OF_THE_DEED: CardDef = CardDef {
    name: "Propaganda of the Deed",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[
            ANARCH,
            Requirement::ActionSuccessful,
            Requirement::ActionDirected,
        ],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[Requirement::PollingStep],
            &[
                Effect::BurnSelf,
                Effect::MethuselahVotes { n: 2, favor: true },
            ],
        ),
        mode_of(
            &[Window::Referendum],
            Actor::Controller,
            &[Requirement::PollingStep],
            &[
                Effect::BurnSelf,
                Effect::MethuselahVotes { n: 2, favor: false },
            ],
        ),
    ],
    ..CARD
};

/// "Usable by a ready unlocked vampire other than the acting minion. [dem]
/// Cancel a non-combat card requiring Dementation [dem], Dominate [dom] or
/// Presence [pre] as it is played, and its cost is not paid. Lock this
/// vampire. [DEM] As above, but do not lock this vampire." (1 blood.) As a
/// reaction, or as an action modifier by another minion of the acting
/// Methuselah (LSJ 20090425, LSJ 19990425): each version splits in two
/// (`lines`). A card requiring one of them as played (PIB
/// 20130704); any action card too — a political action, a recruit (ANK
/// 20200813-2) — the action then not taken (rulebook "Cancel a card").
pub static TOUCH_OF_CLARITY: CardDef = CardDef {
    name: "Touch of Clarity",
    lines: &[0, 0, 1, 1],
    modes: &[
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            TOUCH_OF_CLARITY_PLAYED,
            &[Effect::CancelPlayed { refund: true }, Effect::LockActor],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::OtherOwnMinion,
            TOUCH_OF_CLARITY_OWN,
            &[Effect::CancelPlayed { refund: true }, Effect::LockActor],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::ReactingMinion,
            TOUCH_OF_CLARITY_PLAYED,
            &[Effect::CancelPlayed { refund: true }],
        ),
        mode_of(
            &[Window::CardAsPlayed],
            Actor::OtherOwnMinion,
            TOUCH_OF_CLARITY_OWN,
            &[Effect::CancelPlayed { refund: true }],
        ),
    ],
    ..CARD
};

const TOUCH_OF_CLARITY_PLAYED: &[Requirement] = &[
    Requirement::ActorUnlocked,
    Requirement::ActorVampire,
    Requirement::PlayedNotCardType(CardType::Combat),
    Requirement::AnyOf(&[
        &[Requirement::PlayedRequiresDiscipline("dem")],
        &[Requirement::PlayedRequiresDiscipline("dom")],
        &[Requirement::PlayedRequiresDiscipline("pre")],
    ]),
];

const TOUCH_OF_CLARITY_OWN: &[Requirement] = &[
    Requirement::ActorUnlocked,
    Requirement::ActorVampire,
    Requirement::PlayedNotCardType(CardType::Combat),
    Requirement::AnyOf(&[
        &[Requirement::PlayedRequiresDiscipline("dem")],
        &[Requirement::PlayedRequiresDiscipline("dom")],
        &[Requirement::PlayedRequiresDiscipline("pre")],
    ]),
];

/// "Only usable when the action is announced. [tha] Reaction cards that
/// require Dominate [dom] or Presence [pre] do not affect this vampire for the
/// duration of this action. [THA] As above, and for the remainder of this
/// action, minions opposing this vampire in combat cannot play cards that
/// require Dominate or Presence." (2 blood.) Bleed redirection included (LSJ
/// 20010621, LSJ 20010830); in the polling step, such a reaction neither
/// chooses it nor lowers its votes (LSJ 20010621); before the modifiers not
/// played as the action is announced (ANK 20190425), the action card replaced
/// first (ANK 20181208).
pub static PERFECT_CLARITY: CardDef = CardDef {
    name: "Perfect Clarity",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::PerfectClarity { superior: false }],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::PerfectClarity { superior: true }],
        ),
    ],
    ..CARD
};

/// "[pre] Only usable as the action is announced. If this action is
/// blocked, this vampire gets 1 optional maneuver, only usable to get to
/// long range, during the resulting combat. [obe] +1 stealth. [OBE] Put
/// this card on this vampire. This vampire gets +1 stealth. Burn this card
/// if this vampire is in torpor. This vampire cannot have or play another
/// Repulsion." [OBE] even if the stealth is not needed (LSJ 20011214-2);
/// [pre] before modifiers not played as announced (ANK 20190425).
pub static REPULSION: CardDef = CardDef {
    name: "Repulsion",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActorWithout(Holding::Named("Repulsion"))],
            &[Effect::IfBlocks(BlockRider::ManeuverToLong)],
        ),
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::ActorWithout(Holding::Named("Repulsion")),
            ],
            ..stealth(&[Effect::AddStealth(1)])
        },
        ModeDef {
            requires: &[Requirement::ActorWithout(Holding::Named("Repulsion"))],
            waives_needed: true,
            ..stealth(&[
                Effect::PutOnActor,
                Effect::Layer(Modifier::Bearer {
                    stat: Stat::Stealth,
                    n: 1,
                    during: &[],
                    who: Bearer::Any,
                }),
            ])
        },
    ],
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// The Tainted Spring requirement: an action to recruit or employ an
/// animal.
const ANIMAL: Requirement = Requirement::RecruitingSubtype(&[Label::Animal]);

/// "Only usable as an action to recruit or employ an animal is announced.
/// [ani] If this action is successful, the animal gets +1 strength (for an
/// ally) or inflicts +1 damage (for damage-dealing retainers). [ANI] As
/// above, and the animal gets 1 additional starting life." (1 blood.) The
/// extra damage inherits the base damage's properties (TOM 19960225).
pub static TAINTED_SPRING: CardDef = CardDef {
    name: "Tainted Spring",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[ANIMAL],
            &[Effect::AnimalBoostIfSuccessful { n: 1, life: 0 }],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[ANIMAL],
            &[Effect::AnimalBoostIfSuccessful { n: 1, life: 1 }],
        ),
    ],
    ..CARD
};

/// "Only usable after resolution of a successful directed action. This
/// vampire gains 1 blood and you gain 1 pool." (Brujah antitribu.)
pub static SPOILS_OF_WAR: CardDef = CardDef {
    name: "Spoils of War",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingMinion,
        &[Requirement::ActionSuccessful, Requirement::ActionDirected],
        &[Effect::BloodToActing(1), Effect::GainPool(1)],
    )],
    ..CARD
};

/// "Only usable during a referendum. Usable by a locked vampire. Title. Put
/// this card on this Laibon Osebo to represent the unique Laibon title of
/// Osebo Kholo (worth 2 votes). Not usable if there are any older ready
/// untitled Laibon Osebo. Whenever this vampire is not a ready Laibon Osebo
/// or there is an older ready untitled Laibon Osebo, move this card to (one
/// of) the oldest ready untitled Laibon Osebo (if any)." Not during a
/// referendum passing automatically (PIB 20150105, LSJ 19980107: no polling
/// step). As an action modifier by the acting vampire, a reaction by
/// another.
pub static OSEBO_KHOLO: CardDef = CardDef {
    name: "Osebo Kholo",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::Referendum],
            Actor::ActingMinion,
            OSEBO_KHOLO_REQUIRES,
            OSEBO_KHOLO_EFFECTS,
        ),
        mode_of(
            &[Window::Referendum],
            Actor::ReactingMinion,
            OSEBO_KHOLO_REQUIRES_LOCKED,
            OSEBO_KHOLO_EFFECTS,
        ),
    ],
    ..CARD
};

const OSEBO_KHOLO_REQUIRES: &[Requirement] = &[
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Osebo",
        sect: Sect::Laibon,
    },
];

const OSEBO_KHOLO_REQUIRES_LOCKED: &[Requirement] = &[
    Requirement::MayBeLocked,
    Requirement::AnyPollingStep,
    Requirement::ActorSectIn(&[Sect::Laibon]),
    Requirement::NoOlderReadyUntitled {
        clan: "Osebo",
        sect: Sect::Laibon,
    },
];

const OSEBO_KHOLO_EFFECTS: &[Effect] = &[
    Effect::PutOnActor,
    Effect::RepresentsTitle(crate::crypt::Title::Laibon {
        name: "Osebo Kholo",
        votes: 2,
    }),
    Effect::MovesToOldestUntitled {
        clan: "Osebo",
        sect: Sect::Laibon,
    },
];

/// "Only usable if a minion attempts to block. [pot] Cancel the action and
/// unlock this vampire. (The action is not blocked. Do not lock the
/// blocking minion.) [tem] As [pot] above, and if an action card was
/// played, take it back in your hand (discard down afterward). [TEM] As
/// [tem] above, and this vampire gets +1 stealth during their next action
/// this turn." (1 blood.) Nothing more played, the action ending at once
/// (RTR 20180719); not resolved: the same action may be taken again unless
/// blocked and continued before (LSJ 20070709, ANK 20210124); still taken
/// (ANK 20210124).
pub static TANGLE_ATROPOS_HAND: CardDef = CardDef {
    name: "Tangle Atropos' Hand",
    modes: &[
        on_attempt!(&[], &[Effect::CancelAction, Effect::UnlockActor]),
        on_attempt!(
            &[],
            &[
                Effect::CancelAction,
                Effect::UnlockActor,
                Effect::ActionCardToHand,
            ]
        ),
        on_attempt!(
            &[],
            &[
                Effect::CancelAction,
                Effect::UnlockActor,
                Effect::ActionCardToHand,
                Effect::StealthOnNextAction(1),
            ]
        ),
    ],
    ..CARD
};

/// Taking the Skin: Minion's skin: on this vampire, unlocking it, a bleed
/// more this turn, +1 bleed and +1 stealth when bleeding until the discard
/// phase.
const SKIN_EFFECTS: &[Effect] = &[
    Effect::PutOnActorNow,
    Effect::UnlockActor,
    Effect::MayBleedAgainThisTurn,
    Effect::Layer(Modifier::Bearer {
        stat: Stat::Bleed,
        n: 1,
        during: &[ActionKind::Bleed],
        who: Bearer::Any,
    }),
    Effect::Layer(Modifier::Bearer {
        stat: Stat::Stealth,
        n: 1,
        during: &[ActionKind::Bleed],
        who: Bearer::Any,
    }),
];

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Skin. Play when this vampire burns a minion. Put this card
/// on this vampire and unlock him or her. This vampire may bleed an
/// additional time this turn and gets +1 bleed and +1 stealth when
/// bleeding. Burn this card during your discard phase. A minion can have
/// only one skin." Predator's Transformation's reflex (the canceled card
/// still played, its cost paid: ANK 20190104, ANK 20260216) and moments:
/// in combat the opponent burned it (LSJ 20090922), by the action, not a
/// referendum's or a side effect's burn (RTR 19960124, ANK 20220916),
/// before a diablerie's blood hunt (RTR 19991206); the extra bleed past the
/// once-a-turn cap (spec §3.5.2). The pool's only skin.
pub static TAKING_THE_SKIN_MINION: CardDef = CardDef {
    name: "Taking the Skin: Minion",
    lines: &[0, 1, 1],
    modes: &[
        ABO_REFLEX,
        ModeDef {
            limit: Some(Limit::PerAction),
            ..combat(
                &[Window::CombatEndOfRound],
                &[
                    Requirement::ActorBurnedMinion,
                    Requirement::ActorWithout(Holding::Named("Taking the Skin: Minion")),
                    Requirement::ActorWithout(Holding::Named("Taking the Skin: Vulture")),
                ],
                SKIN_EFFECTS,
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionAfterResolution, Window::ActionAfterDiablerie],
                Actor::ActingMinion,
                &[
                    Requirement::ActorBurnedMinion,
                    Requirement::ActorWithout(Holding::Named("Taking the Skin: Minion")),
                    Requirement::ActorWithout(Holding::Named("Taking the Skin: Vulture")),
                ],
                SKIN_EFFECTS,
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

/// Pocket Out of Time's "after each combat this action": 1 blood of the
/// vampire it is on, a new combat with the opposing minion.
const POCKET_OUT_OF_TIME_COMBAT: ModeDef = mode_of(
    &[Window::ActionAfterResolution],
    Actor::Host,
    &[
        Requirement::ActorActing,
        Requirement::LastCombatantsReady,
        Requirement::NoCombatQueued,
        Requirement::HostBloodAtLeast(1),
    ],
    &[Effect::HostBurnBlood(1), Effect::QueueCombatWithLast],
);

/// "[obt] Burn 1 blood to get +1 stealth. [tem] +1 stealth. [TEM] Usable
/// after combat. After each combat this action, this vampire can burn 1
/// blood to start a new combat with the opposing minion (if both
/// combatants are still ready)." The [obt] blood is no cost (ANK
/// 20210226); [TEM] playable during the action or after combat, on the
/// vampire until it ends; its new-combat ability not with a combat queued
/// (RTR 20020501) nor either combatant not ready (ANK 20220429).
pub static POCKET_OUT_OF_TIME: CardDef = CardDef {
    name: "Pocket Out of Time",
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            ..stealth(&[Effect::BurnActorBlood(1), Effect::AddStealth(1)])
        },
        stealth(&[Effect::AddStealth(1)]),
        mode_of(
            &[Window::ActionDuring, Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionDuringOrHadCombat],
            &[Effect::PutOnActorNowStacking, Effect::BurnAtActionEnd],
        ),
    ],
    abilities: &[POCKET_OUT_OF_TIME_COMBAT],
    ..CARD
};

/// "Only usable after a combat involving this Assamite and a minion with a
/// contract. Only usable if this Assamite has been chosen for that
/// contract. Only usable if the opposing minion is not ready and this
/// Assamite is ready. Usable by a locked vampire. This Assamite gains
/// enough blood to reach full capacity. Burn the contract if it is still in
/// play." (Banu Haqim.) The contract as the combat began, burned since or
/// its minion burned (PIB 20150512); after combat ends, ordered among the
/// after-resolution effects (ANK 20230314).
pub static PROVISION_OF_THE_SILSILA: CardDef = CardDef {
    name: "Provision of the Silsila",
    modes: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::ActingOrReactingMinion,
        &[
            Requirement::MayBeLocked,
            Requirement::ActorFoughtItsContractsMinion,
        ],
        &[Effect::ActorBloodToCapacity, Effect::BurnRememberedContract],
    )],
    ..CARD
};

/// "Only usable if this Giovanni is about to enter combat with a Camarilla
/// vampire, or is the target of a Camarilla vampire's directed action, or
/// during the polling step of a political action called by a Camarilla vampire
/// in the terms of which this Giovanni is chosen. Usable by a locked Giovanni.
/// End the action. (Do not lock this vampire if they are blocking.)"
/// (Giovanni.) The action ends unsuccessfully at once, nothing more played
/// (RTR 20180719, ANK 20200207), the acting vampire left locked; Obedience's
/// moments for the combat (ANK 20200702) and before a combat Psyche! queued
/// (LSJ 19991025), the acting Giovanni's own when blocked or before such a
/// combat; never in a referendum passing automatically (PIB 20150105: no
/// polling step).
pub static PROMISE_OF_1528: CardDef = CardDef {
    name: "Promise of 1528",
    lines: &[0, 0, 0, 0, 0],
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::BlockingActingOfSect(Sect::Camarilla),
            ],
            &[Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocked, Window::ActionQueuedCombat],
            Actor::ActingMinion,
            &[Requirement::BlockedByVampireOfSect(Sect::Camarilla)],
            &[Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ActionBlocksDeclined, Window::ActionQueuedCombat],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::FoughtByActingOfSect(Sect::Camarilla),
            ],
            &[Effect::EndBlockedActionLocked],
        ),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::TargetOfActingOfSect(Sect::Camarilla),
            ],
            &[Effect::EndBlockedActionLocked],
        ),
        polling_mode!(
            Actor::ReactingMinion,
            &[
                Requirement::MayBeLocked,
                Requirement::PollingStep,
                Requirement::ActingSectIn(&[Sect::Camarilla]),
                Requirement::TermsChoseActor,
            ],
            &[Effect::FailReferendum]
        ),
    ],
    ..CARD
};

/// "[obt] Burn 1 blood to get +1 stealth. [myt] +1 stealth. [MYT] As [myt]
/// above, and this vampire can choose to cancel the resulting combat if
/// this action is blocked." The [obt] blood is no cost (ANK 20210226); the
/// stealth only when needed (rules-qa 3.2), [MYT]'s cancel with it; the
/// combat canceled, the action stays blocked.
pub static STONE_TRAVEL: CardDef = CardDef {
    name: "Stone Travel",
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::ActorBloodAtLeast(1),
            ],
            ..stealth(&[Effect::BurnActorBlood(1), Effect::AddStealth(1)])
        },
        stealth(&[Effect::AddStealth(1)]),
        stealth(&[
            Effect::AddStealth(1),
            Effect::MayCancelCombatIfBlocked {
                blood: 0,
                unlock: false,
                untitled_blocker: false,
            },
        ]),
    ],
    ..CARD
};

/// "Requires a non-titled non-Anarch vampire. Put this card on this
/// vampire. This vampire is considered Anarch. Burn this card if this
/// vampire changes sect." (1 blood; burn option.) An actual sect change
/// (LSJ 20100811), live for the action's requirements (ANK 20210124), not
/// an action making the vampire Anarch (ANK 20180125); its burn option
/// barred by a torpid such vampire too (LSJ 20091204).
pub static THE_RED_QUESTION: CardDef = CardDef {
    name: "Red Question, The",
    modes: &[mode_of(
        &[Window::ActionDuring],
        Actor::ActingMinion,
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
        &[
            Effect::PutOnActor,
            Effect::ActorBecomesSect(Sect::Anarch),
            Effect::Layer(Modifier::SectBound(Sect::Anarch)),
        ],
    )],
    ..CARD
};

/// "Only usable after resolution of an unsuccessful action. [cel] Unlock
/// this vampire at the end of the turn. [CEL] Unlock this vampire." Blocked
/// or failed (RTR 20180719), never fizzled (ANK 20220218); after any
/// combat, from torpor too (LSJ 20030130); [cel] in torpor too.
pub static ZEPHYR: CardDef = CardDef {
    name: "Zephyr",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionUnsuccessful],
            &[Effect::ActorLasting(
                Lasting::UnlockAtEndOfTurn,
                Expiry::EndOfTurn,
            )],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionUnsuccessful],
            &[Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "[ser] Only usable during the polling step of a political action. Put 1
/// corruption counter on a minion casting votes or ballots in this
/// referendum. [SER] Only usable during the polling step of a political
/// action before votes and ballots are cast. Minions with any corruption
/// counters cannot cast votes or ballots during this referendum." The
/// counter gives no chance to steal (ANK 20200925, ANK 20211105); the bar
/// reads the counters live; an automatically passing referendum has no
/// polling to play it in (PIB 20150105, LSJ 19980107).
pub static VELVET_TONGUE: CardDef = CardDef {
    name: "Velvet Tongue",
    modes: &[
        ModeDef {
            target: HAS_CAST_VOTES,
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingOrReactingMinion,
                &[Requirement::PollingStep],
                &[Effect::CorruptTarget],
            )
        },
        mode_of(
            &[Window::Referendum],
            Actor::ActingOrReactingMinion,
            &[Requirement::PollingStep, Requirement::NoVotesCast],
            &[Effect::BarCorruptedVotes],
        ),
    ],
    ..CARD
};

/// "Requires a Sabbat vampire with capacity above 7. Only usable as the
/// action is announced. Non-infernal vampires with capacity less than 6
/// cannot block this action." (1 blood.) Before the modifiers not played as
/// announced (ANK 20190425), the action card replaced first (ANK 20181208).
pub static NOTORIOUS_BRUTALITY: CardDef = CardDef {
    name: "Notorious Brutality",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorCapacityAtLeast(8),
        ],
        &[Effect::SmallNonInfernalCannotBlock(6)],
    )],
    ..CARD
};

/// "Requires a ready Seraph. Only usable when a non-Seraph Black Hand
/// vampire is acting, after resolution. Unlock the acting Black Hand
/// vampire. A Seraph may play only one Seraph's Second each turn." After
/// the combats, still during the action (PIB 20150915, LSJ 20030103), by
/// the acting Methuselah's other Seraph, locked or not (as Cloak the
/// Gathering); a vampire made Black Hand by the action counts (LSJ
/// 20070702).
pub static SERAPHS_SECOND: CardDef = CardDef {
    name: "Seraph's Second",
    modes: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorSeraph,
                Requirement::ActorReady,
                Requirement::ActingVampire,
                Requirement::ActingBlackHand,
                Requirement::ActingNotSeraph,
            ],
            &[Effect::UnlockActing],
        )
    }],
    ..CARD
};

/// "Only usable during a bleed action. [dom] +1 bleed (limited). [vis] +1
/// bleed (limited). [VIS] Only usable by a unique slave Gargoyle. +1 bleed
/// for each ready vampire of the enslaving clan you control (limited)."
pub static UNLEASH_THE_HOUNDS: CardDef = CardDef {
    name: "Unleash the Hounds",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        modifier(
            &[
                Requirement::IsBleed,
                Requirement::ActorSlave,
                Requirement::ActorClan("Gargoyle"),
                Requirement::ActorCryptVampire,
            ],
            &[Effect::BleedPerEnslavingReady],
        ),
    ],
    ..CARD
};

/// "Play after resolving a successful action that requires an anarch. Put
/// this card on a titled non-Anarch vampire controlled by the target of the
/// action (or by your predator or prey if the action is undirected). A
/// vampire with two No Confidence cards loses the benefit of his or her
/// title. Burn this card if this acting vampire leaves the ready region."
/// No card requiring an Anarch (LSJ 20080812); no vote, not titled, a
/// contested title yielded (LSJ 20080602).
pub static NO_CONFIDENCE: CardDef = CardDef {
    name: "No Confidence",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetTitleIn(&[TitleClass::Any]),
                Requirement::TargetSectNot(Sect::Anarch),
                Requirement::TargetAtActionsEnd,
            ],
        ),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::ActionSuccessful,
                Requirement::ActionRequiresAnarch,
            ],
            &[
                Effect::PutOnTarget,
                Effect::ChooseActor,
                Effect::Layer(Modifier::NoConfidence),
                Effect::Layer(Modifier::ChosenBound),
            ],
        )
    }],
    ..CARD
};

/// "Only usable during the polling step of a political action. Each Brujah
/// antitribu gets +1 vote. When tallying results, if this Brujah antitribu
/// abstains or 1 or more Brujah antitribu cast 1 or more votes or ballots in
/// opposition to this Brujah antitribu, none of the additional votes from
/// this card are counted." Not in a referendum passing automatically (LSJ
/// 19980107).
pub static UNEXPECTED_COALITION: CardDef = CardDef {
    name: "Unexpected Coalition",
    modes: &[polling_mode!(
        Actor::ActingOrReactingMinion,
        &[Requirement::PollingStep],
        &[Effect::ClanCoalition("Brujah antitribu")]
    )],
    ..CARD
};

/// "Requires a Laibon with three or more Orun. Only usable during a
/// referendum. Usable by a locked Laibon. Gain 4 votes." Not in a
/// referendum passing on its own (PIB 20150105).
pub static UNHOLY_RADIANCE: CardDef = CardDef {
    name: "Unholy Radiance",
    modes: &[polling_mode!(
        Actor::ActingOrReactingMinion,
        &[
            Requirement::AnyPollingStep,
            Requirement::MayBeLocked,
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorHoldsAtLeast(Holding::Named("Orun"), 3),
        ],
        &[Effect::AddVotes(4)]
    )],
    ..CARD
};

/// "[chi] [COMBAT] Strike: dodge. [CHI] [ACTION MODIFIER] +1 stealth."
pub static OCCLUSION: CardDef = CardDef {
    name: "Occlusion",
    modes: &[
        combat(
            &[Window::CombatStrikeDeclaration],
            &[],
            &[Effect::Strike(StrikeKind::Dodge)],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

/// "Only usable as the action is announced. [tha] The acting vampire gets
/// +1 strength this action. [THA] As above, but with +2 strength." (1
/// blood.) Before the modifiers not played as announced (ANK 20190425).
pub static SERENADING_THE_KAMI: CardDef = CardDef {
    name: "Serenading the Kami",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActingVampire],
            &[Effect::StrengthThisAction(1)],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActingVampire],
            &[Effect::StrengthThisAction(2)],
        ),
    ],
    ..CARD
};

/// "Requires an Anarch. [chi] +1 stealth, with 1 optional maneuver during
/// the resulting combat if this action is blocked. [obf] +2 stealth. Not
/// usable during a bleed or political action. [obt] The blocking vampire
/// gets -1 intercept." [chi]'s maneuver in the block's combat only, again
/// on a second block (LSJ 20010813, LSJ 20010819-2, LSJ 20010814-2).
pub static SMOKE_AND_MIRRORS: CardDef = CardDef {
    name: "Smoke and Mirrors",
    modes: &[
        ModeDef {
            requires: &[ANARCH, Requirement::StealthNeeded],
            ..stealth(&[
                Effect::AddStealth(1),
                Effect::IfBlocks(BlockRider::Maneuver),
            ])
        },
        ModeDef {
            requires: &[
                ANARCH,
                Requirement::StealthNeeded,
                Requirement::NotBleed,
                Requirement::NotPolitical,
            ],
            ..stealth(&[Effect::AddStealth(2)])
        },
        // A reduction: any time before resolution, no attempt needed
        // (LSJ 20020612).
        ModeDef {
            requires: &[ANARCH],
            ..stealth(&[Effect::AttemptingVampireIntercept(-1)])
        },
    ],
    ..CARD
};

/// "[obf] Only usable at the end of a successful action (after resolving
/// the action). Put this card on this acting vampire. Minions without
/// Auspex [aus] cannot perform actions directed at the vampire with this
/// card. Burn this card during your next unlock phase. [OBF] As above, but
/// minions without superior Auspex [AUS] cannot perform actions directed at
/// this vampire." As Shadow Cloak [OBL]'s; after any combat, still in the
/// action (PIB 20150915, LSJ 19981028, ANK 20190425).
pub static SLEEP_UNSEEN: CardDef = CardDef {
    name: "Sleep Unseen",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[
                Effect::PutOnActor,
                Effect::Layer(Modifier::DirectedOnlyBy(&["aus"])),
            ],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[
                Effect::PutOnActor,
                Effect::Layer(Modifier::DirectedOnlyBy(&["AUS"])),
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

/// "Only usable when the action is announced. [pro] This vampire's hand
/// strikes inflict +1 damage, aggravated, until the end of the action.
/// [PRO] As above, but the hand strikes inflict +2 damage, aggravated." (2
/// blood.) All the damage aggravated (LSJ 20011204); played before the
/// modifiers not played as announced (ANK 20190425).
pub static UNCONTROLLABLE_RAGE: CardDef = CardDef {
    name: "Uncontrollable Rage",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActingVampire],
            &[
                Effect::AggravatedHandsThisAction,
                Effect::HandStrikeDamageThisAction(1),
            ],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActingVampire],
            &[
                Effect::AggravatedHandsThisAction,
                Effect::HandStrikeDamageThisAction(2),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable during a bleed action. [ser] +1 bleed (limited). [SER] Burn
/// 1 of your corruption counters from a minion controlled by the target
/// Methuselah to get +3 bleed against that Methuselah (limited)."
pub static REVELATION_OF_DESIRE: CardDef = CardDef {
    name: "Revelation of Desire",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(1, true)]),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::ControlledByDirectedSeat,
                    Requirement::TargetHasYourCorruption,
                ],
            ),
            ..modifier(
                &[Requirement::IsBleed],
                &[Effect::BurnOwnCorruptionFromTarget(1), bleed(3, true)],
            )
        },
    ],
    ..CARD
};

/// "Requires a ready anarch. Only usable during a referendum before any
/// votes and ballots are cast. During this referendum, each ready anarch
/// may burn 1 blood to gain 1 additional vote. If the referendum fails,
/// this acting vampire takes 2 unpreventable damage." Any Methuselah's
/// anarchs, once each; its effect in play for the referendum; never under
/// an automatic pass (PIB 20150105, LSJ 19980107).
pub static RANT: CardDef = CardDef {
    name: "Rant!",
    modes: &[polling_mode!(
        Actor::ActingMinion,
        &[
            Requirement::AnyPollingStep,
            Requirement::NoVotesCast,
            Requirement::ActorSectIn(&[Sect::Anarch]),
        ],
        &[
            Effect::GrantForReferendum,
            Effect::ActorDamagedIfReferendumFails(2),
        ]
    )],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendumEachUser),
        ..mode_of(
            &[Window::Referendum],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::AnyPollingStep,
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..CARD
};

/// "[for] [COMBAT] This round, this vampire treats aggravated damage as
/// normal damage and cards named Flash Grenade have no effect on this
/// vampire. [for][obe] [COMBAT] As [for] above, but until the end of
/// combat. [FOR][OBE] [ACTION MODIFIER] Only usable as the action is
/// announced. Choose a vampire. The chosen vampire cannot block this
/// action." A Flash Grenade strike against it neither ends the combat nor
/// locks it; its own does not lock it. As announced, before the other
/// modifiers (ANK 20190425).
pub static PENITENT_RESILIENCE: CardDef = CardDef {
    name: "Penitent Resilience",
    modes: &[
        combat(
            &[Window::CombatUntimed],
            &[],
            &[
                Effect::AggravatedAsNormal {
                    lock: None,
                    outside_combat: false,
                },
                Effect::NamedCardNoEffect {
                    name: "Flash Grenade",
                    combat: false,
                },
            ],
        ),
        combat(
            &[Window::CombatUntimed],
            &[],
            &[
                Effect::AggravatedAsNormalThisCombat,
                Effect::NamedCardNoEffect {
                    name: "Flash Grenade",
                    combat: true,
                },
            ],
        ),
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

/// "[pre] Only usable during a bleed action. Burn 1 pool to get +1 bleed
/// (limited). [mal] Choose a minion. The chosen minion cannot play reaction
/// cards (including [REACTION] abilities of power cards) this action. [mal]
/// is not a Discipline. [MAL] As [mal] above, and the chosen minion cannot
/// block this action." The pool an effect; a wake before its effects (ANK
/// 20231028); an attempt under way fails (LSJ 20090810).
pub static PSALM_OF_THE_DAMNED: CardDef = CardDef {
    name: "Psalm of the Damned",
    modes: &[
        modifier(
            &[Requirement::IsBleed],
            &[Effect::BurnOwnPool(1), bleed(1, true)],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[]),
            ..modifier(&[], &[Effect::TargetNoReactionsOrPowers])
        },
        ModeDef {
            target: target(TargetKind::Minion, &[]),
            ..modifier(
                &[],
                &[Effect::TargetNoReactionsOrPowers, Effect::TargetCannotBlock],
            )
        },
    ],
    ..CARD
};

/// Safe Passage's allies' -1 intercept for the action.
const ALLIES_MINUS_ONE: Effect = Effect::ActionLayer(Modifier::InterceptMod {
    younger_than: 0,
    n: -1,
});

/// "[for] Allies get -1 intercept this action. [obe] As [for] above, and
/// reaction cards cost +1 blood or life this action. [OBE] As [obe] above,
/// and put this card on this vampire. Actions directed at this attached
/// vampire cost +1 blood or life. Burn this card during your unlock phase."
/// Any time before resolution, no attempt needed (LSJ 20020612); a power's
/// [REACTION] untaxed (ANK 20180805).
pub static SAFE_PASSAGE: CardDef = CardDef {
    name: "Safe Passage",
    modes: &[
        modifier(&[], &[ALLIES_MINUS_ONE]),
        modifier(
            &[],
            &[
                ALLIES_MINUS_ONE,
                Effect::ActionLayer(Modifier::ReactionBloodCost(1)),
            ],
        ),
        modifier(
            &[],
            &[
                ALLIES_MINUS_ONE,
                Effect::ActionLayer(Modifier::ReactionBloodCost(1)),
                Effect::PutOnActorNowStacking,
                Effect::Layer(Modifier::DirectedAtBearerCostsBloodOrLife(1)),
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

/// "Only usable as the action is announced. Vampires must burn 1 blood to
/// attempt to block this action." (Samedi.) Allies attempt free (Ni Dieu
/// ni Maître [for]'s); before the other modifiers, the action card
/// replaced first (ANK 20190425, ANK 20181208).
pub static STIFF_CONTEMPT: CardDef = CardDef {
    name: "Stiff Contempt",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[],
        &[Effect::VampireBlockToll(1)],
    )],
    ..CARD
};

/// "[pre] +1 stealth. [mel] Only usable during a bleed action. +1 stealth
/// and +2 bleed (limited), or +2 bleed (limited). [MEL] Only usable as the
/// action is announced. This action is unblockable." (3 blood.) The stealth
/// one only while stealth is needed (TOM 19951109); [MEL] before the other
/// modifiers, the action card replaced first (ANK 20190425, ANK 20181208).
pub static VIRTUOSA: CardDef = CardDef {
    name: "Virtuosa",
    lines: &[0, 1, 1, 2],
    modes: &[
        stealth(&[Effect::AddStealth(1)]),
        ModeDef {
            requires: &[Requirement::StealthNeeded, Requirement::IsBleed],
            ..stealth(&[Effect::AddStealth(1), bleed(2, true)])
        },
        modifier(&[Requirement::IsBleed], &[bleed(2, true)]),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::Unblockable],
        ),
    ],
    ..CARD
};

/// "Only usable by a ready unlocked minion with a gun other than the acting
/// minion. The blocking minion gets -1 intercept." The acting Methuselah's
/// (LSJ 19990425), a copy by each such minion (ANK 20200515); a reduction:
/// no attempt needed (LSJ 20020612), as Smoke and Mirrors [obt].
pub static SUPPRESSING_FIRE: CardDef = CardDef {
    name: "Suppressing Fire",
    modes: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::OtherOwnMinion,
        &[
            Requirement::ActorUnlocked,
            Requirement::ActorHolds(Holding::Gun),
        ],
        &[Effect::AttemptingIntercept(-1)],
    )],
    ..CARD
};

/// "Only usable as an action requiring Necromancy [nec] or Giovanni is
/// announced. [nec] After action resolution (successful or not), you can move
/// the action card used for this action from your ash heap to the top of your
/// library. [NEC] As above, but you can move any card played during this
/// action from your ash heap to the top of your library." An action card's
/// requirement, never a rulebook action (rules-qa 62.21); one move, after a
/// block's combat too (rules-qa 132.1); a card removed from the game never
/// reaches the ash heap (ANK 20170331).
pub static SHROUDSIGHT: CardDef = CardDef {
    name: "Shroudsight",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActionRequiresClanOrDiscipline(
                "Giovanni", "nec",
            )],
            &[Effect::AshToLibraryTopAfterResolution { any_played: false }],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActionRequiresClanOrDiscipline(
                "Giovanni", "nec",
            )],
            &[Effect::AshToLibraryTopAfterResolution { any_played: true }],
        ),
    ],
    ..CARD
};

/// "[ser] Only usable during a bleed action. +2 bleed (limited). [SER] Only
/// usable after resolution of a successful action. Unlock this vampire." (2
/// blood.) Only after-resolution plays follow it (ANK 20190425); a fizzle is
/// successful (ANK 20210124).
pub static TRUTH_OF_A_THOUSAND_LIES: CardDef = CardDef {
    name: "Truth of a Thousand Lies",
    modes: &[
        modifier(&[Requirement::IsBleed], &[bleed(2, true)]),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionSuccessful],
            &[Effect::UnlockActor],
        ),
    ],
    ..CARD
};

/// "[chi] Allocate X+1 points among one or more minions. Each minion gets
/// -1 intercept for each point allocated. [CHI] Only usable as the action is
/// announced. Choose X-1 allies or younger vampires. The chosen minions
/// cannot block or play reaction cards this action." (X blood.) X 0 or more
/// (LSJ 20030502), [chi] with no attempt pending (LSJ 20020612); any
/// Methuselah's minions, chosen as played (rules-digest D1, D11); [CHI]
/// with no pick at X 1 (Command the Legion's picks).
pub static WILL_O_THE_WISP: CardDef = CardDef {
    name: "Will-o'-the-Wisp",
    modes: &[
        ModeDef {
            terms: Some(Terms::XPointsAmongMinions { more: 1 }),
            ..modifier(&[], &[Effect::PointsInterceptThisAction(-1)])
        },
        ModeDef {
            terms: Some(Terms::XMinionPicks {
                filter: LEGION_PICKS,
                extra: 0,
                fewer: 1,
                one_exempt: false,
                boost: false,
            }),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::PicksCannotBlockOrReact],
            )
        },
    ],
    ..CARD
};

/// "Only usable by a ready unlocked Ravnos other than the acting minion.
/// Allies and vampires younger than this modifying Ravnos get -1
/// intercept." (Ravnos, 1 blood.) By the acting Methuselah's Ravnos (LSJ
/// 19990425), copies by different Ravnos stacking (ANK 20200515), no
/// attempt needed (LSJ 20020612).
pub static ZAPADERIN: CardDef = CardDef {
    name: "Zapaderin",
    modes: &[mode_of(
        &[Window::ActionDuring],
        Actor::OtherOwnMinion,
        &[Requirement::ActorVampire, Requirement::ActorUnlocked],
        &[Effect::YoungerIntercept(-1)],
    )],
    ..CARD
};

/// "Only usable after resolution of a successful bleed. [dem] Look at the
/// top card of the library of the target Methuselah. [DEM] Look at the
/// target Methuselah's hand." The bleed's target as it resolved; none
/// ousted by it, nor an empty library to look at (D14, LSJ 20011022).
pub static PATTERNS_IN_THE_CHAOS: CardDef = CardDef {
    name: "Patterns in the Chaos",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::IsBleed,
                Requirement::BleedSuccessful,
                Requirement::BledLibraryNotEmpty,
            ],
            &[Effect::LookAtBledLibraryTop(1)],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::IsBleed,
                Requirement::BleedSuccessful,
                Requirement::BledSeatInGame,
            ],
            &[Effect::PeekBledHand],
        ),
    ],
    ..CARD
};

/// "Requires a ready Sabbat vampire. Only usable when the action is
/// announced. Choose another ready Sabbat vampire you control. The chosen
/// vampire burns 1 blood, or this card has no effect. This action gets +1
/// stealth, even if stealth is not yet needed." (1 blood.) Its burn an
/// effect, not a cost (rules-digest D20).
pub static STEALTH_RITUS: CardDef = CardDef {
    name: "Stealth Ritus",
    modes: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::OtherThanActor,
                Requirement::ActorReady,
                Requirement::TargetSect(Sect::Sabbat),
            ],
        ),
        waives_needed: true,
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[
                Requirement::ActorSectIn(&[Sect::Sabbat]),
                Requirement::StealthNeeded,
            ],
            &[Effect::StealthIfTargetBurnsBlood {
                blood: 1,
                stealth: 1,
            }],
        )
    }],
    ..CARD
};

/// "Only usable on an undirected action. +1 stealth."
pub static SOAR: CardDef = CardDef {
    name: "Soar",
    modes: &[ModeDef {
        requires: &[Requirement::StealthNeeded, Requirement::ActionUndirected],
        ..stealth(&[Effect::AddStealth(1)])
    }],
    ..CARD
};

/// "Requires a Laibon. Only usable as the action is announced. Vampires
/// cannot block this action. Only one Strange Day can be played in a game."
/// (2 blood.) Once a game across the table, a canceled play counted.
pub static STRANGE_DAY: CardDef = CardDef {
    name: "Strange Day",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::NotPlayedThisGame,
        ],
        &[Effect::VampiresCannotBlock],
    )],
    ..CARD
};

/// "[tha] Only usable as an action is announced. If this action is blocked,
/// this vampire gets an optional maneuver or press in the resulting combat.
/// [vis] +1 stealth. If this action is blocked, this acting vampire gets an
/// optional maneuver or press in the resulting combat. [VIS] As [vis]
/// above, but with +2 stealth." (1 blood.)
pub static SKIN_OF_THE_CHAMELEON: CardDef = CardDef {
    name: "Skin of the Chameleon",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::IfBlocks(BlockRider::ManeuverOrPress)],
        ),
        stealth(&[
            Effect::AddStealth(1),
            Effect::IfBlocks(BlockRider::ManeuverOrPress),
        ]),
        stealth(&[
            Effect::AddStealth(2),
            Effect::IfBlocks(BlockRider::ManeuverOrPress),
        ]),
    ],
    ..CARD
};

/// "+2 stealth. Not usable if any non-mandatory actions have been performed
/// this turn." (1 blood; Ishtarri.) The action under way is not yet
/// performed: the turn's first action may use it.
pub static UNCONTROLLED_IMPULSE: CardDef = CardDef {
    name: "Uncontrolled Impulse",
    modes: &[ModeDef {
        requires: &[
            Requirement::StealthNeeded,
            Requirement::NoOptionalActionThisTurn,
        ],
        ..stealth(&[Effect::AddStealth(2)])
    }],
    ..CARD
};

/// "Only usable as the action is announced. Only one Recurring Contemplation
/// can be played each turn. [pre] Choose an ally. The chosen minion cannot
/// block this action. [tem] As [pre] above, but choose an ally or younger
/// vampire. [TEM] As [tem] above, and burn 1 blood to lock the chosen
/// minion." Once a turn across the table, a canceled play counted; the
/// [TEM] blood an effect, needed to play (ANK 20210226).
pub static RECURRING_CONTEMPLATION: CardDef = CardDef {
    name: "Recurring Contemplation",
    modes: &[
        ModeDef {
            target: target(TargetKind::Minion, &[Requirement::TargetAlly]),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::NotPlayedThisTurn],
                &[Effect::TargetCannotBlock],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, RECURRING_CONTEMPLATION_TARGET),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[Requirement::NotPlayedThisTurn],
                &[Effect::TargetCannotBlock],
            )
        },
        ModeDef {
            target: target(TargetKind::Minion, RECURRING_CONTEMPLATION_TARGET),
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[
                    Requirement::NotPlayedThisTurn,
                    Requirement::ActorBloodAtLeast(1),
                ],
                &[
                    Effect::TargetCannotBlock,
                    Effect::BurnActorBlood(1),
                    Effect::LockTarget,
                ],
            )
        },
    ],
    ..CARD
};

const RECURRING_CONTEMPLATION_TARGET: &[Requirement] = &[Requirement::AnyOf(&[
    &[Requirement::TargetAlly],
    &[Requirement::TargetVampire, Requirement::Younger],
])];

/// "[aus] [REACTION] +1 intercept. [tem] [REACTION] Reduce a bleed against
/// you by 2. [aus][tem] [ACTION MODIFIER][REACTION] Only usable during the
/// polling step of a political action. Force a younger vampire to abstain
/// (this can cancel their votes and ballots). [AUS][TEM] [ACTION MODIFIER]
/// Only usable during a bleed action. +2 bleed, not counting against the
/// limit." (1 blood.) Never in a referendum passing automatically (PIB
/// 20150105); younger than its player (Knotted Cord); the +2 beside a
/// limited bleed, before or after (LSJ 20100218).
pub static QUICKSILVER_CONTEMPLATION: CardDef = CardDef {
    name: "Quicksilver Contemplation",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::ReactingMinion,
            &[Requirement::IsBleed, Requirement::DirectedAtYou],
            &[Effect::ReduceBleed(2)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::YoungerThanPlayer],
            ),
            ..mode_of(
                &[Window::Referendum],
                Actor::ActingOrReactingMinion,
                &[Requirement::PollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }],
            )
        },
        modifier(&[Requirement::IsBleed], &[bleed(2, false)]),
    ],
    ..CARD
};

/// "[ACTION MODIFIER][REACTION] Only usable during a referendum. Usable by a
/// locked vampire. This Akunanse gets an additional vote in this
/// referendum. [ACTION MODIFIER] Only usable when this Akunanse
/// successfully hunts. He or she gains 1 additional blood." Any
/// referendum's polling, a blood hunt's too, never an automatic pass (PIB
/// 20150105); the hunt unblocked, before its blood (Foul Blood's moment): a
/// hunt gaining no blood is not successful (LSJ 20050720-2), a card's hunt
/// too (RTR 20030519).
pub static WANDERERS_COUNSEL: CardDef = CardDef {
    name: "Wanderer's Counsel",
    modes: &[
        polling_mode!(
            Actor::ActingOrReactingMinion,
            &[Requirement::AnyPollingStep, Requirement::MayBeLocked],
            &[Effect::AddVotes(1)]
        ),
        modifier(
            &[Requirement::BlocksDeclined, Requirement::HuntWouldSucceed],
            &[Effect::HuntBonusThisAction(1)],
        ),
    ],
    ..CARD
};

/// "[abo] [REFLEX] Cancel a frenzy card played on this vampire as it is
/// played. [abo] Only usable during a bleed action. +1 bleed (limited).
/// [ABO] As [abo] above, and non-mortal allies and vampires with capacity
/// less than 5 cannot block this action." The bar read live, an attempt
/// under way failing (LSJ 20090810's reading); capacities as the acting
/// player reads them.
pub static PREDATORS_MASTERY: CardDef = CardDef {
    name: "Predator's Mastery",
    modes: &[
        ABO_REFLEX,
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        modifier(
            &[Requirement::IsBleed],
            &[
                LIMITED_BLEED,
                Effect::CannotBlockThisAction {
                    allies: AllyBar::NonMortal,
                    vampires: VampireBar::CapacityBelow(5),
                },
            ],
        ),
    ],
    ..CARD
};

const fn neutral_guard(effects: &'static [Effect]) -> ModeDef {
    mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[],
        effects,
    )
}

/// "Only usable as the action is announced. [for] Vampires must burn 1
/// blood to attempt to block this action. [obe] This action, while this
/// vampire is in combat, each round is at long range (skip the determine
/// range step for each round). [OBE] As [obe] above, and allies and younger
/// vampires cannot block this action." (1 blood.) The range after the
/// block's own setters (Squirrel Balance, Gang Tactics, Asanbonsam Ghoul),
/// before any other (PIB 20120214), the step skipped (RTR 19970630, ANK
/// 20180720); younger read live, as the acting player reads it.
pub static NEUTRAL_GUARD: CardDef = CardDef {
    name: "Neutral Guard",
    modes: &[
        neutral_guard(&[Effect::VampireBlockToll(1)]),
        neutral_guard(&[Effect::ActingRangeEachRound(Range::Long)]),
        neutral_guard(&[
            Effect::ActingRangeEachRound(Range::Long),
            Effect::CannotBlockThisAction {
                allies: AllyBar::All,
                vampires: VampireBar::YoungerThanActing,
            },
        ]),
    ],
    ..CARD
};

/// "[cel] Only usable when the action is announced. If blocked, range in
/// the first round of the resulting combat is automatically set to long.
/// [spi] Minions without flight [FLIGHT] or Spiritus [spi] get -1 intercept
/// when attempting to block this action. [SPI] As [spi] above, but those
/// minions get -2 intercept." (1 blood.) The first setter of the block's
/// first round (PIB 20120214); [spi] any time, no attempt needed (LSJ
/// 20020612).
pub static SQUIRREL_BALANCE: CardDef = CardDef {
    name: "Squirrel Balance",
    modes: &[
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[],
            &[Effect::IfBlocks(BlockRider::RangeFirstRound(Range::Long))],
        ),
        modifier(
            &[],
            &[Effect::ActionLayer(Modifier::InterceptModWithout {
                without: &["spi", "FLIGHT"],
                n: -1,
            })],
        ),
        modifier(
            &[],
            &[Effect::ActionLayer(Modifier::InterceptModWithout {
                without: &["spi", "FLIGHT"],
                n: -2,
            })],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire is blocked, before block resolution. [chi]
/// Cancel the block resolution (the action is still blocked). [mel] Not
/// usable if the blocking minion is an older vampire. The block fails, and
/// the action continues. The blocking minion cannot attempt to block this
/// action again. [MEL] As [mel] above, and if this action is successful,
/// lock the blocking minion after action resolution." Only after a
/// successful block (LSJ 2007-10-03); [chi] Hard Case's cancel, blocked
/// with no combat; [mel] not a successful block, the blocker unlocked
/// (RTR 20080808), declines standing (ANK 20190116).
pub static PHANTOM_SPEAKER: CardDef = CardDef {
    name: "Phantom Speaker",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::NotContinued],
            &[Effect::CancelBlockCombat],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::NotContinued, Requirement::BlockerNotOlder],
            &[Effect::BlockFails],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::NotContinued, Requirement::BlockerNotOlder],
            &[Effect::LockFailedBlockerIfSuccessful, Effect::BlockFails],
        ),
    ],
    ..CARD
};

/// "Requires a Laibon with capacity above 4. Only usable when the action is
/// announced. The acting vampire gets two additional votes in any
/// referendums conducted during this action (even blood hunt referendums).
/// Any younger vampire successfully blocking this action burns 1 blood
/// (before combat, if any). If he or she cannot, the block fails and the
/// action continues as if unblocked." (1 blood.) The toll before anything
/// of the block; failed, the blocker not locked, declines standing (ANK
/// 20190116).
pub static THOSE_WHO_ENDURE_JUDGE: CardDef = CardDef {
    name: "Those Who Endure Judge",
    modes: &[mode_of(
        &[Window::ActionAsAnnounced],
        Actor::ActingMinion,
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorCapacityAtLeast(5),
        ],
        &[
            Effect::ActingVotesThisAction(2),
            Effect::YoungerBlockerTollOrFails(1),
        ],
    )],
    ..CARD
};

/// "[cel] Burn 2 blood to get +1 stealth. [mel] Only usable by a ready
/// unlocked vampire other than the acting minion if a minion attempts to
/// block. That attempt fails and the blocking minion cannot attempt to
/// block this action again. Lock this vampire and the blocking minion.
/// After the action resolution, this vampire and the blocking minion enter
/// combat. [MEL] As [mel] above, but do not lock this modifying vampire."
/// Hedonism's: by the acting Methuselah's vampire (LSJ 19990425); one
/// queued combat at a time, none if the action ends first (LSJ 20021121,
/// LSJ 20090826), part of the action (ANK 20170918-2); after the action's
/// resolution by card text (ANK 20250614), a blocked one's after-combat
/// effects and continuation first (PIB 20121015: "after it's successful /
/// finally blocked"); [cel]'s blood an effect, needed to play (ANK 20210226).
pub static SIRENS_LURE: CardDef = CardDef {
    name: "Siren's Lure",
    modes: &[
        ModeDef {
            requires: &[
                Requirement::StealthNeeded,
                Requirement::ActorBloodAtLeast(2),
            ],
            ..stealth(&[Effect::BurnActorBlood(2), Effect::AddStealth(1)])
        },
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
                    after_resolution: true,
                },
                Effect::LockActor,
                Effect::AttemptFails,
            ],
        ),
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
                    after_resolution: true,
                },
                Effect::AttemptFails,
            ],
        ),
    ],
    ..CARD
};

/// "[nec] Only usable after resolution of a successful action. Add 1 blood
/// to a ready vampire. [thn] As [nec] above, but add 1 life to a ghoul or 1
/// blood to a ready vampire. [THN] Only usable after combat if this vampire
/// is still ready and successfully inflicted any damage on the opposing
/// minion during that combat. Put 1 transfusion counter on the opposing
/// minion. If the opposing minion has 3 of your transfusion counters, burn
/// them to steal the opposing minion. Only one Transfusion can be played at
/// superior each turn." (1 blood.) Any Methuselah's vampire or ghoul;
/// "successfully inflicted": neither dodged, prevented nor immune (rules-qa
/// 116.138), by its strikes, not environmental (ANK 20200517); the steal
/// ignores requirements (TOM 19960226-1); once a turn at superior across
/// the table, a canceled play counted.
pub static TRANSFUSION: CardDef = CardDef {
    name: "Transfusion",
    lines: &[0, 1, 1, 2],
    modes: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::BloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetVampire, Requirement::ActorReady],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::BloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[Requirement::TargetAllyOf(&[Label::Ghoul])],
            ),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::ActingMinion,
                &[Requirement::ActionSuccessful],
                &[Effect::BloodToTarget(1)],
            )
        },
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[
                Requirement::NotPlayedThisTurn,
                Requirement::ActorInflictedInLastCombat,
            ],
            &[Effect::SeatCounterOnLastOpponent { steal_at: 3 }],
        ),
    ],
    ..CARD
};

/// "[cel] [COMBAT] Press. [spi] [COMBAT] Maneuver or press. [SPI] [ACTION
/// MODIFIER] +1 stealth." The superior an action modifier only (no "as
/// above").
pub static SWIFTNESS_OF_THE_STAG: CardDef = CardDef {
    name: "Swiftness of the Stag",
    modes: &[
        combat(&[Window::CombatPress], &[], &[Effect::Press]),
        combat(
            &[Window::CombatDetermineRange, Window::CombatPress],
            &[],
            &[Effect::Maneuver, Effect::Press],
        ),
        stealth(&[Effect::AddStealth(1)]),
    ],
    ..CARD
};

const NIGHTSHADES_ON: Option<TargetSpec> =
    target(TargetKind::Minion, &[Requirement::AllyOrYounger]);

/// "[obt] Only usable as the action is announced. Choose an ally or younger
/// vampire. The chosen minion gets -1 intercept. [OBT] As above, but usable
/// if a minion attempts to block." Any Methuselah's, younger than the
/// acting minion, chosen as played; a reduction, no need waited for (LSJ
/// 20020612).
pub static NIGHTSHADES: CardDef = CardDef {
    name: "Nightshades",
    modes: &[
        ModeDef {
            target: NIGHTSHADES_ON,
            ..mode_of(
                &[Window::ActionAsAnnounced],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetInterceptThisAction(-1)],
            )
        },
        ModeDef {
            target: NIGHTSHADES_ON,
            ..mode_of(
                &[Window::ActionAsAnnounced, Window::ActionBlockAttempt],
                Actor::ActingMinion,
                &[],
                &[Effect::TargetInterceptThisAction(-1)],
            )
        },
    ],
    ..CARD
};

/// "[chi] Only usable after this vampire plays an action modifier card
/// requiring Chimerstry [chi] that is not canceled as it is played. Move
/// that action modifier card from your ash heap to your hand (discard down
/// afterward). [CHI] Only usable if an action card requiring Chimerstry is
/// put in play. Put this card on the action card. If the attached card
/// would be burned, instead return it to your hand (discard down
/// afterward)." [chi]: its latest such modifier this action; no card
/// declared for the discard (LSJ 20090103).
pub static PERMANENCY: CardDef = CardDef {
    name: "Permanency",
    modes: &[
        modifier(
            &[Requirement::OwnResolvedModifierInAsh("chi")],
            &[Effect::ResolvedModifierToHand("chi")],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            &[Requirement::ActionCardInPlayRequiring("chi")],
            &[Effect::PutOnActionCard, Effect::ReturnsHostCardToHand],
        ),
    ],
    ..CARD
};

const PSYCHOMACHIA_ON: &[Requirement] =
    &[Requirement::NotContinued, Requirement::BlockerAllyOrYounger];

/// "Only usable if an ally or younger vampire blocks, before block
/// resolution. [pre] Unlock this vampire, and the action ends
/// (unsuccessfully). [dai] The block fails, and the action continues. The
/// blocking minion cannot attempt to block this action again. [DAI] As
/// [dai] above, and the blocking minion takes 1 unpreventable environmental
/// damage." (1 blood.) The blocker not locked (LSJ 20030902-1); [pre]
/// reached resolution, NRA (RTR 20020501, LSJ 20070709).
pub static PSYCHOMACHIA: CardDef = CardDef {
    name: "Psychomachia",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            PSYCHOMACHIA_ON,
            &[Effect::EndBlockedAction],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            PSYCHOMACHIA_ON,
            &[Effect::BlockFails],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            PSYCHOMACHIA_ON,
            &[Effect::DamageBlocker(1), Effect::BlockFails],
        ),
    ],
    ..CARD
};

/// "Requires a Red List minion. Only usable when a diablerie action is
/// successful. No blood hunt may be called, and this vampire unlocks. A
/// vampire can play only one Rebirth each turn." Not after Amaranth or
/// Abactor: no diablerie action (ANK 20190701, LSJ 20090724).
pub static REBIRTH: CardDef = CardDef {
    name: "Rebirth",
    modes: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterDiablerie],
            Actor::ActingMinion,
            &[Requirement::ActorRedList, Requirement::IsDiablerie],
            &[Effect::NoBloodHuntThisAction, Effect::UnlockActor],
        )
    }],
    ..CARD
};

/// "[aus][ser] Only usable during a bleed action. +1 bleed (limited).
/// [AUS][SER] Only usable as a directed action is announced. After action
/// resolution, if this action was successful, put 1 corruption counter on
/// a minion controlled by (any of) the target Methuselah(s)." The minion
/// chosen then, any target's (ANK 20180515).
pub static WEIGH_THE_HEART: CardDef = CardDef {
    name: "Weigh the Heart",
    modes: &[
        modifier(&[Requirement::IsBleed], &[LIMITED_BLEED]),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::ActionDirected],
            &[Effect::CorruptMinionOfTargetIfSuccessful],
        ),
    ],
    ..CARD
};

/// "[aus][dem] [REACTION] +1 intercept. [AUS][DEM] [ACTION MODIFIER] Only
/// usable if a minion attempts to block. The blocking minion gets -1
/// intercept."
pub static RANDOM_PATTERNS: CardDef = CardDef {
    name: "Random Patterns",
    modes: &[
        intercept(&[Requirement::InterceptNeeded], &[Effect::AddIntercept(1)]),
        on_attempt!(&[], &[Effect::AttemptingIntercept(-1)]),
    ],
    ..CARD
};

/// Scrying of Secrets: a bleed successful, the bled library not empty.
const SCRYING_WHEN: &[Requirement] = &[
    Requirement::IsBleed,
    Requirement::BleedSuccessful,
    Requirement::BledLibraryNotEmpty,
];

/// "Only usable when this vampire successfully bleeds a Methuselah. [aus]
/// Look at the next 7 cards in that Methuselah's library. [AUS] As above,
/// and if any of those cards are action cards that can be used to bleed,
/// that Methuselah discards your choice of one of those cards." After
/// resolution: only after-resolution effects follow (ANK 20190425, ANK
/// 20190113).
pub static SCRYING_OF_SECRETS: CardDef = CardDef {
    name: "Scrying of Secrets",
    modes: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            SCRYING_WHEN,
            &[Effect::LookAtBledLibraryTop(7)],
        ),
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::ActingMinion,
            SCRYING_WHEN,
            &[
                Effect::LookAtBledLibraryTop(7),
                Effect::BledDiscardsFromLibraryTop {
                    n: 7,
                    of: CardFilter::BleedActionCard,
                },
            ],
        ),
    ],
    ..CARD
};

/// Under the Skin at a younger vampire, before any vote.
const fn under_the_skin(effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[Requirement::TargetVampire, Requirement::Younger],
        ),
        ..polling_mode!(
            Actor::ActingMinion,
            &[Requirement::AnyPollingStep, Requirement::NoVotesCast],
            effects
        )
    }
}

/// "Only usable during a referendum before votes and ballots are cast.
/// [aus][pre] Choose a younger vampire. That vampire abstains. [AUS][PRE] As
/// above, and lock that vampire at the end of the action if the referendum
/// passes."
pub static UNDER_THE_SKIN: CardDef = CardDef {
    name: "Under the Skin",
    modes: &[
        under_the_skin(&[Effect::Abstain {
            lock: false,
            burn: 0,
        }]),
        under_the_skin(&[
            Effect::Abstain {
                lock: false,
                burn: 0,
            },
            Effect::LockTargetAtEndIfReferendumPasses,
        ]),
    ],
    ..CARD
};

/// "Each ready vampire you control gains an amount of blood from the blood
/// bank equal to the amount of blood on a vampire being burned either by
/// diablerie or while in combat with this vampire." After the diablerie,
/// before the blood hunt (ANK 20201228), the victim's blood before it was
/// taken (LSJ 20020411); in combat, the blood left as it burns, 0 after an
/// aggravated burn (LSJ 19970410, LSJ 20030616); an action modifier or a
/// combat card (PIB 20130307); two copies on one diablerie both pay
/// (rules-qa 126.164).
pub static RITUAL_OF_THE_BITTER_ROSE: CardDef = CardDef {
    name: "Ritual of the Bitter Rose",
    lines: &[0, 0],
    modes: &[
        mode_of(
            &[Window::ActionAfterDiablerie],
            Actor::ActingOrReactingMinion,
            &[Requirement::DiablerizedCapacityAtLeast(0)],
            &[Effect::ReadyVampiresGainBurnedBlood],
        ),
        // A diablerie in combat: before its blood hunt, the combat
        // suspended, only combat cards (rules-qa 88.4).
        combat(
            &[Window::ActionAfterDiablerie, Window::CombatEndOfRound],
            &[
                Requirement::ActorVampire,
                Requirement::OpposingVampireBurned,
            ],
            &[Effect::ReadyVampiresGainBurnedBlood],
        ),
    ],
    ..CARD
};

const SOUL_STEALING_MODIFIER: ModeDef = mode_of(
    &[Window::ActionAfterResolution, Window::ActionAfterDiablerie],
    Actor::ActingMinion,
    &[Requirement::ActorBurnedPreyVampire],
    &[Effect::GainHalfBurnedPreyVampireCapacity],
);

/// "Only usable if this vampire burns a vampire controlled by your prey.
/// [nec] [ACTION MODIFIER] This vampire gains blood equal to half the
/// burned vampire's capacity rounded down. [NEC] [COMBAT] As above, but
/// usable in combat." In combat its opponent burned is burned by it (LSJ
/// 20090922); not a referendum's nor a side effect's burn (RTR 19960124,
/// ANK 20181022); on a diablerie before its hunt (RTR 19991206, rules-qa
/// 88.4); [NEC] still an action modifier ("as above": Slake the Thirst).
pub static SOUL_STEALING: CardDef = CardDef {
    name: "Soul Stealing",
    lines: &[0, 1, 1],
    modes: &[
        SOUL_STEALING_MODIFIER,
        SOUL_STEALING_MODIFIER,
        combat(
            &[Window::CombatEndOfRound, Window::ActionAfterDiablerie],
            &[Requirement::ActorBurnedPreyVampire],
            &[Effect::GainHalfBurnedPreyVampireCapacity],
        ),
    ],
    ..CARD
};

/// "Only usable if this vampire is blocked, before block resolution. [chi]
/// Unlock this vampire, and the action ends (unsuccessfully). If an action
/// card was used to perform the action, return it to its owner's hand
/// (discard down afterward). Vampires you control cannot perform the same
/// action again this turn. [CHI] As above, and lock the blocking minion."
/// (1 blood.) Reached resolution (LSJ 20070709, ANK 20221011-2); "the
/// same action" as `ActionId::same` reads it (LSJ 20060522, RTR 19950509,
/// LSJ 20080725).
pub static RED_HERRING: CardDef = CardDef {
    name: "Red Herring",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::ActorVampire],
            &[
                Effect::BarSameActionForOwnVampires,
                Effect::EndBlockedAction,
                Effect::ActionCardToHand,
            ],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[Requirement::ActorVampire],
            &[
                Effect::BarSameActionForOwnVampires,
                Effect::LockBlocker,
                Effect::EndBlockedAction,
                Effect::ActionCardToHand,
            ],
        ),
    ],
    ..CARD
};

/// "[nec] Only usable by a ready vampire other than the acting wraith. The
/// acting wraith gets +1 stealth. [NEC] Only usable as an action to recruit
/// or employ a wraith is announced. Unlock this vampire after action
/// resolution if this action is successful." [NEC] before the modifiers,
/// its card replaced first (ANK 20190425, ANK 20181208); not The
/// Summoning (ANK 20250526).
pub static SHROUD_MASTERY: CardDef = CardDef {
    name: "Shroud Mastery",
    modes: &[
        mode_of(
            &[Window::ActionStealthIntercept],
            Actor::OtherOwnMinion,
            &[
                Requirement::ActorVampire,
                Requirement::ActingAllyOf(&[Label::Wraith]),
                Requirement::StealthNeeded,
            ],
            &[Effect::AddStealth(1)],
        ),
        mode_of(
            &[Window::ActionAsAnnounced],
            Actor::ActingMinion,
            &[Requirement::RecruitingSubtype(&[Label::Wraith])],
            &[Effect::UnlockActorIfSuccessful],
        ),
    ],
    ..CARD
};

const SUCCULENT_VITAE_LAYER: Effect = Effect::Layer(Modifier::CostSource(
    CostSource::HostBurnedForDiscipline("qui"),
));

/// "Only usable if this vampire is about to successfully hunt. [qui] Put
/// this card on this vampire. This vampire can burn this card to reduce the
/// cost of a card requiring Quietus [qui] they play by 1 blood. [QUI] As
/// above, and this vampire gets +1 hunt this action." A hunt gaining blood
/// (LSJ 20050720-2); a card hunt's too (RTR 20030519).
pub static SUCCULENT_VITAE: CardDef = CardDef {
    name: "Succulent Vitae",
    modes: &[
        modifier(
            &[
                Requirement::ActorVampire,
                Requirement::BlocksDeclined,
                Requirement::HuntWouldSucceed,
            ],
            &[Effect::PutOnActor, SUCCULENT_VITAE_LAYER],
        ),
        modifier(
            &[
                Requirement::ActorVampire,
                Requirement::BlocksDeclined,
                Requirement::HuntWouldSucceed,
            ],
            &[
                Effect::PutOnActor,
                SUCCULENT_VITAE_LAYER,
                Effect::HuntBonusThisAction(1),
            ],
        ),
    ],
    ..CARD
};

/// "Only usable if this minion is blocked, before block resolution. [ser]
/// Put 1 corruption counter on the blocking minion. If the number of your
/// corruption counters on the minion equals or exceeds their capacity or
/// cost, you can burn those counters to steal the blocking minion (combat
/// does not occur). [SER] As above, but this card costs 1 fewer blood." (1
/// blood.) Other modifiers still playable after it (ANK 20190524); stolen,
/// still blocked, no combat (ANK 20181003, LSJ 20010803).
pub static VENENATION: CardDef = CardDef {
    name: "Venenation",
    modes: &[
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[],
            &[Effect::CorruptBlockerMayStealAtCapacity],
        ),
        mode_of(
            &[Window::ActionBlocked],
            Actor::ActingMinion,
            &[],
            &[
                Effect::CorruptBlockerMayStealAtCapacity,
                Effect::CostsLessBlood(1),
            ],
        ),
    ],
    ..CARD
};

/// "Flip a coin. If it is heads, this action is unblockable. If it is
/// tails, this vampire takes 1 unpreventable environmental damage." (1
/// blood.)
pub static WALK_THROUGH_ARCADIA: CardDef = CardDef {
    name: "Walk through Arcadia",
    modes: &[modifier(&[], &[Effect::CoinFlipUnblockableOrDamage(1)])],
    ..CARD
};
