//! Moments a card from hand may answer before they happen (docs/engine.md
//! §6.17).

use crate::cards::{Target, Window};
use crate::decision::{Choice, DecisionRequest, WindowLabel};
use crate::game::Engine;
use crate::ids::{MinionId, SeatId};
use crate::state::CardId;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum ControlTerm {
    UntilEndOfTurn,
    UntilNextTurn,
    UntilUnlock,
    /// Permanent; an ongoing combat ends first.
    ForGood,
    UntilMinionPhaseEnd,
    /// Back as the next action ends, any minion's, else at end of turn
    /// (rules-qa 124.218).
    UntilNextActionEnd,
    /// Permanent, moved ready out of torpor (not a rescue).
    ForGoodToReady,
    UntilGiversUnlock,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct ControlChange {
    pub minion: MinionId,
    pub from: SeatId,
    pub to: SeatId,
    pub term: ControlTerm,
    /// `from` is resolving a response card; its decisions run first.
    pub playing: bool,
    pub stopped: bool,
}

/// Response polling state (`order[next]` decides; `playing` while a
/// card resolves; `saved` if stopped/replaced).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Ask {
    pub order: Vec<SeatId>,
    pub next: usize,
    pub playing: bool,
    pub saved: bool,
}

/// A queued wait: `queue[0]` asked, the others in turn after it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Answers<T> {
    pub queue: Vec<T>,
    pub ask: Ask,
}

/// Passed blood hunt about to burn `minion` (one resolves at a time).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct HuntBurn {
    pub minion: MinionId,
    pub ask: Ask,
}

/// Allies about to burn in combat, beside the minion burning each.
pub type CombatBurnWait = Answers<(MinionId, Option<MinionId>)>;

/// Continuation after a `BurnWait` vampire burn is not replaced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum BurnThen {
    Burn,
    DiablerieAction {
        diablerist: MinionId,
    },
    TorporBlock {
        blocker: MinionId,
    },
    /// Combat diablerie (`amaranth`: victim returns to torpor if saved).
    CombatDiablerie {
        diablerist: MinionId,
        amaranth: bool,
    },
    /// Sacrifice burn of `minion` by `taker` for `seat`.
    Sacrifice {
        taker: MinionId,
        seat: SeatId,
    },
    /// Retainer card on the waiting minion burns.
    Retainer(CardId),
    /// Uncontested-rule burn: even if saved to torpor, still burns since
    /// it cannot be contested (LSJ 19990719; RTR 19991001).
    Uncontested,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Burning {
    Minion(MinionId),
    Retainer(CardId),
}

/// Burns (not blood hunts, LSJ 20070417) waiting on controller/table
/// replacements before the burn or diablerie steps (advanced rules
/// §3.7.8), skipped if a standing replacement applies (spec §5.4.3).
pub type BurnWait = Answers<(MinionId, BurnThen)>;

/// Vampires provisionally in torpor while others may replace/cancel it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct TorporWait {
    pub answers: Answers<MinionId>,
    /// Sent during combat: asked as combat ends (RTR 19950509-2).
    pub in_combat: bool,
    /// Combat's end waits on this queue.
    pub ending: bool,
    /// Declined torpors; they land together once the queue drains
    /// (LSJ 20090208-2).
    pub declined: Vec<MinionId>,
}

/// Wait queues settled and asked in this order (docs/engine.md §6.17).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wait {
    Hunt,
    CombatBurn,
    Torpor,
    Burn,
}

impl Wait {
    const ALL: [Wait; 4] = [Wait::Hunt, Wait::CombatBurn, Wait::Torpor, Wait::Burn];

    /// Response windows (`BloodHuntWouldBurn` opens no replacement window,
    /// advanced rules §5.4.4; LSJ 20070417).
    fn windows(self) -> &'static [Window] {
        match self {
            Wait::Hunt => &[Window::BloodHuntWouldBurn],
            Wait::CombatBurn => &[Window::AllyWouldBurnInCombat],
            Wait::Torpor => &[Window::GoingToTorpor],
            Wait::Burn => &[Window::VampireWouldBurn, Window::MinionWouldBurn],
        }
    }
}

