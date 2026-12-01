//! Vampire definitions: `I`–`L` shard.

use super::*;

/// "Once each turn, if Ilonka is ready after a successful bleed against you,
/// she can look at the acting minion's controller's hand, then she can
/// discard 1 card at random from it": the count, 0 or 1, is chosen after
/// the look.
pub static ILONKA: VampireDef = VampireDef {
    name: "Ilonka",
    abilities: &[ModeDef {
        terms: Some(Terms::Count { min: 0, max: 1 }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::HostReady,
                R::IsBleed,
                R::DirectedAtYou,
                R::BleedSuccessful,
            ],
            &[Effect::ActingControllerDiscardsAtRandom],
        )
    }],
    ..VAMP
};

pub static JASON_SON_NEWBERRY: VampireDef = VampireDef {
    name: "Jason \"Son\" Newberry",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::VotesAgainstBloodHunt, 2, &[]),
    ],
    ..VAMP
};

/// "During your turn, you can burn the Edge to unlock Kalinda": wherever her
/// controller holds the impulse on their turn. G2: `KALINDA_G2`.
pub static KALINDA: VampireDef = VampireDef {
    name: "Kalinda",
    group: Some(6),
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HasEdge, R::HostLocked],
            &[Effect::BurnEdge, Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static KAMILE_PAUKSTYS: VampireDef = VampireDef {
    name: "Kamile Paukstys",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Once each combat, Kasim can discard a political action card before
/// range is determined to get +2 strength that combat. +1 bleed."
pub static KASIM_BAYAR: VampireDef = VampireDef {
    name: "Kasim Bayar",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            &[Effect::StrengthThisCombat(2)],
        )
    }],
    ..VAMP
};

/// "Once each turn, Keegan can unlock after performing a successful action
/// requiring a Gangrel": a fizzled action counts (ANK 20220218); locked,
/// the unlock self-limits like Aline Gädeke's; an action card, a retainer
/// or ally card, or a granted action requiring the clan (rules-qa 41.12).
pub static KEEGAN: VampireDef = VampireDef {
    name: "Keegan",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresClanOrDiscipline("Gangrel", ""),
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static KEVIN_JACKSON: VampireDef = VampireDef {
    name: "Kevin Jackson",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Brujah")]),
        Printed {
            stat: Stat::Strength,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorClan("Brujah")],
        },
    ],
    ..VAMP
};

/// "Animals (allies and retainers) cost Kuyén -1 blood or pool": off
/// whichever the card costs, one recruited or employed in a non-standard
/// way too (Piper; ANK 20210913, LSJ 20090116; rules-qa 41.13).
pub static KUYEN: VampireDef = VampireDef {
    name: "Kuyén",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::PlayedCard(CardFilter::HasLabel(Label::Animal)),
        ],
    )],
    ..VAMP
};

/// "You and Lady Scarlett can play cards requiring a Toreador as if she
/// were a Toreador": her own cards (Scorn of Adonis) and her Methuselah's
/// (Art Museum, Toreador Grand Ball — she may be its locked Toreador),
/// played normally (LSJ 20050119); the card's effects in play do not take
/// her for one — chosen by Toreador Grand Ball, she unlocks as normal (ANK
/// 20220816-2, LSJ 20101013; rules-qa 41.2).
pub static LADY_SCARLETT_CHURCHILL: VampireDef = VampireDef {
    name: "Lady Scarlett Churchill",
    plays_as: Some(PlaysAs {
        clans: &["Toreador"],
        methuselah: true,
    }),
    ..VAMP
};

/// "During a bleed action, Larissa can discard a card requiring Animalism
/// [ani] to get +1 bleed": her own bleed, before resolution (ANK 20231124),
/// once each bleed (rules-qa 6.6).
pub static LARISSA_MOREIRA: VampireDef = VampireDef {
    name: "Larissa Moreira",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("ani"),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Lenelle can exchange a card from your hand for a library card in your
/// ash heap as a +1 stealth action that costs 1 blood." Both cards named as
/// the action is announced (LSJ 20000222, LSJ 20011023); exchanged at
/// resolution if both are still there.
pub static LENELLE: VampireDef = VampireDef {
    name: "Lenelle, Mambo of Birmingham",
    abilities: &[ModeDef {
        requires: &[R::HandHas(CardFilter::Any, 1), R::OwnAshNotEmpty],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::ExchangeHandForAsh(CardFilter::Any),
            ],
        )
    }],
    ..VAMP
};

pub static LENNY_BURKHEAD: VampireDef = VampireDef {
    name: "Lenny Burkhead",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "During your discard phase, you can move an animal retainer from a
/// vampire you control to another vampire you control": once each discard
/// phase (rules-qa 6.6), in torpor too (LSJ 20011022); the retainer and
/// the vampire it goes to both chosen as the ability is used (rules-qa
/// 41.7).
pub static LUCIANO_CARVALHO: VampireDef = VampireDef {
    name: "Luciano Carvalho",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                R::TargetOnVampire,
                R::Controlled,
            ],
        ),
        terms: Some(Terms::VampireToHoldTarget {
            anyone: false,
            ready: false,
        }),
        ..mode_of(&[Window::DiscardPhase], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Camarilla Prince of Geneva: If Ingrid is ready at the start of your
/// influence phase, you get +2 transfers." Read as the phase begins:
/// influenced out during it, she gives none that phase (RTR 20180303).
pub static INGRID_ROSSLER: VampireDef = VampireDef {
    name: "Ingrid Rossler",
    printed: &[own(Stat::Transfers, 2, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Sabbat priscus: While your predator controls more ready minions than
/// you, you get +1 hand size." In torpor too (LSJ 20011022).
pub static KHIN_AYE: VampireDef = VampireDef {
    name: "Khin Aye",
    printed: &[own(Stat::HandSize, 1, &[R::PredatorMoreReadyMinions])],
    ..VAMP
};

/// "Sabbat Archbishop of Mannheim: Minions must burn 1 blood or life to
/// attempt to block Jürgen." In torpor too (LSJ 20011022).
pub static JURGEN: VampireDef = VampireDef {
    name: "Jürgen, The Libertine",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat bishop: Kalyani gets -1 stealth when hunting. +1 strength."
pub static KALYANI: VampireDef = VampireDef {
    name: "Kalyani, Agent of Doom",
    printed: &[
        own(Stat::Stealth, -1, &[R::IsHunt]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Houston: While Karen is a prince, Gehenna events do
/// not affect her. She gets +1 stealth on undirected actions." Read live on
/// her title. Chosen by an event, she stays unaffected; she takes no action
/// an event provides; she keeps her sect and title through a Fall (LSJ
/// 20100121, LSJ 20081120-2). Not the things events affect around her:
/// allies' intercept, locations on her, her controller's pool for her in
/// torpor (Dragonbound).
pub static KAREN_SUADELA: VampireDef = VampireDef {
    name: "Karen Suadela",
    printed: &[
        own(
            Stat::GehennaImmune,
            1,
            &[R::ActorClaimsTitleIn(&[TitleClass::Prince])],
        ),
        own(Stat::Stealth, 1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Allies requiring a Gangrel cost Inyanga 1 fewer
/// blood or pool. +1 intercept." Off whichever the card costs (as Kuyén).
pub static INYANGA: VampireDef = VampireDef {
    name: "Inyanga",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[
                R::PlayedCard(CardFilter::Type(CardType::Ally)),
                R::PlayedCard(CardFilter::Clan("Gangrel")),
            ],
        ),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Chicago: Once each combat, Lodin can prevent 1
/// damage from an opposing minion's strike."
pub static LODIN: VampireDef = VampireDef {
    name: "Lodin (Olaf Holte)",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::StrikeDamagePending],
        Limit::PerCombat,
        &[Effect::PreventStrike {
            n: 1,
            aggravated: true,
        }],
    )],
    ..VAMP
};

/// "Camarilla. 2 votes (titled): Karl can play cards requiring a justicar
/// as if he were a justicar. +1 intercept." The cards' requirement only;
/// he is no justicar otherwise.
pub static KARL_SCHREKT: VampireDef = VampireDef {
    name: "Karl Schrekt",
    printed: &[
        own(Stat::PlaysAsJusticar, 1, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: After a referendum called by Juliet
/// passes, you get +2 hand size until your next unlock phase. Juliet gets
/// 1 optional maneuver each combat."
pub static JULIET_PARR: VampireDef = VampireDef {
    name: "Juliet Parr",
    abilities: &[MANEUVER_EACH_COMBAT],
    riders: &[Rider {
        hook: Hook::OwnReferendumPassed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HandSizeUntilUnlock(2)],
    }],
    ..VAMP
};

/// "Camarilla: Cards requiring Blood Sorcery [tha] cost Lord Tremere 1
/// fewer blood. During your minion phase, you can lock or unlock another
/// ready Tremere or Tremere antitribu. +2 bleed. +1 intercept." In torpor
/// too (LSJ 20011022); any Methuselah's Tremere; the cards played using
/// [tha] (rules-qa 60.5, D29).
pub static LORD_TREMERE: VampireDef = VampireDef {
    name: "Lord Tremere",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("tha")]),
        own(Stat::Bleed, 2, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    // "During your minion phase": once in it (6.6, rules-qa 58.7) — the
    // lock or the unlock, whichever the vampire's state allows.
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, LORD_TREMERE_TARGET),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase],
            &[Effect::ToggleLockTarget],
        )
    }],
    ..VAMP
};

/// "Another ready Tremere or Tremere antitribu", any Methuselah's.
const LORD_TREMERE_TARGET: &[R] = &[
    R::ActorReady,
    R::NotHost,
    R::AnyOf(&[
        &[R::TargetClan("Tremere")],
        &[R::TargetClan("Tremere antitribu")],
    ]),
];

/// "Sabbat: Jimmy Dunn cannot be contested; if a second Jimmy would enter
/// play, burn the first Jimmy in play instead of contesting him." A second
/// can be influenced out by his controller too (RTR 20180303).
pub static JIMMY_DUNN: VampireDef = VampireDef {
    name: "Jimmy Dunn",
    printed: &[own(Stat::NeverContested, 1, &[])],
    ..VAMP
};

/// "Camarilla Malkavian Inner Circle: If Lutz is ready, your prey burns 1
/// pool after the referendum of a political action passes. +2 bleed." Any
/// Methuselah's political action, after all the referendum's effects; not
/// if they oust his controller (ANK 20220808).
pub static LUTZ_VON_HOHENZOLLERN: VampireDef = VampireDef {
    name: "Lutz von Hohenzollern",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::PoliticalReferendumPassed,
        scope: RiderScope::Every,
        requires: &[R::HostReady],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat: Your prey can burn the Edge during your unlock phase to burn 1
/// blood from Keith." His controller's prey's choice, once that unlock
/// phase (rules-qa 6.6), as the impulse reaches them (rules-qa 3.7); with
/// Keith at 0 blood, nothing to burn: not offered.
pub static KEITH_MOODY: VampireDef = VampireDef {
    name: "Keith Moody",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::HostControllersPrey,
        &[R::HostControllerActive, R::HasEdge, R::HostBloodAtLeast(1)],
        &[Effect::BurnEdge, Effect::HostBurnBlood(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Lisette gets +1 intercept during diablerie actions."
pub static LISETTE_VIZQUEL: VampireDef = VampireDef {
    name: "Lisette Vizquel",
    printed: &[own(Stat::Intercept, 1, &[R::IsDiablerie])],
    ..VAMP
};

/// "Independent: While Jacob is ready, werewolves you control get +1
/// bleed. Jacob gets an optional press each combat." The werewolves are
/// allies of the subtype (Renegade Garou), read live.
pub static JACOB_FERMOR: VampireDef = VampireDef {
    name: "Jacob Fermor",
    printed: &[
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::ThisVampireReady, R::ActorSubtype(Label::Werewolf)],
        },
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Tho may look at another Methuselah's hand and discard one
/// card from it as a +1 stealth Ⓓ action (that Methuselah draws back up to
/// his or her hand size). Tho gets -1 stealth when hunting. Scarce." The
/// replacement unseen (PIB 20121031).
pub static LE_DINH_THO: VampireDef = VampireDef {
    name: "Le Dinh Tho",
    printed: &[own(Stat::Stealth, -1, &[R::IsHunt])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotSelf],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DiscardFromTargetHand,
        ],
    )],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: Lucinde can enter combat with any ready
/// non-Camarilla vampire controlled by another Methuselah as a Ⓓ action.
/// During your unlock phase, you can burn the Edge to give Lucinde 1 blood
/// from the blood bank."
pub static LUCINDE: VampireDef = VampireDef {
    name: "Lucinde, Alastor",
    group: Some(3),
    abilities: &[
        enter_combat(&[
            R::NotControlled,
            R::ActorReady,
            R::TargetSectNot(Sect::Camarilla),
        ]),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HasEdge],
            &[Effect::BurnEdge, Effect::AddHostBlood(1)],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: Cards requiring Animalism [ani] cost Ludmijla -1
/// blood."
pub static LUDMIJLA_RAKOCZY: VampireDef = VampireDef {
    name: "Ludmijla Rakoczy",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("ani")],
    )],
    ..VAMP
};

/// "Camarilla Prince of Dallas: Ira gets +1 intercept when attempting to
/// block political actions. When Ira plays a card that requires Auspex
/// [aus], you may draw an additional card from your library (discard down
/// to your hand size afterward)." On the play, whatever becomes of its
/// replacement.
pub static IRA_RIVERS: VampireDef = VampireDef {
    name: "Ira Rivers",
    printed: &[
        own(Stat::Intercept, 1, &[R::IsPolitical]),
        own(
            Stat::ExtraDrawOnPlay,
            1,
            &[R::PlayedRequiresDiscipline("aus")],
        ),
    ],
    ..VAMP
};

/// "Camarilla: Joaquin gets an optional additional strike (limited) in the
/// first round of combat. At long range, his strikes with guns are at +1
/// damage." The damage of the gun's kind (RTR 19970630), none on a strike
/// dealing none (RTR 19960221).
pub static JOAQUIN_MURIETTA: VampireDef = VampireDef {
    name: "Joaquin Murietta",
    printed: &[own(Stat::GunDamageAtLong, 1, &[])],
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: true,
        }],
    )],
    ..VAMP
};

