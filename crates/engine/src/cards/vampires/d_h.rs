//! Vampire definitions: `D`–`H` shard.

use super::*;

/// "Dafina can enter combat with a minion as a Ⓓ action."
pub static DAFINA_HANGANU: VampireDef = VampireDef {
    name: "Dafina Hanganu",
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Daria can lock to give another Nosferatu +1 stealth. Directed actions
/// cost her +1 blood." The stealth: the acting minion's, when needed
/// (rules-qa 3.2), any Methuselah's; the lock cost makes it once per unlock
/// (advanced rules §1.5.4), in torpor too (LSJ 20011022). The blood: the
/// action's cost — with the action's own blood cost, payable as it is
/// announced; paid first as it resolves, unpaid if it is blocked; unpayable
/// by then, the action fizzles (rules-qa 3.6, 42.1, 42.6).
pub static DARIA: VampireDef = VampireDef {
    name: "Daria",
    abilities: &[mode_of(
        &[Window::ActionDuring, Window::ReactionDuringAction],
        Actor::Host,
        &[
            R::HostUnlocked,
            R::OtherActingClan("Nosferatu"),
            R::StealthNeeded,
        ],
        &[Effect::LockActor, Effect::AddStealth(1)],
    )],
    printed: &[own(Stat::ActionCost, 1, &[R::ActionDirected])],
    ..VAMP
};

/// "Darius can steal a non-electronic, non-vehicle, non-weapon equipment
/// as a Ⓓ action." No electronic equipment is in the V5 pool.
pub static DARIUS_SHIRAZI: VampireDef = VampireDef {
    name: "Darius Shirazi",
    abilities: &[steal_equipment(
        &[
            R::TargetCard(CardFilter::EquipmentWithout(&[
                Label::Electronic,
                Label::Vehicle,
                Label::Weapon,
            ])),
            R::NotHost,
            R::NotControlled,
            R::ActorMayHoldTarget,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "In combat, strike cards cost the opposing minion +1 blood or life. +1
/// stealth." A card played in a strike mode (a dodge included) by the
/// minion in combat with her, whether she acts or blocks — never her own;
/// an ally pays in life, its last one too: it burns and the combat ends
/// (rules-qa 41.4, 42.2; ANK 20180928-1). Read live.
pub static DJENEBA: VampireDef = VampireDef {
    name: "Djeneba",
    printed: &[
        Printed {
            stat: Stat::StrikeCardToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Rescuing a vampire from torpor costs Doc Martina -1 blood": the
/// action's cost, whoever pays it (PIB 20110918, LSJ 20020304-2).
pub static DOC_MARTINA: VampireDef = VampireDef {
    name: "Doc Martina",
    printed: &[own(Stat::RescueDiscount, 1, &[])],
    ..VAMP
};

/// "Dominica can search your library for a master archetype card, reveal it
/// and move it to your hand as a +1 stealth action."
pub static DOMINICA: VampireDef = VampireDef {
    name: "Dominica",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::SearchToHand {
                filter: CardFilter::Labeled(CardType::Master, Label::Archetype),
                shown: true,
            },
        ],
    )],
    ..VAMP
};

pub static DOWAGER_THE: VampireDef = VampireDef {
    name: "Dowager, The",
    printed: &[own(Stat::Intercept, 1, &[R::ActionDirected])],
    ..VAMP
};

pub static EGIDIA_ARRU: VampireDef = VampireDef {
    name: "Egidia Arrú",
    printed: &[own(Stat::Strength, 1, &[])],
    // "After a minion in combat with Egidia leaves the ready region, their
    // controller burns 1 pool."
    riders: &[Rider {
        hook: Hook::CombatOpponentLeftReady,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "If you control a locked minion, Elen must bleed with +1 bleed as a Ⓓ
/// action unless she must hunt." Her own action, mandatory while the
/// condition holds; a bleed of another source does not discharge it, and
/// having bled before it attached she is stuck (spec §3.9, ANK 20211009-2).
pub static ELEN_KAMJIAN: VampireDef = VampireDef {
    name: "Elen Kamjian",
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::Host,
        &[R::ControlsLockedMinion],
        &[
            Effect::DeclareAction(ActionKind::Bleed),
            Effect::MandatoryAction,
            bleed(1, false),
        ],
    )],
    ..VAMP
};

/// "As a minion announces an action directed at Evan, flip a coin; if it is
/// tails, the action fails." An action of his controller's own minions is
/// undirected, so it is not flipped (LSJ 20030214-2). Group 6: the group 3
/// card has no text.
pub static EVAN_KLEIN: VampireDef = VampireDef {
    name: "Evan Klein",
    group: Some(6),
    riders: &[Rider {
        hook: Hook::ActionAnnouncedAtTarget,
        scope: RiderScope::Every,
        requires: &[R::ActingOtherController],
        effects: &[Effect::CoinFlipActionFails { toll_pool: 0 }],
    }],
    ..VAMP
};

/// "Minions with any of your corruption counters in combat with Faruq
/// cannot strike: combat ends. +1 strength."
pub static FARUQ_ABD_AL_QADIR: VampireDef = VampireDef {
    name: "Faruq Abd al-Qadir",
    printed: &[
        own(Stat::Strength, 1, &[]),
        Printed {
            stat: Stat::NoCombatEnds,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorCorruptedBySource],
        },
    ],
    ..VAMP
};

pub static FLAVIO_GONCALVES: VampireDef = VampireDef {
    name: "Flávio Gonçalves",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "During an action Gathii performs, you can reveal the top card of your
/// library. If it is a master card, he burns 1 blood; otherwise, he gets +1
/// stealth": once per action (rules-qa 15.1), usable before stealth is
/// needed, the stealth then not gained (ANK 20231031).
pub static GATHII: VampireDef = VampireDef {
    name: "Gathii",
    abilities: &[ModeDef {
        waives_needed: true,
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing],
            &[Effect::RevealTopCard {
                burn: 1,
                stealth: 1,
            }],
        )
    }],
    ..VAMP
};

/// "If Aemilius is ready during your unlock phase, your prey chooses a ready
/// minion they control; the chosen minion takes 1 unpreventable damage": a
/// mandatory unlock-phase effect his controller orders among theirs
/// (rules-qa 7.8), his readiness read then too; the minion chosen as it
/// resolves (rules-qa 41.11).
pub static GNAEUS_AEMILIUS_AUGUSTINUS: VampireDef = VampireDef {
    name: "Gnaeus Aemilius Augustinus",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::PreyChoosesMinionDamaged(1)],
    }],
    ..VAMP
};

/// "The Guardian cannot perform directed actions unless you control a ready
/// unique older Nosferatu. The Guardian can lock after resolution of a
/// successful bleed against you to enter combat with the acting minion."
/// The acting minion acts first in that combat (ANK 20221102); it returns
/// to the after-resolution window. A created vampire is not unique
/// (rules-qa 41.5).
pub static GUARDIAN_THE: VampireDef = VampireDef {
    name: "Guardian, The",
    printed: &[own(
        Stat::NoDirectedActions,
        1,
        &[R::ControlsNoReadyOlderOfClan("Nosferatu")],
    )],
    abilities: &[mode_of(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[
            R::HostReady,
            R::HostUnlocked,
            R::IsBleed,
            R::DirectedAtYou,
            R::BleedSuccessful,
        ],
        &[Effect::LockActor, Effect::EnterCombatWithActing],
    )],
    ..VAMP
};

pub static GWENLLIAN_ARWYN: VampireDef = VampireDef {
    name: "Gwenllian Arwyn",
    printed: &[own(Stat::Strength, 1, &[])],
    // The vampire attempting to block her action, for the rest of the
    // action, stealth needed or not (a reduction: LSJ 20020612); once per
    // action (rules-qa 15.2).
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionBlockAttempt],
            Actor::Host,
            &[R::ActorActing, R::AttemptingVampire, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(-1)],
        )
    }],
    ..VAMP
};

pub static HAFTHOR_THORSTEINSSON: VampireDef = VampireDef {
    name: "Hafthor Thorsteinsson",
    printed: &[own(Stat::Intercept, 1, &[])],
    ..VAMP
};

/// An ally requiring Hecata, or printing Oblivion [obl] (Hel-Blá).
const HECATA_OR_OBLIVION: &[CardFilter] =
    &[CardFilter::Clan("Hecata"), CardFilter::Discipline("obl")];

/// "Hel-Blá can move an ally requiring Hecata or Oblivion [obl] from your
/// ash heap to your ready region, locked with life equal to its starting
/// life as a +1 stealth action that costs 1 blood." Put in play, not
/// recruited: no requirement, X = 0, its inferior version, able to act this
/// turn once unlocked (LSJ 20100204, 20040518-2, 20100302-1; RBK
/// recruit-ally). Offered while the ash heap holds one; named as the
/// action is declared, gone by resolution: no effect (rules-qa 41.6).
pub static HEL_BLA: VampireDef = VampireDef {
    name: "Hel-Blá",
    abilities: &[ModeDef {
        requires: &[R::AshHasAlly(HECATA_OR_OBLIVION)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::AllyFromAshLocked(HECATA_OR_OBLIVION),
            ],
        )
    }],
    ..VAMP
};

pub static HESHA_RUHADZE: VampireDef = VampireDef {
    name: "Hesha Ruhadze",
    group: Some(6),
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Itself,
        per: Per::UniqueEquipmentOn,
        requires: &[],
    }],
    ..VAMP
};

/// "Anarch Baron of Miami: During your influence phase, Gilbert can burn 1
/// blood to reveal and remove the top card of your crypt from the game. If
/// it is a Malkavian, a non-titled vampire you control becomes Anarch."
/// (Group 6, a legacy addition for tournament decks.) Once per influence
/// phase (rules-qa 6.6); from torpor too (LSJ 20011022). The vampire made
/// Anarch is picked as it resolves: any non-titled one, in torpor
/// included, himself excluded by his title. G1 ("Camarilla Prince of
/// Miami.") prints no text.
pub static GILBERT_DUANE: VampireDef = VampireDef {
    name: "Gilbert Duane",
    group: Some(6),
    abilities: &[mode_of(
        &[Window::InfluencePhaseOwn],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        &[
            Effect::HostBurnBlood(1),
            Effect::RemoveCryptTopAnarch("Malkavian"),
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Berlin: Any vampire casting votes or ballots
/// against a referendum called by Hartmut burns 1 blood once results are
/// tallied. You can burn the Edge during your discard phase to gain 1
/// pool." The burn is no cost: a vampire without blood votes against and
/// burns nothing; Hartmut too if he votes against his own; Methuselah
/// ballots cost nothing (rules-qa 49.2). The Edge burn is his controller's,
/// once per discard phase (rules-qa 6.6), from torpor too (advanced rules:
/// printed abilities stay usable in torpor).
pub static HARTMUT_STOVER: VampireDef = VampireDef {
    name: "Hartmut Stover",
    printed: &[own(Stat::AgainstCastersBurnBlood, 1, &[])],
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge],
        &[Effect::BurnEdge, Effect::GainPool(1)],
    )],
    ..VAMP
};

/// "Camarilla Toreador Justicar: During a referendum she calls, Diana can
/// burn 1 blood to cancel a reaction card as it is played (cost is still
/// paid). +1 bleed." The cancel follows the cancel rules: in the as-played
/// window, nothing but wakes (LSJ 20061207); the card is still played (ANK
/// 20190104), replaced normally (LSJ 20080630); a limited effect canceled
/// leaves the limit untouched (LSJ 20030224). Any reaction, in the
/// referendum of her political action (rules-qa 51.8).
pub static DIANA_IADANZA: VampireDef = VampireDef {
    name: "Diana Iadanza",
    printed: &[own(Stat::Bleed, 1, &[])],
    // "During a referendum she calls": once in it (15.2).
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::CardAsPlayed],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::PlayedCardType(CardType::Reaction),
                R::ActorCalledReferendum,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::CancelPlayed { refund: false },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Paris: If François is ready during your unlock
/// phase, he can burn 2 blood to lock a younger vampire. +1 bleed." Once
/// each unlock phase (rules-qa 6.6).
pub static FRANCOIS_VILLON: VampireDef = VampireDef {
    name: "François Villon",
    group: Some(6),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostReady, R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2), Effect::LockTarget],
        )
    }],
    ..VAMP
};

/// "Sabbat Archbishop of Pittsburgh: While you control a ready cardinal,
/// Damian gets +1 bleed."
pub static DAMIAN: VampireDef = VampireDef {
    name: "Damian",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::ControlsReadyTitledOther(&[TitleClass::Cardinal])],
    )],
    ..VAMP
};

/// "Sabbat: While you have 5 or fewer pool, Devorah gets +1 stealth." In
/// torpor too (LSJ 20011022): her leave-torpor action.
pub static DEVORAH: VampireDef = VampireDef {
    name: "Devorah",
    printed: &[own(Stat::Stealth, 1, &[R::PoolAtMost(5)])],
    ..VAMP
};

/// "Sabbat: After Fotini successfully bleeds (for 1 or more), you get +1
/// hand size until your next discard phase." Until it begins (rules-qa
/// 53.4).
pub static FOTINI_KATSIKARIS: VampireDef = VampireDef {
    name: "Fotini Katsikaris",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HandSizeUntilDiscard(1)],
    }],
    ..VAMP
};

/// "Sabbat: After Gostoso successfully bleeds your prey (for 1 or more),
/// he can gain 1 blood." Once, after that bleed (owner, 2026-10-09).
pub static GOSTOSO: VampireDef = VampireDef {
    name: "Gostoso",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::BleedAgainstPrey, R::BleedSuccessful],
            &[Effect::AddHostBlood(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Eulogio can look at and reorder the top 5 cards of your
/// library, and unlock as a +1 stealth action that costs 1 blood." Both at
/// resolution, the blood too: not paid if blocked (rules-qa 55.3).
pub static EULOGIO: VampireDef = VampireDef {
    name: "Eulogio Sánchez de los Reyes",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::PayBlood(1),
            Effect::ReorderTop { n: 5, unlock: true },
        ],
    )],
    ..VAMP
};

/// "Sabbat: Frau Schädel gets +1 stealth during recruit and employ
/// actions."
pub static FRAU_SCHADEL: VampireDef = VampireDef {
    name: "Frau Schädel",
    printed: &[own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy])],
    ..VAMP
};

