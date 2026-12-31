//! Combat context (`CombatCtx`, `Step`) and damage resolution math (engine.md
//! §6.7).

use super::side::{
    Bank, Damage, Held, PendingDamage, Range, ResolvedStrikes, Side, StrikeHit, StrikeSnap,
    StrikeState, StrikeUndo,
};
use super::{cleaves, ranged_bonus, source_rider, strike_plus};
use crate::cards::{self, Effect, PlayCtx, StrikeKind, Window};
use crate::decision::WindowLabel;
use crate::explain::{StatSink, StatTerm};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Source;
use crate::state::{CardId, GameState};
use crate::window::OrderedWindow;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    BeforeRange,
    DetermineRange,
    BeforeStrikes,
    ChooseStrike(usize),
    /// Between strike choices (`Window::CombatStrikeAnnounced`; LSJ 19990217).
    BetweenStrikes,
    BeforeResolution,
    Prevent(usize),
    /// Partial prevention split of mixed damage on `side` (spec §4.5.2; owner
    /// 2026-09-04), then returns to `back` (or `OthersPrevent`).
    Allocate {
        side: usize,
        n: u8,
        by: SeatId,
        back: Option<usize>,
        with: Option<&'static str>,
    },
    /// Split prevented points between strike and other damage
    /// (spec §4.5.2), then returns to `back`.
    AllocateSource {
        side: usize,
        lo_a: u8,
        hi_a: u8,
        lo_n: u8,
        hi_n: u8,
        by: SeatId,
        back: Option<usize>,
        /// Watched Discipline for `Side::preventing_with` during the pick.
        with: Option<&'static str>,
    },
    /// Out-of-combat prevention polling from the acting Methuselah
    /// (ANK 20181101).
    OthersPrevent,
    GoingToTorpor(usize),
    AdditionalStrikes,
    Press,
    EndOfRound,
    /// Post-prevention window as side `i`'s hand/melee strike damage lands.
    DamageLanding(usize),
}

#[derive(Clone, Copy, Debug)]
pub(super) enum HitDue {
    Aim(cards::AimHit),
    BurnLater,
    TorporAtUnlock(Held),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShelfReason {
    Aim,
    Reflection,
    AfterPrevention,
}

/// Pending damage shelved during nested prevention (ANK 20200517-2, LSJ
/// 20070930).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShelvedDamage {
    pub reason: ShelfReason,
    pub sides: [PendingDamage; 2],
    pub retainers: Vec<(CardId, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Landed {
    Liquefy(MinionId, u8),
    Distill(Option<(MinionId, u8)>, CardId),
    Stun(MinionId),
}

/// Closed combat summary (`Engine::combat_outcomes`); untracked in hash.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CombatOutcome {
    pub combatants: [MinionId; 2],
    pub blood_before: [u8; 2],
    pub blood_after: [u8; 2],
    pub down: [bool; 2],
}

/// What initiated this combat (LSJ 20050129, LSJ 20010814, ANK 20200115).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CombatOrigin {
    /// Initial combat resulting directly from a block by this minion.
    Block(MinionId),
    /// Initial combat resulting from an action succeeding at resolution.
    ActionSuccess,
    /// Queued, follow-up, replacement, or standalone combat.
    #[default]
    FollowUp,
}

