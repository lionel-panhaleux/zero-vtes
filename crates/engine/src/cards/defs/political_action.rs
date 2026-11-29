//! Card definitions: `political_action` shard.

use super::*;

/// A justicar title card's terms and votes: a ready Camarilla vampire of
/// the clan chosen, not playable without one (LSJ 20041026), each of its
/// clan +1 vote.
macro_rules! justicar_referendum {
    ($clan:literal) => {
        ReferendumDef {
            terms: &[Term::ChooseMinions {
                filter: &[
                    Requirement::ActorReady,
                    Requirement::TargetClan($clan),
                    Requirement::ActorSectIn(&[Sect::Camarilla]),
                ],
                min: 1,
                max: 1,
            }],
            effect: RefEffect::PutOnChosen {
                equipment: false,
                unlocks_caller: false,
                blood: 0,
                loses_title: false,
            },
            grants: &[VoteGrant {
                voters: Voters::Clan($clan),
                n: 1,
            }],
            non_anarch_titles_minus: false,
            titled_minus: false,
            edge_bonus: 0,
            only_sect: None,
        }
    };
}

/// A Crusade: its card on its Sabbat caller as the city's archbishop
/// (rules-qa 85.14), contested by another claimant (3.1).
macro_rules! crusade {
    ($name:ident, $printed:expr, $city:expr, $doc:expr) => {
        #[doc = $doc]
        pub static $name: CardDef = CardDef {
            name: $printed,
            modes: &[political(
                &[Requirement::ActorSectIn(&[Sect::Sabbat])],
                &[
                    Effect::DeclareAction(ActionKind::Political),
                    Effect::CallReferendum(&CRUSADE_REFERENDUM),
                    Effect::RepresentsTitle(crate::crypt::Title::Archbishop($city)),
                ],
            )],
            ..CARD
        };
    };
}

static KRC_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::Allocate {
        points: Points::Fixed(4),
        among: Among::Any,
        min_seats: 2,
    }],
    effect: RefEffect::BurnAllocated,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    KINE_RESOURCES_CONTESTED,
    "Kine Resources Contested",
    "\"Allocate 4 points among two or more Methuselahs. Successful \
     referendum means each Methuselah burns 1 pool for each point \
     allocated.\" Points may go to yourself and may exceed a pool (LSJ \
     20000622, 20020819).",
    &[],
    KRC_REFERENDUM
);

static CONSERVATIVE_AGITATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::Allocate {
        points: Points::Methuselahs,
        among: Among::Any,
        min_seats: 2,
    }],
    effect: RefEffect::BurnAllocated,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CONSERVATIVE_AGITATION,
    "Conservative Agitation",
    "\"Allocate X points among two or more Methuselahs, where X is the \
     number of Methuselahs in the game. Successful referendum means each \
     Methuselah burns 1 pool for each point allocated.\"",
    &[],
    CONSERVATIVE_AGITATION_REFERENDUM
);

static PER_MINION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnPerMinion {
        of: PerMinion::Any,
        n: 1,
        base: 0,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    ANCILLA_EMPOWERMENT,
    "Ancilla Empowerment",
    "\"Successful referendum means each Methuselah burns 1 pool for each \
     minion they control.\"",
    &[],
    PER_MINION_REFERENDUM
);

political!(
    ANARCHIST_UPRISING,
    "Anarchist Uprising",
    "\"Successful referendum means each Methuselah burns 1 pool for each \
     minion they control.\"",
    &[],
    PER_MINION_REFERENDUM
);

static PER_LOCKED_MINION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnPerMinion {
        of: PerMinion::Locked,
        n: 1,
        base: 0,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    DOMAIN_CHALLENGE,
    "Domain Challenge",
    "\"Successful referendum means each Methuselah burns 1 pool for each \
     locked minion they control.\" Locked minions are counted after the \
     referendum is completed (RTR 19941109).",
    &[],
    PER_LOCKED_MINION_REFERENDUM
);

static NEONATE_BREACH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::BurnChosen {
        base: 1,
        young_bonus: 3,
        young_cap: 4,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    NEONATE_BREACH,
    "Neonate Breach",
    "\"Choose one or more Methuselahs. Successful referendum means each \
     chosen Methuselah burns 1 pool, plus 3 additional pool if they control \
     a ready vampire with capacity 4 or less.\"",
    &[],
    NEONATE_BREACH_REFERENDUM
);

static RECKLESS_AGITATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::Allocate {
        points: Points::Fixed(6),
        among: Among::Others,
        min_seats: 2,
    }],
    effect: RefEffect::BurnAllocated,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    RECKLESS_AGITATION,
    "Reckless Agitation",
    "\"Requires an Independent or Anarch vampire with capacity 5 or more. \
     Allocate 6 points among two or more other Methuselahs. Successful \
     referendum means each Methuselah burns 1 pool for each point \
     allocated.\" Unplayable with a single opponent (LSJ 20100129).",
    &[
        Requirement::ActorSectIn(&[Sect::Independent, Sect::Anarch]),
        Requirement::ActorCapacityAtLeast(5),
    ],
    RECKLESS_AGITATION_REFERENDUM
);

static IRON_FIST_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseSeat(SeatFilter::Any),
        Term::Allocate {
            points: Points::Fixed(5),
            among: Among::OthersNotChosen,
            min_seats: 2,
        },
    ],
    effect: RefEffect::BurnAllocatedChosenGains(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CAMARILLAS_IRON_FIST,
    "Camarilla's Iron Fist",
    "\"Requires a titled Camarilla vampire. Choose a Methuselah and allocate \
     5 points among two or more other Methuselahs. Successful referendum \
     means each Methuselah burns 1 pool for each point allocated and the \
     chosen Methuselah gains 1 pool.\" No point to the chosen Methuselah \
     (ANK 20241106).",
    &[
        Requirement::ActorSectIn(&[Sect::Camarilla]),
        Requirement::ActorTitleIn(&[TitleClass::Any]),
    ],
    IRON_FIST_REFERENDUM
);

static PARITY_SHIFT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseSeat(SeatFilter::MorePoolThanCaller),
        Term::Allocate {
            points: Points::PoolOfChosen(3),
            among: Among::AnyNotChosen,
            min_seats: 1,
        },
    ],
    effect: RefEffect::MoveAllocatedFromChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PARITY_SHIFT,
    "Parity Shift",
    "\"Requires a prince or justicar. Choose a Methuselah who has more pool \
     than you do and allocate 3 of their pool among 1 or more other \
     Methuselahs (including you). Successful referendum means the pool is \
     distributed as you chose.\" A shortfall at resolution is re-allocated \
     by the caller within the terms (LSJ 20010606).",
    &[Requirement::ActorTitleIn(&[
        TitleClass::Prince,
        TitleClass::Justicar,
    ])],
    PARITY_SHIFT_REFERENDUM
);

static CONSANGUINEOUS_BOON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseClan],
    effect: RefEffect::GainPerClanVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CONSANGUINEOUS_BOON,
    "Consanguineous Boon",
    "\"Boon. Choose a clan. Successful referendum means each Methuselah \
     gains 1 pool for each vampire of the chosen clan they control.\"",
    &[],
    CONSANGUINEOUS_BOON_REFERENDUM
);

static ANARCH_SALON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::AnarchSalon,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    ANARCH_SALON,
    "Anarch Salon",
    "\"Requires an Anarch. Successful referendum means each ready Anarch \
     gains 1 blood and each Methuselah controlling an Anarch gains 1 \
     pool.\"",
    &[Requirement::ActorSectIn(&[Sect::Anarch])],
    ANARCH_SALON_REFERENDUM
);

static BANISHMENT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::ActorReady, Requirement::Younger],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::Banish,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    BANISHMENT,
    "Banishment",
    "\"Choose a ready younger vampire. Successful referendum means the \
     chosen vampire is moved to the uncontrolled region (breaking any \
     temporary control effects); any cards and counters on the chosen \
     vampire stay with them but are out of play as long as the chosen \
     vampire remains uncontrolled.\" Undirected (ANK 20221019-3).",
    &[],
    BANISHMENT_REFERENDUM
);

static EXPULSION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[],
        min: 0,
        max: 2,
    }],
    effect: RefEffect::Expel,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    EXPULSION,
    "Expulsion",
    "\"Requires a primogen or prince. Choose up to two minions. Successful \
     referendum means the chosen minions cannot play reaction cards, block \
     or cast votes or ballots this turn.\"",
    &[Requirement::ActorTitleIn(&[
        TitleClass::Primogen,
        TitleClass::Prince,
    ])],
    EXPULSION_REFERENDUM
);

static TOREADOR_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Toreador");

/// "Title. Choose a ready Toreador. Successful referendum means this card is
/// put on the chosen Toreador to represent the unique Camarilla title of
/// Toreador Justicar. In this referendum, each ready Toreador gets +1
/// vote." The title is the one a printed Toreador justicar holds: the two
/// contest (advanced rules §5.8.1).
pub static TOREADOR_JUSTICAR: CardDef = CardDef {
    name: "Toreador Justicar",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&TOREADOR_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Toreador")),
        ],
    )],
    ..CARD
};

static MALKAVIAN_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Malkavian");

/// "Title. Choose a ready Camarilla Malkavian. Successful referendum means
/// this card is put on the chosen Malkavian to represent the unique
/// Camarilla title of Malkavian Justicar. In this referendum, each Malkavian
/// gets +1 vote." Not playable without a ready Camarilla Malkavian (LSJ
/// 20100129).
pub static MALKAVIAN_JUSTICAR: CardDef = CardDef {
    name: "Malkavian Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&MALKAVIAN_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Malkavian")),
        ],
    )],
    ..CARD
};

static ARCHON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Camarilla]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a prince or justicar. Choose a Camarilla vampire. Successful
/// referendum means this card is put on the chosen vampire. The attached
/// vampire can enter combat with a vampire as a +1 stealth Ⓓ action.
/// Vampires attempting to block the attached vampire burn 1 blood. Blood
/// hunts cannot be called on the attached vampire. Camarilla vampires can
/// call a referendum to burn this card as a +1 stealth political action."
/// Each copy its own action (RTR 20030519), the two not cross-restrictive
/// (LSJ 20100909); the blood burns add up (LSJ 19980225), a blocker short
/// of blood burns what it has and still blocks (LSJ 19970707).
pub static ARCHON: CardDef = CardDef {
    name: "Archon",
    modes: &[political(
        &[PRINCE_OR_JUSTICAR],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ARCHON_REFERENDUM),
            Effect::Layer(Modifier::BlockersOfHostBurn(1)),
            Effect::Layer(Modifier::NoBloodHuntOnHost),
        ],
    )],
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
                &[Requirement::ActorIsHost],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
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

static RAISING_THE_PORTCULLIS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means this card is put in play. While your prey
/// controls a vampire in torpor, vampires you control get +1 bleed.
/// Vampires can call a referendum to burn this card as a +1 stealth
/// political action. A Methuselah can have only one Raising the
/// Portcullis." (Lasombra.) Not playable while its player has one (LSJ
/// 20100129); the bleed read live.
pub static RAISING_THE_PORTCULLIS: CardDef = CardDef {
    name: "Raising the Portcullis",
    modes: &[political(
        &[Requirement::OnePerMethuselah],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&RAISING_THE_PORTCULLIS_REFERENDUM),
            Effect::Layer(Modifier::OwnBleedWhilePreyTorpor(1)),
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

static DISPUTED_TERRITORY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseCard(CardFilter::Location),
        Term::ChooseSeat(SeatFilter::Any),
    ],
    effect: RefEffect::ChosenTakesChosenCard,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose a location and a Methuselah. Successful referendum means the
/// chosen Methuselah takes control of the chosen location." No requirement
/// checked (TOM 19960226-1); one on a minion moves onto a minion of the
/// new controller, their choice (RTR 19960112, RTR 19980623), not when it
/// stays with its Methuselah (LSJ 19971002); not playable with no location
/// in play (LSJ 20100129).
pub static DISPUTED_TERRITORY: CardDef = CardDef {
    name: "Disputed Territory",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&DISPUTED_TERRITORY_REFERENDUM),
        ],
    )],
    ..CARD
};

static REVOLUTIONARY_COUNCIL_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseMinions {
            filter: &[
                Requirement::Controlled,
                Requirement::ActorReady,
                Requirement::TargetUnlocked,
                Requirement::ActorSectIn(&[Sect::Anarch]),
            ],
            min: 0,
            max: u8::MAX,
        },
        Term::AllocatePerChosenWithCards { per: 2 },
    ],
    effect: RefEffect::LockChosenBurnAllocated,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a baron. Choose X ready unlocked Anarchs you control and
/// allocate 2X points among one or more Methuselahs, locations, and
/// equipment. Successful referendum means each chosen Anarch is locked,
/// each Methuselah burns 1 pool for each point allocated, and each location
/// or equipment allocated a point is burned." The Anarchs chosen with the
/// terms count though locked during the vote (LSJ 20081203); points may
/// exceed a Methuselah's pool (LSJ 20020819); X may be 0, the vote then
/// doing little, and the acting baron may be chosen if unlocked again
/// (CrimethInc.; rules-qa 39.1).
pub static REVOLUTIONARY_COUNCIL: CardDef = CardDef {
    name: "Revolutionary Council",
    modes: &[political(
        &[BARON],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&REVOLUTIONARY_COUNCIL_REFERENDUM),
        ],
    )],
    ..CARD
};

static POLITICAL_STRANGLEHOLD_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainPerVampireCapacityAtLeast { cap: 8, n: 3 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    POLITICAL_STRANGLEHOLD,
    "Political Stranglehold",
    "\"Only one Political Stranglehold can be played or called in a game. \
     Successful referendum means each Methuselah gains 3 pool for each \
     vampire they control with capacity 8 or more.\" Burning it for a vote \
     is not playing it (ANK 20210309-2). Vampires in torpor count: they are \
     controlled (rules-qa 50.5).",
    &[Requirement::NotPlayedThisGame],
    POLITICAL_STRANGLEHOLD_REFERENDUM
);

static ANCIENT_INFLUENCE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainChosenCapacityBurn(5),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    ANCIENT_INFLUENCE,
    "Ancient Influence",
    "\"Only one Ancient Influence can be played or called in a game. \
     Successful referendum means each Methuselah can choose a ready vampire \
     they control. Each Methuselah gains pool equal to their chosen \
     vampire's capacity, then burns 5 pool.\" The choices are made as it \
     passes, clockwise from the acting Methuselah, in the open; none gains \
     nothing, the 5 still burned (rules-qa 49.1). A gain then a loss: the \
     loss counts in all cases (ANK 20180813). Ousts at once: a Methuselah \
     whose prey is ousted gets the victory point though ousted too, only \
     the survivors the 6 pool (LSJ 20000309). Burning it for a vote is not \
     playing it (ANK 20210309-2).",
    &[Requirement::NotPlayedThisGame],
    ANCIENT_INFLUENCE_REFERENDUM
);