/// "Laibon: Khalu may burn 5 blood to cancel a minion card played by your
/// predator or prey as it is played (no cost is paid)." At once, as it is
/// played (LSJ 20061207); still played (ANK 20190104).
pub static KHALU: VampireDef = VampireDef {
    name: "Khalu",
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::HostBloodAtLeast(5),
            R::PlayedCardIsMinionCard,
            R::PlayedByPredatorOrPrey,
        ],
        &[
            Effect::HostBurnBlood(5),
            Effect::CancelPlayed { refund: true },
        ],
    )],
    ..VAMP
};

/// "Sabbat. Torrance Circle: You may lock Jack when you play a Master:
/// location (unique or not) to reduce the cost of that location by 1 pool.
/// +1 strength. Sterile." Announced with the card, in torpor too (LSJ
/// 20011022).
pub static JACK: VampireDef = VampireDef {
    name: "Jack",
    printed: &[
        own(Stat::LockForLocationDiscount, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat. Chicago Circle: During your master phase, you may move any
/// amount of blood from the Blood Brothers in the Chicago Circle to any
/// other Blood Brothers in this circle. Sterile." His Methuselah's, 1 blood
/// at a time, once each master phase (rules-qa 68.10); in torpor too.
pub static JERRY: VampireDef = VampireDef {
    name: "Jerry",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[],
        &[Effect::CircleBloodMoves { equipment: false }],
    )],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Once each action, Larry can burn 1 blood to get
/// +1 intercept. Sterile." As he attempts to block, while intercept is
/// needed (Oskar Anasov's shape).
pub static LARRY: VampireDef = VampireDef {
    name: "Larry",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::HostAttempting,
                R::YourAttemptNeedsIntercept,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: +1 stealth."
pub static JOST_WERNER: VampireDef = VampireDef {
    name: "Jost Werner",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: Lázár can move 1 blood from a crypt card in your prey's
/// uncontrolled region to a vampire in your uncontrolled region as a Ⓓ
/// action." Not with none in his controller's (LSJ 19990215); both named
/// as the action is announced (rules-qa default readings), re-checked as it
/// resolves.
pub static LAZAR_DOBRESCU: VampireDef = VampireDef {
    name: "Lázár Dobrescu",
    abilities: &[ModeDef {
        requires: &[
            R::OwnUncontrolledVampire,
            R::PreyUncontrolledHasBlood { transfers: false },
        ],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::TargetPrey, R::NotSelf],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PreySlotToOwnSlot,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Khalil gets +1 stealth during diablerie actions."
pub static KHALIL_RAVANA: VampireDef = VampireDef {
    name: "Khalil Ravana",
    printed: &[own(Stat::Stealth, 1, &[R::IsDiablerie])],
    ..VAMP
};

/// "Camarilla Tremere Justicar: Once each turn after a combat involving Ian
/// ends, he can unlock if the opposing minion is not ready. +1 intercept."
/// Monster's shape, without its blood: after the combat, among the
/// after-combat effects; "each turn": each player's (ANK 20180719-4).
pub static IAN_CARFAX: VampireDef = VampireDef {
    name: "Ian Carfax",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[ability(
        &[Window::ActionAfterCombat],
        Actor::Host,
        &[R::HostCombatOpponentNotReady, R::HostLocked],
        Limit::PerTurn,
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Camarilla Nosferatu Inner Circle: You can use a discard phase action to
/// discard 1 card at random from your predator or prey's hand. +1 bleed. +1
/// stealth." Each discard phase action a use (ANK 20190725); the hand
/// drawn back up. In torpor too (no "if ready").
pub static JOSEF_VON_BAUREN: VampireDef = VampireDef {
    name: "Josef von Bauren",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::Stealth, 1, &[])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::TargetPredatorOrPrey],
        }),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::DiscardPhaseActionLeft],
            &[
                Effect::SpendDiscardPhaseAction,
                Effect::TargetSeatDiscardsAtRandom(1),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Malkavian Inner Circle: During each other Methuselah's unlock
/// phase, if Leandro is ready, that Methuselah chooses either to burn 1
/// pool or to lose all transfers during his or her next influence phase.
/// +2 bleed." A mandatory choice, no default (LSJ 20021210-1); with no
/// transfers, other effects adding blood to uncontrolled vampires stay
/// usable (LSJ 20100527).
pub static LEANDRO: VampireDef = VampireDef {
    name: "Leandro",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Others,
        requires: &[R::HostReady],
        effects: &[Effect::BurnPoolOrNoTransfers(1)],
    }],
    ..VAMP
};

/// "Sabbat: Laika can burn 1 blood to strike: 2R damage." The blood paid
/// as the strike is chosen.
pub static LAIKA: VampireDef = VampireDef {
    name: "Laika",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::Strike(StrikeKind::Damage {
                n: 2,
                ranged: true,
                aggravated: false,
            }),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Luc gets +1 stealth during diablerie actions. He can give you
/// +3 hand size until your next unlock phase as a +1 stealth action."
pub static LUC: VampireDef = VampireDef {
    name: "Luc",
    printed: &[own(Stat::Stealth, 1, &[R::IsDiablerie])],
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::HandSizeUntilUnlock(3),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Leila can change the sect of an Anarch with no blood to Sabbat
/// as a +1 stealth Ⓓ action." The target re-checked as the action resolves
/// (rules-digest D1).
pub static LEILA_MONROE: VampireDef = VampireDef {
    name: "Leila Monroe",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetAnarch, R::BloodAtMost(0)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::TargetBecomesSect(Sect::Sabbat),
        ],
    )],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: During your master phase, Lucinde can burn
/// 1 blood to choose a vampire; this turn, Camarilla vampires you control
/// can enter combat with the chosen vampire as a Ⓓ action. +1 bleed." In
/// torpor too (LSJ 20011022); once each master phase (rules-digest D7).
pub static LUCINDE_G7: VampireDef = VampireDef {
    name: "Lucinde, Alastor",
    group: Some(7),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire]),
            ..mode_of(
                &[Window::MasterPhase],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::ChooseTargetThisTurn],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetChosenByHostThisTurn,
                    R::NotControlled,
                    R::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[R::ActorVampire, R::ActorSectIn(&[Sect::Camarilla])],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla: Jeremy can bleed with +1 bleed as a Ⓓ action."
pub static JEREMY_WIX_WYZCHOVSKY: VampireDef = VampireDef {
    name: "Jeremy \"Wix\" Wyzchovsky",
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[],
        &[Effect::DeclareAction(ActionKind::Bleed), bleed(1, false)],
    )],
    ..VAMP
};

/// "Camarilla: During the polling step of a political action, Kateline can
/// burn 1 blood to force a non-acting vampire to abstain." Once each
/// referendum, locked or in torpor too (ANK 20220705, LSJ 20100705); the
/// abstention cancels the votes and ballots cast (LSJ 20100311), a
/// priscus's too (LSJ 19971001).
pub static KATELINE_NADASDY: VampireDef = VampireDef {
    name: "Kateline Nadasdy",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::NotAbstaining, R::TargetNotActing],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::PollingStep, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Abstain {
                    lock: false,
                    burn: 0,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: L'Épuisette gets +1 bleed against a Methuselah who controls a
/// ready Toreador."
pub static L_EPUISETTE: VampireDef = VampireDef {
    name: "L'Épuisette",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Toreador"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Philadelphia: Once each round of combat after the
/// first, Luca can strike: 2R damage."
pub static LUCA_ITALICUS: VampireDef = VampireDef {
    name: "Luca Italicus",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::NotFirstRound],
        Limit::PerRound,
        &[Effect::Strike(StrikeKind::Damage {
            n: 2,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..VAMP
};

/// "Sabbat priscus: Once each round, Lady Vadislava can burn 1 blood to make
/// the damage from her hand strikes aggravated that round." Before the
/// strikes resolve, after both are chosen too (RTR 19960112).
pub static LADY_VADISLAVA: VampireDef = VampireDef {
    name: "Lady Vadislava",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat priscus: Leopold can strike, ranged: steal 2 blood or life
/// (becoming blood)."
pub static LORD_LEOPOLD_VALDEMAR: VampireDef = VampireDef {
    name: "Lord Leopold Valdemar",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::StealBlood {
            n: 2,
            ranged: true,
        })],
    )],
    ..VAMP
};

/// "Camarilla: While João has no title, he cannot block titled vampires. He
/// gets +1 stealth during actions to put vampires in play." The Embrace,
/// Childe of the Revolution (`Effect::BecomesVampire`).
pub static JOAO_BILE: VampireDef = VampireDef {
    name: "João Bilé",
    printed: &[
        own(Stat::CannotBlock, 1, &[R::ActorUntitled, R::OpponentTitled]),
        own(Stat::Stealth, 1, &[R::ActionPutsVampireInPlay]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Houston: +2 strength."
pub static LAZVERINUS: VampireDef = VampireDef {
    name: "Lazverinus, Thrall of Lambach",
    printed: &[own(Stat::Strength, 2, &[])],
    ..VAMP
};

/// "Sabbat cardinal: During your unlock phase, you may move 1 blood from
/// Kyle to any other controlled Sabbat vampire." Pavlo's shape; any
/// Methuselah's, "controlled" unaddressed (rules-qa 49.5); a torpid one too
/// (D28).
pub static KYLE_STRATHCONA: VampireDef = VampireDef {
    name: "Kyle Strathcona, Cardinal of Canada",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::NotHost,
                R::ActorSectIn(&[Sect::Sabbat]),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your turn, you can lock or unlock another ready Black
/// Hand vampire. Black Hand. +1 bleed. +1 strength." Alexandra's toggle,
/// once each turn (rules-qa 6.6); from torpor too (LSJ 20011022); any
/// Methuselah's; a locked blocker's attempt fails, unless woken (LSJ
/// 20010702).
pub static KARIF_AL_NUMAIR: VampireDef = VampireDef {
    name: "Karif al Numair",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::ActorReady,
                R::NotHost,
                R::TargetVampire,
                R::ActorBlackHand,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn],
            &[Effect::ToggleLockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla: Juniper may steal an ally controlled by your predator or prey
/// as a +1 stealth Ⓓ action." Xipe Totec's steal.
pub static JUNIPER: VampireDef = VampireDef {
    name: "Juniper",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::NotControlled,
                R::TargetAlly,
                R::ControlledByPredatorOrPrey,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealTargetAlly,
        ],
    )],
    ..VAMP
};

/// "Camarilla: If an older vampire blocks Iris, their controller can look at
/// your hand before block resolution." The blocker's controller, once that
/// block.
pub static IRIS_BENNETT: VampireDef = VampireDef {
    name: "Iris Bennett",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionBlocked],
            Actor::OtherMethuselahsVampire,
            &[R::ActingIsHost, R::ActorHasBlocked, R::ActorOlderThanHost],
            &[Effect::PeekHostControllersHand],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Once during your turn, if Katherine is ready, you may
/// discard a card that requires Auspex [aus] from your hand. Draw back up to
/// your hand size afterward." The discard replaced as any; Black Hand
/// generated.
pub static KATHERINE_STODDARD: VampireDef = VampireDef {
    name: "Katherine Stoddard",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("aus"),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HostReady],
            &[],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: If Lubomira successfully bleeds a Methuselah who
/// controls a ready titled vampire, she does not unlock as normal during her
/// next unlock phase." She, not the bled one (PIB 20110915-1); the bled
/// Methuselah after redirects.
pub static LUBOMIRA_HRADOK: VampireDef = VampireDef {
    name: "Lubomira Hradok",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[R::BledControlsReadyTitled],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Camarilla: Karsh can play cards named Blood Hunt from your hand or ash
/// heap as a prince. He gets +3 votes in blood hunt referendums. He cannot
/// block infernal vampires. [MERGED] Imperator (3 votes): +1 intercept."
/// (Advanced.) From the ash heap not replaced; as a prince for that card
/// only, no prince's votes (LSJ 20101013, rules-qa 59.14). Merged:
/// `KARSH_MERGED`.
pub static KARSH_ADV: VampireDef = VampireDef {
    name: "Karsh",
    adv: true,
    printed: &[
        own(
            Stat::PlaysAsPrince,
            1,
            &[R::PlayedCard(CardFilter::Named("Blood Hunt"))],
        ),
        own(
            Stat::PlaysFromOwnAsh,
            1,
            &[R::PlayedCard(CardFilter::Named("Blood Hunt"))],
        ),
        own(Stat::VotesInBloodHunt, 3, &[]),
        own(Stat::CannotBlock, 1, &[R::OpponentInfernal]),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 intercept."
pub static KITE: VampireDef = VampireDef {
    name: "Kite",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Sabbat: If Len is ready at the start of your influence phase, you get
/// +1 transfer. Black Hand." Read as the phase begins; Black Hand
/// generated.
pub static LEN_KONOPKA: VampireDef = VampireDef {
    name: "Len Konopka",
    printed: &[own(Stat::Transfers, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Laibon magaji: Kisha gets -1 stealth on non-hunt actions." A card's
/// hunt is a hunt (rules-qa 72.5); title generated.
pub static KISHA_BHIMJI: VampireDef = VampireDef {
    name: "Kisha Bhimji",
    printed: &[own(Stat::Stealth, -1, &[R::OtherNonHuntAction])],
    ..VAMP
};

/// "Independent: Younger Sabbat vampires get -1 intercept against Lucita."
/// Aimery Methuin's shape, read live on the blocker.
pub static LUCITA: VampireDef = VampireDef {
    name: "Lucita",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentYounger, R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    ..VAMP
};

/// "Advanced, Sabbat bishop: Jessica gets +1 stealth on political actions.
/// [MERGED] Archbishop of Brussels." Merged with the base card (no text),
/// this definition still reads; the merged title is generated
/// (`CryptCard::merged_title`).
pub static JESSICA_ADV: VampireDef = VampireDef {
    name: "Jessica",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Sabbat: Joe can enter combat with a werewolf as a +1 stealth Ⓓ action
/// and gets 1 optional maneuver during that combat. Black Hand. +1
/// strength." Another Methuselah's werewolf (rules-qa 17.3); Black Hand
/// generated.
pub static JOE_BOOT_HILL: VampireDef = VampireDef {
    name: "Joe \"Boot\" Hill",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::NotControlled,
                R::ActorReady,
                R::TargetAllyOf(&[Label::Werewolf]),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(crate::cards::BlockRider::Maneuver),
        ],
    )],
    ..VAMP
};

/// "Sabbat. Black Hand: Kestrelle gets +1 stealth during actions directed
/// at a Methuselah who doesn't control a ready Sabbat vampire." Read live
/// on the action's targets, any of them (PIB 20150526: Vaticination);
/// Black Hand generated.
pub static KESTRELLE_HAYES: VampireDef = VampireDef {
    name: "Kestrelle Hayes",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::TargetSeatControlsNoReadySect(Sect::Sabbat)],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): Lambach can search your library for a
/// card named Eye of Hazimel and equip it at no cost as a +1 stealth
/// action (shuffle afterward). [MERGED] Lambach can unlock after
/// successfully performing an action to put a vampire in play."
/// (Advanced.) An equip action (TOM 19960130), the Eye's requirements
/// applying; votes generated (LSJ 20010714). Merged: `LAMBACH_MERGED`.
pub static LAMBACH_ADV: VampireDef = VampireDef {
    name: "Lambach",
    adv: true,
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchEquipFree(&[CardFilter::Named("Eye of Hazimel")]),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If Julius goes into torpor, burn him." Once in torpor, its
/// riders fired.
pub static JULIUS: VampireDef = VampireDef {
    name: "Julius",
    printed: &[own(Stat::BurnedAfterTorpor, 1, &[])],
    ..VAMP
};

/// "When Inez enters play, you may search your library (shuffle afterward)
/// or hand for a power that requires innocence and put it on her." Before
/// any contest (LSJ 20080526).
pub static INEZ_NURSE216_VILLAGRANDE: VampireDef = VampireDef {
    name: "Inez \"Nurse216\" Villagrande",
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SearchPowerOnEntry("inn")],
    }],
    ..VAMP
};

/// "Jack gets an optional maneuver on the first round of combat."
pub static JACK_HANNIBAL137_HARMON: VampireDef = VampireDef {
    name: "Jack \"Hannibal137\" Harmon",
    abilities: &[
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::FirstRound],
            Limit::PerCombat,
            &[Effect::Maneuver],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Weapons cost Jennifer 1 less pool or blood. +1 bleed. -1 stealth."
pub static JENNIFER_FLAME61_VIDISANIA: VampireDef = VampireDef {
    name: "Jennifer \"Flame61\" Vidisania",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Weapon))],
        ),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, -1, &[]),
    ],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "John may enter combat with a monster as a Ⓓ action that costs 1
/// conviction [1 CONVICTION]."
pub static JOHN_COP90_OMALLEY: VampireDef = VampireDef {
    name: "John \"Cop90\" O'Malley",
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::NotControlled, R::ActorReady, R::TargetMonster],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayConviction,
                Effect::EnterCombatWithTarget,
            ],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "During your discard phase, Leaf may lock to gain a conviction [1
/// CONVICTION] from your library (shuffle afterward), hand or ash heap."
pub static LEAF_POTTER116_PANKOWSKI: VampireDef = VampireDef {
    name: "Leaf \"Potter116\" Pankowski",
    abilities: &[
        mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostUnlocked],
            &[Effect::LockHost, Effect::GainConviction { library: true }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Liz doesn't gain a conviction [1 CONVICTION] as normal when entering
/// play."
pub static LIZ_TICKET312_THORNTON: VampireDef = VampireDef {
    name: "Liz \"Ticket312\" Thornton",
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::NoEntryConviction],
    }],
    ..VAMP
};