/// "Sabbat: Once each combat involving another minion you control, if Huldu
/// is ready, she can burn 1 blood to prevent 1 damage to that minion. +1
/// bleed."
pub static HULDU: VampireDef = VampireDef {
    name: "Huldu, The Desecrator",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::ForOwnCombatant,
        &[
            R::HostReady,
            R::HostOutOfCombat,
            R::HostBloodAtLeast(1),
            R::DamagePending,
        ],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Prevent(1)],
    )],
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Anarch: Once each combat, Gabriel can discard a card requiring an Anarch
/// to get +1 strength that combat. -1 stealth."
pub static GABRIEL_TREMBLAY: VampireDef = VampireDef {
    name: "Gabriel Tremblay",
    printed: &[own(Stat::Stealth, -1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::HasLabel(Label::RequiresAnarch),
        }),
        limit: Some(Limit::PerCombat),
        ..mode_of(
            &[Window::CombatUntimed],
            Actor::Host,
            &[],
            &[Effect::StrengthThisCombat(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat. Black Hand. Seraph: Elimelech strikes with first strike. +1
/// bleed. +1 strength." Black Hand and Seraph are generated traits (Tattoo
/// Signal, Corporal Reservoir read them).
pub static ELIMELECH: VampireDef = VampireDef {
    name: "Elimelech the Twice-Damned",
    printed: &[
        own(Stat::FirstStrike, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Anarch: During the polling step of any referendum, Danielle can burn 1
/// blood to get +1 vote. [MERGED] Baron of Berlin." Once a referendum,
/// while locked too (ANK 20220705); not a title. Merged:
/// `DANIELLE_DIRON_MERGED`.
pub static DANIELLE_DIRON: VampireDef = VampireDef {
    name: "Danielle Diron",
    adv: true,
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

static DMITRA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::DistributeBlood {
        points: crate::cards::Points::Fixed(4),
        per_max: 0,
        filter: &[R::TargetVampire, R::ActorReady],
    }],
    effect: RefEffect::BloodToChosenEach,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Camarilla Brujah Justicar: Dmitra can call a referendum to distribute 4
/// blood from the blood bank among one or more ready vampires as a +1
/// stealth political action." The 4 picked as terms (rules-qa 3.5), any
/// Methuselah's ready vampires, one picked again as often as wished; at
/// resolution a vampire no longer ready gets nothing, and blood over
/// capacity is lost.
pub static DMITRA_ILYANOVA: VampireDef = VampireDef {
    name: "Dmitra Ilyanova",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&DMITRA_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: While Gerald has no title, he gets +1 vote for each ready
/// titled vampire controlled by other Methuselahs. +1 stealth." Counted
/// live, again through the polling once he votes (owner, 2026-11-19).
pub static GERALD_WINDHAM: VampireDef = VampireDef {
    name: "Gerald Windham",
    printed: &[
        Printed {
            stat: Stat::Votes,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::ReadyTitledOfOthers,
            requires: &[R::ActorUntitled],
        },
        own(Stat::Stealth, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Fakir can burn 3 blood during the polling step of a
/// political action before votes and ballots are cast to have the
/// referendum fail. He gets 1 optional press each combat. +1 bleed. +1
/// strength."
pub static FAKIR_AL_SIDI: VampireDef = VampireDef {
    name: "Fakir al Sidi",
    printed: &[
        own(Stat::CombatPress, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[ModeDef {
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::PollingStep, R::NoVotesCast, R::HostBloodAtLeast(3)],
            &[Effect::HostBurnBlood(3), Effect::FailReferendum],
        )
    }],
    ..VAMP
};

/// "Independent: Del Georgio can remove two copies of the same card in your
/// prey's ash heap from the game to hunt with +2 hunt as a +1 stealth
/// action." A hunt action; the card named as it is announced, both copies
/// removed as it resolves (its cost, rules-qa 54.4) — fewer by then, it
/// fizzles.
pub static GIOVANNI_DEL_GEORGIO: VampireDef = VampireDef {
    name: "Giovanni del Georgio",
    abilities: &[ModeDef {
        terms: Some(Terms::PreyAshPair),
        limit: Some(Limit::PerTurn),
        requires: &[R::PreyAshHasPair],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::PreyAshPairHunt(2),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Paris: François may steal up to 2 blood from a
/// younger vampire as a +1 stealth Ⓓ action. +1 bleed." (Group 2; the G6
/// card is another text of the same vampire, rules-qa 60.1.) The amount
/// chosen at resolution, among what the target has (owner, rules-qa 62.4),
/// the excess over his capacity draining.
pub static FRANCOIS_VILLON_G2: VampireDef = VampireDef {
    name: "François Villon",
    group: Some(2),
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetVampire, R::Younger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodUpTo(2),
        ],
    )],
    ..VAMP
};

/// "Sabbat: Goratrix can steal 2 blood as a ranged strike. +1 bleed." Blood
/// or life (ANK 20190701): not damage, dodged like any strike.
pub static GORATRIX: VampireDef = VampireDef {
    name: "Goratrix",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[GORATRIX_STEAL],
    ..VAMP
};

const GORATRIX_STEAL: ModeDef = mode_of(
    &[Window::CombatStrikeDeclaration],
    Actor::Host,
    &[],
    &[Effect::Strike(StrikeKind::StealBlood {
        n: 2,
        ranged: true,
    })],
);

/// "Independent: Wraiths (allies and retainers) cost Erebus 1 fewer blood
/// or pool." Off whichever the card costs (as Kuyén).
pub static EREBUS: VampireDef = VampireDef {
    name: "Erebus",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::PlayedCard(CardFilter::HasLabel(Label::Wraith)),
        ],
    )],
    ..VAMP
};

/// "Sabbat: As Erlik enters play, you can distribute up to 5 blood from him
/// to any of your uncontrolled Harbingers of Skulls. +1 bleed. +1 hand
/// size." Before he enters a contest, not after (LSJ 20080526).
pub static ERLIK: VampireDef = VampireDef {
    name: "Erlik",
    printed: &[own(Stat::Bleed, 1, &[]), own(Stat::HandSize, 1, &[])],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::DistributeToUncontrolled {
            n: 5,
            clan: "Harbinger of Skulls",
        }],
    }],
    ..VAMP
};

/// "Independent: Diego can burn a location as a Ⓓ action that costs 2
/// blood." Any location: directed at its controller, undirected at his
/// own.
pub static DIEGO_GIOVANNI: VampireDef = VampireDef {
    name: "Diego Giovanni",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            Some(TargetSpec {
                kind: TargetKind::Card,
                filter: &[R::TargetCard(CardFilter::Location)],
            }),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::BurnTargetCard,
            ],
        )
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Michael cannot strike: combat ends or
/// press to end combat. He gets +1 strength on any round of combat after
/// the first." His title stays with him through a sect change (LSJ
/// 20010714).
pub static DON_MICHAEL_ANTONIO_GIOVANNI: VampireDef = VampireDef {
    name: "Don Michael Antonio Giovanni",
    printed: &[
        own(Stat::NoCombatEnds, 1, &[]),
        own(Stat::NoPressToEnd, 1, &[]),
        own(Stat::Strength, 1, &[R::NotFirstRound]),
    ],
    ..VAMP
};

/// "Independent: During your prey's unlock phase, you can choose a vampire
/// controlled by a Methuselah other than your predator. If the chosen
/// vampire attempts to bleed before your next unlock phase, they move 1
/// blood to Donatello." Each attempt, as it is announced (rules-qa 67.3);
/// in torpor too (no "if ready").
pub static DONATELLO_GIOVANNI: VampireDef = VampireDef {
    name: "Donatello Giovanni",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetVampire, R::TargetNotOfPredator],
        ),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Host,
            &[R::ActiveIsPrey],
            &[Effect::MarkBleedToll],
        )
    }],
    ..VAMP
};

/// "Sabbat. Red List: Enkidu can enter combat with any minion as a Ⓓ
/// action. If Enkidu successfully performs an action to employ a retainer,
/// he unlocks at the end of the turn. He cannot have or use equipment. +2
/// strength." No equip action nor strike to steal equipment (LSJ 20050315,
/// LSJ 20010210); a location in play is no equipment (LSJ 20050315). Red
/// List is the crypt card's trait (rulebook "Traits").
pub static ENKIDU: VampireDef = VampireDef {
    name: "Enkidu, The Noah",
    printed: &[
        own(Stat::Strength, 2, &[]),
        own(Stat::NoEquipment, 1, &[]),
        own(Stat::UnlockAfterEmploy, 1, &[]),
    ],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Camarilla primogen: Once each combat, Eugene can strike: dodge."
pub static EUGENE: VampireDef = VampireDef {
    name: "Eugene",
    abilities: &[DODGE_EACH_COMBAT],
    ..VAMP
};

/// "Camarilla: If Helena is locked and ready, she can burn a blood to be
/// able to attempt to block and/or play reaction cards that require Auspex
/// [aus] as if unlocked for the remainder of the action. +1 bleed." Another
/// Methuselah's action.
pub static HELENA: VampireDef = VampireDef {
    name: "Helena",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction, Window::ActionStealthIntercept],
            Actor::Host,
            &[
                R::HostLocked,
                R::HostReady,
                R::HostBloodAtLeast(1),
                R::ActingOtherController,
            ],
            &[Effect::HostBurnBlood(1), Effect::HostAsIfUnlockedForAuspex],
        )
    }],
    ..VAMP
};

/// "Camarilla: If Eddie successfully hunts, he does not unlock as normal
/// during his next unlock phase."
pub static EDDIE_GAINES: VampireDef = VampireDef {
    name: "Eddie Gaines",
    riders: &[Rider {
        hook: Hook::SuccessfulHunt,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Sabbat. Mexico City Circle: Hermanas are not unique. When moved to the
/// ready region in your influence phase, this vampire burns 2 blood or is
/// burned." Its controller's choice, after the excess drained (LSJ
/// 20051126); a vampire it creates is in a circle of one (LSJ 20091012).
pub static HERMANA_HAMBRIENTA_MAYOR: VampireDef = VampireDef {
    name: "Hermana Hambrienta Mayor",
    riders: HERMANA_ENTRY,
    ..VAMP
};

/// As Hermana Hambrienta Mayor (Menor: capacity 2).
pub static HERMANA_HAMBRIENTA_MENOR: VampireDef = VampireDef {
    name: "Hermana Hambrienta Menor",
    riders: HERMANA_ENTRY,
    ..VAMP
};

/// Her controller's influence phase, however she came out in it (RTR
/// 20080809).
const HERMANA_ENTRY: &[Rider] = &[Rider {
    hook: Hook::EntersPlay,
    scope: RiderScope::Every,
    requires: &[R::InOwnInfluencePhase],
    effects: &[Effect::BurnsBloodOrIsBurnedOnEntry(2)],
}];

/// "Sabbat: Danylo can search your library for a location, reveal it, and
/// move it to your hand as an action that costs 1 pool (shuffle and
/// discard down afterward). Kiev circle. Sterile." A master location, not
/// an equipment that is a location in play (LSJ 20080114, ANK 20221210).
pub static DANYLO: VampireDef = VampireDef {
    name: "Danylo",
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(1)],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayPool(1),
                Effect::SearchToHand {
                    filter: CardFilter::MasterLocation,
                    shown: true,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Allies and younger vampires get -1 intercept against Gavrylo.
/// Kiev circle. Sterile."
pub static GAVRYLO: VampireDef = VampireDef {
    name: "Gavrylo",
    printed: &[own(Stat::InterceptAgainst, -1, &[R::OpponentAllyOrYounger])],
    ..VAMP
};

/// "Sabbat: Dorka can enter combat with a minion controlled by your
/// predator or prey as a Ⓓ action. Budapest circle. Sterile."
pub static DORKA: VampireDef = VampireDef {
    name: "Dorka",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Sabbat: A minion opposing Gabi cannot strike: dodge during the first
/// round of combat. Budapest circle. Sterile."
pub static GABI: VampireDef = VampireDef {
    name: "Gabi",
    printed: &[own(Stat::OpposingNoDodgeFirstRound, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of New York: Once each turn, Francisco can burn 1
/// blood to get +1 bleed for the current action." His own bleed, before
/// resolution (ANK 20231124, LSJ 19970718).
pub static FRANCISCO_DOMINGO_DE_POLONIA: VampireDef = VampireDef {
    name: "Francisco Domingo de Polonia",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), bleed(1, false)],
    )],
    ..VAMP
};

/// "Sabbat priscus: Gratiano gets +1 ballot. +1 bleed." Still his ballot
/// with the title lost or changed (LSJ 20040519), cast with his votes on
/// one side (RBK gaining-votes, LSJ 20051113-2).
pub static GRATIANO: VampireDef = VampireDef {
    name: "Gratiano",
    printed: &[own(Stat::Ballots, 1, &[]), own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Sabbat priscus: Genevieve gets one additional vote during each political
/// action." Cast with her ballot, on the same side (LSJ 20051113-2): her
/// votes and ballot go in one cast.
pub static GENEVIEVE: VampireDef = VampireDef {
    name: "Genevieve",
    printed: &[own(Stat::Votes, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Selina gets +1 stealth during political actions."
pub static DARK_SELINA: VampireDef = VampireDef {
    name: "Dark Selina",
    printed: &[own(Stat::Stealth, 1, &[R::IsPolitical])],
    ..VAMP
};

/// "Sabbat bishop: Drozodny can move a political action card from your ash
/// heap to your hand as a +1 stealth action (discard down afterward)." The
/// card named as the action is declared (LSJ 20010627); a copy still there
/// moves on success.
pub static DROZODNY: VampireDef = VampireDef {
    name: "Drozodny",
    abilities: &[ModeDef {
        requires: &[R::OwnAshHas(CardFilter::Type(CardType::PoliticalAction))],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::AshCardOfToHand(CardFilter::Type(CardType::PoliticalAction)),
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla Ventrue Inner Circle: Any vampire contesting Hardestadt's
/// title must yield during their unlock phase. +1 bleed. +2 strength." Not
/// Hardestadt himself (Rafael de Corazon's shape).
pub static HARDESTADT: VampireDef = VampireDef {
    name: "Hardestadt",
    printed: &[
        own(Stat::RivalsYieldTitle, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: Gustaphe can enter combat with a minion controlled
/// by your predator or prey as a Ⓓ action."
pub static GUSTAPHE_BRUNNELLE: VampireDef = VampireDef {
    name: "Gustaphe Brunnelle",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
    ])],
    ..VAMP
};

/// "Camarilla Tremere Justicar: Gabrielle can steal 2 blood or life
/// (becoming blood) from a ready minion as a +1 stealth Ⓓ action." An ally
/// left with no life burns; undirected on her own Methuselah's minion.
pub static GABRIELLE_DI_RIGHETTI: VampireDef = VampireDef {
    name: "Gabrielle di Righetti",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::ActorReady]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodFromTarget(2),
        ],
    )],
    ..VAMP
};

/// "Camarilla: The controller of the minion in combat with Harold plays
/// with an open hand." Read as the combat goes.
pub static HAROLD_TANNER: VampireDef = VampireDef {
    name: "Harold Tanner",
    printed: &[own(Stat::OpponentOpenHandInCombat, 1, &[])],
    ..VAMP
};

/// "Independent: During another Methuselah's discard phase, you can discard
/// one card (draw up afterward). Vampires must burn 1 blood to attempt to
/// block Giotto. Infernal." The discard in that phase's rotation, once; the
/// toll an ally does not pay; in torpor too (LSJ 20011022).
pub static GIOTTO_VERDUCCI: VampireDef = VampireDef {
    name: "Giotto Verducci",
    printed: &[Printed {
        stat: Stat::BlockToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorVampire],
    }],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        ..mode_of(&[Window::OthersDiscardPhase], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Sabbat: After you replace a card requiring Vicissitude [vic] Duality
/// played, you can draw 1 additional card (discard down afterward)."
pub static DUALITY: VampireDef = VampireDef {
    name: "Duality",
    printed: &[own(
        Stat::ExtraDrawOnReplace,
        1,
        &[R::PlayedRequiresDiscipline("vic")],
    )],
    ..VAMP
};

/// "Camarilla primogen: During your discard phase, Emily can burn the Edge
/// to unlock."
pub static EMILY_CARSON: VampireDef = VampireDef {
    name: "Emily Carson",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HasEdge, R::HostLocked],
        &[Effect::BurnEdge, Effect::UnlockActor],
    )],
    ..VAMP
};

/// "Sabbat bishop: Rescuing a vampire from torpor costs Frondator 1 fewer
/// blood." The action's cost, whoever pays it (PIB 20110918, LSJ
/// 20020304-2).
pub static FRONDATOR: VampireDef = VampireDef {
    name: "Frondator",
    printed: &[own(Stat::RescueDiscount, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: You and Gem can play cards requiring a Ventrue as if
/// she were a Ventrue." Played normally only (LSJ 20050119); for the card's
/// own effects (LSJ 20050526), as Lady Scarlett Churchill.
pub static GEM_GHASTLY: VampireDef = VampireDef {
    name: "Gem Ghastly",
    plays_as: Some(PlaysAs {
        clans: &["Ventrue"],
        methuselah: true,
    }),
    ..VAMP
};

/// "Camarilla: While Grimgroth is ready, mage allies cost Tremere you control
/// 2 fewer pool to recruit. +2 bleed." Himself and the other Tremere.
pub static GRIMGROTH: VampireDef = VampireDef {
    name: "Grimgroth",
    printed: &[
        own(
            Stat::PoolCostOff,
            2,
            &[
                R::ThisVampireReady,
                R::ActorClan("Tremere"),
                R::PlayedCard(CardFilter::Labeled(CardType::Ally, Label::Mage)),
            ],
        ),
        Printed {
            stat: Stat::PoolCostOff,
            n: 2,
            to: PrintedTo::OthersControlled,
            per: Per::One,
            requires: &[
                R::ThisVampireReady,
                R::ActorClan("Tremere"),
                R::PlayedCard(CardFilter::Labeled(CardType::Ally, Label::Mage)),
            ],
        },
        own(Stat::Bleed, 2, &[]),
    ],
    ..VAMP
};

/// "Camarilla Prince of Dublin: During your minion phase, Dónal can burn 1
/// blood to unlock." In torpor too (LSJ 20011022); once in the phase (the
/// "during" template, rules-qa 58.7).
pub static DONAL_OCONNOR_G6: VampireDef = VampireDef {
    name: "Dónal O'Connor",
    group: Some(6),
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of New York: You can move an action card Epikasta
/// played from your ash heap to your library after resolution (shuffle
/// afterward)." Her own action's card, bound for the ash heap as the
/// action ends: sent to the library instead.
pub static EPIKASTA_RIGATOS: VampireDef = VampireDef {
    name: "Epikasta Rigatos",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionAfterResolution],
            Actor::Host,
            &[R::ActorActing, R::OwnActionCardToAsh],
            &[Effect::ActionCardToLibraryShuffled],
        )
    }],
    ..VAMP
};

/// "Sabbat: Morrow can put 1 graft counter on an ally as a Ⓓ action. An
/// ally with any graft counters gets -1 stealth. Black Hand." Any ally, his
/// controller's too; more counters, no more effect (LSJ 20070306). The -1
/// is his text's: while he is in play, torpor included.
pub static DR_MORROW: VampireDef = VampireDef {
    name: "Dr. Morrow, The Skindoctor",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: -1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[R::ActorGraftedAlly],
    }],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::TargetAlly]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::GraftOnTarget,
        ],
    )],
    ..VAMP
};

/// "Sabbat bishop: Younger vampires must burn 1 blood to attempt to block
/// Julius." Mithras G6's toll (rules-qa 41.3, 42.4).
pub static DR_JULIUS_SUTPHEN: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    printed: &[JULIUS_TOLL],
    ..VAMP
};

