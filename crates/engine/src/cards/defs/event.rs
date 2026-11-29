//! Card definitions: `event` shard.

use super::*;

/// "Inquisition. Requires a ready imbued in play. Whenever there are any
/// ready imbued in play, any action to put a vampire or ghoul in play or to
/// add counters to an uncontrolled vampire gets -1 stealth and costs an
/// additional blood or life." Read live; conditional counters too (LSJ
/// 20060414, ANK 20240118-2).
pub static BLOOD_CULT_AWARENESS_NETWORK: CardDef = CardDef {
    name: "Blood Cult Awareness Network",
    modes: &[event(
        &[Requirement::ReadyImbuedInPlay],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::VampireMakingTaxed),
        ],
    )],
    ..CARD
};

/// An event put in play with a discard phase action (rulebook "Event
/// Cards"): once each discard phase, once each game (engine-checked).
const fn event(requires: &'static [Requirement], effects: &'static [Effect]) -> ModeDef {
    ModeDef {
        windows: &[Window::DiscardPhase],
        actor: Actor::Methuselah,
        requires,
        target: None,
        terms: None,
        waives_needed: false,
        limit: None,
        effects,
    }
}

/// "After another Gehenna event is played, burn 1 counter from this card."
const GEHENNA_COUNTDOWN: Rider = Rider {
    hook: Hook::GehennaPlayed,
    scope: RiderScope::Every,
    requires: &[],
    effects: &[Effect::RemoveCounter(1)],
};

/// "Inconnu. Do not replace until your next unlock phase. Minion cards that
/// change the target of a bleed action cost +1 blood or life." Replaced
/// before cards unlock (ANK 20200129, LSJ 20091208, RTR 19951017).
pub static NARROW_MINDS: CardDef = CardDef {
    name: "Narrow Minds",
    delayed_replacement: Some(Until::NextUnlockPhase),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::RedirectCardsCost(1)),
        ],
    )],
    ..CARD
};

/// "Gehenna. Do not replace until a vampire moves from torpor to the ready
/// region. Actions performed by vampires in torpor cost +1 blood. Rescuing
/// an older vampire from torpor costs +1 blood." Not replaced before the
/// condition, burned or not (LSJ 20080805).
pub static TORPID_BLOOD: CardDef = CardDef {
    name: "Torpid Blood",
    delayed_replacement: Some(Until::LeavesTorpor),
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::TorpidBlood)],
    )],
    ..CARD
};

/// "Gehenna. Requires 1 or more other Gehenna events in play. Do not
/// replace until a vampire commits diablerie. Cards requiring 1 or more
/// Disciplines at the superior level cost +1 blood. Vampires who commit
/// diablerie ignore this effect until a Gehenna event is played." Paid
/// with the normal cost (ANK 20190625); the requirement read as it is
/// played only (PIB 20121031).
pub static SLOW_WITHERING: CardDef = CardDef {
    name: "Slow Withering, The",
    delayed_replacement: Some(Until::Diablerie),
    modes: &[event(
        &[Requirement::GehennaInPlay(1)],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::SuperiorCardsCost(1)),
        ],
    )],
    ..CARD
};

/// "Gehenna. Do not replace until a vampire commits diablerie. During an
/// action, cards minions play requiring 1 or more Disciplines are not
/// replaced until the end of that action or until a Methuselah's hand is
/// empty (whichever comes first). Vampires who commit diablerie ignore
/// this effect until a Gehenna event is played." During any action (ANK
/// 20201015); several held cards are drawn one at a time (ANK 20180925-1).
pub static BLOOD_WEAKENS: CardDef = CardDef {
    name: "Blood Weakens",
    delayed_replacement: Some(Until::Diablerie),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::HoldDisciplineReplacements),
        ],
    )],
    ..CARD
};