#[derive(Clone, Debug, Default)]
pub struct CombatCtx {
    /// `sides[0]` is the acting minion's, `sides[1]` the opponent's.
    pub sides: [Side; 2],
    pub(crate) start_blood: [u8; 2],
    /// Living Methuselahs clockwise from acting at combat start; out-of-combat
    /// prevention polls in this order (ANK 20181101).
    pub ring: Vec<SeatId>,
    /// Combatants as combat began (acting first) before order overrides.
    pub natural: [MinionId; 2],
    /// Weapons whose strike resolution burned the opposing vampire.
    pub burned_by: Vec<CardId>,
    /// Retainer weapon-burn choices this round: `(retainer, chosen_weapon)`.
    pub retainer_picks: Vec<(CardId, Option<CardId>)>,
    pub bearer_damaged: Vec<CardId>,
    /// Unprevented weapon damage inflicted per `(weapon, vampire)` this combat.
    pub weapon_damage: Vec<(CardId, MinionId, u8)>,
    /// Minions burned this combat: `(burner, victim_controller)`.
    pub burned_minions: Vec<(MinionId, SeatId)>,
    /// Titles of vampires burned this combat, read at burn: `(burner, title)`.
    pub burned_titles: Vec<(MinionId, crate::crypt::Title)>,
    pub burned_contracted: Vec<MinionId>,
    /// Last seen blood per side to detect reduction to 0 (not entering at 0).
    pub anathema_seen: [u8; 2],
    pub round: u8,
    /// Strike pair within the round; 0 is the normal pair.
    pub pair: u8,
    pub range: Range,
    pub range_set: bool,
    /// Unpreventable end-of-combat damage to acting vampire (and source card).
    pub fbi_damage: u8,
    pub fbi_card: Option<CardId>,
    pub each_round_range: Option<Range>,
    /// Default range per round after block riders and before other setters
    /// (PIB 20120214); `range_by_default` marks if still active.
    pub default_range: Option<Range>,
    pub range_by_default: bool,
    pub only_hand_strikes: bool,
    pub no_strikes_round: Option<u8>,
    pub step: Step,
    pub window: OrderedWindow,
    pub last_maneuver: Option<usize>,
    pub last_press: Option<usize>,
    pub press_continue: bool,
    /// Non-minion round press to continue, ordered before any other (LSJ
    /// 20040521, ANK 20200525-1).
    pub round_press: bool,
    pub press_toll: Option<usize>,
    pub round_over: bool,
    pub end_of_round_damage: bool,
    pub pre_range_damage: bool,
    pub continued: bool,
    pub played_round: Vec<(MinionId, &'static str)>,
    pub played_exchange: Vec<(MinionId, &'static str)>,
    pub played_last_round: Vec<(MinionId, &'static str)>,
    pub barred_for_minion: Vec<(MinionId, u16)>,
    pub played_combat: Vec<(MinionId, &'static str)>,
    pub played_combat_modes: Vec<(MinionId, u16, u8)>,
    /// Cards each combatant played this combat (including canceled), by copy.
    pub played_cards: Vec<(MinionId, u16, crate::copies::CopyId)>,
    /// Environmental weather entries: `(round_played, escalates)`.
    pub weather: Vec<(u8, bool)>,
    /// Round weather was dealt/staged; `weather_staged` holds unpreventable
    /// amount deferred past pre-range prevention (ANK 20170930).
    pub weather_round: u8,
    pub prev_close: bool,
    pub weather_staged: u8,
    pub all_aggravated: bool,
    pub rotschreck: Option<MinionId>,
    pub card_played_round: bool,
    pub quiet_rounds: u8,
    pub quiet_limit: Option<u8>,
    pub won_uncontrolled_blood: Option<(MinionId, &'static str, u8)>,
    /// Weapon uses by combatant bearers this combat (rules-qa 124.122).
    pub weapon_uses: Vec<CardId>,
    pub diablerizing: bool,
    /// Post-blood-hunt damage from a burn during combat diablerie:
    /// `(target, n, aggravated, source_vampire)` (LSJ 20020411).
    pub after_hunt_damage: Vec<(MinionId, u8, bool, MinionId)>,
    pub lone_ready_gains_capacity: Option<Source>,
    pub retainer_pending: Vec<(CardId, u8)>,
    pub others_prevented: bool,
    pub reflect_due: bool,
    pub strike_undo: [Option<Box<StrikeUndo>>; 2],
    pub round_end_counters: Vec<CardId>,
    pub damage_shelf: Option<ShelvedDamage>,
    /// Martyrdom damage awaiting prevention before resuming (LSJ 20100205).
    pub martyrdom: bool,
    /// Diablerie burn was replaced; re-run going-to-torpor step for victim
    /// (ANK 20210424).
    pub back_to_torpor: bool,
    /// Non-first-strike side held until the first strike's damage applies.
    pub held_strike: Option<(usize, StrikeState)>,
    /// Active second choosing its strike: `(side_idx, main_side, saved_range)`
    /// while range is temporarily treated as close.
    pub second_swap: Option<(usize, Box<Side>, Range)>,
    /// Resolving deferred normal strike resolution after a first-strike pass.
    pub held_pass: bool,
    /// First-strike pass deferred normal strike resolution (env/retainer/etc.).
    pub normal_pass_pending: bool,
    /// Sides that chose Dodge (or `also_dodges`) in this strike pair, kept for
    /// `held_pass` after `clear_resolved_strike()` runs on the first pass.
    pub pair_evades: [bool; 2],
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    pub abilities_used_round: Vec<(cards::AbilitySource, u8)>,
    pub abilities_used_exchange: Vec<(cards::AbilitySource, u8)>,
    /// Retainer weapon uses: `(retainer, weapon, round, strength)`.
    pub retainer_uses: Vec<(CardId, CardId, u8, u8)>,
    pub gun_prevention_left: Vec<(CardId, u8)>,
    /// Blocker's equipment at block; empty unless this is the block combat.
    pub held_at_block: Vec<CardId>,
    /// The contracts on its minions as it began: (host, card, chosen).
    pub contracts: Vec<(MinionId, CardId, Vec<MinionId>)>,
    /// Combat begun by a Ⓓ action at resolution (spec §4.1.2); after-combat
    /// leads to after-resolution (spec §3.7.5).
    pub at_resolution: bool,
    /// Origin of this specific combat, distinct from `at_resolution` lifecycle.
    pub origin: CombatOrigin,
    /// Combat begun after resolution; returns to after-resolution on close.
    pub after_resolution: bool,
    pub after_combat: Vec<Held>,
    /// Post-combat damage: `(target, n, from, preventable)`.
    pub after_combat_damage: Vec<(MinionId, u8, MinionId, bool)>,
    /// Post-combat retainer damage: `(combatant, n, from)`.
    pub after_combat_retainer_damage: Vec<(MinionId, u8, MinionId)>,
    pub hit_presses_had: Vec<CardId>,
    pub ammo: Vec<(CardId, cards::Ammo)>,
    pub after_combat_stun: Vec<MinionId>,
    /// Post-combat placement: `(held, target, burn_blood, lock, only_one)`.
    pub after_combat_put: Vec<(Held, MinionId, u8, bool, bool)>,
    /// Post-combat blood/life burn, not damage (LSJ 20080226):
    /// `(target, n, from)`.
    pub after_combat_burn: Vec<(MinionId, u8, MinionId)>,
    /// Post-combat blood gain, lost if combat continues (RTR 20020501).
    pub after_combat_blood: Vec<(MinionId, u8, Source)>,
    pub torpor_after_combat: Vec<MinionId>,
    /// Post-combat gain if ready: `(minion, n, excess_over_lost, source)`;
    /// kept across continued rounds, lost on new combat (RTR 20020501).
    pub after_combat_gain: Vec<(MinionId, u8, bool, Source)>,
    /// Weapons to burn (`false`) or shuffle (`true`) at combat end, even if
    /// another combat queues (LSJ 20020313).
    pub end_fate: Vec<(CardId, bool)>,
    /// Queued illusion combat at close: `(seat, side, full_blood)`.
    pub illusion: Option<(SeatId, usize, bool)>,
    /// Minions removed from game at close; if burned, stays burned
    /// (PIB 20110810).
    pub remove_at_end: Vec<MinionId>,
    /// `(victim, striker)`: -1 capacity at combat end, once per combat
    /// (LSJ 20020915).
    pub shrink_at_end: Vec<(MinionId, MinionId)>,
    /// Combatants burned at combat end if still in combat after strike
    /// resolution (LSJ 20001127-2, LSJ 20100527).
    pub burn_self_at_end: Vec<MinionId>,
    pub queued: bool,
    pub psyche: bool,
    /// Queued replacement combat at close: `(new_minion, side_idx,
    /// first_round_maneuver, opposing_bar)`.
    pub coordinate: Option<(MinionId, usize, bool, crate::cards::FirstRoundBar)>,
    pub torpor_after: bool,
    pub again_asked: [bool; 2],
    pub stand_ins: Vec<CardId>,
    pub landed: Vec<Landed>,
    pub diablerie: Option<(MinionId, MinionId)>,
    /// Combat diablerie awaiting its blood hunt, suspending combat
    /// (ANK 20210424).
    pub diablerized: Option<(MinionId, MinionId)>,
    pub one_ready_burn: Option<(u8, Source)>,
    pub one_ready_gains: Option<(u8, Source)>,
    pub put_if_opposing_down: Option<Held>,
    pub yawp: Option<(MinionId, CardId)>,
    /// Suppresses further "would end" effects after combat-end lock-in
    /// (ANK 20191219).
    pub end_fixed: bool,
    pub torpored: Vec<MinionId>,
    /// `(blood_holder_card, source_vampire)`: restored at combat end.
    pub morbidity: Vec<(CardId, MinionId)>,
    /// Active trap cards: `(card, Option<(side_idx, optional_press)>)`.
    pub traps: Vec<(CardId, Option<(usize, bool)>)>,
    pub burn_at_end: Vec<CardId>,
    pub return_at_end: Vec<CardId>,
    pub placed_this_round: Vec<CardId>,
    /// Equipment stolen this round: its new bearer may not use it until the
    /// next round (rulebook "Steal Equipment"; LSJ 19980206).
    pub stolen_this_round: Vec<CardId>,
    /// Redirect target `(minion, striker_side)` at combat end; lost if
    /// combat continues (RTR 20020501).
    pub redirect: Option<(MinionId, usize)>,
    pub redirect_first: Option<usize>,
    /// Round-end drain sources: `(holder_card, vampire)`.
    pub drains: Vec<(CardId, MinionId)>,
    pub drain_first: Option<bool>,
    /// Weapons burned at round end if still in play (LSJ 20100211-2).
    pub burn_at_round_end: Vec<CardId>,
    /// Next round's range; first setter wins (PIB 20120214).
    pub next_round_range: Option<Range>,
    pub burn_allies_at_end: Vec<MinionId>,
    pub press_step_prevention: bool,
    /// `(seat, locked_brothers, last_asked_round)` for combatant swaps.
    pub free_fight: Vec<(SeatId, Vec<MinionId>, u8)>,
    pub free_fight_ending: bool,
    /// Mid-round swap after damage; newcomer resumes from current step
    /// (rules-qa 124.89).
    pub free_fight_mid: bool,
    /// Post-damage-loss window polled before the next non-untimed step
    /// (owner, rules-qa 124.235).
    pub marking: bool,
    /// Deferred optional presses for swapped-in brothers: `(minion, round)`.
    pub free_fight_presses: Vec<(MinionId, u8)>,
    /// Last maneuver undo: `(side, prev_last_maneuver, prev_presses)`.
    pub maneuver_undo: Option<(usize, Option<usize>, u8)>,
    pub maneuver_cancel_due: bool,
    pub long_by_default: bool,
    pub next_round_hand_only: bool,
    pub strike_order_swapped: bool,
    /// Resolved strikes for the current pair, cleared at next pair/round.
    pub resolved_strikes: Option<ResolvedStrikes>,
    /// Random discards due from this resolution: (seat, n).
    pub discards_due: Vec<(SeatId, u8)>,
}

/// A combat window's order: the acting Methuselah, the defending one,
/// then the others clockwise (rulebook "Combat": the impulse goes on to
/// every Methuselah; LSJ 20081016).
pub(super) fn poll(sides: &[Side; 2], ring: &[SeatId]) -> Vec<SeatId> {
    let mut order = vec![sides[0].seat];
    for &s in std::iter::once(&sides[1].seat).chain(ring) {
        if !order.contains(&s) {
            order.push(s);
        }
    }
    order
}

pub(crate) fn played_tags(play: &PlayCtx) -> &'static [&'static str] {
    match play.card {
        u16::MAX => &[],
        card => LIBRARY[card as usize]
            .modes
            .get(cards::library_mode(card, play.mode as usize))
            .map_or(&[], |m| m.tags),
    }
}

pub(crate) fn requires_any(tags: &[&str], only: &[&str]) -> bool {
    tags.iter()
        .any(|t| only.iter().any(|o| o.eq_ignore_ascii_case(t)))
}

impl CombatCtx {
    pub(super) fn shelve_damage(&mut self, reason: ShelfReason) {
        let sides = self
            .sides
            .each_mut()
            .map(|s| std::mem::take(&mut s.pending));
        let retainers = std::mem::take(&mut self.retainer_pending);
        self.damage_shelf = Some(ShelvedDamage {
            reason,
            sides,
            retainers,
        });
    }

    pub(super) fn unshelve_damage(&mut self) -> bool {
        let Some(shelf) = self.damage_shelf.take() else {
            return false;
        };
        for (s, pending) in self.sides.iter_mut().zip(shelf.sides) {
            s.pending.merge(pending);
        }
        self.retainer_pending.extend(shelf.retainers);
        true
    }

    /// The combat continues or another follows it: what it would do after
    /// combat is lost (RTR 20020501; ANK 20250613), the gains kept through a
    /// continued round, lost to a `new_combat`.
    pub(super) fn lose_after_combat_effects(&mut self, new_combat: bool) {
        self.after_combat.clear();
        self.after_combat_damage.clear();
        self.after_combat_retainer_damage.clear();
        self.after_combat_stun.clear();
        self.after_combat_put.clear();
        self.after_combat_burn.clear();
        self.after_combat_blood.clear();
        self.torpor_after_combat.clear();
        self.torpor_after = false;
        if new_combat {
            self.after_combat_gain.clear();
        }
    }

    /// First bank on side `i` holding a maneuver/press requiring one of
    /// `only`, in spend order (rules-qa 121.161).
    pub(super) fn spared_bank(
        &self,
        i: usize,
        maneuver: bool,
        only: &'static [&'static str],
    ) -> Option<Bank> {
        let banks: &[Bank] = match (maneuver, self.range, self.press_continue) {
            (true, Range::Long, _) => &[
                Bank::CloseManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (true, Range::Close, _) => &[
                Bank::LongManeuvers,
                Bank::Maneuvers,
                Bank::CombatManeuvers,
                Bank::ManeuverOrPress,
            ],
            (false, _, true) => &[
                Bank::EndPresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
            (false, _, false) => &[
                Bank::ContinuePresses,
                Bank::CombatContinuePresses,
                Bank::Presses,
                Bank::CombatPresses,
                Bank::ManeuverOrPress,
            ],
        };
        self.sides[i].spared(banks, only)
    }

    /// The minion treated as acting for `a` in this combat: `sides[0]` if
    /// `a.acting` is in `natural`, else `a.acting` (ANK 20180913-2).
    pub fn acting_in(&self, a: &crate::actions::ActionCtx) -> MinionId {
        if self.natural.contains(&a.acting) {
            self.sides[0].minion
        } else {
            a.acting
        }
    }

    /// Side `i`'s main combatant, even while `second_swap` is active.
    pub fn combatant_side(&self, i: usize) -> &Side {
        match &self.second_swap {
            Some((j, held, _)) if *j == i => held,
            _ => &self.sides[i],
        }
    }

    pub fn second_side(&self, i: usize) -> Option<&Side> {
        match &self.second_swap {
            Some((j, ..)) if *j == i => Some(&self.sides[i]),
            _ => self.sides[i].second_strike.as_deref(),
        }
    }

    pub fn first_chooser(&self) -> usize {
        usize::from(self.strike_order_swapped)
    }

    pub fn chooses_first(&self, i: usize) -> bool {
        self.step == Step::ChooseStrike(i)
            && i == 0
            && !self.strike_order_swapped
            && !self.sides[i].chosen
            && self.second_swap.is_none()
    }

    /// The combat's range, not the close range a second chooses at.
    pub fn combat_range(&self) -> Range {
        self.second_swap.as_ref().map_or(self.range, |&(.., r)| r)
    }

    pub fn side_of(&self, seat: SeatId) -> Option<usize> {
        self.sides.iter().position(|s| s.seat == seat)
    }

    pub fn side_of_minion(&self, m: MinionId) -> Option<usize> {
        self.sides.iter().position(|s| s.minion == m)
    }

    /// True if side `i`'s strikes inflicted more damage this round, excluding
    /// retainer and environmental damage (LSJ 20010812).
    pub fn inflicted_more(&self, i: usize) -> bool {
        self.sides[i].inflicted_round > self.sides[1 - i].inflicted_round
    }

    pub(super) fn live_drains(&self, st: &GameState) -> Vec<(CardId, MinionId)> {
        self.drains
            .iter()
            .filter(|&&(card, _)| st.cards[card.index()].present())
            .filter_map(|&(card, v)| {
                self.side_of_minion(v)
                    .map(|k| (card, self.sides[1 - k].minion))
            })
            .collect()
    }

    pub fn opponent_of(&self, m: MinionId) -> Option<MinionId> {
        self.side_of_minion(m).map(|i| self.sides[1 - i].minion)
    }

    pub fn both_ready(&self, st: &GameState) -> bool {
        self.sides
            .iter()
            .all(|s| st.minions[s.minion.index()].ready())
    }

    /// True if side `1 - i`'s chosen strike targets side `i`'s minion at
    /// current range with aggravated damage (excludes aimed-aside strikes).
    pub fn aggravated_strike_on(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> bool {
        let s = &self.sides[1 - i];
        if s.aimed_aside() {
            return false;
        }
        let close = self.range == Range::Close;
        let in_range = match s.strike {
            Some(StrikeKind::Hand { .. } | StrikeKind::Melee { .. }) => close,
            Some(StrikeKind::Damage { ranged, .. }) => ranged || close,
            Some(StrikeKind::RangedStrength { .. }) => true,
            _ => false,
        };
        let breath = s.strike_source.is_some_and(|w| {
            self.ammo
                .iter()
                .any(|&(g, a)| g == w && matches!(a, cards::Ammo::AggravatedDamage { .. }))
        });
        in_range
            && s.strike
                .and_then(|k| self.strike_told(st, action, 1 - i, k))
                .is_some_and(|h| h.aggravated || breath && h.n > 0)
    }

    /// Side `i`'s live strength this round, adding modifiers to base or set
    /// strength (spec §4.4.1).
    pub(crate) fn strength_now(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        self.strength_for_side(st, action, &self.sides[i], self.sides[1 - i].minion)
    }

    /// Main combatant `i`'s live strength this round, respecting `second_swap`.
    pub fn combatant_strength_now(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        self.strength_for_side(
            st,
            action,
            self.combatant_side(i),
            self.combatant_side(1 - i).minion,
        )
    }

    fn strength_for_side(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        s: &Side,
        opponent: MinionId,
    ) -> u8 {
        self.collect_strength_for_side(st, action, s, opponent, &mut ())
    }

    fn collect_strength_for_side<S: StatSink>(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        s: &Side,
        opponent: MinionId,
        sink: &mut S,
    ) -> u8 {
        let base = s.strength(st.base_strength(s.minion)) as i32;
        if S::COLLECTS {
            sink.push(StatTerm::base(base));
        }
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opponent),
            round: self.round,
            ..Default::default()
        };
        let mut raw = base;
        let action_bonus = match action {
            Some(a) if a.acting == s.minion => a.strength_bonus as i32,
            _ => 0,
        } + action.map_or(0, |a| a.all_strength as i32);
        raw += action_bonus;
        if S::COLLECTS {
            sink.push(StatTerm::signed(action_bonus));
        }
        let side_mods = s.strength_mods as i32 + s.frenzy_strength as i32;
        raw += side_mods;
        if S::COLLECTS {
            sink.push(StatTerm::signed(side_mods));
        }
        let side_minus = -(s.strength_minus as i32 + s.strength_minus_round as i32);
        raw += side_minus;
        if S::COLLECTS {
            sink.push(StatTerm::signed(side_minus));
        }
        if let Some(a) = action {
            for (card, n) in st.bearer_mods(s.minion, cards::Stat::Strength, a.kind, a.card_hunt) {
                raw += n;
                if S::COLLECTS {
                    sink.push(StatTerm::card(card, n));
                }
            }
        }
        for l in st
            .borne(s.minion)
            .filter(|l| l.modifier == cards::Modifier::HostStrengthPerLastRoundDamage)
        {
            let delta = s.damage_last_round as i32;
            raw += delta;
            if S::COLLECTS && delta != 0 {
                sink.push(StatTerm::card(st.cards[l.source.index()].card, delta));
            }
        }
        let against = st.strength_against(s.minion, opponent);
        raw += against;
        if S::COLLECTS {
            sink.push(StatTerm::signed(against));
        }
        let lasting = st.lasting(s.minion).1;
        raw += lasting;
        if S::COLLECTS {
            sink.push(StatTerm::signed(lasting));
        }
        let printed = st.printed_mod(s.minion, cards::Stat::Strength, ctx);
        raw += printed;
        if S::COLLECTS && printed != 0 {
            sink.push(StatTerm::minion(st, s.minion, printed));
        }
        let floored = raw.max(0);
        if S::COLLECTS && floored != raw {
            sink.push(StatTerm::cap(floored - raw));
        }
        if S::COLLECTS && s.strength_round > 0 {
            sink.push(StatTerm::signed(i32::from(s.strength_round)));
        }
        floored as u8 + s.strength_round
    }

    pub(super) fn strike_strength(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
    ) -> u8 {
        self.collect_strike_strength(st, action, i, &mut ())
    }

    fn collect_strike_strength<S: StatSink>(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        sink: &mut S,
    ) -> u8 {
        let base = self.collect_strength_for_side(
            st,
            action,
            &self.sides[i],
            self.sides[1 - i].minion,
            sink,
        );
        let initial = if self.pair == 0 {
            self.sides[i].initial_strength_round
        } else {
            0
        };
        let extra = initial + self.sides[i].pair_strength;
        if S::COLLECTS && extra > 0 {
            sink.push(StatTerm::signed(i32::from(extra)));
        }
        base + extra
    }

    pub(crate) fn side_takes_pre_range_aggravated(&self, st: &GameState, side: usize) -> bool {
        let me = &self.sides[side];
        if me.pre_range_unpreventable > 0 && me.pre_range_aggravated {
            return true;
        }
        // Pre-range backfire at long range (`LSJ 20100709`).
        if me.pre_range > 0
            && (self.range_set || self.long_by_default)
            && self.range == Range::Long
            && st
                .borne(me.minion)
                .any(|l| matches!(l.modifier, cards::Modifier::BackfiresAtLong(n) if n > 0))
        {
            return true;
        }
        if self.all_aggravated && st.minions[me.minion.index()].is_vampire() {
            let own = me.pre_range > 0
                || me.pre_range_unpreventable > 0
                || me.pre_range_environmental > 0;
            let weather = self.weather_round != self.round && super::weather_amount(self) > 0;
            return own || weather;
        }
        false
    }

    pub(crate) fn side_takes_aggravated(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        side: usize,
    ) -> bool {
        let opp = 1 - side;
        let me = &self.sides[side];
        if self.all_aggravated
            || me.pending.aggravated > 0
            || me.pending.unpreventable_aggravated > 0
            || me
                .self_strike_damage
                .is_some_and(|(n, _, agg)| n > 0 && agg)
            || matches!(
                me.strike,
                Some(StrikeKind::Area {
                    n,
                    self_normal: false,
                    ..
                }) if n > 0 && st.minions[me.minion.index()].is_vampire()
            )
            || self.aggravated_strike_on(st, action, side)
        {
            return true;
        }
        let o = &self.sides[opp];
        if o.reflects_landed == Some(true)
            || o.weapon_bonus.iter().any(|&(_, n, agg)| n > 0 && agg)
            || st
                .hosted(o.minion)
                .any(|l| matches!(l.modifier, cards::Modifier::HostMartyrdom(n) if n > 0))
        {
            return true;
        }
        if let Some(k) = o.strike {
            let strength = self.strike_strength(st, action, opp);
            if let Some(h) = self.strike_hit(st, action, opp, k, strength) {
                if h.n > 0 && h.aggravated {
                    return true;
                }
                if h.n > 0
                    && self.range == Range::Long
                    && st
                        .borne(me.minion)
                        .any(|l| matches!(l.modifier, cards::Modifier::BackfiresAtLong(n) if n > 0))
                {
                    return true;
                }
            }
        }
        if let Some(second) = o.second_strike.as_ref() {
            let w = second.minion;
            let armed = second.strike_source.is_none_or(|x| {
                st.cards[x.index()].present() && st.cards[x.index()].host == Some(w)
            });
            if let Some(k) = second
                .strike
                .filter(|k| matches!(k, StrikeKind::Hand { .. } | StrikeKind::Melee { .. }))
                .filter(|_| armed && st.minions[w.index()].ready())
            {
                let mut probe = self.clone();
                let mut sec = probe.sides[opp].second_strike.take().expect("second");
                std::mem::swap(&mut probe.sides[opp], &mut sec);
                probe.range = Range::Close;
                let strength = probe.strike_strength(st, action, opp);
                if probe
                    .strike_hit(st, action, opp, k, strength)
                    .is_some_and(|h| h.n > 0 && h.aggravated)
                {
                    return true;
                }
            }
        }
        false
    }

    pub(super) fn strike_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> Option<StrikeHit> {
        self.strike_hit_past(st, action, i, k, strength, false)
    }

    /// Damage of strike `k` against a target immune to that source: none
    /// lands, yet still counts as inflicted (rules-qa 116.138).
    pub(super) fn immune_hit(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
    ) -> u8 {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        let weapon = s
            .strike_source
            .map(|w| st.cards[w.index()].card)
            .filter(|&w| cards::is_weapon(w));
        if !(weapon.is_some() && st.weapon_damage_immune(opp, weapon)
            || st.damage_immune(opp, s.minion)
            || st.immune_to.0.contains(&(*s.strike_copy, opp)))
        {
            return 0;
        }
        self.strike_hit_past(st, action, i, k, strength, true)
            .map_or(0, |h| h.n)
    }

    /// Compute `strike_hit`, optionally ignoring source immunities.
    fn strike_hit_past(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: u8,
        past_immunity: bool,
    ) -> Option<StrikeHit> {
        self.collect_strike_hit_past(st, action, i, k, Some(strength), past_immunity, &mut ())
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_strike_hit_past<S: StatSink>(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        strength: Option<u8>,
        past_immunity: bool,
        sink: &mut S,
    ) -> Option<StrikeHit> {
        let (s, opp) = (&self.sides[i], self.sides[1 - i].minion);
        let src_card = s
            .strike_source
            .map(|w| st.cards[w.index()].card)
            .or_else(|| s.strike_play.map(|(card, _)| card));
        let emit_source = |sink: &mut S, n: i32, as_base: bool| {
            if !S::COLLECTS || (n == 0 && !as_base) {
                return;
            }
            match src_card {
                Some(card) => sink.push(StatTerm::card(card, n)),
                None if as_base => sink.push(StatTerm::base(n)),
                None => sink.push(StatTerm::signed(n)),
            }
        };
        let against_clan = || {
            let against = st.minions[opp.index()].clan();
            s.strike_source.is_some_and(|w| {
                cards::lookup(st.cards[w.index()].card).is_some_and(|d| {
                    d.abilities.iter().any(|m| {
                        m.effects.iter().any(|e| {
                            matches!(e, Effect::AggravatedAgainstClan(k) if against == Some(*k))
                        })
                    })
                })
            })
        };
        // Pre-prevention strike damage reductions (including unpreventable,
        // LSJ 20100519) and long-range strike reductions (LSJ 20040518).
        let at_long = if self.range == Range::Long {
            st.printed_mod(
                s.minion,
                cards::Stat::StrikeDamageLessAtLong,
                Default::default(),
            )
            .max(0) as u8
        } else {
            0
        };
        let less = st.damage_reduced(opp, s.minion) + at_long;
        // Source immunity zeros the strike after all bonuses.
        let immune = !past_immunity
            && (st.damage_immune(opp, s.minion) || st.immune_to.0.contains(&(*s.strike_copy, opp)));
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opp),
            ..Default::default()
        };
        let printed = st.inflicts_aggravated_on(s.minion, opp, true);
        // Printed strike bonuses apply only to strikes dealing >0 damage
        // (RTR 19960221).
        let plus = strike_plus(st, s, ctx);
        let with = |n: u8, sink: &mut S| {
            if n > 0 && plus > 0 {
                if S::COLLECTS {
                    sink.push(StatTerm::signed(i32::from(plus)));
                }
                n + plus
            } else {
                n
            }
        };
        let sub_less = |n: u8, sink: &mut S| {
            let out = n.saturating_sub(less);
            if S::COLLECTS && out != n {
                sink.push(StatTerm::reduction(i32::from(out) - i32::from(n)));
            }
            out
        };
        // A melee weapon's hand strike also gets melee weapon bonuses
        // (LSJ 20071020, LSJ 20090114).
        let weapon_hand = s
            .strike_source
            .filter(|&w| st.melee_weapon(w))
            .map_or(0, |w| {
                (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                    + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
                .max(0) as u8
                    + st.melee_damage_bonus(s.minion, Some(w))
            });
        // Layered melee bonuses apply only when base + pre-bonuses > 0
        // (RTR 19960221).
        let melee_weapon_damage = |base: u8, sink: &mut S| -> (u8, bool) {
            let pre = (st.printed_mod(s.minion, cards::Stat::MeleeDamage, ctx)
                + st.bearer_always(s.minion, cards::Stat::MeleeDamage))
            .max(0) as u8
                + cleaves(action, s.strike_source);
            let (sword, sword_aggravated) = s
                .weapon_bonus
                .iter()
                .filter(|&&(w, ..)| s.strike_source == Some(w))
                .fold((0, false), |(n, a), &(_, k, g)| (n + k, a || g));
            let layered = if base + pre > 0 {
                st.melee_damage_bonus(s.minion, s.strike_source) + sword
            } else {
                0
            };
            let more = pre + layered;
            if S::COLLECTS && more > 0 {
                sink.push(StatTerm::signed(i32::from(more)));
            }
            (more, sword_aggravated)
        };
        let get_strength = |sink: &mut S| match strength {
            Some(v) if !S::COLLECTS => v,
            _ => self.collect_strike_strength(st, action, i, sink),
        };
        let mut hit = match k {
            StrikeKind::Hand { bonus } => {
                let str_n = get_strength(sink);
                emit_source(sink, i32::from(bonus), false);
                let extra = weapon_hand
                    + s.hand_damage_bonus
                    + s.hand_damage_round
                    + action
                        .filter(|a| a.acting == s.minion)
                        .map_or(0, |a| a.hand_damage);
                if S::COLLECTS && extra > 0 {
                    sink.push(StatTerm::signed(i32::from(extra)));
                }
                let n = sub_less(with(str_n + bonus + extra, sink), sink);
                StrikeHit {
                    n,
                    aggravated: s.aggravated_hands
                        || s.aggravate_next_hm
                        || printed
                        || st.printed_mod(s.minion, cards::Stat::AggravatedHandStrikes, ctx) > 0
                        || s.aggravated_strike
                        || st.minions[s.minion.index()]
                            .timed
                            .iter()
                            .any(|&(l, ..)| l == cards::Lasting::AggravatedHands)
                        || action.is_some_and(|a| a.aggravated_hands && a.acting == s.minion)
                        || st.bears(s.minion, cards::Modifier::BearerAggravatedHands),
                }
            }
            StrikeKind::Melee { bonus, aggravated } => {
                let str_n = get_strength(sink);
                let clan = against_clan();
                let x = s.strike_source.map_or(0, |w| {
                    let c = &st.cards[w.index()];
                    let marked = cards::lookup(c.card).is_some_and(|d| {
                        d.abilities
                            .iter()
                            .any(|m| m.effects.contains(&Effect::ImbuedStrikesPlusX))
                    });
                    if marked && st.minions[s.minion.index()].is_imbued() {
                        c.fixed_x
                    } else {
                        0
                    }
                }) + s
                    .strike_source
                    .filter(|&w| source_rider(st, Some(w), Effect::StrikePlusSourceCounters))
                    .map_or(0, |w| st.cards[w.index()].counters);
                emit_source(sink, i32::from(bonus) + i32::from(x), false);
                let (more, sword_aggravated) = melee_weapon_damage(str_n + bonus + x, sink);
                let n = sub_less(with(str_n + bonus + x + more, sink), sink);
                StrikeHit {
                    n,
                    aggravated: aggravated
                        || printed
                        || clan
                        || sword_aggravated
                        || s.aggravate_next_hm
                        || s.aggravated_melee_combat,
                }
            }
            StrikeKind::RangedStrength { bonus } => {
                let str_n = get_strength(sink);
                emit_source(sink, i32::from(bonus), false);
                let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
                let raw = (str_n + bonus) as i32 + more;
                if S::COLLECTS {
                    sink.push(StatTerm::signed(more));
                }
                let floored = raw.max(0);
                if S::COLLECTS && floored != raw {
                    sink.push(StatTerm::cap(floored - raw));
                }
                let n = floored as u8;
                // A melee weapon's ranged strike also gets melee bonuses
                // (LSJ 20051220).
                let (melee, sword_aggravated) =
                    if s.strike_source.is_some_and(|w| st.melee_weapon(w)) {
                        melee_weapon_damage(n, sink)
                    } else {
                        (0, false)
                    };
                let n = sub_less(with(n + melee, sink), sink);
                StrikeHit {
                    n,
                    aggravated: (printed
                        || s.aggravated_strike
                        || against_clan()
                        || sword_aggravated)
                        && !s.never_aggravated,
                }
            }
            StrikeKind::Damage {
                n,
                ranged,
                aggravated,
            } => {
                emit_source(sink, i32::from(n), true);
                let more = ranged_bonus(st, self, i, ranged, cards::Stat::RangedStrikeDamage);
                let raw = n as i32 + more;
                if S::COLLECTS {
                    sink.push(StatTerm::signed(more));
                }
                let floored = raw.max(0);
                if S::COLLECTS && floored != raw {
                    sink.push(StatTerm::cap(floored - raw));
                }
                let n = floored as u8;
                // Non-ranged fixed damage on melee weapon takes melee bonuses.
                let melee_source = !ranged && s.strike_source.is_some_and(|w| st.melee_weapon(w));
                let (melee, sword_aggravated) = if melee_source {
                    melee_weapon_damage(n, sink)
                } else {
                    (0, false)
                };
                let sword_aggravated = sword_aggravated
                    || melee_source && (s.aggravate_next_hm || s.aggravated_melee_combat);
                let n = with(n + melee, sink);
                let gun = s
                    .strike_source
                    .is_some_and(|w| cards::is_gun(st.cards[w.index()].card));
                let by_range = s.strike_source.and_then(|w| {
                    self.ammo.iter().find_map(|&(g, a)| match a {
                        cards::Ammo::DamageByRange { close, long } if g == w => Some((close, long)),
                        _ => None,
                    })
                });
                let n = match (by_range, self.range) {
                    (Some((close, _)), Range::Close) => {
                        let out = n.saturating_add_signed(close);
                        if S::COLLECTS {
                            sink.push(StatTerm::signed(i32::from(out) - i32::from(n)));
                        }
                        out
                    }
                    (Some((_, long)), _) => {
                        let out = n.saturating_add_signed(long);
                        if S::COLLECTS {
                            sink.push(StatTerm::signed(i32::from(out) - i32::from(n)));
                        }
                        out
                    }
                    _ => n,
                };
                let n = if gun && self.range != Range::Close {
                    let more = st.printed_mod(
                        s.minion,
                        cards::Stat::GunDamageAtLong,
                        crate::state::PrintedCtx::default(),
                    );
                    let raw = n as i32 + more;
                    if S::COLLECTS && more != 0 {
                        sink.push(StatTerm::minion(st, s.minion, more));
                    }
                    let floored = raw.max(0);
                    if S::COLLECTS && floored != raw {
                        sink.push(StatTerm::cap(floored - raw));
                    }
                    floored as u8
                } else {
                    n
                };
                // The reductions off the whole strike, its ammo and gun
                // bonuses in (LSJ 20100519, LSJ 20040518).
                StrikeHit {
                    n: sub_less(n, sink),
                    aggravated: (aggravated || printed || sword_aggravated) && !s.never_aggravated,
                }
            }
            StrikeKind::Area { n, .. } => {
                if st.minions[opp.index()].is_ally()
                    && !st.ally_of(opp, &[crate::library::Label::Demon])
                {
                    if S::COLLECTS {
                        sink.push(StatTerm::base(0));
                    }
                    return Some(StrikeHit {
                        n: 0,
                        aggravated: true,
                    });
                }
                let mut n = sub_less(self.collect_area_damage(st, i, n, sink), sink);
                if let Some(cap) = st.damage_cap(opp) {
                    let capped = n.min(cap);
                    if S::COLLECTS && capped != n {
                        sink.push(StatTerm::cap(i32::from(capped) - i32::from(n)));
                    }
                    n = capped;
                }
                if immune {
                    if S::COLLECTS && n > 0 {
                        sink.push(StatTerm::cap(-i32::from(n)));
                    }
                    n = 0;
                }
                return Some(StrikeHit {
                    n,
                    aggravated: !s.never_aggravated,
                });
            }
            // Damaging equipment-burn strikes resolve through damage math
            // (LSJ 19970225).
            StrikeKind::BurnEquipment { damage } if damage > 0 => {
                let damage = StrikeKind::Damage {
                    n: damage,
                    ranged: false,
                    aggravated: false,
                };
                return self.collect_strike_hit_past(
                    st,
                    action,
                    i,
                    damage,
                    strength,
                    past_immunity,
                    sink,
                );
            }
            // Read live at resolution; cap applies before extra-damage-taken.
            StrikeKind::CapacityGap { minus, cap } => {
                let seat = st.minions[s.minion.index()].owner;
                let mine = st.capacity_by(s.minion, seat).unwrap_or(0);
                let theirs = st.capacity_or_cost_by(opp, seat).unwrap_or(0);
                let damage = StrikeKind::Damage {
                    n: mine.saturating_sub(theirs).saturating_sub(minus),
                    ranged: true,
                    aggravated: false,
                };
                let mut hit = self.collect_strike_hit_past(
                    st,
                    action,
                    i,
                    damage,
                    strength,
                    past_immunity,
                    sink,
                )?;
                let taken = self.sides[1 - i].more_damage_taken;
                let capped = hit.n.min(cap.saturating_sub(taken).max(1));
                if S::COLLECTS && capped != hit.n {
                    sink.push(StatTerm::cap(i32::from(capped) - i32::from(hit.n)));
                }
                hit.n = capped;
                return Some(hit);
            }
            // Uses chosen weapon's stat even if gone, never aggravated
            // (LSJ 20010806-1).
            StrikeKind::ChosenWeaponDamage { .. } | StrikeKind::ChosenWeaponPoolCost => {
                let n = match k {
                    StrikeKind::ChosenWeaponDamage { plus } => {
                        s.strike_weapon
                            .map(|w| st.cards[w.index()].card)
                            .and_then(cards::regular_strike_damage)
                            .map_or(0, |(n, _)| n)
                            + plus
                    }
                    _ => s
                        .strike_weapon
                        .map_or(0, |w| st.effective_card_cost_in_play(w).0 as u8),
                };
                let damage = StrikeKind::Damage {
                    n,
                    ranged: k.ranged(),
                    aggravated: false,
                };
                return self.collect_strike_hit_past(
                    st,
                    action,
                    i,
                    damage,
                    strength,
                    past_immunity,
                    sink,
                );
            }
            _ => return None,
        };
        // Bonus vs allies applies only on >0 damage strikes (TOM 19960225).
        if hit.n > 0 && st.minions[opp.index()].is_ally() && s.plus_vs_ally > 0 {
            hit.n += s.plus_vs_ally;
            if S::COLLECTS {
                sink.push(StatTerm::signed(i32::from(s.plus_vs_ally)));
            }
        }
        let tags = self.strike_tags(st, i);
        let disc = s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum::<u8>();
        if disc > 0 {
            hit.n += disc;
            if S::COLLECTS {
                sink.push(StatTerm::signed(i32::from(disc)));
            }
        }
        // Per-round weapon bonuses apply only to >0 damage strikes (RTR
        // 19960221).
        if let Some(w) = s.strike_source {
            for &(x, n, aggravated, _) in &s.weapon_round {
                if x == w {
                    if hit.n > 0 && n > 0 {
                        hit.n += n;
                        if S::COLLECTS {
                            sink.push(StatTerm::signed(i32::from(n)));
                        }
                    }
                    hit.aggravated |= aggravated;
                }
            }
        }
        if let Some(cap) = st.damage_cap(self.sides[1 - i].minion) {
            let capped = hit.n.min(cap);
            if S::COLLECTS && capped != hit.n {
                sink.push(StatTerm::cap(i32::from(capped) - i32::from(hit.n)));
            }
            hit.n = capped;
        }
        // Strike cap ignores excess inflicted damage (LSJ 20071117).
        if let Some(cap) = s.strike_cap {
            let capped = hit.n.min(cap);
            if S::COLLECTS && capped != hit.n {
                sink.push(StatTerm::cap(i32::from(capped) - i32::from(hit.n)));
            }
            hit.n = capped;
        }
        if s.strike_zero || immune {
            if S::COLLECTS && hit.n > 0 {
                sink.push(StatTerm::cap(-i32::from(hit.n)));
            }
            hit.n = 0;
        }
        Some(hit)
    }

    /// Striker's area damage before target-specific reductions.
    pub(super) fn area_damage(&self, st: &GameState, i: usize, n: u8) -> u8 {
        self.collect_area_damage(st, i, n, &mut ())
    }

    fn collect_area_damage<S: StatSink>(
        &self,
        st: &GameState,
        i: usize,
        n: u8,
        sink: &mut S,
    ) -> u8 {
        let s = &self.sides[i];
        if S::COLLECTS {
            let src_card = s
                .strike_source
                .map(|w| st.cards[w.index()].card)
                .or_else(|| s.strike_play.map(|(card, _)| card));
            match src_card {
                Some(card) => sink.push(StatTerm::card(card, i32::from(n))),
                None => sink.push(StatTerm::base(i32::from(n))),
            }
        }
        let ctx = crate::state::PrintedCtx {
            opponent: Some(self.sides[1 - i].minion),
            ..Default::default()
        };
        // Printed bonuses apply only when damage > 0 (RTR 19960221).
        let plus = strike_plus(st, s, ctx) as i32;
        let more = ranged_bonus(st, self, i, true, cards::Stat::RangedStrikeDamage);
        let tags = self.strike_tags(st, i);
        let disc: u8 = s
            .discipline_strike_bonus
            .iter()
            .filter(|(d, _)| tags.iter().any(|t| t.eq_ignore_ascii_case(d)))
            .map(|&(_, n)| n)
            .sum();
        let raw = n as i32 + more;
        if S::COLLECTS {
            sink.push(StatTerm::signed(more));
        }
        let floored = raw.max(0);
        if S::COLLECTS && floored != raw {
            sink.push(StatTerm::cap(floored - raw));
        }
        let n = if floored > 0 {
            if S::COLLECTS && plus > 0 {
                sink.push(StatTerm::signed(plus));
            }
            floored + plus
        } else {
            0
        };
        let out = (n as u8).saturating_add(disc);
        if S::COLLECTS && out != n as u8 {
            sink.push(StatTerm::signed(i32::from(out) - n));
        }
        out
    }

    /// Discipline tags required by side `i`'s strike: in-play source's played
    /// mode (LSJ 20081120-2), else strike card's played mode (spec §1.12.2).
    pub(crate) fn strike_tags(&self, st: &GameState, i: usize) -> &'static [&'static str] {
        let s = &self.sides[i];
        if let Some(w) = s.strike_source {
            let c = &st.cards[w.index()];
            return LIBRARY[c.card as usize]
                .modes
                .get(cards::library_mode(c.card, c.mode as usize))
                .map_or(&[], |m| m.tags);
        }
        match s.strike_play {
            Some((card, mode))
                if cards::lookup(card).is_some_and(|d| {
                    d.modes
                        .get(mode as usize)
                        .is_some_and(|m| m.effects.iter().any(|e| e.strike_kind().is_some()))
                }) =>
            {
                LIBRARY[card as usize]
                    .modes
                    .get(cards::library_mode(card, mode as usize))
                    .map_or(&[], |m| m.tags)
            }
            _ => &[],
        }
    }

    /// Strike damage reported to players, accounting for harmless/immune
    /// weapons and combat-wide vampire aggravation.
    pub fn strike_told(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
    ) -> Option<StrikeHit> {
        self.collect_strike_told(st, action, i, k, &mut ())
    }

    pub(crate) fn collect_strike_told<S: StatSink>(
        &self,
        st: &GameState,
        action: Option<&crate::actions::ActionCtx>,
        i: usize,
        k: StrikeKind,
        sink: &mut S,
    ) -> Option<StrikeHit> {
        let mut h = self.collect_strike_hit_past(st, action, i, k, None, false, sink)?;
        let s = &self.sides[i];
        if (s.weapons_harmless
            || s.strike_harmless
            || st.weapon_damage_immune(
                self.sides[1 - i].minion,
                s.strike_source.map(|w| st.cards[w.index()].card),
            )
            || self.sides[1 - i].weapon_proof)
            && s.strike_source
                .is_some_and(|w| cards::is_weapon(st.cards[w.index()].card))
        {
            if S::COLLECTS && h.n > 0 {
                sink.push(StatTerm::cap(-i32::from(h.n)));
            }
            h.n = 0;
        }
        let damage_strike = matches!(k, StrikeKind::Damage { .. });
        if self.all_aggravated
            && st.minions[self.sides[1 - i].minion.index()].is_vampire()
            && !(damage_strike && self.sides[i].never_aggravated)
        {
            h.aggravated = true;
        }
        Some(h)
    }

    /// The end-of-round window, combat about to end (spec §4.9.1).
    pub fn would_end(&self) -> bool {
        self.step == Step::EndOfRound && !self.press_continue && !self.continued
    }

    pub(super) fn order(&self) -> Vec<SeatId> {
        poll(&self.sides, &self.ring)
    }

    pub(super) fn fresh_window(&mut self, step: Step) {
        let lost = self.sides.iter().any(|s| s.just_lost == 2);
        // Snapshot strike-undo bounds: `pre` at own choice, `post` at next
        // step, keeping prior maneuver commitments (LSJ 20000914).
        for j in 0..2 {
            let after = step == Step::ChooseStrike(1 - j) || step == Step::BeforeResolution;
            if after
                && self.sides[j].chosen
                && self.strike_undo[j]
                    .as_ref()
                    .is_some_and(|u| u.post.is_none())
            {
                let snap = StrikeSnap::of(self, j);
                if let Some(u) = self.strike_undo[j].as_mut() {
                    u.post = Some(snap);
                }
            }
        }
        if let Step::ChooseStrike(i) = step {
            if !self.sides[i].chosen && self.second_swap.is_none() {
                self.strike_undo[i] = Some(Box::new(StrikeUndo {
                    pre: StrikeSnap::of(self, i),
                    post: None,
                }));
            }
        }
        self.step = step;
        self.window = OrderedWindow::new(self.order());
        for s in &mut self.sides {
            s.just_lost = s.just_lost.saturating_sub(1);
        }
        self.marking = lost && !self.windows().contains(&Window::CombatUntimed);
    }

    /// Play windows open at the current step: untimed cards before the
    /// resolution they affect (rules-qa 2.2); additional strikes after each
    /// pair, both combatants ready (spec §4.3.5).
    pub(crate) fn windows(&self) -> Vec<Window> {
        match self.step {
            Step::BeforeRange => vec![Window::CombatBeforeRange, Window::CombatUntimed],
            Step::DetermineRange => vec![Window::CombatDetermineRange, Window::CombatUntimed],
            Step::BeforeStrikes => vec![Window::CombatBeforeStrikes, Window::CombatUntimed],
            Step::ChooseStrike(_) => vec![Window::CombatStrikeDeclaration],
            Step::BetweenStrikes => vec![Window::CombatStrikeAnnounced],
            Step::BeforeResolution => vec![Window::CombatUntimed, Window::CombatBeforeResolution],
            Step::Prevent(_)
            | Step::Allocate { .. }
            | Step::AllocateSource { .. }
            | Step::OthersPrevent => {
                vec![Window::CombatDamagePrevention]
            }
            Step::GoingToTorpor(_) => vec![Window::CombatGoingToTorpor],
            Step::DamageLanding(_) => vec![Window::CombatDamageLanding],
            Step::AdditionalStrikes => vec![Window::CombatAdditionalStrike, Window::CombatUntimed],
            Step::Press => vec![Window::CombatPress],
            Step::EndOfRound => {
                let mut w = vec![Window::CombatEndOfRound];
                if self.would_end() {
                    w.push(Window::CombatWouldEnd);
                }
                w
            }
        }
    }

    pub(super) fn label(&self) -> WindowLabel {
        match self.step {
            Step::BeforeRange => WindowLabel::CombatBeforeRange,
            Step::DetermineRange => WindowLabel::CombatDetermineRange,
            Step::BeforeStrikes => WindowLabel::CombatBeforeStrikes,
            Step::ChooseStrike(_) => WindowLabel::CombatStrike,
            Step::BetweenStrikes | Step::BeforeResolution => WindowLabel::CombatBeforeResolution,
            Step::Prevent(_)
            | Step::OthersPrevent
            | Step::GoingToTorpor(_)
            | Step::DamageLanding(_) => WindowLabel::CombatPrevention,
            Step::Allocate { .. } | Step::AllocateSource { .. } => {
                WindowLabel::CombatPreventionAllocation
            }
            Step::AdditionalStrikes => WindowLabel::CombatAdditionalStrikes,
            Step::Press => WindowLabel::CombatPress,
            Step::EndOfRound => WindowLabel::CombatEndOfRound,
        }
    }

    pub(crate) fn retainer_damage_on(&self, st: &GameState, i: usize) -> bool {
        self.retainer_pending
            .iter()
            .any(|&(r, n)| n > 0 && st.cards[r.index()].host == Some(self.sides[i].minion))
    }

    /// True if `side` may maneuver at the current range, evaluated live.
    pub(crate) fn may_maneuver(&self, st: &GameState, side: usize) -> bool {
        let s = &self.sides[side];
        let opponent = self.sides[1 - side].minion;
        let sworded = st.minions[s.minion.index()].is_vampire()
            && st.borne(opponent).any(|l| match l.modifier {
                cards::Modifier::OpposingVampiresNoCloseManeuver { or_holding } => {
                    st.minions[opponent.index()].is_imbued() || st.holds_a(opponent, or_holding)
                }
                _ => false,
            });
        let held_close = st.bears(s.minion, cards::Modifier::BearerNoManeuverToLong)
            || st.printed_mod(
                s.minion,
                cards::Stat::NoManeuverToLong,
                crate::state::PrintedCtx::default(),
            ) > 0;
        // Pass maneuvering minion as opponent so opposing restrictions evaluate
        // it.
        let kept_long = st.printed_mod(
            opponent,
            cards::Stat::OpponentsNoManeuverToClose,
            crate::state::PrintedCtx {
                opponent: Some(s.minion),
                ..Default::default()
            },
        ) > 0;
        !((s.no_close_maneuver || s.restrained || sworded || kept_long)
            && self.range == Range::Long)
            && !((s.no_long_maneuver || held_close) && self.range == Range::Close)
            && !s.no_maneuver
            && !st.bears(s.minion, cards::Modifier::BearerNoManeuver)
            && s.imprisoned == 0
            && s.no_maneuver_round != Some(self.round)
            && !self.frozen(side)
    }

    pub(crate) fn frozen(&self, side: usize) -> bool {
        self.sides[side].frozen_round == Some(self.round)
    }

    pub(crate) fn strikes_barred(&self, st: &GameState, side: usize) -> bool {
        self.no_strikes_round == Some(self.round)
            || self.sides[side].no_strike_round == Some(self.round)
            || (self.pair == 0 && self.sides[side].no_initial_strike_round == Some(self.round))
            || st.cannot_strike_against(self.sides[side].minion, self.sides[1 - side].minion)
    }

    /// True if `side` cannot press now (all presses barred, or directional
    /// press barred; others' presses still count, LSJ 20040521).
    pub(crate) fn end_press_barred(&self, st: &GameState, side: usize) -> bool {
        if st.bears(self.sides[side].minion, cards::Modifier::HostCannotPress) {
            return true;
        }
        let stat = if self.press_continue {
            cards::Stat::NoPressToEnd
        } else {
            cards::Stat::NoPressToContinue
        };
        st.printed_mod(
            self.sides[side].minion,
            stat,
            crate::state::PrintedCtx {
                opponent: Some(self.sides[1 - side].minion),
                ..Default::default()
            },
        ) > 0
    }

    /// True if next round's range is unset and not overridden by a per-round
    /// range (PIB 20120214).
    pub(crate) fn next_range_open(&self) -> bool {
        self.next_round_range.is_none()
            && self.each_round_range.is_none()
            && self.default_range.is_none()
    }

    pub(crate) fn first_round_press(&self, st: &GameState, side: usize) -> u8 {
        if self.round == 1 {
            st.first_round_presses_of(self.sides[side].minion)
                .saturating_sub(self.sides[side].first_round_press_used)
        } else {
            0
        }
    }

    pub(crate) fn first_round_end_press(&self, st: &GameState, side: usize) -> u8 {
        if self.round == 1 {
            st.first_round_end_presses_of(self.sides[side].minion)
                .saturating_sub(self.sides[side].first_round_end_press_used)
        } else {
            0
        }
    }

    pub(crate) fn equip_combat_press(&self, st: &GameState, side: usize) -> u8 {
        st.equipment_combat_presses_of(self.sides[side].minion)
            .saturating_sub(self.sides[side].equip_combat_press_used)
    }

    pub(crate) fn may_press(&self, side: usize) -> bool {
        !((self.sides[side].no_continue_press
            || self.sides[side].no_additional_strikes
            || self.sides[side].restrained
            || self.sides[side].imprisoned > 0)
            && !self.press_continue)
            && !((self.sides[side].no_end_press || self.sides[side].no_end_press_round)
                && self.press_continue)
            && !self.sides[side].no_press_round
    }

    pub(crate) fn hand_only(&self, i: usize) -> bool {
        self.only_hand_strikes || self.pair > 0 && self.sides[i].hand_only_pair
    }

    pub(crate) fn immune_to(&self, i: usize, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.sides[i]
            .immune_to
            .iter()
            .any(|&(n, r)| n == name && r.is_none_or(|r| r == self.round))
    }

    /// Whether `mode` is legal for `side` in the current combat step
    /// (rulebook "Determine Range").
    pub(crate) fn allows(&self, st: &GameState, mode: &cards::ModeDef, side: usize) -> bool {
        self.allows_from(st, mode, side, None)
    }

    /// Like `allows`, allowing a source `from` to re-commit to itself.
    pub(crate) fn allows_from(
        &self,
        st: &GameState,
        mode: &cards::ModeDef,
        side: usize,
        from: Option<CardId>,
    ) -> bool {
        let no_ends = st.combat_ends_barred(self.sides[side].minion, self.sides[1 - side].minion)
            || self.sides[side].no_combat_ends_round == Some(self.round)
            || self.sides[side].no_combat_ends_combat;
        // Weapons used by a retainer this round are unavailable to their
        // bearer (LSJ 20080210).
        if from.is_some_and(|w| {
            self.retainer_uses
                .iter()
                .any(|&(_, x, r, _)| x == w && r == self.round)
        }) && mode.effects.iter().any(|e| {
            e.strike_kind().is_some()
                || matches!(e, Effect::CommitStrike | Effect::CommitStrikeOf(_))
        }) {
            return false;
        }
        let frozen = self.frozen(side);
        let only_evade =
            st.strikes_only_dodge_or_ends(self.sides[side].minion, self.sides[1 - side].minion);
        let no_ranged = || {
            st.hosts(
                self.sides[side].minion,
                cards::Modifier::HostNoRangedStrikes,
            )
        };
        mode.effects.iter().all(|e| {
            if let Some(k) = e.strike_kind() {
                // Ranged strikes barred, including maneuvers committing to
                // them (LSJ 20001126).
                if k.ranged() && no_ranged() {
                    return false;
                }
                if frozen {
                    return false;
                }
                if matches!(k, StrikeKind::CombatEnds { .. }) && no_ends {
                    return false;
                }
                if only_evade && !matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. }) {
                    return false;
                }
                if k == StrikeKind::Dodge
                    && (self.sides[side].no_dodge_round == Some(self.round)
                        || self.round == 1
                            && st.printed_mod(
                                self.sides[1 - side].minion,
                                cards::Stat::OpposingNoDodgeFirstRound,
                                crate::state::PrintedCtx::default(),
                            ) > 0)
                {
                    return false;
                }
                // A strike card played at the maneuver: a maneuver in turn,
                // one commitment a round, a strike that can be used
                // (LSJ 20021028).
                if matches!(e, Effect::CommittedStrike(_)) && self.step == Step::DetermineRange {
                    return self.last_maneuver != Some(side)
                        && self.may_maneuver(st, side)
                        && self.sides[side].committed.is_none()
                        && self.sides[side].committed_card.is_none()
                        && !self.strikes_barred(st, side)
                        && (!self.hand_only(side) || matches!(k, StrikeKind::Hand { .. }));
                }
                if self.hand_only(side) {
                    return matches!(k, StrikeKind::Hand { .. });
                }
                return true;
            }
            match e {
                Effect::CommitStrike | Effect::CommitStrikeOf(_)
                    if no_ranged()
                        && from.is_some_and(|c| {
                            cards::lookup(st.cards[c.index()].card).is_some_and(|d| {
                                d.abilities
                                    .iter()
                                    .flat_map(|a| a.effects)
                                    .any(|e| e.strike_kind().is_some_and(StrikeKind::ranged))
                            })
                        }) =>
                {
                    false
                }
                Effect::Maneuver
                | Effect::CommitStrike
                | Effect::CommitStrikeOf(_)
                | Effect::WeaponStrikePlus(_)
                | Effect::CommittedWeaponStrikePlus(_)
                    if frozen =>
                {
                    false
                }
                Effect::CommitStrike
                | Effect::CommitStrikeOf(_)
                | Effect::WeaponStrikePlus(_)
                | Effect::CommittedWeaponStrikePlus(_)
                    if only_evade =>
                {
                    false
                }
                Effect::Maneuver if self.step == Step::DetermineRange => {
                    self.last_maneuver != Some(side) && self.may_maneuver(st, side)
                }
                // Nor maneuvers committing to a strike that cannot be used
                // (LSJ 20001126).
                Effect::CommitStrike | Effect::CommitStrikeOf(_) => {
                    let committed = self.sides[side].committed;
                    (committed.is_none() || committed == from && from.is_some())
                        && !self.strikes_barred(st, side)
                }
                Effect::SetRange(_) => !self.range_set,
                // The weapon's strike is not a hand strike (LSJ 20080409).
                Effect::CommittedWeaponStrikePlus(_) if self.step == Step::DetermineRange => {
                    self.last_maneuver != Some(side)
                        && self.may_maneuver(st, side)
                        && self.sides[side].committed.is_none()
                        && self.sides[side].committed_card.is_none()
                        && !self.strikes_barred(st, side)
                        && !self.hand_only(side)
                }
                // Targeted weapon strike cards check hand-strike eligibility
                // via their target filter (LSJ 20090114).
                Effect::WeaponStrikePlus(_) if mode.target.is_some() => true,
                Effect::WeaponStrikePlus(_) | Effect::CommittedWeaponStrikePlus(_) => {
                    !self.hand_only(side)
                }
                Effect::Press if self.step == Step::Press => {
                    self.last_press != Some(side)
                        && self.may_press(side)
                        && !self.end_press_barred(st, side)
                }
                // Only one pending additional-strike grant at a time; next may
                // be played after the prior pair resolves (spec §4.3.5).
                Effect::AdditionalStrikes { limited: true, .. }
                | Effect::AdditionalStrikeWithStrength { limited: true, .. }
                | Effect::AdditionalStrikeWithUsedWeapon
                | Effect::AdditionalStrikesX { limited: true }
                | Effect::AdditionalStrikeOnly { limited: true, .. }
                | Effect::AdditionalHandStrikesEachRoundX => {
                    !self.sides[side].limited_used
                        && self.sides[side].additional == 0
                        && !self.sides[side].no_additional(st)
                }
                Effect::AdditionalStrikes { .. }
                | Effect::AdditionalStrikesX { .. }
                | Effect::AdditionalStrikeOnly { .. } => {
                    self.sides[side].additional == 0 && !self.sides[side].no_additional(st)
                }
                // Both a hand strike and a dodge: neither "only hand strikes"
                // nor a dodge barred (LSJ 20010919).
                Effect::StrikeAlsoDodges => {
                    !self.hand_only(side)
                        && self.sides[side].no_dodge_round != Some(self.round)
                        && !(self.round == 1
                            && st.printed_mod(
                                self.sides[1 - side].minion,
                                cards::Stat::OpposingNoDodgeFirstRound,
                                crate::state::PrintedCtx::default(),
                            ) > 0)
                }
                // One strike commitment a round (rulebook "Determine Range").
                Effect::CommitInitialStrike(_) => {
                    self.sides[side].committed.is_none()
                        && self.sides[side].committed_card.is_none()
                }
                _ => true,
            }
        })
    }
}

/// Outcome of damage resolution on one minion (rulebook "Damage
/// Resolution").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Resolved {
    pub blood_burned: u8,
    pub wounded: bool,
    pub burned: bool,
}

