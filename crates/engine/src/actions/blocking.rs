//! The block loop (states A/B/C), reachability, block riders, and torpor
//! blocks.

use super::{ActionCtx, ActionState, Outcome, Rider};
use crate::cards::{self, Effect, Hook, Limit, Requirement, Scope, Stat, Window};
use crate::combat::Bank;
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::LIBRARY;
use crate::notes::Cause;
use crate::plays::HookAt;
use crate::state::{CardId, CardInPlay, TimedStat};
use crate::window::OrderedWindow;

impl Engine {
    /// Action sequencing order (rulebook "Sequencing"): actor, then directed
    /// target (or prey then predator if undirected), then clockwise.
    pub(crate) fn action_order(&self, seat: SeatId, directed: Option<SeatId>) -> Vec<SeatId> {
        let mut order = vec![seat];
        let next = match directed {
            Some(t) => vec![t],
            None => vec![self.state.prey(seat), self.state.predator(seat)],
        };
        for s in next.into_iter().chain(self.state.clockwise_from(seat)) {
            if !order.contains(&s) {
                order.push(s);
            }
        }
        order
    }

    /// Seats entitled to attempt a block (normal plus any-blocker overrides).
    fn eligible_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        let mut v = self.normal_blockers(a);
        if self.burn_blocking_clan(a).is_some() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat && !v.contains(&s) {
                    v.push(s);
                }
            }
        }
        if self.state.minions[a.acting.index()].is_vampire() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat
                    && !v.contains(&s)
                    && self.state.minions_of(s).any(|m| self.blocks_anyone(a, m))
                {
                    v.push(s);
                }
            }
        }
        if self.vampires_block_anywhere() {
            for i in 0..self.state.seats.len() {
                let s = SeatId(i as u8);
                if s != a.seat
                    && !v.contains(&s)
                    && self
                        .state
                        .minions_of(s)
                        .any(|m| self.state.minions[m.index()].is_vampire())
                {
                    v.push(s);
                }
            }
        }
        v
    }

    fn vampires_block_anywhere(&self) -> bool {
        self.state.layers.iter().any(|l| {
            l.scope == Scope::Action && l.modifier == cards::Modifier::VampiresBlockAnywhere
        })
    }

    /// Rulebook "Who May Attempt to Block": directed targets, or prey/predator.
    fn normal_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        match self.directed_target(a) {
            // All directed seats, clockwise from acting seat (PIB 20121031).
            Some(t) => {
                let at = a.directed_seats(&self.state);
                let mut v: Vec<SeatId> = self
                    .state
                    .clockwise_from(a.seat)
                    .into_iter()
                    .filter(|&s| s != t && at.contains(s))
                    .collect();
                v.insert(0, t);
                v
            }
            None => {
                let mut v = vec![self.state.prey(a.seat), self.state.predator(a.seat)];
                v.dedup();
                v.retain(|s| *s != a.seat);
                v
            }
        }
    }

    fn blocks_anyone(&self, a: &ActionCtx, m: MinionId) -> bool {
        let ctx = a.printed_ctx(&self.state, Some(a.acting));
        self.state
            .printed_mod(m, cards::Stat::BlocksAnyVampire, ctx)
            > 0
    }

    fn directed_target(&self, a: &ActionCtx) -> Option<SeatId> {
        a.directed_seat(&self.state)
    }

    fn block_candidates(&self, a: &ActionCtx, seat: SeatId) -> Vec<MinionId> {
        self.block_candidates_locked(a, seat, false)
            .into_iter()
            .filter(|&m| self.may_block_from(a, seat, m))
            .collect()
    }

    /// Whether `m` satisfies who-may-attempt-to-block (other restrictions
    /// still apply, RTR 20020501).
    fn may_block_from(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> bool {
        self.normal_blockers(a).contains(&seat)
            || self.state.minions[a.acting.index()].is_vampire() && self.blocks_anyone(a, m)
            || self.vampires_block_anywhere() && self.state.minions[m.index()].is_vampire()
            || self
                .burn_blocking_clan(a)
                .is_some_and(|c| self.state.minions[m.index()].clan() == Some(c))
    }

    /// Clan unlocked/woken vampires of which may block `a` (LSJ 20041022-2).
    fn burn_blocking_clan(&self, a: &ActionCtx) -> Option<&'static str> {
        let s = a.source.filter(|_| a.kind == ActionKind::BurnCard)?;
        cards::lookup(self.state.cards[s.card().index()].card)?
            .modes
            .iter()
            .flat_map(|md| md.effects)
            .find_map(|e| match e {
                Effect::ClanBlocksItsBurn(c) => Some(*c),
                _ => None,
            })
    }

    /// Whether a seat could strip stealth (`third_party_hidden` counts any
    /// third-party hidden hand card as a possible strip; DESIGN §4.3).
    fn stealth_strippable(
        &self,
        a: &ActionCtx,
        seat: SeatId,
        m: MinionId,
        third_party_hidden: bool,
    ) -> bool {
        let strips_stealth = |mode: &cards::ModeDef| {
            mode.effects.contains(&Effect::ReduceStealthToZero)
                || mode.windows.contains(&Window::ReactionDuringAction)
                    && mode.effects.iter().any(|e| {
                        matches!(
                            e,
                            Effect::ActionStealthMinus(_)
                                | Effect::ActingLasting(cards::Lasting::Stealth(..0), _)
                        )
                    })
        };
        static STRIPS: std::sync::OnceLock<Vec<u16>> = std::sync::OnceLock::new();
        let strips = STRIPS.get_or_init(|| {
            (0..LIBRARY.len() as u16)
                .filter(|&c| cards::lookup(c).is_some_and(|d| d.modes.iter().any(strips_stealth)))
                .collect()
        });
        let st = &self.state;
        let mut hyp = a.clone();
        hyp.state = ActionState::Attempt(m);
        hyp.blocker = Some(m);
        let playable = |s: SeatId, card: u16, from: Option<CardId>| {
            cards::lookup(card).is_some_and(|def| {
                def.modes.iter().enumerate().any(|(mi, mode)| {
                    if !strips_stealth(mode) {
                        return false;
                    }
                    let only_attempting =
                        mode.requires.contains(&cards::Requirement::ActorAttempting);
                    if only_attempting && s != seat {
                        return false;
                    }
                    self.reacting_candidates(s, mode)
                        .into_iter()
                        .flatten()
                        .any(|r| {
                            (!only_attempting || r == m)
                                && self.reaction_mode_playable(
                                    &hyp,
                                    s,
                                    card,
                                    from,
                                    mi,
                                    mode,
                                    Some(r),
                                    true,
                                )
                        })
                })
            })
        };
        let in_play = st.cards.iter().enumerate().any(|(ci, c)| {
            c.present()
                && c.host == Some(a.acting)
                && st.card_controller(CardId(ci as u32)) != a.seat
                && !st.seats[st.card_controller(CardId(ci as u32)).index()].ousted
                && cards::lookup(c.card).is_some_and(|d| {
                    d.abilities
                        .iter()
                        .any(|m| m.effects.contains(&Effect::ReduceStealthToZero))
                })
        });
        in_play
            || (0..st.seats.len()).map(|i| SeatId(i as u8)).any(|s| {
                let vhand = self.virtual_hand(s);
                s != a.seat
                    && !st.seats[s.index()].ousted
                    && if s == seat {
                        vhand.iter().any(|&(card, from)| playable(s, card, from))
                    } else if third_party_hidden {
                        let may_hold = vhand.iter().any(|&(_, f)| {
                            f.is_none_or(|loc| {
                                !crate::state::virtual_source(loc)
                                    || crate::state::minion_store_of(loc).is_some()
                            })
                        });
                        may_hold && strips.iter().any(|&card| playable(s, card, None))
                    } else {
                        vhand.iter().any(|&(card, from)| {
                            from.is_some_and(|loc| {
                                !crate::state::virtual_source(loc) && st.stored_face_up(loc)
                            }) && playable(s, card, from)
                        })
                    }
            })
    }

    /// Whether `m` may attempt to block ignoring lock; normal restrictions and
    /// tolls apply (ANK 20180623, LSJ 20010714-2; joint: ANK 20181122-2).
    pub(crate) fn can_attempt_block(&self, seat: SeatId, m: MinionId) -> bool {
        self.can_attempt_block_with(seat, m, false)
    }

    pub(super) fn attempt_locked_out(&self, a: &ActionCtx, blocker: MinionId) -> bool {
        let out = |m: MinionId| {
            let v = &self.state.minions[m.index()];
            !v.present()
                || v.locked
                    && !a.woken.contains(&m)
                    && a.locked_attempt != Some(m)
                    && !a.blocks_locked(&self.state, m)
        };
        out(blocker) || a.joint.is_some_and(out)
    }

    pub(super) fn attempt_barred(&self, a: &ActionCtx, blocker: MinionId) -> bool {
        let barred = |m: MinionId| self.blocker_barred(a, m) || a.barred_blockers.contains(&m);
        barred(blocker) || a.joint.is_some_and(barred)
    }

    pub(super) fn younger_blocker_toll_unpayable(&self, a: &ActionCtx, blocker: MinionId) -> bool {
        let n = a.younger_blocker_toll;
        let st = &self.state;
        let acting_seat = st.minions[a.acting.index()].owner;
        n > 0
            && st.minions[blocker.index()].is_vampire()
            && st.younger_by(blocker, a.acting, acting_seat)
            && st.minions[blocker.index()].blood < n
    }

    /// True while ongoing attempt `x` is not succeeding (stealth, block bar,
    /// lock-out, or unpayable resolution toll; Rulebook B.3, rules-qa 48.3).
    pub(crate) fn attempt_not_succeeding(&self, a: &ActionCtx, x: MinionId) -> bool {
        a.stealth(&self.state) > a.intercept_of(&self.state, x)
            || self.attempt_barred(a, x)
            || self.attempt_locked_out(a, x)
            || self.younger_blocker_toll_unpayable(a, x)
    }

    /// Whether `m` replaces `seat`'s ongoing non-succeeding attempt (Rulebook
    /// B.3, LSJ 20081202, rules-qa 48.3).
    pub(crate) fn changes_blocker(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> bool {
        matches!(a.state, ActionState::Attempt(x)
            if x != m
                && self.state.minions[x.index()].owner == seat
                && self.attempt_not_succeeding(a, x))
    }

    pub(super) fn begins_attempt(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> bool {
        a.state == ActionState::Open || self.changes_blocker(a, seat, m)
    }

    /// Like `can_attempt_block`; `locked` lets a locked minion attempt.
    pub(crate) fn can_attempt_block_with(&self, seat: SeatId, m: MinionId, locked: bool) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        let switching = self.changes_blocker(a, seat, m);
        match a.state {
            ActionState::Attempt(x) if !switching => x == m,
            ActionState::Open | ActionState::Attempt(_) => {
                !a.failed
                    && !a.ended_early
                    && self.eligible_blockers(a).contains(&seat)
                    && !a.declined.contains(&seat)
                    // Unlock-and-block requires unlocking unless `locked`.
                    && self.block_candidates_locked(a, seat, locked || !a.no_unlock).contains(&m)
                    && self.may_block_from(a, seat, m)
                    && self.block_toll(a, m).is_some()
            }
            _ => false,
        }
    }

    /// Whether `m` may attempt ignoring who-may-block restrictions; only from
    /// `Open` state (LSJ 20030227).
    pub(crate) fn can_attempt_block_anyone(&self, seat: SeatId, m: MinionId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        a.state == ActionState::Open
            && !a.failed
            && !a.ended_early
            && seat != a.seat
            && !a.declined.contains(&seat)
            && self.block_candidates_locked(a, seat, false).contains(&m)
            && self.block_toll(a, m).is_some()
    }

    /// Block attempt toll `(blood, library_cards)` if payable (empty library
    /// cannot pay card toll, ANK 20260317).
    pub(crate) fn block_toll(&self, a: &ActionCtx, m: MinionId) -> Option<(u8, u8)> {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let veil = a
            .veil_thins
            .iter()
            .filter(|&&d| !st.has_discipline(m, d))
            .count() as u8;
        // Printed block toll applies in torpor too (LSJ 20011022); an ally
        // paying its last life burns and fails (spec §1.7).
        let printed = st
            .printed_mod(
                m,
                cards::Stat::BlockToll,
                crate::state::PrintedCtx {
                    opponent: Some(a.acting),
                    ..Default::default()
                },
            )
            .max(0) as u8;
        let vampire_toll = if v.is_ally() { 0 } else { a.vampire_block_toll };
        let small = st.small_vampire_block_toll(a.acting, m);
        let clan: u8 = st
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                cards::Modifier::ClanBlockToll { clan, n }
                    if v.is_vampire() && v.clan() == Some(clan) =>
                {
                    Some(n)
                }
                _ => None,
            })
            .sum();
        let blood =
            veil + printed + a.block_toll_extra + a.block_toll_blood + vampire_toll + small + clan;
        if (veil > 0 || a.block_toll_blood > 0) && v.is_ally() || v.blood < blood {
            return None;
        }
        let wraith_or_zombie = st.minions[a.acting.index()]
            .kind
            .ally_card()
            .is_some_and(|c| {
                let labels = LIBRARY[c as usize].labels;
                labels.contains(&crate::library::Label::Wraith)
                    || labels.contains(&crate::library::Label::Zombie)
            });
        let parijat = wraith_or_zombie
            && (0..st.minions.len()).map(|i| MinionId(i as u32)).any(|p| {
                st.minions[p.index()].ready()
                    && st.printed_mod(
                        p,
                        cards::Stat::WraithZombieBlockToll,
                        crate::state::PrintedCtx::default(),
                    ) > 0
            });
        let cards = u8::from(parijat);
        if st.seats[v.owner.index()].library.len() < cards as usize {
            return None;
        }
        // `blockers_of_burn` burns available blood without barring attempt.
        let archon = if v.is_vampire() {
            st.blockers_of_burn(a.acting)
        } else {
            0
        };
        let small = st.small_blockers_of_burn(a.acting, m);
        Some((blood + archon + small, cards))
    }

    /// Pay `m`'s block toll (deferring library mill if `deferred`) and fire
    /// attempt riders.
    pub(crate) fn pay_block_toll(&mut self, m: MinionId, deferred: bool) {
        let a = self.action.as_ref().expect("action context");
        let (blood, cards) = self.block_toll(a, m).expect("an affordable toll");
        let owner = self.state.minions[m.index()].owner;
        self.state.burn_blood(m, blood);
        let locked = self.burn_to_attempt(m);
        let v = &mut self.state.minions[m.index()];
        // An ally paying its last life burns: its attempt fails
        // (spec §1.7).
        if (blood > 0 || locked) && v.is_ally() && v.blood == 0 {
            self.lifeless(m);
            if self.action.as_ref().map(|a| a.state) == Some(ActionState::Attempt(m)) {
                self.resign_attempt();
            }
            return;
        }
        if deferred {
            if cards > 0 {
                self.action
                    .as_mut()
                    .expect("action")
                    .library_toll
                    .push((owner, cards));
            }
        } else {
            self.burn_library_top(owner, cards);
        }
        // Attempt riders outlive the attempting minion.
        for r in self.printed_riders(m, Hook::HostAttemptsBlock, None) {
            for e in r.effects {
                match *e {
                    Effect::ActingNoModifiersRequiring(ds) => {
                        let a = self.action.as_mut().expect("action");
                        a.modifier_bars.extend_from_slice(ds);
                    }
                    Effect::ActingNoCombatCardsRequiring(ds) => {
                        let a = self.action.as_mut().expect("action");
                        a.combat_bars.extend_from_slice(ds);
                    }
                    other => unreachable!("not a block-attempt printed effect: {other:?}"),
                }
            }
        }
    }

    /// Burn attempt-lock blood/life up to available (LSJ 19970707); returns
    /// true if any burned.
    pub(crate) fn burn_to_attempt(&mut self, m: MinionId) -> bool {
        let mut burned = false;
        for (n, by, monsters) in self.state.attempt_burn(m) {
            let n = n.min(self.state.minions[m.index()].blood);
            if n == 0 || monsters && !self.state.is_monster(m) {
                continue;
            }
            self.caused(Cause::Effect(crate::notes::Source::Card(by)), |e| {
                e.state.burn_blood(m, n)
            });
            burned = true;
        }
        burned
    }

    /// Record short-attempt decline for `Engine::short_declines` diagnostics
    /// (pre-rules-qa 82.1 replay window).
    fn note_short_decline(&mut self, owner: SeatId) {
        if self.short_declines.is_none() {
            return;
        }
        let real = self.action.clone().expect("action context");
        let mut old = real.clone();
        old.state = ActionState::Open;
        old.declined.retain(|&s| s != owner);
        old.window = OrderedWindow::new(old.order.clone());
        let through = old
            .order
            .iter()
            .position(|&s| s == owner)
            .expect("the blocker's Methuselah in the order")
            + 1;
        self.action = Some(old);
        let mut asked = Vec::new();
        for _ in 0..through {
            if let Some(req) = self.action_request() {
                if req.options.len() > 1 {
                    asked.push(crate::game::Reasked {
                        seat: req.seat,
                        futile: self.futile_blocks(&req),
                    });
                }
            }
            self.action.as_mut().expect("action context").window.pass();
        }
        self.action = Some(real);
        if let Some(notes) = self.short_declines.as_mut() {
            notes.push(asked);
        }
    }

    /// Resign current attempt, returning to `Open` (LSJ 20031121-2).
    pub(crate) fn resign_attempt(&mut self) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Open;
        a.joint = None;
        a.fresh_window();
    }

    pub(crate) fn burn_library_top(&mut self, s: SeatId, n: u8) {
        for _ in 0..n {
            if let Some((c, copy)) = self.state.seats[s.index()].library.take_top() {
                self.state.seats[s.index()].to_ash(c, copy);
            }
        }
    }

    pub(crate) fn failed_block_burns(&self) -> Vec<CardId> {
        let st = &self.state;
        let Some(a) = self.action.as_ref() else {
            return Vec::new();
        };
        if !st.minions[a.acting.index()].is_vampire() {
            return Vec::new();
        }
        st.in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::BurnsWhenHostFailsToBlockVampire)
            .map(|l| l.source)
            .filter(|&c| {
                st.cards[c.index()].present()
                    && st.cards[c.index()]
                        .host
                        .is_some_and(|h| a.failed_attempts.iter().any(|&(m, _)| m == h))
            })
            .collect()
    }

    fn block_candidates_locked(
        &self,
        a: &ActionCtx,
        seat: SeatId,
        ignore_lock: bool,
    ) -> Vec<MinionId> {
        let st = &self.state;
        st.minions_of(seat)
            .chain(self.fury_tokens(a, seat))
            .filter(|m| {
                let v = &st.minions[m.index()];
                !v.in_torpor
                    && !v.incapacitated
                    && !v.is_expelled()
                    && (ignore_lock
                        || !v.locked
                        || a.woken.contains(m)
                        || a.aus_unlocked.contains(m)
                        || a.blocks_locked(st, *m))
                    && !a.barred_blockers.contains(m)
                    && st.tether_holds(*m)
                    && self.block_toll(a, *m).is_some()
                    && !self.blocker_barred(a, *m)
            })
            .collect()
    }

    /// Live block bars on `m`, checked at offer and after each action effect
    /// (mid-attempt bars fail the attempt; spec §3.3).
    pub(super) fn blocker_barred(&self, a: &ActionCtx, m: MinionId) -> bool {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let vampire_acting = !st.minions[a.acting.index()].is_ally();
        let only = st
            .only_subtype_blocks_undirected_hunts(a.acting)
            .filter(|_| a.is_hunt() && a.directed_seat(st).is_none());
        // `BlocksAsAlly` minions are barred only if barred as both vampire and
        // ally (LSJ 20050224-1).
        let as_ally =
            st.printed_mod(m, Stat::BlocksAsAlly, crate::state::PrintedCtx::default()) > 0;
        a.barred_seats.contains(&v.owner)
            || (vampire_acting && st.cannot_block_vampires(m))
            || st.shuns(m, a.acting)
            || st.cannot_block(m, a.acting, a.directed_seat(st).is_some())
            || (st.printed_mod(
                m,
                cards::Stat::CannotBlockUnlessAimedAt,
                crate::state::PrintedCtx::default(),
            ) > 0
                && !a.aims_at(st, m))
            || st.unblockable(a.acting, a.kind)
            || only.is_some_and(|l| !st.has_subtype(m, l))
            || a.unblockable
            || (self.status_barred(a, m, v.is_ally(), v.is_vampire())
                && (!as_ally || self.status_barred(a, m, true, false)))
    }

    fn status_barred(&self, a: &ActionCtx, m: MinionId, ally: bool, vampire: bool) -> bool {
        let st = &self.state;
        let no_allies = a.allies_cannot_block || st.allies_cannot_block(a.acting);
        let small = st
            .printed_mod(
                a.acting,
                cards::Stat::SmallVampiresCannotBlock,
                crate::state::PrintedCtx::default(),
            )
            .max(0);
        // Action bars read capacities from acting seat (LSJ 20090930).
        let acting_seat = st.minions[a.acting.index()].owner;
        let v = &st.minions[m.index()];
        (vampire && st.big_cannot_block(a.acting, m))
            || (vampire
                && st.bears(m, cards::Modifier::BearerBlocksAndReactsOnlyWhenTargeted)
                && !(a.directed_seat(st).is_some() && a.target_minions().any(|t| t == m)))
            || (no_allies && ally)
            || a.allies_block_only
                .is_some_and(|l| ally && !st.ally_of(m, &[l]))
            || (small > 0 && vampire && st.capacity_of(m).is_some_and(|c| (c as i32) <= small))
            || (a.vampires_cannot_block && !ally)
            || a.small_monsters_cannot_block.is_some_and(|(cap, pool)| {
                if vampire {
                    st.capacity_by(m, acting_seat).is_some_and(|c| c < cap)
                } else {
                    // Only fixed pool cost counts; blood-cost allies are not
                    // barred.
                    st.is_monster(m)
                        && v.kind.ally_card().is_some_and(|c| {
                            matches!(LIBRARY[c as usize].pool_cost,
                                crate::library::Cost::Fixed(n) if n < pool)
                        })
                }
            })
            || (vampire
                && !st.is_infernal(m)
                && st
                    .capacity_by(m, acting_seat)
                    .is_some_and(|c| c < a.small_non_infernal_cannot_block))
            || (a.titled_cannot_block && !ally && st.title_of(m) != crate::crypt::Title::None)
            || st.layers.iter().any(|l| {
                l.scope == Scope::Action
                    && (matches!(l.modifier, cards::Modifier::CannotBlockWithout(d)
                        if !st.has_discipline(m, d))
                        || (l.modifier == cards::Modifier::CannotBlockUntitled
                            && (ally || st.title_of(m) == crate::crypt::Title::None)))
            })
            || a.class_bars.iter().any(|&(allies, vampires)| {
                if ally {
                    match allies {
                        cards::AllyBar::None => false,
                        cards::AllyBar::All => true,
                        cards::AllyBar::NonMortal => !st.is_mortal(m),
                    }
                } else if vampire {
                    match vampires {
                        cards::VampireBar::None => false,
                        cards::VampireBar::YoungerThanActing => {
                            st.younger_by(m, a.acting, acting_seat)
                        }
                        cards::VampireBar::CapacityBelow(n) => {
                            st.capacity_by(m, acting_seat).is_some_and(|c| c < n)
                        }
                    }
                } else {
                    false
                }
            })
    }

    /// Out-of-play token blockers for directed actions (LSJ 20100210).
    fn fury_tokens(&self, a: &ActionCtx, seat: SeatId) -> Vec<MinionId> {
        let st = &self.state;
        if !a.directed_seats(st).contains(seat) {
            return Vec::new();
        }
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &st.minions[m.index()];
                matches!(v.kind, crate::state::MinionKind::Fury { id, .. }
                    if !v.in_play && st.cards[id.index()].present()
                        && st.card_controller(id) == seat)
            })
            .collect()
    }

    /// Whether `m` can plausibly reach action stealth, including speculative
    /// third-party hidden-hand stealth strips (pre-rules-qa 73.8 replay).
    pub fn block_can_reach(&self, seat: SeatId, m: MinionId) -> bool {
        self.action
            .as_ref()
            .is_none_or(|a| self.intercept_reachable(a, seat, m, true) >= a.stealth(&self.state))
    }

    /// Whether `m` can reach action stealth via own-hand or in-play cards and
    /// abilities only (no speculative third-party hidden-hand stealth strips).
    pub fn block_can_reach_known(&self, seat: SeatId, m: MinionId) -> bool {
        self.action
            .as_ref()
            .is_none_or(|a| self.intercept_reachable(a, seat, m, false) >= a.stealth(&self.state))
    }

    /// True if `req` offers only `Pass` and futile blocks (rules-qa 73.8).
    pub fn futile_blocks(&self, req: &DecisionRequest) -> bool {
        req.window == WindowLabel::ActionBlock
            && req.options.contains(&Choice::Pass)
            && req.options.iter().all(|o| match *o {
                Choice::Pass => true,
                Choice::DeclareBlock { minion } => !self.block_can_reach(req.seat, minion),
                _ => false,
            })
    }

    /// Whether `Pass` declines blocking for `seat` (rulebook A.3;
    /// spec §3.3).
    pub fn pass_declines_block(&self, seat: SeatId) -> bool {
        self.action.as_ref().is_some_and(|a| {
            a.state == ActionState::Open
                && !a.declined.contains(&seat)
                && self.eligible_blockers(a).contains(&seat)
        })
    }

    /// Whether it is `seat`'s turn to block in action order (for UI wake
    /// timing; owner 2026-10-17).
    pub fn block_moment(&self, seat: SeatId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        match a.state {
            ActionState::Attempt(x) if self.state.minions[x.index()].owner == seat => true,
            ActionState::Open | ActionState::Attempt(_) => {
                let eligible = self.eligible_blockers(a);
                eligible.contains(&seat)
                    && !a.declined.contains(&seat)
                    && a.order
                        .iter()
                        .take_while(|&&s| s != seat)
                        .all(|s| !eligible.contains(s) || a.declined.contains(s))
            }
            _ => false,
        }
    }

    /// Upper bound on intercept `m` could reach (rules-qa 73.8);
    /// `action_advance` enforces the exact closure check.
    fn intercept_reachable(
        &self,
        a: &ActionCtx,
        seat: SeatId,
        m: MinionId,
        third_party_hidden: bool,
    ) -> i32 {
        let st = &self.state;
        // Any stealth-stripping play makes any block reachable (spec §2.1.1).
        if self.stealth_strippable(a, seat, m, third_party_hidden) {
            return i32::MAX;
        }
        // Earlier intercept (rules-qa 6.6) and conditional bonuses count.
        let conditional: i32 = a
            .conditional
            .iter()
            .filter(|c| c.stat == cards::Stat::Intercept && c.to == m)
            .map(|c| c.n as i32)
            .sum();
        let base = a.host_intercept(st, m) + a.given_intercept(m) + conditional;
        let mut total = self.printed_intercept_reach(seat, m);
        // Granted and vampire-ability blood-for-intercept burns
        // (rules-qa 79.1).
        let blood = st.minions[m.index()].blood;
        let granted = a.burn_for_intercept.iter().filter(|&&x| x == m).count();
        let grantable = st.minions[m.index()].is_vampire()
            && st.minions.iter().enumerate().any(|(i, x)| {
                let v = MinionId(i as u32);
                x.present()
                    && !x.locked
                    && !st.seats[x.owner.index()].ousted
                    && cards::vampire_of(x).is_some_and(|d| {
                        d.abilities.iter().enumerate().any(|(ai, ab)| {
                            ab.effects.contains(&Effect::TargetBurnsBloodForIntercept)
                                && !a.abilities_used.contains(
                                    &cards::AbilitySource::Vampire(v).action_key(ai as u8),
                                )
                        })
                    })
            });
        total = total.saturating_add(
            (granted + usize::from(grantable) + usize::from(a.printed_burn_open(st, m)))
                .min(blood as usize)
                .min(u8::MAX as usize) as u8,
        );
        if a.pool_for_intercept.contains(&(m, seat)) && st.seats[seat.index()].pool > 0 {
            total = total.saturating_add(1);
        }
        let mut hyp = a.clone();
        hyp.state = ActionState::Attempt(m);
        hyp.blocker = Some(m);
        for (card, from) in self.virtual_hand(seat) {
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            let mut per_card = 0u8;
            for (mi, mode) in def.modes.iter().enumerate() {
                if !mode.windows.contains(&Window::ActionStealthIntercept) {
                    continue;
                }
                let has_attempting = mode
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::AttemptingIntercept(n) if *n > 0));
                let has_self = mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::AddIntercept(_)
                            | Effect::If {
                                then: Effect::AddIntercept(_),
                                ..
                            }
                            | Effect::JointAttemptBlock
                            | Effect::CircleIntercept { .. }
                    )
                });
                if !has_attempting && !has_self {
                    continue;
                }
                let actors: Vec<Option<MinionId>> = match mode.actor {
                    cards::Actor::Methuselah if has_attempting => vec![None],
                    cards::Actor::ReactingMinion | cards::Actor::ActingOrReactingMinion => {
                        let cands = self.reacting_candidates(seat, mode);
                        if has_attempting && !has_self {
                            cands
                        } else if cands.contains(&Some(m)) {
                            vec![Some(m)]
                        } else {
                            continue;
                        }
                    }
                    _ => continue,
                };
                for actor in actors {
                    if !self.reaction_mode_playable(&hyp, seat, card, from, mi, mode, actor, true) {
                        continue;
                    }
                    let best = mode
                        .effects
                        .iter()
                        .map(|e| match e {
                            Effect::AddIntercept(n) => *n,
                            Effect::If {
                                on,
                                requires,
                                then: Effect::AddIntercept(n),
                            } => {
                                let who = match on {
                                    cards::On::Acting => Some(hyp.acting),
                                    _ => actor,
                                };
                                if who.is_some_and(|w| hyp.condition_holds(st, seat, w, requires)) {
                                    *n
                                } else {
                                    0
                                }
                            }
                            Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                            Effect::JointAttemptBlock => st
                                .minions_of(seat)
                                .filter(|&o| {
                                    let v = &st.minions[o.index()];
                                    o != m
                                        && v.is_vampire()
                                        && v.ready()
                                        && !v.locked
                                        && st.sect_of(o).is_some()
                                        && st.sect_of(o) == st.sect_of(m)
                                        && self.can_attempt_block(seat, o)
                                })
                                .map(|o| a.own_intercept(st, o).clamp(0, u8::MAX as i32) as u8)
                                .max()
                                .unwrap_or(0),
                            Effect::CircleIntercept { .. } => {
                                st.minions_of(seat)
                                    .filter(|&o| {
                                        let v = &st.minions[o.index()];
                                        v.ready()
                                            && v.blood > 0
                                            && (o == m || st.same_circle_for_play(m, o))
                                    })
                                    .count() as u8
                            }
                            _ => 0,
                        })
                        .sum();
                    per_card = per_card.max(best);
                }
            }
            total = total.saturating_add(per_card);
            // Replaced intercept card could draw more intercept
            // (rules-qa 73.8), so non-empty library reaches any stealth;
            // stored cards are not replaced (LSJ 20081126).
            if per_card > 0 && from.is_none() && !st.seats[seat.index()].library.is_empty() {
                return i32::MAX;
            }
        }
        for (ci, c) in st.cards.iter().enumerate() {
            if !c.present() || c.host != Some(m) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            for (ai, ab) in def
                .abilities
                .iter()
                .enumerate()
                .filter(|(_, ab)| ab.windows.contains(&Window::ActionStealthIntercept))
            {
                if ab.limit == Some(Limit::PerAction)
                    && a.abilities_used.contains(
                        &cards::AbilitySource::Card(CardId(ci as u32)).action_key(ai as u8),
                    )
                {
                    continue;
                }
                if !ab.requires.iter().all(|&r| cards::holds_for_host(r, st, m)) {
                    continue;
                }
                for e in ab.effects {
                    match *e {
                        Effect::AddIntercept(n) => total = total.saturating_add(n),
                        Effect::AttemptingIntercept(n) if n > 0 => {
                            total = total.saturating_add(n as u8)
                        }
                        _ => {}
                    }
                }
            }
        }
        for (ci, c) in st.cards.iter().enumerate() {
            let Some(h) = c.host.filter(|&h| h != m) else {
                continue;
            };
            let v = &st.minions[h.index()];
            if !c.present() || v.owner != seat || !v.ready() || v.locked && !a.woken.contains(&h) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            for (ai, ab) in def.abilities.iter().enumerate() {
                let fits = ab.requires.iter().all(|r| match *r {
                    cards::Requirement::AttemptingAllyOf(labels) => st.ally_of(m, labels),
                    _ => true,
                });
                let used = ab.limit == Some(Limit::PerAction)
                    && a.abilities_used.contains(
                        &cards::AbilitySource::Card(CardId(ci as u32)).action_key(ai as u8),
                    );
                let others = ab
                    .requires
                    .contains(&cards::Requirement::YourAttemptNeedsIntercept);
                if !ab.windows.contains(&Window::ActionStealthIntercept) || !others || !fits || used
                {
                    continue;
                }
                for e in ab.effects {
                    if let Effect::AttemptingIntercept(n) = *e {
                        total = total.saturating_add(n.max(0) as u8);
                    }
                }
            }
        }
        total = total.saturating_add(self.location_intercept_reach(seat, m));
        total = total.saturating_add(self.stealth_reduction_reach(a));
        base + total as i32 + ActionCtx::intercept_mods(st, m, st.minions[a.acting.index()].owner)
    }

    /// Reachable stealth reduction from in-play abilities (rules-qa 73.8).
    fn stealth_reduction_reach(&self, a: &ActionCtx) -> u8 {
        let st = &self.state;
        let mut used: Vec<(CardId, u8)> = Vec::new();
        let mut total = 0u8;
        for s in (0..st.seats.len()).map(|i| SeatId(i as u8)) {
            if s == a.seat || st.seats[s.index()].ousted {
                continue;
            }
            for c in self.ability_options(s, Window::ReactionDuringAction) {
                let Choice::UseAbility {
                    source: cards::AbilitySource::Card(id),
                    ability,
                    ..
                } = c
                else {
                    continue;
                };
                if used.contains(&(id, ability)) {
                    continue;
                }
                used.push((id, ability));
                let Some(def) = cards::lookup(st.cards[id.0 as usize].card) else {
                    continue;
                };
                for e in def.abilities[ability as usize].effects {
                    if let Effect::ReduceStealth(n) = *e {
                        total = total.saturating_add(n);
                    }
                }
            }
        }
        total
    }

    /// Reachable intercept from unlocked cards in play (spec §3.3).
    fn location_intercept_reach(&self, seat: SeatId, m: MinionId) -> u8 {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let mut total = 0u8;
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            let locked = match c.body {
                Some(b) => st.minions[b.index()].locked,
                None => c.locked,
            };
            if !c.present() || locked || c.host == Some(m) || c.body == Some(m) {
                continue;
            }
            let Some(def) = cards::lookup(c.card) else {
                continue;
            };
            let controller = st.card_controller(id);
            if st.seats[controller.index()].ousted {
                continue;
            }
            let political = self
                .action
                .as_ref()
                .is_some_and(|a| a.kind == crate::decision::ActionKind::Political);
            let best = def
                .abilities
                .iter()
                .filter(|ab| {
                    (ab.actor == cards::Actor::Controller
                        || ab.actor == cards::Actor::Host && c.body.is_some())
                        && ab.windows.contains(&Window::ActionStealthIntercept)
                        && ab.requires.iter().all(|&r| match r {
                            cards::Requirement::YourAttemptNeedsIntercept => controller == seat,
                            // More than its pool cost: a last pool paid gives
                            // no intercept (spec §1.7).
                            cards::Requirement::OthersAttemptNeedsIntercept => {
                                controller != seat
                                    && st.seats[controller.index()].pool
                                        > ab.effects
                                            .iter()
                                            .map(|e| match e {
                                                Effect::PayPool(n) => *n as i32,
                                                _ => 0,
                                            })
                                            .sum::<i32>()
                            }
                            cards::Requirement::AttemptingClan(k) => st.clan_or_creed(m) == Some(k),
                            cards::Requirement::AttemptingCapacityAtLeast(n) => {
                                st.capacity_of(m).is_some_and(|c| c >= n)
                            }
                            cards::Requirement::AttemptingSectIn(s) => {
                                st.sect_of(m).is_some_and(|x| s.contains(&x))
                            }
                            cards::Requirement::AttemptingVampire => v.is_vampire(),
                            cards::Requirement::NotFirstActionOfPhase => st.phase_actions >= 2,
                            cards::Requirement::IsPolitical => political,
                            _ => true,
                        })
                })
                .map(|ab| {
                    ab.effects
                        .iter()
                        .map(|e| match e {
                            Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                            Effect::AttemptingInterceptX => c.counters,
                            _ => 0,
                        })
                        .sum::<u8>()
                })
                // Any vampire with blood can be granted +1 intercept
                // (ANK 20200607).
                .chain(def.abilities.iter().filter_map(|ab| {
                    (ab.effects.contains(&Effect::TargetBurnsBloodForIntercept)
                        && v.blood > 0
                        && v.is_vampire())
                    .then_some(1)
                }))
                .max()
                .unwrap_or(0);
            total = total.saturating_add(best);
        }
        total
    }

    /// Reachable intercept from printed vampire abilities (rules-qa 6.6, 79.3).
    fn printed_intercept_reach(&self, seat: SeatId, m: MinionId) -> u8 {
        let st = &self.state;
        let mut total = 0u8;
        let vampires = st
            .minions
            .iter()
            .enumerate()
            .filter(|(_, x)| x.present() && !st.seats[x.owner.index()].ousted)
            .map(|(i, x)| (MinionId(i as u32), x.owner));
        for (v, owner) in vampires {
            let Some(def) = cards::vampire_of(&st.minions[v.index()]) else {
                continue;
            };
            for (ai, ab) in def.abilities.iter().enumerate().filter(|(_, ab)| {
                ab.windows.contains(&Window::ActionStealthIntercept)
                    && (owner == seat
                        || ab
                            .requires
                            .contains(&cards::Requirement::AnyAttemptNeedsIntercept))
                    && (!ab.requires.contains(&cards::Requirement::AttemptingVampire)
                        || st.minions[m.index()].is_vampire())
            }) {
                let per_use: u8 = ab
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                        Effect::AddIntercept(n) if v == m => *n,
                        Effect::AddInterceptX if v == m => 1,
                        _ => 0,
                    })
                    .sum();
                if per_use == 0 {
                    continue;
                }
                let uses = match ab.terms {
                    Some(cards::Terms::Discard { n, of }) => {
                        (st.hand_picks(owner, of).len() / n.max(1) as usize).min(u8::MAX as usize)
                            as u8
                    }
                    Some(cards::Terms::DiscardAny { of }) => {
                        st.hand_picks(owner, of).len().min(u8::MAX as usize) as u8
                    }
                    _ if ab
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::HostBurnBlood(_))) =>
                    {
                        st.minions[v.index()].blood
                    }
                    _ => 1,
                };
                let uses = match ab.limit {
                    Some(Limit::PerAction) => {
                        let used = self.action.as_ref().is_some_and(|a| {
                            a.abilities_used
                                .contains(&cards::AbilitySource::Vampire(v).action_key(ai as u8))
                        });
                        if used {
                            0
                        } else {
                            uses.min(1)
                        }
                    }
                    _ => uses,
                };
                total = total.saturating_add(per_use.saturating_mul(uses));
            }
        }
        total
    }

    pub(crate) fn action_windows(a: &ActionCtx, seat: SeatId) -> Vec<Window> {
        // Ended early: no more plays here (LSJ 20010803-1, RTR 20180719);
        // after-resolution still opens for due effects.
        if a.ended_early || (a.end_on_block && a.outcome == Some(Outcome::Blocked)) {
            return Vec::new();
        }
        let acting = seat == a.seat;
        match a.state {
            ActionState::AsAnnounced => {
                if acting {
                    vec![Window::ActionAsAnnounced]
                } else {
                    vec![Window::ReactionAsAnnounced]
                }
            }
            ActionState::Open | ActionState::Attempt(_) => {
                let attempt = matches!(a.state, ActionState::Attempt(_));
                if acting && attempt {
                    vec![
                        Window::ActionDuring,
                        Window::ActionStealthIntercept,
                        Window::ActionBlockAttempt,
                    ]
                } else if acting {
                    vec![Window::ActionDuring, Window::ActionStealthIntercept]
                } else {
                    vec![
                        Window::ReactionDuringAction,
                        Window::ActionStealthIntercept,
                        Window::Wake,
                        Window::ReactionUnlock,
                        Window::ReactionUnlockAttempt,
                    ]
                }
            }
            // With `bleed_payer` set, skip to `WouldSucceed` plays
            // (LSJ 20090205).
            ActionState::Declined if a.bleed_payer.is_some() => vec![],
            ActionState::Declined => {
                if acting {
                    vec![Window::ActionDuring]
                } else {
                    vec![
                        Window::ReactionDuringAction,
                        Window::ActionBlocksDeclined,
                        Window::Wake,
                        Window::ReactionUnlock,
                    ]
                }
            }
            ActionState::WouldSucceed => vec![Window::ActionWouldBeSuccessful],
            // Queued after-resolution combat precedes after-resolution plays
            // (ANK 20250716).
            ActionState::AfterResolution if a.queued_combat.is_some_and(|q| q.after_resolution) => {
                vec![]
            }
            // Wake stays open after resolution for reactions played there
            // (LSJ 20091123).
            ActionState::AfterResolution if acting => vec![Window::ActionAfterResolution],
            ActionState::AfterResolution => vec![Window::ActionAfterResolution, Window::Wake],
            ActionState::AfterDiablerie(..) => vec![Window::ActionAfterDiablerie],
            ActionState::QueuedCombat => vec![Window::ActionQueuedCombat],
            // Continued or immediate combat leaves no blocked window
            // (ANK 20210131).
            ActionState::Blocked(_) if a.continued || a.combat_at_once => vec![],
            ActionState::Blocked(_) => vec![Window::ActionBlocked],
        }
    }

    pub(crate) fn action_request(&self) -> Option<DecisionRequest> {
        let a = self.action.as_ref().expect("action context");
        if self.acting_gone(a) || a.fail_combat.is_some() || Self::failed_pre_resolution(a) {
            return None;
        }
        let seat = a.window.current()?;
        let mut options = vec![Choice::Pass];
        if a.state == ActionState::Open
            && !a.ended_early
            && self.eligible_blockers(a).contains(&seat)
            && !a.declined.contains(&seat)
        {
            // Every legal attempt, a futile one included (rules-qa 73.8).
            for m in self.block_candidates(a, seat) {
                if !a.failed_alike(&self.state, m) {
                    options.push(Choice::DeclareBlock { minion: m });
                }
            }
        }
        // A change of blocker while ongoing attempt is not succeeding
        // (Rulebook B.3, LSJ 20081202, rules-qa 48.3).
        if matches!(a.state, ActionState::Attempt(_))
            && !a.ended_early
            && !a.declined.contains(&seat)
            && self.eligible_blockers(a).contains(&seat)
        {
            for m in self.block_candidates(a, seat) {
                if self.changes_blocker(a, seat, m) && !a.failed_alike(&self.state, m) {
                    options.push(Choice::DeclareBlock { minion: m });
                }
            }
        }
        // Continuations only after non-queued block combat (ANK 20250613;
        // spec §3.7.5).
        let lure_pending = a.queued_combat.is_some_and(|q| q.after_resolution);
        if a.state == ActionState::AfterResolution
            && seat == a.seat
            && !a.resolved
            && !a.ended_early
            && a.queued_combat.is_none_or(|q| q.after_resolution)
        {
            if let Some((blood, _)) = a.continuation {
                let m = &self.state.minions[a.acting.index()];
                // Ousted directed target leaves nothing to continue against
                // (DESIGN §10.8).
                let target_gone = self
                    .directed_target(a)
                    .is_some_and(|t| self.state.seats[t.index()].ousted);
                if m.ready() && m.blood >= blood && !target_gone {
                    options.push(Choice::ContinueAction);
                }
            }
        }
        if let ActionState::Attempt(m) = a.state {
            if a.pool_for_intercept.contains(&(m, seat))
                && self.state.seats[seat.index()].pool > 0
                && a.stealth(&self.state) > a.intercept_of(&self.state, m)
            {
                options.push(Choice::BurnPool);
            }
        }
        if let ActionState::Attempt(m) = a.state {
            let v = &self.state.minions[m.index()];
            if v.owner == seat
                && v.blood > 0
                && (a.burn_for_intercept.contains(&m) || a.printed_burn_open(&self.state, m))
                && a.stealth(&self.state) > a.intercept_of(&self.state, m)
            {
                options.push(Choice::BurnBloodForIntercept { minion: m });
            }
        }
        if let ActionState::Attempt(m) = a.state {
            if seat == a.seat
                && a.corruption_fails > 0
                && self.state.minions[m.index()].corruption_of(seat) > 0
            {
                options.push(Choice::BurnCorruptionToFail { minion: m });
            }
        }
        // Skip if bled seat ousted (ANK 20220210); unlocked/barred vampires
        // may still try as no-ops (rules-qa 17.4).
        if a.state == ActionState::AfterResolution
            && !lure_pending
            && seat == a.seat
            && a.corruption_unlock > 0
            && a.bleed_successful
            && self.state.minions[a.acting.index()].present()
        {
            let prey = a.bleed_target.expect("bleed target");
            for m in self.state.minions_of(prey) {
                if self.state.minions[m.index()].corruption_of(seat) >= a.corruption_unlock {
                    options.push(Choice::BurnCorruptionToUnlock { minion: m });
                }
            }
        }
        // Ash-to-top offered once after resolution, even if blocked
        // (rules-qa 132.1).
        if a.state == ActionState::AfterResolution && !lure_pending && seat == a.seat {
            options.extend(
                self.ash_to_top_cards(a)
                    .into_iter()
                    .map(|card| Choice::TakeFrom {
                        zone: crate::decision::Zone::AshHeap,
                        card,
                    }),
            );
        }
        if a.state == ActionState::AfterResolution
            && !lure_pending
            && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
        {
            for &(m, n) in &a.after_resolution_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        if a.state == ActionState::AfterResolution
            && !lure_pending
            && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
            && a.pick_unlocks.1 > 0
        {
            for &m in &a.pick_unlocks.0 {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Ally unlock paid by another's blood, even if blocked
        // (rules-qa 132.1).
        if a.state == ActionState::AfterResolution && !lure_pending {
            let acting = &self.state.minions[a.acting.index()];
            if acting.present() && acting.locked {
                for &(payer, n) in &a.unlock_paid_by {
                    let p = &self.state.minions[payer.index()];
                    if p.owner == seat && p.present() && p.blood >= n {
                        options.push(Choice::UnlockForBlood { minion: a.acting });
                        break;
                    }
                }
            }
        }
        // Blood-for-crypt-draw still offered with empty crypt (LSJ 20060620).
        if a.state == ActionState::AfterResolution
            && !lure_pending
            && a.bleed_successful
            && seat == a.seat
        {
            if let Some((m, n)) = a.crypt_for_blood {
                let v = &self.state.minions[m.index()];
                if v.present() && v.blood >= n {
                    options.push(Choice::DrawCrypt);
                }
            }
        }
        // Blocker blood-unlocks wait until after resolution (ANK 20250613,
        // ANK 20250716).
        if a.state == ActionState::AfterResolution && !lure_pending && !a.ended_early {
            for &(m, n) in &a.after_block_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Acting seat orders after-resolution harms before passing (owner
        // 2026-09-26; ANK 20221205).
        let damage_pending = a.state == ActionState::AfterResolution
            && !lure_pending
            && !a.continue_free
            && seat == a.seat
            && (a.damage_after.total() > 0 || a.zero_bleed_burn() > 0 || a.burn_after > 0)
            && a.outcome.is_some();
        if damage_pending {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TakeDamageAfterResolution);
        }
        // After-resolution torpor ordered alike before passing
        // (LSJ 20040120-2).
        if a.state == ActionState::AfterResolution
            && !lure_pending
            && !a.continue_free
            && seat == a.seat
            && a.torpor_after
            && a.outcome.is_some()
        {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TorporAfterResolution);
        }
        let windows = Self::action_windows(a, seat);
        options.extend(self.impulse_options(seat, &windows));
        // Suspended-combat diablerie opens only `ActionAfterDiablerie` combat
        // cards (ANK 20201228; advanced rules §3.7.8.1; rules-qa 88.4).
        if matches!(a.state, ActionState::AfterDiablerie(..)) && a.hunt_in_combat.is_some() {
            let keyed = |o: &Choice| match *o {
                Choice::Play { card, .. } => cards::lookup(self.playable_card(seat, card))
                    .is_some_and(|d| {
                        d.modes
                            .iter()
                            .any(|m| m.windows.contains(&Window::ActionAfterDiablerie))
                    }),
                _ => false,
            };
            let combat = self.play_options(seat, &[Window::CombatUntimed], None);
            options.extend(combat.into_iter().filter(keyed));
        }
        let window = match a.state {
            ActionState::AsAnnounced => WindowLabel::ActionAsAnnounced,
            ActionState::Open | ActionState::Attempt(_) => WindowLabel::ActionBlock,
            ActionState::Declined => WindowLabel::ActionBlocksDeclined,
            ActionState::WouldSucceed => WindowLabel::ActionWouldBeSuccessful,
            ActionState::QueuedCombat => WindowLabel::ActionAfterCombat,
            ActionState::AfterResolution | ActionState::AfterDiablerie(..) => {
                WindowLabel::ActionAfterResolution
            }
            ActionState::Blocked(_) => WindowLabel::ActionBlocked,
        };
        Some(DecisionRequest::new(seat, window, options))
    }

    pub(crate) fn action_apply(&mut self, choice: &Choice) {
        let source = self.action.as_ref().expect("action context").cause_source();
        self.caused(Cause::Effect(source), |e| e.action_apply_now(choice))
    }

    fn action_apply_now(&mut self, choice: &Choice) {
        let seat = (self.action.as_ref().expect("action context").window)
            .current()
            .expect("impulse holder");
        let declines = self.pass_declines_block(seat);
        let a = self.action.as_mut().expect("action context");
        match choice {
            Choice::Pass => {
                if declines {
                    a.declined.push(seat);
                }
                a.window.pass();
                self.flow = Flow::Action;
            }
            Choice::DeclareBlock { minion } => {
                a.attempt(&self.state, *minion);
                a.window.play();
                self.flow = Flow::Action;
                if matches!(
                    self.state.minions[minion.index()].kind,
                    crate::state::MinionKind::Fury { .. }
                ) {
                    self.state.minions[minion.index()].in_play = true;
                }
                self.pay_block_toll(*minion, false);
            }
            Choice::BurnPool => {
                let ActionState::Attempt(m) = a.state else {
                    unreachable!("pool for intercept outside an attempt")
                };
                let i = a.pool_for_intercept.iter().position(|&g| g == (m, seat));
                a.pool_for_intercept.remove(i.expect("granted"));
                a.window.play();
                a.intercept_given.push((m, 1));
                self.state.seats[seat.index()].lose_pool(1);
                self.flow = Flow::Action;
            }
            Choice::BurnBloodForIntercept { minion } => {
                match a.burn_for_intercept.iter().position(|m| m == minion) {
                    Some(i) => {
                        a.burn_for_intercept.remove(i);
                    }
                    None => a.printed_burned.push(*minion),
                }
                a.window.play();
                a.intercept_given.push((*minion, 1));
                self.state.lose_blood(*minion, 1);
                self.flow = Flow::Action;
            }
            Choice::TakeDamageAfterResolution => {
                a.window.play();
                self.after_resolution_harms();
                self.flow = if self.state.living() <= 1 {
                    Flow::GameOver
                } else {
                    Flow::Action
                };
            }
            Choice::TakeFrom { card, .. } => {
                a.ash_to_top = None;
                a.window.play();
                self.flow = Flow::Action;
                self.ash_card_to_library_top(*card);
            }
            Choice::TorporAfterResolution => {
                let m = a.acting;
                a.torpor_after = false;
                a.window.play();
                // Allies sent to torpor burn instead (LSJ 20060409;
                // spec §5.5.4).
                if self.state.minions[m.index()].ready() {
                    self.minions_to_torpor(&[m]);
                }
                self.flow = if self.state.living() <= 1 {
                    Flow::GameOver
                } else {
                    Flow::Action
                };
            }
            Choice::DrawCrypt => {
                let (m, n) = a.crypt_for_blood.take().expect("a crypt draw for blood");
                a.window.play();
                self.state.burn_blood(m, n);
                let seat = &mut self.state.seats[seat.index()];
                if let Some((card, copy)) = seat.crypt.take_top() {
                    seat.uncontrolled.push(crate::state::UncontrolledSlot {
                        card,
                        copy: crate::copies::Untracked(copy),
                        counters: 0,
                        banished: None,
                    });
                }
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion }
                if a.state == ActionState::AfterResolution
                    && a.pick_unlocks.1 > 0
                    && a.pick_unlocks.0.contains(minion) =>
            {
                a.pick_unlocks.0.retain(|m| m != minion);
                a.pick_unlocks.1 -= 1;
                a.window.play();
                self.unlock_minion(*minion);
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion }
                if *minion == a.acting
                    && a.state == ActionState::AfterResolution
                    && !a.unlock_paid_by.is_empty()
                    && !a
                        .after_resolution_unlocks
                        .iter()
                        .any(|&(m, _)| m == *minion) =>
            {
                let (payer, n) = a.unlock_paid_by.remove(0);
                a.unlock_paid_by.clear();
                a.window.play();
                let barred = a.no_unlock;
                self.paying(|e| e.state.lose_blood(payer, n));
                if !barred {
                    self.unlock_minion(*minion);
                }
                self.flow = Flow::Action;
            }
            Choice::UnlockForBlood { minion } => {
                let from_success =
                    matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
                        && a.after_resolution_unlocks
                            .iter()
                            .any(|&(m, _)| m == *minion);
                let list = if from_success {
                    &mut a.after_resolution_unlocks
                } else {
                    &mut a.after_block_unlocks
                };
                let i = list
                    .iter()
                    .position(|&(m, _)| m == *minion)
                    .expect("an unlock for blood");
                let (m, n) = list.remove(i);
                a.window.play();
                let barred = a.no_unlock;
                if from_success && a.lasting_unlock == Some(m) {
                    a.lasting_unlock = None;
                    let timed = &mut self.state.minions[m.index()].timed;
                    if let Some(j) = timed.iter().position(|&(l, ..)| {
                        matches!(l, cards::Lasting::MayUnlockForBloodAfterSuccess { .. })
                    }) {
                        timed.remove(j);
                    }
                }
                self.state.lose_blood(m, n);
                if !barred {
                    self.unlock_minion(m);
                }
                self.flow = Flow::Action;
            }
            Choice::BurnCorruptionToFail { minion } => {
                a.corruption_fails -= 1;
                self.state.burn_corruption(*minion, seat, 1, seat);
                a.attempt_failed(&self.state, true);
                self.flow = Flow::Action;
            }
            Choice::BurnCorruptionToUnlock { minion } => {
                let n = std::mem::take(&mut a.corruption_unlock);
                a.window.play();
                self.state.burn_corruption(*minion, seat, n, seat);
                let unlock = (!a.no_unlock).then_some(a.acting);
                self.flow = Flow::Action;
                if let Some(m) = unlock {
                    self.unlock_minion(m);
                }
            }
            Choice::ContinueAction => {
                // Continuation burn is not a card cost; clears outcome
                // (LSJ 19981028).
                let (blood, stealth) = a.continuation.take().expect("continuation");
                a.stealth_mods += stealth;
                a.continued = true;
                a.outcome = None;
                a.momentum.clear();
                a.window.play();
                let cost = Cause::Cost(a.cause_source());
                let acting = a.acting;
                self.caused(cost, |e| e.state.lose_blood(acting, blood));
                self.flow = Flow::Action;
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                a.window.play();
                self.flow = Flow::Action;
                self.announce_play(seat, *card, *mode, *actor, *target, Flow::Action);
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                // Impulse resets to acting seat on untimed ability use.
                a.window.play();
                self.flow = Flow::Action;
                self.use_ability(seat, *source, *ability, *actor, *target, Flow::Action);
            }
            other => unreachable!("illegal action choice {other:?}"),
        }
    }

    /// Acting minion left play before resolution (ANK 20180928-1).
    fn acting_gone(&self, a: &ActionCtx) -> bool {
        !self.state.minions[a.acting.index()].in_play
            && matches!(
                a.state,
                ActionState::AsAnnounced
                    | ActionState::Open
                    | ActionState::Attempt(_)
                    | ActionState::Declined
                    | ActionState::WouldSucceed
                    | ActionState::Blocked(_)
            )
    }

    /// Action failed without fail-combat before resolution: close immediately.
    fn failed_pre_resolution(a: &ActionCtx) -> bool {
        a.failed
            && a.fail_combat.is_none()
            && matches!(
                a.state,
                ActionState::AsAnnounced
                    | ActionState::Open
                    | ActionState::Attempt(_)
                    | ActionState::Declined
                    | ActionState::WouldSucceed
            )
    }

    /// Advance action state on window close (rulebook A.4, B.4, C.3;
    /// spec §2.2).
    pub(crate) fn action_advance(&mut self) {
        if self.acting_gone(self.action.as_ref().expect("action context")) {
            // Acting gone before block resolution leaves blocker unlocked (RBK
            // resolve-the-action).
            let a = self.action.as_ref().expect("action context");
            if let (ActionState::Blocked(b), true) = (a.state, a.blocker_was_unlocked) {
                self.state.minions[b.index()].locked = false;
            }
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Failed);
            self.end_action();
            return;
        }
        // Fail-combat starts immediately; action resumes after (LSJ 20070217).
        if let Some(m) = self.action.as_mut().and_then(|a| a.fail_combat.take()) {
            let acting = self.action.as_ref().expect("action context").acting;
            if self.state.minions[acting.index()].ready() && self.state.minions[m.index()].ready() {
                self.start_combat(acting, m);
            } else {
                self.flow = Flow::Action;
            }
            return;
        }
        if Self::failed_pre_resolution(self.action.as_ref().expect("action context")) {
            // Failed before resolution closes pre-resolution windows and still
            // counts for NRA (ANK 20211015, RTR 20180719).
            self.failed_block_feeds();
            self.resolved_as(Outcome::Failed);
            return;
        }
        if self.action.as_ref().expect("action context").state == ActionState::AsAnnounced
            && self.announced_at_target_riders()
        {
            return;
        }
        let attempt_status = match self.action.as_ref().expect("action context").state {
            ActionState::Attempt(blocker) => {
                let a = self.action.as_ref().expect("action context");
                Some((
                    self.attempt_locked_out(a, blocker),
                    self.attempt_barred(a, blocker),
                ))
            }
            _ => None,
        };
        let a = self.action.as_mut().expect("action context");
        debug_assert!(a.window.is_closed());
        // Blocked card already in play cannot continue as unblocked
        // (LSJ 20070808-1).
        if a.card_entered_play && !a.resolved && !a.blocked_by.is_empty() {
            a.continued = false;
            a.continue_free = false;
        }
        match a.state {
            ActionState::AsAnnounced => {
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
            }
            ActionState::Open => {
                let stealth = a.stealth(&self.state);
                let act_seat = a.seat;
                a.state = ActionState::Declined;
                a.fresh_window();
                self.flow = Flow::Action;
                self.profiles[act_seat.index()].record_action_stealth(stealth);
                self.failed_block_feeds();
            }
            ActionState::Attempt(blocker) => {
                // Locked, missing, or barred minion (or joint partner) fails
                // attempt (LSJ 20010702, RTR 19941006, LSJ 20090810);
                // `locked_attempt` waives once (LSJ 20030227).
                let (locked_out, barred) = attempt_status.expect("attempt status");
                a.locked_attempt = None;
                if locked_out || barred {
                    a.attempt_failed(&self.state, barred);
                    self.flow = Flow::Action;
                } else {
                    let intercept = a.intercept_of(&self.state, blocker);
                    let stealth = a.stealth(&self.state);
                    let act_seat = a.seat;
                    let blk_owner = self.state.minions[blocker.index()].owner;
                    self.profiles[act_seat.index()].record_action_stealth(stealth);
                    self.profiles[blk_owner.index()].record_block_intercept(intercept);
                    if intercept >= stealth {
                        match a.joint {
                            Some(j) => {
                                for m in [blocker, j] {
                                    let v = &mut self.state.minions[m.index()];
                                    if !v.locked {
                                        a.joint_unlocked.push(m);
                                    }
                                    v.locked = true;
                                }
                                let seat = self.state.minions[blocker.index()].owner;
                                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                                    seat,
                                    of: seat,
                                    purpose: crate::draws::MinionPurpose::JointBlocker(blocker, j),
                                });
                                self.flow = Flow::Action;
                            }
                            None => self.block_would_succeed(blocker),
                        }
                    } else {
                        // Short after table round: owner's pass declines,
                        // impulse resumes after owner (rules-qa 82.1).
                        let owner = self.state.minions[blocker.index()].owner;
                        a.record_failed_with_joint(&self.state, blocker, false);
                        if !a.declined.contains(&owner) {
                            a.declined.push(owner);
                        }
                        self.note_short_decline(owner);
                        let a = self.action.as_mut().expect("action context");
                        a.state = ActionState::Open;
                        a.window = OrderedWindow::after(a.order.clone(), owner);
                        self.flow = Flow::Action;
                    }
                }
            }
            // Canceled pre-resolution skips outcome, NRA, after-resolution.
            ActionState::Declined if a.canceled => {
                self.end_action();
            }
            // Ended before resolution combat: fails with NRA (LSJ 20070709;
            // ANK 20200702).
            ActionState::Declined if a.ended_early => self.resolved_as(Outcome::Failed),
            ActionState::Declined | ActionState::WouldSucceed => {
                let would_succeed = a.state == ActionState::Declined
                    && (a.kind == ActionKind::Bleed
                        && a.bleed_amount(&self.state) > 0
                        && a.bleed_target
                            .is_some_and(|t| !self.state.seats[t.index()].ousted)
                        || a.kind == ActionKind::Political);
                if would_succeed {
                    a.state = ActionState::WouldSucceed;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if !self.offer_reduction_at_resolution() && !self.offer_named_x() {
                    let source = self.action.as_ref().expect("action").cause_source();
                    self.caused(Cause::Effect(source), Self::succeed);
                }
            }
            // Continue as unblocked: back to `Open`, plays/declines stand
            // (spec §3.6.1).
            ActionState::AfterResolution if a.continued || std::mem::take(&mut a.continue_free) => {
                a.continued = false;
                a.outcome = None;
                a.momentum.clear();
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
            }
            // Run queued after-resolution combat before after-resolution plays
            // (ANK 20250716).
            ActionState::AfterResolution if a.queued_combat.is_some_and(|q| q.after_resolution) => {
                self.after_resolution();
            }
            ActionState::AfterResolution => self.end_action(),
            ActionState::AfterDiablerie(diablerist, victim) => {
                self.end_action_into_blood_hunt(diablerist, victim);
            }
            ActionState::QueuedCombat => {
                let (next, resume) = a.psyche_next.take().expect("Psyche!'s combat");
                a.state = resume;
                let lock = a.lock_at_combat.take();
                if !a.ended_early {
                    if let Some(m) = lock.filter(|m| self.state.minions[m.index()].ready()) {
                        self.state.minions[m.index()].locked = true;
                    }
                    self.begin_psyche_combat(next);
                } else if a.blocked_by.is_empty() {
                    // Ended before rush follow-up combat: failed, NRA
                    // (LSJ 20070709).
                    self.resolved_as(Outcome::Failed);
                } else {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                }
            }
            // Ended before block resolution: no combat/diablerie
            // (LSJ 20050105-2), blocker unlocked (LSJ 19980224, RTR 19991206).
            ActionState::Blocked(blocker) if a.ended_early => {
                if a.blocker_was_unlocked {
                    self.state.minions[blocker.index()].locked = false;
                }
                if let Some((other, true)) = a.joint_blocked {
                    self.state.minions[other.index()].locked = false;
                }
                a.outcome = Some(Outcome::Blocked);
                self.after_resolution();
            }
            ActionState::Blocked(blocker) => {
                let fury = matches!(
                    self.state.minions[blocker.index()].kind,
                    crate::state::MinionKind::Fury { .. }
                );
                if a.continued {
                    // Continued pre-combat: back to `Open`, declines stand
                    // (ANK 20190116).
                    a.continued = false;
                    a.state = ActionState::Open;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if fury {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.entrant_to.is_some() && a.slave.is_none() {
                    self.succeed();
                } else if (a.kind == ActionKind::LeaveTorpor || a.from_torpor)
                    // Replacement ally combat supersedes torpor block
                    // (RTR 20010711).
                    && !(a.statue.is_some() && a.framed == a.statue)
                {
                    self.flow = Flow::TorporBlock;
                } else if let Some(f) = a.framed {
                    let statue = a.statue == Some(f);
                    let press = a.statue_press;
                    let v = &self.state.minions[f.index()];
                    if f != blocker
                        && v.ready()
                        && v.owner != self.state.minions[blocker.index()].owner
                    {
                        self.start_combat(f, blocker);
                        let c = self.combat.as_mut().expect("the framed combat");
                        c.held_at_block.clear();
                        if statue {
                            c.burn_allies_at_end.push(f);
                            if press {
                                self.combat_riders(&[(f, cards::BlockRider::Press, &[])]);
                            }
                        }
                    } else {
                        if statue && self.state.minions[f.index()].present() {
                            self.burn_minion(f);
                        }
                        let a = self.action.as_mut().expect("action context");
                        a.outcome = Some(Outcome::Blocked);
                        self.after_resolution();
                    }
                } else if a.block_combat_canceled
                    || !self.state.minions[a.acting.index()].ready()
                    || self.state.minions[a.acting.index()].owner
                        == self.state.minions[blocker.index()].owner
                {
                    if a.no_combat_if_blocked && a.blocker_was_unlocked {
                        self.state.minions[blocker.index()].locked = false;
                    }
                    // Actor unready or stolen to blocker's seat: no combat
                    // (ANK 20220127).
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.stand_in.is_none()
                    && a.slave.is_none()
                    && self.state.sworn_apart(a.acting, blocker)
                {
                    // Sworn apart: blocked with no combat (LSJ 20090210).
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if let Some(s) = a
                    .stand_in
                    .filter(|&s| self.state.minions[s.index()].ready())
                {
                    self.state.minions[blocker.index()].locked = true;
                    self.start_combat(s, blocker);
                    let c = self.combat.as_mut().expect("the stand-in's combat");
                    c.held_at_block.clear();
                } else if let Some(slave) = a.slave {
                    let acting = a.acting;
                    self.state.minions[acting.index()].locked = false;
                    self.start_combat(slave, blocker);
                    // Not the blocked minion's combat: "when blocking" holds
                    // clear (ANK 20200115).
                    let c = self.combat.as_mut().expect("the slave's combat");
                    c.held_at_block.clear();
                } else {
                    if !a.stand_in_asked {
                        a.stand_in_asked = true;
                        let acting = a.acting;
                        if let Some(card) = self.combat_stand_in(blocker) {
                            let seat = self.state.minions[blocker.index()].owner;
                            self.interrupts
                                .push(crate::draws::Interrupt::CombatStandIn {
                                    seat,
                                    card,
                                    acting,
                                    replaced: blocker,
                                });
                            self.flow = Flow::Action;
                            return;
                        }
                    }
                    // `BlockingVampireBurnedAfterCombat` burns blocker at
                    // action end (owner, 2026-11-19).
                    let by = self.action.as_ref().expect("action context").acting;
                    if self
                        .state
                        .bears(by, cards::Modifier::BlockingVampireBurnedAfterCombat)
                        && self.state.minions[blocker.index()].is_vampire()
                    {
                        let a = self.action.as_mut().expect("action context");
                        a.burn_minions_at_end.push(blocker);
                    }
                    let a = self.action.as_mut().expect("action context");
                    // Block stands (ANK 20200714); stand-in combat is not the
                    // resulting combat, so block-bound effects lapse
                    // (ANK 20200714).
                    let fighter = a.blocker_stand_in.unwrap_or(blocker);
                    let resulting = fighter == blocker;
                    let acting = a.acting;
                    let riders = if resulting {
                        a.block_riders.clone()
                    } else {
                        Vec::new()
                    };
                    let dawn = a.dawn_operation && resulting;
                    let may_cancel = a
                        .cancel_combat_if_blocked
                        .filter(|_| resulting)
                        .filter(|&(_, _, untitled)| {
                            !untitled
                                || (self.state.minions[blocker.index()].is_vampire()
                                    && self.state.title_of(blocker) == crate::crypt::Title::None)
                        })
                        .map(|(blood, unlock, _)| (a.seat, blood, unlock));
                    let toll: u8 = a
                        .strike_toll_if_blocks
                        .iter()
                        .filter(|&&(m, _)| m == blocker && resulting)
                        .map(|&(_, n)| n)
                        .sum();
                    let burns = if resulting {
                        std::mem::take(
                            &mut self
                                .action
                                .as_mut()
                                .expect("action context")
                                .burn_life_if_block_combat,
                        )
                    } else {
                        Vec::new()
                    };
                    self.start_combat(acting, fighter);
                    if !resulting {
                        self.combat.as_mut().expect("combat").held_at_block.clear();
                    }
                    // Self-caused life burn on combat start (LSJ 20090922,
                    // ANK 20181022).
                    for (m, n) in burns {
                        let own = Cause::Effect(crate::notes::Source::Minion(m));
                        if self.state.minions[m.index()].present()
                            && self.caused(own, |e| e.state.burn_blood_or_life(m, n))
                        {
                            self.burn_minion(m);
                        }
                    }
                    if let Some((seat, blood, unlock)) = may_cancel {
                        self.interrupts
                            .push(crate::draws::Interrupt::MayCancelCombat {
                                seat,
                                minion: acting,
                                blood,
                                unlock,
                                burn: None,
                            });
                    }
                    let st = &self.state;
                    let escorts: Vec<CardId> = st
                        .borne(acting)
                        .filter(|l| {
                            resulting
                                && l.modifier == cards::Modifier::BearerMayCancelBlockCombat
                                && st.minions[acting.index()].is_vampire()
                        })
                        .map(|l| l.source)
                        .collect();
                    let seat = st.minions[acting.index()].owner;
                    for id in escorts {
                        self.interrupts
                            .push(crate::draws::Interrupt::MayCancelCombat {
                                seat,
                                minion: acting,
                                blood: 0,
                                unlock: true,
                                burn: Some(id),
                            });
                    }
                    let st = &self.state;
                    if resulting
                        && st.borne(blocker).any(|l| {
                            l.modifier == cards::Modifier::OpenHandOfChosenBlocked
                                && st.cards[l.source.index()].chosen.first() == Some(&acting)
                        })
                    {
                        let seat = st.minions[acting.index()].owner;
                        self.state.seats[seat.index()].combat_open_hand = true;
                    }
                    // Bar opponent's equipment only in resulting block combat
                    // (TOM 19951208-2).
                    let st = &self.state;
                    let bars = |m: MinionId| {
                        resulting && st.bears(m, cards::Modifier::BlockCombatOpponentNoEquipment)
                    };
                    let barred: Vec<usize> = [(acting, 1), (blocker, 0)]
                        .into_iter()
                        .filter(|&(m, _)| bars(m))
                        .map(|(_, i)| i)
                        .collect();
                    let c = self.combat.as_mut().expect("combat");
                    for i in barred {
                        c.sides[i].bar_equipment(&mut self.state, false);
                    }
                    c.all_aggravated = dawn;
                    c.sides[0].strike_card_toll += toll;
                    let unlocks = self.combat_riders(&riders);
                    let a = self.action.as_mut().expect("action context");
                    a.after_block_unlocks = unlocks;
                }
            }
        }
    }

    pub(super) fn combat_riders(&mut self, riders: &[Rider]) -> Vec<(MinionId, u8)> {
        let action = self.action.as_ref().map(|a| a.cause_source());
        let c = self.combat.as_mut().expect("combat");
        let mut unlocks = Vec::new();
        let mut barred = Vec::new();
        for &(m, rider, tags) in riders {
            let Some(i) = c.side_of_minion(m) else {
                continue;
            };
            match rider {
                cards::BlockRider::Maneuver => c.sides[i].bank(Bank::CombatManeuvers, tags),
                cards::BlockRider::ManeuverToLong => c.sides[i].bank(Bank::LongManeuvers, tags),
                cards::BlockRider::ContinuePress => {
                    c.sides[i].bank(Bank::CombatContinuePresses, tags)
                }
                cards::BlockRider::ManeuverFirstRound => c.sides[i].bank(Bank::Maneuvers, tags),
                cards::BlockRider::OpponentPressFirstRound => c.sides[1 - i].presses += 1,
                cards::BlockRider::OpponentNoCombatEndsThisAction => {
                    c.sides[1 - i].no_combat_ends_combat = true;
                    barred.push(c.sides[1 - i].minion);
                }
                cards::BlockRider::Press => c.sides[i].bank(Bank::CombatPresses, tags),
                cards::BlockRider::NoStrikeFirstRound => c.sides[i].no_strike_round = Some(1),
                cards::BlockRider::StrikeOnceInCombat(k) => {
                    let side = &mut c.sides[i];
                    side.combat_strike_once = Some(k);
                    side.round_strike = Some(k);
                    side.round_strike_once = true;
                }
                cards::BlockRider::AggravatedHands => {
                    c.sides[i].aggravated_hands_combat = true;
                    c.sides[i].aggravated_hands = true;
                }
                cards::BlockRider::HandMeleeFirstStrikeFirstRound => {
                    c.sides[i].hand_melee_first_round = true
                }
                cards::BlockRider::OpponentNoDodgeFirstRound => {
                    c.sides[1 - i].no_dodge_round = Some(1)
                }
                // Applied before block resolution.
                cards::BlockRider::LockYoungerOfBlockersSeat
                | cards::BlockRider::BloodFromBlockersSeat(_)
                | cards::BlockRider::ActingToTorpor
                | cards::BlockRider::BlockerBurnsBloodOrLife(_) => {}
                cards::BlockRider::HandSize(n) => self.state.seats[c.sides[i].seat.index()]
                    .timed
                    .add(TimedStat::HandSize, crate::state::Expiry::Combat, n as i8),
                cards::BlockRider::ManeuverOrPress => c.sides[i].bank(Bank::ManeuverOrPress, tags),
                cards::BlockRider::OpponentNoManeuver => c.sides[1 - i].no_maneuver = true,
                cards::BlockRider::PreventFirstRound(n) => c.sides[i].round_prevents += n,
                cards::BlockRider::PreventInCombat(n) => c.sides[i].combat_prevents += n,
                cards::BlockRider::NoStrikesFirstRound => c.no_strikes_round = Some(1),
                cards::BlockRider::NoEquipment => c.sides[i].bar_equipment(&mut self.state, false),
                cards::BlockRider::EnvironmentalFirstRound(n) => {
                    crate::combat::add_this_round(&mut c.sides[i].environmental_round, n, 1)
                }
                cards::BlockRider::CombatEndsFirstRound => c.sides[i].combat_ends_round = Some(1),
                cards::BlockRider::CombatEndsStrike {
                    unlock_vs_ally_or_younger,
                } => c.sides[i].combat_ends_any = Some(unlock_vs_ally_or_younger),
                cards::BlockRider::Environmental { n, close: false } => {
                    c.sides[i].environmental += n
                }
                cards::BlockRider::Environmental { n, close: true } => {
                    c.sides[i].environmental_close += n
                }
                cards::BlockRider::OpponentNoCombatEndsFirstRound => {
                    c.sides[1 - i].no_combat_ends_round = Some(1)
                }
                cards::BlockRider::StrengthBeforeRange(n) => c.sides[i].strength_option += n,
                cards::BlockRider::UnlockAfterForBlood(n) => unlocks.push((m, n)),
                cards::BlockRider::Strength(n) => c.sides[i].strength_mods += n,
                cards::BlockRider::UncontrolledBloodIfWon { clan, n } => {
                    c.won_uncontrolled_blood = Some((m, clan, n))
                }
                cards::BlockRider::LoneReadyGainsCapacity => {
                    c.lone_ready_gains_capacity = Some(action.expect("its action"))
                }
                // In order, the first setter's (PIB 20120214); the Determine
                // Range step skipped (RTR 19970630).
                cards::BlockRider::RangeFirstRound(r) => {
                    if !c.range_set || c.range_by_default {
                        c.range = r;
                        c.range_set = true;
                        c.range_by_default = false;
                    }
                }
                cards::BlockRider::RangeEachRound(r) => {
                    if !c.range_set || c.range_by_default {
                        c.range = r;
                        c.range_set = true;
                        c.range_by_default = false;
                        c.each_round_range = Some(r);
                    }
                }
                cards::BlockRider::InitialHandStrikeFirstRound(n) => {
                    c.sides[i].committed_card = Some(cards::StrikeKind::Hand { bonus: n })
                }
                cards::BlockRider::OpponentBarredDisciplines(ds) => {
                    c.sides[1 - i].barred_disciplines.extend_from_slice(ds)
                }
                cards::BlockRider::SkipNextUnlock => {
                    self.state.minions[m.index()].skip_unlock = true
                }
            }
        }
        if let Some(a) = self.action.as_mut() {
            a.no_combat_ends.extend(barred);
        }
        unlocks
    }

    /// Blocked leave-torpor (rulebook "Leave Torpor"): no combat; blocker may
    /// diablerise, else action fails.
    pub(crate) fn torpor_block_request(&self) -> DecisionRequest {
        let a = self.action.as_ref().expect("action context");
        let blocker = a.blocker.expect("blocker");
        let mut options = vec![Choice::Pass];
        if !self.state.cannot_diablerize(blocker)
            && self.state.minions[a.acting.index()].hostage == 0
        {
            options.push(Choice::Diablerise);
        }
        DecisionRequest::new(
            self.state.minions[blocker.index()].owner,
            WindowLabel::TorporBlock,
            options,
        )
    }

    pub(crate) fn torpor_block_apply(&mut self, choice: &Choice) {
        let a = self.action.as_mut().expect("action context");
        a.outcome = Some(Outcome::Blocked);
        let (blocker, acting) = (a.blocker.expect("blocker"), a.acting);
        match choice {
            Choice::Pass => self.after_resolution(),
            Choice::Diablerise => {
                let then = crate::control::BurnThen::TorporBlock { blocker };
                if self.ask_burn(acting, then) {
                    // Resumed by the wait's end (`settle_answers`).
                    self.flow = Flow::Action;
                } else {
                    self.torpor_block_diablerie(blocker, acting);
                }
            }
            other => unreachable!("illegal torpor-block choice {other:?}"),
        }
    }

    pub(crate) fn torpor_block_diablerie(&mut self, blocker: MinionId, acting: MinionId) {
        let rule = Cause::Effect(crate::notes::Source::Rule(crate::notes::Rule::Diablerie));
        if self.caused(rule, |e| e.diablerise_to(blocker, acting, true)) {
            self.after_diablerie(blocker, acting);
        } else {
            self.after_resolution();
        }
    }

    /// Joint block succeeded: `other` stays locked (unless waived), `chosen`
    /// proceeds through `blocked_with`.
    pub(crate) fn joint_blocked(&mut self, chosen: MinionId, other: MinionId) {
        let a = self.action.as_mut().expect("action context");
        a.joint = None;
        let unlocked = std::mem::take(&mut a.joint_unlocked);
        let other_was_unlocked = unlocked.contains(&other);
        self.blocked_with(
            chosen,
            unlocked.contains(&chosen),
            Some((other, other_was_unlocked)),
        );
    }

    pub(crate) fn blocked(&mut self, blocker: MinionId) {
        let was_unlocked = !self.state.minions[blocker.index()].locked;
        self.blocked_with(blocker, was_unlocked, None);
    }

    fn note_action_blocked(&mut self, blocker: MinionId, joint_blocker: Option<MinionId>) {
        if let (Some(_), Some(a)) = (self.notes.as_ref(), self.action.as_ref()) {
            let action = Box::new(a.clone());
            self.push_note(crate::notes::Note::ActionBlocked {
                action,
                blocker,
                joint_blocker,
            });
        }
    }

    fn blocked_with(
        &mut self,
        blocker: MinionId,
        was_unlocked: bool,
        joint: Option<(MinionId, bool)>,
    ) {
        if let Some(a) = self.action.as_ref().filter(|a| a.kind == ActionKind::Bleed) {
            let amt = a.bleed_amount(&self.state);
            self.profiles[a.seat.index()].record_bleed_declared(amt);
            self.state.seat_bleed_this_turn.0.clear();
        }
        let owner = self.state.minions[blocker.index()].owner;
        self.profiles[owner.index()].add(crate::profile::Count::BlocksLanded, 1);
        // Fury token burns/damages first (ANK 20210627, LSJ 20100301), then
        // pre-combat modifiers open with no combat (ANK 20220116).
        if let crate::state::MinionKind::Fury { id, .. } = self.state.minions[blocker.index()].kind
        {
            let (acting, kind) = {
                let a = self.action.as_mut().expect("action context");
                a.blocker = Some(blocker);
                a.joint_blocked = None;
                (a.acting, a.kind)
            };
            self.note_action_blocked(blocker, None);
            self.mark_resolved(acting, kind);
            self.state.minions[blocker.index()].in_play = false;
            self.burn_card_in_play(id);
            self.damage_out_of_combat(acting, 1, true);
            if let Some(a) = self.action.as_mut() {
                a.state = ActionState::Blocked(blocker);
                a.fresh_window();
                self.flow = Flow::Action;
            }
            return;
        }
        if self.younger_blocker_toll_fails(blocker) {
            if was_unlocked {
                self.state.minions[blocker.index()].locked = false;
            }
            if let Some((other, true)) = joint {
                self.state.minions[other.index()].locked = false;
            }
            return;
        }
        let (acting, kind, no_lock) = {
            let a = self.action.as_mut().expect("action context");
            a.blocker = Some(blocker);
            a.blocker_was_unlocked = was_unlocked;
            a.joint_blocked = joint;
            if let Some((other, true)) = joint {
                if a.no_lock_blockers.contains(&other) {
                    self.state.minions[other.index()].locked = false;
                }
            }
            (a.acting, a.kind, a.no_lock_blockers.contains(&blocker))
        };
        self.note_action_blocked(blocker, joint.map(|(j, _)| j));
        self.awakening_burns(Some(blocker));
        let no_lock = no_lock
            || self.state.printed_mod(
                acting,
                Stat::BlockerDoesNotLock,
                crate::state::PrintedCtx {
                    opponent: Some(blocker),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            || self.state.printed_mod(
                blocker,
                Stat::NoLockForBlocking,
                crate::state::PrintedCtx {
                    opponent: Some(acting),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            // Not-older check at block resolution (rules-digest D30).
            || self.state.bears(blocker, cards::Modifier::HostNoLockBlockingNotOlder)
                && self.state.minions[acting.index()].is_vampire()
                && !self.state.younger_than(blocker, acting);
        if !no_lock {
            let st = &self.state;
            let n = st.printed_mod(
                blocker,
                Stat::MayBurnInsteadOfBlockLock,
                crate::state::PrintedCtx::default(),
            );
            let lucas = was_unlocked
                && n > 0
                && i32::from(st.minions[blocker.index()].blood) >= n
                && !st
                    .turn_uses
                    .contains(&crate::state::once_block_burn_key(blocker));
            let lucubratio = was_unlocked
                && st.printed_mod(
                    blocker,
                    Stat::MayDiscardInsteadOfBlockLock,
                    crate::state::PrintedCtx::default(),
                ) > 0
                && !st
                    .turn_uses
                    .contains(&crate::state::once_block_discard_key(blocker));
            if lucas {
                if was_unlocked {
                    self.state.minions[blocker.index()].locked = false;
                }
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayBurnForBlock {
                        seat: owner,
                        minion: blocker,
                        n: n as u8,
                    },
                );
            } else if lucubratio {
                if was_unlocked {
                    self.state.minions[blocker.index()].locked = false;
                }
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayDiscardForBlock {
                        seat: owner,
                        minion: blocker,
                    },
                );
            } else if let Some(card) = self.lock_instead_card(acting, blocker) {
                if was_unlocked {
                    self.state.minions[blocker.index()].locked = false;
                }
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayLockCardForBlock {
                        seat: owner,
                        card,
                        minion: blocker,
                    },
                );
            } else {
                self.state.minions[blocker.index()].locked = true;
            }
        } else if was_unlocked {
            self.state.minions[blocker.index()].locked = false;
        }
        // NRA triggers on resolution, blocked included (spec §3.5.2).
        self.mark_resolved(acting, kind);
        // Edge burn and acting host's `HostBlocked` riders precede other
        // effects (ANK 20220116).
        let a = self.action.as_ref().expect("action context");
        if self.granted_effects(a).contains(&Effect::BurnEdgeIfBlocked) {
            let seat = self.state.minions[acting.index()].owner;
            self.lose_edge(seat);
        }
        self.host_blocked_riders(acting, blocker);
        let held = self.action.as_ref().map_or(0, |a| {
            a.card_effects()
                .iter()
                .map(|e| match *e {
                    Effect::BlockerControllerDiscardsAtRandomHeld(n) => n,
                    _ => 0,
                })
                .sum::<u8>()
        });
        if held > 0 {
            let theirs = self.state.minions[blocker.index()].owner;
            let k = (held as usize).min(self.state.seats[theirs.index()].hand.len());
            self.discard_at_random(theirs, k);
            self.state.seats[theirs.index()].held[crate::state::Release::EndOfAction] += k as u8;
        }
        let (seat, theirs) = (
            self.state.minions[acting.index()].owner,
            self.state.minions[blocker.index()].owner,
        );
        let pre: Vec<cards::BlockRider> = self
            .action
            .as_ref()
            .map(|a| {
                a.block_riders
                    .iter()
                    .filter(|&&(m, ..)| m == acting)
                    .map(|&(_, r, _)| r)
                    .collect()
            })
            .unwrap_or_default();
        for r in pre {
            let purpose = match r {
                cards::BlockRider::LockYoungerOfBlockersSeat => {
                    crate::draws::MinionPurpose::LockYoungerThan(acting)
                }
                cards::BlockRider::BloodFromBlockersSeat(n) => {
                    crate::draws::MinionPurpose::BloodTo {
                        to: acting,
                        n,
                        not: blocker,
                    }
                }
                cards::BlockRider::ActingToTorpor => {
                    if self.state.minions[acting.index()].ready() {
                        self.minions_to_torpor(&[acting]);
                    }
                    continue;
                }
                // Ally losing last life burns; blocked with no combat
                // (spec §6.5.2).
                cards::BlockRider::BlockerBurnsBloodOrLife(n) => {
                    if self.state.minions[blocker.index()].present() {
                        let a = self.action.as_ref().expect("its action");
                        let rides = |&&(_, card, _, mode): &&(MinionId, u16, _, u8)| {
                            cards::lookup(card).is_some_and(|d| {
                                d.modes[mode as usize]
                                    .effects
                                    .contains(&Effect::IfBlocks(r))
                            })
                        };
                        let &(_, card, copy, _) = a
                            .resolved_modifiers
                            .iter()
                            .find(rides)
                            .expect("its modifier");
                        let by = crate::notes::Source::Played { card, copy };
                        self.caused(Cause::Effect(by), |e| e.state.burn_blood(blocker, n));
                        let v = &self.state.minions[blocker.index()];
                        if v.is_ally() && v.blood == 0 {
                            self.lifeless(blocker);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                seat,
                of: theirs,
                purpose,
            });
        }
        // Blocker gone from rider oust ends blocked with no combat
        // (spec §6.5.2).
        if self.action.is_none() {
            return;
        }
        if !self.state.minions[blocker.index()].present() {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        self.failed_block_feeds();
        self.host_blocks_riders(acting, blocker);
        // Blocker burned by its own rider: blocked with no combat
        // (spec §6.5.2).
        if self.action.is_some() && !self.state.minions[blocker.index()].present() {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        // `end_on_block` ends action pre-resolution: no combat or diablerie
        // (PIB 20121216), no more plays (RTR 20180719).
        if self.action.as_ref().is_some_and(|a| a.end_on_block) {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Blocked(blocker);
        a.blocked_by.push(blocker);
        a.block_combat_canceled = a.no_combat_if_blocked;
        a.fresh_window();
        self.flow = Flow::Action;
        let a = self.action.as_mut().expect("action context");
        let placed: Vec<crate::combat::Held> = a
            .put_on_acting_if_blocks
            .iter()
            .copied()
            .filter(|h| h.minion == blocker)
            .collect();
        a.put_on_acting_if_blocks.retain(|h| h.minion != blocker);
        // Gone from the ash heap by the block, no effect (ANK 20220805).
        for h in placed {
            if self.state.seats[h.seat.index()].ash.contains(&h.card) {
                self.place_held(h, acting);
            }
        }
        // `OnActingIfBlocked` enters play free pre-combat; no-op if duplicate
        // (LSJ 20090601).
        let a = self.action.as_ref().expect("action context");
        if let Some(play) = a.card.filter(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                d.modes[p.mode as usize]
                    .effects
                    .contains(&Effect::OnActingIfBlocked)
            })
        }) {
            let name = LIBRARY[play.card as usize].name;
            if !a.card_entered_play
                && self.state.minions[acting.index()].present()
                && !self.state.holds_a(acting, cards::Holding::Named(name))
            {
                let seat = a.seat;
                self.put_retainer(seat, acting, play, true);
                self.action.as_mut().expect("action").card_entered_play = true;
            }
        }
    }

    /// Fail an already-successful block, restoring lock and continuing with
    /// declines standing (ANK 20190116; advanced rules §3.3; RTR 20080808).
    pub(super) fn fail_block(&mut self, a: &mut ActionCtx) {
        let ActionState::Blocked(b) = a.state else {
            return;
        };
        if a.blocker_was_unlocked {
            self.state.minions[b.index()].locked = false;
        }
        if a.blocked_by.last() == Some(&b) {
            a.blocked_by.pop();
        }
        a.blocker = None;
        a.record_failed(&self.state, b, true);
        a.continued = true;
    }

    /// Younger blocker pays `younger_blocker_toll` or fails before block
    /// effects.
    fn younger_blocker_toll_fails(&mut self, blocker: MinionId) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        let n = a.younger_blocker_toll;
        let acting_seat = self.state.minions[a.acting.index()].owner;
        let st = &self.state;
        if n == 0
            || !st.minions[blocker.index()].is_vampire()
            || !st.younger_by(blocker, a.acting, acting_seat)
        {
            return false;
        }
        if st.minions[blocker.index()].blood >= n {
            self.state.burn_blood(blocker, n);
            return false;
        }
        let a = self.action.as_mut().expect("action context");
        a.attempt_failed(&self.state, false);
        self.flow = Flow::Action;
        true
    }

    pub(crate) fn combat_stand_in(&self, replaced: MinionId) -> Option<crate::state::CardId> {
        let st = &self.state;
        let seat = st.minions[replaced.index()].owner;
        st.in_play_layers()
            .filter(|l| l.modifier == cards::Modifier::TakesCombatOfOwnMinion)
            .map(|l| l.source)
            .find(|&c| {
                st.cards[c.index()].body.is_some_and(|o| {
                    let v = &st.minions[o.index()];
                    o != replaced && v.owner == seat && v.ready() && !v.locked
                })
            })
    }

    fn lock_instead_card(
        &self,
        acting: MinionId,
        blocker: MinionId,
    ) -> Option<crate::state::CardId> {
        let st = &self.state;
        if !st.minions[acting.index()].is_vampire()
            || st.sect_of(acting) != Some(crate::crypt::Sect::Camarilla)
            || !st.minions[blocker.index()].is_vampire()
        {
            return None;
        }
        let owner = st.minions[blocker.index()].owner;
        st.controlled_layers(owner)
            .find(|l| {
                l.modifier == cards::Modifier::LocksInsteadOfBlockerOfCamarilla
                    && !st.cards[l.source.index()].locked
            })
            .map(|l| l.source)
    }

    fn host_blocked_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[acting.index()].owner;
        let mut burns = Vec::new();
        let mut bleeds: Vec<(u8, CardId)> = Vec::new();
        let mut toll = 0;
        let mut toll_by = crate::notes::Source::Minion(acting);
        let on = |c: &CardInPlay| c.host == Some(acting);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::HostBlocked, &at) {
            for e in r.effects {
                match *e {
                    Effect::BurnSelf => burns.push(id),
                    Effect::FramesBlocker => {
                        let framed = self.state.cards[id.index()].chosen.first().copied();
                        if let Some(a) = self.action.as_mut() {
                            a.framed = framed;
                        }
                        burns.push(id);
                    }
                    Effect::HostBurnBlood(n) => bleeds.push((n, id)),
                    Effect::BlockerBurnsBlood { n, younger_only } => {
                        let v = &self.state.minions[blocker.index()];
                        if v.is_vampire()
                            && (!younger_only || self.state.younger_than(blocker, acting))
                        {
                            let card = Cause::Effect(crate::notes::Source::Card(id));
                            self.caused(card, |e| e.state.burn_blood(blocker, n));
                        }
                    }
                    Effect::BurnSelfIfControllerBlocks => {
                        if self.state.minions[blocker.index()].owner
                            == self.state.card_controller(id)
                        {
                            burns.push(id);
                        }
                    }
                    Effect::BlockerControllerBurnsPool(n) => {
                        toll += n;
                        toll_by = crate::notes::Source::Card(id);
                        if let Some(a) = self.action.as_mut() {
                            a.host_card_applied = true;
                        }
                    }
                    Effect::HostControllerBurnsPool(n) => {
                        let mut loss = vec![0i32; self.state.seats.len()];
                        loss[seat.index()] = n as i32;
                        self.burn_pool_batch(&loss);
                    }
                    other => unreachable!("not a host-blocked rider effect: {other:?}"),
                }
            }
        }
        for (id, _) in self.fired_riders(Hook::ChosenMinionBlocked, &HookAt::ANY) {
            let c = &self.state.cards[id.index()];
            let seat = self.state.card_controller(id);
            if !c.locked && c.chosen.first() == Some(&acting) {
                self.interrupts
                    .push(crate::draws::Interrupt::MayLockForBlood { seat, card: id });
            }
        }
        let mut burn_acting = false;
        if self.state.minions[acting.index()].is_vampire() {
            for (id, r) in self.fired_riders(Hook::OwnVampireBlocked, &HookAt::of(seat)) {
                for e in r.effects {
                    match *e {
                        Effect::BurnSelf => burns.push(id),
                        Effect::BurnActingMinion => burn_acting = true,
                        other => unreachable!("not an own-blocked rider effect: {other:?}"),
                    }
                }
            }
        }
        let any = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::ANY
        };
        for (id, r) in self.fired_riders(Hook::VampireBlocked, &any) {
            for e in r.effects {
                match *e {
                    Effect::ClearCounters => self.state.cards[id.index()].counters = 0,
                    Effect::BurnActingMinion => burn_acting = true,
                    other => unreachable!("not a vampire-blocked rider effect: {other:?}"),
                }
            }
        }
        if let Some(a) = self.action.as_mut() {
            let st = &self.state;
            burns.extend(
                std::mem::take(&mut a.burn_if_blocked)
                    .into_iter()
                    .filter(|c| st.cards[c.index()].present()),
            );
        }
        for id in burns {
            self.burn_card_in_play(id);
        }
        if burn_acting && self.state.minions[acting.index()].in_play {
            self.burn_minion(acting);
        }
        for (n, id) in bleeds {
            let card = Cause::Effect(crate::notes::Source::Card(id));
            if self.caused(card, |e| e.state.burn_blood_or_life(acting, n)) {
                self.lifeless(acting);
            }
        }
        for r in self.printed_riders(acting, Hook::HostBlocked, None) {
            if r.requires.contains(&Requirement::BlockedByOlder)
                && !self.state.younger_than(acting, blocker)
            {
                continue;
            }
            let untitled = r.requires.iter().any(|q| match *q {
                Requirement::BlockerTitleIn(classes) => {
                    let t = self.state.title_of(blocker);
                    !classes.iter().any(|c| c.matches(t))
                }
                _ => false,
            });
            if untitled {
                continue;
            }
            if r.requires.contains(&Requirement::IsHunt)
                && !self.action.as_ref().is_some_and(|a| a.is_hunt())
            {
                continue;
            }
            if r.requires.contains(&Requirement::IsBleed)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.kind == ActionKind::Bleed)
            {
                continue;
            }
            if r.requires.contains(&Requirement::IsPolitical)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.kind == ActionKind::Political)
            {
                continue;
            }
            for e in r.effects {
                match *e {
                    Effect::SkipNextUnlock => self.state.minions[acting.index()].skip_unlock = true,
                    // Printed blocker blood burn applies to vampires
                    // (TOM 19951215-1, RTR 19960530).
                    Effect::BlockerBurnsBlood { n, .. } => {
                        if self.state.minions[blocker.index()].is_vampire() {
                            let own = Cause::Effect(crate::notes::Source::Minion(acting));
                            self.caused(own, |e| e.state.burn_blood(blocker, n));
                        }
                    }
                    Effect::EnvironmentalDamageBeforeRange(n) => {
                        if let Some(a) = self.action.as_mut() {
                            a.blocked_env_before_range += n;
                        }
                    }
                    Effect::HostBurnBlood(n) => {
                        let own = Cause::Effect(crate::notes::Source::Minion(acting));
                        if self.caused(own, |e| e.state.burn_blood_or_life(acting, n)) {
                            self.lifeless(acting);
                        }
                    }
                    Effect::BlockerControllerBurnsPool(n) => {
                        toll += n;
                        toll_by = crate::notes::Source::Minion(acting);
                    }
                    Effect::PreyAshToLibraryTop => {
                        let prey = self.state.prey(self.state.minions[acting.index()].owner);
                        self.interrupts
                            .push(crate::draws::Interrupt::AshToLibraryTop {
                                seat: prey,
                                left: 1,
                                filter: cards::CardFilter::Any,
                                bottom: false,
                                up_to: true,
                                discarded: false,
                            });
                    }
                    other => unreachable!("not a host-blocked rider effect: {other:?}"),
                }
            }
        }
        self.caused(Cause::Effect(toll_by), |e| {
            e.blocker_controller_burns(blocker, toll)
        });
    }

    /// Burn blocker controller's pool on block; ousting them skips combat
    /// (spec §6.5.2).
    fn blocker_controller_burns(&mut self, blocker: MinionId, n: u8) {
        if n == 0 {
            return;
        }
        let mut loss = vec![0; self.state.seats.len()];
        loss[self.state.minions[blocker.index()].owner.index()] = n as i32;
        self.burn_pool_batch(&loss);
    }

    fn host_blocks_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[blocker.index()].owner;
        let mut gains = Vec::new();
        let on = |c: &CardInPlay| c.bearer() == Some(blocker);
        let at = HookAt {
            acting: Some((seat, acting)),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::HostBlocks, &at) {
            // Rider uses share the turn's ability records, past the card's
            // abilities.
            let def = cards::lookup(self.state.cards[id.index()].card).expect("definition");
            let ri = def.riders.iter().position(|o| std::ptr::eq(o, r));
            let key = cards::AbilitySource::Card(id).use_key(128 + ri.expect("its rider") as u8);
            if r.requires.contains(&cards::Requirement::OncePerTurn)
                && self.state.turn_uses.contains(&key)
            {
                continue;
            }
            gains.push((key, id, r.effects));
        }
        for r in self.printed_riders(blocker, Hook::HostBlocks, None) {
            for e in r.effects {
                match *e {
                    Effect::AddHostBlood(n) => {
                        let by = Cause::Effect(crate::notes::Source::Minion(blocker));
                        self.caused(by, |e| e.state.gain_blood(blocker, n));
                    }
                    other => unreachable!("not a host-blocks printed effect: {other:?}"),
                }
            }
        }
        for (key, id, effects) in gains {
            self.state.turn_uses.push(key);
            let by = Cause::Effect(crate::notes::Source::Card(id));
            for e in effects {
                match *e {
                    Effect::AddHostBlood(n) => {
                        self.caused(by, |e| e.state.gain_blood(blocker, n));
                    }
                    Effect::BurnSelf => {
                        if self.state.minions[blocker.index()].present() {
                            self.caused(by, |e| e.burn_minion(blocker));
                        }
                    }
                    Effect::ActingBurnsBloodOrLife(n) => {
                        self.caused(by, |e| e.state.burn_blood(acting, n));
                        let v = &mut self.state.minions[acting.index()];
                        if v.is_ally() && v.blood == 0 {
                            self.lifeless(acting);
                        }
                    }
                    // Queued block combat riders apply after as-announced
                    // setters (PIB 20120214).
                    Effect::BlockedCombatRider(r) => {
                        if let Some(a) = self.action.as_mut() {
                            a.block_riders.push((blocker, r, &[]));
                        }
                    }
                    other => unreachable!("not a host-blocks rider effect: {other:?}"),
                }
            }
        }
        // Acting gone pre-combat ends action without locking blocker (RBK
        // resolve-the-action).
        if !self.state.minions[acting.index()].in_play {
            let was_unlocked = self.action.as_ref().is_some_and(|a| a.blocker_was_unlocked);
            if was_unlocked && self.state.minions[blocker.index()].present() {
                self.state.minions[blocker.index()].locked = false;
            }
        }
    }

    /// Move blood from failed Sabbat-blockers to predator's bishop once
    /// blocks close without their block (LSJ 20001219).
    fn failed_block_feeds(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(cards::Stat::FailedBlockBloodToPredatorsBishop) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let acting = &st.minions[a.acting.index()];
        if !acting.is_vampire() || st.sect_of(a.acting) != Some(crate::crypt::Sect::Sabbat) {
            return;
        }
        let mut fed: Vec<(MinionId, u8)> = Vec::new();
        for &(m, _) in &a.failed_attempts {
            if a.blocked_by.contains(&m)
                || a.failed_block_fed.contains(&m)
                || fed.iter().any(|&(f, _)| f == m)
                || !st.minions[m.index()].present()
            {
                continue;
            }
            let n = st.printed_mod(
                m,
                cards::Stat::FailedBlockBloodToPredatorsBishop,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                fed.push((m, n as u8));
            }
        }
        for (m, n) in fed {
            self.action
                .as_mut()
                .expect("action context")
                .failed_block_fed
                .push(m);
            let seat = self.state.minions[m.index()].owner;
            let of = self.state.predator(seat);
            let purpose = crate::draws::MinionPurpose::BloodToBishopNotFull { from: m, n };
            if self.state.minions[m.index()].blood > 0
                && !self.minion_of_options(seat, of, purpose).is_empty()
            {
                self.interrupts
                    .push(crate::draws::Interrupt::MinionOf { seat, of, purpose });
            }
        }
    }

    /// Burn blood/life per failed attempt before resolution, counting retries
    /// (ANK 20171017).
    pub(super) fn failed_blockers_burn(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(cards::Stat::FailedBlockerBurns) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let mut burns: Vec<(MinionId, u8)> = Vec::new();
        for &(m, _) in &a.failed_attempts {
            if !st.minions[m.index()].present() {
                continue;
            }
            let ctx = crate::state::PrintedCtx {
                opponent: Some(m),
                ..a.printed_ctx(st, None)
            };
            let n = st.printed_mod(a.acting, cards::Stat::FailedBlockerBurns, ctx);
            if n > 0 {
                burns.push((m, n as u8));
            }
        }
        let by = Cause::Effect(crate::notes::Source::Minion(a.acting));
        for (m, n) in burns {
            if !self.state.minions[m.index()].present() {
                continue;
            }
            if self.caused(by, |e| e.state.burn_blood_or_life(m, n)) {
                self.lifeless(m);
            }
        }
    }

    /// Burn blood once at action end for blocked/failed actions (fizzles
    /// succeed, LSJ 20090826) or failed block attempts.
    pub(super) fn unsuccessful_attempt_burns(&mut self) {
        let st = &self.state;
        if !st.printed_in_play(Stat::BurnsAfterUnsuccessfulAttempt) {
            return;
        }
        let a = self.action.as_ref().expect("action context");
        let failed_action = matches!(a.outcome, Some(Outcome::Blocked | Outcome::Failed));
        let mut who: Vec<MinionId> = a
            .failed_attempts
            .iter()
            .map(|&(m, _)| m)
            .filter(|m| !a.blocked_by.contains(m))
            .chain(failed_action.then_some(a.acting))
            .collect();
        who.sort_unstable_by_key(|m| m.0);
        who.dedup();
        let burns: Vec<(MinionId, u8)> = who
            .into_iter()
            .filter(|&m| st.minions[m.index()].present())
            .filter_map(|m| {
                let n = st.printed_mod(
                    m,
                    Stat::BurnsAfterUnsuccessfulAttempt,
                    crate::state::PrintedCtx::default(),
                );
                (n > 0).then_some((m, n as u8))
            })
            .collect();
        for (m, n) in burns {
            let by = Cause::Effect(crate::notes::Source::Minion(m));
            self.caused(by, |e| e.state.burn_blood(m, n));
        }
    }

    /// Burn `doomed_blockers` at action end as a rule burn, preserving
    /// `burned_owners` (ANK 20181022).
    pub(super) fn ally_blocker_burns(&mut self) {
        let a = self.action.as_ref().expect("action context");
        if a.doomed_blockers.is_empty() {
            return;
        }
        let doomed = a.doomed_blockers.clone();
        let burned = a.burned_owners.len();
        for b in doomed {
            if self.state.minions[b.index()].present() {
                self.burn_minion(b);
            }
        }
        if let Some(a) = self.action.as_mut() {
            a.burned_owners.truncate(burned);
        }
    }
}