/// "Gehenna. After each Methuselah's minion phase ends, each ready vampire
/// controlled by that Methuselah with capacity less than the number of
/// Gehenna events in play who did not hunt during that minion phase burns
/// 1 blood." An unsuccessful hunt counts (LSJ 20050727).
pub static THIRST: CardDef = CardDef {
    name: "Thirst",
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::Thirst)],
    )],
    ..CARD
};

/// "Gehenna. Requires 1 or more other Gehenna events in play. Do not
/// replace until your next discard phase. This card comes into play with
/// 10 counters. After another Gehenna event is played, burn 1 counter from
/// this card. Vampires with capacity greater than X are considered
/// vampires with capacity X (minimum of 1), where X is the number of
/// counters on this card." The capacity as changed by other effects
/// ceiled (LSJ 20051205); excess blood drains as it applies.
pub static WORMWOOD: CardDef = CardDef {
    name: "Wormwood",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[event(
        &[Requirement::GehennaInPlay(1)],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(10),
            Effect::Layer(Modifier::CapacityCapByCounters),
        ],
    )],
    riders: &[GEHENNA_COUNTDOWN],
    ..CARD
};

/// "Gehenna. Do not replace until a vampire commits diablerie. This card
/// comes into play with 10 counters. After another Gehenna event is
/// played, burn 1 counter from this card. Blood hunts cannot be called on
/// vampires with capacity greater than the number of counters on this card
/// who diablerize a younger vampire."
pub static FUELED_BY_HEARTS_BLOOD: CardDef = CardDef {
    name: "Fueled by Heart's Blood",
    delayed_replacement: Some(Until::Diablerie),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::EnterWithCounters(10),
            Effect::Layer(Modifier::NoBloodHuntAboveCounters),
        ],
    )],
    riders: &[GEHENNA_COUNTDOWN],
    ..CARD
};

/// "Requires 2 or more Gehenna events in play. After this card enters
/// play, burn all Gehenna events and conviction cards, then send all
/// vampires with capacity 3 or less to torpor. Gehenna events cannot be
/// played." Every imbued's conviction cards, any Methuselah's.
pub static FOURTH_CYCLE: CardDef = CardDef {
    name: "Fourth Cycle, The",
    modes: &[event(
        &[Requirement::GehennaInPlay(2)],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::NoGehennaEvents),
            Effect::FourthCycle(3),
        ],
    )],
    ..CARD
};

/// "Do not replace as long as this card is in play. During your discard
/// phase, burn another event at random. Other Methuselahs can use a
/// discard phase action and burn X pool to burn this card, where X is the
/// number of other events in play." The random burn as its controller's
/// discard phase begins.
pub static UNCOILING: CardDef = CardDef {
    name: "Uncoiling, The",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::BurnsAnEventEachDiscard),
        ],
    )],
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Methuselah,
        &[
            Requirement::OthersControlThisCard,
            Requirement::DiscardPhaseActionLeft,
        ],
        &[
            Effect::SpendDiscardPhaseAction,
            Effect::PayPoolPerOtherEvent,
            Effect::BurnSelf,
        ],
    )],
    ..CARD
};

/// "Gehenna. Burn all boons. No more boons can be put in play. During each
/// Methuselah's unlock phase, that Methuselah can move 1 blood from a
/// vampire they control to a vampire controlled by another Methuselah."
/// Every Methuselah's boons in play (Life Boon, Major Boon) burned; a boon
/// entering play is not played (Consanguineous Boon still is: LSJ
/// 20040531-2).
pub static BLOOD_TRADE: CardDef = CardDef {
    name: "Blood Trade",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::NoBoons),
            Effect::BurnAllBoons,
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::Controlled,
                Requirement::TargetVampire,
                Requirement::BloodAtLeast(1),
                // Not from Karen Suadela (LSJ 20081120-2).
                Requirement::NotGehennaImmune,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Methuselah,
            &[Requirement::OwnTurn],
            &[Effect::GiveBloodToOthers],
        )
    }],
    ..CARD
};