static REINS_OF_POWER_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainBurnPredatorsChosenCapacity(6),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    REINS_OF_POWER,
    "Reins of Power",
    "\"Only one Reins of Power can be played or called in a game. \
     Successful referendum means each Methuselah can choose a ready vampire \
     they control. Each Methuselah gains 6 pool, then burns pool equal to \
     the capacity of their predator's chosen vampire.\" The choices as \
     Ancient Influence's (rules-qa 49.1): a predator's no choice burns 0. A \
     gain then a loss (ANK 20180813); simultaneous ousts (LSJ 20000309); \
     burning it for a vote is not playing it (ANK 20210309-2).",
    &[Requirement::NotPlayedThisGame],
    REINS_OF_POWER_REFERENDUM
);

static PERMANENT_VACATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::ActorReady, Requirement::TargetAlly],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::RemoveChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PERMANENT_VACATION,
    "Permanent Vacation",
    "\"Choose a ready ally. Successful referendum means the chosen ally is \
     removed from the game.\" Not playable without a ready ally to choose \
     (LSJ 20100129; ANK 20191228). Removed, not burned: the cards on it are \
     burned, no burn effect fires (rules-qa 50.6).",
    &[],
    PERMANENT_VACATION_REFERENDUM
);

/// "Requires a titled vampire. Choose an equipment and a vampire.
/// Successful referendum means the chosen vampire takes control of the
/// chosen equipment." Not playable with no equipment or vampire to choose
/// (LSJ 20100129; ANK 20191228). The equipment moves onto the vampire if it
/// can hold it (rules-qa 51.3).
static CONFISCATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseCard(CardFilter::Type(CardType::Equipment)),
        Term::ChooseMinions {
            filter: &[Requirement::TargetVampire],
            min: 1,
            max: 1,
        },
    ],
    effect: RefEffect::ChosenVampireTakesChosenCard,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CONFISCATION,
    "Confiscation",
    "\"Requires a titled vampire. Choose an equipment and a vampire. \
     Successful referendum means the chosen vampire takes control of the \
     chosen equipment.\" Not playable without an equipment and a vampire to \
     choose (LSJ 20100129; ANK 20191228); the equipment moves onto the \
     vampire if it can hold it (rules-qa 51.3).",
    &[Requirement::ActorTitleIn(&[TitleClass::Any])],
    CONFISCATION_REFERENDUM
);

static REINFORCEMENTS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::ChosenShuffleFromAsh(3),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled vampire. Choose one or more Methuselahs. Successful
/// referendum means each chosen Methuselah chooses up to three library
/// cards in their ash heap and shuffles them into their library. Remove
/// this card from the game, even if the action or the referendum fails or
/// is canceled." The picks one at a time, by card (Ashur Tablets'); not
/// returned to hand by Delaying Tactics (rules-qa 51.6).
pub static REINFORCEMENTS: CardDef = CardDef {
    name: "Reinforcements",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::Any])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&REINFORCEMENTS_REFERENDUM),
            Effect::RemovedOncePlayed,
        ],
    )],
    ..CARD
};

static WAR_OF_AGES_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Unique. Requires a titled Sabbat vampire. Successful referendum means
/// this card is put in play. During your prey's unlock phase, they burn 1
/// pool. After your prey is ousted, burn this card and gain 3 additional
/// pool. Vampires can call a referendum to burn this card as a +1 stealth
/// political action that costs 1 pool." Not playable while in play
/// already, uniqueness (LSJ 20100129; ANK 20191228). The burn's pool cost
/// paid as the action resolves, as an action card's (rules-qa 52.10).
pub static WAR_OF_AGES: CardDef = CardDef {
    name: "War of Ages",
    modes: &[political(
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::OnePerMethuselah,
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&WAR_OF_AGES_REFERENDUM),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire, Requirement::PoolAtLeast(1)],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::PayPool(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    riders: &[
        Rider {
            hook: Hook::UnlockPhase,
            scope: RiderScope::Prey,
            requires: &[],
            effects: &[Effect::BurnPool(1)],
        },
        Rider {
            hook: Hook::PreyOusted,
            scope: RiderScope::Controller,
            requires: &[],
            effects: &[Effect::GainPool(3), Effect::BurnSelf],
        },
    ],
    ..CARD
};

static EMPIRES_FALL_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::BurnChosenPlusIfBig {
        base: 1,
        bonus: 3,
        cap: 8,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    EMPIRES_FALL,
    "Empires Fall",
    "\"Requires a Sabbat vampire. Choose one or more Methuselahs. Successful \
     referendum means each chosen Methuselah burns 1 pool, plus 3 additional \
     pool if they control a ready vampire with capacity 8 or more.\" The \
     vampires counted as it resolves.",
    &[Requirement::ActorSectIn(&[Sect::Sabbat])],
    EMPIRES_FALL_REFERENDUM
);

static CARDINAL_BENEDICTION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::TargetCapacityAtLeast(7),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: Some(Sect::Sabbat),
};

/// "Title. Requires a Sabbat vampire. Choose a Sabbat vampire with capacity
/// 7 or more. Successful referendum means this card is put on the chosen
/// vampire to represent the Sabbat title of cardinal. During this
/// referendum, non-Sabbat vampires cannot cast votes or ballots." Not
/// playable without a Sabbat vampire to choose (LSJ 20100129; ANK
/// 20191228). Cardinal is no unique title: any number of them.
pub static CARDINAL_BENEDICTION: CardDef = CardDef {
    name: "Cardinal Benediction",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CARDINAL_BENEDICTION_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Cardinal),
        ],
    )],
    ..CARD
};

static COLD_WAR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::SeatOrCard {
        card: CardFilter::Location,
        both: &[TitleClass::Cardinal, TitleClass::Regent],
    }],
    effect: RefEffect::ChosenBurnsPoolCardBurned(3),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    COLD_WAR,
    "Cold War",
    "\"Requires a titled Sabbat vampire. Choose a Methuselah or a location. \
     If this acting vampire is a cardinal or regent, you can choose both \
     instead. Successful referendum means the chosen Methuselah burns 3 pool \
     and the chosen location is burned.\" The title read as the terms are \
     set (rules-qa 52.5).",
    &[
        Requirement::ActorSectIn(&[Sect::Sabbat]),
        Requirement::ActorTitleIn(&[TitleClass::Any]),
    ],
    COLD_WAR_REFERENDUM
);

static PATSY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::TargetTitleIn(&[TitleClass::Any]),
            Requirement::TargetSectNot(Sect::Anarch),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BurnEdgeToUntitle(2),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PATSY,
    "Patsy",
    "\"Requires a baron. Only usable if you control the Edge. Choose a \
     titled non-Anarch vampire. Successful referendum means that you burn \
     the edge to remove that vampire's title and burn 2 pool from his or \
     her controller.\" A card requiring an Anarch (LSJ 20080603); not \
     playable with no titled non-Anarch vampire to choose (LSJ 20100129). \
     The Edge lost by resolution: nothing.",
    &[
        Requirement::ActorTitleIn(&[TitleClass::Baron]),
        Requirement::HasEdge
    ],
    PATSY_REFERENDUM
);

static JUSTICAR_RETRIBUTION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnVampiresBleedAtLeast(3),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    JUSTICAR_RETRIBUTION,
    "Justicar Retribution",
    "\"Requires a Camarilla vampire. Successful referendum burns all \
     vampires with a current bleed of 3 or more.\" The bleed each would \
     have bleeding its prey (RTR 19980623), read as the referendum passes: \
     every vampire, in torpor too (rules-qa 59.9), any Methuselah's, the \
     caller included.",
    &[Requirement::ActorSectIn(&[Sect::Camarilla])],
    JUSTICAR_RETRIBUTION_REFERENDUM
);

static MY_KIN_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinionsX {
        filter: &[
            Requirement::TargetVampire,
            Requirement::Younger,
            Requirement::AnyOf(&[
                &[Requirement::SameClanAsActor],
                &[Requirement::ActorAndTargetSect(Sect::Laibon)],
            ]),
        ],
    }],
    effect: RefEffect::UnlockCallerAndChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose X younger vampires of the same clan as this acting vampire. If
/// this vampire is Laibon, you may choose younger Laibon regardless of
/// clan. If this referendum passes, unlock this acting vampire and the
/// chosen vampires. Only one My Kin Against the World can be called each
/// turn." (X blood.) X announced with the card, the vampires chosen as the
/// terms (any Methuselah's, in torpor too; fewer if no more qualify).
pub static MY_KIN_AGAINST_THE_WORLD: CardDef = CardDef {
    name: "My Kin Against the World",
    modes: &[ModeDef {
        terms: Some(Terms::XBlood),
        ..mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[Requirement::NotPlayedThisTurn],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::CallReferendum(&MY_KIN_REFERENDUM),
            ],
        )
    }],
    ..CARD
};

static AUTARKIS_PERSECUTION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainPerMinion(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    AUTARKIS_PERSECUTION,
    "Autarkis Persecution",
    "\"Successful referendum means each Methuselah gains 1 pool for each \
     minion he or she controls.\" Allies and vampires in torpor count: they \
     are controlled (rules-qa 50.5).",
    &[],
    AUTARKIS_PERSECUTION_REFERENDUM
);

static RUMORS_OF_GEHENNA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose one or more Methuselahs. If this referendum is successful, put
/// this card into play. Each chosen Methuselah receives two master phase
/// actions during his or her master phase (instead of one). Any vampire can
/// call a referendum to burn this card as a +1 stealth political action."
/// The chosen Methuselahs remembered by the card in play; "two (instead of
/// one)": not added to Anson's second, nor to another copy's.
pub static RUMORS_OF_GEHENNA: CardDef = CardDef {
    name: "Rumors of Gehenna",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&RUMORS_OF_GEHENNA_REFERENDUM),
            Effect::Layer(Modifier::TwoMasterPhaseActionsForChosen),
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

static PUT_IN_PLAY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "If this referendum is successful, put this card in play. Each
/// Methuselah must pay an additional pool to use a discard phase action to
/// discard a card. Any vampire may call a referendum to burn this card as a
/// +1 stealth political action." Each copy its pool; paid as the card is
/// discarded, a last pool ousting.
pub static CAMARILLA_THREAT: CardDef = CardDef {
    name: "Camarilla Threat",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PUT_IN_PLAY_REFERENDUM),
            Effect::Layer(Modifier::DiscardActionCostsPool(1)),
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

static MEDDLING_OF_SEMSITH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeat(SeatFilter::Other)],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose another Methuselah. Successful referendum means this card is put
/// in play. You get -1 hand size. The chosen Methuselah does not replace
/// cards during any Methuselah's minion phase. Vampires can call a
/// referendum to burn this card as a +1 stealth political action." The
/// cards held are replaced as the minion phase ends — the longest delay
/// winning over a card's own (LSJ 20070320-1) — and count against the hand
/// size meanwhile (ANK 20180318, ANK 20231229). The chosen Methuselah
/// ousted, it stays and still shrinks the hand; its player ousted, it
/// leaves with them (LSJ 20021008).
pub static THE_MEDDLING_OF_SEMSITH: CardDef = CardDef {
    name: "Meddling of Semsith, The",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&MEDDLING_OF_SEMSITH_REFERENDUM),
            Effect::Layer(Modifier::HandSize(-1)),
            Effect::Layer(Modifier::NoReplaceInMinionPhaseForChosen),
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

static EAT_THE_RICH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::BurnChosenPlusIfTitled { base: 1, bonus: 3 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: true,
    edge_bonus: 1,
    only_sect: None,
};

political!(
    EAT_THE_RICH,
    "Eat the Rich",
    "\"Requires an Anarch. Choose one or more Methuselahs. Successful \
     referendum means each chosen Methuselah burns 1 pool, plus 3 additional \
     pool if they control a ready titled vampire. In this referendum, each \
     priscus gets -1 ballot, each non-priscus titled vampire gets -1 vote, \
     and burning the Edge is worth 1 additional vote.\" The titles read as \
     the votes and ballots are cast, the ready titled vampire as it passes.",
    &[ANARCH],
    EAT_THE_RICH_REFERENDUM
);

static ANATHEMA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::TargetVampire, Requirement::ActorReady],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a prince or justicar. Choose a ready vampire. Successful
/// referendum means this card is put on the chosen vampire. If the attached
/// vampire's blood is reduced to 0 in combat, the attached vampire is
/// burned and the Methuselah controlling the opposing minion gains pool
/// equal to the attached vampire's capacity." Any loss in combat (RTR
/// 19980623), none entering it at 0; not diablerie (LSJ 20021122-2, ANK
/// 20211112), not aggravated damage burning it (LSJ 20021120), not after
/// combat (LSJ 19980225); one Anathema resolves, the others burn with the
/// vampire (LSJ 20021117); controlled by its host's controller (PIB
/// 20121028). Read as each combat step settles.
pub static ANATHEMA: CardDef = CardDef {
    name: "Anathema",
    modes: &[political(
        &[PRINCE_OR_JUSTICAR],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ANATHEMA_REFERENDUM),
            Effect::Layer(Modifier::Anathema),
        ],
    )],
    ..CARD
};

static KINDRED_SEGREGATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnAlliesUnlessKept,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    KINDRED_SEGREGATION,
    "Kindred Segregation",
    "\"Successful referendum means that all allies are burned. Any Methuselah \
     can keep an ally or allies he or she controls by repaying their pool \
     cost to recruit.\" Callable with no ally in play (RTR 20010711).",
    &[],
    KINDRED_SEGREGATION_REFERENDUM
);

static FREE_STATES_RANT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::DistributeBlood {
        points: Points::HalfActorCapacity,
        per_max: 3,
        filter: &[Requirement::TargetVampire, Requirement::ActorReady],
    }],
    effect: RefEffect::BurnBloodPerPick,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: true,
    edge_bonus: 1,
    only_sect: None,
};

political!(
    FREE_STATES_RANT,
    "Free States Rant",
    "\"Requires an Independent or Anarch vampire. Allocate X points among one \
     or more ready vampires, where X is half the capacity of the acting \
     vampire (rounded up). No more than 3 points can be allocated to each \
     vampire. Successful referendum means each vampire burns 1 blood for each \
     point allocated. In this referendum, non-priscus titles are worth 1 less \
     vote each, priscus title is worth 1 less ballot, and burning the Edge is \
     worth 1 additional vote.\" Not playable without targets to take all X \
     points (LSJ 20010810, LSJ 20100129); the priscus sub-referendum's votes \\
     untouched (ANK 20180307-1); the blood burned in torpor too.",
    &[Requirement::ActorSectIn(&[Sect::Independent, Sect::Anarch])],
    FREE_STATES_RANT_REFERENDUM
);

