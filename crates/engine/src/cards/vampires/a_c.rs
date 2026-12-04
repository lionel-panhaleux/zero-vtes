//! Vampire definitions: `A`–`C` shard.

use super::*;

pub static ABADDON: VampireDef = VampireDef {
    name: "Abaddon",
    abilities: &[
        MANEUVER_EACH_COMBAT,
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::Press],
        ),
    ],
    ..VAMP
};

/// "During an action, Abraham can discard a card requiring Blood Sorcery
/// [tha] to get +1 intercept or +1 stealth": stealth on his action, intercept
/// on his block attempt, each only when needed (rules-qa 3.2), once each
/// action (rules-qa 6.6).
pub static ABRAHAM_DUSABLE: VampireDef = VampireDef {
    name: "Abraham DuSable",
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Discipline("tha"),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::StealthNeeded],
                &[Effect::AddStealth(1)],
            )
        },
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Discipline("tha"),
            }),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionStealthIntercept],
                Actor::Host,
                &[R::InterceptNeeded],
                &[Effect::AddIntercept(1)],
            )
        },
    ],
    ..VAMP
};

/// "Abraham can play cards requiring a Tremere as if he were a Tremere.
/// While he is ready, you get +1 hand size." Cards he plays, played
/// normally (LSJ 20050119), not his Methuselah's (rules-qa 41.1): Outcast
/// Mage, recruited.
pub static ABRAHAM_MELLON: VampireDef = VampireDef {
    name: "Abraham Mellon",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    plays_as: Some(PlaysAs {
        clans: &["Tremere"],
        methuselah: false,
    }),
    ..VAMP
};

/// "Rescuing an older vampire from torpor costs Adelino -2 blood": the
/// action's cost, whoever pays it (PIB 20110918, LSJ 20020304-2); older:
/// of higher capacity (rules-qa 41.14).
pub static ADELINO_DA_SILVA: VampireDef = VampireDef {
    name: "Adelino Da Silva",
    printed: &[own(Stat::RescueDiscount, 2, &[R::OpponentOlder])],
    ..VAMP
};

/// "Adisa can enter combat with an ally or younger vampire as a Ⓓ action. If
/// she successfully hunts, she does not unlock as normal during her next
/// unlock phase." A successful hunt gets its blood, at capacity too
/// (owner, rules-qa 89.26).
pub static ADISA: VampireDef = VampireDef {
    name: "Adisa",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AllyOrYounger,
    ])],
    riders: &[Rider {
        hook: Hook::SuccessfulHunt,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Adrino gets 1 press (mandatory) each combat, only usable to continue
/// combat": he must use it before passing the press step, unless a press to
/// continue already stands — it then waits for a later round (rules-qa
/// 14.1).
pub static ADRINO_MANAUARA: VampireDef = VampireDef {
    name: "Adrino Manauara",
    printed: &[own(Stat::MandatoryContinuePress, 1, &[])],
    ..VAMP
};

pub static AISHA_AZ_ZAHRA: VampireDef = VampireDef {
    name: "Aisha az-Zahra",
    printed: &[own(Stat::Bleed, 1, &[])],
    // A referendum ability: once per referendum, while locked or in torpor
    // (ANK 20220705; advanced rules §3.7.6.4); the Anarchs counted again
    // through the polling (owner, 2026-11-19).
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[
            Effect::HostBurnBlood(1),
            Effect::AddVotesPerReadySect(Sect::Anarch),
        ],
    )],
    ..VAMP
};

/// "If Alabástrom is ready during your turn, you can unlock another ready
/// Gargoyle you control": once that turn (rules-qa 15.2). Flight is a bare
/// trait — no card in the engine pool requires it (rules-qa 16.6).
pub static ALABASTROM: VampireDef = VampireDef {
    name: "Alabástrom",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorReady,
                R::ActorClan("Gargoyle"),
                R::NotHost,
            ],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnTurn, R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

pub static ALEXA_DRAPER: VampireDef = VampireDef {
    name: "Alexa Draper",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("dom"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Vampires must burn 1 blood to cast votes and ballots against
/// referendums called by Alexander": each vampire casting against his
/// political action's referendum, himself included; a Methuselah's ballots
/// are not a vampire's (rules-qa 41.3).
pub static ALEXANDER_SILVERSON: VampireDef = VampireDef {
    name: "Alexander Silverson",
    printed: &[Printed {
        stat: Stat::VoteAgainstToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "After Alicia performs a successful directed action, you can discard a
/// political action card to lock a younger vampire controlled by (one of)
/// the target Methuselah(s)." Once per action (rules-qa 16.1).
pub static ALICIA_CORTEZ: VampireDef = VampireDef {
    name: "Alicia Cortez",
    abilities: &[ModeDef {
        windows: &[Window::ActionAfterResolution],
        actor: Actor::Host,
        requires: &[R::ActorActing, R::ActionDirected, R::ActionSuccessful],
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            // A locked vampire is a legal target with no effect: kept for
            // the cycling opportunity (rules-qa 16.4).
            filter: &[R::Younger, R::ControlledByDirectedSeat],
        }),
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::PoliticalAction),
        }),
        waives_needed: false,
        limit: Some(Limit::PerAction),
        effects: &[Effect::LockTarget],
    }],
    ..VAMP
};

/// "Once each turn, Aline can burn 1 blood to unlock after another Anarch
/// you control performs a successful action." In torpor too (LSJ 20011022).
pub static ALINE_GADEKE: VampireDef = VampireDef {
    name: "Aline Gädeke",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OtherActingControlled,
                R::ActingSectIn(&[Sect::Anarch]),
                R::ActionSuccessful,
                R::HostLocked,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockActor],
        )
    }],
    ..VAMP
};

pub static ANDRE_THE_MANIPULATOR: VampireDef = VampireDef {
    name: "André the Manipulator",
    printed: &[own(Stat::HandSize, 2, &[R::ThisVampireReady])],
    ..VAMP
};

pub static ARIANE: VampireDef = VampireDef {
    name: "Ariane",
    printed: &[own(Stat::Stealth, -1, &[R::ActionUndirected])],
    ..VAMP
};

/// "Aniel can burn 1 corruption counter or a card requiring a Discipline
/// from another ready minion as a +1 stealth Ⓓ action that costs 1
/// blood." One printed action on two kinds of target (one NRA identity,
/// `Effect::SameActionAs`): a card, directed at its controller, or a
/// minion with any corruption counters, directed at its controller;
/// undirected on Aniel's own Methuselah's (rulebook "Directed and
/// Undirected Actions": Ⓓ is a reminder).
pub static ANIEL: VampireDef = VampireDef {
    name: "Aniel",
    abilities: &[
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::RequiresDiscipline),
                    R::TargetOnReadyMinion,
                    R::NotHost,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BurnTargetCard,
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetCorrupted, R::ActorReady, R::OtherThanActor],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::BurnCorruptionFromTarget,
                Effect::SameActionAs(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Equipment cost Anne-Marie -1 pool": equipment she equips, from hand or
/// put on her by another card (Contraband, a search; rules-qa 36.5, 41.13).
pub static ANNE_MARIE_BOURGEOIS: VampireDef = VampireDef {
    name: "Anne-Marie Bourgeois, Inconnu Recruiter",
    printed: &[own(
        Stat::PoolCostOff,
        1,
        &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
    )],
    ..VAMP
};

/// "Apolonia can steal 1 blood from a younger vampire as a Ⓓ action." Any
/// younger vampire, one in torpor or with no blood included (rulebook
/// "Target"); undirected on her own Methuselah's.
pub static APOLONIA_CZARNECKI: VampireDef = VampireDef {
    name: "Apolonia Czarnecki",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealBloodFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "If Ayse is ready, you can use a discard phase action to add 1 blood to
/// her": each use spends one, not once per phase; not offered at capacity
/// (rules-qa 15.2).
pub static AYSE_DHANIAL: VampireDef = VampireDef {
    name: "Ayse Dhanial",
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Host,
        &[
            R::HostReady,
            R::DiscardPhaseActionLeft,
            R::HostBelowCapacity,
        ],
        &[Effect::SpendDiscardPhaseAction, Effect::AddHostBlood(1)],
    )],
    ..VAMP
};

pub static AZUCENA: VampireDef = VampireDef {
    name: "Azucena",
    printed: &[
        own(
            Stat::Intercept,
            1,
            &[R::OpponentClan("Lasombra"), R::OpponentYounger],
        ),
        own(
            Stat::Intercept,
            -1,
            &[R::OpponentClan("Lasombra"), R::OpponentOlder],
        ),
    ],
    ..VAMP
};

/// "Barachiel can enter combat with a minion as a Ⓓ action."
pub static BARACHIEL: VampireDef = VampireDef {
    name: "Barachiel",
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

pub static BRANIMIRA: VampireDef = VampireDef {
    name: "Branimira",
    printed: &[own(Stat::Intercept, 1, &[R::PoolAtMost(9)])],
    ..VAMP
};

pub static BRET_STRYKER: VampireDef = VampireDef {
    name: "Bret Stryker",
    printed: &[own(Stat::Intercept, -1, &[R::OpponentTitled])],
    ..VAMP
};

pub static CARMELITA_NEILLSON: VampireDef = VampireDef {
    name: "Carmelita Neillson",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    ..VAMP
};

pub static CASTELLAN: VampireDef = VampireDef {
    name: "Castellan",
    printed: &[
        own(Stat::Intercept, 1, &[R::ActionDirected]),
        own(Stat::Intercept, -1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

pub static CATALINA_VEGA: VampireDef = VampireDef {
    name: "Catalina Vega",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "If the referendum of a political action called by Cedrick is canceled
/// or fails, he goes to torpor after resolution."
pub static CEDRICK_CALHOUN: VampireDef = VampireDef {
    name: "Cedrick Calhoun",
    riders: &[Rider {
        hook: Hook::OwnReferendumFailed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::GoToTorpor],
    }],
    ..VAMP
};

/// "Once each combat, Chun Hei can burn 1 blood to get 1 additional strike
/// that does not count against the limit. +1 strength."
pub static CHUN_HEI: VampireDef = VampireDef {
    name: "Chun Hei",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ability(
        &[Window::CombatAdditionalStrike],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[
            Effect::HostBurnBlood(1),
            Effect::AdditionalStrikes {
                n: 1,
                limited: false,
            },
        ],
    )],
    ..VAMP
};

/// "Sabbat cardinal: Aaradhya can unlock after performing a successful
/// political action (even if the referendum failed). +1 bleed." (LSJ
/// 20011022: usable in torpor, though she acts ready.)
pub static AARADHYA: VampireDef = VampireDef {
    name: "Aaradhya, The Callous Tyrant",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ActionSuccessful,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat cardinal: If Aelswith is blocked, the blocking minion's
/// controller burns 1 pool before block resolution." Applied first of the
/// "if blocked" effects (ANK 20220116); in torpor too (LSJ 20011022).
pub static AELSWITH: VampireDef = VampireDef {
    name: "Aelswith, The Irresistible",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Gdansk: Agnieszka can burn 1 blood to strike:
/// combat ends. +1 bleed."
pub static AGNIESZKA: VampireDef = VampireDef {
    name: "Agnieszka, Tempter of Legions",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
        ],
    )],
    ..VAMP
};

/// "Sabbat bishop: Strike cards cost opposing younger vampires +1 blood." A
/// strike granted later is paid too (LSJ 20090529); paid as declared (LSJ
/// 20090703).
pub static ALGIRDAS: VampireDef = VampireDef {
    name: "Algirdas, The Solar Prophet",
    printed: &[Printed {
        stat: Stat::StrikeCardToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorVampire, R::OpponentOlder],
    }],
    ..VAMP
};

/// "Sabbat bishop: +1 strength."
pub static ANOUSHA: VampireDef = VampireDef {
    name: "Anousha, The Maniac",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat bishop: Once each round of combat, Crossbreaker can burn 1 blood
/// to make the damage from his hand strikes aggravated that round."
pub static CROSSBREAKER: VampireDef = VampireDef {
    name: "Crossbreaker",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat: During an action, Abderrahim can burn 1 blood to give an ally or
/// younger vampire you control +1 stealth. +1 strength." In torpor too (LSJ
/// 20011022); when stealth is needed.
pub static ABDERRAHIM: VampireDef = VampireDef {
    name: "Abderrahim, Death's Hand",
    // "During an action": once in it (6.6).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::OwnActingAllyOrYounger,
                R::StealthNeeded,
            ],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        )
    }],
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat: While you have the Edge, Anxo gets +1 strength."
pub static ANXO_VILELA: VampireDef = VampireDef {
    name: "Anxo Vilela",
    printed: &[own(Stat::Strength, 1, &[R::HasEdge])],
    ..VAMP
};

/// "Sabbat cardinal: While Ashur-uballit is ready, zombies (allies and
/// retainers) you recruit or employ get +1 starting life. +1 bleed." Read
/// as the zombie enters play.
pub static ASHUR_UBALLIT: VampireDef = VampireDef {
    name: "Ashur-uballit, Son of the Abyss",
    printed: &[
        own(Stat::ZombieStartingLife, 1, &[R::ThisVampireReady]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Anarch: As the convert enters play, you can remove him from the game to
/// make a non-titled vampire you control Anarch and either gain 1 pool or
/// draw 1 card from your crypt." Engine-side, as he is moved out of the
/// uncontrolled region (`Interrupt::AnarchConvert`): before any contest,
/// beside a copy in play too (LSJ 20080526, RTR 20180303); an Anarch
/// already may be made so (PIB 20121031).
pub static ANARCH_CONVERT: VampireDef = VampireDef {
    name: "Anarch Convert",
    ..VAMP
};

/// "Camarilla Nosferatu Justicar: Alonso inflicts 1 unpreventable damage on
/// each anarch controlled by the target of the bleed after bleeding
/// successfully. +1 bleed." Each Anarch vampire of the bled Methuselah, in
/// torpor too.
pub static ALONSO_PETRODON: VampireDef = VampireDef {
    name: "Alonso Petrodon",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DamageBledAnarchs(1)],
    }],
    ..VAMP
};

/// "Anarch Baron of Stockholm: The action to become Anarch costs vampires
/// you control 0 blood. [MERGED] Brunhilde can enter combat with a
/// non-Anarch vampire as a Ⓓ action." Merged: `BRUNHILDE_MERGED`.
pub static BRUNHILDE: VampireDef = VampireDef {
    name: "Brunhilde",
    adv: true,
    printed: &[
        own(Stat::BecomeAnarchFree, 1, &[]),
        Printed {
            stat: Stat::BecomeAnarchFree,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[],
        },
    ],
    ..VAMP
};

/// "Independent. 1 vote (titled): During the polling step of any
/// referendum, Arishat can burn 1 blood to force a vampire to abstain.
/// Infernal." Once a referendum, while locked or in torpor too (ANK
/// 20220705, LSJ 20011022); her own, prisci's and cast votes and ballots
/// included — those already cast are canceled (LSJ 19971001, LSJ
/// 20100311). Her title survives a sect change (LSJ 20010714); infernal is
/// the crypt card's trait.
pub static ARISHAT: VampireDef = VampireDef {
    name: "Arishat",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::NotAbstaining]),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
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

