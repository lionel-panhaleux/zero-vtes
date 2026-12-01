//! Vampire definitions: `S`–`Z` shard.

use super::*;

/// "Saankaláxt can steal an equipment as a Ⓓ action that costs 1 blood."
/// Not a second vehicle (rules-qa 17.4).
pub static SAANKALAXT: VampireDef = VampireDef {
    name: "Saankaláxt",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sakhar can search your library for an equipment card, reveal it and
/// move it to your hand as a +1 stealth action."
pub static SAKHAR: VampireDef = VampireDef {
    name: "Sakhar",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Type(CardType::Equipment),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

pub static SAKU_PIHLAJAMAKI: VampireDef = VampireDef {
    name: "Saku Pihlajamäki",
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Seraphina can add 2 blood or life to a minion you control as a +1
/// stealth action, not to exceed starting life." A vampire's blood stops at
/// its capacity, an ally's life at its starting life (advanced rules
/// 5.5.2); one in torpor, or Seraphina herself, may be chosen.
pub static SERAPHINA: VampireDef = VampireDef {
    name: "Seraphina",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::Controlled]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::BloodToTargetToStart(2),
        ],
    )],
    ..VAMP
};

/// "Minions with 1 or more of your corruption counters must burn 1 blood or
/// life to attempt to block Sergio": a toll on the attempt, in torpor too
/// — his leave-torpor action (LSJ 20011022).
pub static SERGIO_BUENO: VampireDef = VampireDef {
    name: "Sergio Bueno",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorCorruptedBySource],
    }],
    ..VAMP
};

pub static SREELEKHA: VampireDef = VampireDef {
    name: "Sreelekha",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "During your unlock phase, you can move 1 blood or life between Sri and
/// a mortal or mage ally you control, not to exceed their starting life":
/// one move each unlock phase, either way (rules-qa 6.6), in torpor too
/// (LSJ 20011022); the starting-life cap is the ally's — not offered to an
/// ally at its starting life —, Sri's blood above her capacity draining as
/// usual; an ally giving its last life burns (rules-qa 41.8). Mages:
/// Nephandus, Veneficti.
pub static SRI_SANSA: VampireDef = VampireDef {
    name: "Sri Sansa",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::AnyOf(&[
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mortal))],
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mage))],
                    ]),
                    R::TargetAllyHurt,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::AnyOf(&[
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mortal))],
                        &[R::TargetAllyCard(CardFilter::HasLabel(Label::Mage))],
                    ]),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[],
                &[Effect::TargetBloodToHost(1)],
            )
        },
    ],
    ..VAMP
};

/// "Blood hunt referendums called on Styles get +2 votes in favor of the
/// referendum."
pub static STYLES_MARGS: VampireDef = VampireDef {
    name: "Styles Margs",
    printed: &[own(Stat::BloodHuntVotesInFavor, 2, &[])],
    ..VAMP
};

/// "You can unlock Sybren after a referendum called by him passes."
pub static SYBREN_VAN_OOSTEN: VampireDef = VampireDef {
    name: "Sybren van Oosten",
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ReferendumPassed,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

pub static THEO_BELL: VampireDef = VampireDef {
    name: "Theo Bell",
    group: Some(6),
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Once each turn, if he is ready, Tommaso can burn 1 blood before range
/// is determined in a combat involving a wraith or zombie ally you control
/// to end that combat." From out of the combat, his ally the combatant
/// (rules-qa 41.10).
pub static TOMMASO_SFORZA: VampireDef = VampireDef {
    name: "Tommaso Sforza",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::ForOwnCombatant,
        &[
            R::HostReady,
            R::HostBloodAtLeast(1),
            R::AnyOf(&[
                &[R::ActorAllyCard(CardFilter::HasLabel(Label::Wraith))],
                &[R::ActorAllyCard(CardFilter::HasLabel(Label::Zombie))],
            ]),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::EndCombat],
    )],
    ..VAMP
};

/// "If Valerius is Camarilla and not a prince, he can steal the title held
/// by a prince as a Ⓓ action. +1 bleed." The prince loses the title and
/// Valerius gains it (a title he held is lost: one title per vampire), a
/// baron of the same city contesting it, his own Methuselah's too
/// (rules-qa 3.1).
pub static VALERIUS: VampireDef = VampireDef {
    name: "Valerius",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        requires: &[
            R::ActorSectIn(&[Sect::Camarilla]),
            R::ActorTitleNotIn(&[TitleClass::Prince]),
        ],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::NotControlled,
                    R::TargetTitleIn(&[TitleClass::Prince]),
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetTitle,
            ],
        )
    }],
    ..VAMP
};

pub static VALERIYA_ZINOVIEVA: VampireDef = VampireDef {
    name: "Valeriya Zinovieva",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

pub static WEIRICH_WALDBURG: VampireDef = VampireDef {
    name: "Weirich Waldburg",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[
                R::ThisVampireReady,
                R::ActorTitleIn(&[TitleClass::Primogen]),
            ],
        ),
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorTitleIn(&[TitleClass::Primogen]),
            ],
        },
    ],
    ..VAMP
};