/// "If Lupe has a vehicle, once each action she may burn a conviction [1
/// CONVICTION] to get +1 stealth or +1 intercept." One use for both.
pub static LUPE_CABBIE22_DROIN: VampireDef = VampireDef {
    name: "Lupe \"Cabbie22\" Droin",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActorHolds(crate::cards::Holding::Label(Label::Vehicle)),
                R::StealthNeeded,
                R::HostConvictionAtLeast(1),
            ],
            Limit::PerActionCard,
            &[Effect::BurnConviction(1), Effect::AddStealth(1)],
        ),
        ability(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::ActorHolds(crate::cards::Holding::Label(Label::Vehicle)),
                R::InterceptNeeded,
                R::HostConvictionAtLeast(1),
            ],
            Limit::PerActionCard,
            &[Effect::BurnConviction(1), Effect::AddIntercept(1)],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Any incapacitated imbued may move to the ready region and gain a life
/// (not to exceed his or her starting amount) by burning 2 conviction [2
/// CONVICTION] during any Methuselah's unlock phase." Any Methuselah's
/// imbued; a life only, the rulebook's included.
pub static JENNIE_CASSIE247_ORNE: VampireDef = VampireDef {
    name: "Jennie \"Cassie247\" Orne",
    printed: &[own(Stat::GrantsImbuedRecovery, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "Sabbat: If Isanwayen is ready during your master phase, you can lock
/// him to get +1 master phase action. Rescuing him from torpor costs 1
/// additional blood." The rescue read as announced and as it resolves
/// (rules-qa 48.8).
pub static ISANWAYEN: VampireDef = VampireDef {
    name: "Isanwayen",
    printed: &[own(Stat::RescueCost, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::HostUnlocked],
        &[Effect::LockHost, Effect::GainMasterPhaseAction],
    )],
    ..VAMP
};

/// "Sabbat: Julia can bleed any Methuselah as a Ⓓ action. Once each action,
/// Julia can burn 1 blood to get +1 bleed." The Methuselah chosen as the
/// action is announced; the +1 during her bleed, before resolution (ANK
/// 20231124, LSJ 19970718).
pub static JULIA_PRIMA: VampireDef = VampireDef {
    name: "Julia Prima",
    abilities: &[
        ModeDef {
            target: Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::NotSelf, R::NotPrey],
            }),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::Host,
                &[],
                &[Effect::DeclareAction(ActionKind::Bleed)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), bleed(1, false)],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can move 1 blood from Kassiym to
/// any ready Pander." Any Methuselah's.
pub static KASSIYM_MALIKHAIR: VampireDef = VampireDef {
    name: "Kassiym Malikhair",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ActorReady, R::TargetClan("Pander")],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Anarch: During your minion phase, Javier can burn 1 blood to unlock a
/// younger ready Anarch. [MERGED] Baron of Barcelona." Any Methuselah's
/// Anarch, younger than Javier, not the acting minion; once in the phase,
/// in torpor or locked too (Dónal O'Connor's template); an unlocked one a
/// legal no-op.
pub static JAVIER_MONTOYA: VampireDef = VampireDef {
    name: "Javier Montoya",
    adv: true,
    abilities: &[JAVIER_UNLOCK],
    ..VAMP
};

const JAVIER_UNLOCK: ModeDef = ModeDef {
    target: target(
        TargetKind::Minion,
        &[
            R::TargetVampire,
            R::ActorReady,
            R::TargetAnarch,
            R::YoungerThanHost,
        ],
    ),
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OwnMinionPhase, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockTarget],
    )
};

/// "Anarch: Cards that cost blood cost Jenna 1 additional blood to play.
/// Sterile." Once every reduction is taken off, if blood is left to pay
/// (ANK 20200709: her player orders a reduction first); sterile is the
/// crypt card's trait.
pub static JENNA_CROSS: VampireDef = VampireDef {
    name: "Jenna Cross",
    printed: &[own(Stat::BloodCostMoreIfAny, 1, &[])],
    ..VAMP
};

/// "Independent: You and Lisandro can play cards requiring a Samedi or a
/// Ventrue antitribu as if he were of that required clan. +1 stealth." Lady
/// Scarlett Churchill's shape with two clans: played normally (LSJ
/// 20050119), never for the card's effects in play (LSJ 20101013).
pub static LISANDRO_GIOVANNI: VampireDef = VampireDef {
    name: "Lisandro Giovanni",
    printed: &[own(Stat::Stealth, 1, &[])],
    plays_as: Some(PlaysAs {
        clans: &["Samedi", "Ventrue antitribu"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Sabbat Archbishop of Port-au-Prince: Followers of Set controlled by
/// other Methuselahs cannot cast votes or ballots in referendums called by
/// Legba." Ministry, the V5 name, read live; their votes of every source.
pub static LEGBA: VampireDef = VampireDef {
    name: "Legba",
    printed: &[Printed {
        stat: Stat::CastsNoVotesInCallersReferendum,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ministry"), R::ActorOfOtherMethuselah],
    }],
    ..VAMP
};

/// "Sabbat: +1 intercept."
pub static IAGO_CASTILLE: VampireDef = VampireDef {
    name: "Iago Castille",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Independent. 1 vote (titled): Imanna gets +1 vote in referendums she
/// calls. Blood cursed." The +1 is not her title's.
pub static IMANNA: VampireDef = VampireDef {
    name: "Imanna",
    printed: &[own(Stat::Votes, 1, &[R::SourceCalledReferendum])],
    ..VAMP
};

const IVAN_DISCOUNT: Printed = own(
    Stat::CostOff,
    2,
    &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
);

/// "Independent: Equipment costs Ivan 2 fewer blood or pool to equip. +1
/// bleed. [MERGED] +1 strength." Off whichever the equipment costs (Kuyén's
/// `CostOff`). Merged: `IVAN_KRENYENKO_MERGED`.
pub static IVAN_KRENYENKO_ADV: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    adv: true,
    printed: &[IVAN_DISCOUNT, own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Lisbon: Karmenita can burn an equipment or a
/// location as a Ⓓ action that costs 1 blood." Any Methuselah's, her own
/// undirected; Diego Giovanni's shape.
pub static KARMENITA_YORYARI: VampireDef = VampireDef {
    name: "Karmenita Yoryari",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::AnyOf(&[
                    &[R::TargetCard(CardFilter::Location)],
                    &[R::TargetCard(CardFilter::Type(CardType::Equipment))],
                ])],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(1),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: If Lupo is ready during your unlock phase, another ready
/// Giovanni you control can gain 1 blood." Once each unlock phase (rules-qa
/// 6.6).
pub static LUPO_GIOVANNI: VampireDef = VampireDef {
    name: "Lupo Giovanni",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorReady,
                R::ActorClan("Giovanni"),
                R::NotHost,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady],
            &[Effect::BloodToTarget(1)],
        )
    }],
    ..VAMP
};

/// "Anarch: When you put a younger vampire in play from your uncontrolled
/// region, that vampire may burn a blood to become anarch. +1 strength."
pub static JACK_DRAKE: VampireDef = VampireDef {
    name: "Jack Drake",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::YoungerEntrantsMayTurnAnarch, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Once each round of combat, Jean can burn 1 blood to make
/// the damage from his hand strikes aggravated that round." Crossbreaker's.
pub static JEAN_LISLE: VampireDef = VampireDef {
    name: "Jean Lisle",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat: +2 strength."
pub static KHURSHID: VampireDef = VampireDef {
    name: "Khurshid",
    printed: &[own(Stat::Strength, 2, &[])],
    ..VAMP
};

/// "Camarilla: If Jun is in torpor, vampires with Blood Sorcery [tha]
/// controlled by your predator get +1 bleed."
pub static LIN_JUN: VampireDef = VampireDef {
    name: "Lin Jun",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::SourceInTorpor,
            R::ActorOfSourcesPredator,
            R::ActorHasDiscipline("tha"),
        ],
    }],
    ..VAMP
};

/// "Camarilla: Once each combat, Laecanus can press to end combat. Frenzy
/// cards cannot be played on him."
pub static LAECANUS: VampireDef = VampireDef {
    name: "Laecanus",
    printed: &[own(Stat::FrenzyImmune, 1, &[])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[],
        Limit::PerCombat,
        &[Effect::EndPressThisRound],
    )],
    ..VAMP
};

/// "Camarilla: You get 2 additional votes in any referendum to call a blood
/// hunt on Ilyana. Once each action, Ilyana may burn 1 blood to get +1
/// intercept."
pub static ILYANA_RAVIDOVICH: VampireDef = VampireDef {
    name: "Ilyana Ravidovich",
    printed: &[own(Stat::OwnerVotesInOwnBloodHunt, 2, &[])],
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, roll a 6-sided die. On a 1
/// or 2, Ozzy gets +1 stealth, on a 5 or 6, Ozzy gets -1 bleed and +1
/// strength. This effect lasts until your next unlock phase."
pub static OZZY_HYDE_WHITE: VampireDef = VampireDef {
    name: "J. Oswald \"Ozzy\" Hyde-White",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::UnlockDieRoll(&[
            (1, 2, &[Lasting::Stealth(1)]),
            (5, 6, &[Lasting::Bleed(-1), Lasting::Strength(1)]),
        ])],
    }],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, you may look at 1 card at
/// random from your predator's hand, and Jara may burn 1 blood to exchange
/// that card with a card from your predator's ash heap."
pub static JARA_DRORY: VampireDef = VampireDef {
    name: "Jara Drory",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[],
        &[Effect::LookAtRandomPredatorHandMayExchange],
    )],
    ..VAMP
};

