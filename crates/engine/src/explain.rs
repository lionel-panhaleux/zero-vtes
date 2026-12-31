//! Read-only public diagnostics for UI clarity: unplayable hand-card reasons,
//! source-attributed live stat breakdowns, and active table/seat/minion
//! effects (`docs/protocol.md` §8 Guidance vs. Advantage).

use crate::cards::{
    self, AbilitySource, Actor, CardFilter, Effect, Limit, PlayCtx, ReferendumInfeasible,
    Requirement, SeatFilter, TargetKind, TargetSpec, Terms, TitleClass, Window,
};
use crate::combat::Step as CombatStep;
use crate::crypt::Sect;
use crate::decision::{ActionKind, DecisionRequest, WindowLabel};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, Label, LIBRARY};
use crate::plays::{AbilityReject, GateReject, TermReject};
use crate::state::{CardId, MinionKind, TimedStat};

/// Why a hand card or in-play ability cannot currently be used (strictly
/// public/viewer facts).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnplayableKind {
    WrongWindow,
    NoMasterPhaseAction,
    MandatoryActionDue,
    OutOfTurnLimit,
    UniqueInPlay,
    AlreadyPlayedGame,
    AlreadyPlayedTurn,
    LimitedBleedUsed,
    Barred,
    NoActor,
    MissingDiscipline,
    MissingRequirement,
    InsufficientPool,
    InsufficientBlood,
    InsufficientConvictions,
    WrongCombatRange,
    NoPreventableDamage,
    NotNeeded,
    NoTarget,
    ConditionNotMet,
}

/// Specific public condition, requirement, term, or target failure refining
/// [`UnplayableKind`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnplayableCond {
    NotEnoughOtherMethuselahs,
    NotEnoughMethuselahs,
    NoMethuselahMorePool,
    NoMethuselahWithEdge,
    NoMethuselahWithoutHighCap,
    NoMethuselahWithRecentVp,
    NoUnchosenMethuselah,
    NotEnoughEligibleMinions,
    NotEnoughAshCards,
    NoEligibleCardInPlay,
    NoContestedCard,
    CannotGainTitle,
    NoEquippableInHand,
    NoEmployableInHand,
    NeedTwoTargets,
    NeedPairedClanTargets,
    NoEligibleUncontrolled,
    NeedTwoUncontrolled,
    NoEligibleAshReferendum,
    NoYoungerClanVampire,
    NoValidDestination,
    NoEligibleVampireOfClan,
    NotEnoughDiscardCards,
    NoMatchingAshCard,
    NoDisciplineToGain,
    NoUnlockedHolding,
    RequiresSect,
    RequiresTitle,
    RequiresClan,
    RequiresNotClan,
    RequiresPath,
    RequiresVampire,
    RequiresImbued,
    RequiresAlly,
    RequiresBlackHand,
    RequiresInfernal,
    RequiresRedList,
    RequiresCapacityAtLeast,
    RequiresCapacityAtMost,
    RequiresUnlocked,
    RequiresLocked,
    RequiresReady,
    RequiresInTorpor,
    RequiresEdge,
    RequiresNoEdge,
    RequiresNotOwnTurn,
    RequiresOwnTurn,
    RequiresControlSect,
    RequiresControlTitle,
    RequiresControlClan,
    AlreadyHasCopy,
    RequiresCounters,
    RequiresNoCounters,
    RequiresLibraryCards,
    RequiresCryptCards,
    RequiresGehennaInPlay,
    RequiresNoGehennaInPlay,
    RequiresHandCards,
    RequiresBleedAction,
    RequiresNotBleedAction,
    RequiresPoliticalAction,
    RequiresHuntAction,
    RequiresDirectedAction,
    RequiresDirectedAtYou,
    RequiresUndirectedAction,
    RequiresActionByVampire,
    RequiresActionByYounger,
    RequiresNoBlockAttempt,
    RequiresBlocksDeclined,
    RequiresNoVotesCast,
    RequiresFirstRound,
    RequiresNotFirstRound,
    RequiresOpponentVampire,
    RequiresOpponentAlly,
    RequiresOpponentYounger,
    RequiresDamagePending,
    RequiresNoAimYet,
    RequiresCanAttemptBlock,
    RequiresNoOptionalActionYet,
    RequiresPlayedCardMatch,
    AlreadyPoliticalThisTurn,
    AlreadyUsedAction,
    AlreadyUsedCombat,
    AlreadyUsedPhase,
    CardLocked,
    CardContested,
    HostLocked,
    HostNotReady,
    HostBelowCap,
    AllyCannotPayBlood,
    EnteredThisTurn,
    StolenThisRound,
    WeaponUnusable,
    EquipmentUnusable,
    NoTargetMethuselah,
    NoTargetVampire,
    NoTargetAlly,
    NoTargetMinion,
    NoTargetInTorpor,
    NoTargetYounger,
    NoTargetOwnMinion,
    NoTargetOpposingMinion,
    NoTargetCardInPlay,
    NoTargetUncontrolled,
    NoTargetUnlocked,
    NoTargetLocked,
}

/// Natural timing hint for `UnplayableKind::WrongWindow`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpectedTiming {
    MasterPhase,
    MinionPhase,
    ActionAnnounced,
    BlockWindow,
    BlocksDeclined,
    AfterResolution,
    Combat,
    Referendum,
    UnlockPhase,
    DiscardPhase,
    AsPlayed,
    Reaction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnplayableDiag {
    pub reason: UnplayableKind,
    pub expected: Option<ExpectedTiming>,
    pub condition: Option<UnplayableCond>,
    pub source: Option<u16>,
    pub detail: Option<String>,
    pub n: Option<u8>,
}

impl UnplayableDiag {
    fn plain(reason: UnplayableKind) -> Self {
        Self {
            reason,
            expected: None,
            condition: None,
            source: None,
            detail: None,
            n: None,
        }
    }

    fn with_cond(reason: UnplayableKind, condition: UnplayableCond) -> Self {
        Self {
            reason,
            expected: None,
            condition: Some(condition),
            source: None,
            detail: None,
            n: None,
        }
    }

    fn with_cond_n(reason: UnplayableKind, condition: UnplayableCond, n: u8) -> Self {
        Self {
            reason,
            expected: None,
            condition: Some(condition),
            source: None,
            detail: None,
            n: Some(n),
        }
    }