/// "Gehenna. Requires 2 or more other Gehenna events in play. Do not
/// replace until your next discard phase. During each Methuselah's unlock
/// phase, that Methuselah can choose a location controlled by their prey.
/// The chosen location is burned unless its controller burns 2 pool."
pub static CONQUEST_OF_HUMANITY: CardDef = CardDef {
    name: "Conquest of Humanity",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[event(
        &[Requirement::GehennaInPlay(2)],
        &[Effect::PutInPlay],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Card,
            &[
                Requirement::TargetCard(CardFilter::Location),
                Requirement::CardControlledByPrey,
            ],
        ),
        ..mode_of(
            &[Window::UnlockPhaseAny],
            Actor::Methuselah,
            &[Requirement::OwnTurn],
            &[Effect::BurnUnlessControllerPays(2)],
        )
    }],
    ..CARD
};

/// "Gehenna. Requires 1 or more other Gehenna events in play. Do not
/// replace until a titled vampire goes to torpor. During each Methuselah's
/// unlock phase, that Methuselah can choose a ready vampire controlled by
/// their prey. The chosen vampire takes 1 unpreventable environmental
/// damage. Titled vampires can call a referendum to burn this card as a +1
/// stealth political action." Replaced before any torpor effect (LSJ
/// 20100527).
pub static NEW_INQUISITION: CardDef = CardDef {
    name: "New Inquisition, The",
    delayed_replacement: Some(Until::TitledToTorpor),
    modes: &[event(
        &[Requirement::GehennaInPlay(1)],
        &[Effect::PutInPlay],
    )],
    abilities: &[
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::ControlledByPrey,
                    Requirement::TargetVampire,
                    Requirement::ActorReady,
                ],
            ),
            ..mode_of(
                &[Window::UnlockPhaseAny],
                Actor::Methuselah,
                &[Requirement::OwnTurn],
                &[Effect::DamageTarget(1)],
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

/// "Gehenna. Do not replace until your next discard phase. During each
/// Methuselah's unlock phase, for each minion they control, they lock that
/// minion unless they discard a card; cards discarded this way are not
/// replaced until the master phase. Mortal allies and vampires with
/// capacity greater than the number of Gehenna events in play ignore this
/// effect." Once each unlock phase, the minions then in play (ANK
/// 20250121); a locked minion may be "locked" (ANK 20210322-2).
pub static NIGHTMARES_UPON_NIGHTMARES: CardDef = CardDef {
    name: "Nightmares upon Nightmares",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[event(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::LockUnlessDiscard],
    }],
    ..CARD
};

/// "Gehenna. Requires 2 or more other Gehenna events in play. Do not
/// replace as long as this card is in play. During each Methuselah's unlock
/// phase, if that Methuselah controls 3 or more vampires of the same clan,
/// they burn one of those vampires. If that vampire's capacity is 6 or
/// more, that Methuselah ignores this effect until the end of the game."
pub static RECALLED_TO_THE_FOUNDER: CardDef = CardDef {
    name: "Recalled to the Founder",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[Requirement::GehennaInPlay(2)],
        &[Effect::PutInPlay],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnOfCrowdedClan],
    }],
    ..CARD
};

/// "Gehenna. Do not replace until a vampire successfully hunts. Vampires
/// cannot hunt unless they must hunt. Vampires who must hunt can steal 1
/// blood from a younger vampire as a Ⓓ hunt action." The special hunt is
/// Week of Nightmares' (once a turn per copy; no blood stolen, no
/// successful hunt; at a vampire, none other, no action).
pub static RESTRICTED_VITAE: CardDef = CardDef {
    name: "Restricted Vitae",
    delayed_replacement: Some(Until::SuccessfulHunt),
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::OnlyMustHunt)],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::Younger,
                Requirement::OtherThanActor,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire, Requirement::ActorMustHunt],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::HuntAction,
                Effect::StealBloodFromTarget(1),
            ],
        )
    }],
    ..CARD
};