/// "Camarilla Brujah Justicar: Jaroslav inflicts +2 damage with melee
/// weapons. He can inflict 1 damage on each of your prey's Sabbat vampires
/// as a Ⓓ action. +1 intercept."
pub static JAROSLAV_PASCEK: VampireDef = VampireDef {
    name: "Jaroslav Pascek",
    printed: &[own(Stat::MeleeDamage, 2, &[]), own(Stat::Intercept, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Seat, &[R::TargetPrey]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageSeatSectVampires {
                sect: Sect::Sabbat,
                n: 1,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Jason is blocked, the blocking vampire burns 1
/// blood after the resulting combat. Once per action, Jason can burn 1
/// blood to get +1 bleed."
pub static JASON_THE_WORLDS_VOICE: VampireDef = VampireDef {
    name: "Jason, The World's Voice",
    printed: &[own(Stat::BlockerBurnsAfterBlockedCombat, 1, &[])],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// Jibade el-Bahrawi: X Aye for X damage prevented.
const fn jibade(kind: TargetKind, actor: Actor) -> ModeDef {
    ModeDef {
        windows: &[Window::CombatDamagePrevention],
        actor,
        requires: &[R::HostReady, R::HostBloodAtLeast(1)],
        target: Some(TargetSpec {
            kind,
            filter: match kind {
                TargetKind::Card => &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::TargetInCombatWithDamage,
                ],
                _ => &[R::TargetAlly, R::TargetInCombatWithDamage],
            },
        }),
        terms: Some(Terms::XUnlockedHeld(crate::cards::Holding::Named("Aye"))),
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::HostBurnBlood(1),
            Effect::LockHostHeldX(crate::cards::Holding::Named("Aye")),
            Effect::PreventOnTargetXPlus(0),
        ],
    }
}

/// "Advanced, Laibon: If Jibade is ready, he may burn a blood and lock X Aye
/// on him to prevent X damage to any ally or retainer in combat." Merged:
/// `JIBADE_EL_BAHRAWI_MERGED`.
pub static JIBADE_EL_BAHRAWI_ADV: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    adv: true,
    abilities: &[
        jibade(TargetKind::Minion, Actor::Host),
        jibade(TargetKind::Minion, Actor::HostOutOfCombat),
        jibade(TargetKind::Card, Actor::Host),
        jibade(TargetKind::Card, Actor::HostOutOfCombat),
    ],
    ..VAMP
};

/// "Camarilla: Allies and retainers cost Joshua 1 less pool or blood to
/// recruit or employ. He gets +2 strength in combat with a Sabbat vampire."
pub static JOSHUA_TARNOPOLSKI: VampireDef = VampireDef {
    name: "Joshua Tarnopolski",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::AllyOrRetainer)],
        ),
        own(
            Stat::Strength,
            2,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Sabbat])],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 strength. Julio may burn a blood to get +1 intercept
/// when attempting to block a Camarilla vampire." Each time intercept is
/// needed, several times an action (LSJ 20040617).
pub static JULIO_MARTINEZ: VampireDef = VampireDef {
    name: "Julio Martinez",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
            R::ActingVampire,
            R::ActingSectIn(&[Sect::Camarilla]),
        ],
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Advanced, Laibon: Kamiri can inflict 2 unpreventable damage on a minion
/// as a Ⓓ action. [MERGED] Once each action, Kamiri may burn 1 blood to
/// give an acting Laibon +1 stealth." Unmerged, the [MERGED] text does
/// nothing (`KAMIRI_WA_ITHERERO_MERGED`).
pub static KAMIRI_WA_ITHERERO_ADV: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    adv: true,
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::OtherThanActor]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::DamageTarget(2),
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: If another ready vampire you control is a prince,
/// Katarina gets +1 stealth."
pub static KATARINA_KORNFELD: VampireDef = VampireDef {
    name: "Katarina Kornfeld",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::ControlsReadyTitledOther(&[TitleClass::Prince])],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your master phase, if Khalid is ready, you
/// may use a master phase action and discard a card that requires
/// Obfuscate [obf] from your hand to gain a pool."
pub static KHALID: VampireDef = VampireDef {
    name: "Khalid",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("obf"),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady, R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may look at the top card of
/// your library, and Kurt may burn 1 blood to move that card to the bottom
/// of your library. +1 intercept." Once each unlock phase; the move chosen
/// after the look (`Interrupt::MayBottomLooked`), not offered without the
/// blood; from torpor too (no "if ready").
pub static KURT_DENSCH: VampireDef = VampireDef {
    name: "Kurt Densch",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::LibraryAtLeast(1)],
        &[
            Effect::LookAtLibraryTop {
                of: LibraryOf::Own,
                n: 1,
            },
            Effect::MayBottomLookedForBlood(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Kyoko cannot hunt as normal. She may hunt by stealing a
/// blood from another ready vampire as a +1 stealth Ⓓ action." A hunt
/// (rules-qa 72.1), once each turn (RBK), its hunt bonus more blood from
/// the target (RTR 20030519), unsuccessful with none taken (LSJ
/// 20050720-2); a card's hunt (Abactor) stays hers with its own text (LSJ
/// 20090606), and an empty Kyoko must take this one.
pub static KYOKO_SHINSEGAWA: VampireDef = VampireDef {
    name: "Kyoko Shinsegawa",
    printed: &[own(Stat::CannotHunt, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::ActorReady, R::OtherThanActor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::StealBloodFromTarget(1),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: Lille gets +1 bleed when bleeding a Methuselah who
/// controls a ready Sabbat vampire. During your master phase, you may use
/// a master phase action to discard a card from your hand." The bled
/// Methuselah's, read live; each discard spends a master phase action, the
/// card replaced, from torpor too.
pub static LILLE_HAAKE: VampireDef = VampireDef {
    name: "Lille Haake",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Sabbat,
            not: false,
        }],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction],
        )
    }],
    ..VAMP
};

/// "Laibon: Luanda gets +1 strength for each Orun he has." Cards named
/// Orun on him, read live.
pub static LUANDA_MAGERE: VampireDef = VampireDef {
    name: "Luanda Magere",
    printed: &[Printed {
        stat: Stat::Strength,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::Held(crate::cards::Holding::Named("Orun")),
        requires: &[],
    }],
    ..VAMP
};

/// "Camarilla Prince of Houston: Once each turn, when Lucas blocks an
/// action, he may burn a blood instead of locking for the successful block
/// (before combat occurs)." Once in each Methuselah's turn (ANK
/// 20180719-4), asked as the block succeeds (`Interrupt::MayBurnForBlock`);
/// a locked blocker has no lock to replace.
pub static LUCAS_HALTON: VampireDef = VampireDef {
    name: "Lucas Halton",
    printed: &[own(Stat::MayBurnInsteadOfBlockLock, 1, &[])],
    ..VAMP
};

/// "Laibon: Strikes against Lucian cost an additional blood or life. A
/// minion opposing Lucian may choose not to strike. +3 bleed." Paid as the
/// strike is chosen (LSJ 20090703), a strike card's a cost reductions
/// apply to (LSJ 20070829-1), a granted strike's too (LSJ 20090529); not a
/// strike at a card on him (LSJ 20090528-2); a strike committed earlier
/// is still made (LSJ 20090528-2-2). Read live
/// (`Engine::printed_strike_toll`).
pub static LUCIAN_THE_PERFECT: VampireDef = VampireDef {
    name: "Lucian, the Perfect",
    printed: &[
        Printed {
            stat: Stat::StrikesAgainstToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[],
        },
        own(Stat::Bleed, 3, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Lucina gets +1 strength in combat with a vampire
/// whose capacity is 4 or less. During your unlock phase, if you control
/// the Edge, Lucina gains 1 blood." Capacity read live; the Edge as the
/// gain resolves, ordered among the phase's effects (rules-qa 6.1), from
/// torpor too.
pub static LUCINA: VampireDef = VampireDef {
    name: "Lucina",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(4)],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostControllerHasEdge],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla Prince of Glasgow: Katarina gets +1 bleed when bleeding a
/// Methuselah who controls a ready Ravnos."
pub static KATARINA: VampireDef = VampireDef {
    name: "Katarina",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ravnos"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static LAZARUS_JAMES: VampireDef = VampireDef {
    name: "Lazarus James",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Lisa gets -1 strength on the first round of combat."
pub static LISA_NOBLE: VampireDef = VampireDef {
    name: "Lisa Noble",
    printed: &[own(Stat::Strength, -1, &[R::FirstRound])],
    ..VAMP
};

/// "Sabbat Archbishop of Istanbul: If John is ready during your unlock
/// phase, he can burn 2 blood to burn 1 pool from your prey." Once in it
/// (rules-qa 6.6).
pub static JOHN_PALEOLOGUS: VampireDef = VampireDef {
    name: "John Paleologus",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::PreyBurnsPool(1)],
    )],
    ..VAMP
};

/// "Sabbat: During a referendum, Joseph may burn 1 blood to gain 1 vote. +1
/// strength." Locked too, once each referendum (ANK 20220705).
pub static JOSEPH_OGRADY: VampireDef = VampireDef {
    name: "Joseph O'Grady",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Advanced, Camarilla primogen: Lazarus gets one optional maneuver each
/// combat. [MERGED] Once each combat, Lazarus may burn 1 blood to get one
/// press, only usable to continue combat." Merged: `LAZARUS_MERGED`.
pub static LAZARUS_ADV: VampireDef = VampireDef {
    name: "Lazarus",
    adv: true,
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Advanced, Independent: Jeremy can enter combat with a younger vampire
/// controlled by your predator or prey as a Ⓓ action. [MERGED] Anarch
/// Baron of Los Angeles."
pub static JEREMY_MACNEIL_ADV: VampireDef = VampireDef {
    name: "Jeremy MacNeil",
    adv: true,
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::ActorReady,
        R::ControlledByPredatorOrPrey,
        R::Younger,
    ])],
    ..VAMP
};

/// "Camarilla: Once each combat, if the range is long, Juggler may burn 1
/// blood to strike: dodge and gain an additional strike (limited). Once
/// each combat, Juggler can burn 1 blood to get a maneuver."
pub static JUGGLER: VampireDef = VampireDef {
    name: "Juggler",
    abilities: &[
        ability(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::RangeLong, R::HostBloodAtLeast(1)],
            Limit::PerCombat,
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::Dodge),
                Effect::AdditionalStrikes {
                    n: 1,
                    limited: true,
                },
            ],
        ),
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::Maneuver],
        ),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Amsterdam: If you play a Gehenna card and Jesse is
/// ready, he unlocks."
pub static JESSE_MENKS: VampireDef = VampireDef {
    name: "Jesse Menks",
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::UnlockHost],
    }],
    ..VAMP
};

/// "Advanced, Independent: Jan can burn 3 blood to cancel a Gehenna card as
/// it is played. [MERGED] While Jan is Independent or Anarch and there are
/// any Gehenna cards in play, he gets +3 votes." Merged:
/// `JAN_PIETERZOON_MERGED`. As Khalu's: still played, its "do not replace"
/// ended (LSJ 20080630, ANK 20190104).
pub static JAN_PIETERZOON_ADV: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    adv: true,
    abilities: &[JAN_GEHENNA_CANCEL],
    ..VAMP
};

const JAN_GEHENNA_CANCEL: ModeDef = mode_of(
    &[Window::CardAsPlayed],
    Actor::Host,
    &[
        R::HostBloodAtLeast(3),
        R::PlayedCard(CardFilter::HasLabel(Label::Gehenna)),
    ],
    &[
        Effect::HostBurnBlood(3),
        Effect::CancelPlayed { refund: false },
    ],
);

/// "Camarilla: Karsh may enter combat with a locked non-Camarilla vampire
/// controlled by another Methuselah as a Ⓓ action. Once each round, he can
/// burn 1 blood to treat aggravated damage as normal damage for the current
/// round." The base card; the target unlocked by resolution, it fizzles
/// (ANK 20210124, LSJ 20070411, LSJ 20090514).
pub static KARSH: VampireDef = VampireDef {
    name: "Karsh",
    abilities: &[
        enter_combat(&[
            R::TargetVampire,
            R::ActorReady,
            R::NotControlled,
            R::TargetLocked,
            R::TargetSectNot(Sect::Camarilla),
        ]),
        ability(
            &[Window::CombatUntimed],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            Limit::PerRound,
            &[
                Effect::HostBurnBlood(1),
                Effect::AggravatedAsNormal {
                    lock: None,
                    outside_combat: false,
                },
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla: During your unlock phase, check your pool total. Jeremy
/// gains 1 blood if your pool total is even and burns 1 blood if your pool
/// total is odd."
pub static JEREMY_TALBOT: VampireDef = VampireDef {
    name: "Jeremy Talbot",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BloodByPoolParity { even: 1, odd: 1 }],
    }],
    ..VAMP
};

/// "Sabbat: During an action Lucita performs, she can burn 2 blood to
/// cancel a reaction card as it is played by a vampire with capacity 5 or
/// less, and its cost is not paid. [MERGED] Archbishop of Aragon." The
/// canceled card still played (ANK 20190104), its "do not replace" ended
/// (LSJ 20080630); once each action ("during", rules-digest D7); merged:
/// `LUCITA_MERGED`.
pub static LUCITA_ADV: VampireDef = VampireDef {
    name: "Lucita",
    adv: true,
    abilities: &[ability(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::ActorActing,
            R::HostBloodAtLeast(2),
            R::PlayedCard(CardFilter::Type(CardType::Reaction)),
            R::PlayedByVampireCapacityAtMost(5),
        ],
        Limit::PerAction,
        &[
            Effect::HostBurnBlood(2),
            Effect::CancelPlayed { refund: true },
        ],
    )],
    ..VAMP
};

/// Lucita merged: her base card's intercept penalty, her advanced card's
/// cancel; Archbishop of Aragon generated.
pub static LUCITA_MERGED: VampireDef = VampireDef {
    name: "Lucita",
    adv: true,
    printed: LUCITA.printed,
    abilities: LUCITA_ADV.abilities,
    ..VAMP
};