static BENJAMIN_ROSE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::CallerHandSizeForGame(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla Prince of Washington, D.C.: Benjamin can call a referendum to
/// give you +1 hand size until the end of the game as a +1 stealth
/// political action." A granted political action (no card vote, rules-qa
/// 6.2); "you" his controller as it passes; each pass adds 1, kept after he
/// leaves play.
pub static BENJAMIN_ROSE: VampireDef = VampireDef {
    name: "Benjamin Rose",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BENJAMIN_ROSE_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Once each turn during a bleed against you, if Aksinya is ready
/// and unlocked, you may discard a master card from your hand to redirect
/// the bleed to any other Methuselah." After blocks are declined, a failed
/// attempt against stealth included (LSJ 20000507, ANK 20211003), before
/// the "would be successful" plays (LSJ 19980105); a legal bleed target
/// only (PIB 20130711); once in each Methuselah's turn (ANK 20180719-4).
/// The master is discarded as the cost, replaced as Modius' is.
pub static AKSINYA_DACLAU: VampireDef = VampireDef {
    name: "Aksinya Daclau",
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotActingController, R::NotSelf],
        }),
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionBlocksDeclined],
            Actor::Host,
            &[
                R::DirectedAtYou,
                R::IsBleed,
                R::BlocksDeclined,
                R::HostReady,
                R::HostUnlocked,
            ],
            &[Effect::RedirectBleed],
        )
    }],
    ..VAMP
};

/// "Sabbat: Beast cannot play action cards. He cannot have or use equipment
/// or retainers. Beast may enter combat with any ready minion controlled by
/// another Methuselah as a Ⓓ action. +1 strength." No equip or employ
/// action, no strike stealing equipment or retainers (LSJ 20050315, LSJ
/// 20010210).
pub static BEAST: VampireDef = VampireDef {
    name: "Beast, The Leatherface of Detroit",
    printed: &[
        own(Stat::NoActionCards, 1, &[]),
        own(Stat::NoEquipmentOrRetainers, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Independent: If The Capuchin is burned, move him to his owner's
/// uncontrolled region and you get +3 transfers at the start of your next
/// influence phase. +1 bleed. +2 hand size. +1 intercept." A new vampire,
/// nothing kept, his owner's even if another controlled him, the transfers
/// that controller's (ANK 20200417).
pub static THE_CAPUCHIN: VampireDef = VampireDef {
    name: "Capuchin, The",
    printed: &[
        own(Stat::ToUncontrolledWhenBurned, 3, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::HandSize, 2, &[]),
        own(Stat::Intercept, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Brujah Inner Circle: Combat cards cost Adana 1 fewer blood.
/// +2 bleed." A card played as a combat card, of several types or not
/// (PIB 20150924-2); blood only — never a "burn blood" effect in a card's
/// text (ANK 20210226).
pub static ADANA_DE_SFORZA: VampireDef = VampireDef {
    name: "Adana de Sforza",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedAsCombat]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla Toreador Inner Circle: Once during your turn, you may lock or
/// unlock another ready Toreador. +2 bleed." At any point of the turn — a
/// political action included (TOM 19960214) —, in torpor too (LSJ
/// 20011022), any Methuselah's Toreador (rules-qa 49.5): the lock or the
/// unlock, whichever its state allows (as Lord Tremere, rules-qa 60.6). A
/// minion attempting to block, locked so, fails its attempt (LSJ
/// 20010702).
pub static ALEXANDRA: VampireDef = VampireDef {
    name: "Alexandra",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::ActorReady, R::NotHost, R::TargetClan("Toreador")],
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

/// "Camarilla Toreador Prince of Seattle: If Anson is ready during your
/// master phase, you get two master phase actions (instead of one)." Ready
/// as the phase begins; a trifle or an extra action adds to the two, an
/// out-of-turn master spends one of them (rules-qa 3.3).
pub static ANSON: VampireDef = VampireDef {
    name: "Anson",
    printed: &[own(Stat::TwoMasterPhaseActions, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla Toreador Justicar: Anneke may attempt to block a vampire
/// controlled by another Methuselah, ignoring the normal prey, predator or
/// target restrictions for blocking actions. +1 bleed." Only who may block:
/// every other restriction stands — Blood Bond, Seduction, her Methuselah's
/// decision not to block (RTR 20020501, LSJ 20041203).
pub static ANNEKE: VampireDef = VampireDef {
    name: "Anneke",
    printed: &[
        own(Stat::BlocksAnyVampire, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Once each turn, when you draw a card from your
/// library, you may place that card on the bottom of your library and draw
/// a new card." Any library draw of his controller's — a replacement, a
/// draw-up, a card's draw —, once in each Methuselah's turn (ANK
/// 20180719-4), in torpor too; the new card is drawn, the use spent. Black
/// Hand is a trait (LSJ 20070322), generated.
pub static BLACKHORSE_TANNER: VampireDef = VampireDef {
    name: "Blackhorse Tanner",
    printed: &[own(Stat::RedrawOncePerTurn, 1, &[])],
    ..VAMP
};

/// "Sabbat: While Antonio is ready, you can use 4 transfers to search your
/// library (shuffle afterward) and/or hand for a mage ally he could play.
/// Put that ally in play with life equal to its starting life and pay its
/// cost as normal." In the influence phase, while transfers last; the ally
/// picked at resolution, its cost reductions applying — not those of an
/// action (LSJ 20090920-2) —, put in play, not recruited.
pub static ANTONIO_D_ERLETTE: VampireDef = VampireDef {
    name: "Antonio d'Erlette",
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[R::HostReady],
        &[Effect::SpendTransfers(4), Effect::SearchMageAlly],
    )],
    ..VAMP
};

/// "Camarilla: Blood hunts cannot be called on Ariadne. +1 hunt." The hunt
/// bonus on her non-standard hunts too (RTR 20030519, RTR 20180511).
pub static ARIADNE: VampireDef = VampireDef {
    name: "Ariadne",
    printed: &[own(Stat::NoBloodHunt, 1, &[]), own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Sabbat: Adonai can enter combat with any ready Camarilla vampire
/// controlled by another Methuselah as a Ⓓ action. He gets +1 strength
/// when in combat with a Tremere. +1 bleed." A Tremere, not a Tremere
/// antitribu (Reginald Moore names both).
pub static ADONAI: VampireDef = VampireDef {
    name: "Adonai",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Tremere")]),
        own(Stat::Bleed, 1, &[]),
    ],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::ActorSectIn(&[Sect::Camarilla]),
    ])],
    ..VAMP
};

/// "Camarilla: +1 bleed. Cornelius gets an additional +1 bleed when
/// bleeding a Methuselah who controls a ready non-Camarilla vampire." Ozmo,
/// Quira and Sheila Mezarin print "+1 bleed." as Tatiana Romanov's.
pub static CORNELIUS_OTTAVIO: VampireDef = VampireDef {
    name: "Cornelius Ottavio",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadySect {
                sect: Sect::Camarilla,
                not: true,
            }],
        ),
    ],
    ..VAMP
};

/// "Laibon: During your unlock phase, if Alafin is ready, you may discard
/// two cards (draw afterward). If the two cards are the same, each other
/// Methuselah's hand size is one card smaller until his or her next unlock
/// phase." The same card: the same name.
pub static BABALAWO_ALAFIN: VampireDef = VampireDef {
    name: "Babalawo Alafin",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 2,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady],
            &[Effect::OthersHandSmallerIfSame(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Ventrue Inner Circle: If Arika is ready during your prey's
/// unlock phase, your prey chooses which locations he or she keeps in play.
/// For each location he or she controls, your prey burns 1 pool or burns
/// the location. +2 bleed." A mandatory effect the prey orders among their
/// unlock effects: their locations usable before it (ANK 20200629); once,
/// those put in play after it untouched (ANK 20250121).
pub static ARIKA: VampireDef = VampireDef {
    name: "Arika",
    printed: &[own(Stat::Bleed, 2, &[])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Prey,
        requires: &[R::HostReady],
        effects: &[Effect::PreyPaysOrBurnsLocations(1)],
    }],
    ..VAMP
};

/// "Independent: The Baron has 2 votes (titled). During your unlock phase,
/// if The Baron is ready, you may look at the hand of each Methuselah who
/// controls a ready Giovanni. +1 bleed." His title is no baron's (PIB
/// 20151116) and stays with him through a sect change (LSJ 20010714).
pub static THE_BARON: VampireDef = VampireDef {
    name: "Baron, The",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::PeekHandsOfReadyClan("Giovanni")],
    )],
    ..VAMP
};

/// "Sabbat: Céleste can strike: combat ends in combat with a werewolf. She
/// gets +1 intercept against Camarilla vampires whose controller controls
/// any Gehenna cards."
pub static CELESTE_LAMONTAGNE: VampireDef = VampireDef {
    name: "Céleste Lamontagne",
    printed: &[own(
        Stat::Intercept,
        1,
        &[
            R::OpponentSectIn(&[Sect::Camarilla]),
            R::OpponentControllerHasGehenna,
        ],
    )],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::OpponentSubtype(Label::Werewolf)],
        &[Effect::Strike(StrikeKind::CombatEnds { unlock: false })],
    )],
    ..VAMP
};

/// "Camarilla: If a vampire you control would successfully bleed, you can
/// reduce the bleed amount by 1 to give Andre +2 bleed this turn." In the
/// would-be-successful window (LSJ 20081123), once a bleed — several
/// bleeds a turn —, his own for a net +1 (LSJ 20081124-2); not after a
/// Spying Mission, nor one after his reduction to 0 (PIB 20150612).
pub static ANDRE_LEROUX: VampireDef = VampireDef {
    name: "Andre LeRoux",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionWouldBeSuccessful],
            Actor::Host,
            &[
                R::IsBleed,
                R::OwnActing,
                R::ActingVampire,
                R::ActionNotFailed,
                R::BleedAmountAtLeast(1),
            ],
            &[Effect::ReduceBleed(1), Effect::HostBleedThisTurn(2)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Black Annis can enter combat with any minion controlled by your
/// predator or prey as a Ⓓ action. Other non-hunt actions cost her an
/// additional blood. +1 strength. +1 stealth." The blood paid with the
/// action's cost (as Daria's, rules-qa 42.1); a card's hunt is a hunt
/// (rules-qa 72.5).
pub static BLACK_ANNIS: VampireDef = VampireDef {
    name: "Black Annis",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::Stealth, 1, &[]),
        own(Stat::ActionCost, 1, &[R::OtherNonHuntAction]),
    ],
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Laibon: Abiku gets +1 stealth when hunting."
pub static ABIKU: VampireDef = VampireDef {
    name: "Abiku",
    printed: &[own(Stat::Stealth, 1, &[R::IsHunt])],
    ..VAMP
};

/// "Laibon magaji: Once each action, Cesewayo may burn 1 blood to get +1
/// intercept." On his own block attempt, when intercept is needed.
pub static CESEWAYO: VampireDef = VampireDef {
    name: "Cesewayo",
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

/// "Sabbat. Chicago Circle: Barry gets +1 strength when in combat with an
/// ally or a younger vampire. Sterile."
pub static BARRY: VampireDef = VampireDef {
    name: "Barry",
    printed: &[own(Stat::Strength, 1, &[R::OpponentAllyOrYounger])],
    ..VAMP
};

/// "Sabbat: Cards requiring Sanguinus [san] cost Ági 1 fewer blood.
/// Budapest circle. Sterile."
pub static AGI: VampireDef = VampireDef {
    name: "Ági",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("san")],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Pittsburgh: After resolution of any political
/// action, if Alvaro abstained (even in torpor), he can gain 2 blood. +1
/// bleed." No vote or ballot standing, title or not (LSJ 20010526); read
/// after the referendum.
pub static ALVARO: VampireDef = VampireDef {
    name: "Alvaro, The Scion of Angelica",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::BloodIfAbstained, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Monçada cannot block. Actions directed at him cost 1
/// additional pool. If he is ready during your discard phase, you can
/// unlock another ready Lasombra." His own Methuselah's actions at him are
/// undirected, untaxed (LSJ 20030214-2); the pool paid as the action
/// resolves, with its cost.
pub static AMBROSIO: VampireDef = VampireDef {
    name: "Ambrosio Luis Monçada, Plenipotentiary",
    printed: &[
        own(Stat::CannotBlock, 1, &[]),
        own(Stat::DirectedAtCostsPool, 1, &[]),
    ],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::TargetVampire,
                R::ActorReady,
                R::TargetLocked,
                R::TargetClan("Lasombra"),
                R::OtherThanActor,
            ],
        }),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Atlanta: If Antonio performs a political action
/// whose referendum passes, he can unlock during the discard phase." That
/// turn's discard phase.
pub static ANTONIO_DELGADO: VampireDef = VampireDef {
    name: "Antonio Delgado",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorPassedReferendumThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat cardinal: During an action, Angelica can discard X master cards
/// to get +X intercept." Once each action, as she needs intercept — more
/// than she needs allowed (LSJ 20010111) —, the cards discarded at once
/// (LSJ 19981005).
pub static ANGELICA: VampireDef = VampireDef {
    name: "Angelica, The Canonicus",
    abilities: &[ModeDef {
        terms: Some(Terms::DiscardAny {
            of: CardFilter::Type(CardType::Master),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::HostAttempting, R::InterceptNeeded],
            &[Effect::AddInterceptX],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: Ayelea may give you control of a Tremere antitribu
/// until the end of your next turn as a Ⓓ action." Another Methuselah's,
/// as it is (rules-qa 69.3), back at the end of her controller's next turn.
pub static AYELEA: VampireDef = VampireDef {
    name: "Ayelea, The Manipulator",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[
                R::TargetVampire,
                R::NotControlled,
                R::TargetClan("Tremere antitribu"),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TakeControlOfTargetUntilNextTurn,
        ],
    )],
    ..VAMP
};

/// "Sabbat: Anka can enter combat with a Lasombra as a Ⓓ action."
pub static ANKA: VampireDef = VampireDef {
    name: "Anka, Priestess of Thorns",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Lasombra"),
    ])],
    ..VAMP
};

/// "Camarilla primogen: Appolonius gets one optional press each combat. +1
/// bleed."
pub static APPOLONIUS: VampireDef = VampireDef {
    name: "Appolonius",
    printed: &[own(Stat::CombatPress, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "+1 bleed for each titled vampire controlled by the target Methuselah":
/// in torpor too, read live.
const APPOLONIUS_TITLED_BLEED: Printed = Printed {
    stat: Stat::Bleed,
    n: 1,
    to: PrintedTo::Itself,
    per: Per::TitledOfTarget,
    requires: &[],
};

/// "Anarch: Appolonius gets +1 bleed for each titled vampire controlled by
/// the target Methuselah. [MERGED] Baron of London: Appolonius can enter
/// combat with a minion as a Ⓓ action." Unmerged, the [MERGED] text does
/// nothing (`APPOLONIUS_MERGED`).
pub static APPOLONIUS_ADV: VampireDef = VampireDef {
    name: "Appolonius",
    adv: true,
    printed: &[APPOLONIUS_TITLED_BLEED],
    ..VAMP
};

/// Merged Appolonius (rulebook "Advanced"): the base card's optional press
/// and +1 bleed, the advanced card's titled bleed, its [MERGED] rush and
/// title (Baron of London, `CryptCard::merged_title`); Anarch, the advanced
/// card's sect taking precedence.
pub static APPOLONIUS_MERGED: VampireDef = VampireDef {
    name: "Appolonius",
    adv: true,
    printed: &[
        own(Stat::CombatPress, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        APPOLONIUS_TITLED_BLEED,
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla primogen: While Annabelle is locked, other Toreador you
/// control get +1 stealth." In torpor too (LSJ 20011022): a locked
/// Annabelle in torpor still gives it.
pub static ANNABELLE_TRIABELL: VampireDef = VampireDef {
    name: "Annabelle Triabell",
    group: Some(6),
    printed: &[Printed {
        stat: Stat::Stealth,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[R::HostLocked, R::ActorClan("Toreador")],
    }],
    ..VAMP
};

/// "Sabbat: Alessandro gets +1 strength in combat with a Lasombra."
pub static ALESSANDRO_GARCIA: VampireDef = VampireDef {
    name: "Alessandro Garcia",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Lasombra")])],
    ..VAMP
};

/// "Independent: During a combat, Asguresh can cancel a combat card played
/// by the opposing minion as it is played, and its cost is not paid.
/// Scarce." Once each combat (rules-digest D7). A canceled strike is chosen
/// again; a canceled limited effect leaves the limit unspent (LSJ
/// 20100206, LSJ 20030224); its "do not replace until" lapses (LSJ
/// 20011023); a card played from the hand the normal way only (RTR
/// 20001020).
pub static ASGURESH: VampireDef = VampireDef {
    name: "Asguresh",
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[R::PlayedCombatByOpponent],
            &[Effect::CancelPlayed { refund: true }],
        )
    }],
    ..VAMP
};

/// "Laibon: Adhiambo gets +1 stealth during actions to equip with a weapon
/// card from your hand and actions to enter combat with a minion."
pub static ADHIAMBO: VampireDef = VampireDef {
    name: "Adhiambo",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsEquipWeaponFromHand]),
        own(Stat::Stealth, 1, &[R::ActionEntersCombat]),
    ],
    ..VAMP
};