impl Engine {
    /// Queue a control change of `m` to `to` for `term`, waiting if `m`'s
    /// controller can stop it (LSJ 20040518).
    pub(crate) fn take_control(&mut self, m: MinionId, to: SeatId, term: ControlTerm) {
        if self.state.control_change.is_some() {
            self.state.control_queue.push((m, to, term));
            return;
        }
        let from = self.state.minions[m.index()].owner;
        if from == to {
            return;
        }
        let instead = self.state.borne(m).find_map(|l| match l.modifier {
            crate::cards::Modifier::StealReplacedByBurn(n) => Some(n),
            _ => None,
        });
        if let Some(n) = instead.filter(|_| self.state.stealing_action(to).is_some()) {
            self.steal_burns_instead(m, to, n);
            return;
        }
        self.state.control_change = Some(ControlChange {
            minion: m,
            from,
            to,
            term,
            playing: false,
            stopped: false,
        });
        // An action card's effect, the action out of `Engine::action`: its
        // reactions read once it is back (`settle_control_change`).
        let later = self.action.is_none()
            && self.state.acting.is_some()
            && self.holds_card_for(from, crate::cards::Window::ControlAboutToChange);
        if !later && self.control_plays(from).is_empty() {
            self.state.control_change = None;
            self.change_control(m, to, term);
        }
    }

    /// Action by `to` stealing `m` burns it instead and deals `n`
    /// unpreventable damage to the acting minion (LSJ 20080205).
    pub(crate) fn steal_burns_instead(&mut self, m: MinionId, to: SeatId, n: u8) {
        let acting = self.state.stealing_action(to);
        if self.state.minions[m.index()].present() {
            self.burn_minion(m);
        }
        if let Some(a) = acting.filter(|a| self.state.minions[a.index()].present()) {
            self.damage_out_of_combat(a, n, false);
        }
    }

    /// Next queued change; drops changes whose minion left play.
    fn next_control_change(&mut self) {
        while self.state.control_change.is_none() && !self.state.control_queue.is_empty() {
            let (m, to, term) = self.state.control_queue.remove(0);
            if self.state.minions[m.index()].present() {
                self.take_control(m, to, term);
            }
        }
    }

    fn change_control(&mut self, m: MinionId, to: SeatId, term: ControlTerm) {
        // Stored cards go with the minion, still owned by original owner.
        let from = self.state.minions[m.index()].owner;
        let st = &mut self.state;
        for copy in st.minions[m.index()].stored.0.copies().to_vec() {
            if copy != crate::copies::CopyId::NONE && !st.foreign.iter().any(|(c, _)| c.0 == copy) {
                st.foreign.push((crate::copies::Untracked(copy), from));
            }
        }
        match term {
            ControlTerm::ForGood => self.take_for_good_now(m, to),
            ControlTerm::ForGoodToReady => {
                self.take_for_good_now(m, to);
                let v = &self.state.minions[m.index()];
                if v.in_play && v.in_torpor && v.owner == to {
                    self.leave_torpor(m);
                }
            }
            _ => {
                self.take_control_now(m, to);
                let until = match term {
                    ControlTerm::UntilNextTurn => crate::state::TempUntil::EndOfTurn(1),
                    ControlTerm::UntilUnlock => crate::state::TempUntil::Unlock,
                    ControlTerm::UntilGiversUnlock => crate::state::TempUntil::GiversUnlock,
                    ControlTerm::UntilMinionPhaseEnd => crate::state::TempUntil::MinionPhaseEnd,
                    // Taken during an action: that one is not the next.
                    ControlTerm::UntilNextActionEnd => {
                        crate::state::TempUntil::ActionEnd(if self.state.acting.is_some() {
                            2
                        } else {
                            1
                        })
                    }
                    _ => crate::state::TempUntil::EndOfTurn(0),
                };
                if let Some(t) = self.state.minions[m.index()].temp.as_mut() {
                    t.until = until;
                }
            }
        }
    }