/// "Camarilla: Contracts cannot be placed on Iliana." No contract card
/// targets her, Clandestine Contract's combat included.
pub static ILIANA: VampireDef = VampireDef {
    name: "Iliana",
    printed: &[own(Stat::NoContractsOn, 1, &[])],
    ..VAMP
};

/// "Advanced, Anarch. [MERGED] Louis gets +1 level of Dominate [dom] and
/// Presence [pre]." Merged with his base card ("Camarilla."): Anarch, the
/// advanced card's sect (ANK 20180524).
pub static LOUIS_FORTIER_MERGED: VampireDef = VampireDef {
    name: "Louis Fortier",
    adv: true,
    levels: &["dom", "pre"],
    ..VAMP
};

/// Karsh merged: his base card's rush and aggravated damage as normal, his
/// advanced card's text, and "[MERGED] Imperator (3 votes): +1 intercept":
/// the title generated (`CryptCard::merged_title`; ANK 20190407), the
/// intercept his own.
pub static KARSH_MERGED: VampireDef = VampireDef {
    name: "Karsh",
    adv: true,
    printed: &[
        KARSH_ADV.printed[0],
        KARSH_ADV.printed[1],
        KARSH_ADV.printed[2],
        KARSH_ADV.printed[3],
        own(Stat::Intercept, 1, &[]),
    ],
    abilities: KARSH.abilities,
    ..VAMP
};

static KAHINA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::DamageYourCorrupted(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Independent. 1 vote (titled): Kahina can call a referendum to inflict 1
/// damage on each minion who has any of your corruption counters as a +1
/// stealth political action." One damage a minion, however many counters
/// (LSJ 20030820); the vote generated, kept through a sect change (LSJ
/// 20010714).
pub static KAHINA_THE_SORCERESS: VampireDef = VampireDef {
    name: "Kahina the Sorceress",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&KAHINA_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If you don't control a ready prince, Jezebelle gets an
/// additional vote in any referendum to declare a prince called by another
/// vampire." A referendum whose passing gives a prince's title: Praxis
/// Seizure, Horatio Ballard's, Zane's for a prince's title; read live.
pub static JEZEBELLE: VampireDef = VampireDef {
    name: "Jezebelle",
    printed: &[own(
        Stat::Votes,
        1,
        &[
            R::ControlsNoReadyTitled(&[TitleClass::Prince]),
            R::OtherCalledReferendum,
            R::ReferendumGrantsTitle(&[TitleClass::Prince]),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Jacob's capacity is increased by 4 while he is controlled. Your
/// predator can use a master phase action to discard a master card to
/// force you to discard your hand. Draw back up to your hand size
/// afterward." In torpor too; the master card discarded with the use.
pub static JACOB_THE_GLITCH: VampireDef = VampireDef {
    name: "Jacob, The Glitch",
    printed: &[own(Stat::Capacity, 4, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::HostControllersPredator,
            &[R::MasterPhaseActionLeft],
            &[Effect::SpendMasterPhaseAction, Effect::DiscardHand],
        )
    }],
    ..VAMP
};

/// "Independent: Any other Gangrel can search his or her controller's
/// library for an Animalism, Fortitude or Protean Master: Discipline card
/// and move it to himself or herself as a +1 stealth action." Any
/// Methuselah's Gangrel, Lord Ashton in torpor too (rules-digest D25); an
/// action requiring a Gangrel (LSJ 20080604); the card moved by his
/// ability, not played in the normal fashion (rules-qa 119.1, 131.4), never
/// onto a vampire with that Discipline superior; shuffled after.
pub static LORD_ASHTON: VampireDef = VampireDef {
    name: "Lord Ashton",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorClan("Gangrel"), R::NotHost],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchDisciplineMasterOntoActor(&["Animalism", "Fortitude", "Protean"]),
        ],
    }],
    ..VAMP
};

/// "Camarilla: Once each action, if Kaiser is ready, he can discard a card
/// requiring 1 or more Disciplines to reduce a bleed against you by 1."
pub static KAISER: VampireDef = VampireDef {
    name: "Kaiser",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::RequiresDiscipline,
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostReady, R::IsBleed, R::DirectedAtYou],
            &[Effect::ReduceBleed(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Brasília: +1 hand size."
pub static LUANA_DO_LAGO: VampireDef = VampireDef {
    name: "Luana do Lago",
    printed: &[own(Stat::HandSize, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: If Julia successfully bleeds, you get +1 transfer
/// this turn." A bleed for 1 or more, the influence phase following.
pub static JULIA_SOWINSKI: VampireDef = VampireDef {
    name: "Julia Sowinski",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TransfersThisTurn(1)],
    }],
    ..VAMP
};

/// "Camarilla: Once each turn, Katherine can burn 2 blood as she announces
/// a directed action to lock a younger vampire controlled by the target
/// Methuselah. +1 bleed." Alicia Cortez's target, as announced; a locked
/// one kept (rules-qa 57.10).
pub static KATHERINE_WIESE: VampireDef = VampireDef {
    name: "Katherine Wiese",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        windows: &[Window::ActionAsAnnounced],
        actor: Actor::Host,
        requires: &[R::ActorActing, R::ActionDirected, R::HostBloodAtLeast(2)],
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::Younger, R::ControlledByDirectedSeat],
        ),
        terms: None,
        waives_needed: false,
        limit: Some(Limit::PerTurn),
        effects: &[Effect::HostBurnBlood(2), Effect::LockTarget],
    }],
    ..VAMP
};

/// "Independent: Once each turn, if Kali is ready, you can discard 1 card at
/// random to reduce the cost of a location card or equipment card you play
/// by 1 pool." Baldesar Rossellini's reduction, announced with the card,
/// the discard paid with the cost.
pub static KALI: VampireDef = VampireDef {
    name: "Kali",
    printed: &[own(
        Stat::SeatPoolOffForRandomDiscard,
        1,
        &[
            R::ThisVampireReady,
            R::AnyOf(&[
                &[R::PlayedCard(CardFilter::Location)],
                &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
            ]),
        ],
    )],
    ..VAMP
};

/// "Independent: Janet must burn 1 blood to attempt to block." Paid as the
/// attempt is declared; none, no attempt (Muhandis's).
pub static JANET_LANGER: VampireDef = VampireDef {
    name: "Janet Langer",
    printed: &[own(Stat::BlockToll, 1, &[])],
    ..VAMP
};

/// "Independent: Josette can steal a vampire in torpor as a Ⓓ action that
/// costs 2 blood (the stolen vampire stays in torpor)." Graverobbing's
/// target; out of torpor by resolution, it fizzles (ANK 20210124).
pub static JOSETTE: VampireDef = VampireDef {
    name: "Josette",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            crate::cards::defs::GRAVEROBBING_TARGET,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::StealTargetVampire,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Jozz can enter combat with a vampire no more than twice his
/// capacity or with an ally as a Ⓓ action. Scarce." His capacity in play,
/// read live; scarce generated (LSJ 20011015).
pub static JOZZ: VampireDef = VampireDef {
    name: "Jozz",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AnyOf(&[
            &[R::TargetAlly],
            &[R::TargetVampire, R::TargetCapacityAtMostActorTimes(2)],
        ]),
    ])],
    ..VAMP
};

/// "Sabbat: La Viuda can draw up to 2 cards as a +1 stealth action (discard
/// down afterward)." The number picked as it resolves, before the draw
/// (Heart of Nizchetus's, rules-qa 11.1).
pub static LA_VIUDA_BLANCA: VampireDef = VampireDef {
    name: "La Viuda Blanca",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DrawUpToThenDiscardDown(2),
        ],
    )],
    ..VAMP
};

/// "Laibon: Langa may enter combat with a vampire controlled by another
/// Methuselah as a Ⓓ action."
pub static LANGA: VampireDef = VampireDef {
    name: "Langa",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
    ])],
    ..VAMP
};

/// "Camarilla: You can search your library for another copy of an action
/// card Ephraim plays after it is played and move that copy to your ash heap
/// (shuffle afterward). If the action succeeds, move the card to your hand."
/// Every action card type (rules-qa 60.4), asked once the card's as-played
/// window passes, a canceled one too (still played, ANK 20190104); a copy
/// milled, any copy of it in the ash heap returns as the action succeeds, a
/// fizzle included (rules-qa 113.25, 56.1).
pub static LORD_EPHRAIM_WAINWRIGHT: VampireDef = VampireDef {
    name: "Lord Ephraim Wainwright",
    printed: &[own(Stat::MillsPlayedActionCopy, 1, &[])],
    ..VAMP
};

/// "Independent. 1 vote (titled): During an action, Lydia can burn 1 blood
/// to get +1 stealth. She cannot use cards requiring Celerity [cel].
/// Scarce." Nergal's stealth, once each action when needed (rules-qa 6.6,
/// 79.1); a card's [cel] mode only is barred (LSJ 20050322-2); title and
/// scarcity generated (LSJ 20010714, LSJ 20011015).
pub static LYDIA_GRAND_PRAETOR: VampireDef = VampireDef {
    name: "Lydia, Grand Praetor",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Monaco: Cards requiring Potence [pot] cost Jann 1
/// fewer blood. +1 bleed." Against Lucian's toll only a strike card played
/// as the strike is chosen (LSJ 20090529): one committed at the maneuver
/// pays it as a strike.
pub static JANN_BERGER: VampireDef = VampireDef {
    name: "Jann Berger",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("pot")]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: While Johan is bleeding, any older vampire can burn 1 blood
/// to reduce the bleed amount by 1." Any Methuselah's vampire, his own
/// controller's and a torpid one too, before resolution, as often as paid
/// (rules-qa 79.3).
pub static JOHAN_WREDE: VampireDef = VampireDef {
    name: "Johan Wrede",
    abilities: &[mode_of(
        &[
            Window::ReactionDuringAction,
            Window::ActionDuring,
            Window::ActionWouldBeSuccessful,
        ],
        Actor::AnyMethuselahsVampire,
        &[
            R::IsBleed,
            R::ActingIsHost,
            R::ActorOlderThanHost,
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::ReduceBleed(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Amsterdam: If a political action card Johannes
/// plays or a referendum he calls is canceled, the Methuselah canceling it
/// burns 2 pool." The canceling card's or ability's player; an effect
/// (rules-qa D3); never a blood hunt, no vampire calls it.
pub static JOHANNES_CASTELEIN: VampireDef = VampireDef {
    name: "Johannes Castelein",
    printed: &[own(Stat::CancelerBurnsPool, 2, &[])],
    ..VAMP
};

/// "Camarilla: Unlock Joseph after any Methuselah puts a master location
/// in play." Played or put in play by another card, in torpor too.
pub static JOSEPH_DIGIACCOMO: VampireDef = VampireDef {
    name: "Joseph DiGiaccomo",
    riders: &[Rider {
        hook: Hook::MasterLocationEntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::UnlockHost],
    }],
    ..VAMP
};

/// "Camarilla: Kalila gets +1 stealth during actions directed at a
/// location." Bulscu's shape: an action at another Methuselah's location
/// (a locquipment too); one at her own Methuselah's is undirected (rules-qa
/// 17.2, 20.1), no stealth.
pub static KALILA: VampireDef = VampireDef {
    name: "Kalila",
    printed: &[own(
        Stat::Stealth,
        1,
        &[R::DirectedAtCard(&[CardFilter::Location])],
    )],
    ..VAMP
};

/// "Camarilla: If Keller is ready and unlocked, minions burn 1 blood or
/// life after bleeding you successfully." Mandatory, any Methuselah's
/// minion bleeding his controller for 1 or more after redirects (rules-qa
/// 24.4), as the bleed resolves (Alonso Petrodon's timing, rules-qa 57.1);
/// an ally burns life, burned at none.
pub static KELLER_THIEL: VampireDef = VampireDef {
    name: "Keller Thiel",
    riders: &[Rider {
        hook: Hook::BledSuccessfully,
        scope: RiderScope::Every,
        requires: &[R::HostReady, R::HostUnlocked],
        effects: &[Effect::ActingBurnsBloodOrLife(1)],
    }],
    ..VAMP
};

/// "Camarilla: Allies cannot block Lord Fianna. Red List. +1 stealth."
/// Stanislava's bar; Red List generated (`CryptCard::red_list`).
pub static LORD_FIANNA: VampireDef = VampireDef {
    name: "Lord Fianna",
    printed: &[
        own(Stat::AlliesCannotBlock, 1, &[]),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Lynn cannot have a haven (instead any haven that she would
/// receive is burned)." Burned as the step settles, however it came (an
/// equip, Secure Haven put on her, a move): the play itself legal, its cost
/// paid (rules-digest D14, D2).
pub static LYNN_THOMPSON: VampireDef = VampireDef {
    name: "Lynn Thompson",
    printed: &[own(Stat::BurnsHavensReceived, 1, &[])],
    ..VAMP
};

/// "Sabbat: Cards requiring Quietus [qui] cost Izhim 1 fewer blood. Weapons
/// cost him 1 fewer blood or pool. Black Hand. Seraph." The mode played
/// (rules-qa 38.4); Black Hand and Seraph generated (LSJ 20070322).
pub static IZHIM_ABD_AZRAEL: VampireDef = VampireDef {
    name: "Izhim abd Azrael",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("qui")]),
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Weapon))],
        ),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): Jamal gets +1 strength in combat with an
/// ally or a Camarilla vampire. Blood cursed. Red List. +1 bleed." Votes,
/// title, blood curse and Red List generated (LSJ 20010714).
pub static JAMAL: VampireDef = VampireDef {
    name: "Jamal",
    printed: &[
        own(
            Stat::Strength,
            1,
            &[R::AnyOf(&[
                &[R::OpponentAlly],
                &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
            ])],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Jayakumar can steal an equipment as a Ⓓ action that costs 2
/// blood." Another Methuselah's (rules-qa 90.4), one he can hold.
pub static JAYAKUMAR: VampireDef = VampireDef {
    name: "Jayakumar",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(2),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: Cards named Ecstasy, The Jones and XTC-Laced Blood cannot
/// target Johann." A master choosing him targets him (D6); a reaction to
/// his action or a combat card against him aims at him (rules-qa 121.75).
pub static JOHANN_MATHESON: VampireDef = VampireDef {
    name: "Johann Matheson",
    printed: &[own(
        Stat::UntargetableByCard,
        1,
        &[R::AnyOf(&[
            &[R::PlayedCard(CardFilter::Named("Ecstasy"))],
            &[R::PlayedCard(CardFilter::Named("Jones, The"))],
            &[R::PlayedCard(CardFilter::Named("XTC-Laced Blood"))],
        ])],
    )],
    ..VAMP
};

/// "Laibon magaji: Kabede gets +1 intercept during political actions."
pub static KABEDE_MARU: VampireDef = VampireDef {
    name: "Kabede Maru",
    printed: &[own(Stat::Intercept, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Independent: Once each round, Kiradin can burn 1 blood to get 1
/// additional strike (limited)."
pub static KIRADIN: VampireDef = VampireDef {
    name: "Kiradin",
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikes {
                n: 1,
                limited: true,
            },
        ],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): You can burn the Edge and use a discard
/// phase action to discard 1 card at random and draw its replacement from
/// the other library cards in your ash heap." Each discard phase action a
/// use (ANK 20190725), from torpor too (D25); the replacement picked
/// (advanced rules §1.11); votes generated (LSJ 20010714).
pub static LADY_CONSTANCIA: VampireDef = VampireDef {
    name: "Lady Constancia",
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Host,
        &[
            R::HasEdge,
            R::DiscardPhaseActionLeft,
            R::HandNotEmpty,
            R::OwnAshNotEmpty,
        ],
        &[
            Effect::BurnEdge,
            Effect::SpendDiscardPhaseAction,
            Effect::DiscardRandomReplaceFromAsh,
        ],
    )],
    ..VAMP
};

/// "Independent: Lizette can prevent 1 damage each combat. During a bleed
/// action, she can burn 1 blood to get +1 bleed." Omaya's prevention, once
/// over the combat (rules-qa 14.2); the bleed during her own bleed, before
/// resolution (ANK 20231124, LSJ 19970718), once (rules-qa 6.6).
pub static LIZETTE: VampireDef = VampireDef {
    name: "Lizette",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerAction,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Independent: If Lorenzo is ready at the end of combat and the opposing
/// minion would not, instead Lorenzo can burn 5 blood to move the opposing
/// minion to your ready region, with 1 life for an ally with no life. Red
/// List." At Amaranth's moment, after the preventions: not after Amaranth
/// resolves (ANK 20210705), the first replacement averting the others (RTR
/// 20010711); taken for good, the combat over (LSJ 20020618). Red List
/// generated.
pub static LORENZO_DETUONO: VampireDef = VampireDef {
    name: "Lorenzo Detuono",
    abilities: &[ability(
        &[Window::CombatGoingToTorpor],
        Actor::Host,
        &[
            R::OpponentGoingDownUnreplaced,
            R::ActorNotGoingDown,
            R::HostBloodAtLeast(5),
        ],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(5),
            Effect::TakeOpponentInsteadOfGoingDown { ally_life: 1 },
        ],
    )],
    ..VAMP
};

/// "Independent. 1 vote (titled): During the polling step of any
/// referendum, Luna can remove X political action cards in any ash heaps
/// from the game to get +X votes." Not the card of the action under way, in
/// limbo (LSJ 20070927), nor Charming Lobby (ANK 20220704); none on a
/// referendum passing automatically (PIB 20150105, LSJ 19980107); locked
/// too, once each referendum (ANK 20220705). The title generated, kept
/// through a sect change (LSJ 20010714).
pub static LUNA_GIOVANNI: VampireDef = VampireDef {
    name: "Luna Giovanni",
    abilities: &[ModeDef {
        terms: Some(Terms::RemoveFromAnyAsh {
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotesX],
        )
    }],
    ..VAMP
};

/// "Sabbat: When Icarus bleeds a Methuselah successfully, you may look at
/// that Methuselah's hand." The Methuselah bled, for 1 or more (rules-qa
/// 24.4); the look free, taken.
pub static ICARUS_THE_MANCHURIAN: VampireDef = VampireDef {
    name: "Icarus, The Manchurian",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PeekBledHandIfBearer],
    }],
    ..VAMP
};

/// "Sabbat: You may burn the Edge during your discard phase to unlock
/// Isouda." Offered while she is locked (rules-qa 48.7).
pub static ISOUDA_DE_BLAISE: VampireDef = VampireDef {
    name: "Isouda de Blaise",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge, R::HostLocked],
        &[Effect::BurnEdge, Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: Jacques can enter combat with an ally or younger vampire as a
/// Ⓓ action. +1 strength."
pub static JACQUES_MOLAY: VampireDef = VampireDef {
    name: "Jacques Molay",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AllyOrYounger,
    ])],
    ..VAMP
};

/// "Sabbat: After Andy goes to torpor, discard 2 cards at random (draw up
/// afterward)." As many as his controller has (ANK 20211010).
pub static JAGGEDY_ANDY: VampireDef = VampireDef {
    name: "Jaggedy Andy",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(2)],
    }],
    ..VAMP
};