    fn with_cond_detail(
        reason: UnplayableKind,
        condition: UnplayableCond,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            reason,
            expected: None,
            condition: Some(condition),
            source: None,
            detail: Some(detail.into()),
            n: None,
        }
    }

    fn rank(&self) -> u8 {
        match self.reason {
            UnplayableKind::WrongWindow => 1,
            UnplayableKind::NoMasterPhaseAction | UnplayableKind::MandatoryActionDue => 2,
            UnplayableKind::OutOfTurnLimit => 3,
            UnplayableKind::NoActor => 4,
            UnplayableKind::UniqueInPlay
            | UnplayableKind::AlreadyPlayedGame
            | UnplayableKind::AlreadyPlayedTurn
            | UnplayableKind::LimitedBleedUsed => 5,
            UnplayableKind::Barred => 6,
            UnplayableKind::MissingDiscipline => 7,
            UnplayableKind::MissingRequirement => 8,
            UnplayableKind::InsufficientPool
            | UnplayableKind::InsufficientBlood
            | UnplayableKind::InsufficientConvictions => 9,
            UnplayableKind::WrongCombatRange | UnplayableKind::NoPreventableDamage => 10,
            UnplayableKind::NotNeeded => 11,
            UnplayableKind::NoTarget => 12,
            UnplayableKind::ConditionNotMet => 13,
        }
    }

    fn specificity(&self) -> u8 {
        u8::from(self.condition.is_some())
            + u8::from(self.detail.is_some())
            + u8::from(self.n.is_some())
            + u8::from(self.source.is_some())
    }

    fn better_shallow(&self, other: &Self) -> bool {
        self.rank() < other.rank()
            || (self.rank() == other.rank() && self.specificity() > other.specificity())
    }

    fn better_deep(&self, other: &Self) -> bool {
        self.rank() > other.rank()
            || (self.rank() == other.rank() && self.specificity() > other.specificity())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatTermKind {
    Base,
    Card,
    Modifier,
    Reduction,
    Cap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StatTerm {
    pub n: i32,
    pub kind: StatTermKind,
    /// Index into `LIBRARY` (`crypt == false`) or `CRYPT` (`crypt == true`).
    pub card: Option<u16>,
    pub crypt: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActiveScope {
    Table,
    Seat,
    Minion,
    Action,
    Combat,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ActiveEffectTag {
    TurnsReversed,
    CardBarred,
    ClanBlockBan,
    BlockerClanBan,
    BlindSpot,
    NoModifiers,
    NoMoreModifiers,
    NoDisciplineCards,
    ModifierBar,
    Unblockable,
    BlockRestriction,
    EquipmentBarred,
    RetainersSilenced,
    NoStrikeCards,
    NoFortitudePrevention,
    ForcedBleed,
    LastingEffect,
    TimedModifier,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActiveEffect {
    pub kind: ActiveEffectTag,
    pub scope: ActiveScope,
    pub card: Option<u16>,
    pub crypt: bool,
    pub seat: Option<SeatId>,
    pub minion: Option<MinionId>,
    pub n: Option<i32>,
    pub detail: Option<String>,
}

impl StatTerm {
    pub(crate) fn base(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Base,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn card(card: u16, n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Card,
            card: Some(card),
            crypt: false,
        }
    }

    pub(crate) fn minion(st: &crate::state::GameState, m: MinionId, n: i32) -> Self {
        match minion_card_face(st, m) {
            Some((card, crypt)) => Self {
                n,
                kind: StatTermKind::Card,
                card: Some(card),
                crypt,
            },
            None => Self::signed(n),
        }
    }

    pub(crate) fn reduction(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Reduction,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn cap(n: i32) -> Self {
        Self {
            n,
            kind: StatTermKind::Cap,
            card: None,
            crypt: false,
        }
    }

    pub(crate) fn signed(n: i32) -> Self {
        Self {
            n,
            kind: if n < 0 {
                StatTermKind::Reduction
            } else {
                StatTermKind::Modifier
            },
            card: None,
            crypt: false,
        }
    }
}

/// Zero-overhead sink for stat collectors: `()` compiles away on hot paths,
/// while `Vec<StatTerm>` records source-attributed terms.
pub(crate) trait StatSink {
    const COLLECTS: bool;
    fn push(&mut self, term: StatTerm);
}

impl StatSink for () {
    const COLLECTS: bool = false;
    #[inline(always)]
    fn push(&mut self, _: StatTerm) {}
}

impl StatSink for Vec<StatTerm> {
    const COLLECTS: bool = true;
    #[inline]
    fn push(&mut self, term: StatTerm) {
        push_term(self, term);
    }
}

fn finish_terms(mut terms: Vec<StatTerm>, expected: i32) -> Vec<StatTerm> {
    terms.retain(|t| t.n != 0 || t.kind == StatTermKind::Base);
    debug_assert_eq!(terms.iter().map(|t| t.n).sum::<i32>(), expected);
    terms
}

fn sect_tag(s: Sect) -> &'static str {
    match s {
        Sect::Camarilla => "camarilla",
        Sect::Anarch => "anarch",
        Sect::Independent => "independent",
        Sect::Sabbat => "sabbat",
        Sect::Laibon => "laibon",
    }
}

fn title_class_tag(t: TitleClass) -> Option<&'static str> {
    match t {
        TitleClass::Any => None,
        TitleClass::Primogen => Some("primogen"),
        TitleClass::Prince => Some("prince"),
        TitleClass::Baron => Some("baron"),
        TitleClass::Justicar => Some("justicar"),
        TitleClass::InnerCircle => Some("inner_circle"),
        TitleClass::Archbishop => Some("archbishop"),
        TitleClass::Bishop => Some("bishop"),
        TitleClass::Priscus => Some("priscus"),
        TitleClass::Cardinal => Some("cardinal"),
        TitleClass::Regent => Some("regent"),
        TitleClass::Magaji => Some("magaji"),
    }
}

fn join_sects(sects: &[Sect]) -> String {
    sects
        .iter()
        .map(|&s| sect_tag(s))
        .collect::<Vec<_>>()
        .join("/")
}

fn join_titles(titles: &[TitleClass]) -> Option<String> {
    let tags: Vec<&str> = titles.iter().filter_map(|&t| title_class_tag(t)).collect();
    (!tags.is_empty()).then(|| tags.join("/"))
}

fn path_tag(path: &str) -> String {
    path.trim().to_ascii_lowercase().replace(' ', "_")
}

fn clan_tag(clan: &str) -> String {
    clan.trim()
        .to_lowercase()
        .replace(['\'', '’'], "")
        .replace([' ', '-'], "_")
}

fn card_type_tag(t: CardType) -> &'static str {
    match t {
        CardType::Master => "master",
        CardType::Action => "action",
        CardType::ActionModifier => "action_modifier",
        CardType::Reaction => "reaction",
        CardType::Combat => "combat",
        CardType::PoliticalAction => "political_action",
        CardType::Ally => "ally",
        CardType::Equipment => "equipment",
        CardType::Retainer => "retainer",
        CardType::Event => "event",
        CardType::Power => "power",
        CardType::Conviction => "conviction",
    }
}

fn card_filter_tag(f: CardFilter) -> Option<&'static str> {
    match f {
        CardFilter::Type(t) | CardFilter::TypeRequiring(t, _) | CardFilter::Labeled(t, _) => {
            Some(card_type_tag(t))
        }
        CardFilter::EquipmentWithout(_)
        | CardFilter::EquipmentCardWithout(_)
        | CardFilter::NonUniqueEquipment => Some("equipment"),
        CardFilter::Location | CardFilter::MasterLocation => Some("location"),
        CardFilter::MeleeWeapon | CardFilter::RangedWeapon | CardFilter::ConcealableWeapon => {
            Some("weapon")
        }
        CardFilter::AllyOrRetainer => Some("ally/retainer"),
        CardFilter::HasLabel(Label::Location) => Some("location"),
        CardFilter::HasLabel(Label::Weapon | Label::Gun) => Some("weapon"),
        CardFilter::HasLabel(Label::Title) => Some("title"),
        CardFilter::HasLabel(Label::Gehenna) => Some("gehenna"),
        CardFilter::BleedActionCard => Some("action"),
        _ => None,
    }
}

fn classify_referendum(r: ReferendumInfeasible) -> UnplayableDiag {
    match r {
        ReferendumInfeasible::CannotGainTitle => {
            UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::CannotGainTitle)
        }
        ReferendumInfeasible::SeatFilter(sf) => match sf {
            SeatFilter::MorePoolThanCaller => UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NoMethuselahMorePool,
            ),
            SeatFilter::HasEdge => UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NoMethuselahWithEdge,
            ),
            SeatFilter::NoVampireCapacityAbove(cap) => UnplayableDiag::with_cond_n(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NoMethuselahWithoutHighCap,
                cap,
            ),
            SeatFilter::ReceivedVpSinceCallersLastTurn => UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NoMethuselahWithRecentVp,
            ),
            SeatFilter::Other => UnplayableDiag::with_cond_n(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NotEnoughOtherMethuselahs,
                1,
            ),
            SeatFilter::Any | SeatFilter::Allocated => UnplayableDiag::with_cond(
                UnplayableKind::NoTarget,
                UnplayableCond::NoTargetMethuselah,
            ),
        },
        ReferendumInfeasible::NotEnoughOtherMethuselahs(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughOtherMethuselahs,
            n,
        ),
        ReferendumInfeasible::NotEnoughMethuselahs(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughMethuselahs,
            n,
        ),
        ReferendumInfeasible::NoUnchosenMethuselah => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoUnchosenMethuselah,
        ),
        ReferendumInfeasible::NotEnoughEligibleMinions(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughEligibleMinions,
            n,
        ),
        ReferendumInfeasible::NotEnoughAshCards(n, of) => UnplayableDiag {
            reason: UnplayableKind::ConditionNotMet,
            expected: None,
            condition: Some(UnplayableCond::NotEnoughAshCards),
            source: None,
            detail: card_filter_tag(of).map(str::to_string),
            n: Some(n),
        },
        ReferendumInfeasible::NoEligibleCardInPlay(of) => UnplayableDiag {
            reason: UnplayableKind::ConditionNotMet,
            expected: None,
            condition: Some(UnplayableCond::NoEligibleCardInPlay),
            source: None,
            detail: card_filter_tag(of).map(str::to_string),
            n: None,
        },
        ReferendumInfeasible::NoContestedCard => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoContestedCard,
        ),
    }
}

fn classify_term_reject(t: TermReject) -> UnplayableDiag {
    match t {
        TermReject::NoEquippableInHand => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoEquippableInHand,
        ),
        TermReject::NoEmployableInHand(filter) => UnplayableDiag {
            reason: UnplayableKind::ConditionNotMet,
            expected: None,
            condition: Some(UnplayableCond::NoEmployableInHand),
            source: None,
            detail: filter.and_then(card_filter_tag).map(str::to_string),
            n: None,
        },
        TermReject::NoNamedReferendum => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
        TermReject::NoYoungerClanVampire => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoYoungerClanVampire,
        ),
        TermReject::NeedTwoTargets => {
            UnplayableDiag::with_cond(UnplayableKind::NoTarget, UnplayableCond::NeedTwoTargets)
        }
        TermReject::NeedPairedClanTargets => UnplayableDiag::with_cond(
            UnplayableKind::NoTarget,
            UnplayableCond::NeedPairedClanTargets,
        ),
        TermReject::NoEligibleUncontrolled => UnplayableDiag::with_cond(
            UnplayableKind::NoTarget,
            UnplayableCond::NoEligibleUncontrolled,
        ),
        TermReject::NeedTwoUncontrolled => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NeedTwoUncontrolled,
        ),
        TermReject::NoEligibleAshReferendum => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoEligibleAshReferendum,
        ),
        TermReject::NotEnoughEligibleMinions(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughEligibleMinions,
            n,
        ),
        TermReject::NoEligibleVampireOfClan(clan) => UnplayableDiag::with_cond_detail(
            UnplayableKind::NoTarget,
            UnplayableCond::NoEligibleVampireOfClan,
            clan_tag(clan),
        ),
        TermReject::NoValidDestination => {
            UnplayableDiag::with_cond(UnplayableKind::NoTarget, UnplayableCond::NoValidDestination)
        }
    }
}