    fn control_plays(&self, seat: SeatId) -> Vec<Choice> {
        self.play_options(seat, &[Window::ControlAboutToChange], None)
    }

    /// Settle finished control-change response, then apply or drop it.
    fn settle_control_change(&mut self) {
        let Some(mut c) = self.state.control_change else {
            return;
        };
        if c.playing {
            if crate::ousting::in_flight(&self.flow, c.from) {
                return;
            }
            c.playing = false;
            self.state.control_change = Some(c);
        }
        let v = &self.state.minions[c.minion.index()];
        if c.stopped || !v.present() || v.owner != c.from {
            self.state.control_change = None;
        } else if self.control_plays(c.from).is_empty() {
            self.state.control_change = None;
            self.change_control(c.minion, c.to, c.term);
        }
        self.next_control_change();
    }

    fn control_request(&self) -> Option<DecisionRequest> {
        let c = self.state.control_change.filter(|c| !c.playing)?;
        let plays = self.control_plays(c.from);
        if plays.is_empty() {
            return None;
        }
        let mut options = vec![Choice::Pass];
        options.extend(plays);
        Some(DecisionRequest::new(
            c.from,
            WindowLabel::ResolutionChoice,
            options,
        ))
    }

    fn control_apply(&mut self, choice: &Choice) {
        let mut c = self.state.control_change.expect("a control change");
        match *choice {
            Choice::Pass => {
                self.state.control_change = None;
                self.change_control(c.minion, c.to, c.term);
                self.next_control_change();
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                c.playing = true;
                self.state.control_change = Some(c);
                let resume = self.flow.clone();
                self.announce_play(c.from, card, mode, actor, target, resume);
            }
            other => unreachable!("illegal control-change choice {other:?}"),
        }
    }

    fn ask(&self, w: Wait) -> Option<(MinionId, &Ask)> {
        let st = &self.state;
        match w {
            Wait::Hunt => st.hunt_burn.as_ref().map(|h| (h.minion, &h.ask)),
            Wait::CombatBurn => st
                .combat_burn_wait
                .0
                .as_ref()
                .and_then(|a| Some((a.queue.first()?.0, &a.ask))),
            Wait::Torpor => st
                .torpor_wait
                .0
                .as_ref()
                .and_then(|t| Some((*t.answers.queue.first()?, &t.answers.ask))),
            Wait::Burn => st
                .burn_wait
                .0
                .as_ref()
                .and_then(|a| Some((a.queue.first()?.0, &a.ask))),
        }
    }

    fn ask_mut(&mut self, w: Wait) -> Option<&mut Ask> {
        let st = &mut self.state;
        match w {
            Wait::Hunt => st.hunt_burn.as_mut().map(|h| &mut h.ask),
            Wait::CombatBurn => st.combat_burn_wait.0.as_mut().map(|a| &mut a.ask),
            Wait::Torpor => st.torpor_wait.0.as_mut().map(|t| &mut t.answers.ask),
            Wait::Burn => st.burn_wait.0.as_mut().map(|a| &mut a.ask),
        }
    }

    /// Eligible responders clockwise from active (torpor excludes
    /// controller; burn puts controller first).
    fn answer_order(&self, w: Wait, m: MinionId) -> Vec<SeatId> {
        let owner = self.state.minions[m.index()].owner;
        let living = |s: &SeatId| !self.state.seats[s.index()].ousted;
        match w {
            // Controller first, then other seats clockwise.
            Wait::Burn => std::iter::once(owner)
                .chain(
                    self.state
                        .clockwise_from(self.state.active)
                        .into_iter()
                        .filter(|&s| s != owner),
                )
                .filter(living)
                .collect(),
            Wait::Hunt | Wait::CombatBurn | Wait::Torpor => self
                .state
                .clockwise_from(self.state.active)
                .into_iter()
                .filter(|s| living(s) && (w != Wait::Torpor || *s != owner))
                .collect(),
        }
    }