/// "Sabbat: Non-combat cards cost Jane +1 blood." Of several types, the
/// type it is played as (PIB 20150924-2).
pub static JANE_SIMS: VampireDef = VampireDef {
    name: "Jane Sims",
    printed: &[own(Stat::BloodCostMore, 1, &[R::PlayedNotAsCombat])],
    ..VAMP
};

/// "Sabbat bishop: Joseph gets an additional +1 stealth on political
/// actions."
pub static JOSEPH_CAMBRIDGE: VampireDef = VampireDef {
    name: "Joseph Cambridge",
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

static KAI_SIMMONS_STEAL: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::StealSourceVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Sabbat: Titled Sabbat vampires controlled by other Methuselahs can call
/// a referendum to steal Kai as a +1 stealth political action." To the
/// caller's Methuselah; an action requiring a titled Sabbat vampire (LSJ
/// 20080604).
pub static KAI_SIMMONS: VampireDef = VampireDef {
    name: "Kai Simmons",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclarePolitical],
        actor: Actor::OtherMethuselahsMinion,
        requires: &[
            R::ActorVampire,
            R::ActorSectIn(&[Sect::Sabbat]),
            R::ActorTitleIn(&[TitleClass::Any]),
        ],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&KAI_SIMMONS_STEAL),
        ],
    }],
    ..VAMP
};

/// "Sabbat: Once each round, Konrad may treat 1 aggravated damage as
/// normal. He gets an optional press each combat." In his combat, his
/// prevention step, one point; outside it, once per damaging effect
/// (`Engine::damage_out_of_combat`; owner, rules-qa 122.96).
pub static KONRAD_FLEISCHER: VampireDef = VampireDef {
    name: "Konrad Fleischer",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::AggravatedDamagePending],
        Limit::PerRound,
        &[Effect::AggravatedToNormal(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Zara gets 1 optional press each combat. She can enter
/// combat with a Baali as a Ⓓ action."
pub static LADY_ZARA_SLATIKOV: VampireDef = VampireDef {
    name: "Lady Zara Slatikov",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::TargetClan("Baali"),
    ])],
    ..VAMP
};

/// "Sabbat bishop: When Laszlo calls a referendum, he may choose a younger
/// vampire. That vampire cannot cast votes or ballots in that referendum.
/// +1 bleed." Chosen before any vote, any Methuselah's.
pub static LASZLO_MIRAC: VampireDef = VampireDef {
    name: "Laszlo Mirac",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::Younger, R::NotAbstaining],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::ActorCalledReferendum, R::NoVotesCast],
            &[Effect::Abstain {
                lock: false,
                burn: 0,
            }],
        )
    }],
    ..VAMP
};

/// "Sabbat: An older vampire opposing Leo gets an optional maneuver on the
/// first round of combat." Granted as each combat starts, offered while
/// the opponent is still older (read live, rules-qa 111.46).
pub static LEO_WASHINGTON: VampireDef = VampireDef {
    name: "Leo Washington",
    printed: &[Printed {
        stat: Stat::FirstRoundManeuver,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat cardinal: Once each round, Lernean may burn 1 blood to get an
/// additional strike (limited)."
pub static LERNEAN: VampireDef = VampireDef {
    name: "Lernean",
    abilities: KIRADIN.abilities,
    ..VAMP
};

/// "Sabbat: Frenzy cards played on Aaron cost +1 blood or pool. Black
/// Hand." The frenzy card's player chooses (LSJ 20060831); Black Hand a
/// crypt trait.
pub static LORD_AARON_WESLEY_WILKSHIRE: VampireDef = VampireDef {
    name: "Lord Aaron Wesley Wilkshire",
    printed: &[own(Stat::FrenzyPlayedOnToll, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Brussels: Once each turn, when Lucubratio blocks,
/// he may discard a card that requires Auspex [aus] from your hand instead
/// of locking for the block." Once in each Methuselah's turn (ANK
/// 20180719-4), asked as the block succeeds.
pub static LUCUBRATIO: VampireDef = VampireDef {
    name: "Lucubratio",
    printed: &[own(
        Stat::MayDiscardInsteadOfBlockLock,
        1,
        &[R::HandHas(CardFilter::Discipline("aus"), 1)],
    )],
    ..VAMP
};

/// "Sabbat: If Luke bleeds successfully, he unlocks at the end of the
/// action." For 1 or more (rules-qa 24.4), if still ready then.
pub static LUKE_FELLOWS: VampireDef = VampireDef {
    name: "Luke Fellows",
    printed: &[own(Stat::UnlockAfterSuccessfulBleed, 1, &[])],
    ..VAMP
};

/// "Laibon: +1 stealth."
pub static INIKO: VampireDef = VampireDef {
    name: "Iniko, The Black Lion",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: Jack can burn 1 blood to get 1 additional strike
/// (limited), only usable to strike with the a weapon he used this round.
/// He gets first strike in combat with a werewolf." A weapon he used this
/// round, still on him: struck with, dodged or not, or used otherwise
/// (Bundi's prevention; owner, rules-qa 124.122); the strike declinable;
/// once a round by the "(limited)" (rules-qa 121.82). Merged:
/// `JACK_DAWSON_MERGED`.
pub static JACK_DAWSON_ADV: VampireDef = VampireDef {
    name: "Jack Dawson",
    adv: true,
    printed: &[own(
        Stat::FirstStrike,
        1,
        &[R::OpponentSubtype(Label::Werewolf)],
    )],
    abilities: &[mode_of(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::UsedWeaponThisRound],
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikeWithUsedWeapon,
        ],
    )],
    ..VAMP
};

/// "Laibon: Jibade gets +1 stealth when recruiting, employing, or taking an
/// action to put a vampire in play. Allies and retainers cost him 1 less
/// blood or pool." A card's recruit too: The Summoning [PRE] (LSJ
/// 20091207); the actions the Sterile trait bars (João Bilé's).
pub static JIBADE_EL_BAHRAWI: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]),
        own(Stat::Stealth, 1, &[R::ActionPutsVampireInPlay]),
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::AllyOrRetainer)],
        ),
    ],
    ..VAMP
};

/// Merged Jibade (rulebook "Advanced"): the base card's stealth and
/// discount, the advanced card's Aye shield; Laibon either way.
pub static JIBADE_EL_BAHRAWI_MERGED: VampireDef = VampireDef {
    name: "Jibade el-Bahrawi",
    adv: true,
    printed: JIBADE_EL_BAHRAWI.printed,
    abilities: JIBADE_EL_BAHRAWI_ADV.abilities,
    ..VAMP
};

/// "Laibon: Jubal gets +1 intercept when attempting to block a Ministry."
/// The acting vampire's clan, read live.
pub static JUBAL: VampireDef = VampireDef {
    name: "Jubal",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Ministry")])],
    ..VAMP
};

/// "Laibon: Younger vampires must burn 1 blood to attempt to block Kamiri.
/// If an ally blocks Kamiri and combat occurs, burn the ally at the end of
/// the action." Mithras's toll (rules-qa 41.3, 42.4); the ally burned by
/// the rule, not by Kamiri (ANK 20181022).
pub static KAMIRI_WA_ITHERERO: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    printed: &[JULIUS_TOLL, own(Stat::AllyBlockerBurnsAtActionEnd, 1, &[])],
    ..VAMP
};

/// Merged Kamiri (rulebook "Advanced"): the base card's toll and ally
/// burn, the advanced card's damage action and its [MERGED] stealth: any
/// Methuselah's acting Laibon, himself too, when stealth is needed
/// (rules-qa 3.2), in torpor too.
pub static KAMIRI_WA_ITHERERO_MERGED: VampireDef = VampireDef {
    name: "Kamiri wa Itherero",
    adv: true,
    printed: KAMIRI_WA_ITHERERO.printed,
    abilities: &[
        KAMIRI_WA_ITHERERO_ADV.abilities[0],
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring, Window::ReactionDuringAction],
                Actor::Host,
                &[
                    R::HostBloodAtLeast(1),
                    R::ActingSectIn(&[Sect::Laibon]),
                    R::StealthNeeded,
                ],
                &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
            )
        },
    ],
    ..VAMP
};

/// "Laibon: Once each combat, The Kikiyaon may burn a blood to get a
/// maneuver. Flight [FLIGHT]." Tharmas's; Flight generated (rules-qa
/// 84.37).
pub static THE_KIKIYAON: VampireDef = VampireDef {
    name: "Kikiyaon, The",
    abilities: THARMAS.abilities,
    ..VAMP
};