/// True if side `i`'s vampire is going to torpor (not burned) from current
/// pending damage; a landed diablerie victim is not (rules-qa 113.155).
pub(crate) fn going_to_torpor(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    // Averted by the first card played (RTR 20010711).
    if m.is_ally()
        || m.in_torpor
        || s.persisting
        || s.burn_instead_of_torpor
        || s.diablerized_instead_of_torpor
        || c.diablerie.is_some_and(|(_, v)| v == s.minion)
    {
        return false;
    }
    let mut d = s.pending.damage;
    d.normal += s.pending.unpreventable;
    d.aggravated += s.pending.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = resolve_damage_healing(m.blood, d, false, st.heal_per_blood(s.minion));
    (r.wounded || s.sent_to_torpor || basilisk_sends(c, i))
        && (!r.burned || s.torpor_instead_of_burn)
}

/// True if pending hand-strike damage sends side `i` down at landing,
/// opening its going-to-torpor step (owner).
fn basilisk_sends(c: &CombatCtx, i: usize) -> bool {
    let (s, o) = (&c.sides[i], &c.sides[1 - i]);
    o.hand_struck
        && o.hand_hit_down.is_some_and(|(r, _)| r == c.round)
        && s.pending.strike.total().min(s.pending.total())
            + s.pending.unpreventable
            + s.pending.unpreventable_aggravated
            > 0
}