/// "Camarilla: Aidan gets 1 optional press each combat."
pub static AIDAN_LYLE: VampireDef = VampireDef {
    name: "Aidan Lyle",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Charles gets 1 optional press each combat."
pub static CHARLES_DELMARE: VampireDef = VampireDef {
    name: "Charles Delmare",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Chicago: Antón gets 1 optional maneuver during the
/// first round of combat."
pub static ANTON_DE_CONCEPCION: VampireDef = VampireDef {
    name: "Antón de Concepción",
    abilities: &[MANEUVER_FIRST_ROUND],
    ..VAMP
};

/// "Independent: Bela cannot perform political actions. -1 stealth."
pub static BELA: VampireDef = VampireDef {
    name: "Bela",
    printed: &[
        own(Stat::NoPoliticalActions, 1, &[]),
        own(Stat::Stealth, -1, &[]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Montreal: Carolina is immune to damage from allies
/// and retainers." An ally's strikes and the retainers' damage in combat;
/// immune: none lands (LSJ 20010627), inflicted but never successfully
/// (rules-qa 116.138).
pub static CAROLINA_VALEZ: VampireDef = VampireDef {
    name: "Carolina Vález",
    printed: &[
        own(Stat::DamageImmuneFromOpponent, 1, &[R::OpponentAlly]),
        own(Stat::NoRetainerDamage, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of New York: If Calebros is the Prince of New York, any
/// older Camarilla vampire controlled by another Methuselah can steal the
/// title from him as a Ⓓ action that Calebros cannot block." The title he
/// holds, read live; an action requiring a Camarilla vampire (LSJ
/// 20080604), directed at his controller.
pub static CALEBROS: VampireDef = VampireDef {
    name: "Calebros, The Martyr",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::OtherMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Camarilla])],
        target: target(
            TargetKind::Minion,
            &[
                R::TargetIsHost,
                R::NotControlled,
                R::Younger,
                R::TargetTitle(Title::Prince("New York")),
            ],
        ),
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetCannotBlock,
            Effect::StealTargetTitle,
        ],
    }],
    ..VAMP
};

/// "Sabbat: Younger Camarilla vampires get -1 intercept against Aimery."
pub static AIMERY_METHUIN: VampireDef = VampireDef {
    name: "Aimery Methuin",
    printed: &[own(
        Stat::InterceptAgainst,
        -1,
        &[R::OpponentYounger, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Sabbat: During an action, Alex can burn 1 blood to get +1 intercept."
/// Persia's shape; once each action (rules-qa 6.6, D7).
pub static ALEX_CAMILLE: VampireDef = VampireDef {
    name: "Alex Camille",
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

/// "Independent: Cards requiring Obtenebration [obt] cost Badr 1 fewer
/// blood." The mode played (rules-qa 38.4).
pub static BADR: VampireDef = VampireDef {
    name: "Badr, Shadow of Granada",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("obt")],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your unlock phase, Carna can burn one of her
/// retainers to gain 2 blood. +1 intercept." Once each unlock phase
/// (rules-qa 6.6); from torpor too (D25).
pub static CARNA: VampireDef = VampireDef {
    name: "Carna, The Princess Witch",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Retainer)),
                R::TargetOnActor,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::BurnTargetCard, Effect::AddHostBlood(2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Claudio is ready, you can use a discard phase action to
/// discard a card requiring Blood Sorcery [tha] to gain 1 pool. [MERGED]
/// Claudio can burn 1 blood to get +1 stealth." (Advanced.) Ayse Dhanial's
/// shape. Unmerged, the [MERGED] text does nothing
/// (`CLAUDIO_SEVERINO_MERGED`).
pub static CLAUDIO_SEVERINO: VampireDef = VampireDef {
    name: "Claudio Severino",
    adv: true,
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::HostReady, R::DiscardPhaseActionLeft],
            &[Effect::SpendDiscardPhaseAction, Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: As Andrew plays a card requiring Blood Sorcery [tha] (before
/// replacing the card), reveal the top card of your library. If it also
/// requires Blood Sorcery, the card played is canceled and Andrew burns 1
/// blood." Before any other cancel (LSJ 20100728, LSJ 20090213); the card
/// still played (ANK 20190104), its cost paid (RBK cancel-a-card), replaced
/// normally (LSJ 20080630); the revealed card requires every Discipline it
/// prints (LSJ 20011204-3).
pub static ANDREW_STUART: VampireDef = VampireDef {
    name: "Andrew Stuart",
    riders: &[Rider {
        hook: Hook::HostPlaysCard,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::RevealTopCancels {
            disc: "tha",
            burn: 1,
        }],
    }],
    ..VAMP
};

/// "Camarilla: Bulscu gets +1 stealth during actions directed at a location
/// or an equipment. +1 strength. [MERGED] Prince of Budapest." (Advanced.)
/// Merged: `BULSCU_MERGED`.
pub static BULSCU: VampireDef = VampireDef {
    name: "Bulscu",
    adv: true,
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[R::DirectedAtCard(&[
                CardFilter::Location,
                CardFilter::Type(CardType::Equipment),
            ])],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Bruce may burn a blood when he announces a political
/// action to prevent Camarilla vampires from casting votes or ballots in
/// the resulting referendum. +1 bleed."
pub static BRUCE_DE_GUY: VampireDef = VampireDef {
    name: "Bruce de Guy",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[R::ActorActing, R::IsPolitical, R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::BarSectVotesInReferendum(Sect::Camarilla),
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Once each turn, Baba Yaga can unlock when she successfully
/// recruits an ally or employs a retainer. Once each round, she can burn 1
/// blood to make the damage from her hand strikes aggravated that round. +1
/// strength. +1 bleed." A recruit or employ by another card counts (PIB
/// 20150105-2: Pack Alpha); each player's turn (ANK 20180719-4); the
/// aggravation before strikes resolve (RTR 19960112), Crossbreaker's.
pub static BABA_YAGA: VampireDef = VampireDef {
    name: "Baba Yaga, the Iron Hag",
    printed: &[own(Stat::Strength, 1, &[]), own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerRound,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    riders: &[Rider {
        hook: Hook::HostRecruitsOrEmploys,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayUnlock {
            once_each_turn: true,
        }],
    }],
    ..VAMP
};

/// "Sabbat: Black Hand. Seraph. +1 stealth." Black Hand and Seraph are
/// generated traits (LSJ 20070322, ANK 20180807).
pub static APPIUS_CLAUDIUS_CORVUS: VampireDef = VampireDef {
    name: "Appius Claudius Corvus",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: Abdelsobek can unlock a vampire or mummy you control as a
/// +1 stealth action." Himself included (D28); a mummy is an ally
/// (Saatet-ta).
pub static ABDELSOBEK: VampireDef = VampireDef {
    name: "Abdelsobek",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::AnyOf(&[&[R::TargetVampire], &[R::TargetAllyOf(&[Label::Mummy])]]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::UnlockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: If Cybele is unlocked at the start of your master phase,
/// you get +1 master phase action. She can bleed with +2 bleed as a Ⓓ
/// action that costs 1 blood. Infernal." Read as the phase begins;
/// infernal generated.
pub static CYBELE: VampireDef = VampireDef {
    name: "Cybele",
    printed: &[own(Stat::MasterPhaseActionAtStart, 1, &[R::HostUnlocked])],
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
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
    ..VAMP
};

/// "Camarilla: At the end of your minion phase, if there are any Gehenna
/// events in play and César did not hunt, he burns 1 blood." Read then; any
/// Methuselah's Gehenna event; in torpor too (D25).
pub static CESAR_HOLFIELD: VampireDef = VampireDef {
    name: "César Holfield",
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[R::GehennaInPlay(1), R::HostDidNotHunt],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Anarch: During an action he performs, Bolesław can burn 1 blood to reveal
/// the top card of your crypt, then shuffle your crypt. If it is a copy of
/// Bolesław, he gets +1 stealth; otherwise, he gets +1 strength." Once each
/// action (D7), in torpor too (LSJ 20011022); usable before stealth is
/// needed, its stealth then lost (ANK 20231031); the strength for the
/// action; not with an empty crypt, nothing to reveal (advanced rules
/// §1.6.5).
pub static BOLESLAW_GUTOWSKI: VampireDef = VampireDef {
    name: "Bolesław Gutowski",
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::HostBloodAtLeast(1), R::CryptNotEmpty],
            &[
                Effect::HostBurnBlood(1),
                Effect::RevealCryptTopForCopy {
                    stealth: 1,
                    strength: 1,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Younger Tremere cannot block Aisling." Read on the minion
/// attempting, live.
pub static AISLING_STURBRIDGE: VampireDef = VampireDef {
    name: "Aisling Sturbridge",
    group: Some(2),
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentClan("Tremere"), R::OpponentYounger],
    )],
    ..VAMP
};

/// "Camarilla: Blythe gets -1 strength when in combat with a Malkavian."
pub static BLYTHE_CANDELERIA: VampireDef = VampireDef {
    name: "Blythe Candeleria",
    printed: &[own(Stat::Strength, -1, &[R::OpponentClan("Malkavian")])],
    ..VAMP
};

/// "Independent: During a bleed action, Anu can burn 1 blood to give the
/// acting minion +1 bleed. Scarce." Any Methuselah's bleeding minion, Anu
/// herself included (ANK 20220502), before resolution (ANK 20231124);
/// once each action (the "during" template, rules-qa 79.1); scarcity
/// generated.
pub static ANU_DIPTINATPA: VampireDef = VampireDef {
    name: "Anu Diptinatpa",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::IsBleed, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

const CLAUDIO_TOLL: Printed = Printed {
    stat: Stat::BloodCostMore,
    n: 1,
    to: PrintedTo::Opponent,
    per: Per::One,
    requires: &[R::ActorVampire, R::PlayedAsCombat],
};

const CLAUDIO_NO_GEHENNA: Rider = Rider {
    hook: Hook::UnlockPhase,
    scope: RiderScope::Controller,
    requires: &[R::NoGehennaInPlay],
    effects: &[Effect::BurnPool(1)],
};

/// "Camarilla: Combat cards cost an opposing vampire an additional blood.
/// During your unlock phase, burn 1 pool if there are no Gehenna cards in
/// play." (The base card.) Murat's toll, an ally paying none; the burn in
/// torpor too (D25), read as the phase's riders fire.
pub static CLAUDIO_SEVERINO_BASE: VampireDef = VampireDef {
    name: "Claudio Severino",
    printed: &[CLAUDIO_TOLL],
    riders: &[CLAUDIO_NO_GEHENNA],
    ..VAMP
};

/// Merged Claudio Severino (rulebook "Advanced"): the base card's toll and
/// unlock-phase burn, the advanced card's discard-phase action and its
/// [MERGED] stealth, as often as paid (no "during", rules-qa 79.3).
pub static CLAUDIO_SEVERINO_MERGED: VampireDef = VampireDef {
    name: "Claudio Severino",
    adv: true,
    printed: &[CLAUDIO_TOLL],
    riders: &[CLAUDIO_NO_GEHENNA],
    abilities: &[
        CLAUDIO_SEVERINO.abilities[0],
        mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        ),
    ],
    ..VAMP
};

/// "Independent: Once each turn, if Baldesar is ready, he can reduce the
/// cost of a location or of an equipment you play by 1 blood or pool. +1
/// strength." Announced with the card, spent as it is paid (rules-qa
/// 60.7), a card another card plays included (Contraband, a search:
/// rules-qa 41.13); once in each Methuselah's turn (ANK 20180719-4).
pub static BALDESAR_ROSSELLINI: VampireDef = VampireDef {
    name: "Baldesar Rossellini",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(
            Stat::SeatCostOffOncePerTurn,
            1,
            &[
                R::ThisVampireReady,
                R::AnyOf(&[
                    &[R::PlayedCard(CardFilter::Location)],
                    &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
                ]),
            ],
        ),
    ],
    ..VAMP
};

/// "Advanced, Camarilla: While Alan is ready, you may pay some or all of
/// the pool cost of equipping from any investment cards you control.
/// [MERGED] During your master phase, if Alan is ready, you may move a
/// counter from any investment card to your pool." The counters announced
/// with the equipment, as Ravnos Cache's (`CostSource::Investment`), not
/// lowering its cost as other cards read it (LSJ 20080125). Unmerged, the
/// [MERGED] text does nothing.
pub static ALAN_SOVEREIGN_ADV: VampireDef = VampireDef {
    name: "Alan Sovereign",
    adv: true,
    printed: &[ALAN_INVESTMENTS_PAY],
    ..VAMP
};

const ALAN_INVESTMENTS_PAY: Printed = own(Stat::InvestmentsPayEquip, 1, &[R::ThisVampireReady]);

/// "Independent: Barbaro can change his clan to Tremere antitribu as +1
/// stealth action. He can put 1 taint counter on a minion as a +1 stealth
/// Ⓓ action; if the minion has 2 taint counters, burn them and the minion
/// becomes infernal. Infernal." Two actions, each its own (LSJ 20100909);
/// the change for good, a legal no-op once Tremere antitribu; any minion,
/// his own (undirected, D12) and one in torpor included; infernal
/// generated.
pub static BARBARO_LUCCHESE: VampireDef = VampireDef {
    name: "Barbaro Lucchese",
    abilities: &[
        printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorBecomesClan("Tremere antitribu"),
            ],
        ),
        printed_action(
            Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::TaintTarget,
            ],
        ),
    ],
    ..VAMP
};

/// "Independent. Red List: All Blood Brothers may play cards that require
/// Sanguinus [san] as if Angelo were a member of any circle. Angelo can
/// burn a location as a Ⓓ action. He cannot have or use retainers.
/// Sterile." Of the circle of any other Blood Brother playing a card
/// requiring Sanguinus, for that card and its effects, never for a card in
/// play's nor a vampire's ability (LSJ 20101013, LSJ 20050119; the circle
/// requirements' `sanguinus`); his own circle of one otherwise
/// (LSJ 20020609); Diego Giovanni's burn without its cost; no employ (LSJ
/// 20050315); Red List and sterile generated.
pub static ANGELO: VampireDef = VampireDef {
    name: "Angelo",
    printed: &[
        own(Stat::AnyCircleForSanguinus, 1, &[]),
        own(Stat::NoRetainers, 1, &[]),
    ],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Location)],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Action cards and strike cards that require Celerity [cel]
/// cost Antoinette an additional blood." Action cards of every type
/// (rules-qa 60.4); a strike card is one played in a strike mode, a dodge
/// included (42.2), requiring [cel] in the mode played (38.4).
pub static ANTOINETTE_DUCHAMP: VampireDef = VampireDef {
    name: "Antoinette DuChamp",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[
            R::PlayedRequiresDiscipline("cel"),
            R::AnyOf(&[
                &[R::PlayedCard(CardFilter::ActionCard)],
                &[R::PlayedInStrikeMode],
            ]),
        ],
    )],
    ..VAMP
};

/// "Camarilla: Chandler gets +1 intercept when attempting to block other
/// Gangrel."
pub static CHANDLER_HUNGERFORD: VampireDef = VampireDef {
    name: "Chandler Hungerford",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Gangrel")])],
    ..VAMP
};

/// "Sabbat: Christine gets -1 intercept during bleed actions."
pub static CHRISTINE_BOSCACCI: VampireDef = VampireDef {
    name: "Christine Boscacci",
    printed: &[own(Stat::Intercept, -1, &[R::IsBleed])],
    ..VAMP
};

/// "Anna may move 2 blood from the blood bank to any vampire as a +1
/// stealth action. During your unlock phase, you may look at the top three
/// cards of your library."
pub static ANNA_DICTATRIX11_SULJIC: VampireDef = VampireDef {
    name: "Anna \"Dictatrix11\" Suljic",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[R::TargetVampire]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(2),
            ],
        ),
        mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::LibraryAtLeast(1)],
            &[Effect::LookAtLibraryTop {
                of: LibraryOf::Own,
                n: 3,
            }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "During your unlock phase, another ready imbued you control takes 1
/// unpreventable damage. +1 bleed."
pub static BEATRICE_ORACLE171_TREMBLAY: VampireDef = VampireDef {
    name: "Béatrice \"Oracle171\" Tremblay",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::OtherReadyImbuedDamaged(1)],
    }],
    ..VAMP
};

/// "Sabbat: The Arcadian can bleed with +1 bleed as a +1 stealth Ⓓ action
/// that costs 1 blood."
pub static THE_ARCADIAN: VampireDef = VampireDef {
    name: "Arcadian, The",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(1)],
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                Effect::AddStealth(1),
                bleed(1, false),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: If Bartholomew is unlocked at the beginning of your turn, you
/// gain 1 pool from the blood bank." Read as the turn begins, before the
/// unlock phase unlocks him; in torpor too.
pub static BARTHOLOMEW: VampireDef = VampireDef {
    name: "Bartholomew",
    printed: &[own(Stat::PoolAtTurnStart, 1, &[R::HostUnlocked])],
    ..VAMP
};

/// "Anarch: Callihan gets -1 intercept against Sabbat vampires. [MERGED]
/// Baron of New York." The acting minion's sect read live; an ally has none.
/// Merged: `BOSS_CALLIHAN_MERGED`.
pub static BOSS_CALLIHAN: VampireDef = VampireDef {
    name: "Boss Callihan",
    adv: true,
    printed: &[own(
        Stat::Intercept,
        -1,
        &[R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    ..VAMP
};

/// "Independent: Adri gets +1 intercept against Followers of Set." The
/// acting minion's clan (Ministry, the V5 name), read live.
pub static ADRI_THE_SEEKER: VampireDef = VampireDef {
    name: "Adri, The Seeker",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Ministry")])],
    ..VAMP
};

/// "Camarilla: During the first round of combat, Al-Ashrad can use strikes
/// requiring Blood Sorcery [tha] that are not usable during the first
/// round. Blood cursed. [MERGED] Banu Haqim Inner Circle: +1 bleed."
/// Played with Blood Sorcery (rules-qa 38.4). Merged: `AL_ASHRAD_MERGED`.
pub static AL_ASHRAD: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    adv: true,
    printed: &[own(Stat::FirstRoundSorceryStrikes, 1, &[])],
    ..VAMP
};

/// "Independent: If Jocalo is ready after your predator or prey uses a
/// discard phase action, you can look at that Methuselah's hand (after the
/// replacement card is drawn, if any). +1 bleed. +1 hand size." Each
/// discard phase action, its event's play included; +1 bleed and hand size
/// in torpor too (no "if ready").
pub static COUNT_JOCALO: VampireDef = VampireDef {
    name: "Count Jocalo",
    printed: &[
        own(Stat::LooksAfterDiscardAction, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::HandSize, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: After Bez leaves the ready region, discard 2 cards at
/// random." Burned or sent to torpor; his controller's hand, then replaced
/// (Ruxandra's discard at once, ANK 20230404).
pub static BEZ_DUNSIRN: VampireDef = VampireDef {
    name: "Bez Dunsirn",
    riders: &[Rider {
        hook: Hook::HostLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(2)],
    }],
    ..VAMP
};

/// "Camarilla primogen: If Art is ready during your minion phase, you can
/// unlock a werewolf you control." Once in the phase, locked too (Lord
/// Tremere's template); an unlocked one a legal no-op.
pub static ART_MORGAN: VampireDef = VampireDef {
    name: "Art Morgan",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::TargetAllyOf(&[Label::Werewolf])],
        ),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostReady],
            &[Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla: Calvin may add a blood to an anarch as a +1 stealth action.
/// Once each turn, an anarch may add a blood to Calvin as a +1 stealth
/// action." Any Methuselah's anarch, once in each player's turn (ANK
/// 20180719-4); directed when it is another Methuselah's Calvin.
pub static CALVIN_CLEAVER: VampireDef = VampireDef {
    name: "Calvin Cleaver",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, &[R::TargetVampire, R::TargetAnarch]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        ),
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Anarch])],
            target: target(TargetKind::Minion, &[R::TargetIsHost]),
            terms: None,
            waives_needed: false,
            limit: Some(Limit::PerTurn),
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BloodToTarget(1),
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: An older vampire opposing Andy gets one optional press each
/// combat." His opponent's press, read as the combat starts.
pub static ANDY: VampireDef = VampireDef {
    name: "Andy",
    printed: &[Printed {
        stat: Stat::CombatPress,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Once each round, if the range is long, Ash may
/// strike for 1R aggravated damage." Black Hand generated.
pub static ASH_HARRISON: VampireDef = VampireDef {
    name: "Ash Harrison",
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::RangeLong],
        Limit::PerRound,
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: true,
        })],
    )],
    ..VAMP
};