static BANU_HAQIM_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Banu Haqim");

/// "Title. Choose a ready Camarilla Banu Haqim. Successful referendum means
/// this card is put on the chosen Banu Haqim to represent the unique
/// Camarilla title of Banu Haqim Justicar. During this referendum, each
/// Banu Haqim gets +1 vote." Kasim Bayar's "Assamite Justicar" is the same
/// title (rules-digest §1: V5 clan names).
pub static BANU_HAQIM_JUSTICAR: CardDef = CardDef {
    name: "Banu Haqim Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&BANU_HAQIM_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Banu Haqim")),
        ],
    )],
    ..CARD
};

static LASOMBRA_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Lasombra");

/// "Title. Choose a ready Camarilla Lasombra. Successful referendum means
/// this card is put on the chosen Lasombra to represent the unique
/// Camarilla title of Lasombra Justicar. During this referendum, each
/// Lasombra gets +1 vote."
pub static LASOMBRA_JUSTICAR: CardDef = CardDef {
    name: "Lasombra Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&LASOMBRA_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Lasombra")),
        ],
    )],
    ..CARD
};

static ALASTOR_REFERENDUM: ReferendumDef = ReferendumDef {
    // Not called with no vampire to choose (LSJ 20100129).
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Camarilla]),
            Requirement::TargetWithout(Holding::Named("Alastor")),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: true,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a justicar or Inner Circle member. Choose a ready Camarilla
/// vampire. Successful referendum means you search your library for an
/// equipment card and put this card and the equipment on the chosen
/// vampire (ignore requirements; shuffle afterward); pay half the cost
/// rounded down of the equipment. The attached vampire can enter combat
/// with a vampire as a +1 stealth Ⓓ action. The attached vampire cannot
/// commit diablerie. A vampire can have only one Alastor." The search
/// optional, Alastor attached anyway (LSJ 20050331-2); the equipment's
/// blood the chosen vampire's (LSJ 20040518), inferior, X as 0 (LSJ
/// 20100204).
pub static ALASTOR: CardDef = CardDef {
    name: "Alastor",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ALASTOR_REFERENDUM),
            Effect::Layer(Modifier::HostCannotDiablerize),
        ],
    )],
    abilities: &[ModeDef {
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
            Actor::Host,
            &[],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

static PUBLIC_VILIFICATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseMinions {
            filter: &[
                Requirement::TargetVampire,
                Requirement::ActorReady,
                Requirement::NotControlled,
                Requirement::Younger,
            ],
            min: 1,
            max: 1,
        },
        Term::DistributeBlood {
            points: Points::Fixed(3),
            per_max: 0,
            filter: &[Requirement::TargetVampire, Requirement::NotFirstChosen],
        },
    ],
    effect: RefEffect::MoveDistributedFromFirst,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PUBLIC_VILIFICATION,
    "Public Vilification",
    "\"Requires a titled Sabbat vampire. Choose a ready younger vampire \
     controlled by another Methuselah, and allocate 3 of their blood between 1 \
     or more other vampires (including this acting vampire). Successful \
     referendum means the blood is distributed as you chose.\" Short of \
     blood, the caller distributes within the terms (LSJ 20010606); not \
     playable when the terms cannot be met (LSJ 20100129, ANK 20191228).",
    &[
        Requirement::ActorTitleIn(&[TitleClass::Any]),
        Requirement::ActorSectIn(&[Sect::Sabbat]),
    ],
    PUBLIC_VILIFICATION_REFERENDUM
);

static PRAXIS_SEIZURE_YORK_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Camarilla vampire. Successful referendum means this
/// card is put on this vampire to represent the unique Camarilla title of
/// Prince of York." On the vampire who called it, if still in play.
pub static PRAXIS_SEIZURE_YORK: CardDef = CardDef {
    name: "Praxis Seizure: York",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("York")),
        ],
    )],
    ..CARD
};

static CRUSADE_CHICAGO_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Chicago. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static CRUSADE_CHICAGO: CardDef = CardDef {
    name: "Crusade: Chicago",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_CHICAGO_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Chicago")),
        ],
    )],
    ..CARD
};

static CRUSADE_ISTANBUL_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Tzimisce"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Sabbat vampire. Successful referendum means this card
/// is put on this vampire to represent the unique Sabbat title of
/// Archbishop of Istanbul. If this vampire is Tzimisce, they unlock during
/// your next discard phase." The clan read then.
pub static CRUSADE_ISTANBUL: CardDef = CardDef {
    name: "Crusade: Istanbul",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_ISTANBUL_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Istanbul")),
        ],
    )],
    ..CARD
};

static CRUSADE_LONDON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Nosferatu antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of London. This could lead to a contested title. If this
/// vampire is Nosferatu antitribu, he or she unlocks during your next
/// discard phase." The clan read then.
pub static CRUSADE_LONDON: CardDef = CardDef {
    name: "Crusade: London",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_LONDON_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("London")),
        ],
    )],
    ..CARD
};

static NOSFERATU_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Nosferatu");

/// "Title. Choose a ready Nosferatu. If this referendum is successful, put
/// this card on the chosen Nosferatu to represent the unique Camarilla
/// title of Nosferatu Justicar. In this referendum, each Nosferatu gets 1
/// extra vote." A Camarilla Nosferatu, none and it is not played (LSJ
/// 20041026, LSJ 20100129), as Malkavian Justicar's.
pub static NOSFERATU_JUSTICAR: CardDef = CardDef {
    name: "Nosferatu Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&NOSFERATU_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Nosferatu")),
        ],
    )],
    ..CARD
};

static EXCLUSION_PRINCIPLE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PoolPerReadySect(&[Sect::Independent, Sect::Anarch]),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means each Methuselah gains 1 pool for each ready
/// Independent or Anarch vampire he or she controls."
pub static EXCLUSION_PRINCIPLE: CardDef = CardDef {
    name: "Exclusion Principle",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&EXCLUSION_PRINCIPLE_REFERENDUM),
        ],
    )],
    ..CARD
};

static TRIBUNAL_JUDGMENT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::TargetCastVotes],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::ChosenDamagedByItsVotes,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Choose a vampire who cast any votes in the
/// most recent referendum (must be since your last turn). Successful
/// referendum means that vampire takes X damage, where X is the number of
/// votes he or she cast in that previous referendum." Your turn included
/// (LSJ 20020429).
pub static TRIBUNAL_JUDGMENT: CardDef = CardDef {
    name: "Tribunal Judgment",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&TRIBUNAL_JUDGMENT_REFERENDUM),
        ],
    )],
    ..CARD
};

static HIDING_IN_THE_OPEN_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Laibon. If this referendum succeeds, put this card on the
/// acting Laibon. This Laibon gets +1 bleed. Cards which require a
/// non-Laibon title cannot be played on this Laibon nor while this Laibon
/// is acting. A minion may have only one Hiding in the Open." Not called
/// for one who has it (LSJ 20100129).
pub static HIDING_IN_THE_OPEN: CardDef = CardDef {
    name: "Hiding in the Open",
    modes: &[political(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorWithout(Holding::Named("Hiding in the Open")),
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&HIDING_IN_THE_OPEN_REFERENDUM),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
            Effect::Layer(Modifier::NoNonLaibonTitleCards),
        ],
    )],
    ..CARD
};

static KUTA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::Younger,
            Requirement::TargetCapacityAtMost(6),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Laibon. Choose a younger vampire with capacity 6 or less. If
/// this referendum succeeds, put this card on that vampire. Directed
/// actions cost this vampire an additional blood. This vampire cannot block
/// older vampires. Any vampire may call a referendum to burn this card as
/// a +1 stealth political action." Not called with no such vampire (LSJ
/// 20100129).
pub static KUTA: CardDef = CardDef {
    name: "Kuta",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Laibon])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&KUTA_REFERENDUM),
            Effect::Layer(Modifier::HostDirectedToll(1)),
            Effect::Layer(Modifier::HostCannotBlockOlder),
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

static CRUSADE_AMSTERDAM_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Ventrue antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Amsterdam. This could lead to a contested title. If this
/// vampire is Ventrue antitribu, he or she unlocks during your next discard
/// phase." The clan read then.
pub static CRUSADE_AMSTERDAM: CardDef = CardDef {
    name: "Crusade: Amsterdam",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_AMSTERDAM_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Amsterdam")),
        ],
    )],
    ..CARD
};

static CRUSADE_BERLIN_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Lasombra"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Sabbat vampire. Successful referendum means this card
/// is put on this vampire to represent the unique Sabbat title of
/// Archbishop of Berlin. If this vampire is Lasombra, they unlock during
/// your next discard phase." The clan read then.
pub static CRUSADE_BERLIN: CardDef = CardDef {
    name: "Crusade: Berlin",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_BERLIN_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Berlin")),
        ],
    )],
    ..CARD
};

static CRUSADE_DUBLIN_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Gangrel antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Dublin. This could lead to a contested title. If this
/// vampire is Gangrel antitribu, he or she unlocks during your next discard
/// phase." The clan read then.
pub static CRUSADE_DUBLIN: CardDef = CardDef {
    name: "Crusade: Dublin",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_DUBLIN_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Dublin")),
        ],
    )],
    ..CARD
};

static CRUSADE_FRANKFURT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Frankfurt. This could lead to a contested title." As
/// Crusade: Chicago's.
pub static CRUSADE_FRANKFURT: CardDef = CardDef {
    name: "Crusade: Frankfurt",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_FRANKFURT_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Frankfurt")),
        ],
    )],
    ..CARD
};

static CRUSADE_GENEVA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Malkavian antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Sabbat vampire. Successful referendum means this card
/// is put on this vampire to represent the unique Sabbat title of
/// Archbishop of Geneva. If this vampire is Malkavian antitribu, they
/// unlock during your next discard phase." The clan read then.
pub static CRUSADE_GENEVA: CardDef = CardDef {
    name: "Crusade: Geneva",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_GENEVA_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Geneva")),
        ],
    )],
    ..CARD
};

static CRUSADE_PARIS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Paris. This could lead to a contested title." As Crusade:
/// Chicago's.
pub static CRUSADE_PARIS: CardDef = CardDef {
    name: "Crusade: Paris",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_PARIS_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Paris")),
        ],
    )],
    ..CARD
};

static CRUSADE_WASHINGTON_DC_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Ventrue antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Washington, D.C. This could lead to a contested title. If
/// this vampire is Ventrue antitribu, he or she unlocks during your next
/// discard phase." The clan read then.
pub static CRUSADE_WASHINGTON_DC: CardDef = CardDef {
    name: "Crusade: Washington, D.C.",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_WASHINGTON_DC_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Washington, D.C.")),
        ],
    )],
    ..CARD
};

static FIREBRAND_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires an anarch. If this referendum is successful, put this card on
/// the acting anarch. This anarch gets 1 additional vote during a political
/// action. During your minion phase, this anarch can burn 1 blood to unlock
/// a ready younger anarch. Burn this card if this anarch goes to torpor. An
/// anarch may have only 1 Firebrand." Not called when the terms cannot be
/// met: an anarch with one already (LSJ 20100129, ANK 20191228); any
/// Methuselah's younger anarch (D11), once each minion phase (rules-qa
/// 6.6); an unlocked one too, a legal no-op (D14, 57.10).
pub static FIREBRAND: CardDef = CardDef {
    name: "Firebrand",
    modes: &[political(
        &[
            ANARCH,
            Requirement::ActorWithout(Holding::Named("Firebrand")),
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&FIREBRAND_REFERENDUM),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Votes,
                n: 1,
                during: &[ActionKind::Political],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::TargetVampire,
                Requirement::TargetAnarch,
                Requirement::ActorReady,
                Requirement::Younger,
            ],
        ),
        limit: Some(Limit::PerPhaseEach),
        ..mode_of(
            &[Window::AnyImpulse],
            Actor::Host,
            &[
                Requirement::OwnMinionPhase,
                Requirement::ActorSectIn(&[Sect::Anarch]),
                Requirement::HostBloodAtLeast(1),
            ],
            &[Effect::HostBurnBlood(1), Effect::UnlockTarget],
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

static DIVERSITY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainPerReadyClan,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means each Methuselah gains X pool, where X is
/// the number of clans to which his or her ready vampires belong." Read as
/// the referendum passes.
pub static DIVERSITY: CardDef = CardDef {
    name: "Diversity",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&DIVERSITY_REFERENDUM),
        ],
    )],
    ..CARD
};

static FINDING_THE_PATH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeatsHalfOrMore],
    effect: RefEffect::ChosenBurnOthersGain(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose at least half of the Methuselahs in the game. Successful
/// referendum means each chosen Methuselah burns 1 pool and each of the
/// other Methuselahs gains 1 pool." Half rounded up, of those not ousted.
pub static FINDING_THE_PATH: CardDef = CardDef {
    name: "Finding the Path",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&FINDING_THE_PATH_REFERENDUM),
        ],
    )],
    ..CARD
};

static SNIPE_HUNT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlayLockBelow(4),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "If this referendum is successful, put this card in play and lock all
/// vampires with a capacity less than 4. Vampires with a capacity less than
/// 4 do not unlock as normal during the unlock phase. Burn this card during
/// your next master phase." Every Methuselah's vampires; an infernal one's
/// pool still unlocks it (LSJ 20050114).
pub static SNIPE_HUNT: CardDef = CardDef {
    name: "Snipe Hunt",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SNIPE_HUNT_REFERENDUM),
            Effect::Layer(Modifier::CapacityBelowDoesNotUnlock(4)),
        ],
    )],
    riders: &[Rider {
        hook: Hook::MasterPhaseStart,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

static YEAR_OF_FORTUNE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeatsUnchosen {
        name: "Year of Fortune",
        max: u8::MAX,
    }],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

static YEAR_OF_FORTUNE_BURN: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnSource,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose one or more Methuselahs who are not chosen for any other Year of
/// Fortune in play. If this referendum is successful, put this card into
/// play. Each chosen Methuselah gets +1 hand size. Any vampire can call a
/// referendum to burn this card as a +1 stealth political action." The
/// bonus gone with the card (PIB 20121028); not called without a legal
/// choice (LSJ 20100129, ANK 20191228).
pub static YEAR_OF_FORTUNE: CardDef = CardDef {
    name: "Year of Fortune",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&YEAR_OF_FORTUNE_REFERENDUM),
            Effect::Layer(Modifier::HandSizeForChosen(1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorVampire],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&YEAR_OF_FORTUNE_BURN),
        ],
    )],
    ..CARD
};