pub static YEWON_ONG: VampireDef = VampireDef {
    name: "Yewon Ong",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("obl"),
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

/// "Camarilla Gangrel Inner Circle: Retainers employed by minions opposing
/// Stanislava in combat lose their abilities. Allies cannot block her. +2
/// bleed." The retainers lose their card text for that combat; they stay
/// retainers whose life takes damage (rules-qa 49.3).
pub static STANISLAVA: VampireDef = VampireDef {
    name: "Stanislava",
    printed: &[
        own(Stat::Bleed, 2, &[]),
        own(Stat::AlliesCannotBlock, 1, &[]),
        own(Stat::OpposingRetainersLoseText, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Gangrel Justicar: You can unlock Xaviar after a referendum
/// called by him passes." (Sybren van Oosten's text.) The advanced card:
/// it contests the base Xaviar as the same vampire; merged, both cards'
/// text (`XAVIAR_MERGED`).
pub static XAVIAR_ADV: VampireDef = VampireDef {
    name: "Xaviar",
    adv: true,
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsPolitical,
            R::ReferendumPassed,
            R::HostLocked,
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you can move 1 blood from a prince
/// you control to Silvian." Once each unlock phase; in torpor too (LSJ
/// 20011022).
pub static SILVIAN_POPESCU: VampireDef = VampireDef {
    name: "Silvian Popescu",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetTitleIn(&[TitleClass::Prince]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: During your unlock phase, an archbishop you control can move 1
/// blood from themselves to Tabitha." As Silvian Popescu's: once each
/// unlock phase, in torpor too (no "if ready"); an archbishop only while
/// Sabbat (the title's rule). An owner-added legacy card.
pub static TABITHA_FISK: VampireDef = VampireDef {
    name: "Tabitha Fisk",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetTitleIn(&[TitleClass::Archbishop]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Houston: +1 bleed." Delilah Easton and Isabel de
/// Leon ("Camarilla.") print no text. Owner-added legacy cards.
pub static TATIANA_ROMANOV: VampireDef = VampireDef {
    name: "Tatiana Romanov",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Budapest: While your prey has 10 or fewer pool,
/// Üresség gets +1 vote and +1 bleed."
pub static URESSEG: VampireDef = VampireDef {
    name: "Üresség",
    printed: &[
        own(Stat::Votes, 1, &[R::PreyPoolAtMost(10)]),
        own(Stat::Bleed, 1, &[R::PreyPoolAtMost(10)]),
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Ostrava: Once each turn, after resolution of an
/// action performed by Věnceslava during which your prey burned 1 or more
/// pool, you can gain 1 pool." Not if the referendum's effects ousted her
/// controller (ANK 20220808): the action is over. "Burned": any pool the
/// prey lost, costs paid included (rules-qa 52.4).
pub static VENCESLAVA: VampireDef = VampireDef {
    name: "Věnceslava, The Implacable",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::PreyBurnedPool],
            &[Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: Verrix gets +1 stealth during bleed actions."
pub static VERRIX: VampireDef = VampireDef {
    name: "Verrix, Naughty Boy",
    printed: &[own(Stat::Stealth, 1, &[R::IsBleed])],
    ..VAMP
};

/// "Sabbat: Serhat gets 1 optional press each combat."
pub static SERHAT_GUNDE: VampireDef = VampireDef {
    name: "Serhat Gunde, Combat Junkie",
    printed: &[own(Stat::CombatPress, 1, &[])],
    ..VAMP
};

/// "Sabbat: During your turn, Sakura can burn 1 blood to unlock after
/// performing a successful action requiring the Path of Death and the
/// Soul." An action card (or a card's granted action) with the path icon.
pub static SAKURA: VampireDef = VampireDef {
    name: "Sakura, The Merciless",
    // "During your turn": once in it (the "during" template, 6.6).
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::OwnTurn,
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresPath("Death and the Soul"),
                R::HostBloodAtLeast(1),
                R::HostLocked,
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Independent: Valkyrie cannot perform directed actions unless Brunhilde
/// is ready. Non-unique. +1 strength." Any Brunhilde in play, any
/// Methuselah's.
pub static VALKYRIE: VampireDef = VampireDef {
    name: "Valkyrie",
    printed: &[
        own(Stat::NoDirectedActions, 1, &[R::NoReadyNamed("Brunhilde")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Independent. 2 votes (titled): During your unlock phase, Scout can burn
/// 2 blood to lock an ally or younger vampire controlled by your prey.
/// Reaction cards cost her +1 blood." Once each unlock phase (rules-qa
/// 6.6), in torpor too (no "if ready"); a ready target; a card of two types
/// costs more only played as a reaction (PIB 20150924-2). Her title
/// survives a sect change (LSJ 20010714).
pub static SCOUT_YOUNGWOOD: VampireDef = VampireDef {
    name: "Scout Youngwood",
    printed: &[own(Stat::BloodCostMore, 1, &[R::PlayedAsReaction])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::ControlledByPrey, R::AllyOrYounger, R::ActorReady],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// "Independent: T.J. may lock and burn 2 blood to cancel a referendum
/// called by a titled Camarilla vampire." In the polling step; the caller
/// read as he uses it.
pub static TJ: VampireDef = VampireDef {
    name: "T.J.",
    abilities: &[mode_of(
        &[Window::Referendum],
        Actor::Host,
        &[
            R::AnyPollingStep,
            R::HostUnlocked,
            R::HostBloodAtLeast(2),
            R::CallerTitledOfSect(Sect::Camarilla),
        ],
        &[
            Effect::LockActor,
            Effect::HostBurnBlood(2),
            Effect::CancelReferendum {
                unlock_acting: false,
                forbid_repeat: false,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla Prince of Atlanta: If a card named /Golconda: Inner Peace/
/// you play is canceled, you can move that card from your ash heap to your
/// library (shuffle afterward)." However canceled (its own 2-pool cancel,
/// Wash); Victor in play, in torpor too; optional.
pub static VICTOR_DONALDSON: VampireDef = VampireDef {
    name: "Victor Donaldson",
    printed: &[own(
        Stat::RecyclesCanceled,
        1,
        &[R::PlayedCard(CardFilter::Named("Golconda: Inner Peace"))],
    )],
    ..VAMP
};

/// "Camarilla: Theo may enter combat with any ready minion controlled by
/// another Methuselah as a Ⓓ action. If you control a ready prince or
/// justicar, blood hunts cannot be called on Theo." The G2 card; the
/// prince or justicar another vampire of his Methuselah's, read live.
pub static THEO_BELL_G2: VampireDef = VampireDef {
    name: "Theo Bell",
    group: Some(2),
    printed: &[own(
        Stat::NoBloodHunt,
        1,
        &[R::ControlsReadyTitledOther(&[
            TitleClass::Prince,
            TitleClass::Justicar,
        ])],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla Malkavian Justicar: While Unmada is ready, you get +1 discard
/// phase action at the start of your discard phase, and +1 hand size." The
/// action if she is ready as the phase begins (as Sreelekha); the hand size
/// read live.
pub static UNMADA: VampireDef = VampireDef {
    name: "Unmada",
    printed: &[
        own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady]),
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
    ],
    ..VAMP
};

/// "Independent: The unnamed can burn 1 blood to strike: 2R aggravated
/// damage. After it successfully bleeds, you can gain 2 pool. Infernal."
/// The blood paid as the strike is chosen; the pool once after each
/// successful bleed, after the Edge (LSJ 20100210-2).
pub static THE_UNNAMED: VampireDef = VampireDef {
    name: "unnamed, The",
    abilities: &[
        mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::Damage {
                    n: 2,
                    ranged: true,
                    aggravated: true,
                }),
            ],
        ),
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[R::ActorActing, R::BleedSuccessful],
                &[Effect::GainPool(2)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla primogen: Victoria can lock a younger ready vampire as a +1
/// stealth Ⓓ action." Any Methuselah's, locked or not (a no-op lock kept,
/// rules-qa 57.10).
pub static VICTORIA_ASH: VampireDef = VampireDef {
    name: "Victoria Ash",
    group: Some(2),
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[R::TargetVampire, R::ActorReady, R::Younger],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Sabbat. Tremere antitribu slave: Visceratika [vis] cards cost Tupdog 1
/// less blood. Tupdog may enter combat with any minion as a Ⓓ action.
/// Tupdogs are not unique. After the end of your minion phase, burn Tupdog
/// and move the top card from your crypt to your uncontrolled region.
/// Flight [FLIGHT]." Another Methuselah's minion (rules-qa 17.3). A
/// [vis]/[tha] card by the mode played (rules-qa 115.4); Flight generated
/// (rules-qa 84.37).
pub static TUPDOG: VampireDef = VampireDef {
    name: "Tupdog",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("vis")],
    )],
    abilities: &[
        enter_combat(&[R::NotControlled, R::ActorReady]),
        SLAVE_FIGHTS,
    ],
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnHostCryptTopOut],
    }],
    ..VAMP
};

/// "Camarilla: Wise Frog strikes with first strike in combat with a younger
/// vampire. Blood cursed." Read on the opposing vampire, live; an ally or an
/// equal capacity not younger. Blood cursed is a generated trait
/// (`CryptCard::blood_cursed`): Alu (G5), "Independent: Blood cursed.",
/// needs no definition; nor do Cameron and Hester Reed ("Sabbat.").
pub static WISE_FROG: VampireDef = VampireDef {
    name: "Wise Frog",
    printed: &[own(Stat::FirstStrike, 1, &[R::OpponentYounger])],
    ..VAMP
};

/// "Sabbat: +1 bleed."
pub static SHEILA_MEZARIN: VampireDef = VampireDef {
    name: "Sheila Mezarin",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Laibon: If Solomon is ready, you may spend transfers to move blood from
/// your prey's uncontrolled vampires to your prey's pool at a cost of two
/// transfers for each blood moved." One blood a use.
pub static SOLOMON_BATANEA: VampireDef = VampireDef {
    name: "Solomon Batanea",
    abilities: &[mode_of(
        &[Window::Transfers],
        Actor::Host,
        &[
            R::HostReady,
            R::PreyUncontrolledHasBlood { transfers: true },
        ],
        &[
            Effect::SpendTransfers(2),
            Effect::PreyUncontrolledBloodToPool(1),
        ],
    )],
    ..VAMP
};

/// "Independent: During your unlock phase, you can move 1 blood from a
/// Laibon you control to Thomasso." In torpor too (no "if ready"), as
/// Tabitha Fisk's.
pub static THOMASSO_GHIBERTI: VampireDef = VampireDef {
    name: "Thomasso Ghiberti",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::ActorSectIn(&[Sect::Laibon]),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::TargetBloodToHost(1)],
        )
    }],
    ..VAMP
};

/// "Laibon: +1 strength."
pub static TATU_SAWOSA: VampireDef = VampireDef {
    name: "Tatu Sawosa",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat: Volo gets -1 stealth when hunting. Kiev circle. Sterile."
pub static VOLO: VampireDef = VampireDef {
    name: "Volo",
    printed: &[own(Stat::Stealth, -1, &[R::IsHunt])],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Once each combat, Terry can burn 1 blood to get
/// a press. Sterile." In the press step only (PIB 20150121).
pub static TERRY: VampireDef = VampireDef {
    name: "Terry",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// "Sabbat. Chicago Circle: Cards that require Sanguinus [san] cost Tom an
/// additional blood. Sterile."
pub static TOM: VampireDef = VampireDef {
    name: "Tom",
    printed: &[own(
        Stat::BloodCostOff,
        -1,
        &[R::PlayedRequiresDiscipline("san")],
    )],
    ..VAMP
};

/// "Sabbat: While /Zizi/ is in your ready region, Viri gets +1 strength.
/// Budapest circle. Sterile."
pub static VIRI: VampireDef = VampireDef {
    name: "Viri",
    printed: &[own(Stat::Strength, 1, &[R::OwnReadyNamed("Zizi")])],
    ..VAMP
};

/// "Sabbat: If /Viri/ is in your ready region, Zizi can lock to unlock
/// another Blood Brother of the same circle. Budapest circle. Sterile."
/// Any time she is unlocked, a minion attempting to block unlocked too
/// (LSJ 20010702).
pub static ZIZI: VampireDef = VampireDef {
    name: "Zizi",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetLocked,
                R::TargetSameCircle { sanguinus: false },
            ],
        ),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::HostUnlocked, R::OwnReadyNamed("Viri")],
            &[Effect::LockHost, Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla: Zöe does not get the usual +1 stealth when hunting." The
/// rulebook hunt's +1: a card's hunt has no usual +1, its own stealth
/// stands (Loki's Gift, Week of Nightmares; rules-qa 72.2).
pub static ZOE: VampireDef = VampireDef {
    name: "Zöe",
    printed: &[own(Stat::Stealth, -1, &[R::RulebookHunt])],
    ..VAMP
};

/// "Independent: If Spleen is blocked by an older vampire, he burns 1 blood
/// before block resolution." Older: of greater capacity (rulebook).
pub static SPLEEN: VampireDef = VampireDef {
    name: "Spleen, Georgio Gutterpunk",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[R::BlockedByOlder],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla: While Victoria is ready, you can discard 1 card during a
/// bleed action to give an acting Assamite +1 bleed. +1 bleed." Before
/// the bleed resolves (ANK 20231124, LSJ 19970718); an acting Banu Haqim
/// (the clan's V5 name), any Methuselah's — the text names no controller;
/// once each action (rules-qa 6.6, Larissa Moreira's shape).
pub static VICTORIA_ASH_G7: VampireDef = VampireDef {
    name: "Victoria Ash",
    group: Some(7),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostReady, R::IsBleed, R::ActingClan("Banu Haqim")],
            &[bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Sabbat priscus: If Venere is in torpor during your unlock phase, he
/// may burn 1 blood to move to your ready region."
pub static VENERE_CARBONI: VampireDef = VampireDef {
    name: "Venere Carboni",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostInTorpor, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::HostLeavesTorpor],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Guatemala City: Xipe can steal an ally or
/// retainer as a +1 stealth Ⓓ action that costs 1 blood. +1 strength."
/// Requirements do not apply to a card taken in play (TOM 19960226-1).
pub static XIPE_TOTEC: VampireDef = VampireDef {
    name: "Xipe Totec",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[
        ModeDef {
            requires: &[R::ActorBloodAtLeast(1)],
            ..printed_action(
                target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayBlood(1),
                    Effect::AddStealth(1),
                    Effect::StealTargetAlly,
                ],
            )
        },
        ModeDef {
            requires: &[R::ActorBloodAtLeast(1)],
            ..printed_action(
                target(
                    TargetKind::Card,
                    &[
                        R::TargetCard(CardFilter::Type(CardType::Retainer)),
                        R::NotHost,
                        R::NotControlled,
                        R::ActorMayHoldTarget,
                    ],
                ),
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::PayBlood(1),
                    Effect::AddStealth(1),
                    Effect::StealTargetCard,
                ],
            )
        },
    ],
    ..VAMP
};

/// "Independent. 1 vote (titled): During a bleed action, Thucimia can give
/// you -2 hand size until your next unlock phase to get +1 bleed. Blood
/// cursed. +1 hand size." Once each bleed action (rules-digest D7), before
/// its resolution (ANK 20231124, LSJ 19970718).
pub static THUCIMIA: VampireDef = VampireDef {
    name: "Thucimia",
    printed: &[own(Stat::HandSize, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed],
            &[Effect::HandSizeUntilUnlock(-2), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: In a referendum, Tyler gets +1 vote after a Methuselah burns
/// the Edge for a vote. He cannot block Nosferatu."
pub static TYLER_MCGILL: VampireDef = VampireDef {
    name: "Tyler McGill",
    printed: &[
        own(Stat::VotesAfterEdgeBurned, 1, &[]),
        own(Stat::CannotBlock, 1, &[R::OpponentClan("Nosferatu")]),
    ],
    ..VAMP
};

/// "Independent: Damage Baali inflict on Saulot is reduced to 0. During your
/// unlock phase, you can move 2 blood from him to a vampire in play or in
/// your uncontrolled region. Scarce. +1 bleed. +1 strength." Once each
/// unlock phase (rules-digest D7), a vampire in torpor too.
pub static SAULOT_THE_WANDERER: VampireDef = VampireDef {
    name: "Saulot, The Wanderer",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
        own(Stat::NoDamageFromOpponent, 1, &[R::OpponentClan("Baali")]),
    ],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire, R::OtherThanActor]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(2)],
                &[Effect::HostBloodToTarget(2)],
            )
        },
        ModeDef {
            target: target(TargetKind::Uncontrolled, &[]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(2)],
                &[Effect::HostBloodToUncontrolledTarget(2)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla Prince of Cleveland: Selma gets +1 intercept when attempting
/// to block a Nosferatu vampire."
pub static SELMA_THE_REPUGNANT: VampireDef = VampireDef {
    name: "Selma the Repugnant",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Nosferatu")])],
    ..VAMP
};

/// "Sabbat Archbishop of Dublin: Combat cards requiring Fortitude [for] cost
/// Una 1 fewer blood."
pub static UNA: VampireDef = VampireDef {
    name: "Una",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedAsCombat, R::PlayedRequiresDiscipline("for")],
    )],
    ..VAMP
};

/// "Camarilla Prince of Geneva: Troius cannot cast votes or ballots against
/// blood hunt referendums. +1 strength."
pub static TROIUS: VampireDef = VampireDef {
    name: "Troius",
    printed: &[
        own(Stat::NoVotesAgainstBloodHunt, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Prague: Contesting a title costs Vasily +1 blood
/// unless you have the Edge."
pub static VASILY: VampireDef = VampireDef {
    name: "Vasily",
    printed: &[own(Stat::TitleContestToll, 1, &[R::NoEdge])],
    ..VAMP
};

/// "Camarilla primogen: Burn 1 pool after Thomas goes to torpor."
pub static THOMAS_DE_LUTRIUS: VampireDef = VampireDef {
    name: "Thomas De Lutrius",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

static ZANE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[R::TargetVampire, R::TargetTitleIn(&[TitleClass::Prince])],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::CallerContestsChosenTitle,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla primogen: If Zane is not a prince, he can call a referendum
/// to receive (and contest) the title held by a prince as a +1 stealth
/// political action." The prince chosen as terms, any Methuselah's; not
/// called with no prince to choose (LSJ 20100129). Passed, Zane takes the
/// title and contests it with its holder (his primogen title lost: one
/// title).
pub static ZANE: VampireDef = VampireDef {
    name: "Zane",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[R::ActorTitleNotIn(&[TitleClass::Prince])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&ZANE_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Berlin: While Strohmann is acting, reaction cards
/// requiring Auspex [aus] cost 1 additional blood. +1 bleed." Nergal's
/// surcharge, on the [aus] mode played (rules-qa 38.4).
pub static STROHMANN: VampireDef = VampireDef {
    name: "Strohmann",
    printed: &[
        Printed {
            stat: Stat::BloodCostMore,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::PlayedAsReaction,
                R::SourceActing,
                R::PlayedRequiresDiscipline("aus"),
            ],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Damage inflicted on Selena by a werewolf is
/// aggravated." The werewolf's damage, read with her as its opponent.
pub static SELENA: VampireDef = VampireDef {
    name: "Selena",
    printed: &[Printed {
        stat: Stat::AggravatedDamage,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorSubtype(Label::Werewolf)],
    }],
    ..VAMP
};

/// "Independent: Vlad uses and can play cards requiring a title or a sect
/// as if he had that required title or were of that required sect. +1
/// bleed." Treated so for all the card's effects (ANK 20201028: he can
/// Archon himself), its in-play actions requiring them included (PIB
/// 20150306); not for a card not requiring them (PIB 20150304: Powerbase:
/// Madrid), nor one played otherwise than from hand (LSJ 20050119: named
/// plays read no sect or title); no title votes in the referendum (ANK
/// 20231221); a title card's title on him dormant off its sect (ANK
/// 20190211).
pub static VLAD_TEPES: VampireDef = VampireDef {
    name: "Vlad Tepes",
    printed: &[
        own(Stat::MeetsSectAndTitleRequirements, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Cairo: Suhailah gets +1 stealth on each of her
/// actions if your prey has a ready prince or justicar. +1 bleed." Read
/// live.
pub static SUHAILAH: VampireDef = VampireDef {
    name: "Suhailah",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[R::PreyControlsReadyTitled(&[
                TitleClass::Prince,
                TitleClass::Justicar,
            ])],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Synner-G can unlock after successfully equipping with an
/// electronic equipment from your hand." Keegan's shape; a fizzled equip
/// equipped nothing; an equip outside an action too (Pier 13; PIB
/// 20150105-2), in the phase it was made, once for each such equip.
pub static SYNNER_G: VampireDef = VampireDef {
    name: "Synner-G",
    abilities: &[
        mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionNotFizzled,
                R::IsEquipLabeledFromHand(Label::Electronic),
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        ),
        mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                R::EquippedOffActionLabeled(Label::Electronic),
                R::HostLocked,
            ],
            &[
                Effect::SpendOffActionEquip(Label::Electronic),
                Effect::UnlockActor,
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Winterlich can recruit a changeling ally as if he met the
/// requirements of playing that card. While he is ready, changelings cost
/// you 1 fewer pool." Himself and the other minions recruiting or employing
/// one. The pool's changelings require only a clan (Iara: Malkavian).
pub static WINTERLICH: VampireDef = VampireDef {
    name: "Winterlich",
    recruits_as_if: Some(Label::Changeling),
    printed: &[
        own(
            Stat::PoolCostOff,
            1,
            &[R::ThisVampireReady, CHANGELING_PLAYED],
        ),
        Printed {
            stat: Stat::PoolCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[R::ThisVampireReady, CHANGELING_PLAYED],
        },
    ],
    ..VAMP
};

/// A changeling played (Winterlich).
const CHANGELING_PLAYED: R = R::PlayedCard(CardFilter::HasLabel(Label::Changeling));

/// "Sabbat: During your discard phase, Saul can burn 1 blood to unlock
/// another ready Black Hand vampire. Black Hand." Once that phase (rules-qa
/// 6.6); any Methuselah's vampire (D11).
pub static SAUL_MEIRA: VampireDef = VampireDef {
    name: "Saul Meira",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::ActorReady,
                R::TargetLocked,
                R::ActorBlackHand,
                R::NotHost,
            ],
        ),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla. 2 votes (titled): While /Victoria Ash/ is in your ready
/// region, Tegyrius gets +2 votes. +1 strength." Viri's shape; his title
/// generated, kept through a sect change (LSJ 20010714). Group 6; G2:
/// `TEGYRIUS_G2`.
pub static TEGYRIUS: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    group: Some(6),
    printed: &[
        own(Stat::Votes, 2, &[R::OwnReadyNamed("Victoria Ash")]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Once each turn, Shalmath can unlock. He cannot use cards
/// requiring Celerity [cel]. Scarce." Once in each Methuselah's turn (ANK
/// 20180719-4), whenever he holds the impulse, in torpor too (D25); a
/// card's [cel] mode only is barred (LSJ 20050322-2), Nehemiah's; scarce
/// generated (LSJ 20011015).
pub static SHALMATH: VampireDef = VampireDef {
    name: "Shalmath",
    printed: &[own(
        Stat::CannotPlay,
        1,
        &[R::PlayedRequiresDiscipline("cel")],
    )],
    abilities: &[ability(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::HostLocked],
        Limit::PerTurn,
        &[Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Camarilla: Master cards targeting Walker cost you 1 additional pool."
/// His controller's master cards only (LSJ 20081124-1).
pub static WALKER_GRIMES: VampireDef = VampireDef {
    name: "Walker Grimes",
    printed: &[own(Stat::MasterTargetingCostsYou, 1, &[])],
    ..VAMP
};

/// "Sabbat: When Skidmark is acting, you do not replace any cards you play
/// until the end of the action." From the action card announcing it to the
/// end of the action, its combats and after-resolution effects included
/// (Bum's Rush's delay, LSJ 20001120).
pub static SKIDMARK: VampireDef = VampireDef {
    name: "Skidmark",
    printed: &[own(Stat::HoldsReplacementsWhileActing, 1, &[])],
    ..VAMP
};

/// "Sabbat: Yazid gets +1 stealth during directed actions. Black Hand.
/// [MERGED] Anarch." (Advanced.) Black Hand generated; merged:
/// `YAZID_TAMARI_MERGED`.
pub static YAZID_TAMARI_ADV: VampireDef = VampireDef {
    name: "Yazid Tamari",
    adv: true,
    printed: &[own(Stat::Stealth, 1, &[R::ActionDirected])],
    ..VAMP
};

const XAVIAR_PREVENT: ModeDef = ability(
    &[Window::CombatDamagePrevention],
    Actor::Host,
    &[R::DamagePending],
    Limit::PerCombat,
    &[Effect::Prevent(1)],
);

const XAVIAR_STRENGTH: ModeDef = ability(
    &[Window::CombatBeforeRange],
    Actor::Host,
    &[R::HostBloodAtLeast(2)],
    Limit::PerCombat,
    &[Effect::HostBurnBlood(2), Effect::StrengthThisCombat(2)],
);

/// "Independent: Xaviar has 2 votes (titled). He can prevent 1 damage each
/// combat. Once each combat, before range is determined, he may burn 2
/// blood to get +2 strength for the remainder of combat." Omaya's
/// prevention (rules-qa 14.2); votes generated, kept through a sect change
/// (LSJ 20010714).
pub static XAVIAR: VampireDef = VampireDef {
    name: "Xaviar",
    abilities: &[XAVIAR_PREVENT, XAVIAR_STRENGTH],
    ..VAMP
};

/// Merged Xaviar (rulebook "Advanced"): the base card's prevention and
/// strength, the advanced card's unlock after his passed referendum; the
/// advanced card's sect (Camarilla, an anarch token burned: ANK 20180524)
/// and title (Gangrel Justicar) taking precedence over the base's votes.
pub static XAVIAR_MERGED: VampireDef = VampireDef {
    name: "Xaviar",
    adv: true,
    abilities: &[XAVIAR_PREVENT, XAVIAR_STRENGTH, XAVIAR_ADV.abilities[0]],
    ..VAMP
};

/// "Camarilla: As Verbruch enters play, you can search your crypt for a
/// Tremere, reveal them, and move them to your uncontrolled region. Flight
/// [FLIGHT]. Tremere slave." Before any contest (LSJ 20080526), the crypt
/// shuffled (Disciple of Lazarus's search); Flight generated.
pub static VERBRUCH: VampireDef = VampireDef {
    name: "Verbruch",
    abilities: &[SLAVE_FIGHTS],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::CryptSearchOnEntry("Tremere")],
    }],
    ..VAMP
};

/// "Sabbat cardinal: Yong-Sun may burn the top card of your prey's crypt
/// as a Ⓓ action." To that Methuselah's ash heap; an empty crypt, nothing
/// (a legal no-op, rules-qa 17.4); title generated.
pub static YONG_SUN: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    abilities: &[YONG_SUN_CRYPT_BURN],
    ..VAMP
};

const YONG_SUN_CRYPT_BURN: ModeDef = printed_action(
    Some(TargetSpec {
        kind: TargetKind::Seat,
        filter: &[R::TargetPrey, R::NotSelf],
    }),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::BurnTargetCryptTop {
            only_vampire_with: None,
            pool_if: None,
        },
    ],
);

/// "Sabbat: Once each combat, before range is determined, White Lily can
/// equip with a weapon from your hand (requirements and cost apply as
/// normal). Black Hand." (`WEAPON_FROM_HAND`); Black Hand generated.
pub static WHITE_LILY: VampireDef = VampireDef {
    name: "White Lily",
    abilities: &[WEAPON_FROM_HAND],
    ..VAMP
};

/// "Sabbat priscus: Once each turn, after a vampire in combat with Sascha
/// goes to torpor, you can get +2 hand size until the end of the turn."
/// However it goes to torpor, Sascha in torpor too (D25), even if he left
/// in the same event (advanced rules §6.4.4); a decline spends nothing;
/// once in each Methuselah's turn (ANK 20180719-4); title generated.
pub static SASCHA_VYKOS: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::MayHandSizeOncePerTurn(2)],
    }],
    ..VAMP
};

/// "Anarch: After your minion phase ends, lock Tori if she did not perform
/// an action this turn." In torpor too (LSJ 20011022, LSJ 20100902-2); an
/// action announced counts, whatever became of it (rules-qa 32.10).
pub static TORI_LONGWOOD: VampireDef = VampireDef {
    name: "Tori Longwood",
    riders: &[Rider {
        hook: Hook::MinionPhaseEnd,
        scope: RiderScope::Every,
        requires: &[R::HostAnnouncedNoAction],
        effects: &[Effect::LockHost],
    }],
    ..VAMP
};

/// "Camarilla: When Victor enters play, you may pay 1 pool to make him a
/// primogen, 2 pool to make him Prince of Paris, or 3 pool to make him
/// Ventrue Justicar. If Victor's title would be contested, he immediately
/// yields instead of contesting." Bought before he enters contest (LSJ
/// 20080526, LSJ 20100902), payable down to 0 pool (a cost); the yield
/// loses the title, whether he or a rival came second.
pub static VICTOR_PELLETIER: VampireDef = VampireDef {
    name: "Victor Pelletier",
    printed: &[own(Stat::YieldsTitleInsteadOfContest, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BuyTitleOnEntry(&[
            (1, Title::Primogen),
            (2, Title::Prince("Paris")),
            (3, Title::Justicar("Ventrue")),
        ])],
    }],
    ..VAMP
};

/// "Camarilla: After Smudge diablerizes an older vampire for the first
/// time, he gets +1 strength." Once, for good.
pub static SMUDGE_THE_IGNORED: VampireDef = VampireDef {
    name: "Smudge the Ignored",
    printed: &[own(Stat::Strength, 1, &[R::DiablerizedOlder])],
    ..VAMP
};

/// "Travis may move 2 blood from the blood bank to an imbued in your
/// uncontrolled region as a +1 stealth action that costs 1 conviction [1
/// CONVICTION]." The conviction named as the action is announced (RTR
/// 20111202).
pub static TRAVIS_TRAVELER72_MILLER: VampireDef = VampireDef {
    name: "Travis \"Traveler72\" Miller",
    abilities: &[
        printed_action(
            target(TargetKind::Uncontrolled, &[R::TargetImbued]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayConviction,
                Effect::BloodToUncontrolledTarget(2),
            ],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "If Xian successfully blocks a monster and is still ready at the end of
/// the action, he may gain a conviction [1 CONVICTION] from your hand or
/// ash heap."
pub static XIAN_DZIDZAT155_QUAN: VampireDef = VampireDef {
    name: "Xian \"DziDzat155\" Quan",
    abilities: &[
        ability(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[R::ActorHasBlocked, R::ActingMonster, R::HostReady],
            Limit::PerAction,
            &[Effect::GainConviction { library: false }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Anarch: While Salvador is ready, cards requiring an Anarch cost you and
/// Anarchs you control 1 fewer blood or pool." A baron's card included (LSJ
/// 20080603: `Label::RequiresAnarch`); an Anarch's card off its blood or
/// pool, a master card's or a non-Anarch's off the pool ("you"); locked
/// too, never in torpor.
pub static SALVADOR_GARCIA: VampireDef = VampireDef {
    name: "Salvador Garcia",
    printed: &[
        own(Stat::CostOff, 1, SALVADOR_ANARCH_CARD),
        Printed {
            stat: Stat::CostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: SALVADOR_ANARCH_CARD,
        },
        // "Cost you": the pool of a card a non-Anarch of his Methuselah's
        // plays (Vlad Tepes meeting the requirement; rules-qa 105.3).
        Printed {
            stat: Stat::PoolCostOff,
            n: 1,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorSectIn(&[
                    Sect::Camarilla,
                    Sect::Sabbat,
                    Sect::Independent,
                    Sect::Laibon,
                ]),
                R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
            ],
        },
        own(
            Stat::SeatCostOff,
            1,
            &[
                R::ThisVampireReady,
                R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
            ],
        ),
    ],
    ..VAMP
};

const SALVADOR_ANARCH_CARD: &[R] = &[
    R::ThisVampireReady,
    R::ActorSectIn(&[Sect::Anarch]),
    R::PlayedCard(CardFilter::HasLabel(Label::RequiresAnarch)),
];

/// "Anarch: You and Victor can play cards requiring a Camarilla vampire as
/// if Victor were a Camarilla vampire. While Victor is a Baron, you and
/// Victor can play cards requiring a Prince as if Victor were a Prince."
/// The card's own requirements, played normally (LSJ 20050119); its effects
/// in play do not take him for one (LSJ 20101013); no prince's votes (ANK
/// 20231221).
pub static VICTOR_GERARD: VampireDef = VampireDef {
    name: "Victor Gerard",
    printed: &[
        own(Stat::PlaysAsCamarilla, 1, &[]),
        own(
            Stat::PlaysAsPrince,
            1,
            &[R::ActorTitleIn(&[TitleClass::Baron])],
        ),
    ],
    ..VAMP
};

/// "Anarch: Once each turn, an Anarch you control can unlock after
/// successfully equipping with a vehicle from your hand." Synner-G's shape
/// for any of his Methuselah's Anarchs, Vulture locked or in torpor too;
/// once in each Methuselah's turn (ANK 20180719-4); an equip outside an
/// action too (Pier 13; PIB 20150105-2), in the phase it was made.
pub static VULTURE: VampireDef = VampireDef {
    name: "Vulture",
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::ActionAfterResolution],
                Actor::Host,
                &[
                    R::OwnActing,
                    R::ActingSectIn(&[Sect::Anarch]),
                    R::ActionNotFizzled,
                    R::IsEquipLabeledFromHand(Label::Vehicle),
                ],
                &[Effect::UnlockActing],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            target: Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[
                    R::Controlled,
                    R::TargetSect(Sect::Anarch),
                    R::EquippedOffActionLabeled(Label::Vehicle),
                ],
            }),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[],
                &[Effect::UnlockTarget],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat priscus: Vestgeir can play a political action card from another
/// Methuselah's ash heap as if it were in your hand; when that card would
/// be burned, instead remove it from the game. +1 bleed." The card stays
/// its owner's, removed to their removed cards (as The Erciyes Fragments',
/// rules-qa 60.19); played from there, not replaced.
pub static VESTGEIR: VampireDef = VampireDef {
    name: "Vestgeir",
    printed: &[
        own(Stat::PlaysPoliticalFromOthersAsh, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: When Topaz successfully equips from your hand, you may look
/// at your prey's hand, and Topaz may take an equipment from it instead
/// (discard the original equipment card)."
pub static TOPAZ: VampireDef = VampireDef {
    name: "Topaz",
    printed: &[own(Stat::SwapsEquipmentFromPrey, 1, &[])],
    ..VAMP
};

/// "Sabbat: During a bleed action, Sheela Na Gig can lock to give an acting
/// Tremere antitribu you control +1 bleed. Flight. Tremere antitribu
/// slave." Daria's shape; Flight generated.
pub static SHEELA_NA_GIG: VampireDef = VampireDef {
    name: "Sheela Na Gig",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::HostUnlocked,
                R::ActingClan("Tremere antitribu"),
                R::OwnActing,
                R::IsBleed,
            ],
            Limit::PerAction,
            &[Effect::LockActor, bleed(1, false)],
        ),
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Sabbat: Stephen gets +1 bleed against a Methuselah who controls a ready
/// Tremere. +1 stealth."
pub static STEPHEN_BATESON: VampireDef = VampireDef {
    name: "Stephen Bateson",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsReadyClan {
                clans: &["Tremere"],
                not: false,
            }],
        ),
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: During a bleed action, Toby can burn a blood to give an
/// acting anarch +1 bleed." Anu Diptinatpa's shape: any Methuselah's
/// anarch, once each action.
pub static TOBY: VampireDef = VampireDef {
    name: "Toby",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::IsBleed,
                R::ActingSectIn(&[Sect::Anarch]),
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Shaggydog gets an optional press on the first round
/// of combat." Black Hand generated.
pub static SHAGGYDOG: VampireDef = VampireDef {
    name: "Shaggydog",
    printed: &[own(Stat::FirstRoundPress, 1, &[])],
    ..VAMP
};

/// "Camarilla: While Tarautas is ready, Blood Doll and Minion Tap cards
/// cost an additional pool." Every Methuselah's.
pub static TARAUTAS: VampireDef = VampireDef {
    name: "Tarautas",
    pool_surcharge: &["Blood Doll", "Minion Tap"],
    ..VAMP
};

/// "Sabbat. Black Hand: Zubeida gets +1 bleed when bleeding a Methuselah
/// who controls no ready vampires with capacity above 6. Scarce. Sterile."
/// Traits generated.
pub static ZUBEIDA: VampireDef = VampireDef {
    name: "Zubeida",
    printed: &[own(Stat::Bleed, 1, &[R::TargetSeatNoReadyCapacityAbove(6)])],
    ..VAMP
};

/// "Camarilla: Once each referendum, Sean may lock or burn a blood to gain
/// 2 votes. He may burn a boon as a +1 stealth Ⓓ action."
pub static SEAN_RYCEK: VampireDef = VampireDef {
    name: "Sean Rycek",
    abilities: &[
        ability(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostUnlocked],
            Limit::PerReferendumCard,
            &[Effect::LockHost, Effect::AddVotes(2)],
        ),
        ability(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            Limit::PerReferendumCard,
            &[Effect::HostBurnBlood(1), Effect::AddVotes(2)],
        ),
        printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::TargetCard(CardFilter::HasLabel(Label::Boon))],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::BurnTargetCard,
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Allies and retainers cost Sébastien 1 less blood or pool. Once
/// each action, he can burn 1 blood to get +1 bleed." Recruited or employed
/// any way he plays them (ANK 20210913, LSJ 20090116); the bleed during his
/// bleed, before resolution (ANK 20231124, LSJ 19970718).
pub static SEBASTIEN_GOULET: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    printed: &[SEBASTIEN_COST_OFF],
    abilities: &[SEBASTIEN_BLEED],
    ..VAMP
};

const SEBASTIEN_BLEED: ModeDef = ModeDef {
    limit: Some(Limit::PerAction),
    ..mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )
};

/// "Camarilla: Ralph gets +1 strength in combat with a younger Camarilla
/// vampire. Followers of Set get +1 bleed when bleeding Ralph's
/// controller." The Ministry, any Methuselah's, read against the bleed's
/// target as it resolves; from torpor too.
pub static SIR_RALPH_HAMILTON: VampireDef = VampireDef {
    name: "Sir Ralph Hamilton",
    printed: &[
        own(
            Stat::Strength,
            1,
            &[
                R::OpponentVampire,
                R::OpponentYounger,
                R::OpponentSectIn(&[Sect::Camarilla]),
            ],
        ),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Ministry"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Camarilla: +1 bleed."
pub static SUZANNE_KADIM: VampireDef = VampireDef {
    name: "Suzanne Kadim",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: Tammy gets 1 optional maneuver each combat."
pub static TAMMY_WALENSKI: VampireDef = VampireDef {
    name: "Tammy Walenski",
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// Tobias Smith's target: another untitled Sabbat vampire of his
/// controller's, capacity 6 or more, read again as it resolves.
const TOBIAS_TARGET: &[R] = &[
    R::TargetVampire,
    R::Controlled,
    R::OtherThanActor,
    R::TargetUntitled,
    R::TargetSect(Sect::Sabbat),
    R::TargetCapacityAtLeast(6),
];

/// "Sabbat: Tobias can give any other non-titled Sabbat vampire you control
/// with capacity 6 or more the title of bishop as an action." Ready or in
/// torpor ("you control"); undirected, his controller's own.
pub static TOBIAS_SMITH: VampireDef = VampireDef {
    name: "Tobias Smith",
    abilities: &[
        printed_action(
            target(TargetKind::Minion, TOBIAS_TARGET),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetGetsTitle(Title::Bishop),
            ],
        ),
        printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::Controlled,
                    R::OtherThanActor,
                    R::TargetUntitled,
                    R::TargetSect(Sect::Sabbat),
                    R::TargetCapacityAtLeast(6),
                    R::TargetInTorpor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetGetsTitle(Title::Bishop),
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla primogen: When Tyler diablerizes a vampire, she unlocks and
/// gains a blood from the blood bank. Once per turn, she may burn a blood
/// to get +1 bleed or an additional vote." Any diablerie; one use a turn
/// for either (`Limit::PerTurnCard`), the bleed during her bleed before
/// resolution (ANK 20231124, LSJ 19970718), the vote as she can vote.
pub static TYLER: VampireDef = VampireDef {
    name: "Tyler",
    printed: &[own(Stat::UnlockAndBloodOnDiablerie, 1, &[])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::ActionDuring],
                Actor::Host,
                &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), bleed(1, false)],
            )
        },
        ModeDef {
            limit: Some(Limit::PerTurnCard),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[R::AnyPollingStep, R::HostReady, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
            )
        },
    ],
    ..VAMP
};

/// "Laibon magaji: You may use a master phase action to search your
/// library or ash heap for an Aye or Orun to place on a ready Laibon." Any
/// Methuselah's Laibon, named as it is used, still ready as it resolves;
/// from torpor too; the card put in play, with no as-played window.
pub static UMDAVA: VampireDef = VampireDef {
    name: "Umdava",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::ActorReady, R::TargetSect(Sect::Laibon)],
        ),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::SearchOntoTarget(&[
                    crate::cards::Holding::Named("Orun"),
                    crate::cards::Holding::Named("Aye"),
                ]),
            ],
        )
    }],
    ..VAMP
};

static UNDELE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseAshCards {
        of: CardFilter::MinionCard,
        n: 2,
    }],
    effect: RefEffect::AshChosenToHand,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Laibon magaji: Undele may call a referendum to move two minion cards
/// from your ash heap to your hand as a +1 stealth political action
/// (discard afterward)." Named by name (LSJ 20100917); not callable
/// without two (LSJ 20100129, ANK 20191228); the hand discarded down.
pub static UNDELE: VampireDef = VampireDef {
    name: "Undele",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&UNDELE_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla Prince of Atlanta: When a vampire of capacity 4 or less is
/// bleeding you, you may burn the Edge to cause the action to fail.
/// Victorine gets an optional press each combat." Before resolution, the
/// bleed's current target; from torpor too.
pub static VICTORINE_LAFOURCADE: VampireDef = VampireDef {
    name: "Victorine Lafourcade",
    abilities: &[
        mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::IsBleed,
                R::DirectedAtYou,
                R::HasEdge,
                R::ActingCapacityAtMost(4),
            ],
            &[Effect::BurnEdge, Effect::ActionFails],
        ),
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::OptionalPress],
        ),
    ],
    ..VAMP
};

/// "Camarilla: If Virstania is ready, any ready slave Gargoyle may remove
/// his or her slave status and become an Independent vampire as a +1
/// stealth action, and non-slave Gargoyles can bleed at +1 bleed as a Ⓓ
/// action that costs a blood." Any Methuselah's Gargoyles; the two
/// actions distinct, both in a turn (LSJ 20100909), each requiring a
/// Gargoyle (LSJ 20080604).
pub static VIRSTANIA: VampireDef = VampireDef {
    name: "Virstania, The Great Mother",
    abilities: &[
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[
                R::HostReady,
                R::ActorVampire,
                R::ActorClan("Gargoyle"),
                R::ActorSlave,
            ],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::ActorFreedFromSlavery,
            ],
        },
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::AnyMethuselahsMinion,
            requires: &[
                R::HostReady,
                R::ActorVampire,
                R::ActorClan("Gargoyle"),
                R::ActorNotSlave,
                R::ActorBloodAtLeast(1),
            ],
            target: None,
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Bleed),
                Effect::PayBlood(1),
                bleed(1, false),
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: Once each action, William can burn 1 blood to get +1
/// stealth. +1 bleed." The stealth when needed, on his own action.
pub static WILLIAM_BILTMORE: VampireDef = VampireDef {
    name: "William Biltmore",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(1), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Camarilla: During a referendum, Sundown can burn 1 blood to gain 1
/// vote." Locked too, once each referendum (ANK 20220705). The base card.
pub static SUNDOWN: VampireDef = VampireDef {
    name: "Sundown",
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

/// "Independent: During any Methuselah's minion phase, you may burn the
/// Edge to unlock Torvus. +1 strength."
pub static TORVUS_BLOODBEARD: VampireDef = VampireDef {
    name: "Torvus Bloodbeard",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[
        ability(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HasEdge, R::HostLocked],
            Limit::PerPhaseEach,
            &[Effect::BurnEdge, Effect::UnlockActor],
        ),
        ability(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OthersMinionPhase, R::HasEdge, R::HostLocked],
            Limit::PerPhaseEach,
            &[Effect::BurnEdge, Effect::UnlockActor],
        ),
    ],
    ..VAMP
};

/// "Sabbat cardinal: Once each combat, Velya can discard one card requiring
/// Auspex [aus] to get 1 press." In the press step only (PIB 20150121).
pub static VELYA_THE_FLAYER: VampireDef = VampireDef {
    name: "Velya, The Flayer",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("aus"),
        }),
        ..ability(
            &[Window::CombatPress],
            Actor::Host,
            &[],
            Limit::PerCombat,
            &[Effect::Press],
        )
    }],
    ..VAMP
};

/// "Independent: Zayyat has 2 votes (titled). Zayyat can move up to 3 blood
/// from himself to a younger vampire in your uncontrolled region as a +1
/// stealth action. Once each turn, he can burn 2 blood to get +2 stealth
/// for the current action." Once in each Methuselah's turn (ANK
/// 20180719-4); the votes generated, kept through a sect change (LSJ
/// 20010714). The amount named as the action is declared, what he has of
/// it moved as it resolves (D1, rules-qa 111.51): one action a count, 1 to
/// 3, as Casino Reeds' move, and 0, a legal no-op (D14, rules-qa 68.5).
pub static ZAYYAT_THE_SANDSTORM: VampireDef = VampireDef {
    name: "Zayyat, The Sandstorm",
    abilities: &[
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[R::HostBloodAtLeast(3)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(3),
            ],
        ),
        ability(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::ActorActing, R::StealthNeeded, R::HostBloodAtLeast(2)],
            Limit::PerTurn,
            &[Effect::HostBurnBlood(2), Effect::AddStealth(2)],
        ),
        uncontrolled_move(
            &[R::Younger],
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla: If Sandra diablerizes an older vampire, the controller of
/// that vampire burns 1 pool." Read before the victim burns, as Marta's.
pub static SANDRA_WHITE: VampireDef = VampireDef {
    name: "Sandra White",
    printed: &[own(Stat::PoolBurnAfterOlderDiablerie, 1, &[])],
    ..VAMP
};

/// "Independent: Sarah gets an optional maneuver and an optional press when
/// in combat with a mage ally."
pub static SARAH_RAINES: VampireDef = VampireDef {
    name: "Sarah Raines",
    printed: &[own(
        Stat::CombatPress,
        1,
        &[R::OpponentSubtype(Label::Mage)],
    )],
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::OpponentSubtype(Label::Mage)],
        Limit::PerCombat,
        &[Effect::Maneuver],
    )],
    ..VAMP
};

static THEO_BELL_BURN: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnSourceVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Advanced, Independent: +1 strength. If there are any Gehenna cards in
/// play, any justicar or Inner Circle member can call a referendum to burn
/// Theo as a +1 stealth political action. If that referendum is canceled or
/// fails, the acting vampire goes to torpor." Any Methuselah's justicar or
/// Inner Circle member; merged: `THEO_BELL_MERGED`, `THEO_BELL_G6_MERGED`.
pub static THEO_BELL_ADV: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclarePolitical],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[
            R::ActorTitleIn(&[TitleClass::Justicar, TitleClass::InnerCircle]),
            R::GehennaInPlay(1),
        ],
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&THEO_BELL_BURN),
            Effect::TorporIfReferendumFails,
        ],
    }],
    ..VAMP
};

/// Theo Bell merged, the G2 base: his base card's combat action and
/// blood hunt shield, the advanced card's strength and referendum.
/// Independent, the base's sect gone with the merge (ANK 20180524).
pub static THEO_BELL_MERGED: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    group: Some(2),
    printed: &[THEO_BELL_G2.printed[0], THEO_BELL_ADV.printed[0]],
    abilities: &[THEO_BELL_G2.abilities[0], THEO_BELL_ADV.abilities[0]],
    ..VAMP
};

/// Theo Bell merged, the G6 base under the G2 advanced card (ANK
/// 20220805-2: the groups bind the crypt, not the merge): the base card's
/// combat action and strength, the advanced card's strength and
/// referendum.
pub static THEO_BELL_G6_MERGED: VampireDef = VampireDef {
    name: "Theo Bell",
    adv: true,
    group: Some(6),
    printed: &[THEO_BELL.printed[0], THEO_BELL_ADV.printed[0]],
    abilities: &[THEO_BELL.abilities[0], THEO_BELL_ADV.abilities[0]],
    ..VAMP
};

/// "Sabbat: Spider can steal a weapon as a strike. If Spider is blocked and
/// the blocking minion is still ready at the end of the action, Spider
/// burns 1 blood." As Fast Hands' strike: close range, a weapon there (RTR
/// 19980928).
pub static SPIDER: VampireDef = VampireDef {
    name: "Spider",
    printed: &[own(Stat::BurnsIfBlockerReady, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetWeapon,
                R::TargetOnOpposingCombatant,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::OpposingWeapon],
            &[Effect::Strike(StrikeKind::StealEquipment)],
        )
    }],
    ..VAMP
};

/// Tegyrius merged: his base card's votes while Victoria Ash is ready and
/// +1 strength, his advanced card's polling votes for Camarilla Banu
/// Haqim; the [MERGED] Justicar title generated (`CryptCard::merged_title`).
pub static TEGYRIUS_MERGED: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    group: Some(6),
    printed: TEGYRIUS.printed,
    abilities: TEGYRIUS_ADV.abilities,
    ..VAMP
};