fn diag_from_reject(reject: GateReject, card: u16, mi: usize) -> UnplayableDiag {
    match reject {
        GateReject::OutOfTurnLimit => UnplayableDiag::plain(UnplayableKind::OutOfTurnLimit),
        GateReject::UniqueInPlay => UnplayableDiag::plain(UnplayableKind::UniqueInPlay),
        GateReject::AlreadyPlayedGame => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedGame),
        GateReject::AlreadyPlayedTurn => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn),
        GateReject::AlreadyPoliticalThisTurn => UnplayableDiag::with_cond(
            UnplayableKind::AlreadyPlayedTurn,
            UnplayableCond::AlreadyPoliticalThisTurn,
        ),
        GateReject::AlreadyUsedAction => UnplayableDiag::with_cond(
            UnplayableKind::AlreadyPlayedTurn,
            UnplayableCond::AlreadyUsedAction,
        ),
        GateReject::AlreadyUsedCombat => UnplayableDiag::with_cond(
            UnplayableKind::AlreadyPlayedTurn,
            UnplayableCond::AlreadyUsedCombat,
        ),
        GateReject::LimitedBleedUsed => UnplayableDiag::plain(UnplayableKind::LimitedBleedUsed),
        GateReject::Barred(source) => UnplayableDiag {
            reason: UnplayableKind::Barred,
            expected: None,
            condition: None,
            source,
            detail: None,
            n: None,
        },
        GateReject::MissingDiscipline => {
            let tags = LIBRARY[card as usize].modes[cards::library_mode(card, mi)].tags;
            let disc_tag = tags
                .iter()
                .copied()
                .filter(|t| cards::is_discipline(t))
                .collect::<Vec<_>>()
                .join("/");
            UnplayableDiag {
                reason: UnplayableKind::MissingDiscipline,
                expected: None,
                condition: None,
                source: None,
                detail: (!disc_tag.is_empty()).then_some(disc_tag),
                n: None,
            }
        }
        GateReject::RequiresVampire => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresVampire,
        ),
        GateReject::AllyCannotPayBlood => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::AllyCannotPayBlood,
        ),
        GateReject::InsufficientPool => UnplayableDiag::plain(UnplayableKind::InsufficientPool),
        GateReject::InsufficientBlood => UnplayableDiag::plain(UnplayableKind::InsufficientBlood),
        GateReject::InsufficientConvictions => {
            UnplayableDiag::plain(UnplayableKind::InsufficientConvictions)
        }
        GateReject::NoPreventableDamage => {
            UnplayableDiag::plain(UnplayableKind::NoPreventableDamage)
        }
        GateReject::Referendum(r) => classify_referendum(r),
        GateReject::Term(t) => classify_term_reject(t),
        GateReject::CanAttemptBlock => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresCanAttemptBlock,
        ),
        GateReject::ConditionNotMet => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
    }
}