static SWEEPER_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Anarch]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a baron. Choose a ready Anarch vampire. If this referendum is
/// successful, put this card on the chosen anarch. During your unlock
/// phase, if the anarch with this card is ready, you may look at the top
/// card of each Methuselah's library (including your own)." Any
/// Methuselah's anarch; once in the phase; it requires an Anarch (LSJ
/// 20080603, LSJ 20050128: labelled).
pub static SWEEPER: CardDef = CardDef {
    name: "Sweeper",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::Baron])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SWEEPER_REFERENDUM),
        ],
    )],
    abilities: &[mode_of(
        &[Window::UnlockPhaseOwn],
        Actor::Host,
        &[
            Requirement::HostReady,
            Requirement::LookedLibraryNotEmpty(LibraryOf::Any),
        ],
        &[Effect::LookAtLibraryTop {
            of: LibraryOf::Any,
            n: 1,
        }],
    )],
    ..CARD
};

static PEACE_TREATY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnWeaponsUnlessKept,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PEACE_TREATY,
    "Peace Treaty",
    "\"Successful referendum means all weapons are burned. A Methuselah may \
     keep any of his or her minions' weapons by repaying their pool cost to \
     equip.\" The pool cost only, no blood (RTR 20010711); callable with no \
     weapon in play (RTR 20010711); one with no pool cost kept or burned, \
     its player's choice (ANK 20190724).",
    &[],
    PEACE_TREATY_REFERENDUM
);

static BRINKSMANSHIP_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "If this referendum is successful, put this card in play. Any Methuselah
/// who has exhausted his or her library and begins his or her unlock phase
/// with less than a full hand must attempt to withdraw. On that
/// Methuselah's next unlock phase, if the withdrawal fails, that Methuselah
/// is ousted. If any Methuselah successfully withdraws, you are ousted."
/// (1 pool.) The attempt is the withdrawal the rules offer such a
/// Methuselah (announced as their unlock phase begins); any withdrawal,
/// forced or not, ousts its player.
pub static BRINKSMANSHIP: CardDef = CardDef {
    name: "Brinksmanship",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&BRINKSMANSHIP_REFERENDUM),
            Effect::Layer(Modifier::ForcedWithdrawals),
        ],
    )],
    ..CARD
};

static INFORMATION_EXCHANGE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::Allocate {
            points: Points::Fixed(3),
            among: Among::Any,
            min_seats: 1,
        },
        Term::ChooseSeat(SeatFilter::Allocated),
    ],
    effect: RefEffect::BurnAllocatedChosenDiscardsUpTo(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    INFORMATION_EXCHANGE,
    "Information Exchange",
    "\"Allocate 3 points among one or more Methuselahs and choose one of \
     those Methuselahs. Successful referendum means you look at the chosen \
     Methuselah's hand and discard up to one card of your choice from it, \
     and for each point allocated, each Methuselah burns 1 pool.\" \
     (Nosferatu.) Terms are no target (rules-digest D6); the discard \
     replaced by its owner.",
    &[],
    INFORMATION_EXCHANGE_REFERENDUM
);

static BENEFIT_PERFORMANCE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::CallerPoolPerReadyClanVotersBlood("Daughter of Cacophony"),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    BENEFIT_PERFORMANCE,
    "Benefit Performance",
    "\"Successful referendum means you gain 1 pool for each ready Daughter \
     of Cacophony you control, and each non-Daughter of Cacophony vampire \
     casting votes or ballots in favor gains 1 blood.\" (Daughter of \
     Cacophony.) Counted as it passes; any Methuselah's voters, their \
     votes or ballots standing in favor at the tally.",
    &[],
    BENEFIT_PERFORMANCE_REFERENDUM
);

static FANFARE_TERMS: &[Term] = &[Term::ChooseMinions {
    filter: &[Requirement::TargetVampire, Requirement::TargetOlder],
    min: 0,
    max: 5,
}];

static FANFARE_FOR_ELYSIUM_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: FANFARE_TERMS,
    effect: RefEffect::ChosenGainBlood {
        n: 1,
        put_in_play: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

static FANFARE_FOR_ELYSIUM_SUPERIOR_REFERENDUM: ReferendumDef = ReferendumDef {
    effect: RefEffect::ChosenGainBlood {
        n: 1,
        put_in_play: true,
    },
    ..FANFARE_FOR_ELYSIUM_REFERENDUM
};

/// "[mel] Choose up to five older vampires. Successful referendum means
/// each chosen vampire gains 1 blood. [MEL] As above, and successful
/// referendum means this card is put in play. Unique. You can burn this
/// card before range is determined to end a combat." Older than the
/// calling vampire, any Methuselah's, chosen in the terms; each still in
/// play gains as it passes. The burn ends any combat, its controller's
/// choice.
pub static FANFARE_FOR_ELYSIUM: CardDef = CardDef {
    name: "Fanfare for Elysium",
    modes: &[
        political(
            &[],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::CallReferendum(&FANFARE_FOR_ELYSIUM_REFERENDUM),
            ],
        ),
        political(
            &[],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::CallReferendum(&FANFARE_FOR_ELYSIUM_SUPERIOR_REFERENDUM),
            ],
        ),
    ],
    abilities: &[mode_of(
        &[Window::CombatBeforeRange],
        Actor::Controller,
        &[],
        &[Effect::BurnSelf, Effect::EndCombat],
    )],
    ..CARD
};

static LILY_PRELUDE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::Allocate {
        points: Points::Fixed(4),
        among: Among::Any,
        min_seats: 1,
    }],
    effect: RefEffect::BurnAllocated,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

static LILY_PRELUDE_SUPERIOR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseSeat(SeatFilter::Any),
        Term::Allocate {
            points: Points::Fixed(4),
            among: Among::Any,
            min_seats: 1,
        },
    ],
    effect: RefEffect::BurnAllocatedChosenGains(1),
    ..LILY_PRELUDE_REFERENDUM
};

/// "[mel] Allocate 4 points among one or more Methuselahs. Successful
/// referendum means each Methuselah burns 1 pool for each point allocated.
/// [MEL] As above, and choose a Methuselah. Successful referendum means the
/// chosen Methuselah gains 1 pool." Points may exceed a pool (LSJ
/// 20020819); the chosen may take points too; several ousts scored as a
/// batch (LSJ 20000309).
pub static LILY_PRELUDE: CardDef = CardDef {
    name: "Lily Prelude",
    modes: &[
        political(
            &[],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::CallReferendum(&LILY_PRELUDE_REFERENDUM),
            ],
        ),
        political(
            &[],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::CallReferendum(&LILY_PRELUDE_SUPERIOR_REFERENDUM),
            ],
        ),
    ],
    ..CARD
};

static BRUJAH_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Brujah");

static TREMERE_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Tremere");

static VENTRUE_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Ventrue");

/// "Title. Choose a ready Brujah. If this referendum passes, put this card
/// on the chosen Brujah to represent the unique Camarilla title of Brujah
/// Justicar. In this referendum, each ready Brujah gets 1 additional vote."
/// A Camarilla Brujah, none and it is not played (LSJ 20041026, LSJ
/// 20100129), as Nosferatu Justicar's.
pub static BRUJAH_JUSTICAR: CardDef = CardDef {
    name: "Brujah Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&BRUJAH_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Brujah")),
        ],
    )],
    ..CARD
};

/// "Title. Choose a ready Tremere. If this referendum is successful, put
/// this card on the chosen Tremere to represent the unique Camarilla title
/// of Tremere Justicar. In this referendum, each Tremere gets 1 extra
/// vote." As Brujah Justicar's (LSJ 20041026, LSJ 20100129).
pub static TREMERE_JUSTICAR: CardDef = CardDef {
    name: "Tremere Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&TREMERE_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Tremere")),
        ],
    )],
    ..CARD
};

/// "Title. Choose a ready Ventrue. If this referendum is successful, put
/// this card on the chosen Ventrue to represent the unique Camarilla title
/// of Ventrue Justicar. In this referendum, each Ventrue gets 1 extra
/// vote." As Brujah Justicar's (LSJ 20041026, LSJ 20100129).
pub static VENTRUE_JUSTICAR: CardDef = CardDef {
    name: "Ventrue Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&VENTRUE_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Ventrue")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Atlanta." As Praxis Seizure: York.
pub static PRAXIS_SEIZURE_ATLANTA: CardDef = CardDef {
    name: "Praxis Seizure: Atlanta",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Atlanta")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Chicago."
pub static PRAXIS_SEIZURE_CHICAGO: CardDef = CardDef {
    name: "Praxis Seizure: Chicago",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Chicago")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Houston."
pub static PRAXIS_SEIZURE_HOUSTON: CardDef = CardDef {
    name: "Praxis Seizure: Houston",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Houston")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Miami."
pub static PRAXIS_SEIZURE_MIAMI: CardDef = CardDef {
    name: "Praxis Seizure: Miami",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Miami")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Washington, D.C."
pub static PRAXIS_SEIZURE_WASHINGTON_DC: CardDef = CardDef {
    name: "Praxis Seizure: Washington, D.C.",
    modes: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Washington, D.C.")),
        ],
    )],
    ..CARD
};

static CANT_TAKE_IT_WITH_YOU_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::GainThenBurnPerControlled {
        gain: 1,
        cards: &[
            CardFilter::EquipmentWithout(&[]),
            CardFilter::Location,
            CardFilter::Type(CardType::Retainer),
        ],
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means each Methuselah gains 1 pool. Each
/// Methuselah then burns 1 pool for each equipment, location or retainer
/// card he or she controls." One each (LSJ 20071005-2); a locquipment in
/// play is one location (rules-digest 3.17).
pub static CANT_TAKE_IT_WITH_YOU: CardDef = CardDef {
    name: "Can't Take it with You",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CANT_TAKE_IT_WITH_YOU_REFERENDUM),
        ],
    )],
    ..CARD
};

static FIRST_TRADITION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a prince or justicar. If this referendum is successful, put
/// this card in play. Each Methuselah must burn 2 pool during his or her
/// unlock phase. A Methuselah can choose to skip his or her entire turn.
/// Burn this card when the controller has either skipped 3 turns or burned
/// a total of 6 pool by this effect." The skip decided before the unlock
/// phase, the 2 pool an unlock-phase due the active Methuselah orders (ANK
/// 20210110); one condition met fully (LSJ 20031011); copies cumulative, a
/// skip counted on each of the controller's (RTR 19941222). Its counters
/// are the skips, its tally the pool.
pub static FIRST_TRADITION: CardDef = CardDef {
    name: "First Tradition: The Masquerade",
    modes: &[political(
        &[PRINCE_OR_JUSTICAR],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&FIRST_TRADITION_REFERENDUM),
            Effect::Layer(Modifier::TurnSkippable { burn_after: 3 }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnPoolTowardBurnSelf { n: 2, total: 6 }],
    }],
    ..CARD
};

static HONOR_THE_ELDERS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BloodToCapacityAtLeast { cap: 8, n: 1 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means each ready vampire with capacity of 8 or
/// more gains 1 blood from the blood bank, and each vampire with capacity of
/// 8 or more in any uncontrolled region gains 1 blood from the blood bank."
pub static HONOR_THE_ELDERS: CardDef = CardDef {
    name: "Honor the Elders",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&HONOR_THE_ELDERS_REFERENDUM),
        ],
    )],
    ..CARD
};

static NATIONAL_GUARD_SUPPORT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

static BURN_BY_COUNTER_VOTES: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnSourceCountersInFavor,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled vampire. You may not play this card if another
/// National Guard Support is in play. If this referendum is successful, put
/// this card in play. Minions get -1 stealth on directed actions. During
/// your unlock phase, put a counter on this card. Any vampire can call a
/// referendum to burn this card as a +1 stealth political action; in that
/// referendum, each counter represents a vote in favor of burning the card."
/// Any Methuselah's copy bars it; every minion's directed actions; the burn
/// a political action of any vampire (rules-qa 6.2), the counters' votes
/// the card's own.
pub static NATIONAL_GUARD_SUPPORT: CardDef = CardDef {
    name: "National Guard Support",
    modes: &[political(
        &[
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::NoCopyInPlay,
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&NATIONAL_GUARD_SUPPORT_REFERENDUM),
            Effect::Layer(Modifier::DirectedActionStealth {
                n: -1,
                host_only: false,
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
            Effect::CallReferendum(&BURN_BY_COUNTER_VOTES),
        ],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::AddCounter(1)],
    }],
    ..CARD
};

static PERSONA_NON_GRATA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::AnyOf(&[
                &[Requirement::TargetUntitled],
                &[Requirement::ActorSectIn(&[Sect::Anarch])],
            ]),
            Requirement::TargetWithout(Holding::Named("Persona Non Grata")),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled vampire. Choose a non-titled or an Anarch vampire.
/// Successful referendum means this card is put on the chosen vampire. This
/// vampire cannot gain a non-Anarch title and gets -1 stealth on directed
/// actions. A vampire can have only one Persona Non Grata." One already
/// there, none choosable: not played (LSJ 20100129, ANK 20191228); every
/// title but baron (rules-qa 32.9), title cards masked from it.
pub static PERSONA_NON_GRATA: CardDef = CardDef {
    name: "Persona Non Grata",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::Any])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PERSONA_NON_GRATA_REFERENDUM),
            Effect::Layer(Modifier::HostNoNonAnarchTitle),
            Effect::Layer(Modifier::DirectedActionStealth {
                n: -1,
                host_only: true,
            }),
        ],
    )],
    ..CARD
};