/// "Sabbat: If Castiel is in combat and does not have a melee weapon before
/// range is determined, he can equip with a melee weapon from your hand
/// (requirements and cost apply as normal)." `WEAPON_FROM_HAND`'s shape,
/// melee only, as often as he holds none.
pub static CASTIEL: VampireDef = VampireDef {
    name: "Castiel",
    abilities: &[ModeDef {
        terms: Some(Terms::EquipFromHand {
            filter: CardFilter::MeleeWeapon,
            blood_share: false,
        }),
        ..mode_of(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[R::ActorWithout(crate::cards::Holding::MeleeWeapon)],
            &[Effect::EquipNamed],
        )
    }],
    ..VAMP
};

/// "Sabbat: While Angelique is ready, cards requiring Necromancy [nec] cost
/// Harbingers of Skulls you control 1 fewer blood." Herself included;
/// requiring = played using it (rules-qa 38.4).
pub static ANGELIQUE: VampireDef = VampireDef {
    name: "Angelique",
    printed: &[
        own(
            Stat::BloodCostOff,
            1,
            &[
                R::ThisVampireReady,
                R::ActorClan("Harbinger of Skulls"),
                R::PlayedRequiresDiscipline("nec"),
            ],
        ),
        Printed {
            stat: Stat::BloodCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorClan("Harbinger of Skulls"),
                R::PlayedRequiresDiscipline("nec"),
            ],
        },
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Non-Camarilla vampires you control get +1 stealth
/// on equip actions." Herself included; Black Hand generated.
pub static CARMEN: VampireDef = VampireDef {
    name: "Carmen",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsEquipAction, NON_CAMARILLA]),
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::IsEquipAction, NON_CAMARILLA],
        },
    ],
    ..VAMP
};

/// "Camarilla: Cards requiring a Gargoyle cost Chalcedony 1 fewer blood or
/// pool. Flight. Tremere slave." Flight generated.
pub static CHALCEDONY: VampireDef = VampireDef {
    name: "Chalcedony",
    printed: &[own(
        Stat::CostOff,
        1,
        &[R::PlayedCard(CardFilter::Clan("Gargoyle"))],
    )],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Sabbat: On any round after the first, Arianne may strike to end combat
/// and inflict 1 damage on the opposing minion after combat ends."
pub static ARIANNE_THE_CONQUEROR: VampireDef = VampireDef {
    name: "Arianne, The Conqueror",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::NotFirstRound],
        &[
            Effect::Strike(StrikeKind::CombatEnds { unlock: false }),
            Effect::DamageAfterCombat(1),
        ],
    )],
    ..VAMP
};

/// "Laibon: During your master phase, you may draw a card and move a card
/// from your hand to either your ash heap or the top of your library."
/// Once in it (rules-qa 6.6); the move after the draw.
pub static AISATA_SWANOU: VampireDef = VampireDef {
    name: "Aisata Swanou",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[],
        &[Effect::DrawThenHandCardAway],
    )],
    ..VAMP
};

/// "Camarilla: When you play an investment card, add an additional counter
/// to it from the blood bank." In play, an investment card entering play
/// (Secret Horde, Swiss Cut; `Engine::investment_played`).
pub static ALAN_SOVEREIGN: VampireDef = VampireDef {
    name: "Alan Sovereign",
    riders: &[Rider {
        hook: Hook::InvestmentPlayed,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..VAMP
};

/// Merged Alan Sovereign (rulebook "Advanced"): the base card's extra
/// counter, the advanced card's payment, and "[MERGED] During your master
/// phase, if Alan is ready, you may move a counter from any investment card
/// to your pool": once in it (rules-qa 6.6); any Methuselah's, where his
/// payment says "you control".
pub static ALAN_SOVEREIGN_MERGED: VampireDef = VampireDef {
    name: "Alan Sovereign",
    adv: true,
    printed: &[ALAN_INVESTMENTS_PAY],
    riders: ALAN_SOVEREIGN.riders,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::TargetCard(CardFilter::HasLabel(Label::Investment))],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady],
            &[Effect::TargetCardCounterToPool],
        )
    }],
    ..VAMP
};

/// "Sabbat: If Alejandro is ready, he may lock before range is determined
/// in any combat that does not involve him to inflict 1 unpreventable
/// damage on each combatant." Any Methuselah's combat.
pub static ALEJANDRO_AGUIRRE: VampireDef = VampireDef {
    name: "Alejandro Aguirre",
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[R::HostReady, R::HostUnlocked],
        &[Effect::LockHost, Effect::DamageEachCombatantBeforeRange(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Alfred gets -1 strength in combat with an ally."
pub static ALFRED_BENEZRI: VampireDef = VampireDef {
    name: "Alfred Benezri",
    printed: &[own(Stat::Strength, -1, &[R::OpponentAlly])],
    ..VAMP
};

/// "Camarilla: During your unlock phase and your discard phase, if Alonzo
/// is ready, you may burn the Edge to look at another Methuselah's hand."
pub static ALONZO_GUILLEN: VampireDef = VampireDef {
    name: "Alonzo Guillen",
    abilities: &[
        alonzo_look(&[Window::UnlockPhaseOwn]),
        alonzo_look(&[Window::DiscardPhase]),
    ],
    ..VAMP
};

/// Alonzo Guillen: the Edge for another Methuselah's hand.
const fn alonzo_look(windows: &'static [Window]) -> ModeDef {
    ModeDef {
        target: target(TargetKind::Seat, &[R::NotSelf]),
        ..mode_of(
            windows,
            Actor::Host,
            &[R::HostReady, R::HasEdge],
            &[Effect::BurnEdge, Effect::PeekHand],
        )
    }
}

/// "Camarilla: After combat with Amelia, the opposing minion burns 1 blood
/// or life."
pub static AMELIA_THE_BLOOD_RED_TEARS: VampireDef = VampireDef {
    name: "Amelia, The Blood Red Tears",
    printed: &[own(Stat::AfterCombatOpponentBurns, 1, &[])],
    ..VAMP
};

/// "Camarilla Tremere Justicar: If there are any other justicars ready,
/// Anastasz gets 1 fewer vote from his justicar title. Anastasz may steal 1
/// blood as a ranged strike."
pub static ANASTASZ_DI_ZAGREB: VampireDef = VampireDef {
    name: "Anastasz di Zagreb",
    printed: &[own(
        Stat::Votes,
        -1,
        &[R::OtherReadyTitled(&[TitleClass::Justicar])],
    )],
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::StealBlood {
            n: 1,
            ranged: true,
        })],
    )],
    ..VAMP
};

/// "Camarilla primogen: Annabelle can give Toreador vampires +1 bleed for
/// the remainder of the turn as a +1 stealth action that costs 1 blood. If
/// that action is successful, Annabelle unlocks." Every Methuselah's
/// Toreador, one arriving later too (LSJ 20030811).
pub static ANNABELLE_TRIABELL_G3: VampireDef = VampireDef {
    name: "Annabelle Triabell",
    group: Some(3),
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::ClanBleedThisTurn("Toreador", 1),
            Effect::UnlockActor,
        ],
    )],
    ..VAMP
};

/// "Sabbat bishop: Antonio gets +1 stealth when equipping with a weapon.
/// During your discard phase, Antonio may burn 1 blood to unlock."
pub static ANTONIO_VERADAS: VampireDef = VampireDef {
    name: "Antonio Veradas",
    printed: &[own(Stat::Stealth, 1, &[R::IsEquipWeaponFromHand])],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Laibon: If Arriette has no Orun, she gets -1 bleed."
pub static ARRIETTE_SYLLA: VampireDef = VampireDef {
    name: "Arriette Sylla",
    printed: &[own(
        Stat::Bleed,
        -1,
        &[R::SourceHoldsNone(crate::cards::Holding::Named("Orun"))],
    )],
    ..VAMP
};

/// "Camarilla: Vampires of capacity 3 or less controlled by your prey or
/// predator get -1 stealth when Barth is ready and unlocked."
pub static BARTH: VampireDef = VampireDef {
    name: "Barth",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: -1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ThisVampireReady,
            R::HostUnlocked,
            R::ActorOfSourcesPreyOrPredator,
            R::ActorCapacityAtMost(3),
        ],
    }],
    ..VAMP
};

/// "Advanced, Laibon: Batsheva gets +1 strength in combat with a
/// Malkavian. [MERGED] +1 strength (in addition to her bonus against
/// Malkavian and Tzimisce)." Merged: `BATSHEVA_MERGED`.
pub static BATSHEVA_ADV: VampireDef = VampireDef {
    name: "Batsheva",
    adv: true,
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Malkavian")])],
    ..VAMP
};

const CASINO_FILTER: &[R] = &[R::Younger, R::TargetClan("Nosferatu")];

/// "Camarilla Prince of Seattle: Casino may move up to 3 blood from himself
/// to a younger Nosferatu in your uncontrolled region as an action. Casino
/// inflicts +1 damage with ranged strikes (even at close range)." The
/// amount named as the action is declared, what he has of it moved as it
/// resolves (D1, rules-qa 111.51): one action a count, 1 to 3, as Zayyat's,
/// and 0, a legal no-op (D14, rules-qa 68.5, 73.3).
pub static CASINO_REEDS: VampireDef = VampireDef {
    name: "Casino Reeds",
    printed: &[own(Stat::RangedStrikeDamage, 1, &[])],
    abilities: &[
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[R::HostBloodAtLeast(3)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(3),
            ],
        ),
        uncontrolled_move(
            CASINO_FILTER,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// Cesewayo (advanced): "During an action directed at you, Cesewayo may
/// lock an Aye on him to unlock." Once each such action (rules-digest D7).
const CESEWAYO_AYE: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ReactionDuringAction, Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::DirectedAtYou,
            R::HostLocked,
            R::ActorHoldsUnlocked(crate::cards::Holding::Named("Aye"), 1),
        ],
        &[
            Effect::LockActorHeld(crate::cards::Holding::Named("Aye"), 1),
            Effect::UnlockActor,
        ],
    )
};