/// "Camarilla: Dan may take an action to allow you to go though your
/// library, find Giant's Blood, and take it into your hand (reshuffle
/// afterwards and discard to your maximum hand size)." Sakhar's search,
/// without stealth.
pub static DAN_MURDOCK: VampireDef = VampireDef {
    name: "Dan Murdock",
    abilities: &[printed_action(
        None,
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::SearchToHand {
                filter: CardFilter::Named("Giant's Blood"),
                shown: false,
            },
        ],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Paris: Vampires must burn 1 blood to cast votes
/// and ballots against referendums called by De Sade." Alexander
/// Silverson's toll (rules-qa 41.3); the first cast only (ANK 20221019).
pub static DE_SADE: VampireDef = VampireDef {
    name: "De Sade",
    printed: &[Printed {
        stat: Stat::VoteAgainstToll,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[],
    }],
    ..VAMP
};

/// "Sabbat: Once each turn after combat involving Dan ends, Dan can burn 1
/// blood to unlock if the opposing minion is not ready." Monster's ability
/// (ANK 20230314); each player's turn (ANK 20180719-4).
pub static GOLD_PAN_DAN: VampireDef = VampireDef {
    name: "Gold Pan Dan",
    abilities: &[ModeDef {
        limit: Some(Limit::PerTurn),
        ..mode_of(
            &[Window::ActionAfterCombat],
            Actor::Host,
            &[R::HostCombatOpponentNotReady, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBloodToUnlock],
        )
    }],
    ..VAMP
};

/// "Independent: Cards requiring Vicissitude [vic] cost The Dracon -1 blood.
/// He inflicts +1 damage or steals 1 additional blood or life with ranged
/// strikes (even at close range). Flight [FLIGHT]. +1 bleed. +2 strength."
/// The added damage inherits the strike's (RTR 19970630); none on a strike
/// dealing none (RTR 19960221). Flight generated (rules-qa 84.37).
pub static THE_DRACON: VampireDef = VampireDef {
    name: "Dracon, The",
    printed: &[
        own(Stat::BloodCostOff, 1, &[R::PlayedRequiresDiscipline("vic")]),
        own(Stat::RangedStrikeDamage, 1, &[]),
        own(Stat::RangedStrikeSteal, 1, &[]),
        own(Stat::Bleed, 1, &[]),
        own(Stat::Strength, 2, &[]),
    ],
    ..VAMP
};

/// "Sabbat: During your unlock phase, Gerald can burn 1 blood to make a
/// younger non-titled Sabbat vampire you control Black Hand. Black Hand.
/// Seraph." Once each unlock phase (rules-qa 6.6); Black Hand kept through
/// a sect change (LSJ 20070322, ANK 20180807); Seraph a generated trait
/// (Tattoo Signal reads it).
pub static GERALD_FITZGERALD: VampireDef = VampireDef {
    name: "Gerald FitzGerald",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::TargetVampire,
                R::Younger,
                R::ActorSectIn(&[Sect::Sabbat]),
                R::ActorTitleNotIn(&[TitleClass::Any]),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), Effect::TargetBecomesBlackHand],
        )
    }],
    ..VAMP
};

/// "Independent: Ghede can enter combat with a minion as a Ⓓ action. Combat
/// cards requiring Serpentis [ser] cost him 1 fewer blood." The mode played
/// (rules-qa 38.4).
pub static GHEDE: VampireDef = VampireDef {
    name: "Ghede",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedAsCombat, R::PlayedRequiresDiscipline("ser")],
    )],
    abilities: &[enter_combat(&[R::NotControlled, R::ActorReady])],
    ..VAMP
};

/// "Sabbat: During your unlock phase, older Sabbat vampires controlled by
/// other Methuselahs can burn 1 blood to lock Feo." His controller's unlock
/// phase, once for each such vampire (rules-qa 6.6); one in torpor too
/// (D25), as Mustafa's Toreador.
pub static FEO_RAMOS: VampireDef = VampireDef {
    name: "Feo Ramos",
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::OtherMethuselahsVampire,
        &[
            R::HostControllerActive,
            R::HostUnlocked,
            R::ActorSectIn(&[Sect::Sabbat]),
            R::ActorOlderThanHost,
            R::ActorBloodAtLeast(1),
        ],
        &[Effect::BurnActorBlood(1), Effect::LockHost],
    )],
    ..VAMP
};

/// "Camarilla: Donald burns 1 blood after a referendum called by your
/// predator passes." After all its effects, an oust included, and still if
/// it ousted that predator (LSJ 20090115-2); in torpor too (D25).
pub static DONALD_CARGILL: VampireDef = VampireDef {
    name: "Donald Cargill",
    riders: &[Rider {
        hook: Hook::PoliticalReferendumPassed,
        scope: RiderScope::Every,
        requires: &[R::ActingByPredator],
        effects: &[Effect::HostBurnBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla: You may burn a card that requires Dominate [dom] from your
/// hand to cause an action directed at Edward to fail." Not once a block is
/// attempted or made (ANK 20260316, LSJ 20041022); the failed action reached
/// resolution (NRA; ANK 20211015, RTR 20180719), was not blocked (LSJ
/// 20070219) and keeps its after-resolution window (ANK 20221205). The card
/// burned from hand goes to the ash heap and is replaced, as a discard
/// (rules-qa 8.3); in torpor too (D25).
pub static EDWARD_VIGNES: VampireDef = VampireDef {
    name: "Edward Vignes",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("dom"),
        }),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[R::ActionTargetsHost, R::NoBlockAttempt],
            &[Effect::ActionFails],
        )
    }],
    ..VAMP
};

/// "Camarilla: Franciscus is burned (without going into torpor) if he takes
/// more than 3 damage during a single combat." The damage landed, after
/// prevention (rules-qa 29.3), every round of it.
pub static FRANCISCUS: VampireDef = VampireDef {
    name: "Franciscus",
    printed: &[own(Stat::BurnedOverCombatDamage, 3, &[])],
    ..VAMP
};

/// Helena's blood costs waived: reaction cards played using Auspex or
/// Dominate, any X too (LSJ 20051117); a "burn n blood" effect is no cost
/// (rules-digest D20).
const HELENA_FREE_REACTIONS: Printed = own(
    Stat::BloodCostOff,
    i8::MAX,
    &[
        R::PlayedAsReaction,
        R::AnyOf(&[
            &[R::PlayedRequiresDiscipline("aus")],
            &[R::PlayedRequiresDiscipline("dom")],
        ]),
    ],
);

/// "Independent: Helena pays no blood costs for reaction cards requiring
/// Auspex [aus] or Dominate [dom]. Infernal. [MERGED] Helena is immune to
/// damage from demons and gets +1 level of Daimoinon [dai] and
/// Obtenebration [obt]." Unmerged, the [MERGED] text does nothing
/// (`HELENA_MERGED`); infernal generated.
pub static HELENA_ADV: VampireDef = VampireDef {
    name: "Helena",
    adv: true,
    printed: &[HELENA_FREE_REACTIONS],
    ..VAMP
};

/// Merged Helena (rulebook "Advanced"): the base card's Auspex play while
/// locked and +1 bleed, the advanced card's free reactions, its [MERGED]
/// immunity to demons' damage (LSJ 20010627: none lands; rules-qa
/// 116.138) and Discipline levels; Independent, the advanced card's sect,
/// an anarch token burned (ANK 20180524).
pub static HELENA_MERGED: VampireDef = VampireDef {
    name: "Helena",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        HELENA_FREE_REACTIONS,
        own(
            Stat::DamageImmuneFromOpponent,
            1,
            &[R::OpponentSubtype(crate::library::Label::Demon)],
        ),
    ],
    abilities: HELENA.abilities,
    levels: &["dai", "obt"],
    ..VAMP
};

/// "Camarilla: Burn 1 pool as Solomon enters play." Before any contest
/// (LSJ 20080526).
pub static DR_SOLOMON_GREY: VampireDef = VampireDef {
    name: "Dr. Solomon Grey",
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnPool(1)],
    }],
    ..VAMP
};

/// "Sabbat bishop: Perfidio can burn 1 blood to unlock and attempt to block
/// an action directed at a location you control." Multiple times in the
/// action (LSJ 20030605): no "during", no limit (rules-qa 79.3); a forced
/// attempt keeps the blocking restrictions (42.8).
pub static GENERAL_PERFIDIO_DIOS: VampireDef = VampireDef {
    name: "General Perfidio Díos",
    abilities: &[ModeDef {
        waives_needed: true,
        ..mode_of(
            &[Window::ReactionUnlockAttempt],
            Actor::Host,
            &[
                R::DirectedAtYourCard(&[CardFilter::Location]),
                R::HostBloodAtLeast(1),
                R::CanAttemptBlock,
            ],
            &[
                Effect::HostBurnBlood(1),
                Effect::UnlockHost,
                Effect::AttemptBlock,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: If you burn the Edge for a vote, you get +1 vote. If you
/// burn a political action card for a vote, you get +1 vote." Her
/// controller's, in torpor too (D25).
pub static FIORENZA_SAVONA: VampireDef = VampireDef {
    name: "Fiorenza Savona",
    printed: &[
        own(Stat::EdgeVoteBonus, 1, &[]),
        own(Stat::BurnVoteBonus, 1, &[]),
    ],
    ..VAMP
};

/// "Independent: Allies and retainers requiring Necromancy [nec] or
/// Giovanni cost Oliver 1 fewer blood or pool." Máddji's shape, one
/// reduction even with both; however it is put in play (rules-qa 36.5,
/// 41.13).
pub static DR_OLIVER_GENET: VampireDef = VampireDef {
    name: "Dr. Oliver Genet",
    printed: &[own(
        Stat::CostOff,
        1,
        &[
            R::PlayedCard(CardFilter::AllyOrRetainer),
            R::AnyOf(&[
                &[R::PlayedRequiresDiscipline("nec")],
                &[R::PlayedCard(CardFilter::Clan("Giovanni"))],
            ]),
        ],
    )],
    ..VAMP
};

/// "Independent: Hesha gets +1 stealth when hunting. +1 hunt." (Group 2.)
/// The hunt bonus on non-standard hunts too, the blood from the hunt's
/// target (RTR 20030519, RTR 20180511).
pub static HESHA_RUHADZE_G2: VampireDef = VampireDef {
    name: "Hesha Ruhadze",
    group: Some(2),
    printed: &[own(Stat::Stealth, 1, &[R::IsHunt]), own(Stat::Hunt, 1, &[])],
    ..VAMP
};

/// "Sabbat cardinal: During each Methuselah's minion phase, Hannibal can
/// burn 2 blood to unlock." (Advanced; merged: `HANNIBAL_MERGED`.)
/// Once in each minion phase (the "during" template, rules-qa 58.7), in
/// torpor too (D25): one mode for his controller's phase, one for the
/// others'.
pub static HANNIBAL_ADV: VampireDef = VampireDef {
    name: "Hannibal",
    adv: true,
    abilities: &[HANNIBAL_UNLOCK_OWN, HANNIBAL_UNLOCK_OTHERS],
    ..VAMP
};

const HANNIBAL_UNLOCK_OWN: ModeDef = ModeDef {
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OwnMinionPhase, R::HostLocked, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::UnlockHost],
    )
};

const HANNIBAL_UNLOCK_OTHERS: ModeDef = ModeDef {
    limit: Some(Limit::PerTurn),
    ..mode_of(
        &[Window::AnyImpulse],
        Actor::Host,
        &[R::OthersMinionPhase, R::HostLocked, R::HostBloodAtLeast(2)],
        &[Effect::HostBurnBlood(2), Effect::UnlockHost],
    )
};

/// "Camarilla: Echo gets +1 strength in combat with a Red List minion."
pub static ECHO: VampireDef = VampireDef {
    name: "Echo",
    printed: &[own(Stat::Strength, 1, &[R::OpponentRedList])],
    ..VAMP
};

/// "Independent. Red List: If a blood hunt is successfully called on
/// Genina, she goes to torpor instead of being burned. Genina gets +1
/// stealth on diablerie actions and on undirected actions." One stealth
/// for an undirected diablerie; Red List generated.
pub static GENINA: VampireDef = VampireDef {
    name: "Genina, The Red Poet",
    printed: &[
        own(Stat::TorporInsteadOfBloodHuntBurn, 1, &[]),
        own(
            Stat::Stealth,
            1,
            &[R::AnyOf(&[&[R::IsDiablerie], &[R::ActionUndirected]])],
        ),
    ],
    ..VAMP
};

/// "Independent: While Guillaume is ready, you get +1 hand size for each
/// location you control. He gets +1 stealth during recruit and employ
/// actions." Uncontested locations (LSJ 20080107), on minions too.
pub static GUILLAUME_GIOVANNI: VampireDef = VampireDef {
    name: "Guillaume Giovanni",
    printed: &[
        Printed {
            stat: Stat::HandSize,
            n: 1,
            to: PrintedTo::Itself,
            per: Per::LocationsControlled,
            requires: &[R::ThisVampireReady],
        },
        own(Stat::Stealth, 1, &[R::IsRecruitOrEmploy]),
    ],
    ..VAMP
};

/// "Independent: Once each combat, before range is determined, Fatima can
/// equip with a weapon from your hand (requirements and cost apply as
/// normal). Blood cursed." (`WEAPON_FROM_HAND`); blood cursed generated.
pub static FATIMA_AL_FAQADI: VampireDef = VampireDef {
    name: "Fatima al-Faqadi",
    abilities: &[WEAPON_FROM_HAND],
    ..VAMP
};

/// "Independent: Eurayle can unlock a minion as an action; that action gets
/// +2 stealth if you control the minion. Scarce." Any minion, herself
/// included; directed at the minion's controller otherwise (PIB 20121210);
/// scarce generated.
pub static EURAYLE_GELASIA_MYLONAS: VampireDef = VampireDef {
    name: "Eurayle Gelasia Mylonas",
    abilities: &[printed_action(
        target(TargetKind::Minion, &[]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealthIfOwnTarget(2),
            Effect::UnlockTarget,
        ],
    )],
    ..VAMP
};

/// "Camarilla: Fergus can enter combat with a locked Sabbat vampire as a Ⓓ
/// action." A target unlocked by resolution: successful, no effect (ANK
/// 20210124); a ready one, as Nathaniel Bordruff's.
pub static FERGUS_ALEXANDER: VampireDef = VampireDef {
    name: "Fergus Alexander",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetVampire,
        R::TargetLocked,
        R::ActorSectIn(&[Sect::Sabbat]),
    ])],
    ..VAMP
};

/// "Sabbat priscus: If you also control Humo, Greensleeves may burn a blood
/// to give Humo +1 bleed during a bleed action." Once in it, before
/// resolution (ANK 20231124, LSJ 19970718).
pub static GREENSLEEVES: VampireDef = VampireDef {
    name: "Greensleeves",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::OwnActing,
                R::ActingNamed("Humo"),
                R::IsBleed,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Earl gets +1 stealth on actions other than actions to enter combat.
/// During your unlock phase, if you control more than two ready imbued,
/// Earl burns 1 conviction [1 CONVICTION]." Earl counted among them.
pub static EARL_SHAKA74_DEAMS: VampireDef = VampireDef {
    name: "Earl \"Shaka74\" Deams",
    printed: &[own(Stat::Stealth, 1, &[R::ActionNotEnteringCombat])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostControllerReadyImbuedAtLeast(3)],
        effects: &[Effect::HostBurnsConviction(1)],
    }],
    ..VAMP
};

/// "If Erick successfully enters combat with a monster as an action, he
/// may gain a conviction [1 CONVICTION] from your hand or ash heap (before
/// combat begins)."
pub static ERICK_SHOPHET125_FRANCO: VampireDef = VampireDef {
    name: "Erick \"Shophet125\" Franco",
    abilities: &[
        ability(
            &[Window::CombatBeforeRange],
            Actor::Host,
            &[
                R::ActorActing,
                R::ActionEntersCombat,
                R::CombatFromSuccess,
                R::OpponentMonster,
                R::FirstRound,
            ],
            Limit::PerCombat,
            &[Effect::GainConviction { library: false }],
        ),
        RECOVER,
        RECOVER_GRANTED,
    ],
    ..VAMP
};

/// "Other Methuselahs' actions that target François cost an additional
/// blood or life."
pub static FRANCOIS_WARDEN_LOEHR: VampireDef = VampireDef {
    name: "François \"Warden\" Loehr",
    printed: &[own(Stat::TargetedCostsBlood, 1, &[])],
    abilities: &[RECOVER, RECOVER_GRANTED],
    ..VAMP
};

/// "Anarch: After Daliah enters combat, she can gain 1 blood." Once each
/// combat she is in, as it begins; at capacity a legal no-op (the excess
/// drains).
pub static DALIAH: VampireDef = VampireDef {
    name: "Daliah",
    abilities: &[ability(
        &[Window::CombatBeforeRange],
        Actor::Host,
        &[R::FirstRound],
        Limit::PerCombat,
        &[Effect::AddHostBlood(1)],
    )],
    ..VAMP
};

/// "Anarch: If Gengis is blocked by a titled vampire, he does not unlock as
/// normal during your next unlock phase. [MERGED] Gengis gets +1 level of
/// Auspex [aus] and Celerity [cel]." The blocker's title read as it blocks;
/// an unlock effect still unlocks him. Merged: `GENGIS_MERGED`.
pub static GENGIS: VampireDef = VampireDef {
    name: "Gengis",
    adv: true,
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[R::BlockerTitleIn(&[TitleClass::Any])],
        effects: &[Effect::SkipNextUnlock],
    }],
    ..VAMP
};

/// "Independent: Delizbieta gets +1 intercept during actions directed at a
/// Ravnos you control." An action targeting one, in torpor too; not a
/// bleed at her Methuselah.
pub static DELIZBIETA: VampireDef = VampireDef {
    name: "Delizbieta of the Dark Eyes",
    printed: &[own(Stat::Intercept, 1, &[R::DirectedAtYourClan("Ravnos")])],
    ..VAMP
};

/// "Independent: /Hesha Ruhadze/ cannot block Elizabeth." Any version,
/// any Methuselah's (Aisling Sturbridge's shape).
pub static ELIZABETH_DIMITROS: VampireDef = VampireDef {
    name: "Elizabeth Dimitros",
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentNamed("Hesha Ruhadze")],
    )],
    ..VAMP
};

/// "Independent: During the polling step of any political action, Enzo can
/// burn 1 blood to get +4 votes against the referendum. [MERGED] If a
/// referendum fails, your prey burns 1 pool." Once a referendum, locked
/// too (ANK 20220705). Unmerged, the [MERGED] text does nothing
/// (`ENZO_GIOVANNI_MERGED`).
pub static ENZO_GIOVANNI_ADV: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    adv: true,
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::ActorNotVotingFor, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::AddVotesAgainst(4)],
    )],
    ..VAMP
};

/// "Independent: Glycon can enter combat with a locked minion as a Ⓓ
/// action." Another Methuselah's ready minion; unlocked by the resolution,
/// the action fizzles.
pub static GLYCON: VampireDef = VampireDef {
    name: "Glycon",
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetLocked,
    ])],
    ..VAMP
};