fn classify_requirement(r: Requirement, card: Option<u16>) -> UnplayableDiag {
    use Requirement as R;
    match r {
        R::ActorSectIn(ss) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresSect,
            join_sects(ss),
        ),
        R::HostSect(s) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresSect,
            sect_tag(s),
        ),
        R::ActorTitleIn(ts) => UnplayableDiag {
            reason: UnplayableKind::MissingRequirement,
            expected: None,
            condition: Some(UnplayableCond::RequiresTitle),
            source: None,
            detail: join_titles(ts),
            n: None,
        },
        R::ActorClan(c) | R::HostClan(c) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresClan,
            clan_tag(c),
        ),
        R::ActorNotClan(c) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresNotClan,
            clan_tag(c),
        ),
        R::ActorVampire | R::HostVampire => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresVampire,
        ),
        R::ActorImbued => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresImbued,
        ),
        R::ActorAllyOf(_) | R::ActorAllyCard(_) => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresAlly,
        ),
        R::ActorBlackHand => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresBlackHand,
        ),
        R::ActorInfernal => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresInfernal,
        ),
        R::ActorRedList => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresRedList,
        ),
        R::ActorCapacityAtLeast(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresCapacityAtLeast,
            n,
        ),
        R::ActorCapacityAtMost(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresCapacityAtMost,
            n,
        ),
        R::ActorUnlocked => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresUnlocked,
        ),
        R::LockedActor => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresLocked,
        ),
        R::ActorReady => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresReady,
        ),
        R::ActorInTorpor | R::HostInTorpor => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresInTorpor,
        ),
        R::CardUnlocked => {
            UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::CardLocked)
        }
        R::HostUnlocked => {
            UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::HostLocked)
        }
        R::HostLocked => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresLocked,
        ),
        R::HostReady => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::HostNotReady,
        ),
        R::HostBloodAtMost(_) | R::HostBelowStartingLife => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::HostBelowCap,
        ),
        R::ActorBloodAtLeast(_) | R::HostBloodAtLeast(_) => {
            UnplayableDiag::plain(UnplayableKind::InsufficientBlood)
        }
        R::PoolAtLeast(_) | R::HostControllerPoolAtLeast(_) => {
            UnplayableDiag::plain(UnplayableKind::InsufficientPool)
        }
        R::ActorConvictionAtLeast(_) | R::HostConvictionAtLeast(_) => {
            UnplayableDiag::plain(UnplayableKind::InsufficientConvictions)
        }
        R::ActorWithout(holding) => match holding {
            cards::Holding::Named(name) => UnplayableDiag {
                reason: UnplayableKind::ConditionNotMet,
                expected: None,
                condition: Some(UnplayableCond::AlreadyHasCopy),
                source: LIBRARY
                    .iter()
                    .position(|c| c.name == name)
                    .map(|i| i as u16)
                    .or(card),
                detail: None,
                n: None,
            },
            cards::Holding::Label(_) | cards::Holding::MeleeWeapon | cards::Holding::Gun => {
                UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
            }
        },
        R::ControlsReadySect(ss) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresControlSect,
            join_sects(ss),
        ),
        R::ControlsReadyOfSect(s, n) => UnplayableDiag {
            reason: UnplayableKind::MissingRequirement,
            expected: None,
            condition: Some(UnplayableCond::RequiresControlSect),
            source: None,
            detail: Some(sect_tag(s).into()),
            n: (n > 1).then_some(n),
        },
        R::ControlsReadyTitled(ts) | R::ControlsReadyTitledOther(ts) => UnplayableDiag {
            reason: UnplayableKind::MissingRequirement,
            expected: None,
            condition: Some(UnplayableCond::RequiresControlTitle),
            source: None,
            detail: join_titles(ts),
            n: None,
        },
        R::ControlsReadyClan(c, n) => UnplayableDiag {
            reason: UnplayableKind::MissingRequirement,
            expected: None,
            condition: Some(UnplayableCond::RequiresControlClan),
            source: None,
            detail: Some(clan_tag(c)),
            n: (n > 1).then_some(n),
        },
        R::ControlsReadyBlackHand => UnplayableDiag::with_cond(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresBlackHand,
        ),
        R::ControlsReadyOnPath(p, _) => UnplayableDiag::with_cond_detail(
            UnplayableKind::MissingRequirement,
            UnplayableCond::RequiresPath,
            path_tag(p),
        ),
        R::HasEdge | R::HostControllerHasEdge => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresEdge,
        ),
        R::NoEdge => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoEdge,
        ),
        R::NotOwnTurn | R::OthersMinionPhase => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNotOwnTurn,
        ),
        R::HostControllerActive
        | R::CardControllerActive
        | R::CardControllersTurn
        | R::OwnMinionPhase => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresOwnTurn,
        ),
        R::CountersAtLeast(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresCounters,
            n,
        ),
        R::CountersAtMost(0) => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoCounters,
        ),
        R::LibraryAtLeast(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresLibraryCards,
            n,
        ),
        R::CryptNotEmpty => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresCryptCards,
        ),
        R::GehennaInPlay(n) | R::GehennaOfOthersInPlay(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresGehennaInPlay,
            n.max(1),
        ),
        R::NoGehennaInPlay => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoGehennaInPlay,
        ),
        R::HandHas(_, n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresHandCards,
            n.max(1),
        ),
        R::HandNotEmpty => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresHandCards,
            1,
        ),
        R::OwnAshNotEmpty => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
        ),
        R::OwnAshVampire => UnplayableDiag::with_cond_detail(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
            "vampire",
        ),
        R::OwnAshHas(of) => UnplayableDiag {
            reason: UnplayableKind::ConditionNotMet,
            expected: None,
            condition: Some(UnplayableCond::NoMatchingAshCard),
            source: None,
            detail: card_filter_tag(of).map(str::to_string),
            n: None,
        },
        R::AllyInAnyAsh => UnplayableDiag::with_cond_detail(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
            "ally",
        ),
        R::MinionInAnyAsh => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
        ),
        R::IsBleed => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresBleedAction,
        ),
        R::NotBleed => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNotBleedAction,
        ),
        R::IsPolitical => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresPoliticalAction,
        ),
        R::IsHunt | R::RulebookHunt => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresHuntAction,
        ),
        R::ActionDirected => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresDirectedAction,
        ),
        R::DirectedAtYou => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresDirectedAtYou,
        ),
        R::ActionUndirected => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresUndirectedAction,
        ),
        R::ActingVampire => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresActionByVampire,
        ),
        R::ActingAllyOrYounger => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresActionByYounger,
        ),
        R::NoBlockAttempt => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoBlockAttempt,
        ),
        R::BlocksDeclined | R::AfterBlocksDeclined => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresBlocksDeclined,
        ),
        R::NoVotesCast => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoVotesCast,
        ),
        R::FirstRound => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresFirstRound,
        ),
        R::NotFirstRound => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNotFirstRound,
        ),
        R::OpponentVampire => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresOpponentVampire,
        ),
        R::OpponentAlly | R::OpponentNonMortalAlly => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresOpponentAlly,
        ),
        R::CombatOpponentYounger => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresOpponentYounger,
        ),
        R::DamagePending
        | R::StrikeDamagePending
        | R::StrikeNormalDamagePending
        | R::EffectNormalDamagePending => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresDamagePending,
        ),
        R::NoAimYet => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoAimYet,
        ),
        R::CanAttemptBlock | R::CanAttemptBlockLocked | R::CanAttemptBlockAnyone => {
            UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::RequiresCanAttemptBlock,
            )
        }
        R::NoOptionalActionThisTurn => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresNoOptionalActionYet,
        ),
        R::PlayedCard(_) | R::PlayedCardType(_) | R::PlayedRequiresDiscipline(_) => {
            UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::RequiresPlayedCardMatch,
            )
        }
        R::EnteredBeforeThisTurn | R::EnteredBeforeThisAction => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::EnteredThisTurn,
        ),
        R::MasterPhaseActionLeft => UnplayableDiag::plain(UnplayableKind::NoMasterPhaseAction),
        R::RangeClose | R::RangeLong => UnplayableDiag::plain(UnplayableKind::WrongCombatRange),
        R::StealthNeeded
        | R::InterceptNeeded
        | R::YourAttemptNeedsIntercept
        | R::AnyAttemptNeedsIntercept => UnplayableDiag::plain(UnplayableKind::NotNeeded),
        R::ActorTitleNotIn(_) | R::ActorNotBlackHand => {
            UnplayableDiag::plain(UnplayableKind::MissingRequirement)
        }
        R::AnyOf(alts) => {
            if !alts.is_empty() && alts.iter().all(|alt| matches!(alt, [R::ActorSectIn(_)])) {
                let sects: Vec<Sect> = alts
                    .iter()
                    .filter_map(|alt| match alt {
                        [R::ActorSectIn(ss)] => Some(ss.iter().copied()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                if !sects.is_empty() {
                    return UnplayableDiag::with_cond_detail(
                        UnplayableKind::MissingRequirement,
                        UnplayableCond::RequiresSect,
                        join_sects(&sects),
                    );
                }
            }
            let clans: Vec<String> = alts
                .iter()
                .filter_map(|alt| match alt {
                    [R::ActorClan(c)] => Some(clan_tag(c)),
                    _ => None,
                })
                .collect();
            if clans.len() == alts.len() && !clans.is_empty() {
                return UnplayableDiag::with_cond_detail(
                    UnplayableKind::MissingRequirement,
                    UnplayableCond::RequiresClan,
                    clans.join("/"),
                );
            }
            UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
        }
        _ => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
    }
}

fn classify_no_target(spec: TargetSpec) -> UnplayableDiag {
    match spec.kind {
        TargetKind::Seat => {
            UnplayableDiag::with_cond(UnplayableKind::NoTarget, UnplayableCond::NoTargetMethuselah)
        }
        TargetKind::Uncontrolled => UnplayableDiag::with_cond(
            UnplayableKind::NoTarget,
            UnplayableCond::NoTargetUncontrolled,
        ),
        TargetKind::Card => {
            let subtype = spec.filter.iter().find_map(|r| match *r {
                Requirement::TargetCard(f) => card_filter_tag(f),
                _ => None,
            });
            UnplayableDiag {
                reason: UnplayableKind::NoTarget,
                expected: None,
                condition: Some(UnplayableCond::NoTargetCardInPlay),
                source: None,
                detail: subtype.map(str::to_string),
                n: None,
            }
        }
        TargetKind::Minion => {
            let f = spec.filter;
            let cond = if f.contains(&Requirement::TargetInTorpor) {
                UnplayableCond::NoTargetInTorpor
            } else if f.contains(&Requirement::Younger) {
                UnplayableCond::NoTargetYounger
            } else if f.contains(&Requirement::TargetLocked) {
                UnplayableCond::NoTargetLocked
            } else if f.contains(&Requirement::TargetUnlocked) {
                UnplayableCond::NoTargetUnlocked
            } else if f.contains(&Requirement::Controlled) {
                UnplayableCond::NoTargetOwnMinion
            } else if f.contains(&Requirement::NotControlled) {
                UnplayableCond::NoTargetOpposingMinion
            } else if f.contains(&Requirement::TargetAlly)
                || f.iter().any(|r| matches!(r, Requirement::TargetAllyOf(_)))
            {
                UnplayableCond::NoTargetAlly
            } else if f.contains(&Requirement::TargetVampire) {
                UnplayableCond::NoTargetVampire
            } else {
                UnplayableCond::NoTargetMinion
            };
            UnplayableDiag::with_cond(UnplayableKind::NoTarget, cond)
        }
    }
}

fn classify_ability_terms(
    terms: Terms,
    seat: SeatId,
    action: Option<&crate::actions::ActionCtx>,
) -> UnplayableDiag {
    match terms {
        Terms::EquipFromHand { .. } => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoEquippableInHand,
        ),
        Terms::EmployFromHand(_) | Terms::EmployFromHandIgnoring(_) => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoEmployableInHand,
        ),
        Terms::Discard { n, .. } | Terms::DiscardSameName(n) => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughDiscardCards,
            n,
        ),
        Terms::DiscardAny { .. } => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NotEnoughDiscardCards,
            1,
        ),
        Terms::RemoveFromAnyAsh { of } | Terms::RemoveFromPreyAsh { of } => UnplayableDiag {
            reason: UnplayableKind::ConditionNotMet,
            expected: None,
            condition: Some(UnplayableCond::NoMatchingAshCard),
            source: None,
            detail: card_filter_tag(of).map(str::to_string),
            n: None,
        },
        Terms::OwnAshVampire => UnplayableDiag::with_cond_detail(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
            "vampire",
        ),
        Terms::AshCard
        | Terms::CombatPlayedAshCard
        | Terms::ActionCombatPlayedAshCard
        | Terms::PreyAshPair => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoMatchingAshCard,
        ),
        Terms::OtherOwnReadySuperiorDiscipline
        | Terms::InferiorDiscipline
        | Terms::AnyDiscipline => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoDisciplineToGain,
        ),
        Terms::XUnlockedHeld(_) => UnplayableDiag::with_cond(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::NoUnlockedHolding,
        ),
        Terms::XPool => UnplayableDiag::plain(UnplayableKind::InsufficientPool),
        Terms::XCounters => UnplayableDiag::with_cond_n(
            UnplayableKind::ConditionNotMet,
            UnplayableCond::RequiresCounters,
            1,
        ),
        Terms::XBloodToOneAboveIntercept => UnplayableDiag::plain(UnplayableKind::NotNeeded),
        // Only name hand-card requirement when it reads viewer's own hand.
        Terms::ActingHandCard(_) if action.is_some_and(|a| a.seat == seat) => {
            UnplayableDiag::with_cond_n(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::RequiresHandCards,
                1,
            )
        }
        Terms::ActingHandCard(_)
        | Terms::DirectedHandCard
        | Terms::Count { .. }
        | Terms::XPoolUpTo(_)
        | Terms::XBlood
        | Terms::XCountersAboveTargetCapacity
        | Terms::LifeFromTarget
        | Terms::VampireToHoldTarget { .. }
        | Terms::BloodRange { .. }
        | Terms::UpToTargetBlood
        | Terms::XBloodIn { .. }
        | Terms::XConvictions
        | Terms::XHeldForTarget(_)
        | Terms::UpToMargin(_)
        | Terms::CopiesControlled
        | Terms::OwnReadyUnlockedOfClan(_)
        | Terms::BurnNamedInPlay(_)
        | Terms::PreyAshCard
        | Terms::AnyAshAlly
        | Terms::AnyAshBurnedAlly
        | Terms::RecruitOrEmployFromHand
        | Terms::TauntPair
        | Terms::OptionalSecondTarget { .. }
        | Terms::OwnOfClan { .. }
        | Terms::OwnAllyOfSubtype(_)
        | Terms::XAnimalsInHand
        | Terms::AnyBlackHandVampire
        | Terms::CirclePicks(_)
        | Terms::OwnOtherMinionsUpTo(_)
        | Terms::SuperiorDiscipline
        | Terms::ActorSuperiorDiscipline
        | Terms::ActorGain
        | Terms::HandCards(_)
        | Terms::BoonPool
        | Terms::TargetCapacity
        | Terms::OwnAshBurnedVampire { .. }
        | Terms::OwnUncontrolled(_)
        | Terms::AshCards(_)
        | Terms::CommandPicks
        | Terms::HoldCardOfTarget
        | Terms::NamePlayedThisCombat
        | Terms::NamedReferendum
        | Terms::AnyCardName
        | Terms::XMinionPicks { .. }
        | Terms::ChooseYoungerClan
        | Terms::OwnAshMinionCardBurnedSinceLastTurn
        | Terms::NameInPlayOrAsh
        | Terms::AnyAshUniqueVampireWithBlood
        | Terms::XPointsAmongMinions { .. }
        | Terms::Discipline
        | Terms::SecondTarget { .. }
        | Terms::AnyVampireOfClan(_)
        | Terms::AnyAshPick(_)
        | Terms::OwnContestedVampire
        | Terms::OwnContestedCard
        | Terms::CardDestination(_)
        | Terms::XHandCardsUpTo(_)
        | Terms::XOwnAshCards(_)
        | Terms::XHandCards(_)
        | Terms::Clan
        | Terms::MinionPicks { .. }
        | Terms::OthersAshReferendum
        | Terms::UncontrolledSourceAny
        | Terms::PreySlot
        | Terms::StrikeFromHand(_)
        | Terms::XBloodWithinHand => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
    }
}

fn minion_card_face(st: &crate::state::GameState, m: MinionId) -> Option<(u16, bool)> {
    match st.minions[m.index()].kind {
        MinionKind::Vampire(card) | MinionKind::Imbued(card) | MinionKind::CryptAlly(card) => {
            Some((card, true))
        }
        MinionKind::Ally { card, .. }
        | MinionKind::Created { card, .. }
        | MinionKind::GreatBeast { card, .. }
        | MinionKind::Fury { card, .. } => Some((card, false)),
        MinionKind::Token { .. } | MinionKind::Represented { .. } => None,
    }
}

fn push_term(out: &mut Vec<StatTerm>, term: StatTerm) {
    if term.n == 0 && term.kind != StatTermKind::Base {
        return;
    }
    if term.kind == StatTermKind::Card {
        if let Some(existing) = out
            .iter_mut()
            .find(|t| t.kind == term.kind && t.card == term.card && t.crypt == term.crypt)
        {
            existing.n += term.n;
            return;
        }
    }
    out.push(term);
}