/// "Government. If an ally is burned in combat with an acting vampire, add
/// 1 counter to this card and inflict 2 unpreventable environmental damage
/// on the acting vampire after the combat ends. If this card has 4
/// counters, burn it." Not when the acting minion is the ally (ANK
/// 20180913-2).
pub static FBI_SPECIAL_AFFAIRS_DIVISION: CardDef = CardDef {
    name: "FBI Special Affairs Division",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::AllyBurnedInCombat {
                damage: 2,
                burn_at: 4,
            }),
        ],
    )],
    ..CARD
};

/// "Gehenna. Requires 3 or more other Gehenna events in play. Do not
/// replace as long as this card is in play. There is no Camarilla.
/// Instead, Camarilla vampires are considered Independent." Read live, the
/// sect a card gives included (LSJ 20040519, LSJ 20080510); a Camarilla
/// title gives nothing meanwhile (LSJ 20060904).
pub static FALL_OF_THE_CAMARILLA: CardDef = CardDef {
    name: "Fall of the Camarilla",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[Requirement::GehennaInPlay(3)],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::SectFallen(Sect::Camarilla)),
        ],
    )],
    ..CARD
};

/// "Gehenna. Requires 3 or more other Gehenna events in play. Not usable if
/// a ready vampire is Black Hand. Do not replace as long as this card is in
/// play. There is no Sabbat. Instead, Sabbat vampires are considered
/// Independent." Black Hand: Elimelech, any Methuselah's.
pub static FALL_OF_THE_SABBAT: CardDef = CardDef {
    name: "Fall of the Sabbat",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[Requirement::GehennaInPlay(3), Requirement::NoReadyBlackHand],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::SectFallen(Sect::Sabbat)),
        ],
    )],
    ..CARD
};

/// "Gehenna. Requires 1 or more other Gehenna events in play. Do not
/// replace until a vampire becomes a liaison. Independent vampires can
/// receive the unique Independent title of Liaison (worth 4 votes) as an
/// action. If this title would be contested with a younger vampire, the
/// younger vampire immediately yields instead of contesting." The title
/// stays as the card leaves play (LSJ 20070125).
pub static RISE_OF_THE_NEPHTALI: CardDef = CardDef {
    name: "Rise of the Nephtali",
    delayed_replacement: Some(Until::Liaison),
    modes: &[event(
        &[Requirement::GehennaInPlay(1)],
        &[Effect::PutInPlay],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclare],
        Actor::ActingCandidate,
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Independent]),
        ],
        &[
            Effect::DeclareAction(ActionKind::Ability),
            Effect::GainLiaison,
        ],
    )],
    ..CARD
};

/// "Gehenna. Requires 1 or more other Gehenna events in play. Do not
/// replace until a Methuselah is ousted. During each Methuselah's unlock
/// phase, that Methuselah can put the top card of their library in play
/// (face up); it becomes a nameless, textless ghoul ally with 2 life, 2
/// strength and 1 bleed. After that ally is burned or this event leaves
/// play, remove that ally from the game. After a Methuselah is ousted, burn
/// this card." Not a play (LSJ 20040531); no contest, its name ignored
/// (LSJ 20040623, LSJ 20071003); burned, then removed; removed without
/// burning as the card leaves (LSJ 20090920); a monster, not a mortal (ANK
/// 20200203-2).
pub static ABSIMILIARDS_ARMY: CardDef = CardDef {
    name: "Absimiliard's Army",
    delayed_replacement: Some(Until::MethuselahOusted),
    modes: &[event(
        &[Requirement::GehennaInPlay(1)],
        &[Effect::PutInPlay, Effect::Layer(Modifier::GhoulArmy)],
    )],
    abilities: &[mode_of(
        &[Window::UnlockPhaseAny],
        Actor::Methuselah,
        &[Requirement::OwnTurn],
        &[Effect::GhoulFromLibraryTop(crate::library::Body {
            life: 2,
            strength: 2,
            bleed: 1,
        })],
    )],
    ..CARD
};