/// True if side `i`'s minion is burning or going to torpor from pending
/// damage, including a landed diablerie victim (rules-qa 113.155).
pub(crate) fn going_down(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    if c.diablerie.is_some_and(|(_, v)| v == s.minion) {
        return true;
    }
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending.damage;
    d.normal += s.pending.unpreventable;
    d.aggravated += s.pending.unpreventable_aggravated;
    let d = s.landing(st, d);
    let r = if m.is_ally() {
        resolve_life_damage(m.blood, d)
    } else {
        resolve_damage_healing(m.blood, d, m.in_torpor, st.heal_per_blood(s.minion))
    };
    r.wounded || r.burned || s.sent_to_torpor || s.burned_by_strike || basilisk_sends(c, i)
}

/// True if pending aggravated damage would burn side `i`'s vampire
/// (rulebook "Aggravated damage").
pub(crate) fn destruction_pending(st: &crate::state::GameState, c: &CombatCtx, i: usize) -> bool {
    let s = &c.sides[i];
    let m = &st.minions[s.minion.index()];
    let mut d = s.pending.damage;
    d.normal += s.pending.unpreventable;
    d.aggravated += s.pending.unpreventable_aggravated;
    let Damage {
        normal, aggravated, ..
    } = s.landing(st, d);
    let mended = u16::from(m.blood) * u16::from(st.heal_per_blood(s.minion));
    let wounded = m.in_torpor || u16::from(normal) > mended;
    aggravated >= if wounded { 1 } else { 2 }
}