fn expected_timing(card: u16, def: &cards::CardDef) -> Option<ExpectedTiming> {
    let windows: Vec<Window> = def
        .modes
        .iter()
        .flat_map(|m| m.windows.iter().copied())
        .collect();
    if windows.is_empty() {
        return None;
    }
    let has = |w: Window| windows.contains(&w);
    if has(Window::MasterPhase) {
        return Some(ExpectedTiming::MasterPhase);
    }
    if has(Window::ActionDeclare)
        || has(Window::ActionDeclarePolitical)
        || has(Window::ActionDeclareEquip)
        || has(Window::ActionDeclareRecruit)
        || has(Window::ActionDeclareEmploy)
        || has(Window::ActionDeclarePower)
    {
        return Some(ExpectedTiming::MinionPhase);
    }
    if has(Window::ActionAfterResolution)
        || has(Window::ActionAfterDiablerie)
        || has(Window::ActionQueuedCombat)
    {
        return Some(ExpectedTiming::AfterResolution);
    }
    if has(Window::ActionAsAnnounced) || has(Window::ReactionAsAnnounced) {
        return Some(ExpectedTiming::ActionAnnounced);
    }
    if has(Window::ActionBlocksDeclined) || has(Window::ActionWouldBeSuccessful) {
        return Some(ExpectedTiming::BlocksDeclined);
    }
    if has(Window::ActionBlockAttempt)
        || has(Window::ActionStealthIntercept)
        || has(Window::ReactionUnlock)
        || has(Window::ReactionUnlockAttempt)
        || has(Window::Wake)
    {
        return Some(ExpectedTiming::BlockWindow);
    }
    if windows.iter().any(|w| w.is_combat()) {
        return Some(ExpectedTiming::Combat);
    }
    if has(Window::Referendum) {
        return Some(ExpectedTiming::Referendum);
    }
    if has(Window::CardAsPlayed) {
        return Some(ExpectedTiming::AsPlayed);
    }
    if has(Window::UnlockPhaseAny) || has(Window::UnlockPhaseOwn) || has(Window::UnlockConviction) {
        return Some(ExpectedTiming::UnlockPhase);
    }
    if has(Window::DiscardPhase) || has(Window::DiscardPhaseAction) {
        return Some(ExpectedTiming::DiscardPhase);
    }
    let types = LIBRARY[card as usize].types;
    if types.contains(&CardType::Reaction) {
        return Some(ExpectedTiming::Reaction);
    }
    if types.contains(&CardType::Combat) {
        return Some(ExpectedTiming::Combat);
    }
    None
}

impl Engine {
    fn open_windows_for(&self, req: &DecisionRequest, card: Option<u16>) -> Vec<Window> {
        let (mut open, any_impulse) = self.play_windows_for(req.window, req.seat);
        if any_impulse {
            open.push(Window::AnyImpulse);
        }
        if req.window == WindowLabel::ActionAfterResolution
            && self.action().is_some_and(|a| {
                matches!(a.state, crate::actions::ActionState::AfterDiablerie(..))
                    && a.hunt_in_combat.is_some()
            })
            && card.is_some_and(|c| {
                cards::lookup(c).is_some_and(|def| {
                    def.modes
                        .iter()
                        .any(|m| m.windows.contains(&Window::ActionAfterDiablerie))
                })
            })
        {
            open.push(Window::CombatUntimed);
        }
        open
    }