/// "Gehenna. Do not replace as long as this card is in play. During each
/// Methuselah's discard phase, that Methuselah burns 1 pool for each vampire
/// in torpor they control." Due as each discard phase begins, ordered among
/// the phase's other effects (as The Uncoiling's, rules-qa 40.5).
pub static DRAGONBOUND: CardDef = CardDef {
    name: "Dragonbound",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::TorporPoolBurn)],
    )],
    ..CARD
};

/// "During your discard phase, you can burn a vampire with capacity 2 or
/// less, and your predator takes control of this card (even if you do not
/// burn a vampire)." The burn used, the card goes to the predator at once;
/// if not, the predator takes it when they can (ANK 20200508-1) — as The
/// Coven, once the controller's discard phase is over. Any vampire in play,
/// in torpor too.
pub static SCOURGE_OF_THE_ENOCHIANS: CardDef = CardDef {
    name: "Scourge of the Enochians",
    modes: &[event(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetCapacityAtMost(2),
            ],
        ),
        ..mode_of(
            &[Window::DiscardPhase],
            Actor::Controller,
            &[Requirement::OwnTurn],
            &[Effect::BurnTargetMinion, Effect::PredatorTakesControl],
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

/// "Gehenna. Imbued get -1 intercept when attempting to block monsters. A
/// ready monster can enter combat with an imbued as a Ⓓ action." Any
/// Methuselah's monster, another Methuselah's imbued (rules-qa 17.3).
pub static BREAK_THE_CODE: CardDef = CardDef {
    name: "Break the Code",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::ImbuedInterceptVsMonstersMod(-1)),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetImbued,
                Requirement::NotControlled,
                Requirement::ActorReady,
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorMonster],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

/// "Gehenna. Do not replace until your next discard phase. Allies get +1
/// intercept against vampires." Every Methuselah's allies; a Gehenna-immune
/// acting vampire does not escape it (LSJ 20081120-2).
pub static THE_UNMASKING: CardDef = CardDef {
    name: "Unmasking, The",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::AlliesInterceptVsVampires(1)),
        ],
    )],
    ..CARD
};

/// "Event. Each Methuselah gets +2 hand size for each victory point he or
/// she has." Its controller ousted, it leaves with them: their predator
/// draws nothing for the victory point (ANK 20230527-2).
pub static THE_BITTER_AND_SWEET_STORY: CardDef = CardDef {
    name: "Bitter and Sweet Story, The",
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::Layer(Modifier::HandSizePerVp(2))],
    )],
    ..CARD
};

/// "Government. Any minion who successfully performs an equip action
/// unlocks at the end of the turn." Not for an equip action before it
/// entered play (LSJ 20061218); its unlocks stand though it leaves (LSJ
/// 20080619).
pub static NRA_PAC: CardDef = CardDef {
    name: "NRA PAC",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::EquipUnlocksEndOfTurn),
        ],
    )],
    ..CARD
};

/// "Transient. Put this card in play with 10 counters. Whenever a
/// non-Anarch vampire takes an action, burn a counter from this card. Burn
/// this card when it has no counters. During your unlock phase, each
/// anarch burns 1 blood or becomes Camarilla, and each ally burns 1 life."
/// An action canceled after it was played still counts as taken, one
/// canceled as it is played (Direct Intervention) not (ANK 20210124);
/// every Methuselah's anarchs and allies.
pub static WAITING_GAME: CardDef = CardDef {
    name: "Waiting Game",
    modes: &[event(
        &[],
        &[Effect::PutInPlay, Effect::EnterWithCounters(10)],
    )],
    riders: &[
        Rider {
            hook: Hook::NonAnarchVampireActs,
            scope: RiderScope::Every,
            requires: &[],
            effects: &[Effect::RemoveCounter(1), Effect::BurnSelfWithoutCounters],
        },
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::AnarchsBloodOrCamarillaAlliesBurn],
        },
    ],
    ..CARD
};