/// Sundown merged: his base card's vote for blood, and "[MERGED] During
/// the polling step of any referendum, Sundown can discard a political
/// action card to force any vampire to abstain (this can cancel that
/// vampire's votes and ballots)." Once a referendum each; as Arishat's,
/// cast votes canceled.
pub static SUNDOWN_MERGED: VampireDef = VampireDef {
    name: "Sundown",
    adv: true,
    abilities: &[
        SUNDOWN.abilities[0],
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetVampire, R::NotAbstaining]),
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Type(CardType::PoliticalAction),
            }),
            limit: Some(Limit::PerReferendum),
            ..mode_of(
                &[Window::Referendum],
                Actor::Host,
                &[R::AnyPollingStep],
                &[Effect::Abstain {
                    lock: false,
                    burn: 0,
                }],
            )
        },
    ],
    ..VAMP
};

/// "Independent: If in the previous round the range was long and no
/// damage was successfully inflicted on Seren, he can strike: send the
/// opposing vampire to torpor." Coma's strike: close range, a vampire
/// only, wounded (LSJ 20090622-2); environmental damage counts.
pub static SEREN_SUKARDI: VampireDef = VampireDef {
    name: "Seren Sukardi",
    abilities: &[mode_of(
        &[Window::CombatStrikeDeclaration],
        Actor::Host,
        &[
            R::OpponentVampire,
            R::PreviousRoundLong,
            R::ActorUndamagedLastRound,
        ],
        &[Effect::Strike(StrikeKind::Torpor { skip_unlock: false })],
    )],
    ..VAMP
};