    fn matching_modes<'a>(
        &self,
        req: &DecisionRequest,
        card: u16,
        def: &'a cards::CardDef,
    ) -> Vec<(usize, &'a cards::ModeDef)> {
        let open = self.open_windows_for(req, Some(card));
        let pre_vote = req.window == WindowLabel::ReferendumPolling
            && self.referendum().is_some_and(|r| r.pre_vote.is_some());
        let aim_only = req.window == WindowLabel::CombatStrike
            && self.combat().is_some_and(|c| {
                matches!(c.step, CombatStep::ChooseStrike(i) if c.second_swap.is_none() && c.sides[i].chosen)
            });
        let marking = self.combat().is_some_and(|c| c.marking);
        let lib = &LIBRARY[card as usize];

        def.modes
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                if !m.windows.iter().any(|w| open.contains(w)) {
                    return false;
                }
                if pre_vote && !m.requires.contains(&Requirement::NoVotesCast) {
                    return false;
                }
                if aim_only
                    && !lib.labels.contains(&Label::Aim)
                    && !m.effects.iter().any(|e| {
                        matches!(
                            e,
                            Effect::PlayCombatFromAsh | Effect::PlayCombatFromOpposingAsh
                        )
                    })
                {
                    return false;
                }
                if marking
                    && !m.windows.contains(&Window::AnyImpulse)
                    && !m.requires.contains(&Requirement::OpponentJustLostToDamage)
                {
                    return false;
                }
                true
            })
            .collect()
    }

    /// Public/viewer-known reason why `card` in `req.seat`'s hand is not
    /// currently playable in `req`.
    pub fn explain_unplayable_card(&self, req: &DecisionRequest, card: u16) -> UnplayableDiag {
        let seat = req.seat;
        let st = &self.state;
        let Some(def) = cards::lookup(card) else {
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        };

        if req.window == WindowLabel::MasterPhase
            && st.mpa_left(seat) == 0
            && def
                .modes
                .iter()
                .any(|m| m.windows.contains(&Window::MasterPhase))
        {
            return UnplayableDiag::plain(UnplayableKind::NoMasterPhaseAction);
        }

        if req.window == WindowLabel::MinionPhase
            && !self.dues(req).is_empty()
            && def.modes.iter().any(|m| {
                m.windows.iter().any(|w| {
                    matches!(
                        w,
                        Window::ActionDeclare
                            | Window::ActionDeclarePolitical
                            | Window::ActionDeclareEquip
                            | Window::ActionDeclareRecruit
                            | Window::ActionDeclareEmploy
                            | Window::ActionDeclarePower
                    )
                })
            })
        {
            return UnplayableDiag::plain(UnplayableKind::MandatoryActionDue);
        }

        if req.window == WindowLabel::BloodHuntPolling
            && !LIBRARY[card as usize].types.contains(&CardType::Master)
        {
            return UnplayableDiag {
                reason: UnplayableKind::WrongWindow,
                expected: expected_timing(card, def),
                condition: None,
                source: None,
                detail: None,
                n: None,
            };
        }

        let matching = self.matching_modes(req, card, def);
        if matching.is_empty() {
            return UnplayableDiag {
                reason: UnplayableKind::WrongWindow,
                expected: expected_timing(card, def),
                condition: None,
                source: None,
                detail: None,
                n: None,
            };
        }

        let played = (req.window == WindowLabel::CardAsPlayed)
            .then(|| self.as_played_top())
            .flatten();
        let canceled = req.window == WindowLabel::CardAsPlayed && self.as_played_canceled();

        let mut best: Option<UnplayableDiag> = None;
        for (mi, mode) in matching {
            let diag = self.diagnose_mode(seat, card, mi, mode, played, canceled);
            if best.as_ref().is_none_or(|b| diag.better_deep(b)) {
                best = Some(diag);
            }
        }
        best.unwrap_or_else(|| UnplayableDiag::plain(UnplayableKind::ConditionNotMet))
    }

    /// Public/viewer-known reason why a hand card offered for another minion
    /// cannot be played by `actor` in `req`.
    pub fn explain_unplayable_for_actor(
        &self,
        req: &DecisionRequest,
        card: u16,
        actor: MinionId,
    ) -> Option<UnplayableDiag> {
        let def = cards::lookup(card)?;
        let matching = self.matching_modes(req, card, def);
        let played = (req.window == WindowLabel::CardAsPlayed)
            .then(|| self.as_played_top())
            .flatten();
        let action = self.action();
        let combat = self.combat();
        let referendum = self.referendum();
        let seat = req.seat;
        let st = &self.state;
        let v = st.minions.get(actor.index())?;

        let mut best: Option<UnplayableDiag> = None;
        for (mi, mode) in matching {
            if matches!(mode.actor, Actor::Methuselah) {
                continue;
            }
            if !self.actor_candidates(seat, mode).contains(&Some(actor)) {
                let d = match mode.actor {
                    Actor::AnyReadyVampire
                    | Actor::OtherMethuselahsVampire
                    | Actor::AnyMethuselahsVampire
                    | Actor::UnlockedOutOfCombat
                    | Actor::OutOfCombatVampire
                        if !v.is_vampire() =>
                    {
                        UnplayableDiag::with_cond(
                            UnplayableKind::MissingRequirement,
                            UnplayableCond::RequiresVampire,
                        )
                    }
                    Actor::ActingCandidate
                    | Actor::OtherMethuselahsMinion
                    | Actor::AnyMethuselahsMinion
                    | Actor::ReactingMinion
                    | Actor::ActingOrReactingMinion
                    | Actor::MasterForMinion => {
                        let want_torpor = mode.requires.contains(&Requirement::ActorInTorpor);
                        let want_locked = mode.requires.contains(&Requirement::LockedActor);
                        let may_locked = mode.requires.contains(&Requirement::MayBeLocked);
                        if want_torpor && !v.in_torpor {
                            UnplayableDiag::with_cond(
                                UnplayableKind::MissingRequirement,
                                UnplayableCond::RequiresInTorpor,
                            )
                        } else if want_torpor && !v.is_vampire() {
                            UnplayableDiag::with_cond(
                                UnplayableKind::MissingRequirement,
                                UnplayableCond::RequiresVampire,
                            )
                        } else if !want_torpor && !v.ready() {
                            UnplayableDiag::with_cond(
                                UnplayableKind::MissingRequirement,
                                UnplayableCond::RequiresReady,
                            )
                        } else if want_locked && !v.locked {
                            UnplayableDiag::with_cond(
                                UnplayableKind::MissingRequirement,
                                UnplayableCond::RequiresLocked,
                            )
                        } else if v.locked && !may_locked && !want_locked {
                            UnplayableDiag::with_cond(
                                UnplayableKind::MissingRequirement,
                                UnplayableCond::RequiresUnlocked,
                            )
                        } else {
                            continue;
                        }
                    }
                    Actor::AnyReadyVampire if !v.ready() => UnplayableDiag::with_cond(
                        UnplayableKind::MissingRequirement,
                        UnplayableCond::RequiresReady,
                    ),
                    Actor::UnlockedOutOfCombat if v.locked => UnplayableDiag::with_cond(
                        UnplayableKind::MissingRequirement,
                        UnplayableCond::RequiresUnlocked,
                    ),
                    Actor::Methuselah
                    | Actor::ActingMinion
                    | Actor::Host
                    | Actor::Controller
                    | Actor::ControllersPrey
                    | Actor::Combatant
                    | Actor::ForOwnCombatant
                    | Actor::OtherOwnMinion
                    | Actor::OwnOutOfCombat
                    | Actor::ChosenController
                    | Actor::AnyReadyVampire
                    | Actor::OpposingCombatant
                    | Actor::UnlockedOutOfCombat
                    | Actor::HostOutOfCombat
                    | Actor::HostAnyCombat
                    | Actor::HostControllersPrey
                    | Actor::HostControllersPredator
                    | Actor::OtherMethuselahsVampire
                    | Actor::OutOfCombatVampire
                    | Actor::BledMethuselah
                    | Actor::AnyMethuselahsVampire
                    | Actor::BurningVampire
                    | Actor::HuntedVampire
                    | Actor::OtherMethuselahOfHost
                    | Actor::OutOfCombatMinion => continue,
                };
                if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                    best = Some(d);
                }
                continue;
            }
            if let Err(r) = self.play_mode_card_gates(action, seat, card, mi, mode) {
                let d = diag_from_reject(r, card, mi);
                if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                    best = Some(d);
                }
                continue;
            }
            let d = self.diagnose_actor(
                seat,
                card,
                mi,
                mode,
                Some(actor),
                played,
                action,
                combat,
                referendum,
            );
            if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                best = Some(d);
            }
        }
        best
    }

    /// Public/viewer-known reason why an own in-play card with an active
    /// ability in `req.window` cannot use it right now, or `None` if it has no
    /// ability timed in this window.
    pub fn explain_in_play_card(
        &self,
        req: &DecisionRequest,
        id: CardId,
    ) -> Option<UnplayableDiag> {
        let st = &self.state;
        let c = st.cards.get(id.index())?;
        if !c.in_play
            || c.out_of_play
            || c.effect_only
            || cards::became(c.card, c.mode)
            || st.text_suppressed(id)
        {
            return None;
        }
        let seat = req.seat;
        let owned = st.card_controller(id) == seat
            || c.bearer()
                .is_some_and(|h| st.minions[h.index()].owner == seat);
        if !owned {
            return None;
        }
        let def = cards::lookup(c.card)?;
        let open = self.ability_windows_for(req.window, seat);
        if c.contested {
            let timed = def
                .abilities
                .iter()
                .any(|a| a.windows.iter().any(|w| open.contains(w)));
            return timed.then(|| {
                UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::CardContested)
            });
        }
        self.diagnose_in_play_abilities(
            req,
            AbilitySource::Card(id),
            def.abilities,
            &open,
            Some(c.card),
        )
    }

    /// Public/viewer-known reason why an own minion with a printed ability in
    /// `req.window` cannot use it right now, or `None` if it has no printed
    /// ability timed in this window.
    pub fn explain_in_play_minion(
        &self,
        req: &DecisionRequest,
        m: MinionId,
    ) -> Option<UnplayableDiag> {
        let st = &self.state;
        let v = st.minions.get(m.index())?;
        if !v.present() || v.owner != req.seat {
            return None;
        }
        let def = cards::vampire_of(v)?;
        if def.abilities.is_empty() {
            return None;
        }
        let open = self.ability_windows_for(req.window, req.seat);
        self.diagnose_in_play_abilities(req, AbilitySource::Vampire(m), def.abilities, &open, None)
    }

    fn diagnose_in_play_abilities(
        &self,
        req: &DecisionRequest,
        source: AbilitySource,
        abilities: &[cards::ModeDef],
        open: &[Window],
        card_id: Option<u16>,
    ) -> Option<UnplayableDiag> {
        let seat = req.seat;
        let st = &self.state;
        let action = self.action();
        let action_view = action.map(crate::actions::ActionView::live);
        let dues = req.window == WindowLabel::MinionPhase && !self.dues(req).is_empty();

        let mut best: Option<UnplayableDiag> = None;
        for (ai, ability) in abilities.iter().enumerate() {
            let matched_window = ability.windows.iter().copied().find(|w| open.contains(w));
            let Some(window) = matched_window else {
                continue;
            };
            if req.window == WindowLabel::MasterPhase
                && st.mpa_left(seat) == 0
                && ability.effects.contains(&Effect::SpendMasterPhaseAction)
            {
                let d = UnplayableDiag::plain(UnplayableKind::NoMasterPhaseAction);
                if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                    best = Some(d);
                }
                continue;
            }
            if dues
                && ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::DeclareAction(_)))
            {
                let d = UnplayableDiag::plain(UnplayableKind::MandatoryActionDue);
                if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                    best = Some(d);
                }
                continue;
            }

            let users: Vec<Option<MinionId>> = match ability.actor {
                Actor::AnyReadyVampire => st
                    .minions_of(seat)
                    .filter(|&m| {
                        st.minions[m.index()].ready() && st.minions[m.index()].is_vampire()
                    })
                    .map(Some)
                    .collect(),
                Actor::UnlockedOutOfCombat => st
                    .minions_of(seat)
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.is_vampire()
                            && !v.locked
                            && self
                                .combat()
                                .is_none_or(|cb| cb.side_of_minion(m).is_none())
                    })
                    .map(Some)
                    .collect(),
                Actor::OutOfCombatVampire => st
                    .minions_of(seat)
                    .filter(|&m| {
                        st.minions[m.index()].is_vampire()
                            && self
                                .combat()
                                .is_none_or(|cb| cb.side_of_minion(m).is_none())
                    })
                    .map(Some)
                    .collect(),
                Actor::OutOfCombatMinion => st
                    .minions_of(seat)
                    .filter(|&m| {
                        self.combat()
                            .is_none_or(|cb| cb.side_of_minion(m).is_none())
                    })
                    .map(Some)
                    .collect(),
                Actor::ActingCandidate | Actor::AnyMethuselahsMinion => st
                    .minions_of(seat)
                    .filter(|&m| st.minions[m.index()].ready())
                    .map(Some)
                    .collect(),
                Actor::AnyMethuselahsVampire => st
                    .minions_of(seat)
                    .filter(|&m| st.minions[m.index()].is_vampire())
                    .map(Some)
                    .collect(),
                Actor::Combatant => self
                    .combat()
                    .and_then(|cb| cb.side_of(seat).map(|i| cb.sides[i].minion))
                    .filter(|m| st.minions[m.index()].present())
                    .map(Some)
                    .into_iter()
                    .collect(),
                Actor::ActingMinion => {
                    let Some(a) = action else {
                        continue;
                    };
                    if !st.minions[a.acting.index()].present() {
                        continue;
                    }
                    vec![None]
                }
                Actor::ChosenController => {
                    let AbilitySource::Card(cid) = source else {
                        continue;
                    };
                    let Some(&m) = st.cards[cid.index()].chosen.first() else {
                        continue;
                    };
                    if !st.minions[m.index()].present() {
                        continue;
                    }
                    vec![None]
                }
                Actor::Host
                | Actor::ForOwnCombatant
                | Actor::HostOutOfCombat
                | Actor::HostAnyCombat => {
                    let for_own = ability.actor == Actor::ForOwnCombatant;
                    let host = match source {
                        AbilitySource::Card(cid) => {
                            let c = &st.cards[cid.index()];
                            let unhosted = self
                                .combat()
                                .filter(|_| {
                                    for_own
                                        && c.bearer().is_none()
                                        && st.card_controller(cid) == seat
                                })
                                .and_then(|cb| cb.side_of(seat).map(|i| cb.sides[i].minion));
                            c.bearer()
                                .filter(|h| st.minions[h.index()].owner == seat)
                                .or(unhosted)
                        }
                        AbilitySource::Vampire(m) => Some(m),
                    };
                    let Some(host) = host.filter(|h| st.minions[h.index()].present()) else {
                        continue;
                    };
                    let placed = match (ability.actor, self.combat()) {
                        (Actor::Host, Some(cb)) => {
                            cb.side_of(seat).is_some()
                                && cb.side_of(seat) == cb.side_of_minion(host)
                        }
                        (Actor::ForOwnCombatant, Some(cb)) => cb.side_of(seat).is_some(),
                        (Actor::HostOutOfCombat, Some(cb)) => cb.side_of_minion(host).is_none(),
                        (Actor::HostAnyCombat, Some(_)) => true,
                        (
                            Actor::ForOwnCombatant | Actor::HostOutOfCombat | Actor::HostAnyCombat,
                            None,
                        ) => false,
                        (Actor::Host, None) => true,
                        (other, _) => unreachable!("unexpected host actor: {other:?}"),
                    };
                    if !placed {
                        continue;
                    }
                    vec![None]
                }
                Actor::Methuselah | Actor::Controller | Actor::ControllersPrey => vec![None],
                Actor::OpposingCombatant
                | Actor::ReactingMinion
                | Actor::ActingOrReactingMinion
                | Actor::OtherOwnMinion
                | Actor::OwnOutOfCombat
                | Actor::MasterForMinion
                | Actor::HostControllersPrey
                | Actor::HostControllersPredator
                | Actor::OtherMethuselahsMinion
                | Actor::OtherMethuselahsVampire
                | Actor::BledMethuselah
                | Actor::BurningVampire
                | Actor::HuntedVampire
                | Actor::OtherMethuselahOfHost => continue,
            };
            if users.is_empty() {
                let d = UnplayableDiag::plain(UnplayableKind::NoActor);
                if best.as_ref().is_none_or(|b| d.better_deep(b)) {
                    best = Some(d);
                }
                continue;
            }

            for user in users {
                let diag = match self.ability_gate_check(
                    seat,
                    window,
                    source,
                    ai as u8,
                    user,
                    action_view,
                ) {
                    Ok(u) => {
                        let host = u.host.or_else(|| match source {
                            AbilitySource::Card(cid) => st.cards[cid.index()].bearer(),
                            AbilitySource::Vampire(m) => Some(m),
                        });
                        let targets = self.ability_valid_targets(
                            seat,
                            source,
                            ability,
                            host,
                            user,
                            action_view,
                        );
                        if targets.is_empty() {
                            if let Some(spec) = ability.target {
                                classify_no_target(spec)
                            } else {
                                UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
                            }
                        } else {
                            continue;
                        }
                    }
                    Err(AbilityReject::NotYourSeat | AbilityReject::WrongWindow) => continue,
                    Err(reject) => {
                        let u = self.ability_user(source, ai as u8, seat, user);
                        let mut shallow = match reject {
                            AbilityReject::Requirement(_) => None,
                            other => Some(self.diag_from_ability_reject(other, seat, action)),
                        };
                        for &r in ability.requires {
                            if !self.ability_holds(r, seat, source, ability.actor, u, action_view) {
                                let d = classify_requirement(r, card_id);
                                if shallow.as_ref().is_none_or(|s| d.better_shallow(s)) {
                                    shallow = Some(d);
                                }
                            }
                        }
                        shallow.unwrap_or_else(|| {
                            UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
                        })
                    }
                };
                if best.as_ref().is_none_or(|b| diag.better_deep(b)) {
                    best = Some(diag);
                }
            }
        }
        best
    }

    fn diag_from_ability_reject(
        &self,
        reject: AbilityReject,
        seat: SeatId,
        action: Option<&crate::actions::ActionCtx>,
    ) -> UnplayableDiag {
        match reject {
            AbilityReject::NotYourSeat | AbilityReject::WrongWindow => {
                UnplayableDiag::plain(UnplayableKind::WrongWindow)
            }
            AbilityReject::AlreadyUsedPhase => UnplayableDiag::with_cond(
                UnplayableKind::AlreadyPlayedTurn,
                UnplayableCond::AlreadyUsedPhase,
            ),
            AbilityReject::AlreadyUsedLimit(limit) => match limit {
                Some(Limit::PerGame) => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedGame),
                Some(
                    Limit::PerCombat
                    | Limit::PerCombatCard
                    | Limit::PerCombatThisMode
                    | Limit::OnePerCombat
                    | Limit::TwicePerCombat
                    | Limit::PerRound
                    | Limit::PerRoundCard
                    | Limit::PerExchange
                    | Limit::NotAfterLastRound,
                ) => UnplayableDiag::with_cond(
                    UnplayableKind::AlreadyPlayedTurn,
                    UnplayableCond::AlreadyUsedCombat,
                ),
                Some(
                    Limit::PerAction
                    | Limit::PerActionCard
                    | Limit::OnePerAction
                    | Limit::OnePerActionThisMode,
                ) => UnplayableDiag::with_cond(
                    UnplayableKind::AlreadyPlayedTurn,
                    UnplayableCond::AlreadyUsedAction,
                ),
                Some(Limit::PerPhaseEach | Limit::PerPhaseEachTarget) => UnplayableDiag::with_cond(
                    UnplayableKind::AlreadyPlayedTurn,
                    UnplayableCond::AlreadyUsedPhase,
                ),
                Some(
                    Limit::PerTurn
                    | Limit::PerTurnCard
                    | Limit::BetweenUnlockPhases
                    | Limit::PerReferendum
                    | Limit::PerReferendumCard
                    | Limit::PerReferendumEachUser
                    | Limit::PerReferendumEachSeat,
                )
                | None => UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn),
            },
            AbilityReject::InsufficientBlood => {
                UnplayableDiag::plain(UnplayableKind::InsufficientBlood)
            }
            AbilityReject::InsufficientPool => {
                UnplayableDiag::plain(UnplayableKind::InsufficientPool)
            }
            AbilityReject::AllyCannotPayBlood => UnplayableDiag::with_cond(
                UnplayableKind::MissingRequirement,
                UnplayableCond::AllyCannotPayBlood,
            ),
            AbilityReject::Barred => UnplayableDiag::plain(UnplayableKind::Barred),
            AbilityReject::StolenThisRound => {
                UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::StolenThisRound)
            }
            AbilityReject::EquipmentUnusable => {
                UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::EquipmentUnusable)
            }
            AbilityReject::WeaponUnusable => {
                UnplayableDiag::with_cond(UnplayableKind::Barred, UnplayableCond::WeaponUnusable)
            }
            AbilityReject::AlreadyPoliticalThisTurn => UnplayableDiag::with_cond(
                UnplayableKind::AlreadyPlayedTurn,
                UnplayableCond::AlreadyPoliticalThisTurn,
            ),
            AbilityReject::AlreadyPlayedTurn => {
                UnplayableDiag::plain(UnplayableKind::AlreadyPlayedTurn)
            }
            AbilityReject::UniqueInPlay => UnplayableDiag::plain(UnplayableKind::UniqueInPlay),
            AbilityReject::Referendum(r) => classify_referendum(r),
            AbilityReject::Terms(t) => classify_ability_terms(t, seat, action),
            AbilityReject::NoMatchingAshCard => UnplayableDiag::with_cond(
                UnplayableKind::ConditionNotMet,
                UnplayableCond::NoMatchingAshCard,
            ),
            AbilityReject::Requirement(r) => classify_requirement(r, None),
            AbilityReject::ConditionNotMet => {
                UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
            }
        }
    }

    fn diagnose_mode(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        played: Option<&PlayCtx>,
        as_played_canceled: bool,
    ) -> UnplayableDiag {
        let action = self.action();
        let combat = self.combat();
        let referendum = self.referendum();

        if as_played_canceled
            && mode
                .effects
                .iter()
                .any(|e| matches!(e, Effect::CancelPlayed { .. }))
        {
            return UnplayableDiag::plain(UnplayableKind::ConditionNotMet);
        }

        if let Err(reject) = self.play_mode_card_gates(action, seat, card, mi, mode) {
            return diag_from_reject(reject, card, mi);
        }

        let actors = self.actor_candidates(seat, mode);
        if actors.is_empty() {
            return UnplayableDiag::plain(UnplayableKind::NoActor);
        }

        let mut best: Option<UnplayableDiag> = None;
        for actor in actors {
            let diag = self.diagnose_actor(
                seat, card, mi, mode, actor, played, action, combat, referendum,
            );
            if best.as_ref().is_none_or(|b| diag.better_deep(b)) {
                best = Some(diag);
            }
        }
        best.unwrap_or_else(|| UnplayableDiag::plain(UnplayableKind::ConditionNotMet))
    }

    #[allow(clippy::too_many_arguments)]
    fn diagnose_actor(
        &self,
        seat: SeatId,
        card: u16,
        mi: usize,
        mode: &cards::ModeDef,
        actor: Option<MinionId>,
        played: Option<&PlayCtx>,
        action: Option<&crate::actions::ActionCtx>,
        combat: Option<&crate::combat::CombatCtx>,
        referendum: Option<&crate::referendum::ReferendumCtx>,
    ) -> UnplayableDiag {
        let st = &self.state;
        let as_vampire = actor.and_then(|m| cards::plays_card_as_vampire(st, m, card, mi));

        let mut shallow: Option<UnplayableDiag> = None;
        let mut record_diag = |d: UnplayableDiag| {
            if shallow.as_ref().is_none_or(|s| d.better_shallow(s)) {
                shallow = Some(d);
            }
        };

        if let Err(r) =
            self.mode_common_gates(action, combat, referendum, seat, card, mi, mode, actor)
        {
            record_diag(diag_from_reject(r, card, mi));
        }
        if !self.meets_clan_and_path(seat, card, actor) {
            let lib = &LIBRARY[card as usize];
            if !lib.clans.is_empty() {
                let clans = lib
                    .clans
                    .iter()
                    .map(|c| clan_tag(c))
                    .collect::<Vec<_>>()
                    .join("/");
                record_diag(UnplayableDiag::with_cond_detail(
                    UnplayableKind::MissingRequirement,
                    UnplayableCond::RequiresClan,
                    clans,
                ));
            } else if let Some(path) = lib.path {
                record_diag(UnplayableDiag::with_cond_detail(
                    UnplayableKind::MissingRequirement,
                    UnplayableCond::RequiresPath,
                    path_tag(path),
                ));
            } else {
                record_diag(UnplayableDiag::plain(UnplayableKind::MissingRequirement));
            }
        }
        if let Some(m) = actor {
            if let Err(r) =
                self.mode_actor_gates(action, combat, seat, card, None, mi, mode, m, as_vampire)
            {
                record_diag(diag_from_reject(r, card, mi));
            }
        }
        if let Err(r) =
            self.play_extra_actor_gates(action, combat, seat, card, None, mi, mode, actor, played)
        {
            record_diag(diag_from_reject(r, card, mi));
        }

        let action_view = action.map(crate::actions::ActionView::live);
        if !self.mode_requires_hold(
            seat,
            card,
            None,
            mi,
            mode,
            actor,
            played,
            action_view,
            combat,
            referendum,
            as_vampire,
            mode.waives_needed,
        ) {
            if combat
                .is_some_and(|c| matches!(c.step, CombatStep::Prevent(p) if c.preventable(p) == 0))
                && mode.effects.iter().any(|e| e.prevents())
            {
                record_diag(UnplayableDiag::plain(UnplayableKind::NoPreventableDamage));
            }
            for &r in mode.requires {
                if !self.mode_req_holds(
                    seat,
                    card,
                    None,
                    mi,
                    mode,
                    actor,
                    played,
                    action_view,
                    combat,
                    referendum,
                    as_vampire,
                    mode.waives_needed,
                    r,
                ) {
                    record_diag(classify_requirement(r, Some(card)));
                }
            }
        }

        if let Some(d) = shallow {
            return d;
        }

        let targets = self.play_targets(seat, card, mi, mode, actor, action, combat, referendum);
        let mut valid_targets = Vec::new();
        let mut term_reject: Option<TermReject> = None;
        for &t in &targets {
            match self.play_target_terms_reject(seat, actor, mode, t, &targets) {
                None => valid_targets.push(t),
                Some(r) if term_reject.is_none() => term_reject = Some(r),
                Some(_) => {}
            }
        }
        if valid_targets.is_empty() {
            if let Some(r) = term_reject {
                return classify_term_reject(r);
            }
            return match mode.target {
                Some(spec) => classify_no_target(spec),
                None => UnplayableDiag::plain(UnplayableKind::ConditionNotMet),
            };
        }
        let discount = self.play_recruit_discount(card, mi, mode, actor);
        if !valid_targets
            .iter()
            .any(|&t| self.play_target_affordable(seat, card, mi, actor, t, discount))
        {
            return UnplayableDiag::plain(UnplayableKind::InsufficientPool);
        }

        UnplayableDiag::plain(UnplayableKind::ConditionNotMet)
    }

    /// Source-attributed breakdown of live bleed amount; sums exactly to
    /// `ActionCtx::bleed_amount`.
    pub fn bleed_breakdown(&self) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        if a.kind != ActionKind::Bleed {
            return Vec::new();
        }
        let mut terms = Vec::new();
        let total = i32::from(a.collect_bleed(&self.state, &mut terms));
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of live action stealth; sums exactly to
    /// `ActionCtx::stealth`.
    pub fn stealth_breakdown(&self) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let total = a.collect_stealth(&self.state, &mut terms);
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of live intercept for `blocker`; sums
    /// exactly to `ActionCtx::intercept_of`.
    pub fn intercept_breakdown(&self, blocker: MinionId) -> Vec<StatTerm> {
        let Some(a) = self.action() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let total = a.collect_intercept(&self.state, blocker, &mut terms);
        finish_terms(terms, total)
    }

    /// Source-attributed breakdown of a combat damage strike; sums exactly to
    /// `CombatCtx::strike_told`.
    pub fn strike_breakdown(&self, side_idx: usize, k: cards::StrikeKind) -> Vec<StatTerm> {
        let Some(c) = self.combat() else {
            return Vec::new();
        };
        let mut terms = Vec::new();
        let Some(hit) = c.collect_strike_told(&self.state, self.action(), side_idx, k, &mut terms)
        else {
            return Vec::new();
        };
        finish_terms(terms, i32::from(hit.n))
    }

    /// Public active effects, lasting ash-heap effects, timed modifiers, and
    /// turn/action/combat restrictions currently affecting the table.
    pub fn active_effects(&self) -> Vec<ActiveEffect> {
        let st = &self.state;
        let mut out = Vec::new();

        if st.turn_reversed.0 > 0 {
            out.push(ActiveEffect {
                kind: ActiveEffectTag::TurnsReversed,
                scope: ActiveScope::Table,
                card: None,
                crypt: false,
                seat: None,
                minion: None,
                n: None,
                detail: None,
            });
        }

        for &card in &st.barred_this_turn {
            out.push(ActiveEffect {
                kind: ActiveEffectTag::CardBarred,
                scope: ActiveScope::Table,
                card: Some(card),
                crypt: false,
                seat: None,
                minion: None,
                n: None,
                detail: None,
            });
        }

        for &(m, clan) in &st.clan_block_bans.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ClanBlockBan,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: Some(clan.to_string()),
                });
            }
        }

        for &(m, clan) in &st.blocker_clan_bans.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::BlockerClanBan,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: Some(clan.to_string()),
                });
            }
        }

        for &(acting, blind) in &st.blind_spots {
            if st.minions[acting.index()].present() && st.minions[blind.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::BlindSpot,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(blind),
                    n: None,
                    detail: None,
                });
            }
        }

        for &m in &st.equipment_barred {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::EquipmentBarred,
                    scope: ActiveScope::Combat,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        for &m in &st.retainers_silenced.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::RetainersSilenced,
                    scope: ActiveScope::Combat,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        for &(m, _) in &st.forced_bleeds.0 {
            if st.minions[m.index()].present() {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ForcedBleed,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n: None,
                    detail: None,
                });
            }
        }

        let mut seen_lasting: Vec<(u16, Option<MinionId>, Option<SeatId>)> = Vec::new();
        for c in st
            .cards
            .iter()
            .filter(|c| c.present() && c.host.is_none_or(|m| st.minions[m.index()].present()))
        {
            let lib = &LIBRARY[c.card as usize];
            let is_table_event =
                lib.types.contains(&CardType::Event) || lib.labels.contains(&Label::Gehenna);
            if c.effect_only || is_table_event {
                let seat = (!is_table_event && c.host.is_none()).then_some(c.controller);
                let key = (c.card, c.host, seat);
                if !seen_lasting.contains(&key) {
                    seen_lasting.push(key);
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::LastingEffect,
                        scope: if c.host.is_some() {
                            ActiveScope::Minion
                        } else if is_table_event {
                            ActiveScope::Table
                        } else {
                            ActiveScope::Seat
                        },
                        card: Some(c.card),
                        crypt: false,
                        seat,
                        minion: c.host,
                        n: (c.counters > 0).then_some(i32::from(c.counters)),
                        detail: None,
                    });
                }
            }
        }

        for (si, s) in st.seats.iter().enumerate() {
            if s.ousted {
                continue;
            }
            let seat = SeatId(si as u8);
            for (stat, tag) in [
                (TimedStat::HandSize, "hand_size"),
                (TimedStat::HuntStealth, "hunt_stealth"),
                (TimedStat::ExtraDraws, "extra_draws"),
                (TimedStat::MinionActionStealth, "minion_stealth"),
                (TimedStat::VampireActionStealth, "vampire_stealth"),
            ] {
                let n = s.timed.total(stat);
                if n != 0 {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::TimedModifier,
                        scope: ActiveScope::Seat,
                        card: None,
                        crypt: false,
                        seat: Some(seat),
                        minion: None,
                        n: Some(n),
                        detail: Some(tag.into()),
                    });
                }
            }
            if s.no_transfers_next {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::TimedModifier,
                    scope: ActiveScope::Seat,
                    card: None,
                    crypt: false,
                    seat: Some(seat),
                    minion: None,
                    n: None,
                    detail: Some("no_transfers".into()),
                });
            }
        }

        for (mi, v) in st.minions.iter().enumerate() {
            if !v.present() {
                continue;
            }
            let m = MinionId(mi as u32);
            for &(lasting, _, _) in &v.timed {
                let (n, detail) = match lasting {
                    cards::Lasting::Stealth(n) if n != 0 => (Some(i32::from(n)), "stealth"),
                    cards::Lasting::Strength(n) if n != 0 => (Some(i32::from(n)), "strength"),
                    cards::Lasting::Bleed(n) if n != 0 => (Some(i32::from(n)), "bleed"),
                    cards::Lasting::Votes(n) if n != 0 => (Some(i32::from(n)), "votes"),
                    cards::Lasting::AggravatedHands => (None, "aggravated_hands"),
                    cards::Lasting::Superior(d) => (None, d),
                    _ => continue,
                };
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::TimedModifier,
                    scope: ActiveScope::Minion,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: Some(m),
                    n,
                    detail: Some(detail.into()),
                });
            }
        }

        if let Some(a) = self.action() {
            if a.unblockable {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::Unblockable,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            if a.no_modifiers {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoModifiers,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            } else if a.no_more_modifiers {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoMoreModifiers,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            if a.no_discipline_cards {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::NoDisciplineCards,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: None,
                });
            }
            for &bar in &a.modifier_bars {
                out.push(ActiveEffect {
                    kind: ActiveEffectTag::ModifierBar,
                    scope: ActiveScope::Action,
                    card: None,
                    crypt: false,
                    seat: None,
                    minion: None,
                    n: None,
                    detail: Some(bar.to_string()),
                });
            }
            for (cond, tag) in [
                (a.allies_cannot_block, "allies"),
                (a.vampires_cannot_block, "vampires"),
                (a.titled_cannot_block, "titled"),
            ] {
                if cond {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::BlockRestriction,
                        scope: ActiveScope::Action,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: None,
                        n: None,
                        detail: Some(tag.into()),
                    });
                }
            }
        }

        if let Some(c) = self.combat() {
            for i in 0..2 {
                let s = c.combatant_side(i);
                if s.no_strike_cards_round == Some(c.round) || s.no_strike_cards_combat {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::NoStrikeCards,
                        scope: ActiveScope::Combat,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: Some(s.minion),
                        n: None,
                        detail: None,
                    });
                }
                if s.no_fortitude_prevention {
                    out.push(ActiveEffect {
                        kind: ActiveEffectTag::NoFortitudePrevention,
                        scope: ActiveScope::Combat,
                        card: None,
                        crypt: false,
                        seat: None,
                        minion: Some(s.minion),
                        n: None,
                        detail: None,
                    });
                }
            }
        }

        out
    }
}