/// "Government. When a Methuselah uses a discard phase action to discard a
/// card, he or she doesn't draw to replace that card until his or her next
/// unlock phase." Drawn before unlocking, no unlock effect ordered first
/// (ANK 20200629-2, LSJ 20091208); several copies, one delay.
pub static PORT_AUTHORITY: CardDef = CardDef {
    name: "Port Authority",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::DiscardActionReplacesAtUnlock),
        ],
    )],
    ..CARD
};

/// "Government. During the first combat between an acting vampire and a
/// blocking vampire each turn, neither combatant may end combat as a strike
/// in the first round. A Methuselah may use a discard phase action to burn
/// this card if his or her minions attempted no actions in the current
/// turn." Once each turn, the first such combat (LSJ 20050215); an action
/// announced counts, whatever became of it.
pub static NSA_TRIO: CardDef = CardDef {
    name: "NSA Trio",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::NoCombatEndsFirstBlockCombat),
        ],
    )],
    abilities: &[mode_of(
        &[Window::DiscardPhaseAction],
        Actor::Methuselah,
        &[
            Requirement::DiscardPhaseActionLeft,
            Requirement::NoActionAnnouncedThisTurn,
        ],
        &[Effect::SpendDiscardPhaseAction, Effect::BurnSelf],
    )],
    ..CARD
};

/// "Gehenna. Do not replace until your next discard phase. Requires at
/// least two other Gehenna cards controlled by other Methuselahs in play.
/// During each Methuselah's unlock phase, he or she chooses a ready vampire
/// he or she controls. The chosen vampire takes 1 unpreventable damage.
/// Earth Meld cards cost 2 additional blood." The requirement is read as it
/// is played only (PIB 20121031); a vampire Gehenna events do not affect
/// (Karen Suadela) may be chosen and takes none, nor pays the surcharge.
pub static BECOMING_OF_ENNOIA: CardDef = CardDef {
    name: "Becoming of Ennoia",
    delayed_replacement: Some(Until::NextDiscardPhase),
    modes: &[event(
        &[Requirement::GehennaOfOthersInPlay(2)],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::NamedCardsCost("Earth Meld", 2)),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::ActiveChoosesVampireDamaged(1)],
    }],
    ..CARD
};

/// "Gehenna. Do not replace as long as this card is in play. Each turn,
/// when a vampire plays his or her first card that turn that requires any
/// Disciplines, that vampire's controller reveals the top card of his or
/// her library (before drawing to replace). If it is a master card, the
/// original card has no effect (no cost is paid), and in addition, if the
/// original card required Obtenebration [obt], the vampire burns 2 blood."
/// Still played: an action card's vampire is not locked and may act again
/// (LSJ 20090323); not an ally playing as a vampire (LSJ 20050606); applied
/// before any cancel may answer the card (LSJ 20100728, 20090213).
pub static VEIL_OF_DARKNESS: CardDef = CardDef {
    name: "Veil of Darkness",
    delayed_replacement: Some(Until::LeavesPlay),
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::FirstDisciplineCardRevealsTop {
                disc: "obt",
                burn: 2,
            }),
        ],
    )],
    ..CARD
};

/// "If a vampire successfully hunts, move 1 blood from that vampire to this
/// card after resolution. Burn this card if it has 5 blood." Any
/// Methuselah's vampire; a hunt gaining no blood is not successful (LSJ
/// 20050720-2); the blood counted as counters.
pub static HUNGER_MOON: CardDef = CardDef {
    name: "Hunger Moon",
    modes: &[event(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::VampireHuntsSuccessfully,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::HunterBloodToCounters { n: 1, burn_at: 5 }],
    }],
    ..CARD
};