static SCOURGE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::TargetVampire, Requirement::SameSectAsActor],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: true,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled vampire. Choose a vampire of the same sect. If this
/// referendum is successful, put this card on the chosen vampire and unlock
/// this acting vampire. The vampire with this card may enter combat with a
/// vampire with capacity 4 or less or with an ally as a +1 stealth Ⓓ
/// action." The caller unlocks only as the card is put on; the rush at
/// another Methuselah's ready minion (rules-qa 17.3), its capacity live.
pub static SCOURGE: CardDef = CardDef {
    name: "Scourge",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::Any])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SCOURGE_REFERENDUM),
        ],
    )],
    abilities: &[ModeDef {
        target: target(
            TargetKind::Minion,
            &[
                Requirement::NotControlled,
                Requirement::ActorReady,
                Requirement::TargetAllyOrCapacityAtMost(4),
            ],
        ),
        ..mode_of(
            &[Window::ActionDeclare],
            Actor::ActingCandidate,
            &[Requirement::ActorIsHost],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::AddStealth(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

static VELES_HUNT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ControlledByPrey,
            Requirement::AnyOf(&[
                &[Requirement::TargetAlly],
                &[
                    Requirement::TargetVampire,
                    Requirement::Younger,
                    Requirement::TargetUntitled,
                ],
            ]),
            Requirement::TargetBloodHuntable,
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

/// "Blood hunt referendum. Choose an ally or younger non-titled vampire
/// controlled by your prey. Successful referendum means that minion is
/// burned. If this referendum fails or is canceled, no more Veles' Hunts
/// can be played this game." (Gangrel, 3 pool.) A political action:
/// modifiers and reactions during and after (LSJ 20081202-2); none to
/// choose, not played (LSJ 20100129, ANK 20191228); a blood hunt for the
/// blood-hunt readers (Karsh, Troius, Genina, Redline).
pub static VELES_HUNT: CardDef = CardDef {
    name: "Veles' Hunt",
    modes: &[political(
        &[Requirement::NoMoreOnceReferendumFails],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&VELES_HUNT_REFERENDUM),
        ],
    )],
    ..CARD
};

static HIEROPHANT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::TargetClan("Ministry"),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose any Ministry. Successful referendum means this card is put on the
/// chosen vampire. This vampire gets +1 vote. If a vampire blocks this
/// vampire, the blocking vampire burns 1 blood before block resolution."
/// Any Methuselah's Ministry, in torpor too; an ally blocking burns nothing
/// (Paragon's moment); copies add up.
pub static HIEROPHANT: CardDef = CardDef {
    name: "Hierophant",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&HIEROPHANT_REFERENDUM),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Votes,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    riders: &[Rider {
        hook: Hook::HostBlocked,
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BlockerBurnsBlood {
            n: 1,
            younger_only: false,
        }],
    }],
    ..CARD
};

static WARRANT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorReady,
            Requirement::Younger,
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose a younger ready vampire. If this referendum succeeds, put this
/// card on that vampire. Any ready vampire may enter combat with this
/// vampire as a Ⓓ action that costs 1 blood." Not played with no legal
/// choice (LSJ 20100129, ANK 20191228); younger than the acting vampire;
/// the blood paid at resolution (rules-qa 3.6).
pub static WARRANT: CardDef = CardDef {
    name: "Warrant",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&WARRANT_REFERENDUM),
        ],
    )],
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
            &[Requirement::ActorVampire, Requirement::ActorBloodAtLeast(1)],
            &[
                Effect::DeclareAction(ActionKind::Ability),
                Effect::PayBlood(1),
                Effect::EnterCombatWithTarget,
            ],
        )
    }],
    ..CARD
};

static JERICHO_FOUNDING_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnLocationsUnlessKept,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    JERICHO_FOUNDING,
    "Jericho Founding",
    "\"Requires a non-Camarilla vampire. Successful referendum means all \
     locations are burned. Any Methuselah can keep any locations he or she \
     controls by repaying their pool cost.\" Every location, on a minion \
     too; the pool cost only, one with none kept or not (Peace Treaty's \
     readings); not a card requiring an Anarch (ANK 20250320).",
    &[Requirement::ActorSectIn(&[
        Sect::Anarch,
        Sect::Independent,
        Sect::Sabbat,
        Sect::Laibon,
    ])],
    JERICHO_FOUNDING_REFERENDUM
);

/// "Requires a ready archbishop, cardinal or regent."
const ARCHBISHOP_CARDINAL_REGENT: Requirement = Requirement::ActorTitleIn(&[
    TitleClass::Archbishop,
    TitleClass::Cardinal,
    TitleClass::Regent,
]);

static AUTO_DA_FE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::TargetCapacityAtMost(7),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PoolOrBurnChosen { from: 8 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a cardinal, regent or Inquisitor. Choose a vampire with
/// capacity less than 8. Successful referendum means that vampire's
/// controller burns X pool or burns that vampire, where X is the difference
/// between 8 and that vampire's capacity." An Inquisitor bears Sabbat
/// Inquisitor; any Methuselah's vampire, torpid too (rules-qa 39.3),
/// re-checked and X read as it passes (rules-digest D1, D13); the pool
/// offered only while there (D3); none to choose, not played (LSJ 20100129).
pub static AUTO_DA_FE: CardDef = CardDef {
    name: "Auto-da-fé",
    modes: &[political(
        &[Requirement::AnyOf(&[
            &[Requirement::ActorTitleIn(&[
                TitleClass::Cardinal,
                TitleClass::Regent,
            ])],
            &[Requirement::ActorHoldsAtLeast(
                Holding::Named("Sabbat Inquisitor"),
                1,
            )],
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&AUTO_DA_FE_REFERENDUM),
        ],
    )],
    ..CARD
};

static CRUSADE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

crusade!(
    CRUSADE_DETROIT,
    "Crusade: Detroit",
    "Detroit",
    "\"Requires a Sabbat vampire. Title. If this referendum is successful, \
     put this card on the acting vampire to represent the unique Sabbat \
     title of Archbishop of Detroit. This could lead to a contested title.\""
);

crusade!(
    CRUSADE_NEW_YORK,
    "Crusade: New York",
    "New York",
    "\"Requires a Sabbat vampire. Title. If this referendum is successful, \
     put this card on the acting vampire to represent the unique Sabbat \
     title of Archbishop of New York. This could lead to a contested title.\""
);

crusade!(
    CRUSADE_PHILADELPHIA,
    "Crusade: Philadelphia",
    "Philadelphia",
    "\"Requires a Sabbat vampire. Title. If this referendum is successful, \
     put this card on the acting vampire to represent the unique Sabbat \
     title of Archbishop of Philadelphia. This could lead to a contested \
     title.\""
);

crusade!(
    CRUSADE_PITTSBURGH,
    "Crusade: Pittsburgh",
    "Pittsburgh",
    "\"Requires a Sabbat vampire. Title. If this referendum is successful, \
     put this card on the acting vampire to represent the unique Sabbat \
     title of Archbishop of Pittsburgh. This could lead to a contested \
     title.\""
);

crusade!(
    CRUSADE_TORONTO,
    "Crusade: Toronto",
    "Toronto",
    "\"Requires a Sabbat vampire. Title. If this referendum is successful, \
     put this card on the acting vampire to represent the unique Sabbat \
     title of Archbishop of Toronto. This could lead to a contested title.\""
);

static CRUSADE_ROME_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Brujah antitribu"),
        may: true,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Sabbat vampire. Successful referendum means this card
/// is put on this vampire to represent the unique Sabbat title of
/// Archbishop of Rome. If this vampire is Brujah antitribu, they can unlock
/// during your next discard phase." The clan read then (rules-qa 85.14),
/// the unlock any time in that phase while locked, once (69.9, 26.5).
pub static CRUSADE_ROME: CardDef = CardDef {
    name: "Crusade: Rome",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_ROME_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Rome")),
        ],
    )],
    ..CARD
};

static DEPLOY_THE_HAND_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeatsUnchosen {
        name: "Deploy the Hand",
        max: u8::MAX,
    }],
    effect: RefEffect::LastingAgainstEachChosenSeat,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a ready archbishop, cardinal or regent. Choose one or more
/// Methuselahs who do not have a target counter. Successful referendum
/// means each chosen Methuselah gets a target counter. During his or her
/// unlock phase, a Methuselah with a target counter chooses one of his or
/// her ready minions, who takes 2 unpreventable damage. A Methuselah may
/// burn the Edge to burn his or her target counter." A counter is an
/// effect-only stand-in against its Methuselah, theirs (rules-qa 21.1);
/// the caller may choose themselves (70.1); a ready minion, a locked one or
/// an ally too (rules-digest D28); the Edge burned any time (419
/// Operation's).
pub static DEPLOY_THE_HAND: CardDef = CardDef {
    name: "Deploy the Hand",
    modes: &[political(
        &[ARCHBISHOP_CARDINAL_REGENT],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&DEPLOY_THE_HAND_REFERENDUM),
        ],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Methuselah,
        &[Requirement::UserIsAgainst, Requirement::HasEdge],
        &[Effect::BurnEdge, Effect::BurnSelf],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::ControllerChoosesMinionDamaged(2)],
    }],
    ..CARD
};

static DOGS_OF_WAR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means this card is put in play. Brujah antitribu
/// can enter combat with a minion as a Ⓓ action. You can burn this card to
/// cancel a blood hunt called on a Brujah antitribu. Vampires can call a
/// referendum to burn this card as a +1 stealth political action." Any
/// Methuselah's Brujah antitribu (rules-digest D11), at another's minion
/// (rules-qa 17.3); the cancel once a blood hunt on one passed, before the
/// burn (LSJ 20081203-2), any Methuselah's, a political one too (its "fails
/// or is canceled" riders applying, 116.87); the two actions not
/// cross-restrictive (LSJ 20100909).
pub static DOGS_OF_WAR: CardDef = CardDef {
    name: "Dogs of War",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&DOGS_OF_WAR_REFERENDUM),
        ],
    )],
    abilities: &[
        ModeDef {
            target: COMBAT_TARGET,
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorClan("Brujah antitribu")],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Minion,
                &[
                    Requirement::TargetVampire,
                    Requirement::TargetHuntedToBurn,
                    Requirement::TargetClan("Brujah antitribu"),
                ],
            ),
            ..mode_of(
                &[Window::BloodHuntWouldBurn],
                Actor::Methuselah,
                &[Requirement::YouControlThisCard],
                &[Effect::SaveFromHuntBurn { cancels: true }, Effect::BurnSelf],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[Requirement::ActorVampire],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::AddStealth(1),
                Effect::CallReferendum(&BURN_THIS_CARD),
            ],
        ),
    ],
    ..CARD
};

static EXCOMMUNICATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorTitleIn(&[TitleClass::Archbishop]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::ChosenLosesTitle,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    EXCOMMUNICATION,
    "Excommunication",
    "\"Requires a Sabbat vampire. Choose a ready archbishop. Successful \
     referendum means the chosen archbishop loses his or her title.\" Any \
     Methuselah's, the effective title (rules-digest §3.15), re-checked as \
     it passes (D1); a Crusade's card burned (rules-qa 19.6); none to \
     choose, not played (LSJ 20100129).",
    &[Requirement::ActorSectIn(&[Sect::Sabbat])],
    EXCOMMUNICATION_REFERENDUM
);

static HAND_INTERVENTION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeatsUnchosen {
        name: "Hand Intervention",
        max: 1,
    }],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled Sabbat vampire. Choose a Methuselah. If this
/// referendum is successful, put this card in play. The chosen Methuselah
/// has -1 hand size. That Methuselah may burn this card by burning the
/// Edge. A Methuselah may be chosen for only one Hand Intervention at a
/// time." The caller may choose themselves (rules-qa 70.1); the size gone
/// with the card (PIB 20121028); the Edge burned any time (419
/// Operation's); none to choose, not played (LSJ 20100129).
pub static HAND_INTERVENTION: CardDef = CardDef {
    name: "Hand Intervention",
    modes: &[political(
        &TITLED_SABBAT,
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&HAND_INTERVENTION_REFERENDUM),
            Effect::Layer(Modifier::HandSizeForChosen(-1)),
        ],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Methuselah,
        &[Requirement::UserIsAgainst, Requirement::HasEdge],
        &[Effect::BurnEdge, Effect::BurnSelf],
    )],
    ..CARD
};

static PERPETUAL_CARE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnPerMinion {
        of: PerMinion::VampireInTorpor,
        n: 2,
        base: 0,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PERPETUAL_CARE,
    "Perpetual Care",
    "\"Successful referendum means each Methuselah burns 2 pool for each \
     vampire in torpor he or she controls.\" Counted as it passes, the \
     caller's too, the losses one batch (spec §6.5.4).",
    &[],
    PERPETUAL_CARE_REFERENDUM
);

static RABBLE_RAZING_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnBloodCapacityBelow { cap: Some(4), n: 1 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    RABBLE_RAZING,
    "Rabble Razing",
    "\"Successful referendum means all vampires with capacity below 4 burn 1 \
     blood.\" Every vampire in play, torpor too (rules-qa 59.9).",
    &[],
    RABBLE_RAZING_REFERENDUM
);

static SABBAT_INQUISITOR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::TargetWithout(Holding::Named("Sabbat Inquisitor")),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a ready archbishop, cardinal or regent. Choose a Sabbat vampire
/// who is not an Inquisitor. If this referendum is successful, put this
/// card on the chosen vampire. This vampire is an Inquisitor and gets +1
/// bleed. He or she may look at the top card of any Methuselah's crypt as a
/// Ⓓ action; if it is a vampire with Blood Sorcery [tha], burn that card.
/// Any Sabbat vampire may call a referendum to burn this card as a +1
/// stealth political action." Any Methuselah's, torpid too (rules-qa
/// 39.3); "Inquisitor" no title; its own crypt undirected (D12); an empty
/// crypt a legal no-op (17.4); the two actions not cross-restrictive (LSJ
/// 20100909).
pub static SABBAT_INQUISITOR: CardDef = CardDef {
    name: "Sabbat Inquisitor",
    modes: &[political(
        &[ARCHBISHOP_CARDINAL_REGENT],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SABBAT_INQUISITOR_REFERENDUM),
            Effect::Layer(Modifier::Bearer {
                stat: Stat::Bleed,
                n: 1,
                during: &[],
                who: Bearer::Any,
            }),
        ],
    )],
    abilities: &[
        ModeDef {
            target: target(TargetKind::Seat, &[]),
            ..mode_of(
                &[Window::ActionDeclare],
                Actor::ActingCandidate,
                &[Requirement::ActorIsHost],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::BurnTargetCryptTop {
                        only_vampire_with: Some("tha"),
                        pool_if: None,
                    },
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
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

static SABBAT_PRIEST_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::LastingOnChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a ready Sabbat vampire. Choose a ready Sabbat vampire.
/// Successful referendum means that for the remainder of the game, any
/// vampire attempting to block the chosen vampire burns 1 blood." The card
/// to the ash heap, its effect on the vampire (rules-qa 21.1, 68.12); the
/// burns add up (LSJ 19980225), one short of blood burns what it has and
/// blocks (LSJ 19970707), one vampire chosen again stacking (LSJ 19970707).
pub static SABBAT_PRIEST: CardDef = CardDef {
    name: "Sabbat Priest",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SABBAT_PRIEST_REFERENDUM),
            Effect::Layer(Modifier::BlockersOfHostBurn(1)),
        ],
    )],
    ..CARD
};