/// "Advanced, Camarilla: While Tegyrius is ready, each Camarilla Assamite
/// can burn 1 blood to get +1 vote during the polling step of any
/// referendum. Blood cursed. [MERGED] Assamite Justicar." Any Methuselah's
/// Camarilla Banu Haqim, Tegyrius too, once each a referendum; the curse
/// and the merged title generated crypt data. Merged: `TEGYRIUS_MERGED`.
pub static TEGYRIUS_ADV: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendumEachUser),
        ..mode_of(
            &[Window::Referendum],
            Actor::AnyMethuselahsMinion,
            &[
                R::AnyPollingStep,
                R::HostReady,
                R::ActorVampire,
                R::ActorSectIn(&[Sect::Camarilla]),
                R::ActorClan("Banu Haqim"),
                R::ActorBloodAtLeast(1),
            ],
            &[Effect::BurnActorBlood(1), Effect::AddVotes(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: You may lock Shahid during any other Methuselah's unlock
/// phase to increase your hand size by X for the remainder of the turn,
/// where X is the number of ready minions that Methuselah controls." In
/// torpor too (LSJ 20011022); X read as it resolves.
pub static SHAHID: VampireDef = VampireDef {
    name: "Shahid",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Host,
        &[R::NotOwnTurn, R::HostUnlocked],
        &[Effect::LockHost, Effect::HandSizePerActiveReadyMinions],
    )],
    ..VAMP
};

/// "Sabbat: If Smallpox successfully inflicts hand damage in consecutive
/// rounds of a combat, the opponent gets a pox counter. A minion with any
/// pox counters takes 1 damage during his or her unlock phase. Burn all pox
/// counters when Smallpox leaves the ready region." A counter each time,
/// additional strikes included (PIB 20141210); the damage environmental
/// (RTR 19970630), out of combat, ordered among its controller's unlock
/// effects (rules-qa 7.8).
pub static SMALLPOX_GRIET: VampireDef = VampireDef {
    name: "Smallpox Griet",
    printed: &[own(Stat::PoxOnConsecutiveHandDamage, 1, &[])],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Every,
            requires: &[R::ActivePoxed],
            effects: &[Effect::PoxDamage(1)],
        },
        Rider {
            hook: Hook::HostLeftReady,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::BurnAllPox],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Washington, D.C.: If Sascha is ready, you can draw
/// 1 card after another Methuselah plays a master card. [MERGED] Sabbat
/// cardinal." (Advanced.) Discarding after (ANK 20190606-2); a canceled
/// master too, played as announced; the titles generated. Merged:
/// `SASCHA_VYKOS_MERGED`.
pub static SASCHA_VYKOS_ADV: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    adv: true,
    printed: &[own(Stat::DrawAfterOthersMaster, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// Merged Sascha Vykos (rulebook "Advanced"): the base card's hand size,
/// the advanced card's draw, the cardinal title generated.
pub static SASCHA_VYKOS_MERGED: VampireDef = VampireDef {
    name: "Sascha Vykos, The Angel of Caine",
    adv: true,
    printed: SASCHA_VYKOS_ADV.printed,
    riders: SASCHA_VYKOS.riders,
    ..VAMP
};

/// "Advanced, Camarilla: During the declaration of Tusk's action, you may
/// burn the top card of your library. If the burned card requires Obfuscate
/// [obf], Tusk gets +1 stealth for the current action. Otherwise, Tusk
/// burns 1 blood." Once, as the action is announced; a card requiring
/// Obfuscate among others counts.
pub static TUSK_ADV: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    adv: true,
    abilities: &[ability(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[R::ActorActing, R::LibraryAtLeast(1)],
        Limit::PerAction,
        &[Effect::BurnTopCardByDiscipline {
            disc: "obf",
            stealth: 1,
            burn: 1,
        }],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Curitiba: +1 strength."
pub static TEREZA_ROSSI: VampireDef = VampireDef {
    name: "Tereza Rossi",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Once each combat, Tharmas can burn 1 blood to get 1
/// optional maneuver."
pub static THARMAS: VampireDef = VampireDef {
    name: "Tharmas",
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Maneuver],
    )],
    ..VAMP
};

/// "Camarilla primogen: Thomas can lock a titled vampire controlled by
/// another Methuselah as a +1 stealth Ⓓ action that costs 1 blood." In
/// torpor too, locked or not (rules-qa 57.10).
pub static THOMAS_ARTURO: VampireDef = VampireDef {
    name: "Thomas Arturo",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::NotControlled,
                R::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Anarch Baron of New York: Torque gets 1 optional additional strike
/// (limited) each combat. Titled vampires can enter combat with him as a Ⓓ
/// action." Another Methuselah's, his title read live (Calebros's shape).
pub static TORQUE: VampireDef = VampireDef {
    name: "Torque",
    abilities: &[
        MARIA_QUITERIA.abilities[0],
        ModeDef {
            windows: &[Window::ActionDeclare],
            actor: Actor::OtherMethuselahsMinion,
            requires: &[R::ActorVampire, R::ActorTitleIn(&[TitleClass::Any])],
            target: target(
                TargetKind::Minion,
                &[R::TargetIsHost, R::NotControlled, R::ActorReady],
            ),
            terms: None,
            waives_needed: false,
            limit: None,
            effects: &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: Valerie can enter combat with a younger non-Camarilla
/// vampire as a Ⓓ action."
pub static VALERIE_DUVAL: VampireDef = VampireDef {
    name: "Valerie Duval",
    abilities: &[enter_combat(&[
        R::TargetVampire,
        R::NotControlled,
        R::ActorReady,
        R::Younger,
        R::TargetSectNot(Sect::Camarilla),
    ])],
    ..VAMP
};

/// "Camarilla primogen: Samira cannot cast votes or ballots against
/// referendums called by a prince." An effective prince (rules-digest
/// §3.15).
pub static SAMIRA: VampireDef = VampireDef {
    name: "Samira",
    printed: &[own(
        Stat::NoVotesAgainst,
        1,
        &[R::CallerTitleIn(&[TitleClass::Prince])],
    )],
    ..VAMP
};

/// "Camarilla Prince of São João de Meriti: If Sydnelson is ready, he can
/// lock before range is determined to end a combat involving two vampires
/// controlled by other Methuselahs." Alfred Benezri's shape.
pub static SYDNELSON: VampireDef = VampireDef {
    name: "Sydnelson",
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::HostOutOfCombat,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::BothCombatantsOthersVampires,
        ],
        &[Effect::LockHost, Effect::EndCombat],
    )],
    ..VAMP
};

/// "Independent: If a Methuselah controls more locations than you do,
/// Vritra can steal one of those locations as a Ⓓ action that costs 1
/// blood. +1 strength." The count read as announced and as it resolves.
pub static VRITRA: VampireDef = VampireDef {
    name: "Vritra",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::Location),
            R::NotControlled,
            R::CardControllerMoreLocations,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::StealLocation,
        ],
    )],
    ..VAMP
};

/// "Anarch Baron of Recife: During the polling step of any referendum, you
/// can reveal the top card of your crypt, then move it to the bottom; if it
/// is an older vampire, Tubarão gets +1 vote." Once a referendum
/// (rules-digest D7), in torpor too (D25: his votes still not cast).
pub static TUBARAO: VampireDef = VampireDef {
    name: "Tubarão",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::CryptNotEmpty],
        Limit::PerReferendum,
        &[Effect::RevealCryptTopVoteIfOlder],
    )],
    ..VAMP
};