/// "Gehenna. Requires at least 2 other Gehenna events in play. Do not
/// replace until your prey is ousted. A Methuselah cannot gain pool during
/// their own turn unless they have the Edge or at least 1 victory point
/// (instead, any pool they would gain goes to the blood bank)." Any increase
/// of pool (ANK 20181105): a bleed action's own pool before its Edge (LSJ
/// 20100206-2), an effect after the bleed after it (LSJ 20100210-2); the
/// oust's victory point before its pool (LSJ 20100208); not replaced until
/// then, even burned (LSJ 20080805).
pub static THE_RISING: CardDef = CardDef {
    name: "Rising, The",
    delayed_replacement: Some(Until::PreyOusted),
    modes: &[event(
        &[Requirement::GehennaInPlay(2)],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::PoolGainNeedsEdgeOrVp),
        ],
    )],
    ..CARD
};

/// "Transient. During your next discard phase, you must burn this card, and
/// you may either burn a vampire in torpor or, by locking a ready werewolf
/// ally you control or discarding a White Nights Massacre from your hand,
/// burn all vampires in torpor." Not the discard phase it is played in
/// ("next"); any Methuselah's torpid vampires (D11); the discarded copy is
/// not played (rules-qa 40.1).
pub static WHITE_NIGHTS_MASSACRE: CardDef = CardDef {
    name: "White Nights Massacre",
    modes: &[event(&[], &[Effect::PutInPlay])],
    riders: &[Rider {
        hook: Hook::DiscardPhase,
        scope: RiderScope::Controller,
        requires: &[Requirement::EnteredBeforeThisTurn],
        effects: &[Effect::TorporMassacre],
    }],
    ..CARD
};

/// "Inconnu. Blood hunt referendums get an additional 2 votes against the
/// referendum." Cast by no Methuselah (`referendum::Source::Event`); every
/// blood hunt, a political one's too.
pub static URBAN_JUNGLE: CardDef = CardDef {
    name: "Urban Jungle",
    modes: &[event(
        &[],
        &[
            Effect::PutInPlay,
            Effect::Layer(Modifier::BloodHuntVotesAgainst(2)),
        ],
    )],
    ..CARD
};

/// "Inconnu. A Methuselah may spend four transfers and remove a vampire in
/// his or her uncontrolled region from the game to search for any card in
/// his or her library and put it in his or her hand (discarding and
/// shuffling afterward)." Any Methuselah, in their influence phase, as
/// often as paid; not shown (PIB 20121028); never an imbued.
pub static INCONNU_TUTELAGE: CardDef = CardDef {
    name: "Inconnu Tutelage",
    modes: &[event(&[], &[Effect::PutInPlay])],
    abilities: &[ModeDef {
        target: target(TargetKind::Uncontrolled, &[]),
        ..mode_of(
            &[Window::Transfers],
            Actor::Methuselah,
            &[Requirement::LibraryAtLeast(1)],
            &[
                Effect::SpendTransfers(4),
                Effect::RemoveUncontrolledTarget,
                Effect::SearchLibraryToHand {
                    filter: CardFilter::Any,
                    shown: false,
                },
            ],
        )
    }],
    ..CARD
};

/// "Government. During your unlock phase, add two counters to this card
/// from the blood bank. When a vampire with capacity less than X is blocked
/// while hunting, where X is the number of counters on this card, burn that
/// vampire and all the counters on this card." Any Methuselah's vampire,
/// any hunt; with the other "if blocked" effects, before any card (ANK
/// 20220116).
pub static DR_MARISA_FLETCHER_CDC: CardDef = CardDef {
    name: "Dr. Marisa Fletcher, CDC",
    modes: &[event(&[], &[Effect::PutInPlay])],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::AddCounter(2)],
        },
        Rider {
            hook: Hook::VampireBlocked,
            scope: RiderScope::Every,
            requires: &[
                Requirement::IsHunt,
                Requirement::ActingCapacityBelowCounters,
            ],
            effects: &[Effect::ClearCounters, Effect::BurnActingMinion],
        },
    ],
    ..CARD
};