static TEMPLAR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a ready titled Sabbat vampire. Choose a Sabbat vampire. If this
/// referendum is successful, put this card on the chosen vampire. This
/// vampire is a Templar. He or she may enter combat with a ready vampire
/// controlled by another Methuselah as a +1 stealth Ⓓ action. Any Sabbat
/// vampire may call a referendum to burn this card as a +1 stealth
/// political action." "Templar" read by no card; each copy its own rush
/// (RTR 20030519), not cross-restrictive with the burn (LSJ 20100909).
pub static TEMPLAR: CardDef = CardDef {
    name: "Templar",
    modes: &[political(
        &TITLED_SABBAT,
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&TEMPLAR_REFERENDUM),
        ],
    )],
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
                &[Requirement::ActorIsHost],
                &[
                    Effect::DeclareAction(ActionKind::Ability),
                    Effect::AddStealth(1),
                    Effect::EnterCombatWithTarget,
                ],
            )
        },
        mode_of(
            &[Window::ActionDeclarePolitical],
            Actor::ActingCandidate,
            &[
                Requirement::ActorVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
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

static TITHINGS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::StealPoolFromEach {
        n: 1,
        from: SeatFilter::NoVampireCapacityAbove(6),
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    TITHINGS,
    "Tithings",
    "\"Requires a ready Sabbat vampire with a capacity above 6. Successful \
     referendum means you steal 1 pool from each Methuselah who does not \
     control a vampire with a capacity above 6.\" Torpid vampires count \
     (rules-digest D28), read as it passes; the last pool taken ousts.",
    &[
        Requirement::ActorSectIn(&[Sect::Sabbat]),
        Requirement::ActorCapacityAtLeast(7),
    ],
    TITHINGS_REFERENDUM
);

static TRANSFER_OF_POWER_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::StealPoolFromEach {
        n: 1,
        from: SeatFilter::MorePoolThanCaller,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    TRANSFER_OF_POWER,
    "Transfer of Power",
    "\"Successful referendum means you steal 1 pool from each Methuselah who \
     has more pool than you do.\" Every pool compared before any moves, the \
     steals at once (spec §6.5.4).",
    &[],
    TRANSFER_OF_POWER_REFERENDUM
);

static OVERSEER_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[VoteGrant {
        voters: Voters::Clan("Guruhi"),
        n: 1,
    }],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Laibon with a capacity above 4. Title. In this referendum,
/// each Guruhi gets one additional vote. Any votes or ballots any magaji
/// cast in favor of this referendum are ignored. If this referendum passes,
/// put this card on the acting Laibon to represent the Laibon title of
/// magaji (worth 2 votes)." Any Methuselah's Guruhi and magaji, the caller
/// too; a magaji's votes against still count.
pub static OVERSEER: CardDef = CardDef {
    name: "Overseer",
    modes: &[political(
        &[
            Requirement::ActorSectIn(&[Sect::Laibon]),
            Requirement::ActorCapacityAtLeast(5),
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&OVERSEER_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Magaji),
            Effect::FavorIgnoredFromTitled(&[TitleClass::Magaji]),
        ],
    )],
    ..CARD
};

static POLITICAL_FLUX_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseNumber { min: 1, max: 12 }],
    effect: RefEffect::NextOustPool,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose a number from 1 to 12. Successful referendum means this is the
/// amount of pool the next predator will earn for ousting his or her prey
/// (instead of the usual 6 pool)." The number a term (advanced rules
/// §3.7.5.2); used up by the next oust paying a predator, a later pass
/// replacing it before.
pub static POLITICAL_FLUX: CardDef = CardDef {
    name: "Political Flux",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&POLITICAL_FLUX_REFERENDUM),
        ],
    )],
    ..CARD
};

static ELDEST_COMMAND_UNDEATH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ControlledByPrey,
            Requirement::TargetCapacityBelowX,
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BurnChosenMinion,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Laibon. Choose a vampire controlled by your prey with
/// capacity less than X. Successful referendum means that vampire is
/// burned. This acting vampire cannot gain blood this action. Any blood he
/// or she gains goes to the blood bank instead." (X blood.) X announced
/// with the card (rules-qa 3.5), the vampire a term, in torpor too, re-read
/// as it passes (rules-digest D1); none to choose, not called (LSJ
/// 20100129); Voter Captivation's blood to the bank (LSJ 20081002).
pub static ELDEST_COMMAND_UNDEATH: CardDef = CardDef {
    name: "Eldest Command Undeath, The",
    modes: &[ModeDef {
        terms: Some(Terms::XBlood),
        ..political(
            &[Requirement::ActorSectIn(&[Sect::Laibon])],
            &[
                Effect::DeclareAction(ActionKind::Political),
                Effect::DeclaredActionLayer(Modifier::ActingCannotGainBlood),
                Effect::CallReferendum(&ELDEST_COMMAND_UNDEATH_REFERENDUM),
            ],
        )
    }],
    ..CARD
};

static SECRET_MUST_BE_KEPT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseCardsTitledMore {
        filter: CardFilter::AllyOrRetainer,
        n: 1,
        more: 1,
        titles: &[TitleClass::Magaji],
    }],
    effect: RefEffect::BurnChosenCardsControllersBurn(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Laibon. Choose an ally or retainer. If the acting Laibon is
/// a magaji, choose up to two allies or retainers instead. Successful
/// referendum means the chosen allies and retainers are burned, and their
/// controllers burn 1 pool (each Methuselah burns no more than 1 pool,
/// regardless of the number of allies and retainers chosen)." Any
/// Methuselah's, the caller's too; none in play, not called (LSJ 20100129);
/// a chosen card gone, nothing for it.
pub static SECRET_MUST_BE_KEPT: CardDef = CardDef {
    name: "Secret Must Be Kept, The",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Laibon])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SECRET_MUST_BE_KEPT_REFERENDUM),
        ],
    )],
    ..CARD
};

static THE_FINAL_NIGHTS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnBloodCapacityBelow { cap: None, n: 1 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means each vampire burns 1 blood. If this
/// referendum fails, the acting vampire burns 1 blood." Every vampire in
/// play, torpor too (rules-qa 59.9); "fails": held and failed, not canceled
/// nor fizzled (rules-qa 43.1).
pub static THE_FINAL_NIGHTS: CardDef = CardDef {
    name: "Final Nights, The",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&THE_FINAL_NIGHTS_REFERENDUM),
            Effect::CallerBurnsBloodIfReferendumFails(1),
        ],
    )],
    ..CARD
};

static GANGREL_JUSTICAR_REFERENDUM: ReferendumDef = justicar_referendum!("Gangrel");

/// "Title. In this referendum, each Gangrel gets an extra vote. Choose a
/// ready Camarilla Gangrel. If this referendum is successful, put this card
/// on the chosen Gangrel to represent the unique Camarilla title of Gangrel
/// Justicar. This could lead to a contested title." Not playable without a
/// ready Camarilla Gangrel (LSJ 20100129); a Gangrel antitribu is none.
pub static GANGREL_JUSTICAR: CardDef = CardDef {
    name: "Gangrel Justicar",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&GANGREL_JUSTICAR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Justicar("Gangrel")),
        ],
    )],
    ..CARD
};

static ACCEPTANCE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlayClanMayJoinSect,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means this card is put in play and each Giovanni
/// can choose to become Camarilla. As any Giovanni enters play, they can
/// choose to become Camarilla." The clan named Giovanni, not Hecata
/// (rules-qa 121.54); as Ravnos Acceptance.
pub static GIOVANNI_ACCEPTANCE: CardDef = CardDef {
    name: "Giovanni Acceptance",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ACCEPTANCE_REFERENDUM),
            Effect::Layer(Modifier::ClanMayJoinSect {
                clan: "Giovanni",
                sect: Sect::Camarilla,
            }),
        ],
    )],
    ..CARD
};

/// "Successful referendum means this card is put in play and each Ministry
/// can choose to become Camarilla. As any Ministry enters play, they can
/// choose to become Camarilla." As Ravnos Acceptance.
pub static INVITATION_ACCEPTED: CardDef = CardDef {
    name: "Invitation Accepted",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ACCEPTANCE_REFERENDUM),
            Effect::Layer(Modifier::ClanMayJoinSect {
                clan: "Ministry",
                sect: Sect::Camarilla,
            }),
        ],
    )],
    ..CARD
};

/// "Successful referendum means this card is put in play and each Ravnos
/// can choose to become Camarilla. As any Ravnos enters play, they can
/// choose to become Camarilla." Any Methuselah's Ravnos in play, torpor
/// too, each its controller's choice as it passes, clockwise from the
/// caller (rules-digest D11, D28); one offer as one enters, whatever the
/// copies; the change outlives the card (D33).
pub static RAVNOS_ACCEPTANCE: CardDef = CardDef {
    name: "Ravnos Acceptance",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ACCEPTANCE_REFERENDUM),
            Effect::Layer(Modifier::ClanMayJoinSect {
                clan: "Ravnos",
                sect: Sect::Camarilla,
            }),
        ],
    )],
    ..CARD
};

/// "Successful referendum means this card is put in play and each Banu
/// Haqim can choose to become Camarilla. As any Banu Haqim enters play,
/// they can choose to become Camarilla." As Ravnos Acceptance.
pub static REVOCATION_OF_TYRE: CardDef = CardDef {
    name: "Revocation of Tyre",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&ACCEPTANCE_REFERENDUM),
            Effect::Layer(Modifier::ClanMayJoinSect {
                clan: "Banu Haqim",
                sect: Sect::Camarilla,
            }),
        ],
    )],
    ..CARD
};

static MIGHT_OF_THE_CAMARILLA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::EachBurnsOwnUncontrolledVampire,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a justicar or Inner Circle member. If this referendum is
/// successful, each Methuselah burns a vampire (of his or her choosing) in
/// his or her uncontrolled region." The caller too, clockwise from them; an
/// imbued is none (rules-qa 87.8); not burned from play (rules-qa 113.52).
pub static MIGHT_OF_THE_CAMARILLA: CardDef = CardDef {
    name: "Might of the Camarilla",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Justicar,
            TitleClass::InnerCircle,
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&MIGHT_OF_THE_CAMARILLA_REFERENDUM),
        ],
    )],
    ..CARD
};

static THE_PEACE_OF_KHETAMON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::TargetVampire, Requirement::TargetInTorpor],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::Banish,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose a vampire in torpor. Successful referendum means that vampire is
/// moved to the uncontrolled region (facedown). The vampire's blood
/// counters, master cards and minion cards stay with that vampire, with any
/// counters they have on them (they are out of play as long as the vampire
/// remains uncontrolled)." Any Methuselah's, undirected (ANK 20221019-3);
/// none in torpor, not playable (LSJ 20100129); its permanent controller's
/// region (rules-qa 5.7); still in torpor as it passes (rules-digest D1).
pub static THE_PEACE_OF_KHETAMON: CardDef = CardDef {
    name: "Peace of Khetamon, The",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&THE_PEACE_OF_KHETAMON_REFERENDUM),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Barcelona. This could lead to a contested title. If
/// the prince is Tremere, his or her capacity increases by 1." The capacity
/// while it holds the title, lost with it (TOM 19960210; advanced rules
/// §5.8.1).
pub static PRAXIS_SEIZURE_BARCELONA: CardDef = CardDef {
    name: "Praxis Seizure: Barcelona",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Barcelona")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Tremere",
                    title: crate::crypt::Title::Prince("Barcelona"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Rome. This could lead to a contested title. If the
/// prince is Brujah, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210).
pub static PRAXIS_SEIZURE_ROME: CardDef = CardDef {
    name: "Praxis Seizure: Rome",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Rome")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Brujah",
                    title: crate::crypt::Title::Prince("Rome"),
                },
            }),
        ],
    )],
    ..CARD
};

static SABBAT_THREAT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeats {
        min: 1,
        max: u8::MAX,
    }],
    effect: RefEffect::CounterAgainstEachChosenSeat { cap: 2 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a prince or justicar. Choose one or more Methuselahs.
/// Successful referendum means each chosen Methuselah gets a threat
/// counter. Each Methuselah burns 1 pool for each threat counter he or she
/// has during his or her unlock phase. A Methuselah may never have more
/// than two threat counters, and he or she may burn the Edge to burn all
/// the threat counters he or she has." The counters on one effect-only
/// stand-in each, theirs (rules-qa 21.1, 122.49); one with two may be
/// chosen, gaining none (rules-digest D4); the Edge's pool first, then the
/// Edge burned, no pool lost (TOM 19951214-1).
pub static SABBAT_THREAT: CardDef = CardDef {
    name: "Sabbat Threat",
    modes: &[political(
        &[PRINCE_OR_JUSTICAR],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SABBAT_THREAT_REFERENDUM),
        ],
    )],
    abilities: &[mode_of(
        &[Window::AnyImpulse],
        Actor::Methuselah,
        &[Requirement::UserIsAgainst, Requirement::HasEdge],
        &[Effect::BurnEdge, Effect::BurnSelf],
    )],
    riders: &[Rider {
        hook: Hook::UnlockPhase,
        scope: RiderScope::Controller,
        requires: &[],
        effects: &[Effect::BurnPoolPerCounter],
    }],
    ..CARD
};

static SACRIFICE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::TargetCapacityAtMost(6),
            Requirement::SameClanAsActor,
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BurnChosenMinion,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire with capacity above 7. Choose a vampire with a
/// capacity below 7 who belongs to the same clan as the acting vampire.
/// Successful referendum means the chosen vampire is burned." Any
/// Methuselah's, torpor too; the acting vampire's own clan, never an "as
/// if" one (LSJ 20100526); none to choose, not playable (LSJ 20100129);
/// still a legal choice as it passes (rules-digest D1).
pub static SACRIFICE: CardDef = CardDef {
    name: "Sacrifice",
    modes: &[political(
        &[
            Requirement::ActorSectIn(&[Sect::Sabbat]),
            Requirement::ActorCapacityAtLeast(8),
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SACRIFICE_REFERENDUM),
        ],
    )],
    ..CARD
};

static TRUMPED_UP_CHARGES_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[Requirement::ActorReady, Requirement::TargetNotRedList],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a titled non-Red List vampire. Choose a ready non-Red List
/// minion. If this referendum succeeds, put this card on that minion. This
/// minion is now Red List. In this referendum, the chosen minion's
/// controller gets 2 additional votes for every Red List minion in play.
/// Any titled vampire may call a referendum to burn this card as a +1
/// stealth political action. Burn this card if the minion is no longer Red
/// List." Red List while the card is on it; any Methuselah's minion, an ally
/// too; the votes cast on either side, the Red List counted again through
/// the polling (owner, 2026-11-19); the burn action requires a title (LSJ
/// 20080604).
pub static TRUMPED_UP_CHARGES: CardDef = CardDef {
    name: "Trumped-Up Charges",
    modes: &[political(
        &[
            Requirement::ActorTitleIn(&[TitleClass::Any]),
            Requirement::ActorNotRedList,
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&TRUMPED_UP_CHARGES_REFERENDUM),
            Effect::ChosenControllerVotesPerRedList(2),
            Effect::Layer(Modifier::HostRedList),
        ],
    )],
    abilities: &[mode_of(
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
    )],
    ..CARD
};