/// "Sabbat: While Hagar is ready, you get +1 hand size. While he is
/// unlocked, you do not replace cards you play during your turn until he
/// locks or your turn ends. Black Hand." Held cards count against the hand
/// size (ANK 20180318); the longest delay wins (LSJ 20070320-1).
pub static HAGAR_STONE: VampireDef = VampireDef {
    name: "Hagar Stone",
    printed: &[
        own(Stat::HandSize, 1, &[R::ThisVampireReady]),
        own(Stat::HoldsReplacementsWhileUnlocked, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Titled vampires get +1 intercept when attempting to block
/// Dirk." The blocker's title, read live.
pub static DIRK: VampireDef = VampireDef {
    name: "Dirk",
    printed: &[own(Stat::InterceptAgainst, 1, &[R::OpponentTitled])],
    ..VAMP
};

/// "Sabbat: Fairuza may burn 1 blood or life from a minion controlled by
/// your prey as a Ⓓ action. She gets -1 bleed when bleeding a Methuselah
/// who controls a ready minion."
pub static FAIRUZA: VampireDef = VampireDef {
    name: "Fairuza",
    printed: &[own(Stat::Bleed, -1, &[R::TargetSeatControlsReadyMinion])],
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::ControlledByPrey],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetBurnLife(1),
        ],
    )],
    ..VAMP
};

/// "Sabbat: You can burn the top card of the target Methuselah's library
/// after Hecate bleeds successfully." After resolution, once that action
/// (Gostoso's shape); none with that library empty or its Methuselah
/// ousted (D14, rules-qa 78.20).
pub static HECATE: VampireDef = VampireDef {
    name: "Hecate",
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
            &[Effect::BurnBledLibraryTop(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla: David gets +1 intercept when attempting to block a vampire of
/// capacity 2 or less."
pub static DAVID_MORGAN: VampireDef = VampireDef {
    name: "David Morgan, The Scourge",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::OpponentVampire, R::OpponentCapacityAtMost(2)],
    )],
    ..VAMP
};

/// "Camarilla: If Enid Blount is in your ready region, Edith gets an
/// optional maneuver and an optional press each combat."
pub static EDITH_BLOUNT: VampireDef = VampireDef {
    name: "Edith Blount",
    abilities: &[
        ability(
            &[Window::CombatDetermineRange],
            Actor::Host,
            &[R::OwnReadyNamed("Enid Blount")],
            Limit::PerCombat,
            &[Effect::Maneuver],
        ),
        ability(
            &[Window::CombatPress],
            Actor::Host,
            &[R::OwnReadyNamed("Enid Blount")],
            Limit::PerCombat,
            &[Effect::OptionalPress],
        ),
    ],
    ..VAMP
};

/// "Sabbat: If Edward is ready, you can use a master phase action to
/// increase your hand size by 1 card for the remainder of the turn. Edward
/// can look at your prey's hand as a +1 stealth Ⓓ action that costs 1
/// blood."
pub static EDWARD_NEALLY: VampireDef = VampireDef {
    name: "Edward Neally",
    abilities: &[
        mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::HostReady, R::MasterPhaseActionLeft],
            &[
                Effect::SpendMasterPhaseAction,
                Effect::HandSizeBonusUntilEndOfTurn(1),
            ],
        ),
        printed_action(
            target(TargetKind::Seat, &[R::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayBlood(1),
                Effect::PeekHand,
            ],
        ),
    ],
    ..VAMP
};

/// Ellison Humboldt: a ready prince's votes and ballots cast as his
/// controller wishes.
const fn ellison_force(favor: bool) -> ModeDef {
    ModeDef {
        limit: Some(Limit::PerReferendumCard),
        target: target(
            TargetKind::Minion,
            &[R::TargetTitleIn(&[TitleClass::Prince]), R::ActorReady],
        ),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep, R::HostBloodAtLeast(1)],
            match favor {
                true => &[Effect::HostBurnBlood(1), Effect::CastTargetVotes(true)],
                false => &[Effect::HostBurnBlood(1), Effect::CastTargetVotes(false)],
            },
        )
    }
}

/// "Camarilla primogen: Princes cannot block Ellison. During a referendum,
/// Ellison may burn a blood to force a ready prince to cast votes and
/// ballots as Ellison's controller wishes. This can change the prince's
/// votes and ballots."
pub static ELLISON_HUMBOLDT: VampireDef = VampireDef {
    name: "Ellison Humboldt",
    printed: &[own(
        Stat::CannotBeBlockedBy,
        1,
        &[R::OpponentTitleIn(&[TitleClass::Prince])],
    )],
    abilities: &[ellison_force(true), ellison_force(false)],
    ..VAMP
};

/// "Camarilla: If Edith Blount is in your ready region, she may burn a
/// blood to give Enid +1 stealth for the current action."
pub static ENID_BLOUNT: VampireDef = VampireDef {
    name: "Enid Blount",
    abilities: &[mode_of(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            R::ActorActing,
            R::StealthNeeded,
            R::OwnReadyNamed("Edith Blount"),
        ],
        &[Effect::NamedPaysForStealth("Edith Blount")],
    )],
    ..VAMP
};

/// "Camarilla: Actions to recruit or employ mages cost Erichtho 1 less pool
/// or blood." Actions only: not a mage put in play another way, Piper's
/// (LSJ 20090115-1).
pub static ERICHTHO: VampireDef = VampireDef {
    name: "Erichtho",
    printed: &[own(
        Stat::ActionRecruitCostOff,
        1,
        &[R::PlayedCard(CardFilter::HasLabel(Label::Mage))],
    )],
    ..VAMP
};

/// "Camarilla: When Esau declares a bleed action, he may burn 1 blood to
/// flip a coin. If it's heads, Esau gets an additional +1 bleed for that
/// action. +1 bleed."
pub static ESAU: VampireDef = VampireDef {
    name: "Esau",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::ActionAsAnnounced],
        Actor::Host,
        &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::CoinFlipBleed(1)],
    )],
    ..VAMP
};

/// "Camarilla Prince of Miami: If Fleurdumal is blocked, she may burn 1
/// blood before combat to force the opposing minion's controller to play
/// with an open hand during the resulting combat."
pub static FLEURDUMAL: VampireDef = VampireDef {
    name: "Fleurdumal",
    abilities: &[ability(
        &[Window::ActionBlocked],
        Actor::Host,
        &[R::ActorActing, R::HostBloodAtLeast(1)],
        Limit::PerAction,
        &[Effect::HostBurnBlood(1), Effect::BlockerControllerOpenHand],
    )],
    ..VAMP
};

/// "Camarilla: During your unlock phase, if Gemini is ready, you may move a
/// blood from a minion in your prey's uncontrolled region to his or her
/// pool." Its owner's pool, the prey's.
pub static GEMINI: VampireDef = VampireDef {
    name: "Gemini",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[
            R::HostReady,
            R::PreyUncontrolledHasBlood { transfers: false },
        ],
        &[Effect::PreyUncontrolledBloodToPool(1)],
    )],
    ..VAMP
};

/// "Camarilla: Any Brujah controlled by another Methuselah can take a Ⓓ
/// action to unlock Gengis and take control of him until the end of the
/// turn. Gengis cannot block that action." The action requires a Brujah
/// (LSJ 20080604).
pub static GENGIS_G3: VampireDef = VampireDef {
    name: "Gengis",
    abilities: &[ModeDef {
        target: target(TargetKind::Minion, &[R::TargetIsHost, R::NotControlled]),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Brujah")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::TargetCannotBlock,
                Effect::UnlockAndControlTargetUntilEndOfTurn,
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: During your unlock phase, if Gerard is ready, you may look
/// at 1 card at random from your prey's hand."
pub static GERARD_RAFIN: VampireDef = VampireDef {
    name: "Gerard Rafin",
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::LookAtRandomPreyHandCard { discard_if: None }],
    )],
    ..VAMP
};

/// "Camarilla Primogen: If a younger vampire attempts to block Gracis and
/// fails, lock that vampire at the end of the action."
pub static GRACIS_NOSTINUS: VampireDef = VampireDef {
    name: "Gracis Nostinus",
    printed: &[own(Stat::LockFailedYoungerBlockers, 1, &[])],
    ..VAMP
};

/// "Camarilla: If Horatio doesn't have a title, he can call a referendum to
/// become the Prince of Chicago as a +1 stealth political action." Not
/// once no longer Camarilla (LSJ 20030202, on Maxwell's same text).
pub static HORATIO_BALLARD: VampireDef = VampireDef {
    name: "Horatio Ballard",
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::Host,
        &[R::ActorUntitled, R::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&HORATIO_BALLARD_REFERENDUM),
        ],
    )],
    ..VAMP
};

/// "Camarilla: If you control the Edge, Hrothulf can burn it to enter
/// combat with a ready minion controlled by another Methuselah as a Ⓓ
/// action." The Edge burned as it resolves.
pub static HROTHULF: VampireDef = VampireDef {
    name: "Hrothulf",
    abilities: &[ModeDef {
        requires: &[R::HasEdge],
        ..printed_action(
            target(TargetKind::Minion, &[R::NotControlled, R::ActorReady]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnEdge,
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Actions directed at Étienne cost 1 additional blood.
/// Damage from Étienne's hand strikes is aggravated in combat with a Baali
/// or Follower of Set." Followers of Set are the Ministry (rules-digest
/// §1); no ally takes such an action but one acting as a vampire (LSJ
/// 20030815).
pub static ETIENNE_FAUBERGE: VampireDef = VampireDef {
    name: "Étienne Fauberge",
    printed: &[
        own(Stat::DirectedCostsBlood, 1, &[]),
        own(Stat::AggravatedHandStrikes, 1, &[R::OpponentClan("Baali")]),
        own(
            Stat::AggravatedHandStrikes,
            1,
            &[R::OpponentClan("Ministry")],
        ),
    ],
    ..VAMP
};

/// "Independent: Protean [pro] cards cost Horrock 1 less blood." A card of
/// Discipline choices counts the one played (PIB 20150924-2).
pub static HORROCK: VampireDef = VampireDef {
    name: "Horrock",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("pro")],
    )],
    ..VAMP
};

/// "Sabbat: A haven played on or by Guillermo costs 1 less blood or pool."
/// In torpor too (LSJ 20011022).
pub static GUILLERMO_ARSUAGA: VampireDef = VampireDef {
    name: "Guillermo Arsuaga",
    printed: &[
        own(
            Stat::CostOff,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Haven))],
        ),
        own(
            Stat::CostOffPlayedOn,
            1,
            &[R::PlayedCard(CardFilter::HasLabel(Label::Haven))],
        ),
    ],
    ..VAMP
};

/// "Camarilla: Faruq may enter combat with any Assamite controlled by
/// another Methuselah as a Ⓓ action. In that combat, Faruq gets +1
/// strength." Assamites are the Banu Haqim (rules-digest §1).
pub static FARUQ: VampireDef = VampireDef {
    name: "Faruq",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Minion,
            filter: &[R::NotControlled, R::ActorReady, R::TargetClan("Banu Haqim")],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::EnterCombatWithTarget,
            Effect::InResultingCombat(BlockRider::Strength(1)),
        ],
    )],
    ..VAMP
};

/// "Independent: Danielle has 1 vote (titled). During your unlock phase, if
/// Danielle is ready and has no blood, move 2 blood from the blood bank to
/// her." The base card; the vote generated, kept through a sect change
/// (LSJ 20010714).
pub static DANIELLE_DIRON_BASE: VampireDef = VampireDef {
    name: "Danielle Diron",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady, R::HostBloodAtMost(0)],
        effects: &[Effect::AddHostBlood(2)],
    }],
    ..VAMP
};

/// "Independent: On the first round of combat, Hector can use strikes that
/// require Blood Sorcery [tha] that are not usable on the first round. If
/// Hector is sent to torpor or burned in combat, he is burned, and the
/// controller of the opposing minion gains 4 pool." As Al-Ashrad's; a burn
/// by a blood hunt in combat too (LSJ 20091210).
pub static HECTOR_TRELANE: VampireDef = VampireDef {
    name: "Hector Trelane",
    printed: &[
        own(Stat::FirstRoundSorceryStrikes, 1, &[]),
        own(Stat::PoolToOpponentIfBurnedInCombat, 4, &[]),
    ],
    ..VAMP
};

/// Danielle Diron merged: her base card's refill, her advanced card's
/// vote; Baron of Berlin generated.
pub static DANIELLE_DIRON_MERGED: VampireDef = VampireDef {
    name: "Danielle Diron",
    adv: true,
    abilities: DANIELLE_DIRON.abilities,
    riders: DANIELLE_DIRON_BASE.riders,
    ..VAMP
};

/// "Camarilla Prince of Milan: Any Lasombra can enter combat with
/// Giangaleazzo as a Ⓓ action. If there are any Gehenna events in play
/// during your discard phase, he can burn 1 blood to unlock." Another
/// Methuselah's Lasombra; the action requires a Lasombra (LSJ 20080604),
/// Giangaleazzo ready (rules-qa 17.3); once in the phase.
pub static GIANGALEAZZO_THE_TRAITOR: VampireDef = VampireDef {
    name: "Giangaleazzo, The Traitor",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[R::TargetIsHost, R::NotControlled, R::ActorReady],
            ),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::OtherMethuselahsMinion,
                &[R::ActorVampire, R::ActorClan("Lasombra")],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ability(
            &[Window::DiscardPhase],
            Actor::Host,
            &[R::GehennaInPlay(1), R::HostLocked, R::HostBloodAtLeast(1)],
            Limit::PerPhaseEach,
            &[Effect::HostBurnBlood(1), Effect::UnlockActor],
        ),
    ],
    ..VAMP
};

/// "Sabbat: Gharston cannot perform an action if any minion has already
/// performed an action (successful or not) this turn." Any minion's action
/// announced this turn.
pub static GHARSTON_ROLAND: VampireDef = VampireDef {
    name: "Gharston Roland",
    printed: &[own(Stat::NoActionAfterAnother, 1, &[])],
    ..VAMP
};

/// "Advanced, Independent: Minions opposing Ferox in combat cannot play
/// cards that require Necromancy [nec] or Blood Sorcery [tha]. He cannot
/// commit diablerie. Flight [FLIGHT]. [MERGED] Ferox gets +1 intercept when
/// attempting to block directed actions." Flight generated. Merged:
/// `FEROX_THE_ROCK_LORD_MERGED`.
pub static FEROX_THE_ROCK_LORD_ADV: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    adv: true,
    printed: &[
        Printed {
            stat: Stat::CannotPlay,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::PlayedRequiresDiscipline("nec")],
        },
        Printed {
            stat: Stat::CannotPlay,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::PlayedRequiresDiscipline("tha")],
        },
        own(Stat::CannotDiablerize, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat: Damage-dealing strikes Harry makes against non-mortal allies
/// are at +1 damage." Hand, weapon and ranged strikes alike; none on a
/// strike dealing none (RTR 19960221).
pub static HARRY_REESE: VampireDef = VampireDef {
    name: "Harry Reese",
    printed: &[own(Stat::StrikeDamage, 1, &[R::OpponentNonMortalAlly])],
    ..VAMP
};

/// Gengis merged: his base card's Brujah takeover, his advanced card's
/// unlock lost to a titled blocker, and its [MERGED] levels of Auspex and
/// Celerity; Anarch, the advanced card's sect (ANK 20180524).
pub static GENGIS_MERGED: VampireDef = VampireDef {
    name: "Gengis",
    adv: true,
    abilities: GENGIS_G3.abilities,
    riders: GENGIS.riders,
    levels: &["aus", "cel"],
    ..VAMP
};

/// "Camarilla: An older vampire opposing Hanna gets one optional maneuver
/// or press on the first round of combat." Andy's shape, granted as each
/// combat starts and offered while the opponent is still older (read
/// live); either use, in that round only.
pub static HANNA_REDMONDS: VampireDef = VampireDef {
    name: "Hanna Redmonds",
    printed: &[Printed {
        stat: Stat::FirstRoundManeuverOrPress,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::OpponentYounger],
    }],
    ..VAMP
};

/// "Independent. 2 votes (titled): Non-Ravnos vampires must burn 2 blood to
/// announce an action (if it is not canceled as played) directed at
/// Hazimel or a card or counter on him. +1 bleed." Masked without the
/// blood; his own Methuselah's actions are undirected (LSJ 20030214-2).
/// Votes generated, kept through a sect change (LSJ 20010714).
pub static HAZIMEL: VampireDef = VampireDef {
    name: "Hazimel",
    printed: &[
        own(
            Stat::DirectedAtAnnounceBlood,
            2,
            &[R::OpponentVampire, R::OpponentNotClan("Ravnos")],
        ),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Anarch: Action cards cost Dorinha +1 blood." Action cards are every
/// action card type (rules-qa 60.4).
pub static DORINHA: VampireDef = VampireDef {
    name: "Dorinha, a Confusa",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedCard(CardFilter::ActionCard)],
    )],
    ..VAMP
};

/// "Anarch: Durok gets +1 intercept during actions directed at a card you
/// control." A minion or any other card in play.
pub static DUROK: VampireDef = VampireDef {
    name: "Durok",
    printed: &[own(
        Stat::Intercept,
        1,
        &[R::AnyOf(&[
            &[R::DirectedAtYourMinion],
            &[R::DirectedAtYourCard(&[CardFilter::Any])],
        ])],
    )],
    ..VAMP
};

/// "Camarilla primogen: During the polling step of any referendum, if
/// Eduardo is ready, he can discard 1 card at random to get +2 votes." Once
/// a referendum (rules-digest D7).
pub static EDUARDO: VampireDef = VampireDef {
    name: "Eduardo, o Oráculo Mascarado",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostReady, R::HandNotEmpty],
        Limit::PerReferendum,
        &[Effect::DiscardAtRandom(1), Effect::AddVotes(2)],
    )],
    ..VAMP
};