/// "Sabbat: Toy cannot act or block. Toy Chest Test cannot be played on
/// him. Malkavian antitribu slave." His slave's fight is neither an action
/// nor a block (rulebook "Slave").
pub static TOY: VampireDef = VampireDef {
    name: "Toy",
    printed: &[
        own(Stat::CannotAct, 1, &[]),
        own(Stat::CannotBlock, 1, &[]),
        own(
            Stat::UntargetableByCard,
            1,
            &[R::PlayedCard(CardFilter::Named("Toy Chest Test"))],
        ),
    ],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Independent: Once each turn, if Serenna is ready, she can burn 1 blood
/// to reduce a bleed against you by 2. Scarce." Once in each Methuselah's
/// turn (ANK 20180719-4); scarcity generated (LSJ 20011015).
pub static SERENNA_THE_WHITE: VampireDef = VampireDef {
    name: "Serenna the White",
    abilities: &[ability(
        &[Window::ReactionDuringAction],
        Actor::Host,
        &[
            R::HostReady,
            R::IsBleed,
            R::DirectedAtYou,
            R::HostBloodAtLeast(1),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::ReduceBleed(2)],
    )],
    ..VAMP
};

/// "Sabbat: If Silas is ready during your discard phase, he can burn 1 blood
/// to give you +1 discard phase action." Once each discard phase (rules-qa
/// 6.6), as Powerbase: Los Angeles's grant (rules-qa 28.12).
pub static SILAS: VampireDef = VampireDef {
    name: "Silas",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::GrantDiscardAction {
                unlock_anarch: false,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla: While Slag is ready, Methuselahs playing or discarding cards
/// in a referendum shows you their replacements." Whatever other
/// Methuselahs' replacements put into their hands while the referendum is
/// under way, a draw alternative's included.
pub static SLAG: VampireDef = VampireDef {
    name: "Slag",
    printed: &[own(Stat::ShowsReferendumReplacements, 1, &[])],
    ..VAMP
};

/// "Sabbat: During an action, Sylvie can discard a political action card to
/// get +1 stealth or +1 intercept. Sterile." Abraham DuSable's, each only
/// when needed (rules-qa 3.2), once each action (rules-qa 6.6); sterile
/// generated.
pub static SYLVIE_HELGON: VampireDef = VampireDef {
    name: "Sylvie Helgon",
    abilities: &[
        ModeDef {
            terms: Some(Terms::Discard {
                n: 1,
                of: CardFilter::Type(CardType::PoliticalAction),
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
                of: CardFilter::Type(CardType::PoliticalAction),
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

/// "Independent: When in combat with a Salubri, Tanginé cannot strike except
/// to dodge or end combat. She may inflict 1 damage on any non-Salubri
/// minion or retainer as a Ⓓ action." The opposing minion's clan, read live;
/// a retainer loses 1 life; one action for either target kind.
pub static TANGINE: VampireDef = VampireDef {
    name: "Tanginé",
    printed: &[own(
        Stat::StrikesOnlyDodgeOrCombatEnds,
        1,
        &[R::OpponentClan("Salubri")],
    )],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::OtherThanActor, R::TargetNotOfClan("Salubri")],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::DamageTarget(1),
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[R::TargetCard(CardFilter::Type(CardType::Retainer))],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::SameActionAs(0),
                Effect::TargetRetainerBurnsLife(1),
            ],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Titus can steal equipment from a minion controlled by your
/// predator or prey as a Ⓓ action. +1 strength." Not a second vehicle
/// (rules-qa 17.4).
pub static TITUS_CAMILLE: VampireDef = VampireDef {
    name: "Titus Camille",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[])),
            R::NotHost,
            R::NotControlled,
            R::TargetOnPredatorOrPreyMinion,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Independent: After any Methuselah plays a master card, you may look at
/// that Methuselah's hand (after the replacement card is drawn). +1
/// strength." In torpor too; a canceled master counts (played as
/// announced); a master not replaced at once, the hand without it (ANK
/// 20180512).
pub static TROGLODYTIA: VampireDef = VampireDef {
    name: "Troglodytia",
    printed: &[
        own(Stat::LooksAfterMaster, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: In combat, the controller of the minion opposing Uriel
/// plays with an open hand." Harold Tanner's.
pub static URIEL: VampireDef = VampireDef {
    name: "Uriel",
    printed: &[own(Stat::OpponentOpenHandInCombat, 1, &[])],
    ..VAMP
};

/// "Independent: During an action, Veejay can burn 2 blood to get +1
/// stealth. Scarce." Lydia's, once each action when needed (rules-qa 6.6,
/// 79.1); scarcity generated (LSJ 20011015).
pub static VEEJAY_VINOD: VampireDef = VampireDef {
    name: "Veejay Vinod",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::HostBloodAtLeast(2), R::ActorActing, R::StealthNeeded],
        Limit::PerAction,
        &[Effect::HostBurnBlood(2), Effect::AddStealth(1)],
    )],
    ..VAMP
};

/// "Sabbat bishop: During an action, Virginie can burn 1 blood to get +1
/// bleed." During her bleed, before resolution (ANK 20231124, LSJ
/// 19970718), once each action (rules-qa 6.6).
pub static VIRGINIE_PRODIGY: VampireDef = VampireDef {
    name: "Virginie, Prodigy",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Independent: Xeper gets +1 vote for each ready unique infernal vampire
/// you control. He can steal an ally controlled by another Methuselah as a
/// Ⓓ action. Infernal." Himself counted, read live, again through the
/// polling once he votes (owner, 2026-11-19); not titled, added to a
/// title's (LSJ 20100601).
pub static XEPER_SULTAN_OF_LEPERS: VampireDef = VampireDef {
    name: "Xeper, Sultan of Lepers",
    printed: &[Printed {
        stat: Stat::Votes,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::OwnReadyUniqueInfernal,
        requires: &[],
    }],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetAlly,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Santaleous gets +1 bleed for each unique hunting ground in
/// play. He can burn 3 blood to cancel a master card as it is played." Any
/// Methuselah's hunting grounds and master cards (rules-digest D11), as
/// often as he pays (ANK 20200420-2), the canceled card's cost paid (LSJ
/// 20090601-2); in torpor too (D25).
pub static SANTALEOUS: VampireDef = VampireDef {
    name: "Santaleous",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::UniqueHuntingGroundsInPlay,
        requires: &[],
    }],
    abilities: &[mode_of(
        &[Window::CardAsPlayed],
        Actor::Host,
        &[R::HostBloodAtLeast(3), R::PlayedCardIsMaster],
        &[
            Effect::HostBurnBlood(3),
            Effect::CancelPlayed { refund: false },
        ],
    )],
    ..VAMP
};

/// "Camarilla: If Sergei blocks, you can look at the acting Methuselah's
/// hand, and he can burn 1 blood to discard 1 action card from it before
/// block resolution. +1 intercept." Each once that block (rules-qa 16.1);
/// an action card of any action type (60.4), the choice showing them
/// (16.3); its replacement unseen (ANK 20211020, PIB 20121031).
pub static SERGEI_VOSHKOV: VampireDef = VampireDef {
    name: "Sergei Voshkov, The Eye",
    printed: &[own(Stat::Intercept, 1, &[])],
    abilities: &[
        ModeDef {
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionBlocked],
                Actor::Host,
                &[R::ActorHasBlocked],
                &[Effect::PeekActingControllersHand],
            )
        },
        ModeDef {
            terms: Some(Terms::ActingHandCard(CardFilter::ActionCard)),
            limit: Some(Limit::PerAction),
            ..mode_of(
                &[Window::ActionBlocked],
                Actor::Host,
                &[R::ActorHasBlocked, R::HostBloodAtLeast(1)],
                &[Effect::HostBurnBlood(1)],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla: Sheva gets +1 strength in combat with a Lasombra."
pub static SHEVA_CARR: VampireDef = VampireDef {
    name: "Sheva Carr",
    printed: &[own(Stat::Strength, 1, &[R::OpponentClan("Lasombra")])],
    ..VAMP
};

/// "Independent: Shiloh can enter combat with a younger vampire as a Ⓓ
/// action. If she is ready during your unlock phase, another ready vampire
/// you control takes 1 unpreventable damage." Another Methuselah's younger
/// vampire (rules-digest D30); the damaged one her controller's pick,
/// mandatory, none with no other ready vampire (Béatrice's shape).
pub static SHILOH_MARIE: VampireDef = VampireDef {
    name: "Shiloh Marie, Vengeance",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::Younger,
    ])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::OtherReadyVampireDamaged(1)],
    }],
    ..VAMP
};

/// "Independent: You can discard a master card to have Talbot attempt to
/// enter combat with a minion as a +1 stealth Ⓓ action." The master card
/// the action's cost, discarded as it resolves, none left a fizzle
/// (rules-digest D20; rules-qa 59.1, 117.1); another Methuselah's ready
/// minion (Barachiel's convention).
pub static TALBOT: VampireDef = VampireDef {
    name: "Talbot",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Type(CardType::Master),
        }),
        requires: &[],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Minion,
                filter: &[R::NotControlled, R::ActorReady],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Themistocles can burn a location as a Ⓓ action that costs 1
/// blood." Any location, his own Methuselah's undirected (rules-digest
/// D12); the blood paid as the action resolves (D20).
pub static THEMISTOCLES: VampireDef = VampireDef {
    name: "Themistocles",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::TargetCard(CardFilter::Location)],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Camarilla primogen: While Tomaine is ready and your prey controls a
/// ready Sabbat vampire, you prey gets +1 hand size." ("you prey": his
/// controller's prey.) Read live (rules-digest D13). Primogen generated.
pub static TOMAINE: VampireDef = VampireDef {
    name: "Tomaine",
    printed: &[own(
        Stat::PreyHandSize,
        1,
        &[
            R::ThisVampireReady,
            R::TargetSeatControlsReadySect {
                sect: Sect::Sabbat,
                not: false,
            },
        ],
    )],
    ..VAMP
};

const TRYPHOSA_BLEEDS: &[R] = &[R::ThisVampireReady, R::IsBleed, R::ActorClan("Malkavian")];

/// "Camarilla Prince of Rome: While Tryphosa is ready, any Malkavian's
/// bleed actions cost 1 additional blood and get +1 stealth." Any
/// Methuselah's Malkavian, her too (rules-digest D11): the action's cost,
/// payable as announced, paid as it succeeds only (PIB 20121031; rules-qa
/// 42.1). Prince generated.
pub static TRYPHOSA: VampireDef = VampireDef {
    name: "Tryphosa",
    printed: &[
        own(Stat::ActionCost, 1, TRYPHOSA_BLEEDS),
        own(Stat::Stealth, 1, TRYPHOSA_BLEEDS),
        Printed {
            stat: Stat::ActionCost,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: TRYPHOSA_BLEEDS,
        },
        Printed {
            stat: Stat::Stealth,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: TRYPHOSA_BLEEDS,
        },
    ],
    ..VAMP
};

/// "Camarilla: Vidal can meet the clan, sect, or non-infernal vampire trait
/// (e.g., Black Hand) requirement to play any card. He can meet a given
/// requirement only once each game. +1 bleed." Spent as the card is
/// played, canceled too (ANK 20200710); for that card's effects only (RTR
/// 20070707, LSJ 20101013); his Methuselah's master cards too (LSJ
/// 20091015); a title brings its sect (LSJ 20050128), never its votes (ANK
/// 20231221); never for a card played by another (LSJ 20050119) nor a burn
/// option (LSJ 20050225). Sabbat paths, slave and circle are traits he
/// meets, "advanced" never; of a requirement's alternatives his player
/// chooses which he meets (`Choice::MeetAs`), a nondescript "X votes"
/// title meeting "titled" once (owner, 2026-11-12; ANK 20211019).
pub static VIDAL_JARBEAUX: VampireDef = VampireDef {
    name: "Vidal Jarbeaux",
    printed: &[
        own(Stat::MeetsRequirementsOncePerGame, 1, &[]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: +1 stealth."
pub static VIKTOR: VampireDef = VampireDef {
    name: "Viktor, The Night General",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: During your discard phase, William can burn 2 blood
/// to unlock a minion you control." Once that phase (rules-digest D7), from
/// torpor too (D25); any minion of his controller's, himself or a torpid
/// one (D28), a locked one only (rules-qa 48.7, as Watchtower: Four Ride
/// Forth's, 89.18). Primogen generated.
pub static WILLIAM_THORBECKE: VampireDef = VampireDef {
    name: "William Thorbecke",
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::Controlled, R::TargetLocked],
        }),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::UnlockTarget],
        )
    }],
    ..VAMP
};

/// "Camarilla primogen: If Zelios is ready, you can lock him to pay the
/// pool cost of a location with his blood instead. +1 strength." Announced
/// with the card as Jack's lock: ready and unlocked, the whole pool cost
/// left after the reductions paid in his blood, so only with that much
/// (rules-digest D3). Primogen generated.
pub static ZELIOS: VampireDef = VampireDef {
    name: "Zelios",
    printed: &[
        own(
            Stat::LockPaysLocationPoolWithBlood,
            1,
            &[R::ThisVampireReady],
        ),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Cards requiring Quietus [qui] cost Sajid 1 fewer blood. He
/// cannot block older vampires. Blood cursed." Blood cursed generated.
pub static SAJID_AL_MISBAH: VampireDef = VampireDef {
    name: "Sajid al Misbah",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("qui")]),
        own(Stat::CannotBlock, 1, &[R::OpponentOlder]),
    ],
    ..VAMP
};

/// "Independent: As Seterpenre enters play, put up to four master
/// Discipline cards on him from your hand, ash heap and/or library (shuffle
/// afterward). Discipline cards do not affect his capacity." Before any
/// contest (LSJ 20080526); put, not played (rules-digest D2).
pub static SETERPENRE: VampireDef = VampireDef {
    name: "Seterpenre",
    printed: &[own(Stat::DisciplineCardsAddNoCapacity, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DisciplineMastersOnEntry(4)],
    }],
    ..VAMP
};

/// "Independent. 1 vote (titled): While Shemti is ready and unlocked,
/// minions take 1 environmental damage after performing a successful action
/// directed at you (or a card you control)." Environmental (RTR 19970630),
/// ordered by the acting Methuselah among the after-resolution effects (ANK
/// 20180206); the title generated, kept through a sect change (LSJ
/// 20010714).
pub static SHEMTI: VampireDef = VampireDef {
    name: "Shemti",
    printed: &[own(
        Stat::DamagesSuccessfulDirectedActors,
        1,
        &[R::ThisVampireReady, R::HostUnlocked],
    )],
    ..VAMP
};

/// "Independent: After Sundervere is burned, you burn 1 pool. During an
/// action, he can burn 1 blood to get an additional +1 bleed. Red List. +1
/// bleed." Burned ready or in torpor, his controller's pool; the bleed
/// during his own bleed, before resolution (ANK 20231124), once. Red List
/// generated.
pub static SUNDERVERE: VampireDef = VampireDef {
    name: "Sundervere, The Devil Brahmin",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::ControllerBurnsPoolWhenBurned, 1, &[]),
    ],
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Independent: Vasiliy can unlock after successfully bleeding your prey.
/// +1 bleed." Once after the bleed (rules-qa 16.1), its target as it
/// resolved (rules-qa 50.3).
pub static VASILIY_VASILEVICH: VampireDef = VampireDef {
    name: "Vasiliy Vasilevich",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedAgainstPrey,
                R::BleedSuccessful,
                R::HostLocked,
            ],
            &[Effect::UnlockActor],
        )
    }],
    ..VAMP
};

/// "Independent: Vassily can burn a hunting ground or a card named <Blood
/// Doll> as a Ⓓ action." Any Methuselah's card, the action directed at its
/// controller (rules-qa 17.2, 20.1).
pub static VASSILY_TALTOS: VampireDef = VampireDef {
    name: "Vassily Taltos",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Card,
            filter: &[R::AnyOf(&[
                &[R::TargetCard(CardFilter::HasLabel(Label::HuntingGround))],
                &[R::TargetCard(CardFilter::Named("Blood Doll"))],
            ])],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::BurnTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sabbat: If Schuyler is blocked, your prey can move a library card from
/// their ash heap to the top of their library before block resolution."
pub static SCHUYLER: VampireDef = VampireDef {
    name: "Schuyler",
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PreyAshToLibraryTop],
    }],
    ..VAMP
};