/// "Advanced, Laibon magaji: During an action directed at you, Cesewayo may
/// lock an Aye on him to unlock. [MERGED] Cesewayo gets two additional
/// votes." Merged: `CESEWAYO_MERGED`.
pub static CESEWAYO_ADV: VampireDef = VampireDef {
    name: "Cesewayo",
    adv: true,
    abilities: &[CESEWAYO_AYE],
    ..VAMP
};

/// Cesewayo merged: his base card's intercept, the Aye, two more votes.
pub static CESEWAYO_MERGED: VampireDef = VampireDef {
    name: "Cesewayo",
    adv: true,
    printed: &[own(Stat::Votes, 2, &[])],
    abilities: &[CESEWAYO.abilities[0], CESEWAYO_AYE],
    ..VAMP
};

/// "Camarilla Nosferatu Justicar: Once per turn, when Cock Robin
/// successfully performs an action that requires Animalism [ani], he
/// unlocks at the end of the action. +1 strength."
pub static COCK_ROBIN: VampireDef = VampireDef {
    name: "Cock Robin",
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::UnlockAfterAniAction, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Antonino gets +1 stealth on undirected actions."
pub static ANTONINO: VampireDef = VampireDef {
    name: "Antonino",
    printed: &[own(Stat::Stealth, 1, &[R::ActionUndirected])],
    ..VAMP
};

/// "Independent: Brunhilde gets +1 bleed when bleeding a Methuselah who
/// controls a ready Ventrue. +1 strength." The base card.
pub static BRUNHILDE_BASE: VampireDef = VampireDef {
    name: "Brunhilde",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Ventrue"],
                not: false,
            }],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Beckett can allow you to draw 3 cards from your library as
/// a +1 stealth action. Discard down to your hand size afterward."
pub static BECKETT: VampireDef = VampireDef {
    name: "Beckett",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::DrawThenDiscardDown(3),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Cristos can search your library for an equipment card and move
/// it to your hand as a +1 stealth action. Discard down to your hand size
/// and shuffle afterward." Not revealed (his text says none); the search
/// may find nothing (rules-qa 111.44).
pub static CRISTOS_MANTIGO: VampireDef = VampireDef {
    name: "Cristos Mantigo",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Type(CardType::Equipment),
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla: When Assad successfully blocks, he gains 1 blood from the
/// blood bank (before combat begins, if any)."
pub static ASSAD_SALHOUM: VampireDef = VampireDef {
    name: "Assad Salhoum",
    riders: &[Rider {
        hook: Hook::HostBlocks,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Independent: Antara gets +1 intercept against Sabbat vampires. He burns
/// 1 blood after any Methuselah plays a Gehenna event. Blood cursed."
/// Blood cursed generated.
pub static ANTARA: VampireDef = VampireDef {
    name: "Antara",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentSectIn(&[Sect::Sabbat])],
    )],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Sabbat: If Cyscek is ready after any Methuselah plays a Gehenna event,
/// you gain the Edge and that Methuselah burns 1 pool. +1 stealth."
pub static CYSCEK: VampireDef = VampireDef {
    name: "Cyscek",
    printed: &[own(Stat::Stealth, 1, &[])],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[R::HostReady],
        effects: &[Effect::GainEdge, Effect::GehennaPlayerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Advanced, Independent: While Beckett is ready, you have +X hand size,
/// where X is the number of Gehenna cards in play. If Beckett leaves the
/// ready region, discard your hand." Read live; the hand discarded is
/// replaced (rulebook "Drawing Cards").
pub static BECKETT_ADV: VampireDef = VampireDef {
    name: "Beckett",
    adv: true,
    printed: &[Printed {
        stat: Stat::HandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::GehennaInPlay,
        requires: &[R::ThisVampireReady],
    }],
    riders: &[Rider {
        hook: Hook::HostLeftReady,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DiscardHand],
    }],
    ..VAMP
};

/// "Sabbat Archbishop of London: Minions opposing Aeron in combat take an
/// additional point of damage during strike resolution if the range is
/// close. Once each combat, Aeron may burn a blood for a press."
/// Environmental (RTR 19970630, LSJ 20070328), against a dodge too, not
/// once combat ends first (RTR 19941109, TOM 19951216, PIB 20140324, ANK
/// 20200422); the press in the press step (PIB 20150121).
pub static AERON: VampireDef = VampireDef {
    name: "Aeron",
    printed: &[own(Stat::EnvironmentalClose, 1, &[])],
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// Beckett merged: his base card's action, his advanced card's hand size
/// and discard.
pub static BECKETT_MERGED: VampireDef = VampireDef {
    name: "Beckett",
    adv: true,
    printed: BECKETT_ADV.printed,
    abilities: BECKETT.abilities,
    riders: BECKETT_ADV.riders,
    ..VAMP
};

/// Brunhilde merged: her base card's bleed and strength, her advanced
/// card's free Anarch action, and "[MERGED] Brunhilde can enter combat with
/// a non-Anarch vampire as a Ⓓ action."
pub static BRUNHILDE_MERGED: VampireDef = VampireDef {
    name: "Brunhilde",
    adv: true,
    printed: &[
        BRUNHILDE_BASE.printed[0],
        BRUNHILDE_BASE.printed[1],
        BRUNHILDE.printed[0],
        BRUNHILDE.printed[1],
    ],
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::ActorReady,
        R::NotControlled,
        R::TargetSectNot(Sect::Anarch),
    ])],
    ..VAMP
};

/// "Sabbat bishop: If Alfred is ready, he can lock before range is
/// determined to end combat involving two other Sabbat vampires. [MERGED]
/// Archbishop of Montreal: During the polling step of any referendum, he
/// can burn 1 blood to get +1 vote." Any Methuselah's combat, as Alejandro
/// Aguirre's; merged: `ALFRED_BENEZRI_MERGED`.
pub static ALFRED_BENEZRI_ADV: VampireDef = VampireDef {
    name: "Alfred Benezri",
    adv: true,
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::BothCombatantsSect(Sect::Sabbat),
        ],
        &[Effect::LockHost, Effect::EndCombat],
    )],
    ..VAMP
};

/// Alfred Benezri merged: his base card's strength against allies, the
/// combat's end, and the [MERGED] vote for blood, once a referendum
/// (Danielle Diron's; ANK 20220705); Archbishop of Montreal generated.
pub static ALFRED_BENEZRI_MERGED: VampireDef = VampireDef {
    name: "Alfred Benezri",
    adv: true,
    printed: ALFRED_BENEZRI.printed,
    abilities: &[ALFRED_BENEZRI_ADV.abilities[0], DANIELLE_DIRON.abilities[0]],
    ..VAMP
};

/// "Camarilla: Minions opposing Germaine in combat cannot use weapons.
/// Germaine can enter combat with any Toreador controlled by another
/// Methuselah as a Ⓓ action." The weapons' strikes and maneuvers, a strike
/// card using one too, and their passive effects; their riders not
/// (rules-qa 127.17).
pub static COUNT_GERMAINE: VampireDef = VampireDef {
    name: "Count Germaine",
    printed: &[own(Stat::OpponentsNoWeapons, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Toreador"),
    ])],
    ..VAMP
};

/// "Camarilla primogen: You can draw 1 card (discard down afterward) after
/// resolution of any successful action requiring Serpentis [ser].
/// Amenophobis gets +1 bleed against the Methuselah who has the Edge." Any
/// Methuselah's action; a fizzle too (ANK 20220218); once each action.
pub static AMENOPHOBIS: VampireDef = VampireDef {
    name: "Amenophobis",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatHasEdge])],
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActionSuccessful, R::ActionRequiresDiscipline("ser")],
        Limit::PerAction,
        &[Effect::DrawThenDiscardDown(1)],
    )],
    ..VAMP
};

/// "Camarilla: Callihan cannot rescue other vampires from torpor." The base
/// card: the rulebook rescue action barred.
pub static BOSS_CALLIHAN_BASE: VampireDef = VampireDef {
    name: "Boss Callihan",
    printed: &[own(Stat::CannotRescue, 1, &[])],
    ..VAMP
};

/// Boss Callihan merged: his base card's bar, his advanced card's
/// intercept penalty; Baron of New York generated.
pub static BOSS_CALLIHAN_MERGED: VampireDef = VampireDef {
    name: "Boss Callihan",
    adv: true,
    printed: &[BOSS_CALLIHAN_BASE.printed[0], BOSS_CALLIHAN.printed[0]],
    ..VAMP
};

/// "Camarilla: Once each combat, Christopher may burn 1 blood before range
/// is determined to strike with first strike that round. During your
/// unlock, choose a ready minion. Until your next unlock, he gets +2
/// intercept when attempting to block that minion." His first strike any
/// round, each strike of it; the minion any Methuselah's, his own
/// included, chosen as the mandatory unlock effect resolves, in torpor too
/// (no "if ready").
pub static CHRISTOPHER_HOUGHTON: VampireDef = VampireDef {
    name: "Christopher Houghton",
    printed: &[own(Stat::Intercept, 2, &[R::OpponentMarkedForBlocks])],
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::FirstStrikeThisRound],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ChooseBlockMark],
    }],
    ..VAMP
};

/// "Camarilla: When you put a Gehenna card in play, your prey burns 1
/// pool. If you do not put a Gehenna card in play during your discard
/// phase, a ready vampire you control other than Afifa burns 1 blood, or
/// you burn 1 pool." Read as the discard phase's impulse leaves her
/// controller, in torpor too; their choice, a vampire with no blood none
/// (LSJ 19971212).
pub static AFIFA_THE_HERALD: VampireDef = VampireDef {
    name: "Afifa, The Herald",
    riders: &[
        Rider {
            hook: Hook::GehennaPlayed,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::PreyBurnsPool(1)],
        },
        Rider {
            hook: Hook::DiscardPhase,
            scope: RiderScope::Controller,
            requires: &[R::HostControllerPutNoGehenna],
            effects: &[Effect::OtherVampireBloodOrPool { blood: 1, pool: 1 }],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Mexico City: During your unlock phase, if you have
/// the Edge, you can look at another Methuselah's hand and discard up to 2
/// Gehenna event cards from it." Once each unlock phase, in torpor too;
/// the cards replaced once both are chosen. Title generated.
pub static ALICIA_BARROWS: VampireDef = VampireDef {
    name: "Alicia Barrows",
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[R::NotSelf]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HasEdge],
            &[Effect::DiscardUpToFromTargetHand(
                2,
                CardFilter::Labeled(CardType::Event, Label::Gehenna),
            )],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: When stealing blood with a strike that requires
/// Blood Sorcery [tha], Ardan steals an additional blood." A strike card
/// requiring it (a weapon's strike requires none), at any range.
pub static ARDAN_LANE: VampireDef = VampireDef {
    name: "Ardan Lane",
    printed: &[own(
        Stat::StrikeSteal,
        1,
        &[R::PlayedRequiresDiscipline("tha")],
    )],
    ..VAMP
};

/// "Camarilla primogen: Addison can play cards requiring a prince as if he
/// were a prince." Victor Gerard's reading: the cards he plays only.
pub static ADDISON_PAYNE: VampireDef = VampireDef {
    name: "Addison Payne",
    printed: &[own(Stat::PlaysAsPrince, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: Once each turn, after Aisling performs a successful
/// action, she can discard a card requiring Blood Sorcery [tha] to unlock."
pub static AISLING_STURBRIDGE_G6: VampireDef = VampireDef {
    name: "Aisling Sturbridge",
    group: Some(6),
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::ActionSuccessful],
            &[Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: Aríete can enter combat with a non-Sabbat vampire as a Ⓓ
/// action."
pub static ARIETE: VampireDef = VampireDef {
    name: "Aríete",
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::ActorReady,
        R::TargetSectNot(Sect::Sabbat),
    ])],
    ..VAMP
};

/// "Independent: Once each turn, Bruxa Branca can get +1 intercept for the
/// current action." As she attempts to block, while intercept is needed.
pub static BRUXA_BRANCA: VampireDef = VampireDef {
    name: "Bruxa Branca",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[R::HostAttempting, R::YourAttemptNeedsIntercept],
        Limit::PerTurn,
        &[Effect::AttemptingIntercept(1)],
    )],
    ..VAMP
};

/// "Anarch: After Caique enters combat, discard 1 card at random." Every
/// combat, as it begins (Michael Luther's hook).
pub static CAIQUE: VampireDef = VampireDef {
    name: "Caique",
    riders: &[Rider {
        hook: Hook::HostEntersCombat,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::DiscardAtRandom(1)],
    }],
    ..VAMP
};

/// "Camarilla primogen: During referendums he calls, Carter gets +1 vote
/// for each other primogen you control." In torpor too (rules-digest D28).
pub static CARTER_VANDERWEYDEN: VampireDef = VampireDef {
    name: "Carter Vanderweyden",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OtherOwnTitled(TitleClass::Primogen),
        requires: &[R::SourceCalledReferendum],
    }],
    ..VAMP
};

/// "Sabbat: If you control 4 or more True Brujah, burn Al-Muntathir. He
/// cannot use cards requiring Celerity [cel]. Black Hand. Scarce." The
/// count reads every True Brujah its controller controls, in torpor and
/// himself included (D28); the mode played (LSJ 20050322-2, Nehemiah).
pub static AL_MUNTATHIR: VampireDef = VampireDef {
    name: "Al-Muntathir, God's Witness",
    printed: &[
        own(Stat::BurnsWhile, 1, &[R::ControlsOfClan("True Brujah", 4)]),
        own(Stat::CannotPlay, 1, &[R::PlayedRequiresDiscipline("cel")]),
    ],
    ..VAMP
};

/// "Sabbat: If Alcoan is in combat with an ally or younger vampire, you can
/// look at the opposing minion's controller's hand before range is
/// determined during the first round." Ryder's look, once (D7).
pub static ALCOAN: VampireDef = VampireDef {
    name: "Alcoan",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[
            R::FirstRound,
            R::AnyOf(&[&[R::OpponentAlly], &[R::CombatOpponentYounger]]),
        ],
        Limit::PerCombat,
        &[Effect::PeekOpponentControllersHand],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): Annazir can burn a location or steal an
