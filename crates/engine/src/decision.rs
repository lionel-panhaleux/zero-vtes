use crate::cards::Target;
use crate::game::Contest;
use crate::ids::{MinionId, SeatId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum ActionKind {
    #[default]
    Bleed,
    Hunt,
    LeaveTorpor,
    /// 2 blood, split at resolution.
    Rescue,
    Diablerie,
    /// Rulebook "Employ Retainer": +1 stealth, undirected; cost at resolution.
    Employ,
    /// Rulebook "Recruit Ally": +1 stealth, undirected; ally cannot act
    /// this turn.
    Recruit,
    /// Rulebook "Political Action": +1 stealth, undirected; 1 per minion/turn.
    Political,
    /// Action card resolving on success; stealth from the card.
    Card,
    /// Card-granted burn action; directed at controller.
    BurnCard,
    /// Card-granted steal action; directed at controller.
    StealCard,
    /// Rulebook "Equip": +1 stealth, undirected; cost at resolution.
    Equip,
    /// Rulebook "Equip": free transfer from own minion; no card play/reqs.
    EquipFrom,
    /// Equip first equipment found in library (search on success, TOM
    /// 19951107).
    EquipFound,
    /// Ability-granted action; resolves on success, directed if targeting
    /// another seat.
    Ability,
    /// Rulebook "Become Anarch" (adv. rules): +1 stealth, undirected; 2 blood
    /// (1 with another ready Anarch) at resolution.
    BecomeAnarch,
    /// Rulebook "Red List": enter combat with marked Red List minion, +1
    /// stealth, directed, 1 blood at resolution; once/turn per vampire.
    RedListHunt,
    /// Rulebook "Appendix: Imbued Rules" 3: +1 stealth, undirected; unlocks.
    Power,
    /// Rulebook "Appendix: Imbued Rules" 5: directed, as a diablerie.
    BurnImbued,
}

use crate::StaticStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum Choice {
    Pass,
    /// Unlock phase: gain 1 pool if holding the Edge (Edge is kept).
    BurnEdge,
    /// Unlock-phase contest upkeep: 1 pool or 1 blood, mandatory, ordered
    /// among active seat's unlock effects (rules-qa 7.8).
    PayContest(Contest),
    YieldContest(Contest),
    Play {
        card: u8,
        mode: u8,
        actor: Option<MinionId>,
        target: Target,
    },
    UseAbility {
        source: crate::cards::AbilitySource,
        ability: u8,
        actor: Option<MinionId>,
        target: Target,
    },
    /// Mandatory card-in-play rider pending at this hook (player-ordered).
    ResolveRider {
        card: u32,
    },
    /// Mandatory printed vampire rider pending at this hook.
    ResolvePrinted {
        minion: MinionId,
    },
    /// Play terms: burn this card in play at resolution (`Pass` for none).
    BurnInPlay {
        card: u32,
    },
    /// Mandatory rider payment: burn 1 pool.
    BurnPool,
    /// Mandatory rider payment: burn 1 blood from this controlled vampire.
    BurnBloodFrom {
        minion: MinionId,
    },
    /// Numeric terms of the play being announced (rules-qa 3.5).
    SetX(u8),
    Discard(u8),
    /// Library search result (`Pass` finds nothing); offered only to the
    /// searcher (spec §6.8.4).
    FindCard(u16),
    /// Take this library card from `zone`.
    TakeFrom {
        zone: Zone,
        card: u16,
    },
    /// Uncontrolled vampire by slot index.
    Slot(u8),
    /// Crypt vampire in ash heap (CRYPT index).
    AshVampire(u16),
    /// Draw top library card rather than a draw alternative (rules-qa 9.4).
    DrawLibrary,
    /// Draw stored library card from card in play (`card` = arena index).
    DrawStored {
        card: u32,
        stored: u16,
    },
    /// Move hand card to bottom of library under prior ones (rules-qa 9.5).
    Bottom(u8),
    /// Equip-from terms: take this equipment; `Pass` once >=1 taken.
    TakeEquipment {
        card: u32,
    },
    TakeAction {
        minion: MinionId,
        action: ActionKind,
        target: Option<MinionId>,
    },
    DeclareBlock {
        minion: MinionId,
    },
    /// Rescue cost split: acting vampire pays `from_acting`, rescued pays rest.
    PayRescue {
        from_acting: u8,
    },
    /// Vampire vote source commits all its votes one way (rules-qa 1.1).
    CastVotes {
        minion: MinionId,
        favor: bool,
    },
    /// Burn the Edge for 1 Methuselah ballot vote.
    CastEdge {
        favor: bool,
    },
    /// Calling political action card provides 1 vote for acting Methuselah
    /// (rulebook "Gaining Votes").
    CastCardVote {
        favor: bool,
    },
    /// Burn a political card from hand for 1 vote (max 1 per seat per
    /// referendum).
    BurnForVote {
        card: u8,
        favor: bool,
    },
    /// Referendum terms: allocate `n` points to `seat` (stepwise, rules-qa
    /// 3.5).
    AllocateTo {
        seat: SeatId,
        n: u8,
    },
    ChooseSeat(SeatId),
    ChooseMinion(MinionId),
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    ChooseClan(StaticStr),
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    ChooseCircle(StaticStr),
    /// Lower-case Discipline name.
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    ChooseDiscipline(StaticStr),
    /// Referendum terms: card in play (arena index).
    ChooseCard(u32),
    /// Referendum terms: allocate `n` points to card in play (after seats).
    AllocateToCard {
        card: u32,
        n: u8,
    },
    Transfer {
        slot: u8,
    },
    Withdraw {
        slot: u8,
    },
    DrawCrypt,
    InfluenceOut {
        slot: u8,
    },
    /// 4 transfers + 1 pool: merge with controlled partner (rulebook
    /// "Advanced").
    Merge {
        slot: u8,
    },
    /// Default hand strike (rulebook "Strike Effects").
    HandStrike,
    UseManeuver,
    /// Use banked press (direction follows state; rulebook "Press").
    UsePress,
    /// Prevent 1 damage with a banked prevention.
    UsePrevent,
    /// Pay block attempt toll (`Pass` resigns the attempt).
    PayBlockToll,
    /// Burn named pool to cancel a card as played.
    PayToCancel,
    /// Granted "strike: combat ends".
    StrikeCombatEnds,
    /// Granted round strike (`at`: target retainer at long range).
    RoundStrike {
        at: Option<crate::state::CardId>,
    },
    /// After resolution: apply acting minion's pending harms in window order.
    TakeDamageAfterResolution,
    /// Strike committed by a maneuver-window card.
    CommittedStrike,
    /// Ranged strike: burn target opposing weapon.
    BurnWeaponStrike {
        weapon: u32,
    },
    /// Terms: employ retainer `card` from hand with `mode`.
    EmployFromHand {
        card: u16,
        mode: u8,
    },
    /// Attempting blocker burns 1 blood for +1 intercept.
    BurnBloodForIntercept {
        minion: MinionId,
    },
    /// Blocker burns blood to unlock after block resolution.
    UnlockForBlood {
        minion: MinionId,
    },
    /// Unlock phase: burn 1 pool to unlock infernal minion (rulebook
    /// "Infernal").
    UnlockInfernal {
        minion: MinionId,
    },
    /// After combat: continue action as unblocked, paying rider's blood.
    ContinueAction,
    /// Gain strength offered before range is determined.
    GainStrength,
    /// Burn blood to be immune to damage instead.
    BurnBloodToAvoid,
    /// Burn 1 own corruption counter on blocker: attempt fails, barred.
    BurnCorruptionToFail {
        minion: MinionId,
    },
    /// Burn 2 own corruption counters on bled seat's minion to unlock actor.
    BurnCorruptionToUnlock {
        minion: MinionId,
    },
    /// Blocked leave-torpor: blocker diablerises actor (rulebook "Leave
    /// Torpor").
    Diablerise,
    CancelCombat,
    /// Announce withdrawal (rulebook "Withdrawing from the Game").
    WithdrawFromGame,
    /// Burn 1 blood from pathless Sabbat vampire to follow `SABBAT_PATHS[path]`
    /// (Black Chantry 2025-06-12).
    FollowPath {
        minion: MinionId,
        path: u8,
    },
    SkipTurn,
    /// After resolution: acting vampire goes to torpor in window order (LSJ
    /// 20040120-2).
    TorporAfterResolution,
    /// Alternative of `minion`'s requirement met once per game (owner,
    /// 2026-11-12).
    MeetAs {
        minion: MinionId,
        key: crate::cards::MetKey,
    },
    /// Round-1 before-range: end combat, placing offering card on minion.
    EndCombat,
    /// Polling commitment: all votes granted by calling card one way.
    CastGrantedVotes {
        favor: bool,
    },
    /// Mode a card enters play at from search/storage among those Disciplines
    /// meet (owner, 2026-11-19).
    Version {
        card: u16,
        mode: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Zone {
    Library,
    Hand,
    AshHeap,
}

/// One name per legality filter (DESIGN §4.4).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum WindowLabel {
    /// Unlock-phase effects (rules-qa 3.7, 6.1, 7.8): active seat settles
    /// mandatory/optional effects first, then all seats' abilities in rotation.
    UnlockAbilities,
    MasterPhase,
    PlayTerms,
    /// Choices needed as a mandatory rider resolves.
    RiderTerms,
    /// Phase-end impulse rotation across non-active seats for untimed/mandatory
    /// effects, returning to active after each (rules-qa 7.9).
    PhaseImpulse,
    /// As-played window: cancels (and wakes during an action) only (rules-qa
    /// 2.4).
    CardAsPlayed,
    MinionPhase,
    ActionAsAnnounced,
    /// Block loop (rulebook states A and B): attempts, modifiers, reactions.
    ActionBlock,
    /// After resolution (including block resolution and queued combats, ANK
    /// 20250716; after referendum for political actions).
    ActionAfterResolution,
    /// Bleed would succeed: "instead" of pool loss cards after all other
    /// modifiers and reactions.
    ActionWouldBeSuccessful,
    /// Blocks declined by all (rulebook state C): redirects, remaining
    /// modifiers.
    ActionBlocksDeclined,
    /// Blocked, before block resolution.
    ActionBlocked,
    /// Between chained combats (ANK 20250710).
    ActionAfterCombat,
    /// Blocked leave-torpor: blocker's diablerie opportunity.
    TorporBlock,
    RescueCost,
    EntryEffect,
    /// Choice made as an effect resolves.
    ResolutionChoice,
    BlockToll,
    /// Distribute blood among pool and minions.
    Distribution,
    /// Blood hunt: polling only, no cards (rulebook "The Blood Hunt").
    BloodHuntPolling,
    /// Political referendum terms chosen on success (rules-qa 3.5).
    ReferendumTerms,
    /// Political referendum polling: votes, ballots, card plays (rulebook "The
    /// Referendum").
    ReferendumPolling,
    /// Hand over max size: discard down (rulebook "Drawing Cards").
    DiscardDown,
    /// Rulebook action terms chosen when announced.
    ActionTerms,
    /// Library search at resolution; library shuffled after.
    LibrarySearch,
    /// Cards named by an exchange action (ash heap card, then hand card).
    ActionExchange,
    /// Draw with draw alternatives or replacements active (ANK 20200905;
    /// rules-qa 9.4).
    Draw,
    /// Move drawn cards back to library bottom one at a time (rules-qa 9.5,
    /// 11.1).
    BottomCards,
    InfluenceTransfers,
    DiscardPhase,
    /// Combat steps (rulebook "Combat Sequence"): active seat, opposing seat,
    /// then others clockwise (rules-qa 98.1).
    CombatBeforeRange,
    CombatDetermineRange,
    CombatBeforeStrikes,
    /// Acting combatant chooses strike first, then opponent.
    CombatStrike,
    /// Both strikes chosen, before resolution (spec §4.3.2).
    CombatBeforeResolution,
    /// Damage prevention, acting side first.
    CombatPrevention,
    /// Partial prevention of mixed damage: aggravated points covered (`SetX`;
    /// rules-qa 4.2).
    CombatPreventionAllocation,
    CombatAdditionalStrikes,
    CombatPress,
    /// End of round, shared with would-end replacement (spec §4.9.1).
    CombatEndOfRound,
}

#[derive(Clone, Debug)]
pub struct DecisionRequest {
    pub seat: SeatId,
    pub window: WindowLabel,
    pub options: Vec<Choice>,
}

impl DecisionRequest {
    pub fn new(seat: SeatId, window: WindowLabel, options: Vec<Choice>) -> Self {
        Self {
            seat,
            window,
            options,
        }
    }
}