/// "Camarilla: During a bleed action, Hope can burn 1 blood to get +1
/// stealth or +1 bleed." One use a bleed, either way (rules-digest D7,
/// D32).
pub static HOPE: VampireDef = VampireDef {
    name: "Hope",
    abilities: &[
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::ActorActing,
                R::IsBleed,
                R::HostBloodAtLeast(1),
                R::StealthNeeded,
            ],
            Limit::PerActionCard,
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        ),
        ability(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            Limit::PerActionCard,
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        ),
    ],
    ..VAMP
};

/// "Camarilla Prince of New York: After a referendum called by Hellene
/// fails, stun her." Held and failed, not canceled; as the action resolves
/// (Cedrick Calhoun's hook).
pub static HELLENE_PANHARD: VampireDef = VampireDef {
    name: "Hellene Panhard",
    riders: &[Rider {
        hook: Hook::OwnReferendumFailed,
        scope: RiderScope::Every,
        requires: &[R::ReferendumFailed],
        effects: &[Effect::StunHost],
    }],
    ..VAMP
};

/// "Camarilla: Once each turn, Gianni can burn 1 blood to give another
/// Camarilla vampire you control +1 intercept." As it attempts to block,
/// while it needs intercept (Oskar Anasov's shape).
pub static GIANNI_DANGELO: VampireDef = VampireDef {
    name: "Gianni D'Angelo",
    abilities: &[ability(
        &[Window::ActionStealthIntercept],
        Actor::Host,
        &[
            R::YourAttemptNeedsIntercept,
            R::AttemptingNotHost,
            R::AttemptingSectIn(&[Sect::Camarilla]),
            R::HostBloodAtLeast(1),
        ],
        Limit::PerTurn,
        &[Effect::HostBurnBlood(1), Effect::AttemptingIntercept(1)],
    )],
    ..VAMP
};

/// "Anarch: Once each combat, after Elie successfully inflicts any damage
/// on the opposing minion, put 1 corruption counter on that minion." Her
/// strikes' damage landing (rules-digest §3.20), as it lands.
pub static ELIE_SANSARICQ: VampireDef = VampireDef {
    name: "Elie Sansaricq",
    printed: &[own(Stat::CorruptOnDamageOncePerCombat, 1, &[])],
    ..VAMP
};

/// "Sabbat: Allies and retainers cost Darlene 1 additional blood.
/// Sterile." Paid with the card's cost (Scout Youngwood's surcharge).
pub static DARLENE_KILLIAN: VampireDef = VampireDef {
    name: "Darlene Killian",
    printed: &[own(
        Stat::BloodCostMore,
        1,
        &[R::PlayedCard(CardFilter::AllyOrRetainer)],
    )],
    ..VAMP
};

/// "Sabbat: Dovey gets +1 stealth when employing retainers. Black Hand.
/// Sterile."
pub static DOVEY_EBFWE: VampireDef = VampireDef {
    name: "Dovey Ebfwe",
    printed: &[own(Stat::Stealth, 1, &[R::IsEmploy])],
    ..VAMP
};

/// "Independent: Evil Jensen can search your crypt for a vampire and move
/// them to your uncontrolled region as a +1 stealth action that costs 2
/// pool. She must burn 1 blood to attempt to block older vampires." The
/// pool paid as the action resolves (3.6); "older" by capacity, never an
/// ally (D30).
pub static EVIL_JENSEN: VampireDef = VampireDef {
    name: "Evil Jensen",
    printed: &[own(Stat::BlockToll, 1, &[R::OpponentOlder])],
    abilities: &[ModeDef {
        requires: &[R::PoolAtLeast(2), R::CryptNotEmpty],
        ..printed_action(
            None,
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::PayPool(2),
                Effect::CryptClanToUncontrolled {
                    clan: None,
                    blood: 0,
                    younger: false,
                    max_level: None,
                    scarce: false,
                    with: None,
                },
            ],
        )
    }],
    ..VAMP
};

/// "Camarilla: Federico gets 1 optional maneuver during the first round of
/// combat." Antón de Concepción's.
pub static FEDERICO_DI_PADUA: VampireDef = VampireDef {
    name: "Federico di Padua",
    abilities: &[MANEUVER_FIRST_ROUND],
    ..VAMP
};

/// "Sabbat: You can lock Fustuk to unlock a Tremere antitribu. Flight
/// [FLIGHT]. Tremere antitribu slave." Any Methuselah's, in torpor too;
/// from torpor (LSJ 20011022); an unlocked one is no target (rules-qa
/// 48.7: the lock would buy nothing); Flight generated.
pub static FUSTUK: VampireDef = VampireDef {
    name: "Fustuk",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetVampire,
                    R::TargetClan("Tremere antitribu"),
                    R::TargetLocked,
                ],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Host,
                &[R::HostUnlocked],
                &[Effect::LockHost, Effect::UnlockTarget],
            )
        },
        SLAVE_FIGHTS,
    ],
    ..VAMP
};

/// "Camarilla: As this Grotesque enters play, choose a location you control
/// not chosen for another Grotesque. Remove this Grotesque from the game if
/// you no longer control the location. Flight [FLIGHT]. Tremere slave.
/// Non-unique." Chosen before any contest (LSJ 20080526); none to choose,
/// removed at once (LSJ 20091216); Flight and non-unique generated.
pub static GROTESQUE: VampireDef = VampireDef {
    name: "Grotesque",
    abilities: &[SLAVE_FIGHTS],
    riders: &[Rider {
        hook: Hook::EntersPlay,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BindLocationOnEntry],
    }],
    ..VAMP
};

/// "Independent: If Harlan is diablerized, no blood hunt can be called. He
/// gets -1 intercept during non-bleed actions." Any diablerie of him,
/// Amaranth's too; a card bleed is a bleed.
pub static HARLAN_GRAVES: VampireDef = VampireDef {
    name: "Harlan Graves",
    printed: &[
        own(Stat::NoBloodHuntIfDiablerized, 1, &[]),
        own(Stat::Intercept, -1, &[R::NotBleed]),
    ],
    ..VAMP
};

/// "Sabbat: Helen cannot have or use equipment. Sterile." Enkidu's bar (LSJ
/// 20050315, LSJ 20010210); sterile generated.
pub static HELEN_FAIRCHILD: VampireDef = VampireDef {
    name: "Helen Fairchild",
    printed: &[own(Stat::NoEquipment, 1, &[])],
    ..VAMP
};

/// "Independent: During a bleed action, Hillanvale can burn 1 blood and
/// discard a card requiring Melpominee [mel] to get +1 bleed. She gets -1
/// intercept against non-Independent, non-Anarch vampires." Her own bleed,
/// before it resolves (ANK 20231124, LSJ 19970718), once (rules-qa 6.6).
pub static HILLANVALE: VampireDef = VampireDef {
    name: "Hillanvale",
    printed: &[own(
        Stat::Intercept,
        -1,
        &[
            R::OpponentVampire,
            R::OpponentSectIn(&[Sect::Camarilla, Sect::Sabbat, Sect::Laibon]),
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("mel"),
        }),
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[R::ActorActing, R::IsBleed, R::HostBloodAtLeast(1)],
            &[Effect::HostBurnBlood(1), bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Independent: During a bleed action, The Horde can lock to give another
/// acting infernal minion +1 bleed. Infernal. Non-unique." Any Methuselah's
/// (Toby's), a demon ally included (rules-digest §3.6); from torpor (LSJ
/// 20011022), before the bleed resolves (ANK 20231124); once (D7).
pub static THE_HORDE: VampireDef = VampireDef {
    name: "Horde, The",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring, Window::ReactionDuringAction],
            Actor::Host,
            &[R::HostUnlocked, R::OtherActingInfernal, R::IsBleed],
            &[Effect::LockActor, bleed(1, false)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Once each combat involving another vampire you control, Don
/// Caravelli can burn 1 blood to give that vampire 1 press." In the press
/// step (PIB 20150121); his controller's other vampire, not an ally; from
/// torpor too (D25).
pub static DON_CARAVELLI: VampireDef = VampireDef {
    name: "Don Caravelli",
    abilities: &[ability(
        &[Window::CombatPress],
        Actor::ForOwnCombatant,
        &[R::HostBloodAtLeast(1), R::ActorVampire, R::NotHost],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Press],
    )],
    ..VAMP
};

/// "Camarilla Prince of London: Ventrue in combat with John cannot strike:
/// combat ends. During the polling step of any referendum, he can discard a
/// card requiring Blood Sorcery [tha] to get +2 votes." The clan Ventrue
/// only; Rebekah's shape: once a referendum, locked too (ANK 20220705), a
/// card printing [tha] (rules-qa 15.2).
pub static DR_JOHN_DEE: VampireDef = VampireDef {
    name: "Dr. John Dee",
    printed: &[Printed {
        stat: Stat::NoCombatEnds,
        n: 1,
        to: PrintedTo::Opponent,
        per: Per::One,
        requires: &[R::ActorClan("Ventrue")],
    }],
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Discipline("tha"),
        }),
        limit: Some(Limit::PerReferendum),
        ..mode_of(
            &[Window::Referendum],
            Actor::Host,
            &[R::AnyPollingStep],
            &[Effect::AddVotes(2)],
        )
    }],
    ..VAMP
};

/// "Camarilla: Titled vampires get +1 bleed against you." Any Methuselah's,
/// the title read live as the bleed resolves (rules-qa 13.2).
pub static FREDDY_GAGE: VampireDef = VampireDef {
    name: "Freddy Gage",
    printed: &[Printed {
        stat: Stat::Bleed,
        n: 1,
        to: PrintedTo::Others,
        per: Per::One,
        requires: &[
            R::ActorTitleIn(&[TitleClass::Any]),
            R::TargetIsSourceController,
        ],
    }],
    ..VAMP
};

/// "Camarilla: Gotsdam can burn 1 blood to strike: combat ends. He treats
/// aggravated damage as normal damage in combat. Frenzy cards cannot be
/// played on him." The strike as often as paid; his own controller's
/// frenzy cards too (rules-digest §3.19).
pub static GOTSDAM: VampireDef = VampireDef {
    name: "Gotsdam, The Tired Warrior",
    printed: &[
        own(Stat::AggravatedAsNormal, 1, &[]),
        own(Stat::FrenzyImmune, 1, &[]),
    ],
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

/// "Camarilla: While you have the Edge, Gracetius can wake. +1 strength."
/// The wake cards' moments: another's action, its as-played window too,
/// never in combat (ANK 20210817); an option, not an obligation (TOM
/// 19951129); woken for the rest of the action.
pub static GRACETIUS: VampireDef = VampireDef {
    name: "Gracetius",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[mode_of(
        &[Window::Wake, Window::CardAsPlayed],
        Actor::Host,
        &[R::HasEdge, R::HostMayWake],
        &[Effect::Wake],
    )],
    ..VAMP
};

/// "Camarilla Prince of Berlin: Gustav can lock during the polling step of
/// any referendum to get +5 votes. +1 bleed." A blood hunt's too; none in
/// an automatic pass (PIB 20150105, LSJ 19980107).
pub static GUSTAV_BREIDENSTEIN: VampireDef = VampireDef {
    name: "Gustav Breidenstein",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::AnyPollingStep, R::HostUnlocked],
        Limit::PerReferendum,
        &[Effect::LockHost, Effect::AddVotes(5)],
    )],
    ..VAMP
};

/// "Camarilla primogen: Lock any younger vampire who attempted and failed
/// to block an undirected action (successful or not) Gwyedd performed,
/// after resolution." Gracis Nostinus's lock, as the after-resolution
/// window opens; an attempt failing while another blocks too.
pub static GWYEDD: VampireDef = VampireDef {
    name: "Gwyedd",
    printed: &[own(
        Stat::LockFailedYoungerBlockersAfterResolution,
        1,
        &[R::ActionUndirected],
    )],
    ..VAMP
};

/// "Camarilla: You can draw 1 card after Herbert performs a successful
/// equip action (discard down afterward)." Any equip action (rules-qa
/// 80.44); a fizzle too (ANK 20220218); once after it.
pub static HERBERT_WESTIN: VampireDef = VampireDef {
    name: "Herbert Westin",
    abilities: &[ability(
        &[Window::ActionAfterResolution],
        Actor::Host,
        &[R::ActorActing, R::IsEquipAction, R::ActionSuccessful],
        Limit::PerAction,
        &[Effect::DrawThenDiscardDown(1)],
    )],
    ..VAMP
};

/// "Camarilla: While Hiram is ready, actions to burn a location you control
/// cost 1 additional blood." Any minion's action, his own and his
/// Methuselah's included, a card's or a granted one (a location's own burn
/// action); an action cost as Marcellus's, his readiness read as announced
/// and as it resolves (rules-qa 42.1, 62.7).
pub static HIRAM_DEVRIES: VampireDef = VampireDef {
    name: "Hiram \"Hide\" DeVries",
    printed: &[
        own(
            Stat::ActionCost,
            1,
            &[R::ThisVampireReady, R::BurnsLocationYouControl],
        ),
        Printed {
            stat: Stat::ActionCost,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ThisVampireReady, R::BurnsLocationYouControl],
        },
    ],
    ..VAMP
};

/// "Independent: Once each combat, Dmitri can burn 1 blood to prevent all
/// damage from an opposing minion's strike. During an action, he can burn 1
/// blood to get +1 stealth. Blood cursed." The strike's damage only,
/// aggravated too, not offered without it pending (LSJ 20001114).
pub static DMITRI_BORODIN: VampireDef = VampireDef {
    name: "Dmitri Borodin",
    abilities: &[
        ability(
            &[Window::CombatDamagePrevention],
            Actor::Host,
            &[R::HostBloodAtLeast(1), R::StrikeDamagePending],
            Limit::PerCombat,
            &[Effect::HostBurnBlood(1), Effect::PreventStrikeDamage],
        ),
        STEALTH_FOR_BLOOD,
    ],
    ..VAMP
};

/// "Independent: Durga Syn can burn 1 blood to strike: steal equipment
/// with first strike. She does not lock for blocking an ally or a vampire
/// with capacity 4 or less." Any equipment, named with the strike, close
/// range (rules-qa 21.1); the capacity read as the block succeeds (D30).
pub static DURGA_SYN: VampireDef = VampireDef {
    name: "Durga Syn",
    printed: &[
        own(Stat::NoLockForBlocking, 1, &[R::OpponentAlly]),
        own(
            Stat::NoLockForBlocking,
            1,
            &[R::OpponentVampire, R::OpponentCapacityAtMost(4)],
        ),
    ],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Type(CardType::Equipment)),
                R::TargetOnOpposingCombatant,
            ],
        ),
        ..mode_of(
            &[Window::CombatStrikeDeclaration],
            Actor::Host,
            &[R::HostBloodAtLeast(1)],
            &[
                Effect::HostBurnBlood(1),
                Effect::Strike(StrikeKind::StealEquipment),
                Effect::FirstStrike,
            ],
        )
    }],
    ..VAMP
};

/// "Independent: Francis gets +1 strength in combat with a Toreador or
/// Toreador antitribu."
pub static FRANCIS_MILLINER: VampireDef = VampireDef {
    name: "Francis Milliner",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::AnyOf(&[
            &[R::OpponentClan("Toreador")],
            &[R::OpponentClan("Toreador antitribu")],
        ])],
    )],
    ..VAMP
};

/// "Independent: Ganesh gets +1 bleed against a Methuselah who controls a
/// ready Giovanni." The bleed's target as it resolves (rules-qa 50.3); the
/// clan named Giovanni, not Hecata (rules-qa 113.8).
pub static GANESH: VampireDef = VampireDef {
    name: "Ganesh",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Giovanni"],
            not: false,
        }],
    )],
    ..VAMP
};

const FOUNDED: &[R] = &[R::SourceFounderCountersAtLeast(4)];

/// "Independent: If any other Methuselah controls a Gehenna event during
/// your unlock phase, put 1 founder counter on Gwen. While she has 4 or more
/// founder counters, she gets [ANI][AUS][CHI][FOR], +1 bleed and +1
/// capacity." One counter an unlock phase, the condition read as it
/// resolves (rules-qa 6.1), from torpor too (D25).
pub static GWEN_BRAND: VampireDef = VampireDef {
    name: "Gwen Brand",
    printed: &[
        own(Stat::Bleed, 1, FOUNDED),
        own(Stat::Capacity, 1, FOUNDED),
    ],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::GehennaOfOthersInPlay(1)],
        effects: &[Effect::HostCounter(MinionCounter::Founder)],
    }],
    superior_while: Some(SuperiorWhile {
        disciplines: &["ani", "aus", "chi", "for"],
        requires: FOUNDED,
    }),
    ..VAMP
};