/// equipment as a Ⓓ action. Infernal. +1 bleed." One action of the two
/// kinds, once a turn (ANK 20220615); directed at the card's controller
/// (LSJ 20090324).
pub static ANNAZIR: VampireDef = VampireDef {
    name: "Annazir",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        printed_action(
            target(TargetKind::Card, &[R::TargetCard(CardFilter::Location)]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetCard,
            ],
        ),
        steal_equipment(
            &[
                R::TargetCard(CardFilter::EquipmentWithout(&[])),
                R::NotHost,
                R::NotControlled,
                R::ActorMayHoldTarget,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
                Effect::SameActionAs(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Azrael can move 1 of the blood he would gain from a hunt to
/// another vampire you control instead. He cannot press to end combat."
/// Any hunt, a card's too (D17); to a vampire of his controller's, in
/// torpor too (D28).
pub static AZRAEL: VampireDef = VampireDef {
    name: "Azrael",
    printed: &[
        own(Stat::HuntBloodElsewhere, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Baroque can enter combat with a younger vampire who is not
/// Giovanni or Nosferatu as a Ⓓ action." The clans named so, exactly.
pub static BAROQUE: VampireDef = VampireDef {
    name: "Baroque",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::Younger,
        R::TargetClanNotIn(&["Giovanni", "Nosferatu"]),
    ])],
    ..VAMP
};

/// "Sabbat: If Byzar would be burned, instead put 1 burn counter on him and
/// move him to torpor. If he has 3 burn counters, remove him from the game.
/// +1 stealth." A replacement while controlled (LSJ 20091217, 20100423);
/// a diablerie of him unsuccessful (LSJ 20100228).
pub static BYZAR: VampireDef = VampireDef {
    name: "Byzar",
    printed: &[
        own(Stat::TorporInsteadOfBurn, 3, &[]),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla. Tremere slave: If Cedric successfully blocks a directed
/// action, he may burn 1 blood when the action ends (after combat, if any)
/// to unlock. Flight [FLIGHT]." The blocked action's after-resolution window
/// (Gold Pan Dan's); Flight generated.
pub static CEDRIC: VampireDef = VampireDef {
    name: "Cedric",
    abilities: &[
        ability(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorHasBlocked,
                R::ActionDirected,
                R::HostLocked,
                R::HostBloodAtLeast(1),
            ],
            Limit::PerAction,
            &[Effect::HostBurnBloodToUnlock],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Sabbat: Twice each combat, Chaundice can prevent 2 non-aggravated
/// damage from the opposing minion's strikes that round. Flight [FLIGHT].
/// Tremere antitribu slave." Both uses on one strike (LSJ 20100708);
/// Flight generated.
pub static CHAUNDICE: VampireDef = VampireDef {
    name: "Chaundice",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::StrikeNormalDamagePending],
            Limit::TwicePerCombat,
            &[Effect::PreventStrike {
                n: 2,
                aggravated: false,
            }],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Camarilla: Frenzy cards cannot be played on Aleister." A frenzy card
/// played on him: one targeting or affecting him (rules-digest §3.19).
pub static ALEISTER_CROWLEY: VampireDef = VampireDef {
    name: "Aleister Crowley",
    printed: &[own(Stat::FrenzyImmune, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Alex successfully bleeds, the target Methuselah can burn 1
/// additional pool to steal him after resolution." The bleed's target as it
/// resolved, after redirects (rules-qa 50.3); once after the bleed (D8);
/// theirs for good.
pub static ALEX_WILKINS: VampireDef = VampireDef {
    name: "Alex Wilkins",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::BledMethuselah,
        &[
            R::ActorActing,
            R::IsBleed,
            R::BleedSuccessful,
            R::PoolAtLeast(1),
        ],
        Limit::PerAction,
        &[Effect::PayPool(1), Effect::StealHost],
    )],
    ..VAMP
};

/// "Camarilla primogen: +1 strength."
pub static ALLANYAN_SERATA: VampireDef = VampireDef {
    name: "Allanyan Serata",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla: If any vampire successfully hunts while the Ankou is ready
/// and unlocked, the Ankou can burn that vampire as a Ⓓ action that turn
/// (even on another Methuselah's turn)." A hunt getting its blood (rules-qa
/// 89.1), any Methuselah's vampire, the Ankou ready and unlocked then; on
/// another Methuselah's turn, offered as they end their minion phase (Enkil
/// Cog's moment, rules-qa 49.6).
pub static ANKOU_THE: VampireDef = VampireDef {
    name: "Ankou, The",
    riders: &[Rider {
        hook: Hook::VampireHuntsSuccessfully,
        scope: RiderScope::Every,
        requires: &[R::HostReady, R::HostUnlocked],
        effects: &[Effect::MarkHunterForHost],
    }],
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare, Window::OthersMinionPhaseEnd],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::TargetMarkedByHost],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnTargetMinion,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Brussels: During your minion phase, Dieudonne can
/// burn 1 blood to unlock after performing a successful action." Once in
/// the phase (D7); a fizzled action counts (ANK 20220218); his name is no
/// baron's title (PIB 20151116).
pub static BARON_DIEUDONNE: VampireDef = VampireDef {
    name: "Baron Dieudonne",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OwnMinionPhase,
                R::ActorActing,
                R::ActionSuccessful,
                R::HostBloodAtLeast(1),
                R::HostLocked,
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

static BERNARD_HUNT: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            R::TargetVampire,
            R::TargetCapacityAtMost(4),
            R::TargetBloodHuntable,
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BloodHuntChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla: Bernard can call a blood hunt on a vampire with capacity 4
/// or less as a +1 stealth political action." Modifiers and reactions
/// during and after it (LSJ 20081202-2); not usable with no such vampire to
/// choose (LSJ 20100129, ANK 20191228); a blood hunt for the blood-hunt
/// readers, as Veles' Hunt's.
pub static BERNARD_THE_SCOURGE: VampireDef = VampireDef {
    name: "Bernard, the Scourge",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BERNARD_HUNT),
        ],
    )],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static BETH_MALCOLM: VampireDef = VampireDef {
    name: "Beth Malcolm",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Toreador and Toreador antitribu get +1 bleed against you."
/// Any Methuselah's, bleeding her controller as the bleed resolves (Sir
/// Ralph Hamilton's shape); from torpor too (D25).
pub static BETHANY_RAY: VampireDef = VampireDef {
    name: "Bethany Ray",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::AnyOf(&[
                &[R::ActorClan("Toreador")],
                &[R::ActorClan("Toreador antitribu")],
            ]),
            R::TargetIsSourceController,
        ],
    }],
    ..VAMP
};

/// "Camarilla primogen: +1 bleed."
pub static BLOODY_MARY: VampireDef = VampireDef {
    name: "Bloody Mary",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: If you control the Edge, Bulscu can steal a location or an
/// equipment costing 3 or fewer blood or pool as a Ⓓ action." One action of
/// the two kinds (Annazir's); the cost cap on both; another Methuselah's
/// card only (D12, rules-qa 90.4). Merged: `BULSCU_MERGED`.
pub static BULSCU_BASE: VampireDef = VampireDef {
    name: "Bulscu",
    abilities: &[
        ModeDef {
            requires: &[R::HasEdge],
            ..steal_equipment(
                &[
                    R::TargetCard(CardFilter::Location),
                    R::TargetCard(CardFilter::CostAtMost(3)),
                    R::NotControlled,
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::StealLocation,
                ],
            )
        },
        ModeDef {
            requires: &[R::HasEdge],
            ..steal_equipment(
                &[
                    R::TargetCard(CardFilter::EquipmentWithout(&[])),
                    R::TargetCard(CardFilter::CostAtMost(3)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::StealTargetCard,
                    Effect::SameActionAs(0),
                ],
            )
        },
    ],
    ..VAMP
};

/// Bulscu merged: his base card's steal, his advanced card's stealth and
/// strength; "[MERGED] Prince of Budapest" generated
/// (`CryptCard::merged_title`).
pub static BULSCU_MERGED: VampireDef = VampireDef {
    name: "Bulscu",
    adv: true,
    printed: BULSCU.printed,
    abilities: BULSCU_BASE.abilities,
    ..VAMP
};

/// "Camarilla Prince of Prague: Once results of a referendum are tallied,
/// Carlak gains 1 blood for each Methuselah casting no votes in favor and 1
/// or more votes against the referendum. He gets 1 optional press each
/// combat." Any referendum, a blood hunt's too; every source of a
/// Methuselah's counted (Marcos Belegrad's, rules-qa 51.1); from torpor too
/// (D25).
pub static CARLAK: VampireDef = VampireDef {
    name: "Carlak",
    printed: &[
        own(Stat::BloodPerOnlyAgainstMethuselah, 1, &[]),
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: You can burn 1 pool to cancel a blood hunt called on Zaroff
/// and move him to the uncontrolled region." Once the blood hunt passed,
/// before the burn, as Dogs of War's and Gangrel Conspiracy's cancel (LSJ
/// 20081203-2; owner, rules-qa 122.38), as often as one is called on him
/// (RTR 20180511), a political one too; banished (advanced rules §6.4.1).
pub static COUNT_ZAROFF: VampireDef = VampireDef {
    name: "Count Zaroff",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::TargetHuntedToBurn],
        ),
        ..mode_of(
            &[Window::BloodHuntWouldBurn],
            Actor::Host,
            &[R::PoolAtLeast(1)],
            &[
                Effect::PayPool(1),
                Effect::SaveFromHuntBurn { cancels: true },
                Effect::HostToUncontrolled,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Arnulf attempts to block, the acting minion cannot play
/// action modifier cards requiring Dementation [dem], Dominate [dom],
/// Necromancy [nec] or Presence [pre] until the end of the action." From the
/// attempt, failed or not, to the action's end, Arnulf gone or not (D33).
pub static ARNULF_JORMUNGANDRSSON: VampireDef = VampireDef {
    name: "Arnulf Jormungandrsson",
    riders: &[Rider {
        hook: Hook::HostAttemptsBlock,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ActingNoModifiersRequiring(&[
            "dem", "dom", "nec", "pre",
        ])],
    }],
    ..VAMP
};

/// "Independent: Bakr can enter combat with a minion as a +1 stealth action
/// that costs 1 blood. Blood cursed." Another Methuselah's minion (rules-qa
/// 17.3); the blood the action's cost (D20).
pub static BAKR: VampireDef = VampireDef {
    name: "Bakr",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::NotControlled, R::ActorReady]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: During an action, Chavi can burn 1 blood to get +1
/// stealth. While she is ready, you get +1 hand size. Red List." Once each
/// action, when needed (rules-qa 6.6, 3.2).
pub static CHAVI_ORACZKO: VampireDef = VampireDef {
    name: "Chavi Oraczko",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    abilities: &[STEALTH_FOR_BLOOD],
    ..VAMP
};

/// "Sabbat Archbishop of Washington, D.C.: After a referendum called by
/// Armin passes, you can gain 1 pool." After all its effects, an oust and
/// its pool included (LSJ 20090115-2).
pub static ARMIN_BRENNER: VampireDef = VampireDef {
    name: "Armin Brenner",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActorActing, R::IsPolitical, R::ReferendumPassed],
        Limit::PerAction,
        &[Effect::GainPool(1)],
    )],
    ..VAMP
};

/// "Sabbat: During the polling step of any referendum, Bela can burn X
/// blood to get +X votes." X chosen with the use, 0 up to his blood (Awe's
/// X, LSJ 20030502); once each referendum, while locked too (ANK 20220705);
/// none on a referendum passing automatically (PIB 20150105, LSJ 19980107).
pub static BELA_KARDOZA: VampireDef = VampireDef {
    name: "Bela Kardoza",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::ActorBurnsBloodX, Effect::AddVotesX],
        )
    }],
    ..VAMP
};

/// "Sabbat: Caroline cannot block non-Camarilla vampires." Any vampire of
/// another sect, read live; an ally she may block (every sectless crypt
/// card is an imbued).
pub static CAROLINE_BISHOPS: VampireDef = VampireDef {
    name: "Caroline Bishops",
    printed: &[own(
        Stat::CannotBlock,
        1,
        &[
            R::OpponentVampire,
            R::OpponentSectIn(&[Sect::Anarch, Sect::Independent, Sect::Sabbat, Sect::Laibon]),
        ],
    )],
    ..VAMP
};

/// "Sabbat: While Conrad is acting, reaction cards cost younger vampires 1
/// additional blood." Nergal's surcharge on any Methuselah's younger
/// vampires, never an ally; a card of two types costs more only played as
/// a reaction (PIB 20150924-2).
pub static CONRAD_ADOULA: VampireDef = VampireDef {
    name: "Conrad Adoula",
    printed: &[Printed {
        stat: Stat::BloodCostMore,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::PlayedAsReaction,
            R::SourceActing,
            R::ActorYoungerThanSource,
        ],
    }],
    ..VAMP
};

/// "Sabbat: After you replace a combat card Vladimir played, you can draw 1
/// additional card (discard down afterward). He gets +1 strength in combat
/// with a werewolf. Flight [FLIGHT]." A card of two types by the mode
/// played (PIB 20150924-2); a werewolf: an ally of the subtype; Flight
/// generated (rules-qa 84.37).
pub static COUNT_VLADIMIR_RUSTOVITCH: VampireDef = VampireDef {
    name: "Count Vladimir Rustovitch",
    printed: &[
        own(Stat::ExtraDrawOnReplace, 1, &[R::PlayedAsCombat]),
        own(Stat::Strength, 1, &[R::OpponentSubtype(Label::Werewolf)]),
    ],
    ..VAMP
};

/// "Laibon: +1 bleed."
pub static AGRU_KABERA: VampireDef = VampireDef {
    name: "Agru Kabera",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: You can burn 1 pool and use 4 transfers to give Aimee +1
/// level of Melpominee [mel]. She cannot play reaction cards." In the
/// influence phase, as often as paid (rules-digest D7), from torpor too
/// (D25); a use at superior a legal no-op (D14); the level hers while she
/// is in play (Nickolai's `GainNamedDiscipline`). A card with two types is
/// barred only played as a reaction (D18).
pub static AIMEE_LAROUX: VampireDef = VampireDef {
    name: "Aimee Laroux",
    printed: &[own(Stat::CannotPlay, 1, &[R::PlayedAsReaction])],
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[R::PoolAtLeast(1)],
        &[
            Effect::SpendTransfers(4),
            Effect::PayPool(1),
            Effect::HostGainsLevel("mel"),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Aiyana gets an optional press each combat when opposing a
/// werewolf, and she can burn a blood each round to prevent all damage a
/// werewolf inflicts on her that round. Sterile." A werewolf an ally of
/// the subtype, any Methuselah's; its strikes this round, the only damage a
/// werewolf of the pool deals (rules-qa 77.23), offered with strike damage
/// pending (Rolling with the Punches, LSJ 20001114). Sterile generated.
pub static AIYANA_THE_WOLFCATCHER: VampireDef = VampireDef {
    name: "Aiyana, The Wolfcatcher",
    printed: &[own(
        Stat::CombatPress,
        1,
        &[R::OpponentSubtype(Label::Werewolf)],
    )],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[
            R::HostBloodAtLeast(1),
            R::OpponentSubtype(Label::Werewolf),
            R::StrikeDamagePending,
        ],
        Limit::PerRound,
        &[
            Effect::HostBurnBlood(1),
            Effect::PreventOpposingStrikesThisRound,
        ],
    )],
    ..VAMP
};

/// "Independent: During your unlock phase, you can burn a Caitiff you
/// control to give Al-Muntaquim +1 bleed until the end of the game. After a
/// Gehenna event is played, he can unlock. He cannot use cards requiring
/// Celerity [cel]. Scarce." Once in the phase, any Caitiff of his
/// controller's, torpid too (D28), the bleed for good and stacking; after
/// any Methuselah's Gehenna event, a canceled one too (rules-qa 111.2), not
/// offered while unlocked (48.7); a card's [cel] mode only barred (LSJ
/// 20050322-2). Scarce generated (LSJ 20011015).
pub static AL_MUNTAQUIM: VampireDef = VampireDef {
    name: "Al-Muntaquim, The Avenger",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::Controlled, R::TargetClan("Caitiff")],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[
                Effect::BurnTargetMinion,
                Effect::ActorLasting(Lasting::Bleed(1), crate::state::Expiry::Never),
            ],
        )
    }],
    riders: &[Rider {
        hook: Hook::GehennaPlayed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayUnlock {
            once_each_turn: false,
        }],
    }],
    ..VAMP
};