/// "Sabbat: Each Methuselah gets +X hand size, where X is the number of
/// ready vampires with capacity above 7 he or she controls." From torpor
/// too.
pub static SERVIUS_MARIUS_PUSTULA: VampireDef = VampireDef {
    name: "Servius Marius Pustula",
    printed: &[Printed {
        stat: Stat::EachMethuselahHandSize,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::TargetReadyVampiresCapacityAbove(7),
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat regent: Vampires with capacity 3 or less cannot block Sha-Ennu.
/// +2 bleed."
pub static SHA_ENNU: VampireDef = VampireDef {
    name: "Sha-Ennu",
    printed: &[
        own(Stat::SmallVampiresCannotBlock, 3, &[]),
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat: If Tears is blocked when attempting a bleed or political action,
/// he burns 1 blood (before combat begins, if any)."
pub static TEARS_THE_DARK_PIERROT: VampireDef = VampireDef {
    name: "Tears, The Dark Pierrot",
    riders: &[
        Rider {
            hook: Hook::HostBlocked,
            scope: RiderScope::Every,
            requires: &[R::IsBleed],
            effects: &[Effect::HostBurnBlood(1)],
        },
        Rider {
            hook: Hook::HostBlocked,
            scope: RiderScope::Every,
            requires: &[R::IsPolitical],
            effects: &[Effect::HostBurnBlood(1)],
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Detroit: During a referendum called by Terrifisto,
/// he can burn 1 blood once results are tallied to inflict 2 damage on a
/// ready vampire who cast votes or ballots against the referendum." Before
/// the referendum's effects (rules-qa 51.1's moment).
pub static TERRIFISTO: VampireDef = VampireDef {
    name: "Terrifisto",
    printed: &[own(Stat::DamagesAgainstVoterForBlood, 2, &[])],
    ..VAMP
};

/// "Sabbat bishop: While you have the Edge, Urraca gets +1 bleed."
pub static URRACA: VampireDef = VampireDef {
    name: "Urraca",
    printed: &[own(Stat::Bleed, 1, &[R::HasEdge])],
    ..VAMP
};

/// "Sabbat: Uta can enter combat with a minion controlled by another
/// Methuselah as a Ⓓ action. Cards that require Blood Sorcery [tha] cost her
/// 1 less blood." The cards played using [tha] (rules-digest D29).
pub static UTA_KOVACS: VampireDef = VampireDef {
    name: "Uta Kovacs",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("tha")],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Sabbat cardinal: Non-infernal, non-demon minions opposing Ysador in
/// combat cannot use maneuvers to maneuver to close range." Every maneuver
/// source, a card's too.
pub static YSADOR_THE_FOUL: VampireDef = VampireDef {
    name: "Ysador the Foul",
    printed: &[own(
        Stat::OpponentsNoManeuverToClose,
        1,
        &[R::OpponentNotInfernal, R::OpponentNotSubtype(Label::Demon)],
    )],
    ..VAMP
};

/// "Independent: If Sayshila is ready during the polling step of any
/// referendum, she can lock to give another titled vampire you control +2
/// votes. Minions in combat with her cannot press to continue combat." Once
/// each referendum, none passing automatically (PIB 20150105, LSJ
/// 19980107); the votes the target's, as Emissary's; the press bar on the
/// presses her opponent uses: a press a card provides (Frenzy, Trap) still
/// continues combat (LSJ 20040521, Mukhtar Bey's).
pub static SAYSHILA: VampireDef = VampireDef {
    name: "Sayshila",
    printed: &[Printed {
        stat: Stat::NoPressToContinue,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::TargetVampire,
                R::TargetTitleIn(&[TitleClass::Any]),
            ],
        ),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostReady, R::HostUnlocked],
            &[Effect::LockHost, Effect::TargetGainsVotes(2)],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand: Whenever a Methuselah loses the Edge when it is not
/// your turn, Sennadurek unlocks, and you may look at that Methuselah's
/// hand. Scarce." Every loss (`Engine::lose_edge`), his own controller's
/// too, an oust's included; in torpor too (D25); the look unasked (a look is
/// never worse, Troglodytia's). Black Hand and scarce generated (LSJ
/// 20070322, LSJ 20011015).
pub static SENNADUREK: VampireDef = VampireDef {
    name: "Sennadurek",
    riders: &[Rider {
        hook: Hook::MethuselahLosesEdge,
        scope: RiderScope::Others,
        requires: &[],
        effects: &[Effect::UnlockHost, Effect::PeekEdgeLoserHand],
    }],
    ..VAMP
};

/// "Laibon: Shasa gets +1 bleed when bleeding with an action card that
/// requires Presence [pre]." The mode played (rules-qa 38.4); a granted
/// action is no action card.
pub static SHASA_ABU_BADR: VampireDef = VampireDef {
    name: "Shasa Abu Badr",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::ActionCardRequiresDiscipline("pre")],
    )],
    ..VAMP
};

/// "Laibon magaji: During your master phase, Uchenna may burn a blood to
/// burn a card from your hand. Draw up to your hand size afterward." Once in
/// it (rules-qa 6.6), in torpor too (D25); the card to the ash heap and
/// replaced, as Edward Vignes' (rules-qa 8.3). The title generated.
pub static UCHENNA: VampireDef = VampireDef {
    name: "Uchenna",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1)],
        )
    }],
    ..VAMP
};

const UGADJA_FILTER: &[R] = &[R::Younger, R::TargetSect(Sect::Laibon)];

/// "Laibon magaji: Ugadja may move up to 2 blood from himself to a younger
/// Laibon in your uncontrolled region as a +1 stealth action." The amount
/// named as the action is declared, what he has of it moved as it resolves
/// (D1, rules-qa 111.51): one action a count, as Zayyat's, 0 included (D14,
/// rules-qa 68.5). The title generated.
pub static UGADJA: VampireDef = VampireDef {
    name: "Ugadja",
    abilities: &[
        uncontrolled_move(
            UGADJA_FILTER,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(1),
            ],
        ),
        uncontrolled_move(
            UGADJA_FILTER,
            &[R::HostBloodAtLeast(2)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(2),
            ],
        ),
        uncontrolled_move(
            UGADJA_FILTER,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HostBloodToUncontrolledTarget(0),
            ],
        ),
    ],
    ..VAMP
};

/// "Laibon: If another Laibon you control is blocked while equipping,
/// recruiting, or employing, you can lock Wamukota before block resolution
/// to lock the blocking minion and have that Laibon continue the action as
/// if unblocked. +1 bleed." From torpor too (LSJ 20011022); modifiers,
/// reactions and declines standing (RTR 19941109, ANK 20190116); not for a
/// Laibon the block sent to torpor (rules-qa 93.5).
pub static WAMUKOTA: VampireDef = VampireDef {
    name: "Wamukota",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::ActionBlocked],
        Actor::Host,
        &[
            R::HostUnlocked,
            R::OtherActingControlled,
            R::ActingSectIn(&[Sect::Laibon]),
            R::AnyOf(&[&[R::IsEquipAction], &[R::IsRecruitOrEmploy]]),
            R::NotContinued,
            R::ActingReady,
        ],
        &[
            Effect::LockHost,
            Effect::LockBlocker,
            Effect::ContinueUnblocked,
        ],
    )],
    ..VAMP
};

/// "Independent: While ready, Yavu may burn 2 blood to cause an ally or
/// younger vampire's action to fail as it is announced. If he does so, Yavu
/// moves to the uncontrolled region (after breaking any temporary control
/// effects on him). Scarce." Any Methuselah's action; the failed action
/// reached resolution, not blocked (Yoruba Shrine's ANK 20211015, LSJ
/// 20070219); to his permanent controller's uncontrolled region with his
/// blood and cards (`Engine::banish_home`, ANK 20200408-2). Scarce
/// generated (LSJ 20011015).
pub static YAVU_MATEBO: VampireDef = VampireDef {
    name: "Yavu Matebo",
    abilities: &[mode_of(
        &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
        Actor::Host,
        &[R::HostReady, R::HostBloodAtLeast(2), R::ActingAllyOrYounger],
        &[
            Effect::HostBurnBlood(2),
            Effect::ActionFails,
            Effect::HostToUncontrolled,
        ],
    )],
    ..VAMP
};

/// "Sabbat: After you replace a card requiring Melpominee [mel] Yseult
/// played, you can draw 1 additional card. She cannot block vampires with
/// capacity 5 or more." The mode played (rules-qa 38.4), a canceled card
/// too; capacity read live (D30).
pub static YSEULT: VampireDef = VampireDef {
    name: "Yseult",
    printed: &[
        own(
            Stat::ExtraDrawOnReplace,
            1,
            &[R::PlayedRequiresDiscipline("mel")],
        ),
        own(
            Stat::CannotBlock,
            1,
            &[R::OpponentVampire, R::OpponentCapacityAtLeast(5)],
        ),
    ],
    ..VAMP
};

/// "Laibon: The leave torpor action costs Zhara 1 less blood." Her own
/// action, not a rescue.
pub static ZHARA: VampireDef = VampireDef {
    name: "Zhara",
    printed: &[own(Stat::LeaveTorporDiscount, 1, &[])],
    ..VAMP
};

/// "Laibon: As Zhenga announces a recruit or employ action, she can burn X
/// blood. If the action is successful, she can recruit and employ up to X
/// additional allies and retainers from your hand (requirements and cost
/// apply as normal)." X burned as announced, whatever follows; the cards one
/// at a time in her player's order, replaced after the last (LSJ 20070707,
/// LSJ 20060530-1), not played in the normal way (LSJ 20060530-2); never
/// with Piper, no action (LSJ 20090115-1, ANK 20170309).
pub static ZHENGA: VampireDef = VampireDef {
    name: "Zhenga",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAsAnnounced],
            Actor::Host,
            &[R::ActorActing, R::IsRecruitOrEmploy],
            &[Effect::ActorBurnsBloodX, Effect::HiresOnSuccessX],
        )
    }],
    ..VAMP
};

