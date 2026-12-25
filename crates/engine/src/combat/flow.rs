//! Combat start, step requests, applying choices, advancing steps, and tolls.

use super::ctx::{first_round_vs, init_side, poll};
use super::side::StrikeSnap;
use super::{round_maneuver, Bank, CombatCtx, CombatNote, Held, Range, Side, Step};
use crate::cards::{self, Effect, StrikeKind, Window};
use crate::decision::{Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::{Label, LIBRARY};
use crate::notes::{Cause, Source};
use crate::plays::ModeLayers;
use crate::state::CardId;
use crate::window::OrderedWindow;

impl Engine {
    /// Block-initiated combat: `opposing` is only marked as a blocker if it
    /// actually blocked (spec §2.1.1).
    pub(crate) fn start_combat(&mut self, acting: MinionId, opposing: MinionId) {
        self.begin_combat(acting, opposing, false);
        let blocked = self.action.as_ref().is_some_and(|a| {
            a.state == crate::actions::ActionState::Blocked(opposing) && a.blocker == Some(opposing)
        });
        if let Some(c) = self.combat.as_mut().filter(|_| blocked) {
            c.blocker = Some(opposing);
        }
        // Triggered on combat start and kept even if the ally leaves play
        // (D33, spec §2.5.3).
        if blocked
            && self.state.minions[opposing.index()].is_ally()
            && self.state.printed_mod(
                acting,
                crate::cards::Stat::AllyBlockerBurnsAtActionEnd,
                crate::state::PrintedCtx::default(),
            ) > 0
        {
            if let Some(a) = self.action.as_mut() {
                if !a.doomed_blockers.contains(&opposing) {
                    a.doomed_blockers.push(opposing);
                }
            }
        }
        if blocked
            && self
                .state
                .bears(opposing, crate::cards::Modifier::BlockerPlaysSuperiorCombat)
        {
            self.state.block_combatant.0 = Some(opposing);
        }
    }

    /// Combat started after action resolution: not a block combat, so
    /// `held_at_block` is cleared (LSJ 20010813, ANK 20200115).
    pub(crate) fn start_combat_after_resolution(&mut self, acting: MinionId, opposing: MinionId) {
        self.begin_combat(acting, opposing, false);
        if let Some(c) = self.combat.as_mut() {
            c.after_resolution = true;
            c.held_at_block.clear();
        }
    }

    /// Enter combat at action resolution; returns false if a held oust
    /// resolves first.
    pub(crate) fn start_combat_at_resolution(
        &mut self,
        acting: MinionId,
        opposing: MinionId,
    ) -> bool {
        if self.release_held_oust() {
            return false;
        }
        self.begin_combat(acting, opposing, true);
        true
    }

    pub(super) fn begin_combat(
        &mut self,
        acting: MinionId,
        opposing: MinionId,
        at_resolution: bool,
    ) {
        let natural = [acting, opposing];
        let [first, second] = self.state.combat_order(acting, opposing);
        let start_blood = [first, second].map(|m| self.state.minions[m.index()].blood);
        // "None of your minions enter combat" (rulebook "Withdrawing from
        // the Game").
        for m in [acting, opposing] {
            let owner = self.state.minions[m.index()].owner;
            self.state.seats[owner.index()].withdrawal.r#break();
            self.profiles[owner.index()].reset_draws_since_combat();
        }
        // A minion with a pending combat stand-in runs entry riders only if
        // the swap is declined.
        let stand_in = self.rush_stand_in(acting, opposing, at_resolution);
        let entering: Vec<MinionId> = [acting, opposing]
            .into_iter()
            .filter(|&m| stand_in.is_none_or(|(_, _, _, replaced)| m != replaced))
            .collect();
        for &m in &entering {
            self.printed_entry_riders(m);
        }
        for &m in &entering {
            let on = |c: &crate::state::CardInPlay| c.by == Some(m);
            for (id, r) in
                self.fired_riders(cards::Hook::ByEntersCombat, &crate::plays::HookAt::on(&on))
            {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, cards::Hook::ByEntersCombat);
                }
            }
        }
        // Hosted entry riders fire each new combat (ANK 20230527).
        let mut burn_entering = Vec::new();
        for &m in &entering {
            if self.card_entry_riders(m) {
                burn_entering.push(m);
            }
        }
        // Set before side initialization reads in-combat modifiers.
        self.state.combatants = Some([first, second]);
        let st = &self.state;
        let mut sides = [
            Side::new(first, st.minions[first.index()].owner),
            Side::new(second, st.minions[second.index()].owner),
        ];
        for (i, s) in sides.iter_mut().enumerate() {
            let opponent = if i == 0 { second } else { first };
            init_side(st, self.action.as_ref(), s, opponent, true);
            if !at_resolution && s.minion == acting {
                if let Some(a) = self
                    .action
                    .as_mut()
                    .filter(|a| a.acting == acting && a.blocker == Some(opposing))
                {
                    s.pre_range_environmental = std::mem::take(&mut a.blocked_env_before_range);
                }
            }
        }
        // Count the turn's first vampire block combat even if no modifier is
        // in play yet (LSJ 20050215).
        let block_combat = !at_resolution
            && self
                .action
                .as_ref()
                .is_some_and(|a| a.acting == acting && a.blocker == Some(opposing))
            && st.minions[acting.index()].is_vampire()
            && st.minions[opposing.index()].is_vampire();
        if block_combat && st.vampire_block_combat_turn != Some(st.turn) {
            if st
                .global(crate::cards::Modifier::NoCombatEndsFirstBlockCombat)
                .is_some()
            {
                for s in &mut sides {
                    s.no_combat_ends_round = Some(1);
                }
            }
            self.state.vampire_block_combat_turn = Some(self.state.turn);
        }
        let ring = self.state.clockwise_from(sides[0].seat);
        let order = poll(&sides, &ring);
        self.state.combatants = Some([first, second]);
        let st = &self.state;
        let held_at_block = if at_resolution {
            Vec::new()
        } else {
            st.equipment_on(opposing)
        };
        let anathema_seen = [
            self.state.minions[first.index()].blood,
            self.state.minions[second.index()].blood,
        ];
        let contracts = (0..st.cards.len())
            .map(|k| CardId(k as u32))
            .filter_map(|id| {
                let c = &st.cards[id.index()];
                let host = c.host.filter(|&h| h == acting || h == opposing)?;
                (c.present() && LIBRARY[c.card as usize].labels.contains(&Label::Contract))
                    .then(|| (host, id, c.chosen.clone()))
            })
            .collect();
        self.combat = Some(CombatCtx {
            sides,
            start_blood,
            ring,
            natural,
            anathema_seen,
            round: 1,
            step: Step::BeforeRange,
            window: OrderedWindow::new(order),
            held_at_block,
            at_resolution,
            contracts,
            ..Default::default()
        });
        if let Some(r) = self
            .action
            .as_ref()
            .filter(|a| a.acting == acting || a.acting == opposing)
            .and_then(|a| a.acting_range)
        {
            let c = self.combat.as_mut().expect("combat");
            c.default_range = Some(r);
            c.range = r;
            c.range_set = true;
            c.range_by_default = true;
        }
        self.flow = Flow::Combat;
        self.note(CombatNote::Begins {
            minions: [acting, opposing],
        });
        self.freeze_auspex_foes();
        self.bar_small_foes_first_round();
        if stand_in.is_none() {
            self.turnips_move([acting, opposing]);
        }
        if !burn_entering.is_empty() {
            self.lost_together(|e| {
                for &m in &burn_entering {
                    if e.state.minions[m.index()].present() {
                        e.burn_minion(m);
                    }
                }
            });
            if self.combat.is_some() {
                self.end_combat_now();
            }
        }
        if let Some((seat, card, acting, replaced)) = stand_in.filter(|_| self.combat.is_some()) {
            self.interrupts
                .push(crate::draws::Interrupt::CombatStandIn {
                    seat,
                    card,
                    acting,
                    replaced,
                });
        }
    }

    fn printed_entry_riders(&mut self, m: MinionId) {
        let owner = self.state.minions[m.index()].owner;
        for r in self.printed_riders(m, crate::cards::Hook::HostEntersCombat, None) {
            if r.requires.contains(&crate::cards::Requirement::BlocksOlder)
                && !self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.blocker == Some(m) && self.state.younger_than(m, a.acting))
            {
                continue;
            }
            for e in r.effects {
                match *e {
                    crate::cards::Effect::DiscardAtRandom(n) => {
                        let k = (n as usize).min(self.state.seats[owner.index()].hand.len());
                        self.discard_at_random(owner, k);
                        self.replace(owner, k, None);
                    }
                    crate::cards::Effect::DrawThenDiscardDown(n) => {
                        for _ in 0..n {
                            self.offer_extra_draw(
                                owner,
                                crate::draws::DrawSource::Vampire(m),
                                false,
                                0,
                            );
                        }
                    }
                    other => unreachable!("not an enters-combat effect: {other:?}"),
                }
            }
        }
    }

    /// Fire hosted `HostEntersCombat` riders on `m` (ANK 20230527); returns
    /// true if any burns `m`.
    fn card_entry_riders(&mut self, m: MinionId) -> bool {
        let on = |c: &crate::state::CardInPlay| c.host == Some(m);
        let fired = self.fired_riders(
            crate::cards::Hook::HostEntersCombat,
            &crate::plays::HookAt::on(&on),
        );
        let mut burns = false;
        for (id, r) in fired {
            for &e in r.effects {
                if e == crate::cards::Effect::BurnHostMinion {
                    burns = true;
                    continue;
                }
                self.apply_rider_effect(id, e, crate::cards::Hook::HostEntersCombat);
            }
        }
        burns
    }

    fn rush_stand_in(
        &self,
        acting: MinionId,
        opposing: MinionId,
        at_resolution: bool,
    ) -> Option<(SeatId, CardId, MinionId, MinionId)> {
        let a = self.action.as_ref()?;
        // Block stand-ins are asked before combat begins so blocker riders
        // lapse while acting riders carry (ANK 20200714).
        if !at_resolution && a.blocker == Some(opposing) {
            return None;
        }
        let replaced = if a.acting == acting {
            opposing
        } else if a.acting == opposing {
            acting
        } else {
            return None;
        };
        let card = self.combat_stand_in(replaced)?;
        Some((
            self.state.minions[replaced.index()].owner,
            card,
            a.acting,
            replaced,
        ))
    }

    pub(crate) fn in_combat(&self, m: MinionId) -> bool {
        self.combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
    }

    /// Replace side `i`'s combatant with `m` and re-key combat order.
    pub(super) fn swap_combatant(&mut self, i: usize, m: MinionId) {
        let c = self.combat.as_mut().expect("combat context");
        let old = c.sides[i].minion;
        let opponent = c.sides[1 - i].minion;
        let mut side = Side::new(m, c.sides[i].seat);
        init_side(
            &self.state,
            self.action.as_ref(),
            &mut side,
            opponent,
            c.round == 1,
        );
        c.sides[i] = side;
        // Before round 1 range, recompute opponent-dependent bonuses against
        // `m`; later swaps keep already-banked bonuses.
        if c.round == 1 && c.step == Step::BeforeRange {
            let stay = &mut c.sides[1 - i];
            let st = &self.state;
            stay.combat_presses = stay
                .combat_presses
                .saturating_sub(st.combat_presses_of(stay.minion, old))
                + st.combat_presses_of(stay.minion, m);
            (stay.round_maneuver, stay.round_maneuver_or_press) =
                first_round_vs(st, stay.minion, m);
        }
        let blood = self.state.minions[m.index()].blood;
        c.anathema_seen[i] = blood;
        c.start_blood[i] = blood;
        for n in &mut c.natural {
            if *n == old {
                *n = m;
            }
        }
        c.contracts.retain(|&(host, _, _)| host != old);
        let st = &self.state;
        c.contracts.extend((0..st.cards.len()).filter_map(|k| {
            let id = CardId(k as u32);
            let card = &st.cards[id.index()];
            (card.host == Some(m)
                && card.present()
                && LIBRARY[card.card as usize]
                    .labels
                    .contains(&Label::Contract))
            .then(|| (m, id, card.chosen.clone()))
        }));
        self.state.combatants = Some([c.sides[0].minion, c.sides[1].minion]);
        self.reorder_combat();
    }

    pub(crate) fn settle_rush_stand_in(&mut self, replaced: MinionId, by: Option<MinionId>) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Some(i) = c.side_of_minion(replaced) else {
            return;
        };
        let entering = by.unwrap_or(replaced);
        if let Some(o) = by {
            self.swap_combatant(i, o);
        }
        self.printed_entry_riders(entering);
        let burns = self.card_entry_riders(entering);
        let pair = self
            .combat
            .as_ref()
            .map(|c| [c.sides[0].minion, c.sides[1].minion]);
        self.freeze_auspex_foes();
        self.bar_small_foes_first_round();
        if let Some(pair) = pair {
            self.turnips_move(pair);
        }
        if burns {
            self.lost_together(|e| {
                if e.state.minions[entering.index()].present() {
                    e.burn_minion(entering);
                }
            });
            if self.combat.is_some() {
                self.end_combat_now();
            }
        }
    }

    /// Move `MovesAsCombatBegins` cards with 1 blood/life (LSJ 20080704);
    /// Anarchs choose a new host (LSJ 20080704).
    fn turnips_move(&mut self, pair: [MinionId; 2]) {
        // Read for both first: one moved is not moved back.
        let turnips: Vec<(MinionId, MinionId, CardId)> = (0..2)
            .flat_map(|i| {
                let (from, to) = (pair[i], pair[1 - i]);
                self.state
                    .borne(from)
                    .filter(|l| l.modifier == cards::Modifier::MovesAsCombatBegins)
                    .map(move |l| (from, to, l.source))
                    .collect::<Vec<_>>()
            })
            .collect();
        for (from, to, card) in turnips {
            if self.state.minions[from.index()].blood > 0 {
                let moved = Cause::Effect(Source::Card(card));
                let last = self.caused(moved, |e| {
                    let last = e.state.burn_blood_or_life(from, 1);
                    let b = e.state.minions[to.index()].blood + 1;
                    e.state.set_blood(to, b);
                    last
                });
                if last {
                    self.lifeless(from);
                }
            }
            if self.state.sect_of(to) == Some(crate::crypt::Sect::Anarch) {
                let seat = self.state.minions[to.index()].owner;
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat,
                    of: seat,
                    purpose: crate::draws::MinionPurpose::MoveOntoAny(card, to),
                });
            } else {
                self.state.set_host(card, to);
            }
        }
    }

    /// Freeze round-1 maneuvers/strikes for opposing vampires that played
    /// Auspex this action; re-checked on each play.
    pub(crate) fn freeze_auspex_foes(&mut self) {
        let (Some(c), Some(a)) = (self.combat.as_mut(), self.action.as_ref()) else {
            return;
        };
        if c.round != 1 {
            return;
        }
        for i in 0..2 {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            if self.state.minions[m.index()].is_vampire()
                && a.disciplines_played.contains(&(m, "aus"))
                && self
                    .state
                    .borne(foe)
                    .any(|l| l.modifier == cards::Modifier::FreezesAuspexFoeFirstRound)
            {
                c.sides[i].frozen_round = Some(1);
            }
        }
    }

    /// Bar round-1 strikes (and their maneuvers, LSJ 20001126) for opposing
    /// vampires up to capacity `n`.
    pub(crate) fn bar_small_foes_first_round(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        if c.round != 1 {
            return;
        }
        for i in 0..2 {
            let (m, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
            let foe_owner = self.state.minions[foe.index()].owner;
            let small = |n: u8| {
                self.state
                    .capacity_by(m, foe_owner)
                    .is_some_and(|cap| cap <= n)
            };
            if self.state.minions[m.index()].is_vampire()
                && self.state.borne(foe).any(|l| {
                    matches!(l.modifier,
                        cards::Modifier::FoesUpToCapacityNoStrikeFirstRound(n) if small(n))
                })
            {
                c.sides[i].no_strike_round = Some(1);
            }
        }
    }

    pub(crate) fn note(&mut self, n: CombatNote) {
        // A pair's note still waiting for a held strike: out before the end.
        let waiting = matches!(n, CombatNote::Ends { .. })
            .then(|| self.held_note.take())
            .flatten();
        for n in waiting.into_iter().chain([n]) {
            self.push_note(crate::notes::Note::Combat(n));
        }
    }

    /// Insert note `n` at `at` if notes have not drained since.
    pub(super) fn insert_note(&mut self, at: Option<(usize, u64)>, n: CombatNote) {
        let drained = self.notes_drained;
        match (self.notes.as_mut(), at) {
            (Some(notes), Some((at, d))) if d == drained && at <= notes.len() => {
                notes.insert(at, crate::notes::Note::Combat(n))
            }
            _ => self.note(n),
        }
    }

    pub(super) fn note_at(&self) -> Option<(usize, u64)> {
        self.notes.as_ref().map(|n| (n.len(), self.notes_drained))
    }

    /// Post-damage-loss window, open only when a combatant holds a card
    /// requiring `OpponentJustLostToDamage` (rules-qa 124.235).
    fn marking_request(&self, c: &CombatCtx) -> Option<DecisionRequest> {
        let seat = c.window.current()?;
        let marks = |seat| {
            let hand = self.virtual_hand(seat);
            self.play_options(seat, &[Window::CombatUntimed], None)
                .into_iter()
                .filter(|o| match *o {
                    Choice::Play { card, mode, .. } => {
                        hand.get(card as usize).is_some_and(|&(lib, _)| {
                            cards::lookup(lib).is_some_and(|d| {
                                d.modes[mode as usize]
                                    .requires
                                    .contains(&cards::Requirement::OpponentJustLostToDamage)
                            })
                        })
                    }
                    _ => false,
                })
                .collect::<Vec<_>>()
        };
        let mut options = vec![Choice::Pass];
        if c.sides.iter().any(|s| !marks(s.seat).is_empty()) {
            options.extend(marks(seat));
            options.extend(self.any_impulse_options(seat));
        }
        Some(DecisionRequest::new(seat, c.label(), options))
    }

    /// Aims playable on the just-chosen strike, including maneuver-committed
    /// strikes (LSJ 20080409).
    fn aim_options(&self, seat: SeatId, windows: &[Window]) -> Vec<Choice> {
        let hand = self.virtual_hand(seat);
        self.play_options(seat, windows, None)
            .into_iter()
            .filter(|o| match *o {
                // Or ash-heap play cards, offered only with a playable aim
                // (rules-qa 122.215).
                Choice::Play { card, mode, .. } => {
                    hand.get(card as usize).is_some_and(|&(lib, _)| {
                        LIBRARY[lib as usize].labels.contains(&Label::Aim)
                            || cards::lookup(lib).is_some_and(|d| {
                                d.modes[mode as usize].effects.iter().any(|e| {
                                    matches!(
                                        e,
                                        Effect::PlayCombatFromAsh
                                            | Effect::PlayCombatFromOpposingAsh
                                    )
                                })
                            })
                    })
                }
                _ => false,
            })
            .chain(
                self.ability_options(seat, Window::CombatStrikeDeclaration)
                    .into_iter()
                    .filter(|o| match *o {
                        Choice::UseAbility {
                            source, ability, ..
                        } => source
                            .mode(&self.state, ability)
                            .requires
                            .contains(&cards::Requirement::NoAimYet),
                        _ => false,
                    }),
            )
            .collect()
    }

    pub(crate) fn library_play_due(&self) -> Option<(SeatId, Vec<Choice>)> {
        let c = self.combat.as_ref()?;
        let side = c.sides.iter().find(|s| s.library_aim.is_some())?;
        let hand = self.virtual_hand(side.seat);
        let options: Vec<Choice> = self
            .play_options(side.seat, &c.windows(), None)
            .into_iter()
            .filter(|o| {
                matches!(*o, Choice::Play { card, actor, .. }
                    if actor == Some(side.minion)
                        && hand.get(card as usize).map(|&(_, f)| f)
                            == Some(Some(crate::state::LIBRARY_PLAY)))
            })
            .collect();
        (!options.is_empty()).then_some((side.seat, options))
    }

    /// Swap in the side's second after the normal strike choice so it can
    /// choose its own strike, then restore the main side.
    fn second_turn(&mut self, i: usize) -> bool {
        let st = &self.state;
        let c = self.combat.as_mut().expect("combat context");
        if let Some((j, held, range)) = c.second_swap.take() {
            let second = std::mem::replace(&mut c.sides[j], *held);
            c.range = range;
            c.sides[j].second_strike = Some(Box::new(second));
            return false;
        }
        if c.pair != 0 || c.sides[i].second_strike.is_some() {
            return false;
        }
        let Some(w) = c.sides[i].second.filter(|&w| st.minions[w.index()].ready()) else {
            return false;
        };
        let seat = c.sides[i].seat;
        // End the combatant's own strike-undo span before the second chooses.
        let snap = StrikeSnap::of(c, i);
        if let Some(u) = c.strike_undo[i].as_mut() {
            u.post.get_or_insert(snap);
        }
        let held = std::mem::replace(&mut c.sides[i], Side::new(w, seat));
        let range = std::mem::replace(&mut c.range, Range::Close);
        c.second_swap = Some((i, Box::new(held), range));
        c.fresh_window(Step::ChooseStrike(i));
        true
    }

    /// Strike options for the active second (hand or melee weapon only, no
    /// aim).
    fn second_strike_request(&self, i: usize) -> Option<DecisionRequest> {
        let c = self.combat.as_ref().expect("combat context");
        let side = &c.sides[i];
        if side.chosen {
            return None;
        }
        let st = &self.state;
        let hand_or_melee =
            |k: &StrikeKind| matches!(k, StrikeKind::Hand { .. } | StrikeKind::Melee { .. });
        let fits = |mode: &cards::ModeDef, target: cards::Target| {
            mode.effects.iter().any(|e| match e {
                Effect::Strike(k) | Effect::CommittedStrike(k) => {
                    hand_or_melee(k) && target == cards::Target::None
                }
                Effect::WeaponStrikePlus(_) => {
                    matches!(target, cards::Target::Card(w) if st.melee_weapon(w))
                }
                _ => false,
            })
        };
        let mut options = vec![Choice::Pass, Choice::HandStrike];
        options.extend(
            self.play_options(side.seat, &c.windows(), None)
                .into_iter()
                .chain(self.ability_options(side.seat, Window::CombatStrikeDeclaration))
                .filter(|o| match *o {
                    Choice::Play {
                        card, mode, target, ..
                    } => cards::lookup(self.playable_card(side.seat, card))
                        .is_some_and(|d| fits(&d.modes[mode as usize], target)),
                    Choice::UseAbility {
                        source: cards::AbilitySource::Card(w),
                        ability,
                        target,
                        ..
                    } => {
                        st.cards[w.index()].host == Some(side.minion)
                            && st.melee_weapon(w)
                            && fits(cards::AbilitySource::Card(w).mode(st, ability), target)
                    }
                    _ => false,
                }),
        );
        Some(DecisionRequest::new(
            side.seat,
            WindowLabel::CombatStrike,
            options,
        ))
    }

    fn strike_request(
        &self,
        seat: SeatId,
        mut options: Vec<Choice>,
        retainers: Option<usize>,
    ) -> Option<DecisionRequest> {
        if options.is_empty() {
            return None;
        }
        // Unaffordable strike toll leaves only strike cards and pass
        // (LSJ 20090703; D3).
        let c = self.combat.as_ref().expect("combat context");
        if let Some(i) = c.side_of(seat) {
            let s = &c.sides[i];
            let blood = self.state.minions[s.minion.index()].blood;
            let printed = self.printed_strike_toll(i);
            if s.strike_toll + printed > blood {
                options.retain(|o| matches!(o, Choice::Pass | Choice::Play { .. }));
                if !options.contains(&Choice::Pass) {
                    options.insert(0, Choice::Pass);
                }
            } else if s.toll_for(None) + printed > blood {
                options.retain(|o| {
                    matches!(
                        o,
                        Choice::Pass | Choice::Play { .. } | Choice::StrikeCombatEnds
                    )
                });
                if !options.contains(&Choice::Pass) {
                    options.insert(0, Choice::Pass);
                }
            }
        }
        options.extend(self.any_impulse_options(seat));
        if let Some(i) = retainers {
            options = self.with_retainer_targets(i, options);
        }
        // Filter flight-barred strikes after retainer aims are added (LSJ
        // 20060509).
        let c = self.combat.as_ref().expect("combat context");
        if let Some(i) = c.side_of(seat) {
            if self.state.discipline_level(c.sides[1 - i].minion, "flight") > 0 {
                options.retain(|o| !self.strike_barred_against_flight(seat, o));
            }
        }
        Some(DecisionRequest::new(
            seat,
            WindowLabel::CombatStrike,
            options,
        ))
    }

    /// Pending ash-heap combat card play options (rules-qa 67.4).
    pub(crate) fn ash_play_due(&self) -> Option<(SeatId, Vec<Choice>)> {
        let c = self.combat.as_ref()?;
        let seat = c.sides.iter().map(|s| s.seat).find(|s| {
            let seat = &self.state.seats[s.index()];
            seat.ash_combat_play || seat.mirror_play.0.is_some()
        })?;
        let hand = self.virtual_hand(seat);
        let options = self.ash_plays_fit(seat, &hand, self.play_options(seat, &c.windows(), None));
        (!options.is_empty()).then_some((seat, options))
    }

    fn hobble_spares(&self, c: &CombatCtx, i: usize, maneuver: bool) -> bool {
        self.state
            .hobbled(c.sides[i].minion)
            .is_none_or(|only| c.spared_bank(i, maneuver, only).is_some())
    }

    /// First-round maneuver-or-press left, capped by live opposing stat.
    fn round_maneuver_or_press(&self, c: &CombatCtx, i: usize) -> u8 {
        let live = self.state.printed_mod(
            c.sides[i].minion,
            crate::cards::Stat::FirstRoundManeuverOrPress,
            crate::state::PrintedCtx {
                opponent: Some(c.sides[1 - i].minion),
                ..Default::default()
            },
        );
        c.sides[i].round_maneuver_or_press.min(live.max(0) as u8)
    }

    pub(crate) fn combat_request(&self) -> Option<DecisionRequest> {
        let c = self.combat.as_ref().expect("combat context");
        // Pending ash-heap or library play resolves directly without passing
        // impulse (owner 2026-10-12; rules-qa 67.4).
        if let Some((seat, options)) = self.ash_play_due().or_else(|| self.library_play_due()) {
            return Some(DecisionRequest::new(seat, c.label(), options));
        }
        if c.marking {
            return self.marking_request(c);
        }
        match c.step {
            Step::ChooseStrike(i) if c.second_swap.is_some() => self.second_strike_request(i),
            Step::ChooseStrike(i) => {
                let side = &c.sides[i];
                // Offer aims after a strike is chosen (owner 2026-10-11;
                // rules-qa 62.1).
                if side.chosen {
                    if side.strike.is_none() || side.aim > 0 || side.aim_declined || side.aim_played
                    {
                        return None;
                    }
                    let aims = self.aim_options(side.seat, &c.windows());
                    if aims.is_empty() {
                        return None;
                    }
                    let mut options = vec![Choice::Pass];
                    options.extend(aims);
                    return Some(DecisionRequest::new(
                        side.seat,
                        WindowLabel::CombatStrike,
                        options,
                    ));
                }
                // Committed strikes restrict options to that source, or none
                // if barred (spec §4.3.1).
                let committed = if c.pair == 0 {
                    side.committed
                } else {
                    side.additional_with
                };
                let forced = committed
                    .is_none()
                    .then(|| {
                        (c.range == Range::Close)
                            .then(|| {
                                self.state
                                    .borne(side.minion)
                                    .find(|l| l.modifier == cards::Modifier::CloseStrikesWithThis)
                                    .map(|l| l.source)
                            })
                            .flatten()
                    })
                    .flatten();
                let (c_pair, committed_ability) = (c.pair, side.committed_ability);
                if let Some(w) = committed.or(forced) {
                    // Also allow cards or abilities that strike through that
                    // weapon (LSJ 20090528-2-2).
                    let st = &self.state;
                    let through = |mode: &cards::ModeDef, t: cards::Target| {
                        t == cards::Target::Card(w)
                            && mode
                                .effects
                                .iter()
                                .any(|e| matches!(e, Effect::WeaponStrikePlus(_)))
                    };
                    let hand = &st.seats[side.seat.index()].hand;
                    let mut options: Vec<Choice> = self
                        .play_options(side.seat, &c.windows(), None)
                        .into_iter()
                        .chain(self.ability_options(side.seat, Window::CombatStrikeDeclaration))
                        .filter(|o| match *o {
                            Choice::UseAbility {
                                source: cards::AbilitySource::Card(c),
                                ability,
                                ..
                            } if c == w => {
                                c_pair > 0 || committed_ability.is_none_or(|a| a == ability)
                            }
                            Choice::UseAbility {
                                source,
                                ability,
                                target,
                                ..
                            } => through(source.mode(st, ability), target),
                            // Committed side may still swap strike order
                            // (advanced rules §4.3.1).
                            Choice::Play {
                                card, mode, target, ..
                            } => hand
                                .get(card as usize)
                                .and_then(|&h| cards::lookup(h))
                                .is_some_and(|d| {
                                    let m = &d.modes[mode as usize];
                                    through(m, target)
                                        || m.effects.contains(&Effect::OpponentChoosesStrikeFirst)
                                }),
                            _ => false,
                        })
                        .collect();
                    // Tolled or range-set commitments may still decline to
                    // strike (LSJ 20071017).
                    if c.pair > 0
                        || side.tolled()
                        || side.committed_range_set && self.printed_strike_toll(i) > 0
                    {
                        options.insert(0, Choice::Pass);
                    }
                    if committed.is_some() || !options.is_empty() {
                        return self.strike_request(side.seat, options, Some(i));
                    }
                }
                if c.pair > 0 && side.additional_only == Some(StrikeKind::BurnWeapon) {
                    let opposing = c.sides[1 - i].minion;
                    let mut options = Vec::new();
                    if !c.hand_only(i) {
                        options.extend(
                            self.state
                                .equipment_on(opposing)
                                .into_iter()
                                .filter(|&w| cards::is_weapon(self.state.cards[w.index()].card))
                                .map(|w| Choice::BurnWeaponStrike { weapon: w.0 }),
                        );
                    }
                    return self.strike_request(side.seat, options, None);
                }
                let only = if c.pair == 0 {
                    side.committed_card
                } else {
                    side.additional_only
                };
                if let Some(k) = only {
                    let evade = !self
                        .state
                        .strikes_only_dodge_or_ends(c.sides[i].minion, c.sides[1 - i].minion)
                        || matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. });
                    let usable = (!c.hand_only(i) || matches!(k, StrikeKind::Hand { .. })) && evade;
                    let mut options: Vec<Choice> = usable
                        .then_some(Choice::CommittedStrike)
                        .into_iter()
                        .collect();
                    // Committed side may still swap strike order (advanced
                    // rules §4.3.1).
                    if c.pair == 0 {
                        let hand = &self.state.seats[side.seat.index()].hand;
                        options.extend(
                            self.play_options(side.seat, &c.windows(), None)
                                .into_iter()
                                .filter(|o| match *o {
                                    Choice::Play { card, mode, .. } => hand
                                        .get(card as usize)
                                        .and_then(|&h| cards::lookup(h))
                                        .is_some_and(|d| {
                                            d.modes[mode as usize]
                                                .effects
                                                .contains(&Effect::OpponentChoosesStrikeFirst)
                                        }),
                                    _ => false,
                                }),
                        );
                    }
                    if side.tolled() || !evade {
                        options.push(Choice::Pass);
                    }
                    return self.strike_request(side.seat, options, None);
                }
                let only_evade = self
                    .state
                    .strikes_only_dodge_or_ends(c.sides[i].minion, c.sides[1 - i].minion);
                let mut options = vec![if only_evade {
                    Choice::Pass
                } else {
                    Choice::HandStrike
                }];
                // Tolled or optional-strike combatants may pass without a
                // committed strike (LSJ 20090528-2-2).
                let declines = self
                    .state
                    .bears(side.minion, cards::Modifier::BearerMayDeclineStrike);
                if !only_evade && (side.tolled() || self.printed_strike_toll(i) > 0 || declines) {
                    options.push(Choice::Pass);
                }
                if (side.combat_ends_round == Some(c.round) || side.combat_ends_any.is_some())
                    && side.no_combat_ends_round != Some(c.round)
                    && !side.no_combat_ends_combat
                    && !c.hand_only(i)
                    && !self
                        .state
                        .combat_ends_barred(c.sides[i].minion, c.sides[1 - i].minion)
                {
                    options.push(Choice::StrikeCombatEnds);
                }
                if let Some(k) = side.round_strike {
                    let evades = matches!(k, StrikeKind::Dodge | StrikeKind::CombatEnds { .. });
                    if (!c.hand_only(i) || matches!(k, StrikeKind::Hand { .. }))
                        && (!only_evade || evades)
                    {
                        options.push(Choice::RoundStrike { at: None });
                    }
                }
                options.extend(self.play_options(side.seat, &c.windows(), None));
                options.extend(self.ability_options(side.seat, Window::CombatStrikeDeclaration));
                if let Some(like) = side.additional_like.filter(|_| c.pair > 0) {
                    let hand = self.virtual_hand(side.seat);
                    options.retain(|o| match *o {
                        Choice::Play { card, mode, .. } => {
                            hand.get(card as usize).is_some_and(|&(lib, _)| {
                                let ctx = crate::state::PrintedCtx {
                                    card: Some((lib, mode)),
                                    ..Default::default()
                                };
                                self.state.printed_mod(side.minion, like, ctx) > 0
                            })
                        }
                        _ => false,
                    });
                    options.insert(0, Choice::Pass);
                }
                self.strike_request(side.seat, options, Some(i))
            }
            Step::Allocate { side, n, by, .. } => {
                let d = c.sides[side].pending;
                let lo = n.saturating_sub(d.normal);
                let hi = n.min(d.aggravated);
                Some(DecisionRequest::new(
                    by,
                    WindowLabel::CombatPreventionAllocation,
                    (lo..=hi).map(Choice::SetX).collect(),
                ))
            }
            Step::AllocateSource {
                lo_a,
                hi_a,
                lo_n,
                hi_n,
                by,
                ..
            } => Some(DecisionRequest::new(
                by,
                WindowLabel::CombatPreventionAllocation,
                (lo_a + lo_n..=hi_a + hi_n).map(Choice::SetX).collect(),
            )),
            Step::Prevent(i) => {
                let side = &c.sides[i];
                if !side.preventing
                    || (side.pending.total() == 0 && !c.retainer_damage_on(&self.state, i))
                {
                    return None;
                }
                let mut options = vec![Choice::Pass];
                // The round's allowance covers this minion only, not its
                // retainers.
                let free = c.preventable(i);
                let free_normal = side.pending.normal - side.hardened.min(side.pending.normal);
                // Enforce prevention Discipline restriction and Fortitude-proof
                // strike blocks (LSJ 20040812-2).
                let general = side.prevention_only_by.is_none();
                if (side.usable_round_prevent().is_some() || general && side.combat_prevents > 0)
                    && free > 0
                    || general
                        && (side.round_normal_prevents > 0 && free_normal > 0
                            || side.round_strike_prevents > 0 && side.strike_pending() > 0
                            || side.retainer_prevents > 0
                                && side.from_retainers > 0
                                && side.pending.normal > side.strike_damage.normal)
                {
                    options.push(Choice::UsePrevent);
                }
                options.extend(
                    self.impulse_options(side.seat, &c.windows())
                        .into_iter()
                        .filter(|o| !self.out_of_combat_ability(o)),
                );
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            Step::DamageLanding(i) => {
                let side = &c.sides[i];
                if side.landing_offered {
                    return None;
                }
                let w = Window::CombatDamageLanding;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(side.seat, &[w], None));
                options.extend(self.ability_options(side.seat, w));
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            Step::GoingToTorpor(i) => {
                let side = &c.sides[i];
                if side.torpor_offered {
                    return None;
                }
                // Only window-specific options; any-impulse ran during
                // prevention.
                let w = Window::CombatGoingToTorpor;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(side.seat, &[w], None));
                options.extend(self.ability_options(side.seat, w));
                Some(DecisionRequest::new(
                    side.seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            Step::OthersPrevent => {
                let seat = c.window.current()?;
                let mut options = vec![Choice::Pass];
                options.extend(
                    self.play_options(seat, &c.windows(), None)
                        .into_iter()
                        .filter(|o| match *o {
                            Choice::Play { actor, .. } => {
                                actor.is_some_and(|m| c.side_of_minion(m).is_none())
                            }
                            _ => true,
                        }),
                );
                for &w in &c.windows() {
                    options.extend(
                        self.ability_options(seat, w)
                            .into_iter()
                            .filter(|o| self.out_of_combat_ability(o)),
                    );
                }
                Some(DecisionRequest::new(
                    seat,
                    WindowLabel::CombatPrevention,
                    options,
                ))
            }
            // Only `CombatStrikeAnnounced` options; no general impulse here.
            Step::BetweenStrikes => {
                let seat = c.window.current()?;
                let w = Window::CombatStrikeAnnounced;
                let mut options = vec![Choice::Pass];
                options.extend(self.play_options(seat, &[w], None));
                options.extend(self.ability_options(seat, w));
                Some(DecisionRequest::new(seat, c.label(), options))
            }
            Step::AdditionalStrikes if c.round_over || !c.both_ready(&self.state) => None,
            _ => {
                let seat = c.window.current()?;
                let mut options = vec![Choice::Pass];
                let mut mandatory = false;
                match (c.step, c.side_of(seat)) {
                    (Step::DetermineRange, Some(i))
                        if (c.sides[i].maneuvers > 0
                            || c.sides[i].combat_maneuvers > 0
                            || c.sides[i].maneuver_or_press > 0
                            || self.round_maneuver_or_press(c, i) > 0
                            || round_maneuver(&self.state, c, i) > 0
                            || (c.sides[i].close_maneuvers > 0 && c.range == Range::Long)
                            || (c.sides[i].long_maneuvers > 0 && c.range == Range::Close)
                            || (c.sides[i].close_maneuver_blood > 0
                                && c.range == Range::Long
                                && self.state.minions[c.sides[i].minion.index()].blood
                                    >= c.sides[i].close_maneuver_blood)
                            || (c.sides[i].maneuver_blood > 0
                                && self.state.minions[c.sides[i].minion.index()].blood
                                    >= c.sides[i].maneuver_blood))
                            && c.last_maneuver != Some(i)
                            && c.may_maneuver(&self.state, i)
                            && self.hobble_spares(c, i, true) =>
                    {
                        options.push(Choice::UseManeuver);
                    }
                    (Step::BeforeRange, Some(i))
                        if c.round == 1
                            && (c.sides[i].strength_option > 0
                                || c.sides[i].end_option.is_some()) =>
                    {
                        if c.sides[i].strength_option > 0 {
                            options.push(Choice::GainStrength);
                        }
                        if c.sides[i].end_option.is_some() {
                            options.push(Choice::EndCombat);
                        }
                    }
                    (Step::Press, Some(i))
                        if c.last_press != Some(i)
                            && c.may_press(i)
                            && self.hobble_spares(c, i, false)
                            && !c.end_press_barred(&self.state, i)
                            && (c.sides[i].presses > 0
                                || c.sides[i].combat_presses > 0
                                || c.equip_combat_press(&self.state, i) > 0
                                || c.sides[i].maneuver_or_press > 0
                                || self.round_maneuver_or_press(c, i) > 0
                                || ((c.sides[i].continue_presses > 0
                                    || c.sides[i].combat_continue_presses > 0
                                    || c.sides[i].mandatory_press > 0
                                    || c.first_round_press(&self.state, i) > 0)
                                    && !c.press_continue)
                                || (c.sides[i].continue_press_blood > 0
                                    && !c.press_continue
                                    && self.state.minions[c.sides[i].minion.index()].blood
                                        >= c.sides[i].continue_press_blood)
                                || ((c.sides[i].end_presses > 0
                                    || c.first_round_end_press(&self.state, i) > 0)
                                    && c.press_continue)) =>
                    {
                        options.push(Choice::UsePress);
                        // Mandatory only while it can be used: to continue,
                        // with both combatants ready (spec §4.8).
                        mandatory = (c.sides[i].mandatory_press > 0
                            || c.first_round_press(&self.state, i) > 0)
                            && !c.press_continue
                            && c.both_ready(&self.state);
                    }
                    _ => {}
                }
                // Combat-long blood-unlock offer stays open in end-of-round too
                // (ANK 20180618).
                if let Some(i) = c.side_of(seat) {
                    let (m, n) = (c.sides[i].minion, c.sides[i].unlock_blood);
                    let v = &self.state.minions[m.index()];
                    if n > 0 && v.locked && v.ready() && v.blood >= n {
                        options.push(Choice::UnlockForBlood { minion: m });
                    }
                }
                options.extend(self.impulse_options(seat, &c.windows()));
                if mandatory {
                    // Mandatory press forbids passing while usable (spec
                    // §1.1.2); a press card used first defers it
                    // (spec §4.8).
                    options.retain(|o| *o != Choice::Pass);
                }
                Some(DecisionRequest::new(seat, c.label(), options))
            }
        }
    }

    pub(crate) fn combat_apply(&mut self, choice: &Choice) {
        self.flow = Flow::Combat;
        if let (
            Some((seat, _)),
            Choice::Play {
                card,
                mode,
                actor,
                target,
            },
        ) = (
            self.ash_play_due().or_else(|| self.library_play_due()),
            choice,
        ) {
            self.announce_play(seat, *card, *mode, *actor, *target, Flow::Combat);
            return;
        }
        let c = self.combat.as_mut().expect("combat context");
        if c.marking {
            let seat = c.window.current().expect("impulse holder");
            match *choice {
                Choice::Pass => c.window.pass(),
                Choice::Play {
                    card,
                    mode,
                    actor,
                    target,
                } => {
                    c.window.play();
                    self.announce_play(seat, card, mode, actor, target, Flow::Combat);
                }
                Choice::UseAbility {
                    source,
                    ability,
                    actor,
                    target,
                } => {
                    c.window.play();
                    self.use_ability(seat, source, ability, actor, target, Flow::Combat);
                }
                ref other => unreachable!("illegal choice {other:?} in Tracker's Mark's window"),
            }
            return;
        }
        let mut maneuver_paid = None;
        let mut unlocked_for = None;
        let mut weapon_due = None;
        let mut ended_taking: Option<Held> = None;
        let acting = match (c.step, choice) {
            (Step::ChooseStrike(i), Choice::StrikeCombatEnds) => {
                // Evaluate unlock condition live when the strike is chosen.
                let o = c.sides[1 - i].minion;
                let unlock = c.sides[i].combat_ends_any == Some(true)
                    && (self.state.minions[o.index()].is_ally()
                        || self.state.younger_than(o, c.sides[i].minion));
                c.sides[i].set_strike(Some(StrikeKind::CombatEnds { unlock }));
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::HandStrike) => {
                c.sides[i].set_strike(Some(StrikeKind::Hand { bonus: 0 }));
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::CommittedStrike) => {
                let k = if c.pair == 0 {
                    c.sides[i].committed_card.take()
                } else {
                    c.sides[i].additional_only.take()
                };
                match c.sides[i].committed_weapon.take().filter(|_| c.pair == 0) {
                    Some((w, n)) => {
                        let m = c.sides[i].minion;
                        let card = &self.state.cards[w.index()];
                        if card.present() && card.host == Some(m) {
                            weapon_due = Some((m, w, n));
                        } else {
                            c.sides[i].set_strike(None);
                            c.sides[i].chosen = true;
                        }
                    }
                    None => {
                        c.sides[i].set_strike(k);
                        c.sides[i].strike_play = c.sides[i]
                            .committed_card_play
                            .take()
                            .filter(|_| c.pair == 0);
                        c.sides[i].chosen = true;
                        // Granted additional strikes pay strike tolls (LSJ
                        // 20090529).
                        c.sides[i].toll_due = c.pair > 0;
                    }
                }
                None
            }
            (Step::ChooseStrike(i), Choice::BurnWeaponStrike { weapon }) => {
                c.sides[i].set_strike(Some(StrikeKind::BurnWeapon));
                c.sides[i].strike_weapon = Some(CardId(*weapon));
                c.sides[i].additional_only = None;
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::RoundStrike { at }) => {
                let k = c.sides[i].round_strike;
                if std::mem::take(&mut c.sides[i].round_strike_once) {
                    c.sides[i].round_strike = None;
                }
                if c.sides[i].combat_strike.is_none() && k == c.sides[i].combat_strike_once {
                    c.sides[i].combat_strike_once = None;
                }
                c.sides[i].set_strike(k);
                c.sides[i].strike_at = *at;
                c.sides[i].chosen = true;
                c.sides[i].toll_due = true;
                None
            }
            (Step::ChooseStrike(i), Choice::Pass) if c.sides[i].chosen => {
                c.sides[i].aim_declined = true;
                None
            }
            (Step::ChooseStrike(i), Choice::Pass) => {
                c.sides[i].set_strike(None);
                c.sides[i].additional_only = None;
                c.sides[i].additional_with = None;
                c.sides[i].additional_like = None;
                c.sides[i].chosen = true;
                None
            }
            (Step::ChooseStrike(i), Choice::Play { .. }) => Some(c.sides[i].seat),
            (Step::Prevent(i), Choice::Pass) => {
                c.sides[i].preventing = false;
                None
            }
            (Step::GoingToTorpor(i), Choice::Pass) => {
                c.sides[i].torpor_offered = true;
                None
            }
            (Step::DamageLanding(i), Choice::Pass) => {
                c.sides[i].landing_offered = true;
                None
            }
            (Step::DamageLanding(i), Choice::Play { .. }) => {
                c.sides[i].landing_offered = true;
                Some(c.sides[i].seat)
            }
            (Step::GoingToTorpor(i), Choice::Play { .. }) => {
                c.sides[i].torpor_offered = true;
                Some(c.sides[i].seat)
            }
            // Spend narrowest prevention allowances first (retainer-only, then
            // normal).
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].retainer_prevents > 0
                    && c.sides[i].from_retainers > 0
                    && c.sides[i].pending.normal > c.sides[i].strike_damage.normal =>
            {
                let s = &mut c.sides[i];
                s.retainer_prevents -= 1;
                s.from_retainers -= 1;
                s.pending.normal -= 1;
                s.pending.gun = s.pending.gun.min(s.pending.normal);
                None
            }
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].round_normal_prevents > 0
                    && c.sides[i].pending.normal > c.sides[i].hardened =>
            {
                c.sides[i].round_normal_prevents -= 1;
                let shelved = c.shelve_hardened();
                let before = c.sides[i].pending;
                c.sides[i].pending.prevent(1, false);
                let by = c.sides[i].seat;
                c.settle_source(i, before, false, by, Some(i));
                c.unshelve_hardened(shelved);
                None
            }
            (Step::Prevent(i), Choice::UsePrevent)
                if c.sides[i].prevention_only_by.is_none()
                    && c.sides[i].round_strike_prevents > 0
                    && c.sides[i].strike_pending() > 0 =>
            {
                c.sides[i].round_strike_prevents -= 1;
                let shelved = c.shelve_hardened();
                c.sides[i].prevent_strike(1, true);
                c.unshelve_hardened(shelved);
                None
            }
            (Step::Prevent(i), Choice::UsePrevent) => {
                let s = &mut c.sides[i];
                match s.usable_round_prevent() {
                    Some(k) => {
                        s.round_prevents -= 1;
                        if let Some(k) = k {
                            s.round_prevents_from.remove(k);
                        }
                    }
                    None => s.combat_prevents -= 1,
                }
                let shelved = c.shelve_hardened();
                c.prevent(i, 1);
                c.unshelve_hardened(shelved);
                None
            }
            (
                Step::Allocate {
                    side,
                    n,
                    by,
                    back,
                    with,
                },
                Choice::SetX(k),
            ) => {
                let before = c.sides[side].pending;
                let d = &mut c.sides[side].pending;
                d.aggravated -= k;
                d.normal -= n - k;
                d.gun = d.gun.min(d.normal);
                d.gun_aggravated = d.gun_aggravated.min(d.aggravated);
                c.step = match back {
                    Some(b) => Step::Prevent(b),
                    None => Step::OthersPrevent,
                };
                c.sides[side].preventing_with = with;
                c.settle_source(side, before, false, by, back);
                c.sides[side].preventing_with = None;
                None
            }
            (
                Step::AllocateSource {
                    side,
                    lo_a,
                    hi_a,
                    hi_n,
                    back,
                    with,
                    ..
                },
                Choice::SetX(k),
            ) => {
                let a = k.saturating_sub(hi_n).max(lo_a).min(hi_a);
                c.sides[side].preventing_with = with;
                c.sides[side].strike_prevented(a, k - a);
                c.sides[side].preventing_with = None;
                c.step = match back {
                    Some(b) => Step::Prevent(b),
                    None => Step::OthersPrevent,
                };
                None
            }
            (Step::Prevent(i), Choice::Play { .. }) => Some(c.sides[i].seat),
            (
                Step::Prevent(i)
                | Step::ChooseStrike(i)
                | Step::GoingToTorpor(i)
                | Step::DamageLanding(i),
                Choice::UseAbility { .. },
            ) => Some(c.sides[i].seat),
            (_, Choice::UseAbility { .. }) => {
                let seat = c.window.current().expect("impulse holder");
                c.window.play();
                Some(seat)
            }
            (_, Choice::Pass) => {
                c.window.pass();
                None
            }
            (Step::DetermineRange, Choice::UseManeuver) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                let only = self.state.hobbled(c.sides[i].minion);
                if let Some(only) = only {
                    let b = c.spared_bank(i, true, only).expect("offered hobbled");
                    c.sides[i].spend(b, Some(only));
                } else if c.range == Range::Long && c.sides[i].close_maneuvers > 0 {
                    c.sides[i].spend(Bank::CloseManeuvers, None);
                } else if c.range == Range::Close && c.sides[i].long_maneuvers > 0 {
                    c.sides[i].spend(Bank::LongManeuvers, None);
                } else if c.sides[i].maneuvers == 0
                    && c.sides[i].combat_maneuvers == 0
                    && c.range == Range::Long
                    && c.sides[i].close_maneuver_blood > 0
                {
                    let n = std::mem::take(&mut c.sides[i].close_maneuver_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                } else if c.sides[i].maneuvers > 0 {
                    c.sides[i].spend(Bank::Maneuvers, None);
                } else if c.sides[i].combat_maneuvers > 0 {
                    c.sides[i].spend(Bank::CombatManeuvers, None);
                } else if round_maneuver(&self.state, c, i) > 0 {
                    c.sides[i].round_maneuver -= 1;
                } else if c.sides[i].round_maneuver_or_press > 0 {
                    c.sides[i].round_maneuver_or_press -= 1;
                } else if c.sides[i].maneuver_or_press > 0 {
                    c.sides[i].spend(Bank::ManeuverOrPress, None);
                } else {
                    let n = std::mem::take(&mut c.sides[i].maneuver_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                }
                c.window.play();
                c.maneuver(i);
                None
            }
            (Step::Press, Choice::UsePress) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                let only = self.state.hobbled(c.sides[i].minion);
                if let Some(only) = only {
                    let b = c.spared_bank(i, false, only).expect("offered hobbled");
                    c.sides[i].spend(b, Some(only));
                } else if !c.press_continue && c.first_round_press(&self.state, i) > 0 {
                    c.sides[i].first_round_press_used += 1;
                } else if !c.press_continue && c.sides[i].mandatory_press > 0 {
                    c.sides[i].mandatory_press -= 1;
                } else if !c.press_continue && c.sides[i].continue_presses > 0 {
                    c.sides[i].spend(Bank::ContinuePresses, None);
                } else if !c.press_continue && c.sides[i].combat_continue_presses > 0 {
                    c.sides[i].spend(Bank::CombatContinuePresses, None);
                } else if c.press_continue && c.first_round_end_press(&self.state, i) > 0 {
                    c.sides[i].first_round_end_press_used += 1;
                } else if c.press_continue && c.sides[i].end_presses > 0 {
                    c.sides[i].spend(Bank::EndPresses, None);
                } else if c.sides[i].presses > 0 {
                    c.sides[i].spend(Bank::Presses, None);
                } else if c.sides[i].combat_presses > 0 {
                    c.sides[i].spend(Bank::CombatPresses, None);
                } else if c.equip_combat_press(&self.state, i) > 0 {
                    c.sides[i].equip_combat_press_used += 1;
                } else if c.sides[i].round_maneuver_or_press > 0 {
                    c.sides[i].round_maneuver_or_press -= 1;
                } else if c.sides[i].maneuver_or_press > 0 {
                    c.sides[i].spend(Bank::ManeuverOrPress, None);
                } else {
                    let n = std::mem::take(&mut c.sides[i].continue_press_blood);
                    maneuver_paid = Some((c.sides[i].minion, n));
                }
                c.window.play();
                c.press(i);
                None
            }
            (_, Choice::UnlockForBlood { minion }) => {
                let i = c.side_of_minion(*minion).expect("a combatant");
                let n = std::mem::take(&mut c.sides[i].unlock_blood);
                c.window.play();
                unlocked_for = Some((*minion, n));
                None
            }
            (Step::BeforeRange, Choice::EndCombat) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                ended_taking = c.sides[i].end_option.take();
                c.window.play();
                None
            }
            (Step::BeforeRange, Choice::GainStrength) => {
                let i = c
                    .side_of(c.window.current().expect("impulse"))
                    .expect("side");
                let n = std::mem::take(&mut c.sides[i].strength_option);
                c.sides[i].strength_mods += n;
                c.window.play();
                None
            }
            (_, Choice::Play { .. }) => {
                let seat = c.window.current().expect("impulse holder");
                c.window.play();
                Some(seat)
            }
            (step, other) => unreachable!("illegal combat choice {other:?} at {step:?}"),
        };
        if let Some((m, n)) = maneuver_paid {
            let paid = Cause::Cost(Source::Minion(m));
            self.caused(paid, |e| e.state.lose_blood(m, n));
        }
        self.offer_maneuver_cancel();
        if let Some((m, n)) = unlocked_for {
            self.caused(Cause::Effect(Source::Minion(m)), |e| {
                e.state.burn_blood(m, n)
            });
            self.unlock_minion(m);
        }
        if let Some((m, w, n)) = weapon_due {
            self.weapon_strike_plus(m, w, n, true);
        }
        // Placed as this effect ends combat (RTR 20020501).
        if let Some(h) = ended_taking {
            let from = self
                .action
                .as_ref()
                .and_then(|a| a.card.and_then(|p| p.from));
            let placed = self.place_now(
                crate::state::CardInPlay::entering(h.card, *h.copy, h.seat, Some(h.minion), h.mode),
                ModeLayers::Push,
                true,
            );
            if let Some(id) = placed {
                self.stamp_played_entry(h.seat, id, from);
                if let Some(a) = self.action.as_mut() {
                    a.card_entered_play = true;
                }
            }
            self.end_combat_now();
        }
        if let (
            Some(seat),
            Choice::Play {
                card,
                mode,
                actor,
                target,
            },
        ) = (acting, choice)
        {
            self.announce_play(seat, *card, *mode, *actor, *target, Flow::Combat);
        }
        if let (
            Some(seat),
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            },
        ) = (acting, choice)
        {
            self.use_ability(seat, *source, *ability, *actor, *target, Flow::Combat);
        }
    }

    /// Open press step: counter-based round presses apply first (ANK
    /// 20200525-1), followed by vampire-owned trap presses.
    pub(super) fn trap_presses(&mut self) {
        let both = self
            .combat
            .as_ref()
            .expect("combat")
            .both_ready(&self.state);
        let c = self.combat.as_mut().expect("combat");
        if std::mem::take(&mut c.round_press) && both && !c.press_continue {
            c.press_continue = true;
        }
        let traps = self.combat.as_ref().expect("combat").traps.clone();
        for (id, owner) in traps {
            let card = &mut self.state.cards[id.index()];
            if !card.present() || card.counters == 0 {
                continue;
            }
            card.counters -= 1;
            let c = self.combat.as_mut().expect("combat");
            match owner {
                None if both && !c.press_continue => c.press_continue = true,
                None => {}
                Some((i, false)) => c.sides[i].mandatory_press += 1,
                Some((i, true)) => c.sides[i].continue_presses += 1,
            }
        }
    }

    /// Settle damage-based optional presses using this round's strike damage
    /// as the press step opens (TOM 19960521).
    pub(super) fn damage_presses(&mut self) {
        let c = self.combat.as_mut().expect("combat");
        for i in 0..2 {
            for p in std::mem::take(&mut c.sides[i].damage_presses) {
                let to = match p {
                    cards::DamagePress::OpposingIfHit => {
                        (c.sides[1 - i].inflicted_round > 0).then_some(1 - i)
                    }
                    cards::DamagePress::MoreDamage => {
                        let (a, b) = (c.sides[1].struck_round, c.sides[0].struck_round);
                        (a != b).then_some(if a > b { 0 } else { 1 })
                    }
                };
                if let Some(k) = to {
                    c.sides[k].presses += 1;
                }
            }
        }
    }

    fn out_of_combat_ability(&self, o: &Choice) -> bool {
        use crate::cards::Actor;
        matches!(*o, Choice::UseAbility { source: s, ability, .. }
        if matches!(
            s.mode(&self.state, ability).actor,
            Actor::HostOutOfCombat | Actor::HostAnyCombat
        ))
    }

    /// Spread disease between close-range vampire combatants before strikes
    /// are chosen, regardless of strike (ANK 20210422, LSJ 20040830).
    fn disease_spreads(&mut self) {
        let c = self.combat.as_ref().expect("combat context");
        if c.range != Range::Close {
            return;
        }
        let pair = [c.sides[0].minion, c.sides[1].minion];
        let st = &mut self.state;
        if pair.iter().all(|&m| st.minions[m.index()].is_vampire())
            && pair.iter().any(|&m| st.minions[m.index()].disease)
        {
            for m in pair {
                st.minions[m.index()].disease = true;
            }
        }
    }

    pub(crate) fn combat_advance(&mut self) {
        self.flow = Flow::Combat;
        let c = self.combat.as_mut().expect("combat context");
        // Post-damage-loss window closed; reopen the underlying step's window.
        if std::mem::take(&mut c.marking) {
            c.window = OrderedWindow::new(c.order());
            for s in &mut c.sides {
                s.just_lost = 0;
            }
            return;
        }
        let step = c.step;
        // Re-read acting order if an override left since the last step
        // (owner 2026-10-29).
        if matches!(
            step,
            Step::BeforeRange
                | Step::DetermineRange
                | Step::BeforeStrikes
                | Step::AdditionalStrikes
                | Step::Press
                | Step::EndOfRound
        ) {
            self.reorder_combat();
        }
        let c = self.combat.as_mut().expect("combat context");
        match step {
            Step::BeforeRange => {
                if self.offer_free_fight(false) {
                    return;
                }
                if self.stage_pre_range_damage() {
                    return;
                }
                if self.weather_damage() {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                if c.round_over {
                    c.fresh_window(Step::EndOfRound);
                } else if c.range_set {
                    self.disease_spreads();
                    let c = self.combat.as_mut().expect("combat context");
                    c.fresh_window(Step::BeforeStrikes);
                } else {
                    c.fresh_window(Step::DetermineRange);
                }
            }
            Step::DetermineRange => {
                self.disease_spreads();
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BeforeStrikes);
            }
            Step::BeforeStrikes => c.begin_pair(&self.state),
            Step::ChooseStrike(i) if i == c.first_chooser() => {
                if self.second_turn(i) {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BetweenStrikes);
            }
            Step::BetweenStrikes => {
                let second = 1 - c.first_chooser();
                c.fresh_window(Step::ChooseStrike(second))
            }
            Step::ChooseStrike(i) => {
                if self.second_turn(i) || self.pay_strike_tolls() {
                    return;
                }
                let c = self.combat.as_mut().expect("combat context");
                c.fresh_window(Step::BeforeResolution);
            }
            Step::BeforeResolution => {
                if self.ask_drain_order() || self.ask_retainer_weapon_burn() {
                    return;
                }
                self.resolve_strikes_noted();
                if let Some(c) = self.combat.as_mut() {
                    let burns: Vec<CardId> = c.retainer_picks.iter().filter_map(|p| p.1).collect();
                    for w in burns {
                        if self.state.cards[w.index()].present() {
                            self.burn_card_in_play(w);
                        }
                    }
                }
                if let Some(c) = self.combat.as_mut() {
                    c.drain_first = None;
                }
                // Strike shields are spent in this resolution (RTR 20041202,
                // ANK 20200318).
                let c = self.combat.as_mut().expect("combat context");
                for s in &mut c.sides {
                    let n = std::mem::take(&mut s.strike_shield);
                    if n > 0 {
                        s.prevent_strike(n, true);
                    }
                }
                self.after_prevention_or_next();
            }
            Step::Prevent(i) => {
                c.sides[i].preventing = false;
                self.after_prevention_or_next();
            }
            Step::Allocate { .. } | Step::AllocateSource { .. } => {
                unreachable!("allocation always offers a choice")
            }
            Step::OthersPrevent => self.after_prevention_or_next(),
            Step::GoingToTorpor(i) => {
                c.sides[i].torpor_offered = true;
                self.after_prevention_or_next();
            }
            Step::DamageLanding(i) => {
                c.sides[i].landing_offered = true;
                self.after_prevention_or_next();
            }
            Step::AdditionalStrikes => {
                if c.round_over || !c.both_ready(&self.state) {
                    c.fresh_window(Step::EndOfRound);
                } else if c
                    .sides
                    .iter()
                    .any(|s| s.additional > 0 && !s.no_additional(&self.state))
                {
                    c.begin_pair(&self.state);
                } else {
                    // Press-step environmental damage (RTR 19970630) and burns
                    // are skipped if combat ended early (LSJ 20010312).
                    self.expiate_burns();
                    self.press_step_burns();
                    if self.press_step_damage() {
                        return;
                    }
                    let c = self.combat.as_mut().expect("combat context");
                    if c.round_over || !c.both_ready(&self.state) {
                        c.fresh_window(Step::EndOfRound);
                    } else {
                        c.fresh_window(Step::Press);
                        self.trap_presses();
                        self.damage_presses();
                        self.press_step_draws();
                    }
                }
            }
            // The end of round follows the press step whether a press
            // continues the combat or not (spec §4.9).
            Step::Press => c.fresh_window(Step::EndOfRound),
            Step::EndOfRound => {
                // Round-end weapon burns run only if still in play (LSJ
                // 20100211-2).
                for w in std::mem::take(&mut c.burn_at_round_end) {
                    if self.state.cards[w.index()].present() {
                        self.burn_card_in_play(w);
                    }
                }
                let c = self.combat.as_mut().expect("combat context");
                let close = c.range == Range::Close;
                let puts: Vec<(Held, MinionId)> = (0..2)
                    .filter_map(|i| {
                        let h = c.sides[i].round_end_put.take()?;
                        (close && c.inflicted_more(i)).then_some((h, c.sides[1 - i].minion))
                    })
                    .collect();
                for (h, on) in puts {
                    if self.may_put_held(Held { minion: on, ..h }) {
                        self.place_held(h, on);
                    }
                }
                let c = self.combat.as_mut().expect("combat context");
                // Round-end damaged-host counters trigger even if the round
                // ended early (RTR 20030519).
                let damaged: Vec<MinionId> = c
                    .sides
                    .iter()
                    .filter(|s| s.damaged_round)
                    .map(|s| s.minion)
                    .collect();
                for m in damaged {
                    let ids: Vec<CardId> = self
                        .state
                        .in_play_layers()
                        .filter(|l| {
                            l.modifier == cards::Modifier::CounterAtRoundEndIfDamaged
                                && self.state.cards[l.source.index()].host == Some(m)
                        })
                        .map(|l| l.source)
                        .collect();
                    for id in ids {
                        self.state.cards[id.index()].counters += 1;
                    }
                }
                self.state.trim_damage_counters();
                let c = self.combat.as_mut().expect("combat context");
                let mut gains = Vec::new();
                for i in 0..2 {
                    let foe = c.sides[1 - i].minion;
                    let n = c.sides[1 - i].lost_to_damage;
                    let m = c.sides[i].minion;
                    if n > 0
                        && self.state.minions[foe.index()].is_vampire()
                        && self.state.minions[m.index()].present()
                        && self
                            .state
                            .borne(m)
                            .any(|l| l.modifier == cards::Modifier::LifePerFoeBloodLost)
                    {
                        gains.push((m, n));
                    }
                }
                for (m, n) in gains {
                    let own = Cause::Effect(Source::Minion(m));
                    self.caused(own, |e| e.state.gain_blood(m, n));
                }
                let c = self.combat.as_mut().expect("combat context");
                if c.sides.iter().any(|s| s.persisting) {
                    c.quiet_rounds = if c.card_played_round {
                        0
                    } else {
                        c.quiet_rounds + 1
                    };
                }
                if (c.continued || c.press_continue)
                    && c.both_ready(&self.state)
                    && c.quiet_limit.is_none_or(|k| c.quiet_rounds < k)
                {
                    self.new_round();
                } else {
                    self.end_combat();
                }
            }
        }
    }

    /// Pay strike tolls on chosen non-card strikes; losing an ally's last
    /// life burns it (LSJ 20090703).
    fn pay_strike_tolls(&mut self) -> bool {
        // Printed strike tolls do not apply when aimed aside (LSJ 20090528-2).
        let printed: Vec<u8> = (0..2).map(|i| self.printed_strike_toll(i)).collect();
        let c = self.combat.as_mut().expect("combat context");
        let mut due = Vec::new();
        for (i, s) in c.sides.iter_mut().enumerate() {
            let against = if s.aimed_aside() { 0 } else { printed[i] };
            let toll = s.toll_for(s.strike) + against;
            if std::mem::take(&mut s.toll_due) && s.strike.is_some() && toll > 0 {
                due.push((s.minion, toll));
            }
        }
        for (m, n) in due {
            let toll = Cause::Cost(Source::Minion(m));
            if self.caused(toll, |e| e.state.burn_blood_or_life(m, n)) {
                self.lifeless(m);
            }
        }
        self.combat.is_none()
    }

    pub(crate) fn printed_strike_toll(&self, i: usize) -> u8 {
        let c = self.combat.as_ref().expect("combat context");
        let ctx = crate::state::PrintedCtx {
            opponent: Some(c.sides[1 - i].minion),
            ..Default::default()
        };
        self.state
            .printed_mod(c.sides[i].minion, cards::Stat::StrikesAgainstToll, ctx)
            .max(0) as u8
    }

    fn strike_barred_against_flight(&self, seat: SeatId, o: &Choice) -> bool {
        let mode = match *o {
            Choice::Play {
                card,
                mode,
                target: cards::Target::None | cards::Target::Minion(_),
                ..
            } => cards::lookup(self.playable_card(seat, card)).map(|d| &d.modes[mode as usize]),
            Choice::UseAbility {
                source,
                ability,
                target: cards::Target::None | cards::Target::Minion(_),
                ..
            } => Some(source.mode(&self.state, ability)),
            _ => None,
        };
        mode.is_some_and(|m| m.effects.contains(&Effect::NotAgainstFlight))
    }

    /// Add long-range retainer and second targets to ranged strike options
    /// (rulebook "Retainers and Combat").
    fn with_retainer_targets(&self, i: usize, mut options: Vec<Choice>) -> Vec<Choice> {
        let c = self.combat.as_ref().expect("combat context");
        if c.range != Range::Long {
            return options;
        }
        let st = &self.state;
        let opposing = c.sides[1 - i].minion;
        let mut retainers: Vec<cards::Target> = (0..st.cards.len())
            .map(|k| CardId(k as u32))
            .filter(|r| {
                let card = &st.cards[r.index()];
                card.present() && card.host == Some(opposing) && st.is_retainer(*r)
            })
            .map(cards::Target::Card)
            .collect();
        retainers.extend(
            c.sides[1 - i]
                .second
                .filter(|&w| st.minions[w.index()].ready())
                .map(cards::Target::Minion),
        );
        if retainers.is_empty() {
            return options;
        }
        // Vampire-only ranged strikes cannot target retainers.
        let ranged = |mode: &cards::ModeDef| {
            !mode.requires.contains(&cards::Requirement::OpponentVampire)
                && mode.effects.iter().any(|e| {
                    matches!(
                        e,
                        Effect::Strike(
                            StrikeKind::Damage { ranged: true, .. }
                                | StrikeKind::StealBlood { ranged: true, .. }
                                | StrikeKind::RangedStrength { .. }
                        ) | Effect::CommittedStrike(
                            StrikeKind::Damage { ranged: true, .. }
                                | StrikeKind::StealBlood { ranged: true, .. }
                                | StrikeKind::RangedStrength { .. }
                        )
                    )
                })
        };
        let seat = c.sides[i].seat;
        let mut aimed = Vec::new();
        for o in &options {
            let mode = match *o {
                Choice::Play { card, mode, .. } => {
                    let id = self.playable_card(seat, card);
                    cards::lookup(id).map(|d| &d.modes[mode as usize])
                }
                Choice::UseAbility {
                    source, ability, ..
                } => Some(source.mode(st, ability)),
                _ => None,
            };
            if !mode.is_some_and(ranged) {
                continue;
            }
            for &r in &retainers {
                aimed.push(match *o {
                    Choice::Play {
                        card, mode, actor, ..
                    } => Choice::Play {
                        card,
                        mode,
                        actor,
                        target: r,
                    },
                    Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        ..
                    } => Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        target: r,
                    },
                    _ => unreachable!(),
                });
            }
        }
        let round_ranged = matches!(
            c.sides[i].round_strike,
            Some(
                StrikeKind::Damage { ranged: true, .. }
                    | StrikeKind::StealBlood { ranged: true, .. }
            )
        );
        if round_ranged && options.contains(&Choice::RoundStrike { at: None }) {
            // A granted strike names a card only: no second.
            aimed.extend(retainers.iter().filter_map(|&r| match r {
                cards::Target::Card(r) => Some(Choice::RoundStrike { at: Some(r) }),
                _ => None,
            }));
        }
        options.extend(aimed);
        options
    }

    pub(crate) fn pay_press_toll(&mut self) {
        let Some(c) = self.combat.as_mut() else {
            return;
        };
        let Some(i) = c.press_toll.take() else {
            return;
        };
        let (presser, foe) = (c.sides[i].minion, c.sides[1 - i].minion);
        if !self.state.minions[presser.index()].is_vampire() {
            return;
        }
        let ctx = crate::state::PrintedCtx {
            opponent: Some(presser),
            ..Default::default()
        };
        let n = self
            .state
            .printed_mod(foe, cards::Stat::ContinuePressToll, ctx)
            .max(0) as u8;
        if n > 0 {
            let printed = Cause::Effect(Source::Minion(foe));
            self.caused(printed, |e| e.state.burn_blood(presser, n));
        }
    }

    pub(crate) fn bar_strike_this_round(&mut self, m: MinionId) {
        if let Some(c) = self.combat.as_mut() {
            if let Some(i) = c.side_of_minion(m) {
                c.sides[i].no_strike_round = Some(c.round);
            }
        }
    }
}