/// "Independent: During your discard phase, Ibn Khaldun can burn 1 blood to
/// unlock. He cannot use cards requiring Celerity [cel]. Scarce." Once in
/// the phase, from torpor too (D25, Pherydima's), not offered while
/// unlocked (rules-qa 48.7); a card's [cel] mode only barred (LSJ
/// 20050322-2). Scarce generated (LSJ 20011015).
pub static IBN_KHALDUN: VampireDef = VampireDef {
    name: "Ibn Khaldun, Scholar",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Camarilla: Igo does not get the usual +1 stealth when hunting." Zöe's:
/// the rulebook hunt only, a card's hunt keeps its stealth (PIB
/// 20150820-2).
pub static IGO_THE_HUNGRY: VampireDef = VampireDef {
    name: "Igo the Hungry",
    printed: &[own(Stat::Stealth, -1, &[R::RulebookHunt])],
    ..VAMP
};

/// "Sabbat: Once each round, Janey can burn 1 blood to make the damage from
/// her hand strikes aggravated for the current round." Lady Vadislava's,
/// after both strikes are chosen too (RTR 19960112).
pub static JANEY_PICKMAN: VampireDef = VampireDef {
    name: "Janey Pickman",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Independent: Janni inflicts +1 damage when striking with a weapon. She
/// can enter combat with a Ministry as a Ⓓ action. Blood cursed." Melee or
/// ranged, none on a strike dealing none (RTR 19960221), of the strike's
/// kind (RTR 19970630); another Methuselah's Ministry. Blood cursed
/// generated.
pub static JANNI: VampireDef = VampireDef {
    name: "Janni",
    printed: &[own(Stat::WeaponStrikeDamage, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Ministry"),
    ])],
    ..VAMP
};

/// "Sabbat: Jayne gets +1 stealth during hunt actions and -1 stealth during
/// other actions. During your unlock phase, if he is ready, you can move
/// the card named Society of Leopold (if any) to a ready vampire. Red
/// List." A card's hunt too (rules-qa 72.5); any Methuselah's Society of
/// Leopold to any Methuselah's ready vampire, chosen as used (41.7). Red
/// List generated.
pub static JAYNE_JONESTOWN: VampireDef = VampireDef {
    name: "Jayne Jonestown",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsHunt]),
        own(Stat::Stealth, -1, &[R::OtherNonHuntAction]),
    ],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::TargetCard(CardFilter::Named("Society of Leopold"))],
        ),
        terms: Some(Terms::VampireToHoldTarget {
            anyone: true,
            ready: true,
        }),
        ..mode_of(&[Window::UnlockPhaseOwn], Actor::Host, &[R::HostReady], &[])
    }],
    ..VAMP
};

/// "Camarilla: If the Edge is not controlled, Jazz may give you control of
/// it as a +1 stealth action." Undirected.
pub static JAZZ_WENTWORTH: VampireDef = VampireDef {
    name: "Jazz Wentworth",
    abilities: &[ModeDef {
        requires: &[R::EdgeUncontrolled],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::GainEdge,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: Justine does not lock when she successfully blocks
/// a vampire with a capacity below 4." Durga Syn's, the capacity read as
/// the block succeeds (D30).
pub static JUSTINE: VampireDef = VampireDef {
    name: "Justine, Elder of Dallas",
    printed: &[own(
        Stat::NoLockForBlocking,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(3)],
    )],
    ..VAMP
};

/// "Independent: Red List. +1 stealth. [MERGED] 3 votes (titled): Kemintiri
/// can play minion cards requiring a Camarilla vampire, a Ventrue, and/or a
/// justicar title as if she met that/those requirement(s)." (Advanced.)
/// Red List generated. Unmerged, the [MERGED] text does nothing
/// (`KEMINTIRI_MERGED`).
pub static KEMINTIRI_ADV: VampireDef = VampireDef {
    name: "Kemintiri",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Lazarus may inflict 1R damage as a strike."
const LAZARUS_STRIKE: ModeDef = mode_of(
    &[Window::CombatStrikeDeclaration],
    Actor::Host,
    &[],
    &[Effect::Strike(StrikeKind::Damage {
        n: 1,
        ranged: true,
        aggravated: false,
    })],
);

/// "Camarilla primogen: Lazarus may inflict 1R damage as a strike."
pub static LAZARUS: VampireDef = VampireDef {
    name: "Lazarus",
    abilities: &[LAZARUS_STRIKE],
    ..VAMP
};

/// Merged Lazarus (rulebook "Advanced"): the base card's strike, the
/// advanced card's maneuver and its [MERGED] press, once each combat, in
/// the press step (PIB 20150121), only to continue.
pub static LAZARUS_MERGED: VampireDef = VampireDef {
    name: "Lazarus",
    adv: true,
    abilities: &[
        LAZARUS_STRIKE,
        MANEUVER_EACH_COMBAT,
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::NoContinuePress],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::Press],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Lena cannot receive any title." A title card naming her not
/// played (LSJ 20100129), one gained without a card a no-op: Persona Non
/// Grata's.
pub static LENA_ROWE: VampireDef = VampireDef {
    name: "Lena Rowe",
    printed: &[own(Stat::CannotGainTitle, 1, &[])],
    ..VAMP
};

/// "Sabbat: Gangrel antitribu get -1 intercept when attempting to block
/// Leon." Rutor's: any Methuselah's blocker (D11), whenever the block is
/// attempted (D15).
pub static LEON: VampireDef = VampireDef {
    name: "Leon",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentClan("Gangrel antitribu")],
    )],
    ..VAMP
};

/// "Independent: Lorrie cannot play reaction cards, have equipment or
/// retainers, maneuver to long, or press to end. She gets an additional
/// strike (limited) each round and a press each combat. Non-hunt actions
/// cost her an additional pool. +1 strength. Scarce. Sterile." The strike
/// and the press mandatory (LSJ 20051016, LSJ 20051017), the press only
/// to continue (Adrino's); no equip, employ or steal of either (LSJ
/// 20050315, LSJ 20010210); the pool paid as the action resolves, a card
/// hunt free (rules-qa 72.5, 117.4).
pub static LORRIE_DUNSIRN: VampireDef = VampireDef {
    name: "Lorrie Dunsirn",
    printed: &[
        own(Stat::CannotPlay, 1, &[R::PlayedAsReaction]),
        own(Stat::NoEquipmentOrRetainers, 1, &[]),
        own(Stat::NoManeuverToLong, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
        own(Stat::AdditionalStrikeEachRound, 1, &[]),
        own(Stat::MandatoryContinuePress, 1, &[]),
        own(Stat::ActionPoolCost, 1, &[R::OtherNonHuntAction]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Once each turn, if Louhi is ready, she can burn 1
/// blood to cancel an action card as it is played by a vampire controlled
/// by your predator (the acting minion does not lock)." Any action card
/// (ANK 20200813-2) a vampire plays, never one another card puts in play
/// (RTR 20001020, ANK 20201229); the action not taken, the vampire free to
/// attempt it again (RBK cancel-a-card).
pub static LOUHI: VampireDef = VampireDef {
    name: "Louhi",
    abilities: &[ability(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[
            R::ActorReady,
            R::HostBloodAtLeast(1),
            R::PlayedCard(CardFilter::ActionCard),
            R::PlayedByPredatorsVampire,
        ],
        Limit::PerTurn,
        &[
            Effect::HostBurnBlood(1),
            Effect::CancelPlayed { refund: false },
        ],
    )],
    ..VAMP
};

/// "Camarilla: +1 strength."
pub static LUCCIA_PACIOLA: VampireDef = VampireDef {
    name: "Luccia Paciola",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: Lucian may steal equipment as a strike."
/// Durga Syn's strike, free: never an equipment he may not hold (LSJ
/// 19980206: a second Leather Jacket); the stolen card not usable by him
/// this round (`CombatCtx::stolen_this_round`; RBK steal-equipment).
pub static LUCIAN: VampireDef = VampireDef {
    name: "Lucian",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetOnOpposingCombatant,
                R::ActorMayHoldTarget,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[],
            &[Effect::Strike(StrikeKind::StealEquipment)],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: +1 stealth."
pub static LUCRETIA_CESS_QUEEN: VampireDef = VampireDef {
    name: "Lucretia, Cess Queen",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static LYDIA_VAN_CUELEN: VampireDef = VampireDef {
    name: "Lydia Van Cuelen",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat: Ian may play cards that require a Discipline as though he has
/// the basic level of that Discipline. Each Master: Discipline card placed
/// on him gives him the superior level of that Discipline." A grant, not
/// the Discipline (LSJ 19980303): one requirement of a multi-Discipline card
/// at most, never with another grant (LSJ 20011217, 20020218), chosen over
/// an Infernal Familiar with no counter then (RTR 20020501), met for the
/// cards its card brings in (LSJ 20080205-2); a master: Discipline card on
/// him superior, read live.
pub static IAN_FORESTAL: VampireDef = VampireDef {
    name: "Ian Forestal",
    printed: &[
        own(Stat::PlaysMissingAsBasic, 1, &[]),
        own(Stat::MasterDisciplineSuperior, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Ignazio can enter combat with a vampire with capacity 6 or
/// less controlled by your predator or prey as a Ⓓ action. +1 strength."
/// Black Annis's filter (rules-qa 125.73): a ready vampire, capacity as his
/// controller reads it, re-read at resolution (125.182).
pub static IGNAZIO_GIOVANNI: VampireDef = VampireDef {
    name: "Ignazio Giovanni",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
        R::TargetVampire,
        R::TargetCapacityAtMost(6),
    ])],
    ..VAMP
};

/// "Sabbat Archbishop of Miami: Imogen can exchange one random card from the
/// hand of your prey or predator for one library card from that
/// Methuselah's ash heap as a +1 stealth Ⓓ action." The Methuselah and the
/// ash card named as announced (D1; Lenelle's LSJ 20000222), library cards
/// only (LSJ 19990525); the hand card drawn at random as it resolves; the
/// named card gone, or the hand empty, nothing.
pub static IMOGEN: VampireDef = VampireDef {
    name: "Imogen",
    abilities: &[printed_action(
        target(
            TargetKind::Seat,
            &[R::TargetPredatorOrPrey, R::TargetAshHasLibraryCard],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::ExchangeRandomHandForNamedAsh,
        ],
    )],
    ..VAMP
};

/// "Sabbat. Black Hand Seraph: Once each round, Jalan may burn 1 blood to
/// treat aggravated damage as normal. He gets 1 optional press each
/// combat." Karsh's ability, for that round of combat; outside his combat
/// too, once per damaging effect (`Engine::damage_out_of_combat`; Konrad
/// Fleischer's template, owner, rules-qa 122.96); Black Hand and Seraph
/// generated.
pub static JALAN_AAJAV: VampireDef = VampireDef {
    name: "Jalan-Aajav",
    printed: &[own(Stat::CombatPress, 1, &[])],
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::AggravatedAsNormal {
                lock: None,
                outside_combat: true,
            },
        ],
    )],
    ..VAMP
};

const JAN_HAND_SIZE: Printed = own(Stat::EachMethuselahHandSize, -1, &[R::ThisVampireReady]);

/// "Camarilla: While Jan is ready, every Methuselah's hand size is reduced
/// by 1. +1 bleed." His controller's too, read live (D13). Merged:
/// `JAN_PIETERZOON_MERGED`.
pub static JAN_PIETERZOON: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    printed: &[JAN_HAND_SIZE, own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Jan Pieterzoon (rulebook "Advanced"): the base card's hand size
/// and bleed, the advanced card's Gehenna cancel and "[MERGED] While Jan is
/// Independent or Anarch and there are any Gehenna cards in play, he gets
/// +3 votes"; Independent, the advanced card's sect (ANK 20180524).
pub static JAN_PIETERZOON_MERGED: VampireDef = VampireDef {
    name: "Jan Pieterzoon",
    adv: true,
    printed: &[
        JAN_HAND_SIZE,
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Votes,
            3,
            &[
                R::SourceSectIn(&[Sect::Independent, Sect::Anarch]),
                R::GehennaInPlay(1),
            ],
        ),
    ],
    abilities: &[JAN_GEHENNA_CANCEL],
    ..VAMP
};

/// "Camarilla Prince of Barcelona: Javier burns 1 less blood when rescuing
/// a vampire in torpor. +1 bleed." The action's cost, whoever pays it (PIB
/// 20110918, LSJ 20020304-2). Merged: `JAVIER_MONTOYA_MERGED`.
pub static JAVIER_MONTOYA_BASE: VampireDef = VampireDef {
    name: "Javier Montoya",
    printed: &[own(Stat::RescueDiscount, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Javier Montoya (rulebook "Advanced"): the base card's rescue
/// discount and bleed, the advanced card's Anarch unlock; "[MERGED] Baron
/// of Barcelona" generated over the base's prince title.
pub static JAVIER_MONTOYA_MERGED: VampireDef = VampireDef {
    name: "Javier Montoya",
    adv: true,
    printed: &[own(Stat::RescueDiscount, 1, &[]), own(Stat::Bleed, 1, &[])],
    abilities: &[JAVIER_UNLOCK],
    ..VAMP
};

/// "Sabbat: If Kazimir blocks, he gets 1 optional press during the
/// resulting combat. Black Hand. Seraph." Only the combat his block began
/// (rules-qa 122.74's "resulting combat"); Black Hand and Seraph generated.
pub static KAZIMIR_SAVOSTIN: VampireDef = VampireDef {
    name: "Kazimir Savostin",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::ActorBlockedThisCombat],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    ..VAMP
};

/// "Sabbat priscus: If Kendrick is ready during your master phase, you may
/// look at a card at random from your prey's hand. If it is a political
/// action card, your prey discards it." Once each master phase, no master
/// phase action spent; the prey draws back up (rules-qa 71.8).
pub static KENDRICK: VampireDef = VampireDef {
    name: "Kendrick",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady],
        &[Effect::LookAtRandomPreyHandCard {
            discard_if: Some(CardFilter::Type(CardType::PoliticalAction)),
        }],
    )],
    ..VAMP
};

/// "Camarilla Prince of Amsterdam: Klaus may cancel the effects of one of
/// your prey's hunting grounds." Each use of a prey's hunting ground's
/// ability, that use spent (rules-qa 126.108); from torpor too (LSJ
/// 20030819).
pub static KLAUS_VAN_DER_VEKEN: VampireDef = VampireDef {
    name: "Klaus van der Veken",
    printed: &[own(Stat::CancelsPreyHuntingGround, 1, &[])],
    ..VAMP
};

const KEMINTIRI_VS_VENTRUE: [Printed; 2] = [
    own(Stat::Bleed, 1, &[R::TargetSeatControlsClan(&["Ventrue"])]),
    own(
        Stat::Stealth,
        1,
        &[R::IsBleed, R::TargetSeatControlsClan(&["Ventrue"])],
    ),
];

const KEMINTIRI_RUSHES: [ModeDef; 2] = [
    ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Ventrue")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    },
    printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::NotControlled, R::ActorReady, R::TargetClan("Ventrue")],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    ),
];

/// "Independent: Kemintiri gets +1 bleed and +1 stealth when bleeding a
/// Methuselah who controls a Ventrue. Any Ventrue can enter combat with her
/// as a Ⓓ action. She can enter combat with a Ventrue as a +1 stealth Ⓓ
/// action." A torpid Ventrue counted (rules-qa 53.8), read as the bleed
/// resolves; another Methuselah's ready Ventrue, an action requiring a
/// Ventrue (LSJ 20080604). Merged: `KEMINTIRI_MERGED`.
pub static KEMINTIRI: VampireDef = VampireDef {
    name: "Kemintiri",
    printed: &KEMINTIRI_VS_VENTRUE,
    abilities: &KEMINTIRI_RUSHES,
    ..VAMP
};

/// Merged Kemintiri (rulebook "Advanced"; rules-qa 111.19): the base card's
/// Ventrue bleed, stealth and rushes, the advanced card's +1 stealth and Red
/// List, its [MERGED] 3 votes (`CryptCard::merged_title`) and plays: minion
/// cards she plays only (LSJ 20050721), as Karl Schrekt, Victor Gerard and
/// Gem Ghastly (without her Methuselah).
pub static KEMINTIRI_MERGED: VampireDef = VampireDef {
    name: "Kemintiri",
    adv: true,
    printed: &[
        own(Stat::Stealth, 1, &[]),
        KEMINTIRI_VS_VENTRUE[0],
        KEMINTIRI_VS_VENTRUE[1],
        own(Stat::PlaysAsCamarilla, 1, &[]),
        own(Stat::PlaysAsJusticar, 1, &[]),
    ],
    abilities: &KEMINTIRI_RUSHES,
    plays_as: Some(PlaysAs {
        clans: &["Ventrue"],
        methuselah: false,
    }),
    ..VAMP
};

/// "Independent. 2 votes (titled): +1 bleed." A personal title, kept
/// through a sect change (LSJ 20010714).
pub static KEPHAMOS: VampireDef = VampireDef {
    name: "Kephamos, High Priest of Marrakech",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Kay'tall gets +1 stealth during political actions.
/// Vampires with any corruption counters cannot cast votes or ballots
/// against referendums called by Khay'tall." Any Methuselah's vampire,
/// anyone's counters, read live: a counter gained after casting voids the
/// cast against (PIB 20141026-2).
pub static KHAYTALL: VampireDef = VampireDef {
    name: "Khay'tall, Snake of Eden",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsPolitical]),
        Printed {
            stat: Stat::NoVotesAgainst,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorVampire, R::ActorCorrupted],
        },
    ],
    ..VAMP
};