/// "Camarilla: Camarilla vampires must burn 1 blood to attempt to block
/// Hafsa. Banu Haqim get +1 bleed against you. Blood cursed." Any
/// Methuselah's, the sect and clan read live (D11, D13); never an ally.
pub static HAFSA_THE_WATCHER: VampireDef = VampireDef {
    name: "Hafsa, The Watcher",
    printed: &[
        Printed {
            stat: Stat::BlockToll,
            n: 1,
            to: PrintedTo::Opponent,
            per: Per::One,
            requires: &[R::ActorSectIn(&[Sect::Camarilla])],
        },
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Banu Haqim"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Independent: While Halim is ready, mummies you control get +1
/// stealth." Mummies by type line (rules-qa 115.1); a standing bonus (3.2).
pub static HALIM_BEY: VampireDef = VampireDef {
    name: "Halim Bey",
    printed: &[Printed {
        stat: Stat::Stealth,
        n: 1,
        to: PrintedTo::OthersControlled,
        per: Per::One,
        requires: &[R::ThisVampireReady, R::ActorSubtype(Label::Mummy)],
    }],
    ..VAMP
};

/// "Sabbat: Darvag can burn a location as a Ⓓ action. Black Hand." Diego
/// Giovanni's burn without its cost: directed at its controller, undirected
/// at his own (rules-qa 20.1); Black Hand generated (LSJ 20070322).
pub static DARVAG: VampireDef = VampireDef {
    name: "Darvag, The Butcher of Rus",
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

/// "Sabbat: During an action, each Sabbat vampire attempting to block
/// DeSalle can burn 1 blood to get +1 intercept. +1 stealth." Any
/// Methuselah's Sabbat vampire, its sect read live, once each action
/// (rules-qa 79.2), while its attempt needs intercept (rules-qa 3.2).
pub static DESALLE: VampireDef = VampireDef {
    name: "DeSalle",
    printed: &[
        own(Stat::Stealth, 1, &[]),
        own(
            Stat::AttemptingBurnsForIntercept,
            1,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Sabbat])],
        ),
    ],
    ..VAMP
};

/// "Sabbat. Black Hand: Dominique gets +1 strength in combat with Nosferatu
/// or Nosferatu antitribu." The opposing minion's clan, read live; Black
/// Hand generated.
pub static DOMINIQUE_SANTO_PAULO: VampireDef = VampireDef {
    name: "Dominique Santo Paulo",
    printed: &[
        own(Stat::Strength, 1, &[R::OpponentClan("Nosferatu")]),
        own(Stat::Strength, 1, &[R::OpponentClan("Nosferatu antitribu")]),
    ],
    ..VAMP
};

const JULIUS_STEALTH: ModeDef = ability(
    &[Window::ActionDuring],
    Actor::Host,
    &[
        R::ActorActing,
        R::ActionDirected,
        R::HostBloodAtLeast(1),
        R::StealthNeeded,
    ],
    Limit::PerAction,
    &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
);

/// "Sabbat: During a directed action, Julius can burn 1 blood to get +1
/// stealth. [MERGED] Archbishop of Atlanta: Julius gets +1 strength in
/// combat with a Camarilla vampire." (Advanced.) His own directed action,
/// when needed (rules-qa 3.2). Unmerged, the [MERGED] text does nothing
/// (`DR_JULIUS_SUTPHEN_MERGED`).
pub static DR_JULIUS_SUTPHEN_ADV: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    adv: true,
    abilities: &[JULIUS_STEALTH],
    ..VAMP
};

/// Merged Julius (rulebook "Advanced"): the base card's toll on younger
/// blockers, the advanced card's stealth, its [MERGED] strength and title
/// (Archbishop of Atlanta, `CryptCard::merged_title`).
pub static DR_JULIUS_SUTPHEN_MERGED: VampireDef = VampireDef {
    name: "Dr. Julius Sutphen",
    adv: true,
    printed: &[
        JULIUS_TOLL,
        own(
            Stat::Strength,
            1,
            &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
        ),
    ],
    abilities: &[JULIUS_STEALTH],
    ..VAMP
};

/// "Sabbat: Drusilla can take control of a ready Ventrue until the end of
/// the turn as a Ⓓ action that costs 2 blood." The Ailing Spirit's control
/// (rules-qa 113.45): another Methuselah's ready Ventrue, removed from the
/// game if its holder is ousted (LSJ 20081105).
pub static DRUSILLA_EUPHEMIA: VampireDef = VampireDef {
    name: "Drusilla Euphemia",
    abilities: &[ModeDef {
        requires: &[R::ActorBloodAtLeast(2)],
        ..printed_action(
            target(
                TargetKind::Minion,
                &[
                    R::NotControlled,
                    R::TargetVampire,
                    R::TargetClan("Ventrue"),
                    R::ActorReady,
                ],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(2),
                Effect::TakeControlOfTargetUntilEndOfTurn,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat bishop: If Eric is in torpor during any other Methuselah's
/// discard phase, you may burn the Edge to move him to your ready region."
/// Venere Carboni's move, no rescue.
pub static ERIC_KRESSIDA: VampireDef = VampireDef {
    name: "Eric Kressida",
    abilities: &[mode_of(
        &[Window::OthersDiscardPhase],
        Actor::Host,
        &[R::HostInTorpor, R::HasEdge],
        &[Effect::BurnEdge, Effect::HostLeavesTorpor],
    )],
    ..VAMP
};

/// "Sabbat Archbishop of Miami: While your prey controls no ready Camarilla
/// vampires, Fabrizia gets -2 votes." Her title's votes netted to none (PIB
/// 20150713), never below 0 (ANK 20251125).
pub static FABRIZIA_CONTRERAZ: VampireDef = VampireDef {
    name: "Fabrizia Contreraz",
    printed: &[own(
        Stat::Votes,
        -2,
        &[R::PreyControlsNoReadySect(Sect::Camarilla)],
    )],
    ..VAMP
};

/// "Sabbat: During a bleed action, Father Juan Carlos can burn 1 blood to
/// get -1 bleed and +1 stealth." His own bleed, while stealth is needed
/// (rules-qa 3.2); the -1 bleed as a reduction: the same total, the bleed
/// floored at 0 before it.
pub static FATHER_JUAN_CARLOS: VampireDef = VampireDef {
    name: "Father Juan Carlos",
    abilities: &[ability(
        &[Window::ActionDuring],
        Actor::Host,
        &[
            R::ActorActing,
            R::IsBleed,
            R::HostBloodAtLeast(1),
            R::StealthNeeded,
        ],
        Limit::PerAction,
        &[
            Effect::HostBurnBlood(1),
            Effect::ReduceBleed(1),
            Effect::AddStealth(1),
        ],
    )],
    ..VAMP
};

/// "Sabbat priscus: During the polling step of a political action, if
/// Gravitnir is ready, he can burn 1 blood to force the acting vampire to
/// abstain." Locked too, once each referendum (ANK 20220705); the votes and
/// ballots cast canceled (LSJ 20100311); none on an automatic pass (PIB
/// 20150105, LSJ 19980107).
pub static GRAVITNIR: VampireDef = VampireDef {
    name: "Gravitnir",
    abilities: &[ability(
        &[Window::Referendum],
        Actor::Host,
        &[R::PollingStep, R::HostReady, R::HostBloodAtLeast(1)],
        Limit::PerReferendum,
        &[Effect::HostBurnBlood(1), Effect::ActingAbstains],
    )],
    ..VAMP
};

/// "Sabbat: Giovanni get +1 bleed against you. +1 stealth." Any
/// Methuselah's Giovanni (not Hecata: rules-qa 121.54) bleeding his
/// controller as the bleed resolves (Bethany Ray's shape).
pub static HAROLD_ZETTLER: VampireDef = VampireDef {
    name: "Harold Zettler, Pentex Director",
    printed: &[
        own(Stat::Stealth, 1, &[]),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Giovanni"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Sabbat priscus: Damage from Hektor's hand strikes is aggravated. Baali
/// get +1 bleed against you." Bethany Ray's shape for the Baali.
pub static HEKTOR: VampireDef = VampireDef {
    name: "Hektor",
    printed: &[
        own(Stat::AggravatedHandStrikes, 1, &[]),
        Printed {
            stat: Stat::Bleed,
            n: 1,
            to: PrintedTo::Others,
            per: Per::One,
            requires: &[R::ActorClan("Baali"), R::TargetIsSourceController],
        },
    ],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you may move a card from your hand to
/// Hukros face down. You may look at the card at any time. Hukros may play
/// that card as if from your hand." One each unlock phase, as many as he
/// likes in all (LSJ 20070320-2); only by Hukros, never discarded, burned
/// with him; not replaced when played, not counted in the hand size (LSJ
/// 2006-10-10, 2006-10-04).
pub static HUKROS: VampireDef = VampireDef {
    name: "Hukros",
    abilities: &[ModeDef {
        terms: Some(Terms::Discard {
            n: 1,
            of: CardFilter::Any,
        }),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::StorePickedOnHost],
        )
    }],
    ..VAMP
};

/// "Sabbat: If you also control Greensleeves and he is ready, Humo may burn
/// a blood to give Greensleeves +1 stealth once each action." On his
/// action ("he" is Greensleeves, acting so ready), when needed.
pub static HUMO: VampireDef = VampireDef {
    name: "Humo",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionDuring],
            Actor::Host,
            &[
                R::OwnActing,
                R::ActingNamed("Greensleeves"),
                R::HostBloodAtLeast(1),
                R::StealthNeeded,
            ],
            &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Laibon: +1 strength."
pub static DELA_EDEN: VampireDef = VampireDef {
    name: "Dela Eden",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Demdemeh's retainer become "an animal ally with 1 strength and 1 bleed",
/// its starting life its printed one (LSJ 20051116-1).
static DEMDEMEH_ALLY: crate::state::Represent = crate::state::Represent {
    subtype: Label::Animal,
    life: None,
    strength: 1,
    bleed: 1,
    stealth: 0,
    named: false,
    rush: false,
};

/// "Laibon: If any Gehenna events are in play during your unlock phase,
/// you can move an animal retainer on Demdemeh to your ready region; it
/// becomes an animal ally with 1 strength and 1 bleed, and +1 strength
/// while it has 3 or more life." Once in the phase (D7), any Methuselah's
/// Gehenna event, from torpor too (D25). Its life counters kept, its
/// printed starting life remembered, its text and the effects on it
/// (Tainted Spring's) lost (LSJ 20051116-1, LSJ 20081213-3); moved, not
/// entering play: no entry riders, free to act (Jake Washington's).
pub static DEMDEMEH: VampireDef = VampireDef {
    name: "Demdemeh",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                R::TargetCard(CardFilter::Labeled(CardType::Retainer, Label::Animal)),
                R::TargetOnActor,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::GehennaInPlay(1)],
            &[Effect::TargetRetainerRepresents {
                of: &DEMDEMEH_ALLY,
                strength_at_life: (3, 1),
            }],
        )
    }],
    ..VAMP
};

/// "Laibon magaji: Eze gets 1 additional vote. Once each turn when Eze
/// successfully performs a non-hunt action, he unlocks after resolving that
/// action." Mandatory, the once spent even if the action unlocked him (LSJ
/// 20051211), each player's turn (ANK 20180719-4); a card hunt is a hunt
/// (D17); unlocked as the action ends (Cock Robin's). The bonus vote
/// counts for Political Struggle and Leadership Vacuum (ANK 20211009).
pub static EZE_THE_DEMON_PRINCE: VampireDef = VampireDef {
    name: "Eze, The Demon Prince",
    printed: &[
        own(Stat::Votes, 1, &[]),
        own(Stat::UnlockAfterNonHuntSuccess, 1, &[]),
    ],
    ..VAMP
};

/// "Laibon magaji: Any Laibon may take a Ⓓ action that costs 1 blood to
/// lock Falhu and cause him not to unlock as normal on his next unlock
/// phase." Any Methuselah's Laibon vampire, Falhu himself included (the
/// text excludes no one); directed only when another Methuselah's Laibon
/// takes it (rules-digest D12); the blood paid as it resolves (rules-qa
/// 42.1).
pub static FALHU_SHIBABA: VampireDef = VampireDef {
    name: "Falhu Shibaba",
    abilities: &[ModeDef {
        windows: &[Window::ActionDeclare],
        actor: Actor::AnyMethuselahsMinion,
        requires: &[R::ActorVampire, R::ActorSectIn(&[Sect::Laibon])],
        target: target(TargetKind::Minion, &[R::TargetIsHost]),
        terms: None,
        waives_needed: false,
        limit: None,
        effects: &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::PayBlood(1),
            Effect::LockTargetsSkipUnlock,
        ],
    }],
    ..VAMP
};

/// "Laibon: Ganhuru can prevent 1 non-aggravated damage each combat. If
/// Ubende is ready, you gain a pool whenever Ganhuru successfully bleeds
/// your prey." Never aggravated damage, even treated as normal (LSJ
/// 20040812-2, PIB 20130327); any Methuselah's Ubende (D11), read as the
/// bleed succeeds; the prey as resolved, a deflected bleed not (rules-qa
/// 50.3).
pub static GANHURU: VampireDef = VampireDef {
    name: "Ganhuru",
    abilities: &[ability(
        &[Window::CombatDamagePrevention],
        Actor::Host,
        &[R::NonAggravatedDamagePending],
        Limit::PerCombat,
        &[Effect::PreventNonAggravated(1)],
    )],
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[R::ReadyNamed("Ubende"), R::BleedAgainstPrey],
        effects: &[Effect::GainPool(1)],
    }],
    ..VAMP
};

/// "Sabbat: Gentha gets +1 bleed when bleeding a Methuselah who controls a
/// ready Ministry. Sterile." The bleed's target read live (a redirect
/// re-reads it). Sterile generated.
pub static GENTHA_SHALE: VampireDef = VampireDef {
    name: "Gentha Shale",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ministry"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Independent: Once each turn as another Giovanni announces an action or
/// strike requiring Necromancy [nec], Gualtiero can burn 1 blood to give
/// that action +1 stealth, even if stealth is not yet needed, or increase
/// the damage inflicted or blood burned by that action or strike by 1."
/// Any Methuselah's Giovanni (D11), each player's turn (ANK 20180719-4), one
/// use whichever branch (`Limit::PerTurnCard`, rules-qa 62.32); the strike
/// raised in its own kind (TOM 19960225), from out of the combat (Randall's)
/// in the windows after it is chosen; action blood-burn raised by
/// `ActionBurnPlus(1)` (Jar the Soul [NEC]).
pub static GUALTIERO_GHIBERTI: VampireDef = VampireDef {
    name: "Gualtiero Ghiberti",
    abilities: &[
        ModeDef {
            waives_needed: true,
            ..ability(
                &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
                Actor::Host,
                &[
                    R::HostBloodAtLeast(1),
                    R::OtherActingClan("Giovanni"),
                    R::ActionRequiresDiscipline("nec"),
                ],
                Limit::PerTurnCard,
                &[Effect::HostBurnBlood(1), Effect::AddStealth(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    R::TargetCombatant,
                    R::NotHost,
                    R::TargetClan("Giovanni"),
                    R::TargetStrikeRequiresDiscipline("nec"),
                ],
            ),
            ..ability(
                &[
                    Window::CombatStrikeAnnounced,
                    Window::CombatBeforeResolution,
                ],
                Actor::HostOutOfCombat,
                &[R::HostBloodAtLeast(1)],
                Limit::PerTurnCard,
                &[Effect::HostBurnBlood(1), Effect::TargetStrikeDamagePlus(1)],
            )
        },
        ability(
            &[Window::ActionAsAnnounced, Window::ReactionAsAnnounced],
            Actor::Host,
            &[
                R::HostBloodAtLeast(1),
                R::OtherActingClan("Giovanni"),
                R::ActionRequiresDiscipline("nec"),
                R::ActionBurnsBloodOrInflictsDamage,
            ],
            Limit::PerTurnCard,
            &[Effect::HostBurnBlood(1), Effect::ActionBurnPlus(1)],
        ),
    ],
    ..VAMP
};

/// "Camarilla Ventrue Justicar: If Democritus is ready, any Methuselah
/// contesting a card with you burns 1 extra pool to avoid yielding that
/// card. +1 bleed." A vampire's, an ally's or a library card's contest,
/// never a title's (RTR 19950509); read as the rival pays.
pub static DEMOCRITUS: VampireDef = VampireDef {
    name: "Democritus",
    printed: &[
        own(Stat::CardContestToll, 1, &[R::ThisVampireReady]),
        own(Stat::Bleed, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla Brujah Justicar: Once each combat, Don Cruez may burn 1 blood
/// to get one maneuver." Juggler's, used as the range is determined.
pub static DON_CRUEZ: VampireDef = VampireDef {
    name: "Don Cruez, The Idealist",
    abilities: &[ability(
        &[Window::CombatDetermineRange],
        Actor::Host,
        &[R::HostBloodAtLeast(1)],
        Limit::PerCombat,
        &[Effect::HostBurnBlood(1), Effect::Maneuver],
    )],
    ..VAMP
};

/// "Sabbat: During your discard phase, if any of your prey's ready vampires
/// are not at full capacity, move 1 blood from the blood bank to one of
/// those vampires and 1 blood from the blood bank to Doyle. +1 bleed."
/// Read as the discard phase's impulse leaves his controller (Afifa's), in
/// torpor too; his controller picks the prey's vampire.
pub static DOYLE_FINCHER: VampireDef = VampireDef {
    name: "Doyle Fincher",
    printed: &[own(Stat::Bleed, 1, &[])],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::PreyBelowCapacityVampireAndHostGainBlood(1)],
    }],
    ..VAMP
};

/// "Camarilla primogen: If Dr. Jest is unlocked at the start of your turn,
/// then during your unlock phase, you may make your prey discard one card
/// at random from his or her hand (and draw back up to his or her hand
/// size afterward)." Unlocked read as the turn begins, before anything
/// unlocks (Bartholomew's, rules-qa 102.4); in torpor too (LSJ 20011022).
pub static DR_JEST: VampireDef = VampireDef {
    name: "Dr. Jest",
    abilities: &[ModeDef {
        target: target(TargetKind::Seat, &[R::TargetPrey]),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostUnlockedAtTurnStart],
            &[Effect::TargetSeatDiscardsAtRandom(1)],
        )
    }],
    ..VAMP
};