static CRUSADE_BARCELONA_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Tremere antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Barcelona. This could lead to a contested title. If this
/// vampire is Tremere antitribu, he or she unlocks during your next discard
/// phase." The clan read then.
pub static CRUSADE_BARCELONA: CardDef = CardDef {
    name: "Crusade: Barcelona",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_BARCELONA_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Barcelona")),
        ],
    )],
    ..CARD
};

static CRUSADE_BRUSSELS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: Some("Toreador antitribu"),
        may: false,
        locks_clan_unless_of: None,
        instead_on: None,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Brussels. This could lead to a contested title. If this
/// vampire is Toreador antitribu, he or she unlocks during your next discard
/// phase." The clan read then.
pub static CRUSADE_BRUSSELS: CardDef = CardDef {
    name: "Crusade: Brussels",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_BRUSSELS_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Brussels")),
        ],
    )],
    ..CARD
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Miami. This could lead to a contested title." As
/// Crusade: Chicago's.
pub static CRUSADE_MIAMI: CardDef = CardDef {
    name: "Crusade: Miami",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_CHICAGO_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Miami")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Boston. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_BOSTON: CardDef = CardDef {
    name: "Praxis Seizure: Boston",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Boston")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Cleveland. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_CLEVELAND: CardDef = CardDef {
    name: "Praxis Seizure: Cleveland",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Cleveland")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Dallas. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_DALLAS: CardDef = CardDef {
    name: "Praxis Seizure: Dallas",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Dallas")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Seattle. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_SEATTLE: CardDef = CardDef {
    name: "Praxis Seizure: Seattle",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Seattle")),
        ],
    )],
    ..CARD
};

static CAMARILLA_EXEMPLARY_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Camarilla]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::LastingOnChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Camarilla vampire. Choose a Camarilla vampire. Successful
/// referendum means that for the remainder of the game, any vampire
/// attempting to block that vampire burns 1 blood." Sabbat Priest's: any
/// Methuselah's, torpid too; copies add, one vampire chosen again (LSJ
/// 19980225, 19970707); a blocker with no blood burns what it can and
/// blocks (LSJ 19970707).
pub static CAMARILLA_EXEMPLARY: CardDef = CardDef {
    name: "Camarilla Exemplary",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CAMARILLA_EXEMPLARY_REFERENDUM),
            Effect::Layer(Modifier::BlockersOfHostBurn(1)),
        ],
    )],
    ..CARD
};

static COMMAND_OF_THE_HARPIES_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorTitleIn(&[TitleClass::Prince]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::ChosenLosesTitle,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Camarilla vampire. Choose a ready prince. Successful
/// referendum means the prince loses his or her title." Excommunication's;
/// not played with no ready prince (LSJ 20100129, ANK 20191228).
pub static COMMAND_OF_THE_HARPIES: CardDef = CardDef {
    name: "Command of the Harpies",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&COMMAND_OF_THE_HARPIES_REFERENDUM),
        ],
    )],
    ..CARD
};

static SERAPH_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::TargetBlackHand,
            Requirement::TargetNotSeraph,
            Requirement::TargetCapacityAtLeast(6),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 2,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: Some(Sect::Sabbat),
};

/// "Requires a Black Hand vampire. Choose a non-Seraph Black Hand vampire
/// with a capacity above 5. If this referendum is successful, put this
/// card on the chosen vampire. That Black Hand vampire gains 2 blood and is
/// a Seraph. Non-Sabbat vampires cannot cast votes or ballots in this
/// referendum." Any Methuselah's, torpid too; a Seraph while the card is
/// on it (Trophy: Chosen's); not played with none to choose (LSJ
/// 20100129).
pub static SERAPH: CardDef = CardDef {
    name: "Seraph",
    modes: &[political(
        &[Requirement::ActorBlackHand],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&SERAPH_REFERENDUM),
            Effect::Layer(Modifier::HostSeraph),
        ],
    )],
    ..CARD
};

static WATCHTOWER_GREATEST_FALL_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[VoteGrant {
        voters: Voters::Seraph,
        n: 2,
    }],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a Seraph. Watchtower. In this referendum, each ready Seraph
/// gets 2 additional votes. If this referendum is successful, put this
/// card in play. Lock this card to move 1 blood from the blood bank to a
/// Sabbat vampire in your ready region or your uncontrolled region (not
/// usable during combat). Burn this card if another watchtower enters
/// play." (1 pool.) Overseer's grant; another watchtower any Methuselah's
/// (Four Ride Forth's); the lock at any impulse outside combat.
pub static WATCHTOWER_GREATEST_FALL: CardDef = CardDef {
    name: "Watchtower: Greatest Fall",
    modes: &[political(
        &[Requirement::ActorSeraph],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&WATCHTOWER_GREATEST_FALL_REFERENDUM),
        ],
    )],
    abilities: &[
        ModeDef {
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
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::NotInCombat],
                &[Effect::LockSelf, Effect::BloodToTarget(1)],
            )
        },
        ModeDef {
            target: target(
                TargetKind::Uncontrolled,
                &[Requirement::ActorSectIn(&[Sect::Sabbat])],
            ),
            ..mode_of(
                &[Window::AnyImpulse],
                Actor::Controller,
                &[Requirement::CardUnlocked, Requirement::NotInCombat],
                &[Effect::LockSelf, Effect::BloodToUncontrolledTarget(1)],
            )
        },
    ],
    riders: &[Rider {
        hook: Hook::LabelEntersPlay(Label::Watchtower),
        scope: RiderScope::Every,
        requires: &[],
        effects: &[Effect::BurnSelf],
    }],
    ..CARD
};

static MASQUERADE_ENFORCEMENT_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutInPlay,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a prince or justicar. If this referendum is successful, put
/// this card in play. While in play, when any Methuselah moves a vampire
/// from uncontrolled to controlled, he or she burns 1 additional pool. Any
/// Camarilla vampire can call a referendum to burn this card as a +1
/// stealth political action." Not merging (LSJ 20030527); an effect, its
/// last pool ousting; copies add.
pub static MASQUERADE_ENFORCEMENT: CardDef = CardDef {
    name: "Masquerade Enforcement",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Prince,
            TitleClass::Justicar,
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&MASQUERADE_ENFORCEMENT_REFERENDUM),
            Effect::Layer(Modifier::ToControlledBurnsPool(1)),
        ],
    )],
    abilities: &[mode_of(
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
    )],
    ..CARD
};

static LEXTALIONIS_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeat(SeatFilter::ReceivedVpSinceCallersLastTurn)],
    effect: RefEffect::ChosenSeatLocksAllSkipUnlock,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Choose a Methuselah who has received a victory point since your last
/// turn. Successful referendum means the Methuselah must immediately lock
/// all of his or her minions; the minions do not unlock as normal during
/// the Methuselah's next unlock phase." Since the end of the caller's last
/// turn (LSJ 20020429), a whole point; torpid minions too; an infernal one
/// still pays to unlock (LSJ 20050114); not played with none to choose
/// (LSJ 20100129).
pub static LEXTALIONIS: CardDef = CardDef {
    name: "Lextalionis",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&LEXTALIONIS_REFERENDUM),
        ],
    )],
    ..CARD
};

static REVERSAL_OF_FORTUNES_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::ReverseTurnOrder,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Successful referendum means direction of play is reversed. Prey is
/// still to the left, however." From the next turn (LSJ 20001012);
/// transfers by the game's turn (PIB 20121217); kept as its caller is
/// ousted (PIB 20121029); only the turn sequence: the impulse and the
/// Boons' asking order stay clockwise (rules-qa 126.162).
pub static REVERSAL_OF_FORTUNES: CardDef = CardDef {
    name: "Reversal of Fortunes",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&REVERSAL_OF_FORTUNES_REFERENDUM),
        ],
    )],
    ..CARD
};

/// "Requires a prince. If this referendum is successful, put this card in
/// play. Primogen cannot attempt political actions and get one less vote
/// during political actions. This card may be burned by a referendum
/// called by any vampire as a +1 stealth political action." Any
/// Methuselah's primogen, the effective title read live; the -1 netted
/// with the vampire's other votes (LSJ 20020507), in political actions'
/// referendums only (LSJ 20040518).
pub static BEYOND_REPROACH: CardDef = CardDef {
    name: "Beyond Reproach",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::Prince])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PUT_IN_PLAY_REFERENDUM),
            Effect::Layer(Modifier::TitleStat {
                titled: Titled::In(&[TitleClass::Primogen]),
                stat: Stat::NoPoliticalActions,
                n: 1,
                during: &[],
            }),
            Effect::Layer(Modifier::TitleStat {
                titled: Titled::In(&[TitleClass::Primogen]),
                stat: Stat::Votes,
                n: -1,
                during: &[ActionKind::Political],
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

static BLOOD_SIEGE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[
        Term::ChooseMinions {
            filter: &[
                Requirement::ActorReady,
                Requirement::TargetVampire,
                Requirement::ActorSectIn(&[Sect::Sabbat]),
            ],
            min: 1,
            max: 1,
        },
        Term::ChooseMinions {
            filter: &[
                Requirement::ActorReady,
                Requirement::TargetVampire,
                Requirement::ActorTitleIn(&[TitleClass::Prince]),
            ],
            min: 1,
            max: 1,
        },
    ],
    effect: RefEffect::ChosenPrinceLosesCityToChosen,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a archbishop, priscus, cardinal or regent. Title. No action
/// modifiers can be played during or after this referendum. Choose a ready
/// Sabbat vampire and a ready prince. Successful referendum means that that
/// prince loses his or her title; put this card on the Sabbat vampire to
/// represent the unique Sabbat title of Archbishop of that city. Any ready
/// vampire can gain votes during this referendum by burning one blood per
/// vote gained." Any Methuselah's vampires, both re-checked as it passes;
/// not playable without both (LSJ 20100129, ANK 20191228); an effective
/// prince only (LSJ 20010621); action modifiers only barred, from the
/// referendum to the action's end (LSJ 20001109); the votes bought once per
/// vampire, X blood chosen with the use (Bela Kardoza's, LSJ 20030502).
pub static BLOOD_SIEGE: CardDef = CardDef {
    name: "Blood Siege",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Archbishop,
            TitleClass::Priscus,
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&BLOOD_SIEGE_REFERENDUM),
            Effect::NoActionModifiersRestOfAction,
            Effect::GrantForReferendum,
        ],
    )],
    abilities: &[ModeDef {
        terms: Some(Terms::XBlood),
        limit: Some(Limit::PerReferendumEachUser),
        ..mode_of(
            &[Window::Referendum],
            Actor::AnyMethuselahsMinion,
            &[
                Requirement::AnyPollingStep,
                Requirement::ActorVampire,
                Requirement::ActorReady,
            ],
            &[Effect::ActorBurnsBloodX, Effect::AddVotesX],
        )
    }],
    ..CARD
};

static CODE_OF_MILAN_SUSPENDED_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeat(SeatFilter::HasEdge)],
    effect: RefEffect::ChosenBurnsPool(1),
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CODE_OF_MILAN_SUSPENDED,
    "Code of Milan Suspended",
    "\"Requires a Sabbat vampire. Select the Methuselah with the Edge. If \
     this referendum is successful, that Methuselah burns 1 pool.\" The \
     holder identified as the terms are set, an Edge burned later changing \
     nothing (LSJ 19980623); none then, it fizzles (LSJ 20030409), none as \
     played, not playable (LSJ 20100129).",
    &[Requirement::ActorSectIn(&[Sect::Sabbat])],
    CODE_OF_MILAN_SUSPENDED_REFERENDUM
);

static CONSANGUINEOUS_CONDEMNATION_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseClan],
    effect: RefEffect::LockClanVampires,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CONSANGUINEOUS_CONDEMNATION,
    "Consanguineous Condemnation",
    "\"Choose a clan. Successful referendum locks all vampires of that \
     clan.\" Every vampire in play of the clan, any Methuselah's, torpor \
     too (rules-qa 59.9), the clan read as it passes; a clanless one never \
     (LSJ 19990209).",
    &[],
    CONSANGUINEOUS_CONDEMNATION_REFERENDUM
);

static CORRUPTIONS_PURGE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::ClanBurnsBloodThenEmptyToTorpor {
        clan: "Ministry",
        n: 2,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    CORRUPTIONS_PURGE,
    "Corruption's Purge",
    "\"Requires a prince, justicar, or Inner Circle member. If this \
     referendum is successful, each Ministry burns 2 blood. Each Ministry \
     with zero blood then goes into torpor.\" Any Methuselah's, torpor too \
     (rules-qa 59.9); every ready one then empty, one empty before too.",
    &[Requirement::ActorTitleIn(&[
        TitleClass::Prince,
        TitleClass::Justicar,
        TitleClass::InnerCircle,
    ])],
    CORRUPTIONS_PURGE_REFERENDUM
);

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Atlanta. This could lead to a contested title." As
/// Crusade: Chicago's.
pub static CRUSADE_ATLANTA: CardDef = CardDef {
    name: "Crusade: Atlanta",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_CHICAGO_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Atlanta")),
        ],
    )],
    ..CARD
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Houston. This could lead to a contested title." As
/// Crusade: Chicago's.
pub static CRUSADE_HOUSTON: CardDef = CardDef {
    name: "Crusade: Houston",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_CHICAGO_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Houston")),
        ],
    )],
    ..CARD
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Mexico City. This could lead to a contested title." As
/// Crusade: Chicago's.
pub static CRUSADE_MEXICO_CITY: CardDef = CardDef {
    name: "Crusade: Mexico City",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_CHICAGO_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Mexico City")),
        ],
    )],
    ..CARD
};

static INVESTITURE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[VoteGrant {
        voters: Voters::Title(TitleClass::Cardinal),
        n: 1,
    }],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires a cardinal or regent. Title. In this referendum, each ready
/// cardinal gets one additional vote. Choose a Sabbat vampire. If this
/// referendum is successful, put this card on the chosen vampire to
/// represent the Sabbat title of priscus. Camarilla vampires cannot cast
/// votes or ballots during this referendum." Any Methuselah's cardinals
/// and Sabbat vampire, the caller too, effective titles and sects read
/// live; not playable with none to choose (LSJ 20100129).
pub static INVESTITURE: CardDef = CardDef {
    name: "Investiture",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[
            TitleClass::Cardinal,
            TitleClass::Regent,
        ])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&INVESTITURE_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Priscus),
            Effect::BarSectVotesInReferendum(Sect::Camarilla),
        ],
    )],
    ..CARD
};