#[cfg(test)]
pub(crate) fn resolve_damage(blood: u8, d: Damage, in_torpor: bool) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, 1)
}

/// Mend normal damage at `heal`/blood (unmended wounds), then resolve
/// aggravated (first wounds, further burn blood/vampire); `in_torpor` is
/// already wounded (rulebook "Wounded"), `Resolved::wounded` only if newly.
pub(crate) fn resolve_damage_healing(blood: u8, d: Damage, in_torpor: bool, heal: u8) -> Resolved {
    resolve_damage_costly(blood, d, in_torpor, 0, 1, heal)
}

/// Like `resolve_damage_healing`, with `costly` normal points costing `cost`
/// blood each; partial blood is still paid (LSJ 20090901).
pub(crate) fn resolve_damage_costly(
    blood: u8,
    d: Damage,
    in_torpor: bool,
    costly: u8,
    cost: u8,
    heal: u8,
) -> Resolved {
    let mut blood = blood;
    let mut burned_blood = 0;
    let costly = costly.min(d.normal);
    let plain = d.normal - costly;
    let heal = heal.max(1);
    let mend = blood.min(plain.div_ceil(heal));
    blood -= mend;
    burned_blood += mend;
    let mut short = (mend as u16 * heal as u16) < plain as u16;
    for _ in 0..costly {
        let paid = blood.min(cost);
        blood -= paid;
        burned_blood += paid;
        short |= paid < cost;
    }
    let mut wounded = in_torpor || short;
    let mut burned = false;
    for _ in 0..d.aggravated {
        if !wounded {
            wounded = true;
        } else if blood > 0 {
            blood -= 1;
            burned_blood += 1;
        } else {
            burned = true;
            break;
        }
    }
    Resolved {
        blood_burned: burned_blood,
        wounded: wounded && !in_torpor,
        burned,
    }
}