/// "Advanced, Sabbat. Red List: Dylan gets +1 stealth when bleeding. +1
/// strength. Infernal." Red List and infernal generated. Merged:
/// `DYLAN_MERGED`.
pub static DYLAN_ADV: VampireDef = VampireDef {
    name: "Dylan",
    adv: true,
    printed: &[
        own(Stat::Stealth, 1, &[R::IsBleed]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla: Ebanezer may enter combat with a vampire of capacity below 4
/// controlled by your predator or prey as a +2 stealth Ⓓ action." The
/// capacity read live.
pub static EBANEZER_ROUSH: VampireDef = VampireDef {
    name: "Ebanezer Roush",
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::ControlledByPredatorOrPrey,
                R::ActorReady,
                R::TargetVampire,
                R::TargetCapacityAtMost(3),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(2),
            Effect::EnterCombatWithTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: Elihu inflicts +2 damage with melee weapons. His strikes
/// with melee weapons cannot be dodged. Infernal." Every strike from a
/// melee weapon, its ranged one too (LSJ 20091006, LSJ 20051220); a dodge
/// is played to no effect (LSJ 20030902-2). Infernal generated.
pub static ELIHU: VampireDef = VampireDef {
    name: "Elihu",
    printed: &[
        own(Stat::MeleeDamage, 2, &[]),
        own(Stat::MeleeWeaponStrikesUndodgeable, 1, &[]),
    ],
    ..VAMP
};

/// "Camarilla primogen: +1 strength."
pub static ELIOTT_SINCLAIR: VampireDef = VampireDef {
    name: "Eliott Sinclair, Virtuoso Thespian",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Sabbat Archbishop of Toronto: As a Ⓓ action, Ethan may steal a
/// Discipline master card from another vampire (moving the card to himself)
/// if he does not already possess the superior level of that Discipline."
/// Directed at the card's controller (LSJ 19970224), who becomes Ethan's
/// (LSJ 19990709); never one's own (rules-qa 90.4); a vampire's, in torpor
/// too.
pub static ETHAN_LOCKE: VampireDef = VampireDef {
    name: "Ethan Locke",
    abilities: &[steal_equipment(
        &[
            MASTER_DISCIPLINE_CARD,
            R::TargetOnVampire,
            R::NotHost,
            R::NotControlled,
            R::TargetDisciplineNotSuperiorOnActor,
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::StealTargetCard,
        ],
    )],
    ..VAMP
};

/// "Sabbat: Gillian cannot perform political actions." Bela's (rules-qa
/// 76.25).
pub static GILLIAN_KRADER: VampireDef = VampireDef {
    name: "Gillian Krader",
    printed: &[own(Stat::NoPoliticalActions, 1, &[])],
    ..VAMP
};

/// "Camarilla: While Grendel is ready, you may look at the top card of your
/// crypt." A standing look: his controller's view shows the top
/// (`GameState::crypt_top_seen_by`); not in torpor.
pub static GRENDEL: VampireDef = VampireDef {
    name: "Grendel the Worm-Eaten",
    printed: &[own(Stat::SeesOwnCryptTop, 1, &[R::ThisVampireReady])],
    ..VAMP
};

/// "Camarilla: During your discard phase, Gunther may burn 1 blood to
/// unlock." Ibn Khaldun's: once in the phase, from torpor too (LSJ
/// 20011022), not offered while unlocked (rules-qa 48.7).
pub static GUNTHER: VampireDef = VampireDef {
    name: "Gunther, Beast Lord",
    abilities: &[mode_of(
        &[Window::DiscardPhase],
        Actor::Host,
        &[R::HostLocked, R::HostBloodAtLeast(1)],
        &[Effect::HostBurnBlood(1), Effect::UnlockHost],
    )],
    ..VAMP
};

/// "Camarilla: Burn 1 pool each time Hasina goes into torpor." Thomas De
/// Lutrius's.
pub static HASINA_KESI: VampireDef = VampireDef {
    name: "Hasina Kesi",
    riders: &[Rider {
        hook: Hook::HostToTorpor,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TheirControllerBurnsPool(1)],
    }],
    ..VAMP
};

/// "Camarilla: If you gain pool from the Edge, you may move it to Heather
/// (instead of putting it in your pool)." The unlock phase's Edge pool
/// (`Interrupt::MayMoveEdgePool`), not pool from burning the Edge (LSJ
/// 19980526), in torpor too (LSJ 20011022).
pub static HEATHER_FLORENT: VampireDef = VampireDef {
    name: "Heather Florent, The Opportunist",
    printed: &[own(Stat::EdgePoolToHost, 1, &[])],
    ..VAMP
};

/// "Camarilla primogen: +1 bleed."
pub static HELENA_CASIMIR: VampireDef = VampireDef {
    name: "Helena Casimir",
    printed: &[own(Stat::Bleed, 1, &[])],
    ..VAMP
};

/// "Camarilla: +1 strength." Merged: `DANCIN_DANA_MERGED`.
pub static DANCIN_DANA: VampireDef = VampireDef {
    name: "Dancin' Dana",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// Merged Dancin' Dana: the base card's +1 strength and the advanced
/// card's "[MERGED] While Dancin' Dana is in combat, you get +1 hand
/// size.", read live; Anarch, the advanced card's sect (ANK 20180524).
pub static DANCIN_DANA_MERGED: VampireDef = VampireDef {
    name: "Dancin' Dana",
    adv: true,
    printed: &[
        own(Stat::Strength, 1, &[]),
        own(Stat::HandSize, 1, &[R::HostInCombat]),
    ],
    ..VAMP
};

/// "Advanced, Camarilla: Goratrix can burn a Tremere antitribu as a Ⓓ
/// action. [MERGED] Once each action, Goratrix may burn 1 blood to get an
/// additional +1 bleed." Any Methuselah's Tremere antitribu, ready or in
/// torpor, his own controller's undirected (D12); the clan re-read at
/// resolution. Unmerged, the [MERGED] text does nothing (`GORATRIX_MERGED`).
pub static GORATRIX_ADV: VampireDef = VampireDef {
    name: "Goratrix",
    adv: true,
    abilities: &[GORATRIX_BURN],
    ..VAMP
};

const GORATRIX_BURN: ModeDef = printed_action(
    target(
        TargetKind::Minion,
        &[R::TargetVampire, R::TargetClan("Tremere antitribu")],
    ),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::BurnTargetMinion,
    ],
);

/// Merged Goratrix: the base card's ranged steal and +1 bleed, the advanced
/// card's burn, the [MERGED] +1 bleed for 1 blood during his own bleed, once
/// each action (Sundervere's); Camarilla, the advanced card's sect, an
/// anarch token burned (ANK 20180524).
pub static GORATRIX_MERGED: VampireDef = VampireDef {
    name: "Goratrix",
    adv: true,
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[
        GORATRIX_STEAL,
        GORATRIX_BURN,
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

/// "Sabbat: Once each action, if Greta is ready and you are being bled by
/// an ally or a younger vampire, Greta may burn a blood to reduce the bleed
/// amount by one." Kaiser's frame (rules-qa 112.17): the bleed's current
/// target her controller; younger by capacity as her controller reads it
/// (D30); ready, locked or not (D28).
pub static GRETA_KIRCHER: VampireDef = VampireDef {
    name: "Greta Kircher",
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ReactionDuringAction],
            Actor::Host,
            &[
                R::HostReady,
                R::IsBleed,
                R::DirectedAtYou,
                R::ActingAllyOrYounger,
                R::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::ReduceBleed(1)],
        )
    }],
    ..VAMP
};

/// "Camarilla Brujah Inner Circle: +2 bleed." Title generated.
pub static GWENDOLYN: VampireDef = VampireDef {
    name: "Gwendolyn",
    printed: &[own(Stat::Bleed, 2, &[])],
    ..VAMP
};

/// "Sabbat cardinal: Hannibal can steal up to 2 blood from a Sabbat vampire
/// as a Ⓓ action." François Villon's steal (rules-qa 62.4: the amount at
/// resolution, among what the target has); any Methuselah's Sabbat vampire
/// but himself, ready or in torpor, his own controller's undirected; the
/// sect re-read at resolution. Merged: `HANNIBAL_MERGED`.
pub static HANNIBAL: VampireDef = VampireDef {
    name: "Hannibal",
    abilities: &[HANNIBAL_STEAL],
    ..VAMP
};

const HANNIBAL_STEAL: ModeDef = printed_action(
    target(
        TargetKind::Minion,
        &[
            R::TargetVampire,
            R::OtherThanActor,
            R::TargetSect(Sect::Sabbat),
        ],
    ),
    &[
        Effect::DeclareAction(ActionKind::Ability),
        Effect::StealBloodUpTo(2),
    ],
);

/// Merged Hannibal: the base card's steal, the advanced card's unlocks; no
/// [MERGED] clause.
pub static HANNIBAL_MERGED: VampireDef = VampireDef {
    name: "Hannibal",
    adv: true,
    abilities: &[HANNIBAL_STEAL, HANNIBAL_UNLOCK_OWN, HANNIBAL_UNLOCK_OTHERS],
    ..VAMP
};

/// "Camarilla Nosferatu Inner Circle: During your unlock phase, you may
/// look at a card in your prey's uncontrolled region. +2 bleed." Once in
/// the phase, from torpor too (D25); the card picked by position as the
/// look resolves (rules-qa 126.87), the look private; not offered with the
/// prey's region empty (rules-qa 122.139). Title generated.
pub static HARROD: VampireDef = VampireDef {
    name: "Harrod",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::PreyHasUncontrolled],
        &[Effect::LookAtPreyUncontrolled],
    )],
    ..VAMP
};

/// "Sabbat: While Henri is in combat, you get +1 hand size. Black Hand."
/// Merged Dancin' Dana's (rules-qa 125.59: read live); Black Hand
/// generated.
pub static HENRI_LAVENANT: VampireDef = VampireDef {
    name: "Henri Lavenant",
    printed: &[own(Stat::HandSize, 1, &[R::HostInCombat])],
    ..VAMP
};

/// "Sabbat: After resolution of an action, you can move a combat card Henry
/// played during that action from your ash heap to the top of your
/// library." Any action he played a combat card in, a blocked one after its
/// combats; played as a combat card only (LSJ 20031221), canceled too
/// (Marthe Dizier's record); one card, once after the action (rules-qa
/// 16.1); from torpor too (D25).
pub static HENRY_TAYLOR: VampireDef = VampireDef {
    name: "Henry Taylor",
    abilities: &[ModeDef {
        terms: Some(Terms::ActionCombatPlayedAshCard),
        limit: Some(Limit::PerAction),
        ..mode_of(&[Window::ActionAfterResolution], Actor::Host, &[], &[])
    }],
    ..VAMP
};

/// "Camarilla: If Damaskenos becomes the Prince of Cairo, each ready Ministry
/// burns 1 blood. If he becomes the Malkavian Justicar, each ready Ministry
/// burns 2 blood." As he becomes the title's effective holder: gained
/// uncontested, or its contest resolved to him (rules-qa 76.3, rules-digest
/// §3.15); any Methuselah's ready Ministry (D11).
pub static DAMASKENOS: VampireDef = VampireDef {
    name: "Damaskenos, Herald of Leandro",
    riders: &[
        Rider {
            hook: Hook::HostGainsTitle(Title::Prince("Cairo")),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ReadyOfClanBurnBlood {
                clan: "Ministry",
                n: 1,
            }],
        },
        Rider {
            hook: Hook::HostGainsTitle(Title::Justicar("Malkavian")),
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::ReadyOfClanBurnBlood {
                clan: "Ministry",
                n: 2,
            }],
        },
    ],
    ..VAMP
};

/// "Sabbat: After Doctor Streck successfully bleeds, the target Methuselah
/// discards 1 card at random." For 1 or more, the bled Methuselah after
/// redirects (rules-qa 50.3), the card replaced at once.
pub static DOCTOR_STRECK: VampireDef = VampireDef {
    name: "Doctor Streck",
    riders: &[Rider {
        hook: Hook::OwnBleedSuccessful,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::TargetSeatDiscardsAtRandom(1)],
    }],
    ..VAMP
};

/// "Advanced, Sabbat: During your unlock phase, you may burn a location you
/// control to gain X pool, where X is the cost of that location. [MERGED]
/// Anarch Baron of Paris." X its cost, blood or pool (LSJ 20061207), less
/// Therbold Realty's standing reduction (LSJ 20091124). Merged:
/// `DOMINIQUE_MERGED`.
pub static DOMINIQUE_ADV: VampireDef = VampireDef {
    name: "Dominique",
    adv: true,
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[R::Controlled, R::TargetCard(CardFilter::Location)],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[],
            &[Effect::GainPoolTargetCardCost, Effect::BurnTargetCard],
        )
    }],
    ..VAMP
};

/// "Sabbat cardinal: As a Ⓓ action, Donatien may bleed any Methuselah who has
/// attempted an unsuccessful bleeding action since your last turn. +1
/// bleed." Blocked or failed, by any minion of that Methuselah's (LSJ
/// 19990427); never his own (LSJ 20030929); the prey through his normal
/// bleed.
pub static DONATIEN: VampireDef = VampireDef {
    name: "Donatien",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[ModeDef {
        target: Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[
                R::NotSelf,
                R::NotPrey,
                R::TargetSeatFailedBleedSinceYourLastTurn,
            ],
        }),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::Host,
            &[],
            &[Effect::DeclareAction(ActionKind::Bleed)],
        )
    }],
    ..VAMP
};

/// "Camarilla Prince of Dublin: Any vampire blocking Dónal burns 1 blood
/// (before combat begins, if any)." At once on the block, combat or not; an
/// empty blocker still blocks and burns nothing (TOM 19951215-1, RTR
/// 19960530); an ally burns nothing. The G6 card: `DONAL_OCONNOR_G6`.
pub static DONAL_OCONNOR_G2: VampireDef = VampireDef {
    name: "Dónal O'Connor",
    group: Some(2),
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerBurnsBlood {
            n: 1,
            younger_only: false,
        }],
    }],
    ..VAMP
};

/// "Camarilla primogen: Elisabetta gets +1 bleed when bleeding a Methuselah
/// who controls a ready Ministry." Primogen generated.
pub static ELISABETTA_ROMANO: VampireDef = VampireDef {
    name: "Elisabetta Romano",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadyClan {
            clans: &["Ministry"],
            not: false,
        }],
    )],
    ..VAMP
};

/// "Camarilla Tremere Inner Circle: Etrius may steal up to 3 blood from a
/// Tremere vampire as a +1 stealth Ⓓ action. +2 bleed." Any Methuselah's
/// Tremere, torpid too, never himself; the amount at resolution (rules-qa
/// 62.4).
pub static ETRIUS: VampireDef = VampireDef {
    name: "Etrius",
    printed: &[own(Stat::Bleed, 2, &[])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetClan("Tremere"),
                R::OtherThanActor,
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::StealBloodUpTo(3),
        ],
    )],
    ..VAMP
};

/// "Independent. 2 votes (titled): If Ezmerelda is ready during your unlock
/// phase, you can remove her from the game to gain 11 pool. +1 bleed."
/// Once in the phase (rules-qa 6.6), ready as used: not from torpor;
/// removed, then 11 pool (Philippe de Marseilles's). Title generated,
/// kept through a sect change (LSJ 20010714).
pub static EZMERELDA: VampireDef = VampireDef {
    name: "Ezmerelda",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[R::HostReady],
        &[Effect::RemoveHostFromGame, Effect::GainPool(11)],
    )],
    ..VAMP
};

/// "Independent: Ferox can enter combat with a Nosferatu controlled by
/// another Methuselah as a Ⓓ action. Younger vampires must burn 1 blood to
/// attempt to block Ferox. Ferox cannot commit diablerie. Flight [FLIGHT]."
/// A ready Nosferatu (rules-qa 17.3); Mithras's toll (41.3, 42.4); Flight
/// generated. Merged: `FEROX_THE_ROCK_LORD_MERGED`.
pub static FEROX_THE_ROCK_LORD: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    printed: &[JULIUS_TOLL, own(Stat::CannotDiablerize, 1, &[])],
    abilities: &[enter_combat(&[
        R::NotControlled,
        R::ActorReady,
        R::TargetClan("Nosferatu"),
    ])],
    ..VAMP
};

/// Merged Ferox: the base card's Nosferatu rush, block toll and diablerie
/// bar, the advanced card's sorcery bar, and "[MERGED] Ferox gets +1
/// intercept when attempting to block directed actions."
pub static FEROX_THE_ROCK_LORD_MERGED: VampireDef = VampireDef {
    name: "Ferox, The Rock Lord",
    adv: true,
    printed: &[
        JULIUS_TOLL,
        FEROX_THE_ROCK_LORD_ADV.printed[0],
        FEROX_THE_ROCK_LORD_ADV.printed[1],
        own(Stat::CannotDiablerize, 1, &[]),
        own(Stat::Intercept, 1, &[R::ActionDirected]),
    ],
    abilities: FEROX_THE_ROCK_LORD.abilities,
    ..VAMP
};

/// "Independent: Fida'i do not unlock as normal. During your unlock phase,
/// any ready Banu Haqim you control with capacity 7 or more can burn 1
/// blood to unlock this Fida'i. Blood cursed. Non-unique." Once each unlock
/// phase per copy (rules-qa 6.6), offered while locked; the payer locked
/// or not (D28), its capacity read live (D30); Fida'i in torpor too (D25).
/// Blood cursed and non-unique generated.
pub static FIDAI: VampireDef = VampireDef {
    name: "Fida'i",
    printed: &[own(Stat::DoesNotUnlock, 1, &[])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                R::Controlled,
                R::NotHost,
                R::ActorReady,
                R::TargetClan("Banu Haqim"),
                R::TargetCapacityAtLeast(7),
                R::BloodAtLeast(1),
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseOwn],
            Actor::Host,
            &[R::HostLocked],
            &[Effect::TargetBurnsBlood(1), Effect::UnlockHost],
        )
    }],
    ..VAMP
};