/// "Laibon: +1 bleed."
pub static AMAVI: VampireDef = VampireDef {
    name: "Amavi",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Toreador and Toreador antitribu cannot block Antoinette.
/// -1 intercept." Any Methuselah's, read on the minion attempting, live.
pub static ANTOINETTE_DUBOIS: VampireDef = VampireDef {
    name: "Antoinette Dubois",
    printed: &[
        own(Stat::CannotBeBlockedBy, 1, &[R::OpponentClan("Toreador")]),
        own(
            Stat::CannotBeBlockedBy,
            1,
            &[R::OpponentClan("Toreador antitribu")],
        ),
        own(Stat::Intercept, -1, &[]),
    ],
    ..VAMP
};

/// "Laibon: Aren gets +1 stealth on political actions. Any vampire casting
/// votes or ballots against a referendum called by Aren burns 1 blood when
/// the results are tallied." Hartmut Stover's burn, no cost (rules-qa
/// 49.2).
pub static AREN_PRIEST_OF_ESHU: VampireDef = VampireDef {
    name: "Aren, Priest of Eshu",
    printed: &[
        own(Stat::Stealth, 1, &[R::IsPolitical]),
        own(Stat::AgainstCastersBurnBlood, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon: Ayo gets an additional vote for each ready titled vampire you
/// control. You may use a discard phase action to move 2 blood from Ayo to
/// a Laibon in your uncontrolled region." Himself counted if titled, read
/// live; each use spends one (Ayse Dhanial's, ANK 20190725), from torpor
/// too (D25), not offered without the 2 blood (Menele's).
pub static AYO_IGOLI: VampireDef = VampireDef {
    name: "Ayo Igoli",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OwnReadyTitled,
        requires: &[],
    }],
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[R::TargetSect(Sect::Laibon)]),
        ..mode_of(
            &[Window::DiscardPhaseAction],
            Actor::Host,
            &[R::DiscardPhaseActionLeft, R::HostBloodAtLeast(2)],
            &[
                Effect::SpendDiscardPhaseAction,
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        )
    }],
    ..VAMP
};

/// "Laibon: Batsheva gets +1 strength in combat with a Tzimisce." Merged:
/// `BATSHEVA_MERGED`.
pub static BATSHEVA: VampireDef = VampireDef {
    name: "Batsheva",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Tzimisce")])],
    ..VAMP
};

/// Merged Batsheva (rulebook "Advanced"): the base card's bonus against a
/// Tzimisce, the advanced card's against a Malkavian, and the [MERGED] +1
/// strength.
pub static BATSHEVA_MERGED: VampireDef = VampireDef {
    name: "Batsheva",
    adv: true,
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Tzimisce")]),
        own(Stat::Strength, 1, &[R::OpponentClan("Malkavian")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon: +1 intercept."
pub static BUPE_KUILA: VampireDef = VampireDef {
    name: "Bupe Kuila",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static ADRIANNE: VampireDef = VampireDef {
    name: "Adrianne",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Once each combat, Alexis can strike: dodge. She can steal
/// an equipment as a Ⓓ action. She gets +1 bleed against a Methuselah who
/// controls a ready Toreador. Red List." Another Methuselah's equipment she
/// may hold (D12); the bleed's target as it resolves, read live; Red List
/// generated.
pub static ALEXIS_SOROKIN: VampireDef = VampireDef {
    name: "Alexis Sorokin",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Toreador"],
            not: false,
        }],
    )],
    abilities: &[
        DODGE_EACH_COMBAT,
        steal_equipment(
            &[
                R::TargetCard(CardFilter::EquipmentWithout(&[])),
                R::NotHost,
                R::NotControlled,
                R::ActorMayHoldTarget,
            ],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
            ],
        ),
    ],
    ..VAMP
};

/// "Independent: Allonzo gets +1 stealth on actions that require Serpentis
/// [ser]. Allonzo cannot block undirected actions. Scarce. Sterile." An
/// action card's mode or a granted action requiring it (rules-digest
/// §3.12); undirected as the action is, for every Methuselah (LSJ
/// 20080809). Scarce and Sterile generated.
pub static ALLONZO_MONTOYA: VampireDef = VampireDef {
    name: "Allonzo Montoya",
    printed: &[
        own(Stat::Stealth, 1, &[R::ActionRequiresDiscipline("ser")]),
        own(Stat::CannotBlock, 1, &[R::ActionUndirected]),
    ],
    ..VAMP
};

/// "Independent: During the polling step of a political action, Amaravati
/// can burn 2 blood to give each ready Banu Haqim you control +1 vote.
/// Blood cursed." Never in a blood hunt, nor an automatic pass (PIB
/// 20150105); locked or in torpor, once a referendum (ANK 20220705); a
/// Banu Haqim that has cast adds it to its cast. Blood cursed generated.
pub static AMARAVATI: VampireDef = VampireDef {
    name: "Amaravati",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostBloodAtLeast(2)],
        Limit::PerReferendum,
        &[
            Effect::HostBurnBlood(2),
            Effect::GrantVotes(VoteGrant {
                voters: Voters::Clan("Banu Haqim"),
                n: 1,
            }),
        ],
    )],
    ..VAMP
};

/// "Independent: During your unlock phase, Ambrogino can remove seven cards
/// in your ash heap from the game to gain 2 blood. Red List. +1 bleed.
/// [MERGED] +1 stealth." His Methuselah's picks, burned vampires too (LSJ
/// 20090710); in torpor too (D25). Red List generated. Merged:
/// `AMBROGINO_GIOVANNI_MERGED`.
pub static AMBROGINO_GIOVANNI_ADV: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    adv: true,
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::AshAtLeast(7)],
        &[Effect::RemoveOwnAshCards(7), Effect::AddHostBlood(2)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Once each turn, Andreas may burn 1 blood to get +1
/// intercept for the current action." Once in each Methuselah's turn (ANK
/// 20180719-4), on his own attempt while needed (D15), as Persia's.
pub static ANDREAS_THE_BARD_OF_CRETE: VampireDef = VampireDef {
    name: "Andreas, The Bard of Crete",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::HostAttempting,
            R::HostBloodAtLeast(1),
            R::InterceptNeeded,
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::AddIntercept(1)],
    )],
    ..VAMP
};

/// "Camarilla Gangrel Justicar: +1 strength."
pub static ANGUS_THE_UNRULED: VampireDef = VampireDef {
    name: "Angus the Unruled",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: +1 bleed."
pub static ANKH_SEN_SUTEKH: VampireDef = VampireDef {
    name: "Ankh-sen-Sutekh",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: When results are tallied during a referendum, any
/// Tremere who are not abstaining cast votes and ballots with Astrid
/// (unless Astrid abstains)." At the tally (RTR 20001020), any Methuselah's
/// Tremere that cast, in a blood hunt too; one that never cast abstains
/// (RTR 19941006); her votes canceled or never cast, nothing moves (RTR
/// 19960530).
pub static ASTRID_THOMAS: VampireDef = VampireDef {
    name: "Astrid Thomas",
    printed: &[own(Stat::VotesCastWithIt, 1, &[R::OpponentClan("Tremere")])],
    ..VAMP
};

/// "Independent: Actions to put vampires in play cost Azaneal -1 blood or
/// pool. Infernal." The action cards the Sterile trait bars (rules-qa
/// 76.18), whichever the card costs (Kuyén's); no granted action putting a
/// vampire in play costs anything in the pool. Infernal generated.
pub static AZANEAL: VampireDef = VampireDef {
    name: "Azaneal",
    printed: &[own(Stat::CostOff, 1, &[R::PlayedPutsVampireInPlay])],
    ..VAMP
};

/// "Camarilla primogen: Damage from Basilia's hand strikes is aggravated."
pub static BASILIA: VampireDef = VampireDef {
    name: "Basilia",
    printed: &[own(Stat::AggravatedHandStrikes, 1, &[])],
    ..VAMP
};

/// "Independent: Basir gains 1 blood after you use a master phase action to
/// put a master Discipline card on him. He cannot block or play reaction
/// cards. Blood cursed." His controller's play only, after the capacity it
/// adds; in torpor too (D25); a dual card barred only as a reaction (D18).
/// Blood cursed generated.
pub static BASIR: VampireDef = VampireDef {
    name: "Basir",
    printed: &[
        own(Stat::CannotBlock, 1, &[]),
        own(Stat::CannotPlay, 1, &[R::PlayedAsReaction]),
    ],
    riders: &[Rider {
        hook: Hook::MasterDisciplineOnHostByMpa,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddHostBlood(1)],
    }],
    ..VAMP
};

/// "Independent: During your unlock phase, any Giovanni older than the
/// oldest ready Giovanni you control can burn 1 blood to steal Benedict.
/// He cannot block undirected actions." His controller's unlock phase,
/// another Methuselah's Giovanni, locked or in torpor too, once each
/// (Feo Ramos's, rules-qa 78.8); for good; undirected as Allonzo's.
pub static BENEDICT_GIOVANNI: VampireDef = VampireDef {
    name: "Benedict Giovanni, Agent",
    printed: &[own(Stat::CannotBlock, 1, &[R::ActionUndirected])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::OtherMethuselahsVampire,
        &[
            R::HostControllerActive,
            R::ActorClan("Giovanni"),
            R::ActorOlderThanHostControllersReadyClan("Giovanni"),
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::StealHost],
    )],
    ..VAMP
};

/// "Camarilla: +1 strength."
pub static BIANCA: VampireDef = VampireDef {
    name: "Bianca",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Camarilla: Equipment costs Black Cat 1 less pool (but never less than 0
/// pool)." Anne-Marie Bourgeois's: however it reaches her (rules-qa 36.5,
/// 41.13), read off the equipment on her by any cost reader, live on its
/// bearer (RTR 19941109).
pub static BLACK_CAT: VampireDef = VampireDef {
    name: "Black Cat",
    printed: &[own(
        Stat::PoolCostOff,
        1,
        &[R::PlayedCard(CardFilter::Type(CardType::Equipment))],
    )],
    ..VAMP
};

/// "Independent: If Cagliostro is ready at the start of your discard phase,
/// you get +1 discard phase action. If he is blocked and combat occurs, he
/// can put 1 corruption counter on the blocking minion after that combat
/// ends." The action if he is ready as the phase begins (Unmada's); the
/// counter his controller's, once after the block's combat, from torpor too
/// (D25).
pub static CAGLIOSTRO: VampireDef = VampireDef {
    name: "Cagliostro, The Grand Copht",
    printed: &[own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsBlocker]),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::CombatFromBlock],
            &[Effect::CorruptTargetMinion],
        )
    }],
    ..VAMP
};