    /// True if any wait or control change is pending (cards or abilities,
    /// LSJ 20081203-2).
    pub(crate) fn answer_pending(&self) -> bool {
        self.state.control_change.is_some() || Wait::ALL.into_iter().any(|w| self.ask(w).is_some())
    }

    /// True when asked now (combat torpors wait until combat ends/leaves).
    fn answer_asked(&self, w: Wait) -> bool {
        match w {
            Wait::Torpor => self
                .state
                .torpor_wait
                .0
                .as_ref()
                .is_some_and(|t| !t.in_combat || t.ending || self.combat.is_none()),
            _ => self.ask(w).is_some(),
        }
    }

    fn wait_windows(&self, w: Wait) -> &'static [Window] {
        // Diablerie burn: controller's replacement cards only.
        match self.state.burn_wait.0.as_ref().map(|a| a.queue[0].1) {
            Some(BurnThen::Burn | BurnThen::Sacrifice { .. }) | None => w.windows(),
            Some(BurnThen::Retainer(_)) if w == Wait::Burn => &w.windows()[1..],
            Some(_) if w == Wait::Burn => &w.windows()[..1],
            Some(_) => w.windows(),
        }
    }

    pub(crate) fn active_wait_windows(&self, seat: SeatId) -> Option<&'static [Window]> {
        Wait::ALL.into_iter().find_map(|w| {
            self.answer_asked(w)
                .then(|| self.ask(w))
                .flatten()
                .filter(|(_, a)| !a.playing && a.order.get(a.next) == Some(&seat))
                .map(|_| self.wait_windows(w))
        })
    }

    /// Legal answers on `w`'s minion (blood hunts also allow abilities).
    fn answer_plays(&self, w: Wait, seat: SeatId) -> Vec<Choice> {
        let Some((m, _)) = self.ask(w) else {
            return Vec::new();
        };
        let windows = self.wait_windows(w);
        let mut options = self.play_options(seat, windows, None);
        match w {
            Wait::CombatBurn | Wait::Torpor => options.retain(
                |o| matches!(o, Choice::Play { target, .. } if *target == Target::Minion(m)),
            ),
            Wait::Hunt => options.extend(self.ability_options(seat, Window::BloodHuntWouldBurn)),
            Wait::Burn => {}
        }
        options
    }

    fn answerable(&self, w: Wait) -> bool {
        self.ask(w)
            .is_some_and(|(_, a)| a.order.iter().any(|&s| !self.answer_plays(w, s).is_empty()))
    }

    fn answer_next(&mut self, w: Wait) -> Option<SeatId> {
        loop {
            let (_, a) = self.ask(w)?;
            let s = *a.order.get(a.next)?;
            if !self.answer_plays(w, s).is_empty() {
                return Some(s);
            }
            self.ask_mut(w).expect("a wait").next += 1;
        }
    }

    /// Settle control changes then each wait queue, calling `answered` once
    /// saved or all declined.
    pub(crate) fn settle_answers(&mut self) {
        self.settle_control_change();
        for w in Wait::ALL {
            self.settle_answer(w);
        }
    }

    fn settle_answer(&mut self, w: Wait) {
        loop {
            if !self.answer_asked(w) {
                return;
            }
            let a = self.ask_mut(w).expect("a wait");
            if a.playing {
                let s = a.order[a.next];
                if crate::ousting::in_flight(&self.flow, s) {
                    return;
                }
                let a = self.ask_mut(w).expect("a wait");
                a.playing = false;
                a.next += 1;
            }
            let saved = self.ask(w).expect("a wait").1.saved;
            if !saved && self.answer_next(w).is_some() {
                return;
            }
            if self.answered(w) {
                return;
            }
        }
    }

    pub(crate) fn answer_request(&self) -> Option<DecisionRequest> {
        self.control_request()
            .or_else(|| Wait::ALL.into_iter().find_map(|w| self.wait_request(w)))
    }

    fn wait_request(&self, w: Wait) -> Option<DecisionRequest> {
        if !self.answer_asked(w) {
            return None;
        }
        let (_, a) = self.ask(w).filter(|(_, a)| !a.playing)?;
        let s = *a.order.get(a.next)?;
        let plays = self.answer_plays(w, s);
        if plays.is_empty() {
            return None;
        }
        let mut options = vec![Choice::Pass];
        options.extend(plays);
        Some(DecisionRequest::new(
            s,
            WindowLabel::ResolutionChoice,
            options,
        ))
    }

    pub(crate) fn answer_apply(&mut self, choice: &Choice) -> bool {
        if self.control_request().is_some() {
            self.control_apply(choice);
            return true;
        }
        let Some(w) = Wait::ALL
            .into_iter()
            .find(|&w| self.wait_request(w).is_some())
        else {
            return false;
        };
        let a = self.ask_mut(w).expect("a wait");
        let s = a.order[a.next];
        match *choice {
            Choice::Pass => {
                a.next += 1;
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                a.playing = true;
                let resume = self.flow.clone();
                self.announce_play(s, card, mode, actor, target, resume);
            }
            // Abilities resolve immediately (no terms window).
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                a.next += 1;
                let resume = self.flow.clone();
                self.use_ability(s, source, ability, actor, target, resume);
            }
            other => unreachable!("illegal {w:?} choice {other:?}"),
        }
        true
    }

    /// Target of the resolving burn replacement, marked saved.
    pub(crate) fn save_burning(&mut self) -> Option<Burning> {
        let (m, a) = self.ask(Wait::Burn)?;
        if !a.playing {
            return None;
        }
        let retainer = match self.state.burn_wait.0.as_ref().map(|a| a.queue[0].1) {
            Some(BurnThen::Retainer(c)) => Some(c),
            _ => None,
        };
        self.ask_mut(Wait::Burn).expect("a wait").saved = true;
        Some(retainer.map_or(Burning::Minion(m), Burning::Retainer))
    }

    /// Mark `w` saved if a replacement targeted its minion.
    pub(crate) fn save_answer(&mut self, w: Wait, target: Target) -> bool {
        if self.ask(w).is_none_or(|(m, _)| Target::Minion(m) != target) {
            return false;
        }
        self.ask_mut(w).expect("a wait").saved = true;
        true
    }

    /// Handle an answered wait; true stops settling (deferred combat end).
    fn answered(&mut self, w: Wait) -> bool {
        match w {
            Wait::Hunt => {
                let h = self.state.hunt_burn.take().expect("hunt burn");
                if !h.ask.saved {
                    self.hunt_burn_now(h.minion);
                }
                self.end_blood_hunt();
                false
            }
            Wait::CombatBurn => {
                let mut a = self.state.combat_burn_wait.0.take().expect("burn wait");
                let (m, by) = a.queue.remove(0);
                if !a.ask.saved && self.state.minions[m.index()].present() {
                    self.lost_together(|e| {
                        if let Some(by) = by {
                            e.burned_by(by, m);
                        }
                        e.burn_minion(m);
                    });
                }
                if let Some(&(n, _)) = a.queue.first() {
                    a.ask = self.fresh_ask(w, n);
                    self.state.combat_burn_wait.0 = Some(a);
                }
                false
            }
            Wait::Torpor => self.torpor_answered(),
            Wait::Burn => {
                let mut a = self.state.burn_wait.0.take().expect("burn wait");
                let saved = a.ask.saved;
                let (m, then) = a.queue.remove(0);
                if let Some(&(n, _)) = a.queue.first() {
                    a.ask = self.fresh_ask(w, n);
                    self.state.burn_wait.0 = Some(a);
                }
                if let BurnThen::Retainer(c) = then {
                    if !saved && self.state.cards[c.index()].in_play {
                        self.burn_card_in_play_now(c);
                    }
                } else if !saved && self.state.minions[m.index()].present() {
                    self.burn_goes_on(m, then);
                } else {
                    self.burn_saved(m, then);
                }
                false
            }
        }
    }

    fn fresh_ask(&self, w: Wait, m: MinionId) -> Ask {
        Ask {
            order: self.answer_order(w, m),
            ..Ask::default()
        }
    }

    /// Defer a passed blood hunt on `m` if a seat can cancel; true if waiting.
    pub(crate) fn defer_hunt_burn(&mut self, m: MinionId) -> bool {
        // Include hunted vampire's seat (can cancel via ability, LSJ
        // 20081203-2).
        self.state.hunt_burn = Some(HuntBurn {
            minion: m,
            ask: self.fresh_ask(Wait::Hunt, m),
        });
        if self.answer_next(Wait::Hunt).is_some() {
            return true;
        }
        self.state.hunt_burn = None;
        false
    }

    /// Hold allies burning in combat damage if a seat can respond;
    /// end-of-combat burns never enter this window (LSJ 20070507).
    pub(crate) fn defer_combat_burns(&mut self, burned: Vec<MinionId>) -> Vec<MinionId> {
        let held = (0..self.state.seats.len()).any(|i| {
            !self.state.seats[i].ousted
                && self.holds_card_for(SeatId(i as u8), Window::AllyWouldBurnInCombat)
        });
        if !held {
            return burned;
        }
        let mut rest = Vec::new();
        for m in burned {
            if !self.state.minions[m.index()].is_ally() || !self.combat_burn_savable(m) {
                rest.push(m);
                continue;
            }
            let by = self.combat.as_ref().and_then(|c| c.opponent_of(m));
            match self.state.combat_burn_wait.0.as_mut() {
                Some(a) => a.queue.push((m, by)),
                None => {
                    self.state.combat_burn_wait.0 = Some(Answers {
                        queue: vec![(m, by)],
                        ask: self.fresh_ask(Wait::CombatBurn, m),
                    })
                }
            }
        }
        rest
    }

    /// Defer `m`'s combat burn if a seat can respond (pauses current wait).
    fn combat_burn_savable(&mut self, m: MinionId) -> bool {
        let alone = Answers {
            queue: vec![(m, None)],
            ask: self.fresh_ask(Wait::CombatBurn, m),
        };
        let before = self.state.combat_burn_wait.0.replace(alone);
        let any = self.answerable(Wait::CombatBurn);
        self.state.combat_burn_wait.0 = before;
        any
    }

    /// Provisionally move ready vampires to torpor if others can respond.
    pub(crate) fn defer_torpor(&mut self, ms: &[MinionId]) -> Vec<MinionId> {
        let mut rest = Vec::new();
        for &m in ms {
            let v = &self.state.minions[m.index()];
            let owner = v.owner;
            let held = v.is_vampire()
                && v.ready()
                && self.state.seats.iter().enumerate().any(|(i, s)| {
                    i != owner.index()
                        && !s.ousted
                        && self.holds_card_for(SeatId(i as u8), Window::GoingToTorpor)
                });
            if !held || !self.torpor_savable(m) {
                rest.push(m);
                continue;
            }
            self.state.minions[m.index()].in_torpor = true;
            let in_combat = self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(m).is_some());
            match self.state.torpor_wait.0.as_mut() {
                Some(t) => t.answers.queue.push(m),
                None => {
                    self.state.torpor_wait.0 = Some(TorporWait {
                        answers: Answers {
                            queue: vec![m],
                            ask: self.fresh_ask(Wait::Torpor, m),
                        },
                        in_combat,
                        ending: false,
                        declined: Vec::new(),
                    })
                }
            }
        }
        rest
    }

    /// Defer `m`'s torpor if others can respond (pauses current wait).
    fn torpor_savable(&mut self, m: MinionId) -> bool {
        let alone = TorporWait {
            answers: Answers {
                queue: vec![m],
                ask: self.fresh_ask(Wait::Torpor, m),
            },
            in_combat: false,
            ending: false,
            declined: Vec::new(),
        };
        let before = self.state.torpor_wait.0.replace(alone);
        self.state.minions[m.index()].in_torpor = true;
        let any = self.answerable(Wait::Torpor);
        self.state.minions[m.index()].in_torpor = false;
        self.state.torpor_wait.0 = before;
        any
    }

    /// True if combat's end is waiting on pending torpors.
    pub(crate) fn torpor_holds_combat_end(&mut self) -> bool {
        match self.state.torpor_wait.0.as_mut() {
            Some(t) if t.in_combat && !t.ending => {
                t.ending = true;
                true
            }
            _ => false,
        }
    }

    /// Advance torpor queue; once empty, land declined torpors and finish
    /// deferred combat end (true if it ran).
    fn torpor_answered(&mut self) -> bool {
        let mut t = self.state.torpor_wait.0.take().expect("torpor wait");
        let m = t.answers.queue.remove(0);
        let ending = t.ending;
        if !t.answers.ask.saved {
            t.declined.push(m);
        }
        if let Some(&n) = t.answers.queue.first() {
            t.answers.ask = self.fresh_ask(Wait::Torpor, n);
            self.state.torpor_wait.0 = Some(t);
        } else {
            let declined: Vec<MinionId> = t
                .declined
                .into_iter()
                .filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    v.present() && v.in_torpor
                })
                .collect();
            if !declined.is_empty() {
                for &m in &declined {
                    self.state.minions[m.index()].in_torpor = false;
                }
                self.torpor_now(&declined);
            }
        }
        if ending {
            match self.state.torpor_wait.0.as_mut() {
                Some(t) => t.ending = true,
                None => {
                    if self.combat.is_some() {
                        self.end_combat();
                    }
                    return true;
                }
            }
        }
        false
    }

    /// Defer `m`'s (or `BurnThen::Retainer`'s) burn if a replacement card
    /// is held, unless a standing replacement applies (`burn_replacements`,
    /// spec §5.4.3; spec §2.4.1); acting seat orders standing ones.
    pub(crate) fn ask_burn(&mut self, m: MinionId, then: BurnThen) -> bool {
        let v = &self.state.minions[m.index()];
        let seat = v.owner;
        let retainer = matches!(then, BurnThen::Retainer(_));
        let own = v.is_vampire()
            && !retainer
            && !self.state.seats[seat.index()].ousted
            && self.holds_card_for(seat, Window::VampireWouldBurn);
        let any = matches!(
            then,
            BurnThen::Burn
                | BurnThen::Sacrifice { .. }
                | BurnThen::Retainer(_)
                | BurnThen::Uncontested
        ) && (0..self.state.seats.len()).any(|i| {
            !self.state.seats[i].ousted
                && self.holds_card_for(SeatId(i as u8), Window::MinionWouldBurn)
        });
        if !v.present() || !own && !any || !retainer && !self.burn_replacements(m).is_empty() {
            return false;
        }
        let alone = Answers {
            queue: vec![(m, then)],
            ask: self.fresh_ask(Wait::Burn, m),
        };
        let before = self.state.burn_wait.0.replace(alone);
        let any = self.answerable(Wait::Burn);
        match before {
            Some(mut a) => {
                if any {
                    a.queue.push((m, then));
                }
                self.state.burn_wait.0 = Some(a);
            }
            None if !any => self.state.burn_wait.0 = None,
            None => {}
        }
        any
    }

    /// `Actor::HuntedVampire` for `seat` when answering its blood hunt.
    pub(crate) fn hunted_vampire(&self, seat: SeatId) -> Option<MinionId> {
        let (m, a) = self.ask(Wait::Hunt)?;
        let v = &self.state.minions[m.index()];
        (a.order.first() == Some(&seat) && v.present() && v.owner == seat).then_some(m)
    }

    /// `Actor::BurningVampire` for `seat` (`locked_ok` allows locked
    /// vampires).
    pub(crate) fn burning_vampire(&self, seat: SeatId, locked_ok: bool) -> Option<MinionId> {
        let (m, a) = self.ask(Wait::Burn)?;
        if a.order.first() != Some(&seat) {
            return None;
        }
        let v = &self.state.minions[m.index()];
        if !v.present() {
            return None;
        }
        if let Some(c) = &self.combat {
            return c.side_of_minion(m).map(|_| m);
        }
        // An action card's effects resolve with the action out of
        // `Engine::action`: its acting minion tells whose it is.
        let acting = self.state.acting?;
        let woken = self.action.as_ref().is_some_and(|a| a.woken.contains(&m));
        (self.state.minions[acting.index()].owner != seat && (!v.locked || woken || locked_ok))
            .then_some(m)
    }

    fn burn_goes_on(&mut self, m: MinionId, then: BurnThen) {
        match then {
            BurnThen::Burn | BurnThen::Uncontested => self.burn_minion_now(m),
            BurnThen::DiablerieAction { diablerist } => self.diablerie_action(diablerist, m),
            BurnThen::TorporBlock { blocker } => self.torpor_block_diablerie(blocker, m),
            BurnThen::CombatDiablerie {
                diablerist,
                amaranth,
            } => self.combat_diablerie(diablerist, m, amaranth),
            BurnThen::Sacrifice { taker, seat } => self.sacrifice(seat, taker, m),
            BurnThen::Retainer(c) => self.burn_card_in_play_now(c),
        }
    }

    /// Victim saved from burn/diablerie: diablerie fails
    /// (LSJ 20100228); combat diablerie sends a ready victim back to torpor.
    fn burn_saved(&mut self, m: MinionId, then: BurnThen) {
        match then {
            BurnThen::DiablerieAction { .. } | BurnThen::TorporBlock { .. } => {
                self.after_resolution()
            }
            BurnThen::CombatDiablerie { amaranth: true, .. } => {
                if let Some(c) = self.combat.as_mut() {
                    if let Some(i) = c
                        .side_of_minion(m)
                        .filter(|_| self.state.minions[m.index()].ready())
                    {
                        c.sides[i].sent_to_torpor = true;
                        c.back_to_torpor = true;
                    }
                }
            }
            BurnThen::Uncontested => {
                if self.state.minions[m.index()].in_play {
                    self.burn_minion_now(m);
                }
            }
            BurnThen::Burn
            | BurnThen::CombatDiablerie { .. }
            | BurnThen::Sacrifice { .. }
            | BurnThen::Retainer(_) => {}
        }
    }

    pub(crate) fn burning_diablerist(&self) -> Option<MinionId> {
        match self.state.burn_wait.0.as_ref()?.queue[0].1 {
            BurnThen::DiablerieAction { diablerist }
            | BurnThen::CombatDiablerie { diablerist, .. } => Some(diablerist),
            BurnThen::TorporBlock { blocker } => Some(blocker),
            BurnThen::Burn
            | BurnThen::Sacrifice { .. }
            | BurnThen::Retainer(_)
            | BurnThen::Uncontested => None,
        }
    }
}

impl Engine {
    /// Defer `blocker`'s block success if its controller holds a response.
    pub(crate) fn block_would_succeed(&mut self, blocker: MinionId) {
        let seat = self.state.minions[blocker.index()].owner;
        if self.holds_card_for(seat, Window::BlockWouldSucceed)
            && !self.block_moment_plays(seat).is_empty()
        {
            self.interrupts
                .push(crate::draws::Interrupt::BlockWouldSucceed { seat, blocker });
            self.flow = crate::game::Flow::Action;
        } else {
            self.blocked(blocker);
        }
    }

    pub(crate) fn block_moment_plays(&self, seat: SeatId) -> Vec<Choice> {
        self.play_options(seat, &[Window::BlockWouldSucceed], None)
    }

    /// Abort block attempt; action resolves unblocked with no further
    /// block attempts (RTR 20080808).
    pub(crate) fn void_block(&mut self) {
        if let Some(a) = self.action.as_mut() {
            if matches!(a.state, crate::actions::ActionState::Attempt(_)) {
                a.state = crate::actions::ActionState::Declined;
                a.fresh_window();
            }
        }
    }
}