/// "Sabbat: When Zygodat successfully bleeds a Methuselah, she may burn the
/// top two cards of that Methuselah's library." After resolution, once that
/// action (Hecate's shape); fewer with fewer there.
pub static ZYGODAT: VampireDef = VampireDef {
    name: "Zygodat",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::BleedSuccessful,
                R::BledLibraryNotEmpty,
            ],
            &[Effect::BurnBledLibraryTop(2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, you may move 1 blood from Sabine
/// to any controlled Tremere." Kyle Strathcona's shape: any Methuselah's
/// Tremere, torpid too (rules-qa 77.6, D28), herself a legal no-op; from
/// torpor (LSJ 20011022).
pub static SABINE_LAFITTE: VampireDef = VampireDef {
    name: "Sabine Lafitte",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetClan("Tremere")],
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

/// "Camarilla: +1 strength."
pub static SEBASTIAN_MARLEY: VampireDef = VampireDef {
    name: "Sebastian Marley",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Gain 4 pool when Sonja is moved to the ready region in
/// your influence phase. Sonja may remove a vampire's title as a Ⓓ action.
/// She may block as an ally (but remains a vampire in combat). During your
/// prey's discard phase, your predator may burn 1 pool to move Sonja to his
/// or her ready region. If Sonja leaves play, remove her from the game."
/// The pool however she comes out in that phase, before any contest (RTR
/// 20080809, LSJ 20070829-2); blocking as whichever status lets her (LSJ
/// 20050224-1), a vampire for all else (LSJ 20090626, LSJ 20060503); taken
/// from torpor too, for good, once the change happens (Miguel Cordovera's
/// shape); burned, then removed (advanced rules §1.10.1).
pub static SONJA_BLUE: VampireDef = VampireDef {
    name: "Sonja Blue",
    printed: &[
        own(Stat::BlocksAsAlly, 1, &[]),
        own(Stat::RemovedOnLeavingPlay, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[R::InOwnInfluencePhase],
        effects: &[Effect::GainPool(4)],
    }],
    abilities: &[
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::TargetTitleIn(&[TitleClass::Any])],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetLosesTitle,
            ],
        ),
        ModeDef {
            target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
            ..ability(
                &[Window::OthersDiscardPhase, Window::DiscardPhase],
                Actor::HostControllersPredator,
                &[R::HostControllersPreyActive, R::PoolAtLeast(1)],
                Limit::PerTurn,
                &[Effect::PayPool(1), Effect::StealHostToReady],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla primogen: If Sylvester goes into torpor, each Methuselah
/// burns 1 pool." However he goes (Thomas De Lutrius's hook); his
/// controller too, lost together (rules-qa 118.2).
pub static SYLVESTER_SIMMS: VampireDef = VampireDef {
    name: "Sylvester Simms",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::EachMethuselahBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla: You and Tatiana can play cards requiring a Brujah or a
/// Gangrel as if she were of that required clan." Lisandro Giovanni's
/// shape: played normally (LSJ 20050119), never for the card's effects in
/// play (LSJ 20101013).
pub static TATIANA_STEPANOVA: VampireDef = VampireDef {
    name: "Tatiana Stepanova, Alastor",
    plays_as: Some(PlaysAs {
        clans: &["Brujah", "Gangrel"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Independent: Tereza can steal the Edge as a Ⓓ action that costs 2
/// blood." At the Methuselah holding it, never an uncontrolled one (TOM
/// 19951214-2); burned during the action, still hers on success (RTR
/// 19980623, rules-qa 90.7).
pub static TEREZA_ROSTAS: VampireDef = VampireDef {
    name: "Tereza Rostas",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Seat,
                filter: &[R::NotSelf, R::TargetSeatHasEdgeAsDeclared],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::GainEdge,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Tiberius is ready during your unlock phase, you may look
/// at the top card in your prey's library." Once in the phase (rules-qa
/// 6.6), ready as he uses it; the prey read then; not offered with the
/// prey's library empty (rules-qa 122.139).
pub static TIBERIUS: VampireDef = VampireDef {
    name: "Tiberius, The Scandalmonger",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::LookedLibraryNotEmpty(LibraryOf::Prey)],
        &[Effect::LookAtLibraryTop {
            of: LibraryOf::Prey,
            n: 1,
        }],
    )],
    ..VAMP
};

/// "Camarilla primogen: Tura gets +1 intercept when attempting to block
/// other Brujah." The acting minion's clan, read live (Richard Tauber's).
pub static TURA_VAUGHN: VampireDef = VampireDef {
    name: "Tura Vaughn",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Brujah")])],
    ..VAMP
};

/// "Camarilla: While Tusk is ready, you may look at the top card in your
/// library." His controller's view keeps the library's top on top
/// (`GameState::library_top_seen_by`), Grendel's crypt look's twin; not in
/// torpor. Merged: `TUSK_MERGED`.
pub static TUSK: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    printed: &[own(Stat::SeesOwnLibraryTop, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// Merged Tusk (rulebook "Advanced"): the base card's look at the library
/// top while ready, the advanced card's burn of the top card for stealth.
pub static TUSK_MERGED: VampireDef = VampireDef {
    name: "Tusk, The Talebearer",
    adv: true,
    printed: TUSK.printed,
    abilities: TUSK_ADV.abilities,
    ..VAMP
};

/// "Camarilla Tremere Justicar: If Ulugh is ready during your discard
/// phase, you get an additional discard phase action." Read as the phase
/// begins (Sreelekha's, rules-qa 62.15).
pub static ULUGH_BEG: VampireDef = VampireDef {
    name: "Ulugh Beg, The Watcher",
    printed: &[own(Stat::DiscardPhaseActions, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla: If your prey has more pool than you do at the beginning of
/// your unlock phase, he or she takes control of Uriah during your unlock
/// phase." Compared as the phase begins, once he has unlocked, before any
/// unlock-phase effect; for good, his cards with him; in torpor too,
/// staying there (RTR 19941109, LSJ 20011022).
pub static URIAH_WINTER: VampireDef = VampireDef {
    name: "Uriah Winter",
    printed: &[own(
        Stat::DefectsToRicherPrey,
        1,
        &[R::ControllersPreyHasMorePool],
    )],
    ..VAMP
};

/// Valerius Maior's strike: a strike card played by a mode requiring Blood
/// Sorcery (Ardan Lane's reading; a weapon's or a hand strike requires
/// none).
const VALERIUS_MAIOR_STRIKE: Printed = own(
    Stat::StrikeGrantsLikeStrike,
    1,
    &[R::PlayedRequiresDiscipline("tha"), R::PlayedInStrikeMode],
);

/// "Camarilla. Red List: If Valerius strikes with a strike that requires
/// Blood Sorcery [tha], he gains an optional additional strike (limited),
/// only usable to strike with a strike that requires Blood Sorcery.
/// Infernal." After the strike, dodged or not (AK-47's), if no limited
/// additional strike was gained this round; Red List and infernal
/// generated. Merged: `VALERIUS_MAIOR_MERGED`.
pub static VALERIUS_MAIOR: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    printed: &[VALERIUS_MAIOR_STRIKE],
    ..VAMP
};

const VALERIUS_MAIOR_BAR: Rider = Rider {
    hook: Hook::HostAttemptsBlock,
    scope: RiderScope::Every,
    requires: &[],
    effects: &[
        Effect::ActingNoModifiersRequiring(&["chi", "obf"]),
        Effect::ActingNoCombatCardsRequiring(&["chi", "obf"]),
    ],
};

/// "Advanced, Sabbat. Red List: If Valerius attempts to block, the acting
/// minion cannot play action modifier or combat cards that require
/// Chimerstry [chi] or Obfuscate [obf]. Infernal. [MERGED] Independent:
/// Valerius becomes non-infernal and non-Red List as he merges. While
/// merged, his capacity is reduced by 2." From the attempt, failed or not,
/// to the action's end (LSJ 20050607-1, LSJ 20080818; Arnulf's), by the
/// mode played; unmerged, the [MERGED] text does nothing.
pub static VALERIUS_MAIOR_ADV: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    adv: true,
    riders: &[VALERIUS_MAIOR_BAR],
    ..VAMP
};

/// Merged Valerius Maior: the base card's Blood Sorcery strike, the
/// advanced card's block bar; Independent (generated `merged_sect`),
/// neither infernal nor Red List, capacity 7 - 2, the excess draining.
pub static VALERIUS_MAIOR_MERGED: VampireDef = VampireDef {
    name: "Valerius Maior, Hell's Fool",
    adv: true,
    printed: &[VALERIUS_MAIOR_STRIKE, own(Stat::Capacity, -2, &[])],
    riders: &[VALERIUS_MAIOR_BAR],
    merged_loses: MergedLoses {
        infernal: true,
        red_list: true,
    },
    ..VAMP
};

/// "Independent: Ministries get -1 strength in combat with Vardar. Blood
/// cursed." The opposing minion's clan, read live; blood cursed generated.
pub static VARDAR_VARDARIAN: VampireDef = VampireDef {
    name: "Vardar Vardarian",
    printed: &[Printed {
        stat: Stat::Strength,
        n: -1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ministry")],
    }],
    ..VAMP
};

/// "Camarilla primogen: Wynn may enter combat with a vampire controlled by
/// your predator or prey as a +1 stealth Ⓓ action." A ready vampire
/// (rules-qa 17.3).
pub static WYNN: VampireDef = VampireDef {
    name: "Wynn",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::ControlledByPredatorOrPrey,
                R::ActorReady,
                R::TargetVampire,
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

/// "Camarilla: +1 strength." Merged: `ZACK_NORTH_MERGED`.
pub static ZACK_NORTH: VampireDef = VampireDef {
    name: "Zack North",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Merged Zack North: the base card's +1 strength and the advanced card's
/// "[MERGED] Once each round of combat, Zack can burn 1 blood to make the
/// damage from his hand strikes aggravated that round." (Crossbreaker's;
/// RTR 19960112); Anarch, the advanced card's sect (ANK 20180524).
pub static ZACK_NORTH_MERGED: VampireDef = VampireDef {
    name: "Zack North",
    adv: true,
    printed: ZACK_NORTH.printed,
    abilities: CROSSBREAKER.abilities,
    ..VAMP
};

/// "Sabbat: While Tariq is controlled, he gets -4 capacity. He can strike,
/// ranged: steal 1 blood or life (becoming blood). Black Hand. Red List.
/// [MERGED] Independent: Tariq's capacity is not reduced by his card
/// text." (Advanced.) In play, his capacity 3, the excess drained as he
/// enters (ANK 20190522); 7 uncontrolled. Black Hand and Red List
/// generated. Merged: `TARIQ_MERGED`.
pub static TARIQ_THE_SILENT_ADV: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    adv: true,
    printed: &[own(Stat::Capacity, -4, &[])],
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

/// "+1 stealth during actions directed at a Methuselah (or a card they
/// control) controlling a ready bishop."
const SELA_STEALTH: Printed = own(
    Stat::Stealth,
    1,
    &[R::TargetSeatControlsReadyTitled(&[TitleClass::Bishop])],
);

/// "Sabbat Archbishop of Rome: Sela gets +1 stealth during actions directed
/// at a Methuselah (or a card they control) controlling a ready bishop."
/// Any of the action's targets (PIB 20150526, rules-qa 84.14); a bishop,
/// not an archbishop; read live. Merged: `SELA_MERGED`.
pub static SELA_ADV: VampireDef = VampireDef {
    name: "Sela",
    adv: true,
    printed: &[SELA_STEALTH],
    ..VAMP
};

/// "Camarilla: Sigrid gets +1 bleed when bleeding a Methuselah who controls
/// a ready Nosferatu."
pub static SIGRID_BEKKER: VampireDef = VampireDef {
    name: "Sigrid Bekker",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Nosferatu"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat. Black Hand: You may burn the Edge to give any Black Hand
/// vampire an optional manuever." Its controller holding the Edge (PIB
/// 20130306); any Methuselah's Black Hand vampire in a combat (D11), Soldat
/// in it or not, from torpor too (D25); the maneuver for any round of that
/// combat. Black Hand generated.
pub static SOLDAT: VampireDef = VampireDef {
    name: "Soldat",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetCombatant, R::TargetVampire, R::TargetBlackHand],
        ),
        ..mode_of(
            &[Window::CombatBeforeRange, Window::CombatDetermineRange],
            Actor::HostAnyCombat,
            &[R::HasEdge],
            &[Effect::BurnEdge, Effect::TargetCombatManeuver],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Athens: Once each turn, Spiridonas can burn X+2
/// blood to get +X bleed for the current action." His own bleed, after the
/// block attempts too (SFC 19960819), before resolution (Francisco Domingo
/// de Polonia's); once in each player's turn (ANK 20180719-4); X from 0.
pub static SPIRIDONAS: VampireDef = VampireDef {
    name: "Spiridonas",
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(2)],
            &[
                Effect::ActorBurnsBloodXPlus(2),
                Effect::BleedModX { limited: false },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: If Jolán performs a successful recruit or employ action,
/// she can unlock during the next discard phase." That turn's (Antonio
/// Delgado's, rules-qa 69.9), once, while locked (48.7); her own action, a
/// fizzled one counting (56.1).
pub static SZECHENYI_JOLAN: VampireDef = VampireDef {
    name: "Szechenyi Jolán, Mother of Horrors",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::ActorHiredByActionThisTurn],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat: Sébastien gets +1 stealth on recruit and employ actions.
/// [MERGED] He can steal an ally or retainer as a +1 stealth Ⓓ action."
/// Unmerged, the stealth only.
pub static SEBASTIEN_GOULET_ADV: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    adv: true,
    printed: &[SEBASTIEN_HIRE_STEALTH],
    ..VAMP
};

/// Merged: both cards' text (rulebook "Advanced"). The steal of another
/// Methuselah's ally or retainer (90.4), its requirements ignored (TOM
/// 19960226-1), Xipe Totec's two modes.
pub static SEBASTIEN_GOULET_MERGED: VampireDef = VampireDef {
    name: "Sébastien Goulet",
    adv: true,
    printed: &[SEBASTIEN_COST_OFF, SEBASTIEN_HIRE_STEALTH],
    abilities: &[
        SEBASTIEN_BLEED,
        printed_action(
            target(TargetKind::Minion, &[R::NotControlled, R::TargetAlly]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetAlly,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetCard,
            ],
        ),
    ],
    ..VAMP
};

const SEBASTIEN_HIRE_STEALTH: Printed = own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]);

/// "Sabbat. Black Hand Seraph: Teresita gets +1 intercept against Camarilla
/// vampires." The acting vampire's sect read live (ANK 20190416). Black
/// Hand and Seraph generated.
pub static TERESITA: VampireDef = VampireDef {
    name: "Teresita, The Godmother",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Sabbat: Terrell can steal 1 blood from a younger vampire as a +1
/// stealth Ⓓ action." Apolonia Czarnecki's, at +1 stealth: any younger
/// vampire, in torpor or empty too (17.4), undirected on his own (D12).
pub static TERRELL_HARDING: VampireDef = VampireDef {
    name: "Terrell Harding",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodFromTarget(1),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If Vasilis is ready, all Giovanni get +1 bleed when bleeding
/// a Methuselah who controls a ready Brujah." Any Methuselah's Giovanni
/// (D11), the bleed's target as it resolves (D13).
pub static VASILIS: VampireDef = VampireDef {
    name: "Vasilis, The Traitor of Don Cruez",
    printed: &[
        own(
            Stat::Bleed,
            1,
            &[
                R::ThisVampireReady,
                R::ActorClan("Giovanni"),
                R::TargetSeatControlsReadyClan {
                    clans: &["Brujah"],
                    not: false,
                },
            ],
        ),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorClan("Giovanni"),
                R::TargetSeatControlsReadyClan {
                    clans: &["Brujah"],
                    not: false,
                },
            ],
        },
    ],
    ..VAMP
};

/// "Camarilla: During your master phase, you may burn the Edge to gain 2
/// pool if Victoria is ready." Once in it, the Edge controlled (PIB
/// 20130306), locked or not (D28); no master phase action (D9).
pub static VICTORIA: VampireDef = VampireDef {
    name: "Victoria",
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::HasEdge],
        &[Effect::BurnEdge, Effect::GainPool(2)],
    )],
    ..VAMP
};

/// "Sabbat bishop: Virgil can steal a retainer as a Ⓓ action. He can steal
/// all of the life from a retainer attached to him as a +1 stealth action."
/// Another Methuselah's retainer (90.4), requirements ignored (TOM
/// 19960226-1); his own retainer's life, undirected, the retainer burned;
/// the two actions not cross-restrictive (LSJ 20100909).
pub static VIRGIL: VampireDef = VampireDef {
    name: "Virgil",
    abilities: &[
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::NotHost,
                    R::NotControlled,
                    R::ActorMayHoldTarget,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::StealTargetCard,
            ],
        ),
        printed_action(
            target(
                TargetKind::Card,
                &[
                    R::TargetCard(CardFilter::Type(CardType::Retainer)),
                    R::TargetOnActor,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::StealTargetRetainerLife,
            ],
        ),
    ],
    ..VAMP
};

/// "Camarilla Prince of Frankfurt: Volker cannot attempt to block
/// primogen." The acting vampire's effective title, read live (Mel's).
pub static VOLKER: VampireDef = VampireDef {
    name: "Volker, The Puppet Prince",
    printed: &[own(
        Stat::CannotBlock,
        1,
        &[R::OpponentTitleIn(&[TitleClass::Primogen])],
    )],
    ..VAMP
};

/// "Camarilla: Once each combat, Watenda can cancel the effect of a combat
/// card the opposing minion plays by burning an amount of blood equal to
/// the blood or pool cost of the card. If the card is a strike card, the
/// opposing minion chooses a new strike." The cost as that minion pays it,
/// modifications in (LSJ 20091124), pool in blood (LSJ 20071015-2); the
/// canceled card's own cost still paid; in his own combat only (ANK
/// 20221021), going to torpor too (LSJ 20021007); Asguresh's shape.
pub static WATENDA: VampireDef = VampireDef {
    name: "Watenda",
    abilities: &[ModeDef {
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[R::PlayedCombatByOpponent, R::HostBloodAtLeastPlayedCost],
            &[
                Effect::HostBurnBloodPlayedCost,
                Effect::CancelPlayed { refund: false },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Berlin: If Wilhelm's title is contested, the cost of
/// contesting is increased by 1 blood for the other vampire(s)." Each rival,
/// any Methuselah's, his own controller's too (rules-qa 3.1); from torpor
/// too (LSJ 20011022); title generated.
pub static WILHELM_WALDBURG: VampireDef = VampireDef {
    name: "Wilhelm Waldburg",
    printed: &[own(Stat::TitleRivalsContestToll, 1, &[])],
    ..VAMP
};

/// "Sabbat: Black Hand. Seraph. +1 bleed." Black Hand and Seraph
/// generated.
pub static YAZID_TAMARI: VampireDef = VampireDef {
    name: "Yazid Tamari",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// Merged Yazid Tamari (rulebook "Advanced"): the base card's +1 bleed, the
/// advanced card's +1 stealth on directed actions; Anarch (its [MERGED]
/// clause), Black Hand and Seraph (ANK 20180524).
pub static YAZID_TAMARI_MERGED: VampireDef = VampireDef {
    name: "Yazid Tamari",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, 1, &[R::ActionDirected]),
    ],
    ..VAMP
};

/// "Sabbat: Yitzak may lock a younger vampire as a Ⓓ action. If successful,
/// that vampire does not unlock as normal during his or her next unlock
/// phase." Any Methuselah's, torpid too (no "ready": Falhu, rules-qa
/// 124.81), a locked one a legal no-op lock that still skips (57.10);
/// younger read live (D30).
pub static YITZAK: VampireDef = VampireDef {
    name: "Yitzak",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::LockTargetsSkipUnlock,
        ],
    )],
    ..VAMP
};

const YONG_SUN_ASH_BLEED: Printed = Printed {
    stat: Stat::Bleed,
    n: 1,
    to: PrintedTo::Itself,
    per: Per::VampiresInTargetAsh,
    requires: &[],
};

/// "Advanced, Sabbat cardinal: Yong-Sun gets +X bleed, where X is the number
/// of vampires in the target Methuselah's ash heap." Crypt vampire cards,
/// each copy, imbued not, read live: a redirected bleed counts its new
/// target's; title generated.
pub static YONG_SUN_ADV: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    adv: true,
    printed: &[YONG_SUN_ASH_BLEED],
    ..VAMP
};

/// Merged Yong-Sun (rulebook "Advanced"): the base card's crypt burn, the
/// advanced card's ash bleed.
pub static YONG_SUN_MERGED: VampireDef = VampireDef {
    name: "Yong-Sun, Harmonist",
    adv: true,
    printed: &[YONG_SUN_ASH_BLEED],
    abilities: &[YONG_SUN_CRYPT_BURN],
    ..VAMP
};

/// "Independent. 2 votes (titled): You can burn 1 pool as you play an
/// out-of-turn master card to get +1 master phase action at the start of
/// your next master phase. Synesios cannot use cards requiring Celerity
/// [cel]. Scarce." Announced with the card, paid with its cost; a card
/// canceled as played buys nothing (rules-qa 127.206); never a second
/// out-of-turn master before that phase (ANK 20191004); a card's other
/// mode playable (LSJ 20050322-2). Title and scarce generated.
pub static SYNESIOS: VampireDef = VampireDef {
    name: "Synesios",
    printed: &[
        own(Stat::PoolForNextMasterAction, 1, &[]),
        own(Stat::CannotPlay, 1, &[R::PlayedRequiresDiscipline("cel")]),
    ],
    ..VAMP
};

const TARIQ_RUSH: ModeDef = enter_combat(&[R::NotControlled, R::ActorReady, R::TargetVampire]);

/// "Independent: While Tariq is controlled, he gets -4 capacity. He can
/// enter combat with a vampire as a Ⓓ action. Blood hunts cannot be called
/// on him." His capacity drained as he is controlled, before a merge (ANK
/// 20190522). Merged: `TARIQ_MERGED`.
pub static TARIQ_THE_SILENT: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    printed: &[own(Stat::Capacity, -4, &[]), own(Stat::NoBloodHunt, 1, &[])],
    abilities: &[TARIQ_RUSH],
    ..VAMP
};

/// Merged Tariq (rulebook "Advanced"): the base card's rush and blood hunt
/// bar, the advanced card's strike; "[MERGED] Independent: Tariq's capacity
/// is not reduced by his card text" (the sect generated).
pub static TARIQ_MERGED: VampireDef = VampireDef {
    name: "Tariq, The Silent",
    adv: true,
    printed: &[own(Stat::NoBloodHunt, 1, &[])],
    abilities: &[TARIQ_RUSH, TARIQ_THE_SILENT_ADV.abilities[0]],
    ..VAMP
};

const TEGYRIUS_ALLEGIANCE: ModeDef = mode_of(
    &[Window::ActionDeclare],
    Actor::AnyMethuselahsMinion,
    &[R::HostReady, R::ActorVampire, R::ActorClan("Banu Haqim")],
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::AddStealth(1),
        Effect::ActorCounter(MinionCounter::Allegiance),
    ],
);

/// "Camarilla: If Tegyrius is ready, any Banu Haqim can put 1 allegiance
/// counter on themselves as a +1 stealth action. Any Banu Haqim with any
/// allegiance counters is considered Camarilla. Blood cursed. +1
/// strength." Any Methuselah's Banu Haqim, the action requiring the clan
/// (LSJ 20080604); the counters at work after he leaves (LSJ 20010616) and
/// through a change of sect (ANK 20180626-2), the latest sect override
/// governing (rules-qa 111.54). Blood cursed generated. Merged:
/// `TEGYRIUS_G2_MERGED`.
pub static TEGYRIUS_G2: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    group: Some(2),
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[TEGYRIUS_ALLEGIANCE],
    ..VAMP
};

/// Merged Tegyrius G2 (rulebook "Advanced"): the base card's grant and +1
/// strength, the advanced card's polling votes; the [MERGED] Justicar title
/// generated.
pub static TEGYRIUS_G2_MERGED: VampireDef = VampireDef {
    name: "Tegyrius, Vizier",
    adv: true,
    group: Some(2),
    printed: TEGYRIUS_G2.printed,
    abilities: &[TEGYRIUS_ALLEGIANCE, TEGYRIUS_ADV.abilities[0]],
    ..VAMP
};

/// "Sabbat: Theron can put 1 derangement counter on a vampire as a Ⓓ
/// action. If the number of derangement counters equals or exceeds the
/// vampire's capacity, that vampire is considered to be Malkavian
/// antitribu." Any Methuselah's vampire, torpid too; the capacity read live
/// (LSJ 20060209, PIB 20110918; `GameState::settle_counter_clans`), the
/// counters at work after he leaves (LSJ 20060209); a card's clan governs
/// (rules-qa 127.211); the clan only, not the sect.
pub static THERON: VampireDef = VampireDef {
    name: "Theron",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetCounter(MinionCounter::Derangement),
        ],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): Damage from Thetmes's hand strikes is
/// aggravated. Blood cursed." Title and curse generated.
pub static THETMES: VampireDef = VampireDef {
    name: "Thetmes, Caliph of Alamut",
    printed: &[own(Stat::AggravatedHandStrikes, 1, &[])],
    ..VAMP
};

/// "Sabbat: Thomas may search your library for a melee weapon and move it
/// to your hand as a +1 stealth action. Discard down to your hand size and
/// shuffle your library afterward." Cristos Mantigo's: not revealed, may
/// find nothing (rules-qa 111.44).
pub static THOMAS_STEED: VampireDef = VampireDef {
    name: "Thomas Steed, The Angry",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::MeleeWeapon,
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla Tremere Slave: Ublo-Satha may prevent 1 damage each combat.
/// Brujah get +1 bleed when bleeding Ublo-Satha's controller. Flight
/// [FLIGHT]." Lizette's prevention, once over the combat (rules-qa 14.2);
/// any Methuselah's Brujah, read against the bleed's target as it resolves,
/// from torpor too (Sir Ralph's). Slave, Flight generated.
pub static UBLO_SATHA: VampireDef = VampireDef {
    name: "Ublo-Satha",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::ActorClan("Brujah"), R::TargetIsSourceController],
    }],
    abilities: &[
        SLAVE_FIGHTS,
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::DamagePending],
            Limit::PerCombat,
            &[Effect::Prevent(1)],
        ),
    ],
    ..VAMP
};