/// "Independent: During your unlock phase, Callirus can burn 1 blood to
/// burn one card on him." Once each unlock phase (D7), from torpor too
/// (D25); any card on him, whoever's (D11), never an effect-only stand-in.
pub static CALLIRUS: VampireDef = VampireDef {
    name: "Callirus",
    abilities: &[ModeDef {
        target: target(TargetKind::Card, &[R::TargetOnActor]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::BurnTargetCard],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Wraiths come into play with 1 additional
/// life. Carmine can lock to give any ally +1 stealth." Any Methuselah's
/// wraiths, allies and retainers, however they enter play; the stealth the
/// acting ally's, when needed (Daria's); both in torpor too (LSJ 20011022).
/// The title kept through a sect change (LSJ 20010714) is generated.
pub static CARMINE_GIOVANNI: VampireDef = VampireDef {
    name: "Carmine Giovanni",
    printed: &[own(
        Stat::EntrantLife,
        1,
        &[R::EntrantLabeled(Label::Wraith)],
    )],
    abilities: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::Host,
        &[R::HostUnlocked, R::ActingIsAlly, R::StealthNeeded],
        &[Effect::LockActor, Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Camarilla primogen: If Cassandra is ready, your hand size is increased
/// by one. +1 strength." Read live.
pub static CASSANDRA_MAGUS_PRIME: VampireDef = VampireDef {
    name: "Cassandra, Magus Prime",
    printed: &[
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Once each combat, Crusher may dodge as a strike
/// that costs 1 blood. +1 strength." Marie Faucigny's dodge: the blood paid
/// as the strike is chosen.
pub static CRUSHER: VampireDef = VampireDef {
    name: "Crusher",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ability(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Strike(StrikeKind::Dodge)],
    )],
    ..VAMP
};

/// Count Germaine's bleed: a titled vampire neither Independent nor
/// Anarch, torpor included, read live on the bleed's target.
const GERMAINE_TITLED_BLEED: Printed = own(
    Stat::Bleed,
    2,
    &[R::TargetSeatControlsTitledOutside(&[
        Sect::Independent,
        Sect::Anarch,
    ])],
);

/// "Independent: Germaine gets +2 bleed against a Methuselah who controls
/// a titled non-Independent, non-Anarch vampire. Red List. [MERGED]
/// Anarch: Germaine gets 1 optional press each combat." (Advanced.) Red
/// List generated; unmerged, the [MERGED] text does nothing. Merged:
/// `COUNT_GERMAINE_MERGED`.
pub static COUNT_GERMAINE_ADV: VampireDef = VampireDef {
    name: "Count Germaine",
    adv: true,
    printed: &[GERMAINE_TITLED_BLEED],
    ..VAMP
};

/// Merged Count Germaine: the base card's weapons bar and Toreador rush,
/// the advanced card's titled bleed, the [MERGED] optional press; Anarch
/// (generated `merged_sect`).
pub static COUNT_GERMAINE_MERGED: VampireDef = VampireDef {
    name: "Count Germaine",
    adv: true,
    printed: &[
        COUNT_GERMAINE.printed[0],
        GERMAINE_TITLED_BLEED,
        own(Stat::CombatPress, 1, &[]),
    ],
    abilities: COUNT_GERMAINE.abilities,
    ..VAMP
};

/// "Camarilla primogen: Once each turn after completing combat, if Akram and
/// the opposing minion are still ready, Akram may burn 1 blood to begin
/// another combat with the opposing minion." Psyche!'s new combat (ANK
/// 20170905; rules-qa 126.21, 127.124): the first combat's "end and then"
/// effects lost, unlocks kept (LSJ 19980109, RTR 20020501); not with a
/// combat queued (RTR 20020501); each player's turn (ANK 20180719-4).
/// Primogen generated.
pub static AKRAM: VampireDef = VampireDef {
    name: "Akram",
    abilities: &[COMBAT_AGAIN_ONCE_EACH_TURN],
    ..VAMP
};

/// "Camarilla primogen: +1 hunt." Every hunt of his, the blood from its
/// target (RTR 20030519, RTR 20180511). Primogen generated.
pub static AMADEO: VampireDef = VampireDef {
    name: "Amadeo",
    printed: &[own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Anatole is ready during your master phase, you may look at
/// the top 5 cards of your library and then shuffle the top 5 cards of your
/// library. +1 intercept." Once each master phase (rules-qa 6.6); fewer than
/// 5, those there are.
pub static ANATOLE: VampireDef = VampireDef {
    name: "Anatole, Prophet of Gehenna",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::LibraryAtLeast(1)],
        &[
            Effect::LookAtLibraryTop {
                of: LibraryOf::Own,
                n: 5,
            },
            Effect::ShuffleLibraryTop(5),
        ],
    )],
    ..VAMP
};

/// "Sabbat: While Aristotle is ready, each Methuselah gets +1 hand size. +1
/// stealth." Every Methuselah, his own included, read live.
pub static ARISTOTLE_DE_LAURENT: VampireDef = VampireDef {
    name: "Aristotle de Laurent",
    printed: &[
        Printed {
            stat: Stat::EachMethuselahHandSize,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::One,
            requires: &[R::ThisVampireReady],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Bindusara can take an action to allow you to search your
/// library for an Arcane Library, Elder Library or Fragment of the Book of
/// Nod and put that card in play. (Pay cost as normal.) Shuffle your library
/// afterward. +1 bleed." Once each turn, whichever card, its requirements
/// ignored (ANK 20200810); a unique of his player's in play not offered
/// (rules-qa 7.1).
pub static BINDUSARA: VampireDef = VampireDef {
    name: "Bindusara, Historian of the Kindred",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::SearchPutInPlayPaid(&[
                    CardFilter::Named("Arcane Library"),
                    CardFilter::Named("Elder Library"),
                    CardFilter::Named("Fragment of the Book of Nod"),
                ]),
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static BRYAN_VAN_DUESEN: VampireDef = VampireDef {
    name: "Bryan Van Duesen",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Detroit: Each round of combat, before range is
/// determined, Cailean can set the range for that round. If he does so, skip
/// the Determine Range step for that round." No other setter that round,
/// other pre-range effects still played (RTR 19970630, ANK 20180720); a
/// range set first prevails. Archbishop generated.
pub static CAILEAN: VampireDef = VampireDef {
    name: "Cailean",
    abilities: &[
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            Limit::PerRound,
            &[Effect::SetRange(Range::Close)],
        ),
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[],
            Limit::PerRound,
            &[Effect::SetRange(Range::Long)],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: +1 strength." Bishop generated.
pub static CALEBOS: VampireDef = VampireDef {
    name: "Calebos",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat: While Christanius is ready, your hand size is increased by 1."
/// Not in torpor (D25).
pub static CHRISTANIUS_LIONEL: VampireDef = VampireDef {
    name: "Christanius Lionel, The Mad Chronicler",
    printed: &[own(Stat::HandSize, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla Prince of Rome: Constanza gets +2 bleed when bleeding a
/// Methuselah who controls a ready Ventrue." The bled Methuselah as the
/// bleed resolves (rules-qa 50.3), read live. Prince generated.
pub static CONSTANZA_VINTI: VampireDef = VampireDef {
    name: "Constanza Vinti",
    printed: &[own(
        Stat::Bleed,
        2,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ventrue"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Independent: Once each turn, Blanche can unlock after successfully
/// hunting. Scarce." Any hunt, a card's too, at capacity too (rules-qa
/// 89.26); offered as the action ends, after its combats (Luke Fellows',
/// Eze's moment), once in each Methuselah's turn (ANK 20180719-4); scarce
/// generated (LSJ 20011015).
pub static BLANCHE_HILL: VampireDef = VampireDef {
    name: "Blanche Hill",
    printed: &[own(Stat::MayUnlockAfterSuccessfulHunt, 1, &[])],
    ..VAMP
};

/// "Independent: Carlotta can exchange one card from your hand for one
/// library card in your ash heap as a +1 stealth action that costs 1
/// blood." Lenelle's: both cards named as announced (LSJ 20000222, LSJ
/// 20011023), exchanged at resolution if both are still there.
pub static CARLOTTA_GIOVANNI: VampireDef = VampireDef {
    name: "Carlotta Giovanni",
    abilities: LENELLE.abilities,
    ..VAMP
};

/// "Independent: As Chas announces an action, any other Methuselah can
/// discard one master card as an out-of-turn master to have the action
/// fail. He gets +1 strength in combat with a titled vampire." Any action
/// of his; it fails, not canceled: he stays locked (LSJ 20020111); the
/// master discarded, not played: no Sudden Reversal (LSJ 20010523),
/// replaced at once; it counts as that Methuselah's out-of-turn master
/// (rules-qa 3.3). The title read live.
pub static CHAS_GIOVANNI_TELLO: VampireDef = VampireDef {
    name: "Chas Giovanni Tello",
    printed: &[own(Stat::Strength, 1, &[R::OpponentTitled])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        ..mode_of(
            &[Window::ReactionAsAnnounced],
            Actor::OtherMethuselahOfHost,
            &[R::ActingIsHost, R::OutOfTurnMasterLeft],
            &[Effect::SpendOutOfTurnMaster, Effect::ActionFails],
        )
    }],
    ..VAMP
};

/// "Sabbat: Cynthia gets +1 strength in combat with a Camarilla vampire.
/// Sterile." The sect read live; sterile generated.
pub static CYNTHIA_INGOLD: VampireDef = VampireDef {
    name: "Cynthia Ingold",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Independent: Céleste gets +1 bleed against Methuselahs who control a
/// ready Toreador. She gets -1 intercept during bleed actions." The bleed's
/// target as it resolves; "during bleed actions": any Methuselah's bleed
/// she attempts to block (Christine Boscacci's).
pub static CELESTE_THE_VOICE_OF_A_SECRET: VampireDef = VampireDef {
    name: "Céleste, The Voice of a Secret",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Toreador"],
                not: false,
            }],
        ),
        own(Stat::Intercept, -1, &[R::IsBleed]),
    ],
    ..VAMP
};

/// "Independent: Aabbt Kindred cannot perform directed actions unless
/// Nefertiti is ready. Aabbt Kindred can prevent 1 damage each combat.
/// Non-unique." Any Methuselah's Nefertiti, a Spell of Life mummy named
/// Nefertiti too (LSJ 20070928-2); Lizette's prevention, once over the
/// combat (rules-qa 14.2). Non-unique generated.
pub static AABBT_KINDRED: VampireDef = VampireDef {
    name: "Aabbt Kindred",
    printed: &[own(
        Stat::NoDirectedActions,
        1,
        &[R::NoReadyNamed("Nefertiti")],
    )],
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::DamagePending],
        Limit::PerCombat,
        &[Effect::Prevent(1)],
    )],
    ..VAMP
};

/// "Sabbat: When you play a card, you may draw its replacement from your
/// prey's library instead of your own. Put the card drawn face-up in front
/// of you. It is still considered to be in your hand, to be played or
/// discarded as normal." The played card's own replacement only, drawn
/// as it is played (LSJ 20011202, LSJ 20020718), in torpor too; the card
/// its owner's wherever it goes (RTR 19970425, LSJ 20060921;
/// `GameState::foreign`), face up (`Seat::face_up`).
pub static AGAITAS: VampireDef = VampireDef {
    name: "Agaitas, The Scholar of Antiquities",
    printed: &[own(Stat::ReplacesFromPrey, 1, &[])],
    ..VAMP
};

/// "Independent: Once each turn, Aisha can burn 1 blood to get +1
/// intercept for the current action." Andreas's: once in each Methuselah's
/// turn (ANK 20180719-4), on her own attempt while needed (D15).
pub static AISHA: VampireDef = VampireDef {
    name: "Aisha",
    abilities: ANDREAS_THE_BARD_OF_CRETE.abilities,
    ..VAMP
};

/// "Independent: Al-Ashrad can burn a location requiring a clan as a Ⓓ
/// action that costs 2 blood. Blood cursed. +1 bleed." Diego Giovanni's
/// action, a location printing a clan requirement, any Methuselah's:
/// directed at its controller, undirected at his own (D12). Merged:
/// `AL_ASHRAD_MERGED`.
pub static AL_ASHRAD_BASE: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[AL_ASHRAD_BURN],
    ..VAMP
};

const AL_ASHRAD_BURN: ModeDef = ModeDef {
    requires: &[R::ActorBloodAtLeast(2)],
    ..printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[
                R::TargetCard(CardFilter::Location),
                R::TargetCard(CardFilter::RequiresClan),
            ],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(2),
            Effect::BurnTargetCard,
        ],
    )
};

/// Merged Al-Ashrad (rulebook "Advanced"): the base card's location burn
/// and +1 bleed, the advanced card's first-round Blood Sorcery strikes and
/// "[MERGED] Banu Haqim Inner Circle: +1 bleed" (+2 in all); Camarilla,
/// the title generated.
pub static AL_ASHRAD_MERGED: VampireDef = VampireDef {
    name: "Al-Ashrad, Amr of Alamut",
    adv: true,
    printed: &[
        own(Stat::Bleed, 2, &[]),
        own(Stat::FirstRoundSorceryStrikes, 1, &[]),
    ],
    abilities: &[AL_ASHRAD_BURN],
    ..VAMP
};

/// "Independent. 1 vote (titled): +1 bleed." His title and vote kept
/// through a sect change (LSJ 20010714), generated. Merged:
/// `AMBROGINO_GIOVANNI_MERGED`.
pub static AMBROGINO_GIOVANNI: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Ambrogino Giovanni (rulebook "Advanced": the base card's text
/// still applies, PIB 20130412): both cards' +1 bleed, the unlock-phase
/// trade, the [MERGED] +1 stealth; the base card's vote.
pub static AMBROGINO_GIOVANNI_MERGED: VampireDef = VampireDef {
    name: "Ambrogino Giovanni",
    adv: true,
    printed: &[own(Stat::Bleed, 2, &[]), own(Stat::Stealth, 1, &[])],
    abilities: AMBROGINO_GIOVANNI_ADV.abilities,
    ..VAMP
};

/// "Independent. 2 votes (titled): Amisa can lock a vampire with capacity
/// 8 or more as a Ⓓ action." Any Methuselah's, in torpor too (no "ready",
/// rules-qa 124.81), its capacity read live (D30); a locked one a legal
/// no-op (57.10); undirected at her own (D12). Title generated (LSJ
/// 20010714).
pub static AMISA: VampireDef = VampireDef {
    name: "Amisa",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetCapacityAtLeast(8)],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: Andrea gets +1 stealth during actions requiring
/// Necromancy [nec]." Allonzo Montoya's: an action card's mode or a
/// granted action requiring it.
pub static ANDREA_GIOVANNI: VampireDef = VampireDef {
    name: "Andrea Giovanni",
    printed: &[own(Stat::Stealth, 1, &[R::ActionRequiresDiscipline("nec")])],
    ..VAMP
};

/// "Camarilla: During your influence phase, Angela can lock to unlock
/// another vampire. She must burn 1 blood to attempt to block an older
/// vampire." Once in the phase (D7), from torpor too (LSJ 20011022), the
/// phase she is influenced out in too (RTR 20180303); any Methuselah's
/// vampire, an unlocked one a legal no-op (57.10). The toll: Evil
/// Jensen's (older by capacity, never an ally, D30).
pub static ANGELA_PRESTON: VampireDef = VampireDef {
    name: "Angela Preston",
    printed: &[own(Stat::BlockToll, 1, &[R::OpponentOlder])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::NotHost]),
        ..mode_of(
            &[Window::InfluencePhaseOwn],
            Actor::Host,
            &[R::HostUnlocked],
            &[Effect::LockHost, Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat: Anisa can burn a vampire with a capacity less than 4
/// controlled by your predator or prey as a Ⓓ action that costs 1 pool."
/// Ready or in torpor, the capacity read live (D30); the pool paid as it
/// resolves (D20).
pub static ANISA_MARIANNA_LOPEZ: VampireDef = VampireDef {
    name: "Anisa Marianna Lopez",
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(1)],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::ControlledByPredatorOrPrey,
                    R::TargetCapacityAtMost(3),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::BurnTargetMinion,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Rescuing Ankla from torpor costs 2 fewer blood. He gets 1
/// optional press each combat." Mitchell's rescue cost, signed: read as
/// the rescue is announced and as it resolves (rules-qa 48.8), whoever
/// rescues him, never below 0.
pub static ANKLA_HOTEP: VampireDef = VampireDef {
    name: "Ankla Hotep",
    printed: &[
        own(Stat::RescueCost, -2, &[]),
        own(Stat::CombatPress, 1, &[]),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): If a vampire you control has been
/// burned since your last turn, Augustus can move that vampire from your
/// ash heap to the ready region (with no blood) as an action that costs 1
/// pool. +1 bleed." Burned from play while controlled (ANK 20210813)
/// since his Methuselah's last turn ended (LSJ 20020429, Ghost-Eater's),
/// named as announced (D1); the pool paid as it resolves (D20). Title
/// generated (LSJ 20010714).
pub static AUGUSTUS_GIOVANNI: VampireDef = VampireDef {
    name: "Augustus Giovanni",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        requires: &[
            R::PoolAtLeast(1),
            R::OwnAshBurnedVampire {
                superior: &[],
                yours_since_last_turn: true,
            },
        ],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::AshVampireToReady,
            ],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Put 1 status counter on Aziz after a
/// vampire opposing him is burned in combat. He gets +1 vote for each
/// status counter on him. Blood cursed. +1 strength." Burned, not sent to
/// torpor nor the burn replaced (Nakova's, LSJ 19980427); Aziz gone in the
/// same event too (advanced rules §6.4.4). Title generated (LSJ 20010714).
pub static AZIZ_DAMMAR_OF_ISTANBUL: VampireDef = VampireDef {
    name: "Aziz, Dammar of Istanbul",
    printed: &[
        Printed {
            stat: Stat::Votes,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::Counters(MinionCounter::Status),
            requires: &[],
        },
        own(Stat::Strength, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::CombatOpponentBurned,
        scope: RiderScope::Every,
        requires: &[R::OpponentVampire],
        effects: &[Effect::HostCounter(MinionCounter::Status)],
    }],
    ..VAMP
};

/// "Independent: Once each combat, Bajazet can burn 1 blood to make the
/// damage from his hand strikes aggravated for the current round. Blood
/// cursed." Crossbreaker's, once over the combat (D32); before the strikes
/// resolve, after both are chosen too (RTR 19960112).
pub static BAJAZET_AL_NASIR: VampireDef = VampireDef {
    name: "Bajazet al-Nasir",
    abilities: &[ability(
        &[Window::CombatUntimed],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::AggravatedHands],
    )],
    ..VAMP
};

/// "Sabbat bishop: Amelia can enter combat with a vampire with capacity 3
/// or less as a +1 stealth Ⓓ action." Roxanne's on any other Methuselah's
/// ready vampire (rules-qa 17.3), the capacity read again at resolution.
/// Bishop generated.
pub static AMELIA: VampireDef = VampireDef {
    name: "Amelia",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::NotControlled,
                R::ActorReady,
                R::TargetVampire,
                R::TargetCapacityAtMost(3),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Sabbat: After Angela is burned in combat, burn 2 pool." Mr. Noir's
/// reading (rules-qa 124.145): burned while a combatant, whatever burns her;
/// her controller as she burns.
pub static ANGELA_DECKER: VampireDef = VampireDef {
    name: "Angela Decker",
    printed: &[own(Stat::ControllerBurnsPoolIfBurnedInCombat, 2, &[])],
    ..VAMP
};

/// "Sabbat: +1 intercept."
pub static ANTON: VampireDef = VampireDef {
    name: "Anton",
    printed: IAGO_CASTILLE.printed,
    ..VAMP
};

/// "Sabbat: Aurora can strike: 1R damage." Any round, either range, no
/// limit (Laika's without the blood).
pub static AURORA_VAN_BRANDE: VampireDef = VampireDef {
    name: "Aurora Van Brande, Paladin",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[],
        &[Effect::Strike(StrikeKind::Damage {
            n: 1,
            ranged: true,
            aggravated: false,
        })],
    )],
    ..VAMP
};

/// "Sabbat: Older vampires get +1 strength in combat with Basil." The
/// opposing vampire of higher capacity, read live; never an ally.
pub static BASIL: VampireDef = VampireDef {
    name: "Basil",
    printed: &[Printed {
        stat: Stat::Strength,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static BLAISE: VampireDef = VampireDef {
    name: "Blaise",
    printed: CALEBOS.printed,
    ..VAMP
};

/// "Sabbat priscus: Once each combat, Bronwen can strike: dodge." Chosen as
/// the strike (rules-qa 14.2). Priscus generated.
pub static BRONWEN: VampireDef = VampireDef {
    name: "Bronwen",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "Sabbat bishop: If Cicatriz is ready during your discard phase, you get
/// an additional discard phase action." Ulugh Beg's (rules-qa 125.228).
/// Bishop generated.
pub static CICATRIZ: VampireDef = VampireDef {
    name: "Cicatriz",
    printed: ULUGH_BEG.printed,
    ..VAMP
};

/// "Sabbat: +1 strength."
pub static CORINE_MARCON: VampireDef = VampireDef {
    name: "Corine Marcón",
    printed: CALEBOS.printed,
    ..VAMP
};