/// Allies/retainers treat aggravated damage as normal (1 life/point, burn
/// at 0, never wounded; rulebook "Damage Resolution", adv. 5.3.3).
pub(crate) fn resolve_life_damage(life: u8, d: Damage) -> Resolved {
    let lost = life.min(d.total());
    Resolved {
        blood_burned: lost,
        wounded: false,
        burned: life == lost,
    }
}

pub(super) fn init_side(
    st: &crate::state::GameState,
    action: Option<&crate::actions::ActionCtx>,
    s: &mut Side,
    opponent: MinionId,
    first_round: bool,
) {
    // Persisting through the combat just ended: its torpor due now,
    // the protection gone (LSJ 20030214).
    s.sent_to_torpor = st.minions[s.minion.index()].torpor_after_combat;
    s.mandatory_press = st
        .printed_mod(
            s.minion,
            crate::cards::Stat::MandatoryContinuePress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    s.combat_maneuvers += st.clan_combat_maneuvers(s.minion);
    s.combat_presses += st.combat_presses_of(s.minion, opponent);
    s.combat_continue_presses += st.continue_presses_vs(opponent);
    s.environmental_close += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::EnvironmentalClose,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    s.combat_prevents += action.map_or(0, |a| {
        a.combat_prevents
            .iter()
            .filter(|&&(m, _)| m == s.minion)
            .map(|&(_, n)| n)
            .sum()
    });
    s.no_combat_ends_combat = action.is_some_and(|a| a.no_combat_ends.contains(&s.minion));
    if !first_round {
        return;
    }
    s.presses += st
        .printed_mod(
            s.minion,
            crate::cards::Stat::FirstRoundPress,
            crate::state::PrintedCtx::default(),
        )
        .max(0) as u8;
    (s.round_maneuver, s.round_maneuver_or_press) = first_round_vs(st, s.minion, opponent);
}

pub(super) fn first_round_vs(
    st: &crate::state::GameState,
    m: MinionId,
    opponent: MinionId,
) -> (u8, u8) {
    let vs = |stat| {
        let ctx = crate::state::PrintedCtx {
            opponent: Some(opponent),
            ..Default::default()
        };
        st.printed_mod(m, stat, ctx).max(0) as u8
    };
    (
        vs(crate::cards::Stat::FirstRoundManeuver),
        vs(crate::cards::Stat::FirstRoundManeuverOrPress),
    )
}

impl CombatCtx {
    pub(super) fn begin_pair(&mut self, st: &GameState) {
        if self.step != Step::BeforeStrikes {
            self.pair += 1;
        }
        self.strike_undo = [None, None];
        self.others_prevented = false;
        self.strike_order_swapped = false;
        self.normal_pass_pending = false;
        self.pair_evades = [false; 2];
        self.drain_first = None;
        self.resolved_strikes = None;
        // "Cannot strike" this round: no strike is chosen, in any pair
        // (additional strikes are still gained, uselessly: LSJ 19970814-2).
        let barred = self.no_strikes_round == Some(self.round);
        let round = self.round;
        let normal = self.pair == 0;
        let faith = [0, 1]
            .map(|i| st.cannot_strike_against(self.sides[i].minion, self.sides[1 - i].minion));
        for (s, faith) in self.sides.iter_mut().zip(faith) {
            if normal {
                s.second_strike = None;
            }
            s.set_strike(None);
            s.hand_only_pair = false;
            s.strike_aggravated_as_normal = false;
            s.pair_strength = 0;
            let initial = self.pair == 0 && s.no_initial_strike_round == Some(round);
            if barred
                || faith
                || initial
                || s.frozen_round == Some(round)
                || s.no_strike_round == Some(round)
            {
                // The pair's additional strike is spent, unused.
                if self.pair > 0 {
                    s.additional = s.additional.saturating_sub(1);
                    s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
                    s.additional_strength = 0;
                }
                s.chosen = true;
            } else if self.pair == 0 {
                s.chosen = false;
            } else if s.additional > 0 && !s.no_additional(st) {
                s.additional -= 1;
                s.pair_strength = std::mem::take(&mut s.additional_strength);
                s.chosen = false;
                s.hand_only_pair = s.hand_only_strikes > 0;
                s.hand_only_strikes = s.hand_only_strikes.saturating_sub(1);
            } else {
                s.chosen = true;
            }
        }
        self.fresh_window(Step::ChooseStrike(0));
    }

    /// Temporarily hide hardened normal damage from non-equipment/strike
    /// prevention, preserving gun points separately.
    pub(crate) fn shelve_hardened(&mut self) -> [u8; 2] {
        let mut out = [0; 2];
        for (s, o) in self.sides.iter_mut().zip(&mut out) {
            let free = s.pending.normal.saturating_sub(s.pending.gun);
            s.pending.hardened = s.pending.hardened.min(free);
            *o = s.pending.hardened;
            s.pending.normal -= *o;
        }
        out
    }

    pub(crate) fn unshelve_hardened(&mut self, shelved: [u8; 2]) {
        for (s, n) in self.sides.iter_mut().zip(shelved) {
            s.pending.normal += n;
        }
    }

    /// Pending damage on side `i` eligible for general prevention.
    pub(crate) fn preventable(&self, i: usize) -> u8 {
        let s = &self.sides[i];
        s.pending.total() - s.pending.hardened.min(s.pending.normal)
    }

    /// A prevention of `n` (aggravated allowed) on side `i`: a partial
    /// cover of mixed damage is the preventer's allocation (spec §4.5.2).
    pub(super) fn prevent(&mut self, i: usize, n: u8) {
        let (by, back) = (self.sides[i].seat, Some(i));
        self.prevent_by(i, n, by, back);
    }

    pub(super) fn prevent_by(&mut self, i: usize, n: u8, by: SeatId, back: Option<usize>) {
        let d = self.sides[i].pending.damage;
        if d.normal > 0 && d.aggravated > 0 && n < d.total() {
            self.step = Step::Allocate {
                side: i,
                n,
                by,
                back,
                with: self.sides[i].preventing_with,
            };
        } else {
            let before = self.sides[i].pending.damage;
            self.sides[i].pending.prevent(n, true);
            self.settle_source(i, before, false, by, back);
        }
    }

    /// Attribute prevented points to strike damage or ask `AllocateSource` if
    /// ambiguous (`non_gun` excludes gun points; spec §4.5.2).
    pub(super) fn settle_source(
        &mut self,
        i: usize,
        before: Damage,
        non_gun: bool,
        by: SeatId,
        back: Option<usize>,
    ) -> bool {
        let now = self.sides[i].pending.damage;
        let sd = self.sides[i].pending.strike;
        let (pa, pn) = (
            before.aggravated - now.aggravated,
            before.normal - now.normal,
        );
        let sa = sd.aggravated.min(before.aggravated);
        let sn = sd.normal.min(before.normal);
        let (oa, on) = (before.aggravated - sa, before.normal - sn);
        let sn_open = if non_gun { sn - sd.gun.min(sn) } else { sn };
        let sa_open = if non_gun {
            sa - sd.gun_aggravated.min(sa)
        } else {
            sa
        };
        let (lo_a, hi_a) = (pa.saturating_sub(oa), pa.min(sa_open));
        let (lo_n, hi_n) = (pn.saturating_sub(on), pn.min(sn_open));
        if lo_a == hi_a && lo_n == hi_n {
            self.sides[i].strike_prevented(lo_a, lo_n);
            return false;
        }
        self.step = Step::AllocateSource {
            side: i,
            lo_a,
            hi_a,
            lo_n,
            hi_n,
            by,
            back,
            with: self.sides[i].preventing_with,
        };
        true
    }

    pub(super) fn maneuver(&mut self, i: usize) {
        self.maneuver_undo = Some((i, self.last_maneuver, self.sides[i].presses));
        let o = &self.sides[1 - i];
        let used = if o.maneuver_cancel_round == Some(self.round) {
            o.maneuver_cancels_used
        } else {
            0
        };
        self.maneuver_cancel_due = o.cancels_maneuvers > used;
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = Some(i);
    }

    /// The last maneuver canceled: the range and the maneuvering turn as
    /// before it, a press its play banked gone (ANK 20230114); a strike it
    /// committed stays (LSJ 20050228-3, ANK 20230111).
    pub(crate) fn cancel_maneuver(&mut self) {
        let Some((i, last, presses)) = self.maneuver_undo.take() else {
            return;
        };
        self.range = match self.range {
            Range::Close => Range::Long,
            Range::Long => Range::Close,
        };
        self.last_maneuver = last;
        while self.sides[i].presses > presses {
            self.sides[i].spend(Bank::Presses, None);
        }
        let o = &mut self.sides[1 - i];
        if o.maneuver_cancel_round != Some(self.round) {
            o.maneuver_cancel_round = Some(self.round);
            o.maneuver_cancels_used = 0;
        }
        o.maneuver_cancels_used += 1;
    }

    pub(super) fn press(&mut self, i: usize) {
        self.press_continue = !self.press_continue;
        self.last_press = Some(i);
        if self.press_continue {
            self.press_toll = Some(i);
        }
    }
}