/// "Sabbat bishop: If a minion opposing Unre in combat is burned, put a trap
/// counter on her. Unre gets +1 intercept for each trap counter she has. +1
/// bleed." Burned, not sent to torpor nor the burn replaced; she gone in
/// the same event too (advanced rules §6.4.4). Bishop generated.
pub static UNRE: VampireDef = VampireDef {
    name: "Unre, Keeper of Golgotha",
    printed: &[
        Printed {
            stat: Stat::Intercept,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::Counters(MinionCounter::Trap),
            requires: &[],
        },
        own(Stat::Bleed, 1, &[]),
    ],
    riders: &[Rider {
        hook: Hook::CombatOpponentBurned,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HostCounter(MinionCounter::Trap)],
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): If Ur-Shulgi is ready during your unlock
/// phase, you can search your library for a card named Tajdid, reveal it,
/// and move it to your hand. Blood cursed. +1 bleed." Once in the phase
/// (D7), ready only, not with an empty library (rules-qa 122.213), may
/// find nothing. Title and curse generated.
pub static UR_SHULGI: VampireDef = VampireDef {
    name: "Ur-Shulgi, The Shepherd",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady, R::LibraryAtLeast(1)],
        &[Effect::SearchLibraryToHand {
            filter: CardFilter::Named("Tajdid"),
            shown: true,
        }],
    )],
    ..VAMP
};

/// "Independent: Vaclav gets +1 intercept against Gangrel." Adri's: the
/// acting minion's clan, read live; not Gangrel antitribu.
pub static VACLAV_PETALENGRO: VampireDef = VampireDef {
    name: "Vaclav Petalengro",
    printed: &[own(Stat::Intercept, 1, &[R::OpponentClan("Gangrel")])],
    ..VAMP
};

/// "Sabbat: Wolf gets 1 optional press per combat, only usable to continue
/// combat, when in combat with a Tremere." Once over the combat (D32), the
/// opponent's clan read live; not a Tremere antitribu.
pub static WOLF_VALENTINE: VampireDef = VampireDef {
    name: "Wolf Valentine",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::Host,
        &[R::NoContinuePress, R::OpponentClan("Tremere")],
        Limit::PerCombat,
        &[Effect::Press],
    )],
    ..VAMP
};

/// "Independent: If Yusuf performs a successful action to equip with an
/// equipment requiring an Banu Haqim, he can unlock during the discard
/// phase. Blood cursed." Szechenyi Jolán's: that turn's discard phase,
/// once, while locked; a fizzled action counting (ANK 20220218); the
/// equipment printing the clan requirement.
pub static YUSUF: VampireDef = VampireDef {
    name: "Yusuf, Scribe of Alamut",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[
            R::HostLocked,
            R::ActorEquippedByActionThisTurn(CardFilter::Clan("Banu Haqim")),
        ],
        &[Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Independent: Zahir can search your library for a contract card, reveal
/// it, and move it to your hand as a +1 stealth action (shuffle and discard
/// down afterward). Blood cursed." Dominica's: the Contract-labelled cards.
pub static ZAHIR: VampireDef = VampireDef {
    name: "Zahir, Hand of the Silsila",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::HasLabel(Label::Contract),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

/// "Camarilla: Blood hunts cannot be called on Samat." Any blood hunt
/// referendum (rules-qa 64.1, 116.88); not the Blood Hunt card (126.135);
/// "Archon" his name only.
pub static SAMAT_RAMAL_RA: VampireDef = VampireDef {
    name: "Samat Ramal-Ra, Archon",
    printed: &[own(Stat::NoBloodHunt, 1, &[])],
    ..VAMP
};

/// "Independent: Once each turn, you can gain 1 pool after Saqqaf performs
/// a successful action requiring Serpentis [ser]." Maureen's shape: a
/// fizzle counts (ANK 20220218), once in each Methuselah's turn (ANK
/// 20180719-4), "requiring Serpentis" as Amenophobis reads it (125.22).
pub static SAQQAF: VampireDef = VampireDef {
    name: "Saqqaf, Keeper of the Grand Temple of Set",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionSuccessful,
                R::ActionRequiresDiscipline("ser"),
            ],
            &[Effect::GainPool(1)],
        )
    }],
    ..VAMP
};

/// "Independent: After Sargon performs a successful action, you gain the
/// Edge. Infernal. +1 strength." The gain made optional (2023-03-06 Baali
/// and Daughters POD, Black Chantry: "Sargon: Gaining the Edge is now
/// optional."; KRCG's text predates it). After resolution, a political
/// action's after its referendum (LSJ 20011222, ANK 20221028-2); a fizzle
/// too (ANK 20220218). Infernal generated.
pub static SARGON: VampireDef = VampireDef {
    name: "Sargon",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::ActionSuccessful],
            &[Effect::GainEdgeAsPlayed],
        )
    }],
    ..VAMP
};

const SARRASINE_EDGE_MPA: ModeDef = mode_of(
    &[Window::MasterPhase],
    Actor::Host,
    &[R::HostReady, R::HasEdge],
    &[Effect::BurnEdge, Effect::GainMasterPhaseAction],
);

/// "Independent: If Sarrasine is ready during your master phase, you can
/// burn the Edge to get +1 master phase action." Isanwayen's shape, once
/// each master phase (rules-qa 6.6). Merged: `SARRASINE_MERGED`.
pub static SARRASINE: VampireDef = VampireDef {
    name: "Sarrasine",
    abilities: &[SARRASINE_EDGE_MPA],
    ..VAMP
};

/// Merged Sarrasine (rulebook "Advanced"): the base card's Edge for a
/// master phase action, the advanced card's "[MERGED] If Sarrasine is
/// ready during your unlock phase, you can put 1 corruption counter on a
/// minion controlled by your prey." Once each unlock phase, any minion of
/// the prey, no steal following (ANK 20200925, ANK 20211105); Camarilla,
/// an anarch token burned (ANK 20180524).
pub static SARRASINE_MERGED: VampireDef = VampireDef {
    name: "Sarrasine",
    adv: true,
    abilities: &[
        SARRASINE_EDGE_MPA,
        ModeDef {
            target: target(TargetKind::Minion, &[R::ControlledByPrey]),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostReady],
                &[Effect::CorruptTargetMinion],
            )
        },
    ],
    ..VAMP
};

/// "Camarilla Tremere Slave: Flight [FLIGHT]." Rusticus's: the slave's
/// fight for its Tremere master (rules-qa 113.2); Flight generated.
pub static SAXUM: VampireDef = VampireDef {
    name: "Saxum, Master of Slaves",
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Sabbat: +1 bleed. Sterile." Sterile generated.
pub static THE_SIAMESE: VampireDef = VampireDef {
    name: "Siamese, The",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Independent: Silvia gets 1 optional press each combat. +1 strength."
pub static SILVIA_GIOVANNI: VampireDef = VampireDef {
    name: "Silvia Giovanni",
    printed: &[own(Stat::CombatPress, 1, &[]), own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: +1 stealth."
pub static SPIDER_KILLER: VampireDef = VampireDef {
    name: "Spider-Killer",
    printed: &[own(Stat::Stealth, 1, &[])],
    ..VAMP
};

/// "Independent: During the polling step of a political action, Stefano
/// can burn 1 blood to get +1 vote." Danielle Diron's on political
/// referendums only: once a referendum, locked too (ANK 20220705); never
/// on an automatic pass (PIB 20150105).
pub static STEFANO_GIOVANNI: VampireDef = VampireDef {
    name: "Stefano Giovanni",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::AddVotes(1)],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): You can gain 1 pool after resolution of
/// any successful action to recruit a mummy ally. During your unlock
/// phase, you can move 1 blood between Sutekh and another Ministry you
/// control. +1 bleed." Any Methuselah's recruit, a fizzle too (ANK
/// 20220218), once each action (Amenophobis's, rules-qa 111.43); one move
/// each unlock phase, either way (Sri Sansa's, 41.8), in torpor too,
/// excess blood draining (125.185); title generated (LSJ 20010714).
pub static SUTEKH: VampireDef = VampireDef {
    name: "Sutekh, The Dark God",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        ability(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActionSuccessful, R::RecruitingSubtype(&[Label::Mummy])],
            Limit::PerAction,
            &[Effect::GainPool(1)],
        ),
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::NotHost,
                    R::TargetVampire,
                    R::TargetClan("Ministry"),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::Controlled,
                    R::NotHost,
                    R::TargetVampire,
                    R::TargetClan("Ministry"),
                    R::BloodAtLeast(1),
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[],
                &[Effect::TargetBloodToHost(1)],
            )
        },
    ],
    ..VAMP
};

/// "Sabbat Archbishop of Philadelphia: Salinger can enter combat with a
/// Lasombra or Tzimisce as a Ⓓ action. +1 bleed." Anka's, either clan.
/// Archbishop generated.
pub static SALINGER: VampireDef = VampireDef {
    name: "Salinger",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::AnyOf(&[&[R::TargetClan("Lasombra")], &[R::TargetClan("Tzimisce")]]),
    ])],
    ..VAMP
};

/// "Sabbat bishop: Damage from Samantha's hand strikes is aggravated. She
/// gets +1 intercept against Lasombra." The acting minion's clan, read live
/// (Adri's). Bishop generated.
pub static SAMANTHA: VampireDef = VampireDef {
    name: "Samantha",
    printed: &[
        own(Stat::AggravatedHandStrikes, 1, &[]),
        own(Stat::Intercept, 1, &[R::OpponentClan("Lasombra")]),
    ],
    ..VAMP
};

/// "Sabbat: Sarah gets -1 stealth during actions directed at a Methuselah
/// (or a card they control) controlling a ready bishop or archbishop."
/// Sela's reading (rules-qa 84.14, 126.170): any of the action's targets,
/// those two titles only, effective and ready, read live.
pub static SARAH_BRANDO: VampireDef = VampireDef {
    name: "Sarah Brando",
    printed: &[own(
        Stat::Stealth,
        -1,
        &[R::TargetSeatControlsReadyTitled(&[
            TitleClass::Bishop,
            TitleClass::Archbishop,
        ])],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Mexico City: Stravinsky gets an additional +1
/// bleed against a Methuselah who controls a younger ready Tzimisce. +1
/// bleed." Queen Anne's: the bled Methuselah as the bleed resolves
/// (rules-qa 50.3), younger than Stravinsky by capacity, read live.
/// Archbishop generated.
pub static STRAVINSKY: VampireDef = VampireDef {
    name: "Stravinsky",
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(
            Stat::Bleed,
            1,
            &[R::TargetSeatControlsYoungerReadyClan("Tzimisce")],
        ),
    ],
    ..VAMP
};

/// "After Sela becomes an archbishop, each ready bishop controlled by your
/// prey burns 1 blood": as she becomes the effective holder of one, not one
/// already (LSJ 20031117; rules-digest §3.15).
const SELA_ARCHBISHOP: Rider = Rider {
    hook: Hook::HostBecomesTitled(TitleClass::Archbishop),
    scope: RiderScope::Every,
    requires: &[],
    effects: &[Effect::PreyReadyTitledBurnBlood {
        title: TitleClass::Bishop,
        n: 1,
    }],
};

/// "Sabbat bishop: After Sela becomes an archbishop, each ready bishop
/// controlled by your prey burns 1 blood. +1 bleed." Her base card in play
/// merged makes her one, the advanced card in play merged not (LSJ
/// 20031117); her controller's prey as it resolves, the bishop title only,
/// effective and ready (rules-qa 126.170). Merged: `SELA_MERGED`.
pub static SELA: VampireDef = VampireDef {
    name: "Sela",
    printed: RODOLFO.printed,
    riders: &[SELA_ARCHBISHOP],
    ..VAMP
};

/// Merged Sela (rulebook "Advanced"): the base card's +1 bleed and
/// archbishop rider, the advanced card's stealth; Archbishop of Rome, the
/// advanced card's title (ANK 20180524).
pub static SELA_MERGED: VampireDef = VampireDef {
    name: "Sela",
    adv: true,
    printed: &[SELA_STEALTH, own(Stat::Bleed, 1, &[])],
    riders: &[SELA_ARCHBISHOP],
    ..VAMP
};

/// "Sabbat: Talley gets +1 intercept during actions directed at another
/// minion you control." Durok's: any one of the action's targets (RTR
/// 20080808, RTR 20081119), not Talley himself, a torpid one too.
pub static TALLEY: VampireDef = VampireDef {
    name: "Talley, The Hound",
    printed: &[own(Stat::Intercept, 1, &[R::DirectedAtYourOtherMinion])],
    ..VAMP
};

/// "Sabbat: Vasantasena gets +1 stealth during bleed actions directed at a
/// Methuselah controlling no ready titled vampire. +1 bleed." Rain's on her
/// bleeds (rules-qa 122.151).
pub static VASANTASENA: VampireDef = VampireDef {
    name: "Vasantasena",
    printed: &[
        own(
            Stat::Stealth,
            1,
            &[
                R::IsBleed,
                R::TargetSeatControlsNoReadyTitled(&[TitleClass::Any]),
            ],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: If Violet successfully inflicts 2 or more damage with a
/// hand strike to an opposing vampire in combat, that vampire gets -1
/// capacity at the end of combat." One strike's damage left after
/// prevention (rules-qa 116.138), a Bundi's a hand strike (LSJ 20090902);
/// once a combat, as it ends, before a Psyche! combat (LSJ 20020915).
/// Bishop generated.
pub static VIOLET_TREMAIN: VampireDef = VampireDef {
    name: "Violet Tremain",
    printed: &[own(Stat::HandStrikeShrinksCapacity, 2, &[])],
    ..VAMP
};

/// "Sabbat: When you burn the Edge for a vote, you gain an additional
/// vote." Fiorenza Savona's: his controller's, in torpor too (D25).
pub static VINCENT_DAY: VampireDef = VampireDef {
    name: "Vincent Day, Paladin and Paragon",
    printed: &[own(Stat::EdgeVoteBonus, 1, &[])],
    ..VAMP
};