/// "Independent: Kostantin can steal an equipment as a +1 stealth Ⓓ
/// action." Not a second vehicle (rules-qa 17.4).
pub static KOSTANTIN: VampireDef = VampireDef {
    name: "Kostantin, Baro of the Caravan",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: Once each turn, if Krassimir is blocked, he can unlock and
/// end the action before block resolution. He cannot use cards requiring
/// Celerity [cel]. Scarce." Change of Target's end: reached resolution, NRA
/// (LSJ 20011202-2); each player's turn (ANK 20180719-4); a card's [cel]
/// mode only barred (LSJ 20050322-2). Scarce generated.
pub static KRASSIMIR: VampireDef = VampireDef {
    name: "Krassimir",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::ActionBlocked],
        Actor::Host,
        &[R::ActorActing],
        Limit::PerTurn,
        &[Effect::EndBlockedAction],
    )],
    ..VAMP
};

/// "Camarilla: You get 2 additional votes in referendums to call blood
/// hunts against Lithrac. Lithrac gets +1 stealth when taking an action to
/// enter combat with another minion." Ilyana Ravidovich's and Adhiambo's.
pub static LITHRAC: VampireDef = VampireDef {
    name: "Lithrac",
    printed: &[
        own(Stat::OwnerVotesInOwnBloodHunt, 2, &[]),
        own(Stat::Stealth, 1, &[R::ActionEntersCombat]),
    ],
    ..VAMP
};

/// "Camarilla Tremere Slave: Flight [FLIGHT]." (rules-qa 113.2.)
pub static LUMA: VampireDef = VampireDef {
    name: "Luma, Stone Beauty",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Independent: If Intisar is ready and you have the Edge during your
/// unlock phase, you can give another Methuselah 1 pool to lock a minion
/// they control." One pool, one minion (LSJ 20010716); the Edge kept; any
/// minion of theirs, a locked one a legal no-op (rules-qa 16.4), in torpor
/// too; once each unlock phase (D7).
pub static INTISAR: VampireDef = VampireDef {
    name: "Intisar",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::NotControlled]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady, R::HasEdge, R::PoolAtLeast(1)],
            &[Effect::GivePoolToTargetController(1), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// Ivan Krenyenko's unlock-phase search.
const IVAN_SEARCH: ModeDef = mode_of(
    &[Window::UnlockPhaseOwn],
    Actor::Host,
    &[R::HostReady, R::LibraryAtLeast(1)],
    &[Effect::SearchLibraryToHand {
        filter: CardFilter::EquipmentWithout(&[Label::Location]),
        shown: true,
    }],
);

/// "Independent: If Ivan is ready during your unlock phase, you can search
/// your library for a non-location equipment card, reveal it and move it to
/// your hand. +1 strength." Once each unlock phase (D7), not with an empty
/// library (rules-qa 122.213). Merged: `IVAN_KRENYENKO_MERGED`.
pub static IVAN_KRENYENKO: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[IVAN_SEARCH],
    ..VAMP
};

/// Merged Ivan Krenyenko (rulebook "Advanced"): the base card's search and
/// +1 strength, the advanced card's discount and +1 bleed, the [MERGED] +1
/// strength (+2 in all).
pub static IVAN_KRENYENKO_MERGED: VampireDef = VampireDef {
    name: "Ivan Krenyenko",
    adv: true,
    printed: &[
        IVAN_DISCOUNT,
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    abilities: &[IVAN_SEARCH],
    ..VAMP
};

const JACK_ENTRY: &[Rider] = &[Rider {
    hook: Hook::EntersPlay,
    scope: RiderScope::Every,
    requires: &[],
    effects: &[Effect::EquipFromHandOnEntry(CardFilter::HasLabel(
        Label::Weapon,
    ))],
}];

/// "Independent: When you move Jack from your uncontrolled region to your
/// ready region, you may equip him with a weapon card from your hand (pay
/// the cost to equip as normal)." Out of the uncontrolled region only, not
/// a merge (LSJ 20051223); the weapon's requirements apply (LSJ
/// 20011214); not an equip action (LSJ 20080815); before any contest (LSJ
/// 20080526). Merged: `JACK_DAWSON_MERGED`.
pub static JACK_DAWSON: VampireDef = VampireDef {
    name: "Jack Dawson",
    riders: JACK_ENTRY,
    ..VAMP
};

/// Merged Jack Dawson (rulebook "Advanced"): both cards' text.
pub static JACK_DAWSON_MERGED: VampireDef = VampireDef {
    name: "Jack Dawson",
    adv: true,
    printed: JACK_DAWSON_ADV.printed,
    abilities: JACK_DAWSON_ADV.abilities,
    riders: JACK_ENTRY,
    ..VAMP
};

/// "Independent: Once each turn after combat ends, Jalal can burn 1 blood
/// to start a new combat with the opposing minion. Blood cursed." Akram's
/// (LSJ 19980109, RTR 20020501, ANK 20180719-4). Blood cursed generated.
pub static JALAL_SAYAD: VampireDef = VampireDef {
    name: "Jalal Sayad",
    abilities: &[COMBAT_AGAIN_ONCE_EACH_TURN],
    ..VAMP
};

/// "Independent: Joaquina gets +1 stealth during equip actions."
pub static JOAQUINA_AMAYA: VampireDef = VampireDef {
    name: "Joaquina Amaya",
    printed: &[own(Stat::Stealth, 1, &[R::IsEquipAction])],
    ..VAMP
};

/// "Sabbat: Jorge gets +1 bleed when bleeding a Methuselah who controls a
/// ready Sabbat vampire." The bled Methuselah, read live (D13).
pub static JORGE_DE_LA_MUERTE: VampireDef = VampireDef {
    name: "Jorge De La Muerte, The Agent",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Sabbat,
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat: Julian gets 1 optional press each combat."
pub static JULIAN_SANDERS: VampireDef = VampireDef {
    name: "Julian Sanders",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Independent: Kalinda can bleed with +1 bleed as a +1 stealth Ⓓ action
/// that costs 2 blood. Blood cursed." The Arcadian's bleed at 2 blood (a
/// bleed for every bleed reader); blood cursed generated.
pub static KALINDA_G2: VampireDef = VampireDef {
    name: "Kalinda",
    group: Some(2),
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[R::ActorBloodAtLeast(2)],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::PayBlood(2),
            Effect::AddStealth(1),
            bleed(1, false),
        ],
    )],
    ..VAMP
};

/// "Independent: Kanimana may put a research counter on herself as a +1
/// stealth action that costs 1 blood. While she is ready, your hand size is
/// +X, where X is the number of research counters on her. Scarce." Nahir's
/// counters; undirected; the hand size live, not in torpor (D25). Scarce
/// generated.
pub static KANIMANA_BELGHAZI: VampireDef = VampireDef {
    name: "Kanimana Belghazi",
    printed: &[Printed {
        stat: Stat::HandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::Counters(MinionCounter::Research),
        requires: &[R::ThisVampireReady],
    }],
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::ActorCounter(MinionCounter::Research),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: If Idalia performs a successful equip action, she can unlock
/// during the next discard phase." Szechenyi Jolán's: that turn's discard
/// phase, once, while locked (rules-qa 69.9, 48.7); any equip action of
/// hers, a fizzle counting (56.1, 127.233).
pub static IDALIA: VampireDef = VampireDef {
    name: "Idalia, Prophet of Guadalajara",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorEquipActionThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: During the first round of each combat, Jacko gets 1 optional
/// additional strike not counting against the limit." Joaquin Murietta's,
/// unlimited as Chun Hei's.
pub static JACKO: VampireDef = VampireDef {
    name: "Jacko",
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AdditionalStrikes {
            n: 1,
            limited: false,
        }],
    )],
    ..VAMP
};

/// "Once each combat, Lambach can burn 1 blood to make the damage from his
/// hand strikes aggravated for the current round": Bajazet's (RTR 19960112).
const LAMBACH_AGGRAVATES: ModeDef = ability(
    &[Window::CombatUntimed],
    Actor::Host,
    &[R::HostBloodAtLeast(1)],
    Limit::PerCombat,
    &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
);

/// "[MERGED] Lambach can unlock after successfully performing an action to
/// put a vampire in play": Keegan's after-resolution unlock (a fizzle
/// counting, ANK 20220218), on the actions the Sterile trait bars.
const LAMBACH_UNLOCK: ModeDef = mode_of(
    &[Window::ActionAfterResolution],
    Actor::Host,
    &[
        R::ActorActing,
        R::ActionSuccessful,
        R::ActionPutsVampireInPlay,
        R::HostLocked,
    ],
    &[Effect::UnlockActor],
);

/// "Sabbat cardinal: Once each combat, Lambach can burn 1 blood to make the
/// damage from his hand strikes aggravated for the current round. +1
/// strength." Cardinal generated. Merged: `LAMBACH_MERGED`.
pub static LAMBACH: VampireDef = VampireDef {
    name: "Lambach",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[LAMBACH_AGGRAVATES],
    ..VAMP
};

/// Merged Lambach (rulebook "Advanced"): the base card's aggravation and
/// strength, the advanced card's Eye search and its [MERGED] unlock;
/// Independent with 2 votes, the advanced card's (ANK 20180524).
pub static LAMBACH_MERGED: VampireDef = VampireDef {
    name: "Lambach",
    adv: true,
    printed: LAMBACH.printed,
    abilities: &[LAMBACH_ADV.abilities[0], LAMBACH_AGGRAVATES, LAMBACH_UNLOCK],
    ..VAMP
};

/// "Sabbat: Allies and retainers requiring a Tzimisce or Vicissitude [vic]
/// cost the Tailor -1 blood or pool. +1 bleed." Dr. Oliver Genet's shape,
/// one reduction even with both; however it is put in play (ANK 20210913).
pub static LITTLE_TAILOR_OF_PRAGUE: VampireDef = VampireDef {
    name: "Little Tailor of Prague",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[
                R::PlayedCard(CardFilter::AllyOrRetainer),
                R::AnyOf(&[
                    &[R::PlayedCard(CardFilter::Clan("Tzimisce"))],
                    &[R::PlayedRequiresDiscipline("vic")],
                ]),
            ],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Luther gets +1 bleed when bleeding a Methuselah who controls a
/// ready Pander." The bled Methuselah as the bleed resolves (rules-qa 50.3).
pub static LUTHER: VampireDef = VampireDef {
    name: "Luther",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Pander"],
            not: false,
        }],
    )],
    ..VAMP
};