/// "Camarilla Tremere Slave: Fidus gets +1 stealth on undirected actions.
/// -1 strength. Flight [FLIGHT]." A card's undirected action too; slave
/// (rulebook "Slave"); Flight generated.
pub static FIDUS: VampireDef = VampireDef {
    name: "Fidus, The Shrunken Beast",
    printed: &[
        own(Stat::Stealth, 1, &[R::ActionUndirected]),
        own(Stat::Strength, -1, &[]),
    ],
    abilities: &[SLAVE_FIGHTS],
    ..VAMP
};

/// "Independent: Cards requiring Chimerstry [chi] cost Gabrin 1 fewer
/// blood. He can lock an ally or a younger vampire as a +1 stealth Ⓓ
/// action." The cards played using [chi] (rules-digest D29); any
/// Methuselah's ally or younger vampire, his own undirected (D12), locked or
/// in torpor too (Thomas Arturo's, rules-qa 112.27).
pub static GABRIN: VampireDef = VampireDef {
    name: "Gabrin",
    printed: &[own(
        Stat::BloodCostOff,
        1,
        &[R::PlayedRequiresDiscipline("chi")],
    )],
    abilities: &[printed_action(
        target(TargetKind::Minion, &[R::AllyOrYounger]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::AddStealth(1),
            Effect::LockTarget,
        ],
    )],
    ..VAMP
};

/// "Independent: During your master phase, Gaspare can burn 2 blood to move
/// a vampire from your ash heap to the top of your crypt. +1 strength." No
/// master phase action, no action (LSJ 19970724); once in the phase
/// (rules-qa 6.6), in torpor too (D25); the vampire named as used (D1).
pub static GASPARE_GIOVANNI: VampireDef = VampireDef {
    name: "Gaspare Giovanni",
    printed: &[own(Stat::Strength, 1, &[])],
    abilities: &[ModeDef {
        terms: Some(Terms::OwnAshVampire),
        ..mode_of(
            &[Window::MasterPhase],
            Actor::Host,
            &[R::OwnAshVampire, R::HostBloodAtLeast(2)],
            &[Effect::HostBurnBlood(2)],
        )
    }],
    ..VAMP
};

/// "Independent: Gaël can never have more than 1 intercept; any additional
/// intercept she gains is lost." Her own total, every source summed, at
/// most 1 (a joint attempt's partner's intercept still added).
pub static GAEL_PILET: VampireDef = VampireDef {
    name: "Gaël Pilet",
    printed: &[own(Stat::InterceptCap, 1, &[])],
    ..VAMP
};

/// "Independent: Gillespi gets +1 bleed against a Methuselah who controls a
/// ready Camarilla vampire." The bled Methuselah's, read live (Lille
/// Haake's, rules-qa 109.37).
pub static GILLESPI_GIOVANNI: VampireDef = VampireDef {
    name: "Gillespi Giovanni",
    printed: &[own(
        Stat::Bleed,
        1,
        &[R::TargetSeatControlsReadySect {
            sect: Sect::Camarilla,
            not: false,
        }],
    )],
    ..VAMP
};

/// "Sabbat priscus: Gisela can burn an uncontrolled minion in your prey's
/// uncontrolled region as a Ⓓ action that costs X blood, where X is the
/// amount of blood on that card, any blood on that card is returned to
/// your prey's pool." The card named by position as announced (D1), only
/// one she can pay for; X read as it resolves, grown unpayable a fizzle,
/// her blood paid as far as it goes (rules-qa 3.6, 117.1); X = 0
/// free (LSJ 20040608); to its owner's ash heap, not burned from play (LSJ
/// 20020208, LSJ 20060306). Priscus generated.
pub static GISELA_HARDEN: VampireDef = VampireDef {
    name: "Gisela Harden, The Winnower",
    abilities: &[ModeDef {
        requires: &[R::PreySlotAffordable],
        ..printed_action(
            target(TargetKind::Seat, &[R::TargetPrey]),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BurnNamedSlotForItsBlood,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat priscus: Gustav can remove a bishop's or archbishop's title as a
/// Ⓓ action. +1 bleed." Any Methuselah's bishop or archbishop, his own
/// undirected (D12), read live (re-checked at resolution); Sonja Blue's
/// removal. Priscus generated.
pub static GUSTAV_MALLENHOUS: VampireDef = VampireDef {
    name: "Gustav Mallenhous",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[printed_action(
        target(
            TargetKind::Minion,
            &[
                R::TargetVampire,
                R::TargetTitleIn(&[TitleClass::Bishop, TitleClass::Archbishop]),
            ],
        ),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::TargetLosesTitle,
        ],
    )],
    ..VAMP
};

/// "Sabbat: During your unlock phase, you can move 1 blood from Haakon to
/// any Gangrel or Gangrel antitribu in your uncontrolled region. Haakon can
/// take an action to move 1 blood from the blood bank to any unlocked
/// vampire." The move once in the phase (rules-qa 6.6), from torpor too
/// (D25); the action at any Methuselah's unlocked vampire but himself,
/// directed at another's (D12), fizzling at one locked by resolution (ANK
/// 20210124).
pub static HAAKON_MORTENSEN: VampireDef = VampireDef {
    name: "Haakon Mortensen",
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[R::AnyOf(&[
                    &[R::TargetClan("Gangrel")],
                    &[R::TargetClan("Gangrel antitribu")],
                ])],
            ),
            ..mode_of(
                &[Window::UnlockPhaseOwn],
                Actor::Host,
                &[R::HostBloodAtLeast(1)],
                &[Effect::HostBloodToUncontrolledTarget(1)],
            )
        },
        printed_action(
            target(
                TargetKind::Minion,
                &[R::TargetVampire, R::OtherThanActor, R::TargetUnlocked],
            ),
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::BloodToTarget(1),
            ],
        ),
    ],
    ..VAMP
};

/// "Independent: +1 strength."
pub static HADRIAN_GARRICK: VampireDef = VampireDef {
    name: "Hadrian Garrick",
    printed: &[own(Stat::Strength, 1, &[])],
    ..VAMP
};

/// "Independent: Danny gets +1 strength in combat with a younger vampire."
/// Capacity read live (D30); an ally is no younger vampire.
pub static DANNY_LARKSHILL: VampireDef = VampireDef {
    name: "Danny Larkshill",
    printed: &[own(Stat::Strength, 1, &[R::OpponentYounger])],
    ..VAMP
};

/// "Independent: Darius can look at 1 random card from another Methuselah's
/// hand as a Ⓓ action; if it is an equipment or retainer card, put it on
/// Darius (ignore requirements and cost)." Never his controller's hand (TOM
/// 19960302); picked at random as it resolves (PIB 20120725); put on, not
/// equipped, its owner's still; one he cannot hold burned without cost to
/// its owner's ash heap (TOM 19950407, RTR 19970425); a retainer at its
/// basic version (RTR); its owner replaces it.
pub static DARIUS_STYX: VampireDef = VampireDef {
    name: "Darius Styx",
    abilities: &[printed_action(
        Some(TargetSpec {
            kind: TargetKind::Seat,
            filter: &[R::NotSelf],
        }),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::RandomTargetHandCardOntoActor,
        ],
    )],
    ..VAMP
};

/// "Independent: Dedefra gets +1 strength in combat with a Camarilla
/// vampire." The sect read live.
pub static DEDEFRA: VampireDef = VampireDef {
    name: "Dedefra",
    printed: &[own(
        Stat::Strength,
        1,
        &[R::OpponentVampire, R::OpponentSectIn(&[Sect::Camarilla])],
    )],
    ..VAMP
};

/// "Independent: Delilah gets -1 intercept against older vampires." The
/// acting vampire's capacity, live (D30).
pub static DELILAH_MONROE: VampireDef = VampireDef {
    name: "Delilah Monroe",
    printed: &[own(Stat::Intercept, -1, &[R::OpponentOlder])],
    ..VAMP
};

/// "Sabbat: During your unlock phase, if Egothha is ready, your prey burns
/// the top card of his or her library, and if that card is a master card,
/// Egothha gains 1 blood." Mandatory (LSJ 20020325); ready read as it
/// resolves; the prey read then (rules-qa 124.42); by printed type.
pub static EGOTHHA: VampireDef = VampireDef {
    name: "Egothha",
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[R::HostReady],
        effects: &[Effect::PreyBurnsLibraryTopHostGainsIf {
            of: CardType::Master,
            blood: 1,
        }],
    }],
    ..VAMP
};

/// Enzo Giovanni's block: Anneke's, during another Methuselah's vampire's
/// political action.
const ENZO_BLOCKS: Printed = own(Stat::BlocksAnyVampire, 1, &[R::IsPolitical]);

/// Enzo Giovanni's intercept: political actions of no prince, justicar or
/// Inner Circle member, the title read live.
const ENZO_INTERCEPT: Printed = own(
    Stat::Intercept,
    1,
    &[
        R::IsPolitical,
        R::OpponentTitleNotIn(&[
            TitleClass::Prince,
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ]),
    ],
);

/// "Independent: Enzo ignores the normal prey or predator restrictions for
/// blocking actions while a vampire controlled by another Methuselah is
/// performing a political action. He gets +1 intercept during political
/// actions not performed by a prince, justicar, or Inner Circle member."
/// Only who may block lifted (RTR 20020501, LSJ 20041203). Merged:
/// `ENZO_GIOVANNI_MERGED`.
pub static ENZO_GIOVANNI: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    printed: &[ENZO_BLOCKS, ENZO_INTERCEPT],
    ..VAMP
};

/// Merged Enzo: the base card's blocks and intercept, the advanced card's
/// polling votes, and "[MERGED] If a referendum fails, your prey burns 1
/// pool.": any referendum held and failed, never one canceled (rules-qa
/// 126.115, 125.79), the prey read then (124.42).
pub static ENZO_GIOVANNI_MERGED: VampireDef = VampireDef {
    name: "Enzo Giovanni, Pentex Board of Directors",
    adv: true,
    printed: &[ENZO_BLOCKS, ENZO_INTERCEPT],
    abilities: ENZO_GIOVANNI_ADV.abilities,
    riders: &[Rider {
        hook: Hook::AnyReferendumFailed,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::PreyBurnsPool(1)],
    }],
    ..VAMP
};

/// "Sabbat: Erinyi gets -1 strength in combat with a Gangrel antitribu.
/// Flight [FLIGHT]." The clan read live; Flight generated.
pub static ERINYI: VampireDef = VampireDef {
    name: "Erinyi",
    printed: &[own(
        Stat::Strength,
        -1,
        &[R::OpponentClan("Gangrel antitribu")],
    )],
    ..VAMP
};

/// "Independent: While Angra is ready, your prey gets -1 hand size. During a
/// non-bleed action, he can burn the Edge to get +1 stealth. Infernal."
/// Tomaine's prey hand, read live, not in torpor (D25); the stealth on his
/// own action, when needed (Osric's; D15), any non-bleed action, an action
/// card's too (LSJ 20100527); the Edge his Methuselah's. Infernal
/// generated.
pub static HIGH_PRIEST_ANGRA_MAINYU: VampireDef = VampireDef {
    name: "High Priest Angra Mainyu",
    printed: &[own(Stat::PreyHandSize, -1, &[R::ThisVampireReady])],
    abilities: &[ModeDef {
        limit: Some(Limit::PerAction),
        ..mode_of(
            &[Window::ActionStealthIntercept],
            Actor::Host,
            &[R::ActorActing, R::NotBleed, R::HasEdge, R::StealthNeeded],
            &[Effect::BurnEdge, Effect::AddStealth(1)],
        )
    }],
    ..VAMP
};

/// "Sabbat: Howler gets 1 optional maneuver each combat. She cannot use
/// weapons. +1 strength. Sterile." She holds and equips weapons, never uses
/// them (LSJ 20100321): their strikes, abilities and passive effects
/// barred, their riders not (rules-qa 127.113, 127.17); a Ghoul Retainer on
/// her uses one (LSJ 20040607). Sterile generated.
pub static HOWLER: VampireDef = VampireDef {
    name: "Howler",
    printed: &[
        own(Stat::CannotUseWeapons, 1, &[]),
        own(Stat::Strength, 1, &[]),
    ],
    abilities: &[MANEUVER_EACH_COMBAT],
    ..VAMP
};

/// "Independent: If Huitzilopochtli is ready during your master phase, you
/// can burn 1 pool to get +1 master phase action. Infernal. +1 bleed."
/// Once each master phase (D7), ready only; the last pool payable (D3).
/// Infernal generated.
pub static HUITZILOPOCHTLI: VampireDef = VampireDef {
    name: "Huitzilopochtli",
    printed: &[own(Stat::Bleed, 1, &[])],
    abilities: &[mode_of(
        &[Window::MasterPhase],
        Actor::Host,
        &[R::HostReady, R::PoolAtLeast(1)],
        &[Effect::PayPool(1), Effect::GainMasterPhaseAction],
    )],
    ..VAMP
};

const HUSAMETTIN_BURNED: &[R] = &[R::ActorBurnedContracted, R::LibraryAtLeast(1)];

const HUSAMETTIN_SEARCH: &[Effect] = &[Effect::SearchDisciplineMaster {
    to_target: false,
    library_only: true,
}];

/// "Independent: After Husamettin burns a vampire with a contract on them,
/// you can search your library for a master Discipline card and put it on
/// him (shuffle afterward). Blood cursed." Monty Coven's burns, the contract
/// read as the victim burned; put, not played: one he can take (LSJ
/// 20040730); library only, not offered empty (rules-qa 122.213). Blood
/// cursed generated.
pub static HUSAMETTIN: VampireDef = VampireDef {
    name: "Husamettin",
    abilities: &[
        monty(
            &[Window::CombatEndOfRound],
            HUSAMETTIN_BURNED,
            HUSAMETTIN_SEARCH,
        ),
        monty(MONTY_BURNS, HUSAMETTIN_BURNED, HUSAMETTIN_SEARCH),
    ],
    ..VAMP
};

/// "Sabbat: As a Ⓓ action, Dominique may put a vandal counter on a
/// location. If a location has a number of vandal counters equal to its
/// cost (or 1 vandal counter if it has no cost), burn it." Any Methuselah's
/// location, a locquipment too, her own undirected (Karmenita's); its cost
/// Therbold Realty's reduction counted (rules-qa 126.7), read live while she
/// is in play (LSJ 20001118). Merged: `DOMINIQUE_MERGED`.
pub static DOMINIQUE: VampireDef = VampireDef {
    name: "Dominique",
    printed: &[own(Stat::VandalBurns, 1, &[])],
    abilities: &[printed_action(
        target(TargetKind::Card, &[R::TargetCard(CardFilter::Location)]),
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::VandalCounterOnTargetCard,
        ],
    )],
    ..VAMP
};

/// Merged Dominique (rulebook "Advanced"): the base card's vandal action
/// and burn, the advanced card's unlock-phase burn for pool; Anarch Baron of
/// Paris, the [MERGED] title (`CryptCard::merged_title`).
pub static DOMINIQUE_MERGED: VampireDef = VampireDef {
    name: "Dominique",
    adv: true,
    printed: DOMINIQUE.printed,
    abilities: &[DOMINIQUE.abilities[0], DOMINIQUE_ADV.abilities[0]],
    ..VAMP
};

/// "Sabbat: Dragos does not burn blood to pay the cost of combat cards he
/// plays." Helena's waiver on a card played as a combat card (Adana's,
/// rules-qa 62.2), any X; never a "burn blood" effect of the card's text
/// (LSJ 20090107, ANK 20210226).
pub static DRAGOS: VampireDef = VampireDef {
    name: "Dragos",
    printed: &[own(Stat::BloodCostOff, i8::MAX, &[R::PlayedAsCombat])],
    ..VAMP
};

/// "Sabbat: +1 bleed." Merged: `DYLAN_MERGED`.
pub static DYLAN: VampireDef = VampireDef {
    name: "Dylan",
    printed: RODOLFO.printed,
    ..VAMP
};

/// Merged Dylan (rulebook "Advanced"): the base card's +1 bleed, the
/// advanced card's stealth on bleeds and +1 strength; Red List and infernal
/// generated.
pub static DYLAN_MERGED: VampireDef = VampireDef {
    name: "Dylan",
    adv: true,
    printed: &[
        own(Stat::Bleed, 1, &[]),
        own(Stat::Stealth, 1, &[R::IsBleed]),
        own(Stat::Strength, 1, &[]),
    ],
    ..VAMP
};

/// "Sabbat bishop: Ellen can enter combat with any locked minion controlled
/// by your predator or prey as a Ⓓ action." Glycon's on Ebanezer's
/// neighbours, re-checked as it resolves: unlocked by then, a fizzle (ANK
/// 20210124). Bishop generated.
pub static ELLEN_FENCE: VampireDef = VampireDef {
    name: "Ellen Fence, the Tracker",
    abilities: &[enter_combat(&[
        R::ControlledByPredatorOrPrey,
        R::ActorReady,
        R::TargetLocked,
    ])],
    ..VAMP
};

/// "Sabbat: Any Gangrel antitribu can enter combat with Huang as a Ⓓ
/// action." Margarite's: another Methuselah's Gangrel antitribu, an action
/// requiring one (LSJ 20080604), Huang ready (rules-qa 122.118).
pub static HUANG_BLOOD_CULTIST: VampireDef = VampireDef {
    name: "Huang, Blood Cultist",
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[R::TargetIsHost, R::NotControlled, R::ActorReady],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::OtherMethuselahsMinion,
            &[R::ActorVampire, R::ActorClan("Gangrel antitribu")],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..VAMP
};

/// "Sabbat: Hugo gets -1 intercept against Lasombra and Tzimisce." Richard
/// Tauber's (rules-qa 80.2).
pub static HUGO: VampireDef = VampireDef {
    name: "Hugo",
    printed: RICHARD_TAUBER.printed,
    ..VAMP
};