/// "Requires a Sabbat vampire. Successful referendum means this card is put
/// in play. Each non-titled Pander gets 1 vote (this is not a title).
/// Sabbat vampires can call a referendum to burn this card as a +1 stealth
/// political action." Copies give 1 vote in total (LSJ 20010819, PIB
/// 20130723); any Methuselah's Pander, untitled as read live, still
/// untitled (advanced rules §5.8); the burn an action requiring a Sabbat
/// vampire (LSJ 20080604).
pub static LEGACY_OF_PANDER: CardDef = CardDef {
    name: "Legacy of Pander",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PUT_IN_PLAY_REFERENDUM),
            Effect::Layer(Modifier::ClanVotesSet {
                clan: "Pander",
                n: 1,
                titled: Titled::Untitled,
            }),
        ],
    )],
    abilities: &[mode_of(
        &[Window::ActionDeclarePolitical],
        Actor::ActingCandidate,
        &[
            Requirement::ActorVampire,
            Requirement::ActorSectIn(&[Sect::Sabbat]),
        ],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::AddStealth(1),
            Effect::CallReferendum(&BURN_THIS_CARD),
        ],
    )],
    ..CARD
};

static MARK_OF_THE_DAMNED_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnPerPreyAshVampires,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    MARK_OF_THE_DAMNED,
    "Mark of the Damned",
    "\"If this referendum is successful, each Methuselah burns X pool, \
     where X is the number of vampires in his or her prey's ash heap.\" \
     The caller too, prey read as it passes; every vampire card, an imbued \
     not (Yong-Sun's count); one batch.",
    &[],
    MARK_OF_THE_DAMNED_REFERENDUM
);

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Amsterdam. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_AMSTERDAM: CardDef = CardDef {
    name: "Praxis Seizure: Amsterdam",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Amsterdam")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Dublin. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_DUBLIN: CardDef = CardDef {
    name: "Praxis Seizure: Dublin",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Dublin")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Frankfurt. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_FRANKFURT: CardDef = CardDef {
    name: "Praxis Seizure: Frankfurt",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Frankfurt")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of London. This could lead to a contested title." As
/// Praxis Seizure: York's.
pub static PRAXIS_SEIZURE_LONDON: CardDef = CardDef {
    name: "Praxis Seizure: London",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("London")),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Athens. This could lead to a contested title. If the
/// prince is Tremere, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_ATHENS: CardDef = CardDef {
    name: "Praxis Seizure: Athens",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Athens")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Tremere",
                    title: crate::crypt::Title::Prince("Athens"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Berlin. This could lead to a contested title. If the
/// prince is Ventrue, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_BERLIN: CardDef = CardDef {
    name: "Praxis Seizure: Berlin",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Berlin")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Ventrue",
                    title: crate::crypt::Title::Prince("Berlin"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Brussels. This could lead to a contested title. If
/// the prince is Nosferatu, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_BRUSSELS: CardDef = CardDef {
    name: "Praxis Seizure: Brussels",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Brussels")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Nosferatu",
                    title: crate::crypt::Title::Prince("Brussels"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Cairo. This could lead to a contested title. If the
/// prince is Ventrue, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_CAIRO: CardDef = CardDef {
    name: "Praxis Seizure: Cairo",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Cairo")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Ventrue",
                    title: crate::crypt::Title::Prince("Cairo"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Geneva. This could lead to a contested title. If the
/// prince is Ventrue, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_GENEVA: CardDef = CardDef {
    name: "Praxis Seizure: Geneva",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Geneva")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Ventrue",
                    title: crate::crypt::Title::Prince("Geneva"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Glasgow. This could lead to a contested title. If the
/// prince is Gangrel, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_GLASGOW: CardDef = CardDef {
    name: "Praxis Seizure: Glasgow",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Glasgow")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Gangrel",
                    title: crate::crypt::Title::Prince("Glasgow"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Monaco. This could lead to a contested title. If the
/// prince is Toreador, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_MONACO: CardDef = CardDef {
    name: "Praxis Seizure: Monaco",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Monaco")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Toreador",
                    title: crate::crypt::Title::Prince("Monaco"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Paris. This could lead to a contested title. If the
/// prince is Toreador, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_PARIS: CardDef = CardDef {
    name: "Praxis Seizure: Paris",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Paris")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Toreador",
                    title: crate::crypt::Title::Prince("Paris"),
                },
            }),
        ],
    )],
    ..CARD
};

/// "Requires a Camarilla vampire. Title. If this referendum is successful,
/// put this card on the acting vampire to represent the unique Camarilla
/// title of Prince of Stockholm. This could lead to a contested title. If
/// the prince is Malkavian, his or her capacity increases by 1." As Praxis
/// Seizure: Barcelona (TOM 19960210), the exact clan.
pub static PRAXIS_SEIZURE_STOCKHOLM: CardDef = CardDef {
    name: "Praxis Seizure: Stockholm",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_YORK_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Stockholm")),
            Effect::Layer(Modifier::BearerCapacity {
                n: 1,
                who: Bearer::ClanTitled {
                    clan: "Malkavian",
                    title: crate::crypt::Title::Prince("Stockholm"),
                },
            }),
        ],
    )],
    ..CARD
};

static PRAXIS_SEIZURE_ISTANBUL_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: Some("Banu Haqim"),
        instead_on: None,
    },
    grants: &[VoteGrant {
        voters: Voters::Clan("Banu Haqim"),
        n: 1,
    }],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Camarilla vampire. Successful referendum means this
/// card is put on this vampire to represent the unique Camarilla title of
/// Prince of Istanbul, and if this vampire is not an Banu Haqim, lock all
/// Banu Haqim. In this referendum, each ready Banu Haqim gets +1 vote."
/// Every Banu Haqim in play, the exact clan, any Methuselah's, torpor too
/// (rules-qa 125.87); the acting vampire's clan read as it passes, its last
/// one if it left play (the lock then still applies, the card not put on).
pub static PRAXIS_SEIZURE_ISTANBUL: CardDef = CardDef {
    name: "Praxis Seizure: Istanbul",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_ISTANBUL_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Istanbul")),
        ],
    )],
    ..CARD
};

static PRAXIS_SEIZURE_VENICE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: Some("Giovanni"),
        instead_on: None,
    },
    grants: &[VoteGrant {
        voters: Voters::Clan("Giovanni"),
        n: 1,
    }],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Requires a Camarilla vampire. Successful referendum means this
/// card is put on this vampire to represent the unique Camarilla title of
/// Prince of Venice, and if this vampire is not Giovanni, lock all
/// Giovanni. In this referendum, each ready Giovanni gets +1 vote." Every
/// Giovanni in play, the exact clan, any Methuselah's, torpor too (rules-qa
/// 125.87); the acting vampire's clan read as it passes, its last one if it
/// left play (the lock then still applies, the card not put on).
pub static PRAXIS_SEIZURE_VENICE: CardDef = CardDef {
    name: "Praxis Seizure: Venice",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Camarilla])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&PRAXIS_SEIZURE_VENICE_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Prince("Venice")),
        ],
    )],
    ..CARD
};

static PRAXIS_SOLOMON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseYielderPerContest],
    effect: RefEffect::ChosenSeatsYield,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    PRAXIS_SOLOMON,
    "Praxis Solomon",
    "\"Only usable if at least one card is contested. For each contested \
     card, choose which Methuselah should yield. Successful referendum \
     means that the chosen Methuselahs yield as you selected.\" One yielder \
     per card, however many contest it (LSJ 20011002, 20011004), yielding \
     at once (LSJ 20011003), the card to the ash heap (LSJ 20090713), the \
     others back at their next unlock phase (LSJ 20051105); a contested \
     title is no card.",
    &[],
    PRAXIS_SOLOMON_REFERENDUM
);

static REGAINING_THE_UPPER_HAND_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeat(SeatFilter::Any)],
    effect: RefEffect::ChosenGainsEdge,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    REGAINING_THE_UPPER_HAND,
    "Regaining the Upper Hand",
    "\"Choose a Methuselah. Successful referendum means the chosen \
     Methuselah gets the Edge.\" The caller too; a holder's no change (LSJ \
     19971002).",
    &[],
    REGAINING_THE_UPPER_HAND_REFERENDUM
);

static SCREW_THE_MASQUERADE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseSeat(SeatFilter::Any)],
    effect: RefEffect::BurnEachPlusChosen { each: 1, more: 1 },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    SCREW_THE_MASQUERADE,
    "Screw the Masquerade!",
    "\"Choose a Methuselah. Successful referendum means each Methuselah \
     burns 1 pool and the chosen Methuselah burns an additional pool.\" The \
     caller too, chosen or not; one batch.",
    &[],
    SCREW_THE_MASQUERADE_REFERENDUM
);

static TRADITION_UPHELD_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::TargetClan("Caitiff"),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::BurnChosenMinion,
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    TRADITION_UPHELD,
    "Tradition Upheld",
    "\"Requires a prince, justicar, or Inner Circle member. Choose a ready \
     Caitiff. If this referendum is successful, burn that Caitiff.\" Any \
     Methuselah's, re-checked as it passes; not playable without one (LSJ \
     20100129); the referendum's burn, not the actor's (RTR 19960124).",
    &[Requirement::ActorTitleIn(&[
        TitleClass::Prince,
        TitleClass::Justicar,
        TitleClass::InnerCircle,
    ])],
    TRADITION_UPHELD_REFERENDUM
);

static TREATY_OF_TYRE_ENFORCED_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::BurnPerMinion {
        of: PerMinion::VampireOfClan("Banu Haqim"),
        n: 1,
        base: 1,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

political!(
    TREATY_OF_TYRE_ENFORCED,
    "Treaty of Tyre Enforced",
    "\"If this referendum is successful, each Methuselah burns X+1 pool, \
     where X is the number of Banu Haqim he or she controls.\" The caller \
     too; torpor too, the exact clan (rules-qa 125.87), counted as it \
     passes; one batch.",
    &[],
    TREATY_OF_TYRE_ENFORCED_REFERENDUM
);

static WRATH_OF_THE_INNER_CIRCLE_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::ActorReady,
            Requirement::TargetVampire,
            Requirement::ActorTitleIn(&[TitleClass::Justicar]),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: true,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Requires an Inner Circle member. Choose a ready justicar. If the
/// referendum is successful, put this card on that justicar. The justicar
/// loses his or her title, and his or her capacity decreases by 1. (A
/// vampire's capacity cannot go below 1.)" Any Methuselah's effective
/// justicar, re-checked as it passes (PIB 20111121); not playable without
/// one (LSJ 20100129); the capacity while the card is on it (LSJ
/// 19981218), copies stacking (LSJ 20050124).
pub static WRATH_OF_THE_INNER_CIRCLE: CardDef = CardDef {
    name: "Wrath of the Inner Circle",
    modes: &[political(
        &[Requirement::ActorTitleIn(&[TitleClass::InnerCircle])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&WRATH_OF_THE_INNER_CIRCLE_REFERENDUM),
            Effect::Layer(Modifier::HostCapacityDown(1)),
        ],
    )],
    ..CARD
};

/// "Requires a Sabbat vampire. Title. If this referendum passes, put this
/// card on the acting vampire to represent the unique Sabbat title of
/// Archbishop of Aragon. If Lucita is in play and is Sabbat, put this card
/// on her instead." Any Methuselah's Lucita, in torpor too, read as it
/// passes; her merged title is the same one (advanced rules §5.8.1).
pub static CRUSADE_ARAGON: CardDef = CardDef {
    name: "Crusade: Aragon",
    modes: &[political(
        &[Requirement::ActorSectIn(&[Sect::Sabbat])],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&CRUSADE_ARAGON_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Archbishop("Aragon")),
        ],
    )],
    ..CARD
};

static CRUSADE_ARAGON_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[],
    effect: RefEffect::PutOnCaller {
        unlocks_if: None,
        may: false,
        locks_clan_unless_of: None,
        instead_on: Some(("Lucita", Sect::Sabbat)),
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};

/// "Title. Choose a Camarilla vampire with capacity 8 or more. If this
/// referendum is successful, put this card on the chosen vampire to
/// represent the unique Camarilla title of Imperator (worth 3 votes). This
/// vampire may play a Blood Hunt card from your hand or ash heap as a
/// prince. This vampire gets 3 additional votes in blood hunt
/// referendums." Merged Karsh's title, contested (ANK 20190407); not
/// playable with no vampire to choose (LSJ 20100129); the card's text is
/// Karsh's advanced text, both counting on him (PIB 20110909).
pub static IMPERATOR: CardDef = CardDef {
    name: "Imperator",
    modes: &[political(
        &[],
        &[
            Effect::DeclareAction(ActionKind::Political),
            Effect::CallReferendum(&IMPERATOR_REFERENDUM),
            Effect::RepresentsTitle(crate::crypt::Title::Camarilla {
                name: "Imperator",
                votes: 3,
            }),
            Effect::Layer(Modifier::BearerPrints(&IMPERATOR_TEXT)),
        ],
    )],
    ..CARD
};

static IMPERATOR_TEXT: [crate::cards::Printed; 3] = [
    crate::cards::Printed {
        stat: Stat::PlaysAsPrince,
        n: 1,
        to: crate::cards::PrintedTo::Itself,
        per: crate::cards::Per::One,
        requires: &[Requirement::PlayedCard(CardFilter::Named("Blood Hunt"))],
    },
    crate::cards::Printed {
        stat: Stat::PlaysFromOwnAsh,
        n: 1,
        to: crate::cards::PrintedTo::Itself,
        per: crate::cards::Per::One,
        requires: &[Requirement::PlayedCard(CardFilter::Named("Blood Hunt"))],
    },
    crate::cards::Printed {
        stat: Stat::VotesInBloodHunt,
        n: 3,
        to: crate::cards::PrintedTo::Itself,
        per: crate::cards::Per::One,
        requires: &[],
    },
];

static IMPERATOR_REFERENDUM: ReferendumDef = ReferendumDef {
    terms: &[Term::ChooseMinions {
        filter: &[
            Requirement::TargetVampire,
            Requirement::ActorSectIn(&[Sect::Camarilla]),
            Requirement::TargetCapacityAtLeast(8),
        ],
        min: 1,
        max: 1,
    }],
    effect: RefEffect::PutOnChosen {
        equipment: false,
        unlocks_caller: false,
        blood: 0,
        loses_title: false,
    },
    grants: &[],
    non_anarch_titles_minus: false,
    titled_minus: false,
    edge_bonus: 0,
    only_sect: None,
};
