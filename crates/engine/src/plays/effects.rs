//! Play resolution, placement, `apply_card_effect`, and
//! `apply_shared_effect`.

use super::*;

impl Engine {
    pub(super) fn stealth_to_one_above(&self) -> u8 {
        self.action.as_ref().map_or(0, |a| {
            let room = a.attempt_intercept(&self.state) - a.stealth(&self.state) + 1;
            (room.max(0) as u8).min(self.state.minions[a.acting.index()].blood)
        })
    }

    /// Pay cost, apply effects, move card, and replace; true if action
    /// declared.
    pub(super) fn resolve_play(&mut self, ctx: PlayCtx, stack: &mut [PendingPlay]) -> bool {
        let s = ctx.seat;
        let own_turn = s == self.state.active;
        let def = cards::lookup(ctx.card).expect("definition");
        let mode = &def.modes[ctx.mode as usize];
        let is_reaction = LIBRARY[ctx.card as usize]
            .types
            .contains(&CardType::Reaction);
        // Action card: declared now, replaced before modifiers (spec §1.9.1).
        if let Some(Effect::DeclareAction(kind)) = mode
            .effects
            .iter()
            .find(|e| matches!(e, Effect::DeclareAction(_)))
        {
            let actor = ctx.actor.expect("acting minion");
            // Snapshot eligible hand cards before replacement draws
            // (PIB 20150428).
            let earmarked: Vec<crate::copies::CopyId> = mode
                .effects
                .iter()
                .find_map(|e| match e {
                    Effect::StoreFromHandX(of)
                    | Effect::StoreOneFromHand(of)
                    | Effect::StoreOneFromHandPaid(of) => Some(*of),
                    _ => None,
                })
                .map(|of| {
                    self.state.seats[s.index()]
                        .hand
                        .pairs()
                        .filter(|&(c, _)| of.matches(c))
                        .map(|(_, copy)| copy)
                        .collect()
                })
                .unwrap_or_default();
            // Discipline action held by `weakened_card` ends with action
            // (LSJ 20080809); delayed replacements wait after
            // all combats (LSJ 20001120, LSJ 20101021).
            if ctx.from.is_none() {
                let extra = self.extra_draws(&ctx, true);
                let held_before = self.state.seats[s.index()].held;
                let taken = self.replacements_taken(s, None, 1) > 0;
                // Card's own longer delay (spec §1.9.2: longest delay wins).
                let own = def
                    .delayed_replacement
                    .filter(|&u| u != Until::EndOfAction)
                    .and_then(Until::release);
                if let Some(at) = own {
                    let seat = &mut self.state.seats[s.index()];
                    seat.held[at] += 1;
                    if let Some(r) = def.retake_from_ash {
                        seat.push_retake(at, ctx.card, *ctx.copy, r, ctx.actor);
                    }
                } else if let Some(at) = self.cursed_hold(Some(actor), true) {
                    self.state.seats[s.index()].held[at] += 1;
                } else if def.delayed_replacement == Some(Until::EndOfAction)
                    || self.holds_replacements_of(actor)
                {
                    let seat = &mut self.state.seats[s.index()];
                    seat.held[Release::EndOfAction] += 1;
                    if let Some(r) = def.retake_from_ash {
                        seat.push_retake(Release::EndOfAction, ctx.card, *ctx.copy, r, ctx.actor);
                    }
                } else if self.holds_unlocked(s) {
                    self.state.seats[s.index()].held[Release::WhileUnlocked] += 1;
                } else if self.weakened_card(&ctx) {
                    self.hold_weakened(s, None);
                } else {
                    self.replace_played(s, None);
                }
                self.offer_extra_draws(s, extra, held_before, taken);
            }
            let victim = (*kind == ActionKind::Diablerie).then(|| ctx.target.minion());
            self.spend_turn_grant(&ctx);
            self.declare_action(actor, *kind, victim, Some(ctx), None);
            self.state.seats[s.index()].earmarked = earmarked;
            self.may_mill_copy(&ctx);
            // Action card convictions named on play (RTR 20111202), burned on
            // resolution; equipment pays at resolution.
            if *kind != ActionKind::Equip && cards::conviction_cost(ctx.card, ctx.mode, ctx.x) > 0 {
                self.interrupts
                    .push(crate::draws::Interrupt::NameConviction {
                        seat: s,
                        minion: actor,
                    });
            }
            return true;
        }
        let played = Source::Played {
            card: ctx.card,
            copy: *ctx.copy,
        };
        // Still-resolving hand card occupies a hand slot until replaced/held.
        if ctx.from.is_none() {
            self.state.seats[s.index()].resolving.0 += 1;
        }
        let outer = self.begin_cause(Cause::Cost(played));
        let mut pool = self.played_pool_cost(&ctx);
        // Choosing is targeting (LSJ 20031010): surcharge applies to chosen.
        if LIBRARY[ctx.card as usize].types.contains(&CardType::Master) {
            let for_minion = matches!(mode.actor, Actor::MasterForMinion)
                .then_some(ctx.actor)
                .flatten();
            // Targets the bleeding vampire (LSJ 20010817).
            let acting = mode
                .effects
                .contains(&Effect::BurnActingMinion)
                .then(|| self.action.as_ref().map(|a| a.acting))
                .flatten();
            for m in ctx.chosen.into_iter().chain(for_minion).chain(acting) {
                if Target::Minion(m) != ctx.target {
                    pool += self.state.master_surcharge_on(m, s);
                }
            }
        }
        let mut blood_off = mode_blood_off(&ctx);
        let names = names_another(mode);
        if !names {
            blood_off += self.printed_off_play(&ctx, &mut pool);
            let blood = cards::blood_cost(&self.state, ctx.card, ctx.x).saturating_sub(blood_off);
            let once = self.once_off_amount(&ctx, blood);
            blood_off += once;
            self.spend_once_cost_off(&ctx, once);
            self.take_announced(&ctx, &mut pool, &mut blood_off, false);
        }
        pool += self.frenzy_toll_due(&ctx, blood_off).0;
        let free = ctx.from.is_some_and(|f| store_used_free(&self.state, f));
        if free {
            pool = 0;
        }
        self.state.seats[s.index()].lose_pool(pool);
        if pool > 0 {
            self.note_pool_burned(s);
        }
        // Ally playing as vampire pays life; dying skips effects and ends
        // combat (ANK 20180928-1).
        let payer_burned = !free && self.pay_play_blood(&ctx, blood_off);
        self.pay_play_conviction(&ctx);
        self.end_cause(outer);
        self.note_play(&ctx, false, payer_burned);
        let mut in_play: Option<CardId> = None;
        let mut search = None;
        // Delayed placement cards defer layers until placed.
        let held = mode.effects.iter().any(|e| {
            matches!(
                e,
                Effect::PutOnOpponentOnHit { .. }
                    | Effect::PutOnActorAfterCombat
                    | Effect::PutOnOpponentAfterCombat { .. }
                    | Effect::PutOnOpponentAtRoundEndIfMore
                    | Effect::PutOnCallingIfPasses(_)
                    | Effect::PutOnRecruitedIfSuccessful { .. }
                    | Effect::CompareCryptTopsWithBlocker { .. }
            )
        });
        let irq_start = self.interrupts.len();
        let outer = self.begin_cause(Cause::Effect(played));
        for effect in mode.effects.iter().filter(|_| !payer_burned) {
            // Ousted mid-resolution or game over: remaining effects stop
            // (ANK 20220210).
            if self.state.seats[s.index()].ousted || self.state.living() <= 1 {
                break;
            }
            match *effect {
                Effect::Layer(_) if held => {}
                // Runs after card is replaced (spec §1.9.1).
                Effect::SearchStore { n, filter, from } => search = Some((n, filter, from)),
                Effect::CancelPlayed { refund } => {
                    if let Some(below) = stack.last_mut() {
                        below.canceled = true;
                        below.cost_paid = !refund;
                        let caller = political_caller(&below.ctx);
                        self.canceler_toll(ctx.seat, caller);
                    }
                }
                Effect::RevealTopForCopy { n, damage } => {
                    if let Some(below) = stack.last_mut() {
                        let (s, card) = (below.ctx.seat, below.ctx.card);
                        let lib = &self.state.seats[s.index()].library;
                        let top: Vec<usize> = (0..lib.len()).rev().take(n as usize).collect();
                        let name = LIBRARY[card as usize].name;
                        let copies: Vec<usize> = top
                            .iter()
                            .copied()
                            .filter(|&k| LIBRARY[lib[k] as usize].name == name)
                            .collect();
                        let shown: Vec<u16> = top.iter().map(|&k| lib[k]).collect();
                        if !copies.is_empty() {
                            below.canceled = true;
                            below.cost_paid = true;
                        }
                        let hurt = below.ctx.actor.filter(|_| !copies.is_empty());
                        for c in shown {
                            self.reveal(s, c, false);
                        }
                        // Reverse index order keeps positions valid.
                        for k in copies {
                            let lib = &mut self.state.seats[s.index()].library;
                            let (c, copy) = lib.take(k);
                            self.state.seats[s.index()].to_ash(c, copy);
                        }
                        if let Some(m) = hurt.filter(|&m| self.state.minions[m.index()].present()) {
                            self.damage_out_of_combat(m, damage, false);
                        }
                    }
                }
                Effect::BarCanceledThisTurn => {
                    if let Some(below) = stack.last() {
                        self.state.barred_this_turn.push(below.ctx.card);
                    }
                }
                // Targets frenzy card's targets in combat (rules-digest 3.19).
                Effect::CanceledFrenzyTargetEndPress => {
                    let on = stack
                        .last()
                        .map_or(Vec::new(), |below| self.frenzy_on_all(&below.ctx));
                    if let Some(c) = self.combat.as_mut() {
                        for m in on {
                            if let Some(i) = c.side_of_minion(m) {
                                c.sides[i].bank(crate::combat::Bank::EndPresses, &[]);
                            }
                        }
                    }
                }
                Effect::LockCanceledActor => {
                    if let Some(m) = stack.last().and_then(|below| below.ctx.actor) {
                        self.state.minions[m.index()].locked = true;
                    }
                }
                Effect::BarCanceledForActorThisTurn => {
                    if let Some(below) = stack.last() {
                        if let Some(m) = below.ctx.actor {
                            self.state.barred_for_minion.push((m, below.ctx.card));
                        }
                    }
                }
                Effect::BarCanceledForActorThisAction => {
                    if let Some((m, card)) = stack
                        .last()
                        .and_then(|below| below.ctx.actor.map(|m| (m, below.ctx.card)))
                    {
                        if let Some(a) = self.action.as_mut() {
                            a.barred_for_minion.push((m, card));
                        } else if let Some(c) = self.combat.as_mut() {
                            c.barred_for_minion.push((m, card));
                        }
                    }
                }
                Effect::CanceledGetsMasterAction => {
                    if let Some(below) = stack.last() {
                        let t = below.ctx.seat;
                        let out_of_turn =
                            cards::lookup(below.ctx.card).is_some_and(|d| d.out_of_turn);
                        let seat = &mut self.state.seats[t.index()];
                        if out_of_turn {
                            seat.mpa_next += 1;
                        } else {
                            seat.mpa += 1;
                        }
                    }
                }
                e => self.apply_card_effect(e, &ctx, &mut in_play),
            }
        }
        self.master_discipline_on_host(&ctx, in_play);
        self.end_cause(outer);
        if let (Some(a), Some(m), false) = (self.action.as_mut(), ctx.actor, payer_burned) {
            if LIBRARY[ctx.card as usize]
                .types
                .contains(&CardType::ActionModifier)
            {
                a.resolved_modifiers
                    .push((m, ctx.card, *ctx.copy, ctx.mode));
            }
        }
        self.spend_turn_grant(&ctx);
        // Effect-only stand-ins do not enter play as physical cards.
        let in_play = in_play.filter(|id| !self.state.cards[id.index()].effect_only);
        if let Some(id) = in_play {
            self.stamp_played_entry(s, id, ctx.from);
        }
        match in_play {
            // Search enters contest once its cards are stored.
            Some(_) if search.is_some() => {}
            // Unique copy contests once entry effects finish (spec §1.13.2).
            Some(id) => {
                if LIBRARY[ctx.card as usize].labels.contains(&Label::Gehenna) {
                    let player = self.state.cards[id.index()].controller;
                    self.gehenna_played(player, Some(id));
                }
                if cards::is_investment(ctx.card) {
                    let player = self.state.cards[id.index()].controller;
                    self.investment_played(player, Some(id));
                }
                // Defer contesting until empty-location save resolves
                // (LSJ 20050105-1; spec §1.13.2).
                if let Some(Interrupt::MaySaveEmptyLocation { entering, .. }) =
                    self.interrupts.iter_mut().find(|i| {
                        matches!(
                            i,
                            Interrupt::MaySaveEmptyLocation { location, .. } if *location == id
                        )
                    })
                {
                    *entering = true;
                } else {
                    self.enter_library_contest(id);
                }
            }
            None if self.played_from_removing_store(ctx.from) => {
                let owner = self.played_card_owner(s, ctx.from);
                self.state.seats[owner.index()]
                    .removed
                    .put(ctx.card, *ctx.copy)
            }
            None if self.used_store(ctx.from) => self.back_to_store(&ctx),
            // Action cards handle removal in `place_action_card`.
            None if cards::removed_once_played(ctx.card, ctx.mode) => {
                let owner = self.played_card_owner(s, ctx.from);
                self.state.seats[owner.index()]
                    .removed
                    .put(ctx.card, *ctx.copy)
            }
            None => {
                let owner = self.played_card_owner(s, ctx.from);
                self.state.seats[owner.index()].to_ash(ctx.card, *ctx.copy);
                self.offer_aim_store(&ctx);
            }
        }
        if self.used_store(ctx.from) {
            self.state.stored_use = crate::state::SparseOption(None);
        }
        if (def.trifle || self.state.master_discipline_trifle(ctx.card)) && self.state.active == s {
            let seat = &mut self.state.seats[s.index()];
            if !seat.trifle_used {
                seat.mpa += 1;
                seat.trifle_used = true;
            }
        }
        if ctx.from.is_none() {
            self.state.seats[s.index()].resolving.0 -= 1;
        }
        // Played card's replacement resolves before interrupts queued by its
        // effects (PIB 20111208; spec §1.9.1), keeping the controller's
        // hand-store terms (LSJ 20041130; PIB 20150428) and prior draws ahead.
        let mut deferred_irqs = Vec::new();
        let mut keep_front = Vec::new();
        for irq in self.interrupts.drain(irq_start..) {
            if matches!(irq, Interrupt::BoonAuction { .. })
                || irq.seat() == s
                    && matches!(
                        irq,
                        Interrupt::StoreOwnHand { replace: true, .. }
                            | Interrupt::StoreOwnHand {
                                earmarked: true,
                                ..
                            }
                            | Interrupt::Redraw { .. }
                            | Interrupt::DrawUp { .. }
                            | Interrupt::Replacement { .. }
                            | Interrupt::PursuitDraw { .. }
                    )
            {
                keep_front.push(irq);
            } else {
                deferred_irqs.push(irq);
            }
        }
        self.interrupts.extend(keep_front);
        let deferred = is_reaction
            && self
                .action
                .as_ref()
                .is_some_and(|a| a.defer_reaction_replacement);
        let extra = self.extra_draws(&ctx, false);
        let held_before = self.state.seats[s.index()].held;
        let taken = self.replacements_taken(s, in_play, 1) > 0;
        let cursed = self.cursed_hold(ctx.actor, false);
        // Card's delay outlasts end-of-action deferral (spec §1.9.2).
        match def.delayed_replacement {
            _ if ctx.from.is_some() => {}
            // Delayed replacement waits even if card burns (LSJ 20080805).
            Some(u) => match (u.release(), in_play) {
                (Some(at), _) => {
                    if let Some(id) = in_play {
                        self.state.cards[id.index()].hold = Some((s, at));
                    }
                    let seat = &mut self.state.seats[s.index()];
                    seat.held[at] += 1;
                    if let Some(r) = def.retake_from_ash {
                        seat.push_retake(at, ctx.card, *ctx.copy, r, ctx.actor);
                    }
                }
                (None, Some(id)) => self.state.seats[s.index()].held_in_play.push(id),
                (None, None) => self.replace(s, 1, None),
            },
            None if ctx.actor.is_some_and(|m| {
                LIBRARY[ctx.card as usize].types.contains(&CardType::Combat)
                    && self.state.printed_mod(
                        m,
                        cards::Stat::CombatCardsHeldUntilUnlock,
                        Default::default(),
                    ) > 0
            }) =>
            {
                let at = Until::NextUnlockPhase.release().expect("a release");
                self.state.seats[s.index()].held[at] += 1;
            }
            None if cursed.is_some() => {
                self.state.seats[s.index()].held[cursed.expect("a hold")] += 1;
            }
            None if deferred
                || self
                    .action
                    .as_ref()
                    .is_some_and(|a| a.seat == s && self.holds_replacements_of(a.acting)) =>
            {
                self.state.seats[s.index()].held[Release::EndOfAction] += 1
            }
            None if self.holds_unlocked(s) => {
                self.state.seats[s.index()].held[Release::WhileUnlocked] += 1
            }
            // Discipline card during action waits for action end/empty hand.
            None if self.action.is_some() && self.weakened_card(&ctx) => {
                self.hold_weakened(s, in_play)
            }
            None if def.replace_from_research
                && !self.state.seats[s.index()].research.is_empty() =>
            {
                self.interrupts.push(Interrupt::ReplaceFromResearch {
                    seat: s,
                    except: in_play,
                })
            }
            None => self.replace_played(s, in_play),
        }
        if def.replace_from_research && ctx.from.is_none() {
            let seat = &mut self.state.seats[s.index()];
            if let Some(at) = seat.held.rose_from(held_before) {
                seat.research_holds.0.push(at);
            }
        }
        if ctx.from.is_none() {
            self.offer_extra_draws(s, extra, held_before, taken);
        }
        // Forced attempt's library toll runs after replacement (ANK 20260317).
        let tolls = self
            .action
            .as_mut()
            .map(|a| std::mem::take(&mut a.library_toll))
            .unwrap_or_default();
        for (seat, n) in tolls {
            self.burn_library_top(seat, n);
        }
        self.interrupts.extend(deferred_irqs);
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            self.ousted_during_play = true;
            return false;
        }
        // Search queues behind replacement draw choices (spec §1.9.1).
        if let (Some((left, filter, from)), Some(card)) = (search, in_play) {
            self.interrupts.push(Interrupt::StoreSearch {
                seat: s,
                card,
                left,
                filter,
                from,
            });
        }
        // "After another Methuselah plays a master" waits for full resolution
        // (PIB 20130715).
        self.others_master_draws(&ctx);
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
            self.ousted_during_play = true;
            return false;
        }
        // Effect-ousted active seat passes turn unless batch oust already did.
        let ousted_by_effects = self.state.seats[s.index()].ousted;
        if ousted_by_effects && own_turn {
            if self.state.active == s && self.state.living() > 1 {
                self.next_turn();
            }
            self.ousted_during_play = true;
        } else if self.state.seats[s.index()].pool == 0 || ousted_by_effects {
            if own_turn {
                if self.oust_and_pass(s) {
                    self.ousted_during_play = true;
                }
            } else {
                // Out-of-turn oust removes seat without passing the turn.
                if !ousted_by_effects {
                    self.oust(s);
                }
                if self.state.living() <= 1 {
                    self.ousted_during_play = true;
                } else {
                    for p in stack.iter_mut() {
                        p.window.remove(s);
                    }
                    if let Some(a) = self.action.as_mut() {
                        a.order.retain(|&o| o != s);
                        a.window.remove(s);
                    }
                    // Combatant oust ends combat immediately (ANK 20220210).
                    if self.combat.is_some() && self.combat_ousts() {
                        self.ousted_during_play = true;
                    }
                }
            }
        } else if self.state.seats[self.state.active.index()].ousted {
            // Rider ousting active seat passes turn with the action.
            if self.state.living() > 1 {
                self.next_turn();
            }
            self.ousted_during_play = true;
        }
        false
    }

    /// Record owner and removal-on-burn for a card entering play from a store.
    pub(crate) fn stamp_played_entry(&mut self, seat: SeatId, id: CardId, from: Option<CardId>) {
        if from.is_none() {
            return;
        }
        let owner = self.played_card_owner(seat, from);
        let removed = self.played_from_removing_store(from);
        let c = &mut self.state.cards[id.index()];
        c.owner = owner;
        if removed {
            c.removed_when_burned = true;
        }
    }

    /// Enter play before caller checks unique contests.
    pub(crate) fn enter_play(&mut self, mut card: CardInPlay) -> CardId {
        // Foreign card in hand keeps its owner immediately on entry.
        let copy = *card.copy;
        if let Some(&(_, o)) = self
            .state
            .foreign
            .iter()
            .find(|(c, _)| copy != crate::copies::CopyId::NONE && c.0 == copy)
        {
            card.owner = o;
        }
        card.entered = self.state.turn;
        card.entered_action = self.state.action_serial;
        let (c, stand_in) = (card.card, card.effect_only);
        self.state.cards.push(card);
        if !stand_in && cards::CardFilter::AllyOrRetainer.matches(c) {
            self.ally_or_retainer_entered(c);
        }
        CardId(self.state.cards.len() as u32 - 1)
    }

    fn ally_or_retainer_entered(&mut self, card: u16) {
        for &l in LIBRARY[card as usize].labels {
            let hook = Hook::AllyOrRetainerEntersPlay(l);
            for i in 0..self.state.minions.len() {
                let m = MinionId(i as u32);
                if !self.state.minions[i].in_play {
                    continue;
                }
                for r in self.printed_riders(m, hook, None) {
                    for &e in r.effects {
                        match e {
                            Effect::MayAddHostBlood(n) => {
                                let seat = self.state.minions[i].owner;
                                self.interrupts.push(Interrupt::MayGainBlood {
                                    seat,
                                    minion: m,
                                    n,
                                });
                            }
                            other => unreachable!("not an entering-ally rider: {other:?}"),
                        }
                    }
                }
            }
        }
    }

    fn master_discipline_on_host(&mut self, ctx: &PlayCtx, in_play: Option<CardId>) {
        let s = ctx.seat;
        let lib = &LIBRARY[ctx.card as usize];
        if self.state.in_master_phase.0 == 0
            || self.state.active != s
            || !lib.types.contains(&CardType::Master)
            || !lib.labels.contains(&Label::Discipline)
        {
            return;
        }
        let Some(h) = in_play.and_then(|id| self.state.cards[id.index()].host) else {
            return;
        };
        for r in self.printed_riders(h, Hook::MasterDisciplineOnHostByMpa, Some(s)) {
            for &e in r.effects {
                match e {
                    Effect::AddHostBlood(n) => self.state.gain_blood(h, n),
                    other => unreachable!("not a master Discipline rider: {other:?}"),
                }
            }
        }
    }

    /// Place card in play now (rules-qa 47.1; deferred ash uses `place_held`,
    /// rules-qa 21.1); unique title waits for contest (rules-qa 17.4, 19.1).
    pub(crate) fn place_now(
        &mut self,
        card: CardInPlay,
        layers: ModeLayers,
        one_per_vampire: bool,
    ) -> Option<CardId> {
        if one_per_vampire
            && card
                .host
                .is_some_and(|h| self.state.holds_its_name(h, card.card))
        {
            return None;
        }
        let (c, host) = (card.card, card.host);
        let id = self.enter_play(card);
        if layers == ModeLayers::Push {
            self.push_mode_layers(id);
        }
        for &l in LIBRARY[c as usize].labels {
            let hook = Hook::LabelEntersPlay(l);
            for (other, r) in self.fired_riders(hook, &HookAt::ANY) {
                if other != id {
                    for &e in r.effects {
                        self.apply_rider_effect(other, e, hook);
                    }
                }
            }
        }
        if cards::CardFilter::MasterLocation.matches(c) {
            for i in 0..self.state.minions.len() {
                let m = MinionId(i as u32);
                if !self.state.minions[i].in_play {
                    continue;
                }
                for r in self.printed_riders(m, Hook::MasterLocationEntersPlay, None) {
                    for &e in r.effects {
                        match e {
                            Effect::UnlockHost => self.unlock_minion(m),
                            other => unreachable!("not a master location rider: {other:?}"),
                        }
                    }
                }
            }
        }
        if let (Some(t), Some(h)) = (self.state.cards[id.index()].represented_title(), host) {
            if !crate::contests::contests_as_card(&self.state.cards[id.index()])
                || self.state.library_rivals(id).is_empty()
            {
                self.gain_title(h, t, Some(id));
            }
        }
        Some(id)
    }

    pub(super) fn capacity_boost_for(&self, seat: SeatId, a: MinionId, q: MinionId) -> u8 {
        let st = &self.state;
        if !st.minions[q.index()].is_vampire() || st.younger_by(q, a, seat) {
            return 0;
        }
        let (Some(own), Some(other)) = (st.capacity_by(a, seat), st.capacity_by(q, seat)) else {
            return 0;
        };
        (other + 1).saturating_sub(own)
    }

    fn take_ash_pick(&mut self, ctx: &PlayCtx) -> Option<(u16, bool)> {
        let (from, card) = ctx.ash?;
        let heap = &mut self.state.seats[from.index()];
        if ctx.ash_crypt {
            let k = heap.ash_crypt.iter().rposition(|&c| c == card)?;
            let (_, copy) = heap.ash_crypt.take(k);
            heap.removed_crypt.put(card, copy);
        } else {
            let k = heap.ash.iter().rposition(|&c| c == card)?;
            let (_, copy) = heap.ash.take(k);
            heap.removed.put(card, copy);
        }
        Some((card, ctx.ash_crypt))
    }

    /// Ash equipment onto actor at inferior ignoring requirements and X=0 (LSJ
    /// 20060209, LSJ 20100204; spec §1.7.3; TOM 19960130; spec §1.8.2: half
    /// cost).
    pub(crate) fn ash_equipment_to_actor(&mut self, ctx: &PlayCtx) -> Option<PlayCtx> {
        let (Some((from, card)), Some(m)) = (ctx.ash, ctx.actor) else {
            unreachable!("an ash heap equipment named at play");
        };
        if !self.state.minions[m.index()].present() {
            return None;
        }
        let s = ctx.seat;
        let k = self.state.seats[from.index()]
            .ash
            .iter()
            .rposition(|&c| c == card)?;
        if from == s {
            let half = PlayCtx {
                half_cost: true,
                ..crate::actions::found_play(s, m, card, crate::copies::CopyId::NONE)
            };
            if !self.payable_with_potential(&half, true) {
                return None;
            }
            let (_, copy) = self.state.seats[from.index()].ash.take(k);
            return Some(PlayCtx {
                copy: crate::copies::Untracked(copy),
                ..half
            });
        }
        let (_, copy) = self.state.seats[from.index()].ash.take(k);
        let play = crate::actions::found_play(s, m, card, copy);
        if let Some(id) = self.put_equipment(s, m, play) {
            let c = &mut self.state.cards[id.index()];
            c.owner = from;
            c.controller = from;
        }
        None
    }

    /// Uncontrolled pick still in region and matching filter (D1).
    fn picked_uncontrolled(&self, ctx: &PlayCtx) -> Option<usize> {
        let (_, card) = ctx.commanded[0]?;
        let Some(Terms::OwnUncontrolled(filter)) =
            cards::lookup(ctx.card)?.modes[ctx.mode as usize].terms
        else {
            return None;
        };
        let Target::Minion(m) = ctx.target else {
            return None;
        };
        if !self.state.minions[m.index()].present() {
            return None;
        }
        let region = &self.state.seats[ctx.seat.index()].uncontrolled;
        cards::uncontrolled_picks(&self.state, ctx.seat, m, filter)
            .into_iter()
            .map(usize::from)
            .find(|&i| region[i].card == card)
    }

    pub(crate) fn apply_card_effect(
        &mut self,
        effect: Effect,
        ctx: &PlayCtx,
        in_play: &mut Option<CardId>,
    ) {
        let s = ctx.seat;
        if self.state.spares(*ctx.copy, ctx.target, effect) {
            return;
        }
        match effect {
            // Taken once per hunt (TOM 19950921).
            Effect::TargetLosesHuntBlood => {
                let n = self
                    .action
                    .as_mut()
                    .map_or(0, |a| std::mem::take(&mut a.hunt_blood));
                if let Target::Minion(t) = ctx.target {
                    self.state.burn_blood(t, n);
                }
            }
            Effect::TargetToControllersUncontrolled => {
                let t = ctx.target.minion();
                if self.state.minions[t.index()].present() {
                    self.banish_home(t);
                }
            }
            Effect::NextActionFromAsh => {
                // Action's own card, not any card it named.
                let card = self
                    .action
                    .as_ref()
                    .and_then(|a| a.lobby.or(a.card))
                    .map(|p| p.card);
                if let (Target::Minion(m), Some(card)) = (ctx.target, card) {
                    self.state.seats[s.index()].next_from_ash =
                        crate::state::SparseOption(Some((m, card)));
                }
            }
            Effect::GainPerUnlockedCircleMember => {
                let m = ctx.actor.expect("actor");
                let x = (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&o| {
                        let v = &self.state.minions[o.index()];
                        v.ready() && !v.locked && self.state.same_circle_for_play(m, o)
                    })
                    .count() as u8;
                self.state.gain_blood(m, x + 1);
            }
            // Ties all gain; torpid do not count (D28).
            Effect::OldestReadyOfClanControllersGainPool { clan, pool } => {
                let st = &self.state;
                let clanned: Vec<MinionId> = (0..st.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &st.minions[m.index()];
                        v.ready() && v.is_vampire() && v.clan() == Some(clan)
                    })
                    .collect();
                let top = clanned.iter().filter_map(|&m| st.capacity_by(m, s)).max();
                let mut seats: Vec<SeatId> = clanned
                    .into_iter()
                    .filter(|&m| st.capacity_by(m, s) == top)
                    .map(|m| st.minions[m.index()].owner)
                    .collect();
                seats.sort_by_key(|x| x.0);
                seats.dedup();
                for t in seats {
                    self.state.gain_pool(t, pool as i32);
                }
            }
            Effect::BurnOthersInPlayLabeled(label) => {
                let ids: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&id| {
                        let c = &self.state.cards[id.index()];
                        c.present()
                            && !c.effect_only
                            && LIBRARY[c.card as usize].labels.contains(&label)
                            && self.state.card_controller(id) != s
                    })
                    .collect();
                for id in ids {
                    self.burn_card_in_play(id);
                }
            }
            Effect::BloodToUncontrolledCircle => {
                let circle = ctx.actor.and_then(|m| {
                    let v = &self.state.minions[m.index()];
                    (v.clan() == Some("Blood Brother"))
                        .then(|| v.circle())
                        .flatten()
                });
                if let Some(circle) = circle {
                    for i in 0..self.state.seats[s.index()].uncontrolled.len() {
                        let slot = self.state.seats[s.index()].uncontrolled[i].card;
                        if slot != crate::state::CREATED
                            && crate::crypt::CRYPT[slot as usize].clan == "Blood Brother"
                            && crate::crypt::CRYPT[slot as usize].circle == Some(circle)
                        {
                            self.state.add_uncontrolled_blood(s, i, 1);
                        }
                    }
                }
            }
            // Each ready vampire pays if able; none needed (ANK 20210717).
            Effect::OwnReadyOfClanBloodToUncontrolledTarget(clan) => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("blood to the uncontrolled region without a slot");
                };
                let ms: Vec<MinionId> = self
                    .state
                    .minions_of(s)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.is_vampire() && v.blood > 0 && v.clan() == Some(clan)
                    })
                    .collect();
                for &m in &ms {
                    self.state.burn_blood(m, 1);
                }
                self.state
                    .add_uncontrolled_blood(s, i as usize, ms.len() as u8);
            }
            Effect::TargetRoundStrikeOnce(k) => {
                let t = ctx.target.minion();
                let cb = self.combat.as_mut().expect("combat context");
                if let Some(i) = cb.side_of_minion(t) {
                    cb.sides[i].round_strike = Some(k);
                    cb.sides[i].round_strike_once = true;
                }
            }
            // Named as played (RTR 19980928); picks one if several qualify
            // (LSJ 19990419).
            Effect::ChooseInPlayCopyOfTarget => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("a copy chosen without a slot");
                };
                let card = self.state.seats[s.index()].uncontrolled[i as usize].card;
                if let (Some(id), Some(m)) =
                    (*in_play, self.state.copy_controlled_by_other(card, s))
                {
                    let owner = self.state.minions[m.index()].owner;
                    let c = &mut self.state.cards[id.index()];
                    c.chosen = vec![m];
                    c.against = crate::ids::SeatSet::single(owner);
                }
            }
            Effect::DiscardOwnHandReplaced => {
                let k = self.state.seats[s.index()].hand.len();
                self.discard_at_random(s, k);
                self.replace(s, k, None);
            }
            Effect::OwnReadyVampiresBloodToPool => {
                let ms: Vec<MinionId> = self
                    .state
                    .minions_of(s)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.is_vampire() && v.blood > 0
                    })
                    .collect();
                for m in ms {
                    self.state.burn_blood(m, 1);
                    self.state.gain_pool(s, 1);
                }
            }
            Effect::TakeBleedForTarget => {
                if let (Some(a), Some(id)) = (self.action.as_mut(), *in_play) {
                    if let Some(t) = a.bleed_target {
                        a.bleed_payer = Some((s, Some(id)));
                        self.state.cards[id.index()].against = crate::ids::SeatSet::single(t);
                    }
                }
            }
            // Named cards on top, drawn if hand not full (LSJ 20080612-2),
            // then 3 discarded at random.
            Effect::SudarioRefraction => {
                for card in ctx.ash_names.into_iter().flatten() {
                    let seat = &mut self.state.seats[s.index()];
                    if let Some(k) = seat.ash.iter().position(|&c| c == card) {
                        let (card, copy) = seat.ash.take(k);
                        seat.library.put(card, copy);
                    }
                }
                self.draw_up(s);
                let k = 3.min(self.state.seats[s.index()].hand.len());
                self.discard_at_random(s, k);
                self.replace(s, k, None);
            }
            Effect::CryptTopToUncontrolled => {
                let st = &mut self.state.seats[s.index()];
                if let Some((card, copy)) = st.crypt.take_top() {
                    st.uncontrolled.push(crate::state::UncontrolledSlot {
                        card,
                        copy: crate::copies::Untracked(copy),
                        counters: 0,
                        banished: None,
                    });
                }
            }
            Effect::CryptClanToUncontrolled {
                clan,
                blood,
                younger,
                max_level,
                scarce,
                with,
            } => {
                let below = ctx
                    .actor
                    .filter(|_| younger)
                    .map(|a| self.state.capacity_of(a).unwrap_or(0));
                self.interrupts.push(Interrupt::CryptSearch {
                    seat: s,
                    clan,
                    blood,
                    below,
                    max_level,
                    name: None,
                    scarce,
                    with,
                });
            }
            Effect::BankBloodAmongUncontrolled { n, clan } => {
                for _ in 0..n {
                    self.interrupts.push(Interrupt::UncontrolledBlood {
                        seat: s,
                        clan: Some(clan),
                        n: 1,
                        may: false,
                        cause: Cause::Effect(Source::Played {
                            card: ctx.card,
                            copy: *ctx.copy,
                        }),
                        older_than: None,
                    });
                }
            }
            Effect::RemoveBleedTargetAshCards(n) => {
                let st = &self.state;
                if let Some(t) = self.action.as_ref().and_then(|a| a.directed_seat(st)) {
                    self.interrupts.push(Interrupt::RemoveFromAsh {
                        seat: s,
                        of: t,
                        left: n,
                        pool: 0,
                    });
                }
            }
            // Unlocked by action rule after action, not barred as "unlock".
            Effect::LockTargetMergeFromCrypt => {
                let m = ctx.target.minion();
                if self.state.minions[m.index()].present() {
                    self.state.minions[m.index()].locked = true;
                    if self.state.minions[m.index()]
                        .vampire()
                        .is_some_and(|c| c.adv)
                    {
                        self.interrupts.push(Interrupt::BaseSearch {
                            seat: s,
                            minion: m,
                            crypt_only: true,
                        });
                    } else {
                        self.merge_with_advanced(s, m, true);
                    }
                }
            }
            Effect::MergeWithBase => {
                let m = ctx.actor.expect("actor");
                self.unlock_minion(m);
                self.interrupts.push(Interrupt::BaseSearch {
                    seat: s,
                    minion: m,
                    crypt_only: false,
                });
            }
            Effect::NextReferendumPasses => {
                self.state.seats[s.index()].auto_pass_next = true;
            }
            Effect::AutoPassFirstSabbatReferendum => {
                self.state.seats[s.index()].auto_pass_pending = true;
            }
            Effect::RetainerToStartingLife => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].present() {
                        let card = self.state.cards[c.index()].card;
                        let mode = self.state.cards[c.index()].mode;
                        let life = cards::retainer_starting_life(card, mode)
                            + self.state.cards[c.index()].extra_life.0;
                        let k = &mut self.state.cards[c.index()].counters;
                        *k = (*k).max(life);
                    }
                }
            }
            Effect::BurnLibraryTop(n) => self.burn_library_top(s, n),
            Effect::BloodToEachUncontrolledOfSect(sect, n) => {
                for i in 0..self.state.seats[s.index()].uncontrolled.len() {
                    if self.state.slot_sect(s, i) == Some(sect) {
                        self.state.add_uncontrolled_blood(s, i, n);
                    }
                }
            }
            Effect::FuryEnters => {
                // Reuse spent Fury token slots.
                let spent = (0..self.state.minions.len()).find(|&i| {
                    matches!(self.state.minions[i].kind, crate::state::MinionKind::Fury { id, .. }
                        if !self.state.cards[id.index()].present())
                });
                if let (Some(id), Some(i)) = (*in_play, spent) {
                    self.state.minions[i] = crate::state::Minion {
                        in_play: false,
                        ..crate::state::Minion::new(
                            s,
                            crate::state::MinionKind::Fury { card: ctx.card, id },
                            0,
                        )
                    };
                } else if let Some(id) = *in_play {
                    self.state.minions.push(crate::state::Minion {
                        in_play: false,
                        ..crate::state::Minion::new(
                            s,
                            crate::state::MinionKind::Fury { card: ctx.card, id },
                            0,
                        )
                    });
                }
            }
            // Rises at 11+ counters immediately (ANK 20180723).
            Effect::CountersFromTargetCapacity => {
                if let Some(id) = *in_play {
                    self.state.cards[id.index()].counters = match ctx.target {
                        Target::Minion(t) => self.state.capacity_of(t).unwrap_or(0),
                        _ => 0,
                    };
                    if self.state.cards[id.index()].counters == 0 {
                        self.burn_without_counters(id);
                    }
                }
            }
            Effect::CountersFromActorCapacity { half } => {
                if let (Some(id), Some(a)) = (*in_play, ctx.actor) {
                    let capacity = self.state.capacity_of(a).unwrap_or(0);
                    let n = if half { capacity / 2 } else { capacity };
                    self.state.cards[id.index()].counters = n;
                    if half && n == 0 {
                        self.burn_card_in_play(id);
                    }
                }
            }
            Effect::GreatBeastAtEleven => {
                if let Some(id) = *in_play {
                    self.great_beast_at_eleven(id);
                }
            }
            Effect::BurnOthersLabeledOnTarget(label) => {
                if let Target::Minion(t) = ctx.target {
                    let others: Vec<CardId> = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .filter(|&c| {
                            let card = &self.state.cards[c.index()];
                            Some(c) != *in_play
                                && card.present()
                                && card.host == Some(t)
                                && LIBRARY[card.card as usize].labels.contains(&label)
                        })
                        .collect();
                    for c in others {
                        self.burn_card_in_play(c);
                    }
                }
            }
            Effect::BurnRangedWeaponsOnTarget { except } => {
                if let Target::Minion(t) = ctx.target {
                    let ranged: Vec<CardId> = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .filter(|&c| {
                            let card = &self.state.cards[c.index()];
                            card.present()
                                && card.host == Some(t)
                                && cards::is_ranged_weapon(card.card)
                                && LIBRARY[card.card as usize].name != except
                        })
                        .collect();
                    for c in ranged {
                        self.burn_card_in_play(c);
                    }
                }
            }
            Effect::DiseaseTarget => {
                let t = ctx.target.minion();
                self.state.minions[t.index()].disease = true;
            }
            // Chosen as card was played (spec §1.1.1).
            Effect::ChooseSecondOfClan(_) => {
                if let Some(id) = *in_play {
                    let chosen = &mut self.state.cards[id.index()].chosen;
                    chosen.truncate(1);
                    chosen.extend(ctx.chosen);
                }
            }
            Effect::ChooseOwnOfClan(_) | Effect::ChooseTermsMinion => {
                if let Some(id) = *in_play {
                    self.state.cards[id.index()].chosen = ctx.chosen.into_iter().collect();
                    self.state.cards[id.index()].chosen_card =
                        crate::state::SparseOption(ctx.chosen_card);
                }
            }
            Effect::ChooseCardCircle => {
                if let Some(id) = *in_play {
                    self.interrupts.push(Interrupt::ChooseCardCircle {
                        seat: ctx.seat,
                        card: id,
                    });
                }
            }
            Effect::ChooseTarget => {
                if let (Some(id), Target::Minion(t)) = (*in_play, ctx.target) {
                    self.state.cards[id.index()].chosen = vec![t];
                }
            }
            // Not one using once-per-game or as-if; chosen in play
            // (LSJ 20070708, LSJ 20071109).
            Effect::ChooseActor => {
                if let (Some(id), Some(m)) = (*in_play, ctx.actor) {
                    if !self.state.minions[m.index()]
                        .met_once
                        .0
                        .iter()
                        .any(|&(_, c)| c == ctx.card)
                        && self.state.of_card_clan(m, ctx.card)
                    {
                        self.state.cards[id.index()].chosen = vec![m];
                    }
                }
            }
            Effect::EachCryptTopPick(n) => {
                for seat in self.state.clockwise_from(s) {
                    if !self.state.seats[seat.index()].ousted {
                        self.interrupts.push(Interrupt::CryptTopPick { seat, n });
                    }
                }
            }
            Effect::RevealCryptTop {
                clan,
                blood,
                if_younger,
                shuffle,
            } => {
                let than = ctx.actor.and_then(|m| self.state.capacity_of(m));
                self.reveal_top(s, true);
                let seat = &mut self.state.seats[s.index()];
                if let Some((card, copy)) = seat.crypt.take_top() {
                    let c = &crate::crypt::CRYPT[card as usize];
                    if c.clan == clan {
                        seat.uncontrolled.push(crate::state::UncontrolledSlot {
                            card,
                            copy: crate::copies::Untracked(copy),
                            counters: 0,
                            banished: None,
                        });
                        let i = seat.uncontrolled.len() - 1;
                        if !if_younger || than.is_some_and(|t| c.capacity < t) {
                            self.state.add_uncontrolled_blood(s, i, blood);
                        }
                    } else if shuffle {
                        seat.crypt.put(card, copy);
                        self.shuffle_crypt(s);
                    } else {
                        seat.crypt.put_at(0, card, copy);
                    }
                }
            }
            // Card itself is the vampire's `body`, unlike an ally.
            Effect::TrainInUncontrolled { counters, .. } => {
                *in_play = Some(self.enter_play(CardInPlay {
                    in_play: false,
                    training: true,
                    counters,
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                }));
            }
            Effect::DrawCryptBloodIfBlackHand(n) => {
                self.reveal_top(s, true);
                let seat = &mut self.state.seats[s.index()];
                if let Some((card, copy)) = seat.crypt.take_top() {
                    let black_hand = card != crate::state::CREATED
                        && crate::crypt::CRYPT[card as usize].black_hand;
                    seat.uncontrolled.push(crate::state::UncontrolledSlot {
                        card,
                        copy: crate::copies::Untracked(copy),
                        counters: if black_hand { n } else { 0 },
                        banished: None,
                    });
                }
            }
            // Once-per-game Laibon satisfies the check (ANK 20201028).
            Effect::LaibonOrCryptDraw(clans) => {
                let m = ctx.actor.expect("actor");
                let laibon = &[crate::crypt::Sect::Laibon];
                if self.state.sect_of(m) == Some(laibon[0])
                    || cards::met_once_for_card(
                        &self.state,
                        m,
                        ctx.card,
                        Requirement::ActorSectIn(laibon),
                    )
                {
                    let seat = &mut self.state.seats[s.index()];
                    if let Some((card, copy)) = seat.crypt.take_top() {
                        seat.uncontrolled.push(crate::state::UncontrolledSlot {
                            card,
                            copy: crate::copies::Untracked(copy),
                            counters: 0,
                            banished: None,
                        });
                    }
                } else {
                    self.state.minions[m.index()].sect_override = Some(crate::crypt::Sect::Laibon);
                    if self.state.minions[m.index()]
                        .clan()
                        .is_some_and(|c| clans.contains(&c))
                    {
                        self.unlock_minion(m);
                    }
                }
            }
            Effect::PoolToVampires => {
                self.interrupts
                    .push(Interrupt::PoolToVampires { seat: s, to: None });
            }
            Effect::BecomesVampire {
                sect: printed,
                clan: printed_clan,
                slave,
                master_search,
                blood_from_sire,
                must_hunt,
                idle,
                born,
            } => {
                let sect = printed
                    .or_else(|| ctx.actor.and_then(|a| self.state.sect_of(a)))
                    .expect("a sire with a sect");
                let id = in_play.expect("the card put in play");
                let sire_clan = ctx.actor.and_then(|a| self.state.minions[a.index()].clan());
                let clan = match printed_clan {
                    cards::BornClan::Sire => sire_clan,
                    cards::BornClan::Of(c) => Some(c),
                    cards::BornClan::Clanless => None,
                };
                let m = self.card_becomes_vampire(s, id, clan, sect, born);
                let v = &mut self.state.minions[m.index()];
                v.slave_of = sire_clan.filter(|_| slave);
                v.must_hunt = must_hunt;
                v.recruited = idle;
                let meets = |reqs: &[Requirement]| {
                    reqs.iter().all(|&r| {
                        cards::holds(r, &self.state, s, ctx.actor, None, None, None, None, false)
                    })
                };
                if master_search.is_some_and(meets) {
                    self.interrupts
                        .push(crate::draws::Interrupt::DisciplineSearch {
                            seat: s,
                            minion: m,
                            named: &[],
                            left: 1,
                            entering: false,
                            hand_or_burn: false,
                            no_hand: false,
                            library_only: false,
                            by_card: true,
                        });
                    if let (Some(from), n @ 1..) = (ctx.actor, blood_from_sire) {
                        self.interrupts.push(crate::draws::Interrupt::MayMoveBlood {
                            seat: s,
                            from,
                            to: m,
                            n,
                        });
                    }
                }
            }
            // Round press still applies even if target is frenzy-immune.
            Effect::FrenzyRound => {
                let t = ctx.target.minion();
                let cb = self.combat.as_mut().expect("combat context");
                cb.round_press = true;
                if let Some(i) = cb.side_of_minion(t) {
                    let side = &mut cb.sides[i];
                    if !side.frenzy_immune {
                        side.no_end_press_round = true;
                        side.no_equipment_round = true;
                        if !self.state.equipment_barred.contains(&t) {
                            self.state.equipment_barred.push(t);
                        }
                    }
                }
            }
            // Grants an additional strike this round if played after pair.
            Effect::FrenzyStrikesEachRound { press_burn } => {
                let t = ctx.target.minion();
                let cb = self.combat.as_mut().expect("combat context");
                let after_pair =
                    cb.step == crate::combat::Step::AdditionalStrikes && !cb.round_over;
                if let Some(i) = cb.side_of_minion(t) {
                    let side = &mut cb.sides[i];
                    if !side.frenzy_immune {
                        side.free_strikes_each_round += 1;
                        side.press_blood += press_burn;
                        if after_pair {
                            side.additional += 1;
                        }
                    }
                }
            }
            // Latest override wins (owner, 2026-11-19).
            Effect::TargetClanAndSect { clan, sect } => {
                if let (Some(id), Target::Minion(t)) = (*in_play, ctx.target) {
                    self.state.minions[t.index()].deranged = Some((clan, sect, id));
                    self.consider(t, sect, id);
                    self.clan_override(t, clan, id, false);
                }
            }
            Effect::NamedHandCardsToCreatedVampires { sect } => {
                for card in ctx.ash_names.into_iter().flatten() {
                    let hand = &mut self.state.seats[s.index()].hand;
                    let Some(i) = hand.iter().position(|&c| c == card) else {
                        continue;
                    };
                    let (card, copy) = hand.take(i);
                    let (m, _) = self.created_vampire_from_card(s, card, copy, None, sect);
                    for l in [
                        cards::Lasting::Stealth(-1),
                        cards::Lasting::NoBleedOrPolitical,
                    ] {
                        self.state.minions[m.index()]
                            .timed
                            .push((l, Expiry::Never, s));
                    }
                    self.state.minions[m.index()].must_hunt = true;
                    self.entered_play_riders(m);
                }
            }
            Effect::EntryRemoveClanVampireOrBurn {
                clan,
                uncontrolled_pool,
            } => {
                if let Some(card) = *in_play {
                    self.interrupts.push(Interrupt::RemoveClanVampireOrBurn {
                        seat: s,
                        card,
                        clan,
                        pool: uncontrolled_pool,
                    });
                }
            }
            Effect::ContestTargetCard => {
                let id = in_play.expect("the card put in play");
                if let Target::Card(x) = ctx.target {
                    if self.state.cards[x.index()].present() {
                        self.state.cards[id.index()].contests_as.0 = Some(x);
                        self.state.cards[id.index()].contested = true;
                        self.state.cards[x.index()].contested = true;
                    }
                }
            }
            Effect::HoldNamedAshVampire => {
                let id = in_play.expect("the card put in play");
                let seat = &self.state.seats[s.index()];
                let found = ctx
                    .ash
                    .and_then(|(_, card)| seat.ash_crypt.iter().position(|&c| c == card));
                if let Some(k) = found {
                    let seat = &mut self.state.seats[s.index()];
                    let (card, copy) = seat.ash_crypt.take(k);
                    seat.unmark_burned(copy);
                    self.state.cards[id.index()].held_vampire =
                        Some((card, crate::copies::Untracked(copy), s));
                }
            }
            Effect::TargetClanOverride(clan) => {
                if let (Some(id), Target::Minion(t)) = (*in_play, ctx.target) {
                    if self.state.cards[id.index()].host == Some(t) {
                        self.clan_override(t, clan, id, true);
                    }
                }
            }
            Effect::ActorClanFromTerms => {
                if let (Some(id), Some(a), Some(clan)) = (*in_play, ctx.actor, ctx.clan) {
                    if self.state.cards[id.index()].host == Some(a) {
                        self.clan_override(a, clan, id, true);
                    }
                }
            }
            Effect::GainPoolIfTargetScarcePaid { min, n } => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].scarce_paid.0 >= min {
                        self.state.gain_pool(ctx.seat, n as i32);
                    }
                }
            }
            // Entry and capacity read at resolution.
            Effect::FetchHeldOntoTarget(held) => {
                if let Target::Minion(t) = ctx.target {
                    let st = &self.state;
                    let entered = cards::holds_for_minion(
                        cards::Requirement::TargetEnteredInYourLastInfluencePhase,
                        st,
                        ctx.seat,
                        None,
                        None,
                        t,
                        None,
                    );
                    let (left, paired) = if entered {
                        (st.capacity_of(t).unwrap_or(0).saturating_sub(4) / 2, true)
                    } else {
                        (1, false)
                    };
                    if left > 0 && st.minions[t.index()].present() {
                        self.interrupts.push(crate::draws::Interrupt::SearchOnto {
                            seat: ctx.seat,
                            minion: t,
                            held,
                            from_hand: true,
                            left,
                            paired,
                            owed: None,
                        });
                    } else {
                        self.shuffle_library(ctx.seat);
                    }
                }
            }
            Effect::RotschreckEndsCombat => {
                let t = ctx.target.minion();
                if let Some(c) = self.combat.as_mut() {
                    c.rotschreck = Some(t);
                    self.end_combat_now();
                }
            }
            Effect::BoonAuction => {
                let (Target::Seat(t), Some(id)) = (ctx.target, *in_play) else {
                    unreachable!("a Boon without its Methuselah");
                };
                self.start_boon_auction(t, id);
            }
            Effect::GiveBoonPool => {
                let (Target::Seat(t), Some(id)) = (ctx.target, *in_play) else {
                    unreachable!("a Boon without its Methuselah");
                };
                self.give_boon_pool(s, t, ctx.x, id);
            }
            Effect::AshurTablets => {
                let name = LIBRARY[ctx.card as usize].name;
                let copies: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        let x = &self.state.cards[c.index()];
                        x.present() && LIBRARY[x.card as usize].name == name
                    })
                    .collect();
                let mine = copies
                    .iter()
                    .filter(|&&c| self.state.card_controller(c) == s)
                    .count();
                if mine >= 3 {
                    for c in copies {
                        self.remove_card_in_play(c);
                    }
                    self.state.gain_pool(s, 3);
                    self.interrupts.push(crate::draws::Interrupt::AshurPicks {
                        seat: s,
                        left: 13,
                        to_library: false,
                    });
                }
            }
            Effect::BecomesAllyIfTargetBurned(body) => {
                let gone = match ctx.target {
                    Target::Minion(t) => !self.state.minions[t.index()].in_play,
                    Target::Card(c) => !self.state.cards[c.index()].in_play,
                    _ => false,
                };
                if gone {
                    self.apply_card_effect(Effect::BecomesAlly(body), ctx, in_play);
                }
            }
            // Removed instead of burned (burn triggers skipped).
            Effect::RemoveBurningFromGame {
                vampire_blood,
                cost_plus,
            } => {
                let cost = |c: crate::library::Cost| match c {
                    crate::library::Cost::Fixed(n) => n,
                    _ => 0,
                };
                let burning = self.save_burning();
                if let Some(crate::control::Burning::Retainer(c)) = burning {
                    if self.state.cards[c.index()].in_play {
                        let lib = &LIBRARY[self.state.cards[c.index()].card as usize];
                        let gain = cost(lib.blood_cost).max(cost(lib.pool_cost)) + cost_plus;
                        self.remove_card_in_play(c);
                        if let Some(n) = ctx.actor {
                            self.state.gain_blood(n, gain);
                        }
                    }
                }
                if let Some(crate::control::Burning::Minion(m)) = burning {
                    let v = &self.state.minions[m.index()];
                    let gain = if v.is_vampire() {
                        vampire_blood
                    } else {
                        v.kind.ally_card().map_or(0, |c| {
                            let lib = &LIBRARY[c as usize];
                            cost(lib.blood_cost).max(cost(lib.pool_cost))
                        }) + cost_plus
                    };
                    if v.present() {
                        self.remove_from_game(m);
                        if let Some(n) = ctx.actor {
                            self.state.gain_blood(n, gain);
                        }
                    }
                }
            }
            // Moves other action plays from ash onto card; action card on end.
            Effect::HandOffAction => {
                let card = in_play.expect("a card that entered play");
                let Target::Minion(chosen) = ctx.target else {
                    unreachable!("a hand-off without its minion");
                };
                let a = self.action.as_mut().expect("the blocked action");
                a.store_card_in = Some(card);
                let mut names: Vec<&'static str> = a
                    .played
                    .iter()
                    .filter(|&&(m, _)| m == a.acting)
                    .map(|&(_, n)| n)
                    .collect();
                let own = LIBRARY[ctx.card as usize].name;
                if let Some(k) = names.iter().position(|&n| n == own) {
                    names.remove(k);
                }
                let hand_off = crate::state::HandOff {
                    card,
                    minion: chosen,
                    kind: a.kind,
                    torpor_target: a.torpor_target,
                    target: a.target,
                    action_card: a.card.map(|p| p.card),
                    ability: a.source.zip(a.ability),
                    begun: false,
                };
                self.state.handed_off.0.push(hand_off);
                for name in names {
                    let ash = &mut self.state.seats[s.index()].ash;
                    if let Some(k) = ash.iter().position(|&c| LIBRARY[c as usize].name == name) {
                        let (c, copy) = ash.take(k);
                        self.state.cards[card.index()].stored.put(c, copy);
                    }
                }
            }
            Effect::FightsBlockerAsAlly { body, press } => {
                let m = MinionId(self.state.minions.len() as u32);
                let id = self.enter_play(CardInPlay {
                    body: Some(m),
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                });
                self.state.minions.push(crate::state::Minion::new(
                    s,
                    crate::state::MinionKind::Ally {
                        card: ctx.card,
                        id,
                        body,
                    },
                    body.life,
                ));
                *in_play = Some(id);
                if let Some(a) = self.action.as_mut() {
                    a.framed = Some(m);
                    a.statue = Some(m);
                    a.statue_press = press;
                    a.combat_at_once = true;
                }
            }
            Effect::BecomesAlly(body) => {
                let m = MinionId(self.state.minions.len() as u32);
                let id = self.enter_play(CardInPlay {
                    body: Some(m),
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                });
                self.state.minions.push(crate::state::Minion::new(
                    s,
                    crate::state::MinionKind::Ally {
                        card: ctx.card,
                        id,
                        body,
                    },
                    body.life,
                ));
                *in_play = Some(id);
                self.enter_card_contest(m);
            }
            // `PutOnActorNow`: physical card, one per name (spec §1.1.3);
            // `LastingOnActor`: effect-only stand-in (rules-qa 68.12).
            Effect::PutOnActorNow | Effect::PutOnActorNowStacking | Effect::LastingOnActor => {
                let actor = ctx.actor.expect("a combatant");
                let effect_only = effect == Effect::LastingOnActor;
                // Lasting ability grant is one per name.
                let once = effect == Effect::PutOnActorNow
                    || effect_only
                        && cards::lookup(ctx.card).is_some_and(|d| !d.abilities.is_empty());
                let copy = if effect_only {
                    crate::copies::CopyId::NONE
                } else {
                    *ctx.copy
                };
                let placed = self.state.minions[actor.index()]
                    .in_play
                    .then(|| {
                        self.place_now(
                            CardInPlay {
                                by: Some(actor),
                                effect_only,
                                ..CardInPlay::entering(ctx.card, copy, s, Some(actor), ctx.mode)
                            },
                            ModeLayers::FromEffects,
                            once,
                        )
                    })
                    .flatten();
                if let Some(id) = placed {
                    *in_play = Some(id);
                    let ends = cards::burns_at_combat_end(ctx.card, ctx.mode);
                    if let (true, Some(c)) = (ends, self.combat.as_mut()) {
                        c.burn_at_end.push(id);
                    }
                    let ends = cards::burns_at_action_end(ctx.card, ctx.mode);
                    if let (true, Some(a)) = (ends, self.action.as_mut()) {
                        a.burn_at_end.push(id);
                    }
                }
            }
            // +1 weapon damage; burned at action end if still in play
            // (LSJ 20100211-2), unless spared.
            Effect::CleaveWeapon => {
                let w = in_play.or(match ctx.target {
                    Target::Card(w) => Some(w),
                    _ => None,
                });
                if let (Some(w), Some(a)) = (w, self.action.as_mut()) {
                    a.cleaved.push(w);
                    let spared = cards::lookup(self.state.cards[w.index()].card).is_some_and(|d| {
                        d.abilities
                            .iter()
                            .any(|m| m.effects.contains(&Effect::SparedByCleave))
                    });
                    if !spared && !a.burn_at_end.contains(&w) {
                        a.burn_at_end.push(w);
                    }
                }
            }
            Effect::TrapPresses | Effect::BeastPresses { .. } => {
                let actor = ctx.actor.expect("a combatant");
                let id = self.enter_play(CardInPlay {
                    by: Some(actor),
                    counters: 3,
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                });
                let c = self.combat.as_mut().expect("combat");
                let owner = match effect {
                    Effect::BeastPresses { optional } => {
                        let i = c.side_of_minion(actor).expect("a combatant");
                        c.sides[i].bar_equipment(&mut self.state, false);
                        Some((i, optional))
                    }
                    _ => None,
                };
                c.traps.push((id, owner));
                *in_play = Some(id);
            }
            // Takes up to n of opposing vampire's blood.
            Effect::OpposingBloodOntoCard {
                n,
                back_after_combat,
            } => {
                let actor = ctx.actor.expect("a combatant");
                let c = self.combat.as_ref().expect("combat");
                let opposing = c
                    .sides
                    .iter()
                    .map(|side| side.minion)
                    .find(|&m| m != actor)
                    .expect("an opposing minion");
                let moved = n.min(self.state.minions[opposing.index()].blood);
                self.state.lose_blood(opposing, moved);
                let id = self.enter_play(CardInPlay {
                    by: Some(actor),
                    counters: moved,
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                });
                if back_after_combat {
                    self.combat
                        .as_mut()
                        .expect("combat")
                        .morbidity
                        .push((id, opposing));
                } else {
                    self.state.cards[id.index()].chosen = vec![opposing];
                }
                *in_play = Some(id);
            }
            // Placed on attempting minion before attempt fails.
            Effect::PutOnAttemptingNow => {
                let attempting = self.action.as_ref().and_then(|a| match a.state {
                    crate::actions::ActionState::Attempt(m) => Some(m),
                    _ => None,
                });
                if let Some(on) = attempting.filter(|m| self.state.minions[m.index()].present()) {
                    *in_play = self.place_now(
                        CardInPlay {
                            by: ctx.actor,
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(on), ctx.mode)
                        },
                        ModeLayers::FromEffects,
                        false,
                    );
                }
            }
            // Physical card (rules-qa 47.1); "only one" checks mask if printed.
            Effect::PutOnActingNow => {
                let acting = self.action.as_ref().map(|a| a.acting);
                let name = LIBRARY[ctx.card as usize].name;
                let only_one = cards::lookup(ctx.card).is_some_and(|d| {
                    d.modes[ctx.mode as usize].requires.iter().any(|r| {
                        matches!(r, Requirement::ActingHoldsNone(cards::Holding::Named(n)) if *n == name)
                    })
                });
                if let Some(on) = acting.filter(|m| self.state.minions[m.index()].present()) {
                    *in_play = self.place_now(
                        CardInPlay {
                            by: ctx.actor,
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(on), ctx.mode)
                        },
                        ModeLayers::FromEffects,
                        only_one,
                    );
                }
            }
            // Physical card on opponent (rules-qa 47.1).
            Effect::PutOnOpponent => {
                let actor = ctx.actor.expect("a combatant");
                let c = self.combat.as_ref().expect("combat");
                let on = c.sides[1 - c.side_of_minion(actor).expect("a combatant")].minion;
                *in_play = self.place_now(
                    CardInPlay {
                        by: Some(actor),
                        ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(on), ctx.mode)
                    },
                    ModeLayers::FromEffects,
                    false,
                );
            }
            Effect::ConvictionOnTarget => {
                let Target::Minion(host) = ctx.target else {
                    unreachable!("a conviction without its imbued")
                };
                self.state.minions[host.index()].conviction_played = true;
                if self.state.minions[host.index()].present()
                    && self.state.convictions(host).len() < 5
                {
                    *in_play = self.place_now(
                        CardInPlay::entering(ctx.card, *ctx.copy, s, Some(host), ctx.mode),
                        ModeLayers::FromEffects,
                        false,
                    );
                }
            }
            Effect::CompareCryptTopsWithBlocker { damage } => {
                let acting = ctx.actor.expect("the acting anarch");
                let blocker = match self.action.as_ref().map(|a| a.state) {
                    Some(crate::actions::ActionState::Blocked(b)) => b,
                    _ => unreachable!("Bear-Baiting without a block"),
                };
                let theirs = self.state.minions[blocker.index()].owner;
                let top = |st: &crate::state::GameState, s: SeatId| {
                    st.seats[s.index()]
                        .crypt
                        .to_cards()
                        .last()
                        .map(|&c| crate::crypt::CRYPT[c as usize].capacity)
                };
                let (mine, other) = (top(&self.state, s), top(&self.state, theirs));
                self.shuffle_crypt(s);
                self.shuffle_crypt(theirs);
                if mine.zip(other).is_some_and(|(m, o)| m < o) {
                    // Environmental damage (RTR 19970630).
                    self.damage_out_of_combat(acting, damage, false);
                } else {
                    if let Some(a) = self.action.as_mut() {
                        a.block_combat_canceled = true;
                    }
                    *in_play = self.place_now(
                        CardInPlay {
                            by: ctx.actor,
                            against: crate::ids::SeatSet::single(theirs),
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(acting), ctx.mode)
                        },
                        ModeLayers::Push,
                        false,
                    );
                }
            }
            // Replaced burn fires no burn triggers (LSJ 20021010); already
            // torpid stays there (LSJ 19970224).
            Effect::TorporInsteadOfBurning => {
                if let Some(crate::control::Burning::Minion(m)) = self.save_burning() {
                    if self.state.minions[m.index()].ready() {
                        self.minions_to_torpor(&[m]);
                    }
                }
            }
            Effect::RemoveActorFromGame => {
                if let Some(m) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                {
                    self.remove_from_game(m);
                }
            }
            // Burn replaced (LSJ 20100228); diablerist still burns blood.
            Effect::CancelDiablerie { diablerist_burns } => {
                let diablerist = self.burning_diablerist();
                if self.save_burning().is_some() {
                    if let Some(d) = diablerist {
                        self.state.burn_blood(d, diablerist_burns);
                    }
                }
            }
            // Victim still burns once (LSJ 20011008).
            Effect::BurnDiablerist => {
                // Controller chooses like any burn (LSJ 20070417).
                if let Some(d) = self
                    .burning_diablerist()
                    .filter(|d| self.state.minions[d.index()].present())
                {
                    self.burn_minion(d);
                }
            }
            Effect::GainHalfBurnedPreyVampireCapacity => {
                let Some(m) = ctx.actor else { return };
                let prey = self.state.prey(self.state.minions[m.index()].owner);
                let in_combat = self.combat.as_ref().and_then(|c| {
                    let i = c.side_of_minion(m)?;
                    let o = &c.sides[1 - i];
                    (self.state.minions[o.minion.index()].owner == prey)
                        .then_some(o.burned_capacity)
                        .flatten()
                });
                let capacity = in_combat.or_else(|| {
                    let a = self.action.as_ref()?;
                    a.burned_owners
                        .iter()
                        .rev()
                        .find_map(|&(s, _, k)| k.filter(|_| s == prey))
                });
                if let Some(k) = capacity {
                    self.state.gain_blood(m, k / 2);
                }
            }
            Effect::RememberTargetCard => {
                if let (Some(id), Target::Card(t)) = (*in_play, ctx.target) {
                    self.state.cards[id.index()].chosen_card = crate::state::SparseOption(Some(t));
                }
            }
            Effect::TargetSeatBurnsEdge => {
                if let Target::Seat(t) = ctx.target {
                    if self.state.seats[t.index()].has_edge {
                        self.lose_edge(t);
                    }
                }
            }
            Effect::TargetSeatDiscardsAtRandomBurnsTop { n, burn } => {
                if let Target::Seat(t) = ctx.target {
                    let k = (n as usize).min(self.state.seats[t.index()].hand.len());
                    self.discard_at_random(t, k);
                    self.burn_library_top(t, burn);
                    self.replace(t, k, None);
                }
            }
            // Clan read at resolution.
            Effect::ReadyOfTargetClanBurnBlood(n) => {
                if let Target::Minion(t) = ctx.target {
                    if let Some(clan) = self.state.minions[t.index()].clan() {
                        let ms: Vec<MinionId> = (0..self.state.minions.len())
                            .map(|i| MinionId(i as u32))
                            .filter(|&m| {
                                let v = &self.state.minions[m.index()];
                                m != t && v.ready() && v.is_vampire() && v.clan() == Some(clan)
                            })
                            .collect();
                        for m in ms {
                            self.state.burn_blood(m, n);
                        }
                    }
                }
            }
            Effect::AshPickToReady { lock } => {
                let Some((from, card)) = ctx.ash else { return };
                let since = self.state.seats[s.index()].previous_turn;
                let m = if ctx.ash_crypt {
                    let heap = &self.state.seats[from.index()];
                    let recent =
                        crate::state::Seat::burned_since(&heap.burned_from_play.0, since, |c| {
                            c != s
                        });
                    let Some(k) = heap
                        .ash_crypt
                        .pairs()
                        .position(|(c, copy)| c == card && recent.contains(&copy))
                    else {
                        return;
                    };
                    let heap = &mut self.state.seats[from.index()];
                    let (card, copy) = heap.ash_crypt.take(k);
                    heap.unmark_burned(copy);
                    let forced = self.state.controls_copy(s, card);
                    let m = self.add_minion(s, card, 1, false);
                    let v = &mut self.state.minions[m.index()];
                    v.copy = crate::copies::Untracked(copy);
                    v.origin = (from != s).then_some(from);
                    self.vampire_entered(s, m, card, forced);
                    m
                } else {
                    let heap = &self.state.seats[from.index()];
                    let recent =
                        crate::state::Seat::burned_since(&heap.burned_minion_cards.0, since, |c| {
                            c != s
                        });
                    let Some(k) = heap
                        .ash
                        .pairs()
                        .position(|(c, copy)| c == card && recent.contains(&copy))
                    else {
                        return;
                    };
                    let heap = &mut self.state.seats[from.index()];
                    let (card, copy) = heap.ash.take(k);
                    heap.burned_minion_cards.0.retain(|&(c, _, _)| c != copy);
                    heap.burned_allies.0.retain(|&c| c != copy);
                    let m = self.put_ally_in_play(s, card, copy);
                    if let crate::state::MinionKind::Ally { id, .. } =
                        self.state.minions[m.index()].kind
                    {
                        self.state.cards[id.index()].owner = from;
                    }
                    let life = self.state.minions[m.index()].blood;
                    if life > 1 {
                        self.state.lose_blood(m, life - 1);
                    }
                    m
                };
                if lock {
                    self.state.minions[m.index()].locked = true;
                }
            }
            Effect::AshEquipmentMovedToActor => {
                let (Some((from, card)), Some(m)) = (ctx.ash, ctx.actor) else {
                    return;
                };
                if !self.state.minions[m.index()].present() || !self.state.can_hold(m, card, &[]) {
                    return;
                }
                let heap = &mut self.state.seats[from.index()];
                let Some(k) = heap.ash.iter().position(|&c| c == card) else {
                    return;
                };
                let (card, copy) = heap.ash.take(k);
                let p = PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..PlayCtx::new(s, card, 0, Some(m), Target::Minion(m), 0)
                };
                if let Some(id) = self.put_equipment(s, m, p) {
                    let c = &mut self.state.cards[id.index()];
                    c.owner = from;
                    c.pathos = crate::state::Sparse(3);
                    c.pathos_seat = crate::state::SparseOption(Some(s));
                }
            }
            Effect::RememberBurnedController => {
                let in_combat = self.combat.as_ref().and_then(|c| {
                    let i = c.side_of_minion(ctx.actor?)?;
                    Some(c.sides[1 - i].minion)
                });
                let st = &self.state;
                let burned = in_combat.map(|v| st.minions[v.index()].owner).or_else(|| {
                    let a = self.action.as_ref()?;
                    match a.state {
                        crate::actions::ActionState::AfterDiablerie(_, v) => {
                            Some(st.minions[v.index()].owner)
                        }
                        _ => a
                            .burned_owners
                            .iter()
                            .find(|&&(_, _, k)| k.is_some())
                            .map(|&(s, _, _)| s),
                    }
                });
                if let (Some(id), Some(owner)) = (*in_play, burned) {
                    self.state.cards[id.index()].against = crate::ids::SeatSet::single(owner);
                }
            }
            Effect::BaronOfActorCity => {
                let Some(m) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                else {
                    return;
                };
                // Claimed title read after sect change.
                let city = match self.state.claimed_title(m) {
                    crate::crypt::Title::Prince(c)
                    | crate::crypt::Title::Archbishop(c)
                    | crate::crypt::Title::Baron(c) => Some(c),
                    _ if self.state.meets_sect_and_title_requirements(m) => {
                        Some(cards::MADE_UP_CITY)
                    }
                    _ => None,
                };
                if let Some(t) = city
                    .map(crate::crypt::Title::Baron)
                    .filter(|&t| self.state.may_gain_title(m, t))
                {
                    *in_play = self.place_now(
                        CardInPlay {
                            by: ctx.actor,
                            title: crate::state::SparseOption(Some(t)),
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(m), ctx.mode)
                        },
                        ModeLayers::FromEffects,
                        false,
                    );
                    // Made-up city picks an existing city in play (PIB
                    // 20150306).
                    if let Some(c) = in_play.filter(|_| city == Some(cards::MADE_UP_CITY)) {
                        let purpose = crate::draws::MinionPurpose::SecessionCity(c);
                        if !self.minion_of_options(s, s, purpose).is_empty() {
                            self.interrupts.push(crate::draws::Interrupt::MinionOf {
                                seat: s,
                                of: s,
                                purpose,
                            });
                        }
                    }
                }
            }
            // Cards on it burn (SFC 19960919); merged puts advanced lowest
            // (LSJ 20030422); created vampire burns (LSJ 20041201-2).
            Effect::UncontrolledToCryptBottom { to_actor } => {
                let (Some((region, _)), Some((i, card))) = (ctx.ash, ctx.commanded[0]) else {
                    return;
                };
                // Gone from region (e.g. prey ousted, rules-qa 124.42).
                let held = self.state.seats[region.index()]
                    .uncontrolled
                    .get(i as usize)
                    .is_some_and(|u| u.card == card);
                if !held {
                    return;
                }
                let slot = self.burn_slot(region, i as usize);
                let mut owner = region;
                let mut merged = None;
                if let Some(b) = slot.banished {
                    let v = &self.state.minions[b.minion.index()];
                    owner = v.owner_seat();
                    merged = v.merged.map(|base| (base, *v.merged_copy));
                    for c in b.cards {
                        let k = &self.state.cards[c.index()];
                        let (o, lib, copy) = (k.owner, k.card, *k.copy);
                        self.state.seats[o.index()].to_ash(lib, copy);
                    }
                }
                let crypt = &mut self.state.seats[owner.index()].crypt;
                if let Some((base, copy)) = merged {
                    crypt.put_at(0, base, copy);
                }
                if slot.card != crate::state::CREATED {
                    crypt.put_at(0, slot.card, *slot.copy);
                }
                let own = Cause::Effect(Source::Played {
                    card: ctx.card,
                    copy: *ctx.copy,
                });
                let to = to_actor.min(slot.counters);
                if let Some(a) = ctx
                    .actor
                    .filter(|&a| self.state.minions[a.index()].present())
                {
                    self.caused(own, |e| e.state.gain_blood(a, to));
                }
                let rest = (slot.counters - to) as i32;
                self.caused(own, |e| e.state.gain_pool(region, rest));
            }
            // Slot must still hold that card (D1).
            Effect::PutOnNamedSlot => {
                if let (Some((region, _)), Some((i, card))) = (ctx.ash, ctx.commanded[0]) {
                    let held = self.state.seats[region.index()]
                        .uncontrolled
                        .get(i as usize)
                        .is_some_and(|u| u.card == card);
                    if held {
                        *in_play = self.place_now(
                            CardInPlay {
                                on_slot: Some((region, i)),
                                ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                            },
                            ModeLayers::FromEffects,
                            false,
                        );
                    }
                }
            }
            Effect::PutOnTarget
            | Effect::PutInPlay
            | Effect::PutOnActor
            | Effect::PutOnActorRemembering
            | Effect::PutOnActorOnlyOne => {
                let host = match (effect, ctx.target) {
                    (Effect::PutOnTarget, Target::Minion(host)) => Some(host),
                    (Effect::PutOnTarget, Target::Uncontrolled(_)) => None,
                    (Effect::PutOnTarget, _) => unreachable!("put-on without a minion target"),
                    (
                        Effect::PutOnActor
                        | Effect::PutOnActorRemembering
                        | Effect::PutOnActorOnlyOne,
                        _,
                    ) => Some(ctx.actor.expect("actor")),
                    _ => None,
                };
                let against = match effect {
                    Effect::PutOnActorRemembering => self
                        .action
                        .as_ref()
                        .map_or(Default::default(), |a| a.directed_seats(&self.state)),
                    _ => Default::default(),
                };
                // "Only one" masked on play or checked here (spec §1.1.3).
                let on_slot = match (effect, ctx.target) {
                    (Effect::PutOnTarget, Target::Uncontrolled(i)) => Some((s, i)),
                    _ => None,
                };
                *in_play = self.place_now(
                    CardInPlay {
                        by: ctx.actor,
                        discipline: ctx.discipline,
                        chosen_clan: crate::state::SparseOption(ctx.clan),
                        against,
                        on_slot,
                        ..CardInPlay::entering(ctx.card, *ctx.copy, s, host, ctx.mode)
                    },
                    ModeLayers::FromEffects,
                    effect == Effect::PutOnActorOnlyOne,
                );
            }
            // Target gone on success: no steal, still paid (PIB 20121031).
            Effect::StealTargetAlly => {
                if let Target::Minion(m) = ctx.target {
                    if self.state.minions[m.index()].present() {
                        self.take_control(m, s, crate::control::ControlTerm::ForGood);
                    }
                }
            }
            // If still in hand and payable; not an action (LSJ 20080815).
            Effect::EquipNamed => {
                self.equip_named_from_hand(ctx, 0, 0, &[]);
            }
            // Named strike resolves without as-played cancel window
            // (rules-qa 131.5).
            Effect::PlayStrikeFromHandAsRanged(d) => {
                // Scrubbed in `rollout_clone`.
                let Some((card, mode)) = ctx.named else {
                    return;
                };
                let actor = ctx.actor.expect("actor");
                let inner_target = ctx.chosen_card.map_or(Target::None, Target::Card);
                let side = self.combat.as_ref().and_then(|c| c.side_of_minion(actor));
                if let Some(side) = side {
                    self.combat.as_mut().unwrap().sides[side].chosen = false;
                    let ok = self.strike_from_hand_targets(s, actor, d).contains(&(
                        card,
                        mode,
                        inner_target,
                    ));
                    let probe = PlayCtx {
                        discounts: ctx.discounts,
                        once_off: ctx.once_off,
                        locker: ctx.locker,
                        reducer: ctx.reducer,
                        blood_payer: ctx.blood_payer,
                        blood_locker: ctx.blood_locker,
                        ..PlayCtx::new(s, card, mode, Some(actor), inner_target, 0)
                    };
                    if ok && self.affordable_with_discounts(&probe) {
                        let hand = &mut self.state.seats[s.index()].hand;
                        if let Some(i) = hand.iter().position(|&c| c == card) {
                            let (_, copy) = hand.take(i);
                            let inner = PlayCtx {
                                copy: crate::copies::Untracked(copy),
                                ..probe
                            };
                            self.record_play_limits(s, card, mode, Some(actor));
                            self.resolve_play(inner, &mut []);
                            if let Some(c) = self.combat.as_mut() {
                                if let Some(si) = c.side_of_minion(actor) {
                                    c.sides[si].as_ranged = true;
                                }
                            }
                            return;
                        }
                    }
                    self.combat.as_mut().unwrap().sides[side].chosen = true;
                }
            }
            // Placed directly at inferior ignoring requirements (LSJ 20100204).
            Effect::AshRetainersOnActor { next_own_phase } => {
                let Some(m) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                else {
                    return;
                };
                // "Your next minion phase" skips current phase if active's own.
                let ends = if next_own_phase && self.state.in_minion_phase && s == self.state.active
                {
                    2
                } else {
                    1
                };
                let by = if next_own_phase { s } else { self.state.active };
                for card in ctx.ash_names.into_iter().flatten() {
                    let ash = &mut self.state.seats[s.index()].ash;
                    let Some(k) = ash.iter().rposition(|&c| c == card) else {
                        continue;
                    };
                    let (_, copy) = ash.take(k);
                    let play = PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..PlayCtx::new(s, card, 0, Some(m), Target::Minion(m), 0)
                    };
                    let id = self.put_retainer(s, m, play, true);
                    self.state.summoned.0.push((id, by, ends));
                }
            }
            Effect::SearchPutInPlayUpToX { vampire } => {
                if let Some(m) = ctx.actor {
                    self.interrupts.push(Interrupt::PutInPlaySearch {
                        seat: s,
                        minion: m,
                        x: ctx.x,
                        vampire,
                    });
                }
            }
            // Named retainer from hand if still there/payable; not an action.
            Effect::EmployNamed => {
                // Scrubbed in `rollout_clone`.
                let (Some((card, mode)), Some(m)) = (ctx.named, ctx.actor) else {
                    return;
                };
                let employ = |t: &Option<Terms>| {
                    matches!(
                        t,
                        Some(
                            Terms::EmployFromHand(_)
                                | Terms::EmployFromHandIgnoring(_)
                                | Terms::RecruitOrEmployFromHand
                        )
                    )
                };
                let terms = cards::lookup(ctx.card).and_then(|d| {
                    Some(d.modes[ctx.mode as usize].terms)
                        .filter(employ)
                        .or_else(|| d.abilities.iter().map(|a| a.terms).find(|t| employ(t)))
                        .flatten()
                });
                let ignore = matches!(terms, Some(Terms::EmployFromHandIgnoring(_)));
                let filter = match terms {
                    Some(Terms::EmployFromHand(f) | Terms::EmployFromHandIgnoring(f)) => Some(f),
                    _ => None,
                };
                let ok = self.state.minions[m.index()].present()
                    && self
                        .employable_from_hand_via(s, m, filter, ignore, ctx.card)
                        .contains(&(card, mode));
                if ok {
                    let (mut pool, mut blood) = (
                        cards::pool_cost(&self.state, s, card, Target::Minion(m)),
                        cards::blood_cost(&self.state, card, 0),
                    );
                    named_card_off(ctx, &mut pool, &mut blood);
                    let (pool, blood) = self.pay_named_discounts(ctx, pool, blood);
                    // Card cost surcharges apply when played via another card.
                    let blood = blood + self.card_surcharge(m, card, mode, 0);
                    self.state.seats[s.index()].resolving.0 += 1;
                    self.hire_paid(s, m, (card, mode), pool, blood);
                    self.state.seats[s.index()].resolving.0 -= 1;
                    self.replace(s, 1, None);
                    // Own-turn oust passes turn; out-of-turn handled by caller.
                    if pool > 0 && self.state.seats[s.index()].pool == 0 && s == self.state.active {
                        self.oust_and_pass(s);
                    }
                }
            }
            // Steal or move checks no requirements (spec §3.7.3.2).
            Effect::StealTargetCard | Effect::TargetCardToActor => {
                if let Target::Card(c) = ctx.target {
                    let acting = ctx.actor.expect("the acting minion");
                    if self.state.cards[c.index()].present()
                        && self
                            .state
                            .can_hold(acting, self.state.cards[c.index()].card, &[])
                        && !self.state.contests_itself(c, ctx.seat)
                    {
                        if matches!(effect, Effect::StealTargetCard) {
                            self.state.take_card(c, acting);
                        } else {
                            self.state.set_host(c, acting);
                        }
                    }
                }
            }
            Effect::DrainToCardEachRound => {
                let actor = ctx.actor.expect("a combatant");
                let id = self.enter_play(CardInPlay {
                    by: Some(actor),
                    ..CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode)
                });
                self.combat
                    .as_mut()
                    .expect("combat")
                    .drains
                    .push((id, actor));
                *in_play = Some(id);
            }
            Effect::TakeControlOfTargetCard => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].present() && self.state.card_controller(c) != s {
                        let k = &self.state.cards[c.index()];
                        let hosted_other = k.host.is_some()
                            && k.body.is_none()
                            && !(self.state.is_retainer(c) || cards::is_equipment_in_play(k.card));
                        self.give_card_control(c, s);
                        if hosted_other {
                            self.state.cards[c.index()].controller_override =
                                crate::state::Sparse(1);
                        }
                    }
                }
            }
            // Includes own; retainers/equipment on own allies must move
            // (LSJ 20080803-2).
            Effect::TakeControlOfAllRequiring(d) => {
                let filter = cards::CardFilter::Discipline(d);
                let taken: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        let k = &self.state.cards[c.index()];
                        k.present() && !k.effect_only && filter.matches(k.card)
                    })
                    .collect();
                for c in taken {
                    let k = &self.state.cards[c.index()];
                    let held = self.state.is_retainer(c) || cards::is_equipment_in_play(k.card);
                    let on_own_vampire = k.host.is_some_and(|h| {
                        let v = &self.state.minions[h.index()];
                        v.is_vampire() && v.owner == s
                    });
                    if self.state.card_controller(c) != s && !(held && k.host.is_some()) {
                        let hosted_other = k.host.is_some() && k.body.is_none() && !held;
                        self.give_card_control(c, s);
                        if hosted_other {
                            self.state.cards[c.index()].controller_override =
                                crate::state::Sparse(1);
                        }
                    }
                    if held && !on_own_vampire {
                        let purpose =
                            crate::draws::MinionPurpose::HostCardOn(c, cards::Holder::Vampire);
                        if !self.minion_of_options(s, s, purpose).is_empty() {
                            self.interrupts.push(Interrupt::MinionOf {
                                seat: s,
                                of: s,
                                purpose,
                            });
                        }
                    }
                }
            }
            // Source must still hold that vampire (D1).
            Effect::UncontrolledSourceBloodToTarget(n) => {
                let (Target::Uncontrolled(i), Some((t, _)), Some((j, card))) =
                    (ctx.target, ctx.ash, ctx.commanded[0])
                else {
                    unreachable!("Undue Influence's slots");
                };
                let (i, j) = (i as usize, j as usize);
                let region = &self.state.seats[t.index()].uncontrolled;
                if region.get(j).is_some_and(|x| x.card == card)
                    && !(t == s && i == j)
                    && i < self.state.seats[s.index()].uncontrolled.len()
                {
                    let k = n.min(self.state.seats[t.index()].uncontrolled[j].counters);
                    self.state.seats[t.index()].uncontrolled[j].counters -= k;
                    self.state.add_uncontrolled_blood(s, i, k);
                }
            }
            Effect::UncontrolledSourceBloodToPool(n) => {
                if let (Some((t, _)), Some((j, card))) = (ctx.ash, ctx.commanded[0]) {
                    let region = &mut self.state.seats[t.index()].uncontrolled;
                    if let Some(u) = region.get_mut(j as usize).filter(|u| u.card == card) {
                        let k = n.min(u.counters);
                        u.counters -= k;
                        self.state.gain_pool(s, k as i32);
                    }
                }
            }
            Effect::ShuffleAshIntoLibraryUpTo(n) => {
                self.interrupts.push(Interrupt::AshurPicks {
                    seat: s,
                    left: n,
                    to_library: true,
                });
            }
            Effect::UncontrolledTargetToReadyIfFull => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("a slot target");
                };
                let i = i as usize;
                if i < self.state.seats[s.index()].uncontrolled.len() {
                    let (capacity, _) = self.state.slot_vampire(s, i);
                    if self.state.seats[s.index()].uncontrolled[i].counters >= capacity {
                        let m = self.slot_to_ready(s, i);
                        if self.entry_tolls(s, m) {
                            self.oust(s);
                        }
                    }
                }
            }
            Effect::AshPickSeatTakesCard => {
                if let (Some(id), Some((t, _))) = (*in_play, ctx.ash) {
                    self.give_card_control(id, t);
                }
            }
            Effect::TargetSeatTakesCard => {
                if let (Some(id), Target::Seat(t)) = (*in_play, ctx.target) {
                    self.give_card_control(id, t);
                }
            }
            Effect::ActingSeatTakesCard => {
                let to = self
                    .action
                    .as_ref()
                    .map(|a| self.state.minions[a.acting.index()].owner);
                if let (Some(id), Some(to)) = (*in_play, to) {
                    self.give_card_control(id, to);
                }
            }
            Effect::DualFormCopy => {
                let (Some(id), Some(a)) = (*in_play, ctx.actor) else {
                    unreachable!("Dual Form without its card or vampire");
                };
                self.state.minions[a.index()].capacity_less += 1;
                let cap = self.state.capacity_of(a).unwrap_or(1);
                let levels = cards::DISCIPLINE_KEYS.map(|k| self.state.discipline_level(a, k));
                let clan = self.state.minions[a.index()].clan();
                let sect = self.state.sect_of(a).expect("a vampire");
                let m = MinionId(self.state.minions.len() as u32);
                self.state.minions.push(crate::state::Minion {
                    locked: true,
                    copy_of: Some((cap, levels)),
                    // Copy of a copy joins the original's set (LSJ 20050117).
                    dual_of: Some(self.state.minions[a.index()].dual_of.unwrap_or(a)),
                    ..crate::state::Minion::new(
                        s,
                        crate::state::MinionKind::Created {
                            card: ctx.card,
                            id,
                            clan,
                            sect,
                            born: &crate::state::NEWBORN,
                        },
                        0,
                    )
                });
                self.state.cards[id.index()].body = Some(m);
            }
            Effect::DescendActor => {
                if let (Some(id), Some(m)) = (*in_play, ctx.actor) {
                    self.descend(m, id);
                }
            }
            Effect::DerangeTarget => {
                if let (Some(id), Target::Minion(t), Some(a)) = (*in_play, ctx.target, ctx.actor) {
                    let st = &self.state;
                    if let (Some(clan), Some(sect)) = (st.minions[a.index()].clan(), st.sect_of(a))
                    {
                        self.state.minions[t.index()].deranged = Some((clan, sect, id));
                        self.consider(t, sect, id);
                        self.clan_override(t, clan, id, false);
                    }
                }
            }
            Effect::EnterWithCounters(n) => {
                let id = in_play.expect("counters on a card that entered play");
                self.state.cards[id.index()].counters = n;
            }
            Effect::EnterWithCountersPerMethuselah => {
                let id = in_play.expect("counters on a card that entered play");
                self.state.cards[id.index()].counters = self.state.living().min(255) as u8;
            }
            Effect::BloodMovesFromTarget => {
                if let Target::Minion(f) = ctx.target {
                    if self.state.minions[f.index()].ready() {
                        self.interrupts.push(Interrupt::CircleBlood {
                            seat: s,
                            among: crate::draws::MoveAmong::From(f),
                            from: None,
                            to: None,
                            equipment: false,
                            moving: None,
                            paired: [None; 12],
                        });
                    }
                }
            }
            // Burns at once if 0 counters (LSJ 20070308).
            Effect::EnterWithCountersPerX { per, plus } => {
                let id = in_play.expect("counters on a card that entered play");
                let n = per * ctx.x + plus;
                self.state.cards[id.index()].counters = n;
                if n == 0 {
                    self.burn_without_counters(id);
                }
            }
            Effect::EntersLocked => {
                let id = in_play.expect("a card that entered play");
                self.state.cards[id.index()].locked = true;
            }
            Effect::ChooseUncontrolledTarget => {
                if let (Some(id), Target::Uncontrolled(i)) = (*in_play, ctx.target) {
                    let slot = &self.state.seats[s.index()].uncontrolled[i as usize];
                    let (card, copy) = (slot.card, slot.copy);
                    self.state.cards[id.index()].chosen_crypt = Some(card);
                    self.state.cards[id.index()].chosen_copy = copy;
                }
            }
            Effect::LockTargetsSkipUnlock => {
                let second = ctx.picks[0];
                let first = match ctx.target {
                    Target::Minion(m) => Some(m),
                    _ => None,
                };
                for m in [first, second].into_iter().flatten() {
                    let v = &mut self.state.minions[m.index()];
                    if v.present() {
                        v.locked = true;
                        v.skip_unlock = true;
                    }
                }
            }
            Effect::GiveHold { to, of } => {
                let recipient = match to {
                    cards::Recipient::Target => match ctx.target {
                        Target::Seat(t) => Some(t),
                        _ => None,
                    },
                    cards::Recipient::ActingController => self.action.as_ref().map(|a| a.seat),
                    cards::Recipient::Active => Some(self.state.active),
                };
                if let Some(r) = recipient {
                    *in_play = self.place_now(
                        CardInPlay::entering(ctx.card, *ctx.copy, s, None, ctx.mode),
                        ModeLayers::FromEffects,
                        false,
                    );
                    if let Some(id) = *in_play {
                        self.give_card_control(id, r);
                        match ctx.ash {
                            // Named at announcement (D1).
                            Some((from, card)) => self.store_from_ash(id, from, card),
                            None => self.interrupts.push(Interrupt::StoreFromAshOf {
                                seat: s,
                                card: id,
                                from: r,
                                of,
                            }),
                        }
                    }
                }
            }
            Effect::PutOnActionCard => {
                let on = self
                    .action
                    .as_ref()
                    .and_then(|a| a.card_in_play(&self.state));
                if let Some(on) = on {
                    let host = self.state.cards[on.index()].host;
                    *in_play = self.place_now(
                        CardInPlay {
                            on_card: Some(on),
                            by: ctx.actor,
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, host, ctx.mode)
                        },
                        ModeLayers::FromEffects,
                        false,
                    );
                }
            }
            Effect::PutOnTargetCard => {
                if let Target::Card(on) = ctx.target {
                    if self.state.cards[on.index()].present() {
                        let host = self.state.cards[on.index()].host;
                        *in_play = self.place_now(
                            CardInPlay {
                                on_card: Some(on),
                                by: ctx.actor,
                                ..CardInPlay::entering(ctx.card, *ctx.copy, s, host, ctx.mode)
                            },
                            ModeLayers::FromEffects,
                            false,
                        );
                    }
                }
            }
            Effect::PutOnActionTargetCard => {
                let on = self.action.as_ref().and_then(|a| a.target_card());
                if let Some(on) = on.filter(|on| self.state.cards[on.index()].present()) {
                    let host = self.state.cards[on.index()].host;
                    *in_play = self.place_now(
                        CardInPlay {
                            on_card: Some(on),
                            by: ctx.actor,
                            ..CardInPlay::entering(ctx.card, *ctx.copy, s, host, ctx.mode)
                        },
                        ModeLayers::FromEffects,
                        false,
                    );
                }
            }
            Effect::PutOnTargetCardStoring(of) => {
                if let Target::Card(gun) = ctx.target {
                    let host = self.state.cards[gun.index()].host;
                    if self.state.cards[gun.index()].in_play {
                        *in_play = self.place_now(
                            CardInPlay {
                                on_card: Some(gun),
                                ..CardInPlay::entering(ctx.card, *ctx.copy, s, host, ctx.mode)
                            },
                            ModeLayers::FromEffects,
                            false,
                        );
                        if let Some(card) = *in_play {
                            self.interrupts.push(Interrupt::StoreOwnHand {
                                seat: s,
                                card,
                                left: 1,
                                of,
                                replace: true,
                                earmarked: false,
                                optional: false,
                                payer: None,
                            });
                        }
                    }
                }
            }
            Effect::RearrangeEquipment => {
                for seat in self.state.clockwise_from(ctx.seat) {
                    let st = &self.state;
                    let cards: Vec<CardId> = st
                        .minions_of(seat)
                        .filter(|&m| st.minions[m.index()].ready())
                        .flat_map(|m| st.equipment_on(m))
                        .filter(|&id| !st.pinned(id))
                        .collect();
                    for card in cards {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat,
                            of: seat,
                            purpose: crate::draws::MinionPurpose::Rearrange(card),
                        });
                    }
                }
            }
            // Card chosen from hand before replacing (LSJ 20041130).
            Effect::StoreFromOwnHand => {
                let card = in_play.expect("a card that entered play");
                self.interrupts.push(Interrupt::StoreOwnHand {
                    seat: ctx.seat,
                    card,
                    left: 1,
                    of: cards::CardFilter::Any,
                    replace: true,
                    earmarked: false,
                    optional: false,
                    payer: None,
                });
            }
            // Searched from hand at resolution (LSJ 20091206).
            Effect::StoreOneFromHandPaid(of) => {
                let card = in_play.expect("a card that entered play");
                let payer = ctx.actor;
                let earmarked = !self.state.seats[s.index()].earmarked.is_empty();
                if !self
                    .paid_store_candidates(ctx.seat, of, earmarked, payer)
                    .is_empty()
                {
                    self.interrupts.push(Interrupt::StoreOwnHand {
                        seat: ctx.seat,
                        card,
                        left: 1,
                        of,
                        replace: false,
                        earmarked,
                        optional: false,
                        payer,
                    });
                } else {
                    self.state.seats[s.index()].earmarked.clear();
                }
            }
            // Chosen at resolution from announced hand (PIB 20150428).
            Effect::StoreOneFromHand(of) => {
                let card = in_play.expect("a card that entered play");
                if !self.store_candidates(ctx.seat, of, true).is_empty() {
                    self.interrupts.push(Interrupt::StoreOwnHand {
                        seat: ctx.seat,
                        card,
                        left: 1,
                        of,
                        replace: false,
                        earmarked: true,
                        optional: false,
                        payer: None,
                    });
                } else {
                    self.state.seats[s.index()].earmarked.clear();
                }
            }
            Effect::StoreFromHandX(of) => {
                let card = in_play.expect("a card that entered play");
                // Non-action stores from hand before replacement (PIB
                // 20150428).
                let declares = cards::lookup(ctx.card).expect("definition").modes
                    [ctx.mode as usize]
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::DeclareAction(_)));
                if !declares {
                    let seat = &mut self.state.seats[s.index()];
                    seat.earmarked = seat
                        .hand
                        .pairs()
                        .filter(|&(c, _)| of.matches(c))
                        .map(|(_, copy)| copy)
                        .collect();
                }
                if ctx.x > 0 && !self.store_candidates(ctx.seat, of, true).is_empty() {
                    self.interrupts.push(Interrupt::StoreOwnHand {
                        seat: ctx.seat,
                        card,
                        left: ctx.x,
                        of,
                        replace: false,
                        earmarked: true,
                        optional: false,
                        payer: None,
                    });
                } else {
                    self.state.seats[s.index()].earmarked.clear();
                    self.burn_card_in_play(card);
                }
            }
            Effect::UnlockActorIfClanCapacity { clan, n } => {
                if let Some(m) = ctx.actor {
                    if clan.is_none_or(|c| self.state.minions[m.index()].clan() == Some(c))
                        && self.state.capacity_of(m).is_some_and(|c| c >= n)
                    {
                        self.effect_unlock(m);
                    }
                }
            }
            Effect::EnterWithCountersPerOwnAnarch => {
                let id = in_play.expect("counters on a card that entered play");
                let n = self
                    .state
                    .minions_of(s)
                    .filter(|&m| {
                        self.state.minions[m.index()].is_vampire()
                            && self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch)
                    })
                    .count();
                self.state.cards[id.index()].counters = n.min(u8::MAX as usize) as u8;
            }
            Effect::RememberTargetSeat => {
                let id = in_play.expect("the card put in play");
                if let Target::Seat(of) = ctx.target {
                    self.state.cards[id.index()].against = crate::ids::SeatSet::single(of);
                }
            }
            Effect::RememberTargetSeatsVotes => {
                let id = in_play.expect("the card put in play");
                if let Target::Seat(of) = ctx.target {
                    let x = self
                        .state
                        .titled_left
                        .iter()
                        .rev()
                        .find(|&&(s, _)| s == of)
                        .map_or(0, |&(_, n)| n);
                    let c = &mut self.state.cards[id.index()];
                    c.against = crate::ids::SeatSet::single(of);
                    c.counters = x;
                    c.fixed_x = x;
                }
            }
            Effect::HoldTargetVampire => {
                let id = in_play.expect("the card put in play");
                if let Target::Minion(t) = ctx.target {
                    let v = &self.state.minions[t.index()];
                    if let (true, crate::state::MinionKind::Vampire(card)) =
                        (v.present() && v.in_torpor, v.kind)
                    {
                        let (copy, owner, merged) = (*v.copy, v.owner, v.merged);
                        let merged_copy = *v.merged_copy;
                        for ci in 0..self.state.cards.len() {
                            let c = &self.state.cards[ci];
                            if c.in_play && c.host == Some(t) {
                                self.burn_card_in_play(CardId(ci as u32));
                            }
                        }
                        self.state.users_last_controller(t);
                        let v = &mut self.state.minions[t.index()];
                        v.clear_blood();
                        v.in_play = false;
                        if let Some(base) = merged {
                            self.state.seats[owner.index()]
                                .ash_crypt
                                .put(base, merged_copy);
                        }
                        self.state.cards[id.index()].held_vampire =
                            Some((card, crate::copies::Untracked(copy), owner));
                    }
                }
            }
            Effect::EnterWithCountersPerOwn { clans, allies } => {
                let id = in_play.expect("counters on a card that entered play");
                let n = self
                    .state
                    .minions_of(s)
                    .filter(|&m| {
                        self.state.minions[m.index()]
                            .clan()
                            .is_some_and(|c| clans.contains(&c))
                            || self.state.ally_of(m, allies)
                    })
                    .count();
                self.state.cards[id.index()].counters = n.min(u8::MAX as usize) as u8;
                if n == 0 {
                    self.burn_without_counters(id);
                }
            }
            Effect::MoveBloodTargetToPoolX => {
                let t = ctx.target.minion();
                let moved = ctx.x.min(self.state.minions[t.index()].blood);
                self.state.lose_blood(t, moved);
                self.state.gain_pool(s, moved as i32);
            }
            Effect::Layer(modifier) => {
                // No layer if card did not enter (LSJ 20071015) or unattached
                // trophy (rulebook "Trophy").
                let Some(source) = *in_play else {
                    return;
                };
                if !self.state.cards[source.index()].in_play {
                    return;
                }
                if cards::is_trophy(ctx.card) && self.state.cards[source.index()].host.is_none() {
                    return;
                }
                self.state.layers.push(Layer {
                    scope: Scope::InPlay,
                    modifier,
                    source,
                });
            }
            // Created vampires burn instead of returning (LSJ 20041201-2).
            Effect::KaymakliNightmares => {
                for t in self.state.clockwise_from(s) {
                    let n_slots = self.state.seats[t.index()].uncontrolled.len();
                    let slots: Vec<_> = (0..n_slots).map(|_| self.burn_slot(t, 0)).collect();
                    let mut n = 0;
                    for slot in slots {
                        self.state.gain_pool(t, slot.counters as i32);
                        if let Some(b) = slot.banished {
                            for c in b.cards {
                                let ci = &self.state.cards[c.index()];
                                let (owner, card, copy) = (ci.owner, ci.card, *ci.copy);
                                self.state.seats[owner.index()].to_ash(card, copy);
                            }
                        }
                        if slot.card != crate::state::CREATED {
                            self.state.seats[t.index()].crypt.put(slot.card, *slot.copy);
                            n += 1;
                        }
                    }
                    self.shuffle_crypt(t);
                    for _ in 0..n {
                        let seat = &mut self.state.seats[t.index()];
                        let Some((card, copy)) = seat.crypt.take_top() else {
                            break;
                        };
                        seat.uncontrolled.push(crate::state::UncontrolledSlot {
                            card,
                            copy: crate::copies::Untracked(copy),
                            counters: 0,
                            banished: None,
                        });
                    }
                }
            }
            Effect::PetraResonance => {
                let shown: Vec<(SeatId, u8)> = self
                    .state
                    .clockwise_from(s)
                    .into_iter()
                    .filter_map(|t| {
                        let top = *self.state.seats[t.index()].crypt.last()?;
                        Some((t, crate::crypt::CRYPT[top as usize].capacity))
                    })
                    .collect();
                for &(t, _) in &shown {
                    self.reveal_top(t, true);
                }
                if let (Some(hi), Some(lo)) = (
                    shown.iter().map(|&(_, c)| c).max(),
                    shown.iter().map(|&(_, c)| c).min(),
                ) {
                    let count = |c: u8| shown.iter().filter(|&&(_, k)| k == c).count();
                    let mut loss = vec![0; self.state.seats.len()];
                    if count(hi) > 1 || count(lo) > 1 {
                        for &(t, _) in &shown {
                            loss[t.index()] = 1;
                        }
                    } else if hi != lo {
                        let (winner, loser) = (
                            shown.iter().find(|&&(_, c)| c == hi).expect("highest").0,
                            shown.iter().find(|&&(_, c)| c == lo).expect("lowest").0,
                        );
                        let taken = 3.min(self.state.seats[loser.index()].pool);
                        self.state.gain_pool(winner, taken);
                        loss[loser.index()] = taken;
                    }
                    for &(t, _) in &shown {
                        self.shuffle_crypt(t);
                    }
                    self.burn_pool_batch(&loss);
                }
            }
            Effect::SearchLibraryToHandOrHavenOnActor(filter) => {
                self.interrupts.push(Interrupt::LibraryToHand {
                    seat: s,
                    filter,
                    haven_on: ctx.actor,
                    top: false,
                    shown: true,
                    may: None,
                });
            }
            Effect::SearchLibraryToTop(filter) => {
                self.interrupts.push(Interrupt::LibraryToHand {
                    seat: s,
                    filter,
                    haven_on: None,
                    top: true,
                    shown: true,
                    may: None,
                });
            }
            // "Younger" compares actor live vs slot printed (spec §5.1).
            Effect::BloodToOwnUncontrolled { filter, n } => {
                let picks = cards::uncontrolled_picks(
                    &self.state,
                    s,
                    ctx.actor.expect("an acting vampire"),
                    filter,
                );
                for i in picks {
                    self.state.add_uncontrolled_blood(s, i as usize, n);
                }
            }
            // Read as it resolves (rules-digest D13).
            Effect::BloodToOwnVampires {
                filter,
                n,
                every_methuselah,
            } => {
                let seats: Vec<SeatId> = if every_methuselah {
                    self.state.clockwise_from(s)
                } else {
                    vec![s]
                };
                let ms: Vec<MinionId> = seats
                    .into_iter()
                    .flat_map(|o| self.state.minions_of(o).collect::<Vec<_>>())
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.present()
                            && v.is_vampire()
                            && filter.iter().all(|&r| {
                                cards::holds_for_minion(
                                    r,
                                    &self.state,
                                    s,
                                    None,
                                    ctx.actor,
                                    m,
                                    self.action.as_ref(),
                                )
                            })
                    })
                    .collect();
                for m in ms {
                    self.state.gain_blood(m, n);
                }
            }
            // All discarded at once, then replaced unseen (LSJ 20100119).
            Effect::TargetDiscardsAllOf {
                filter,
                blood_each,
                put_on_actor,
            } => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a hand discard without its Methuselah");
                };
                self.peek(s, t);
                let seat = &mut self.state.seats[t.index()];
                let gone = seat.hand.take_unless(|c| !filter.matches(c));
                let k = gone.len();
                for (c, copy) in gone {
                    seat.to_ash(c, copy);
                }
                // Picked at resolution from revealed discards (D1).
                if let (Some(of), Some(minion)) = (put_on_actor, ctx.actor) {
                    if k > 0 {
                        self.interrupts.push(Interrupt::MayPutDiscardedOnActor {
                            seat: s,
                            from: t,
                            minion,
                            last: k as u8,
                            of,
                        });
                    }
                }
                self.replace(t, k, None);
                if let Some(a) = ctx.actor {
                    let gain = (k as u8).saturating_mul(blood_each);
                    if gain > 0 && self.state.minions[a.index()].present() {
                        self.state.gain_blood(a, gain);
                    }
                }
            }
            // Re-check legality/destination (ANK 20210124; D1); one legal
            // target suffices, keeping controller, mode, and counters.
            Effect::TargetCardToChosen(h) => {
                if let (Target::Card(c), Some(m)) = (ctx.target, ctx.chosen) {
                    if self.card_destination_ok(ctx.seat, c, h, m) {
                        self.move_card_onto(c, m);
                    }
                }
            }
            Effect::BurnActorRetainers => {
                let a = ctx.actor.expect("actor");
                let retainers: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        self.state.cards[c.index()].present()
                            && self.state.cards[c.index()].host == Some(a)
                            && self.state.is_retainer(c)
                    })
                    .collect();
                for c in retainers {
                    self.burn_card_in_play(c);
                }
            }
            Effect::ActorBloodToTargetX => {
                let (Some(a), t) = (ctx.actor, ctx.target.minion()) else {
                    unreachable!("an actor and a target");
                };
                if self.state.minions[a.index()].present()
                    && self.state.minions[t.index()].present()
                {
                    let moved = ctx.x.min(self.state.minions[a.index()].blood);
                    self.state.lose_blood(a, moved);
                    self.state.gain_blood(t, moved);
                }
            }
            Effect::LockTargets => {
                let spec = cards::lookup(ctx.card)
                    .and_then(|d| d.modes[ctx.mode as usize].target)
                    .expect("a minion target");
                let first = match ctx.target {
                    Target::Minion(t) => Some(t),
                    _ => None,
                };
                for t in [first, ctx.picks[0]].into_iter().flatten() {
                    if self.state.minions[t.index()].present()
                        && self.minion_target_qualifies(s, spec, ctx.actor, t)
                    {
                        self.state.minions[t.index()].locked = true;
                    }
                }
            }
            Effect::BloodToTargets(n) => {
                let spec = cards::lookup(ctx.card)
                    .and_then(|d| d.modes[ctx.mode as usize].target)
                    .expect("a minion target");
                let first = match ctx.target {
                    Target::Minion(t) => Some(t),
                    _ => None,
                };
                for t in [first, ctx.picks[0]].into_iter().flatten() {
                    if self.state.minions[t.index()].present()
                        && self.minion_target_qualifies(s, spec, ctx.actor, t)
                    {
                        self.state.gain_blood(t, n);
                    }
                }
            }
            Effect::SearchEquipOntoTarget(filter) => {
                if let (Target::Minion(m), Some(id)) = (ctx.target, *in_play) {
                    if self.state.minions[m.index()].present() {
                        self.interrupts
                            .push(crate::draws::Interrupt::SearchEquipFor {
                                seat: s,
                                minion: m,
                                linked: Some((id, filter)),
                            });
                    }
                }
            }
            Effect::GainEdgeOrBurnItForPool(n) => {
                if self.state.seats[s.index()].has_edge {
                    self.interrupts.push(Interrupt::MayBurnEdgeForPool {
                        seat: s,
                        minion: ctx.actor.expect("an acting minion"),
                        n,
                    });
                } else {
                    self.gain_edge(s);
                }
            }
            // Each still in torpor is rescued without paying blood
            // (ANK 20181017; D1).
            Effect::TargetsLeaveTorpor => {
                for t in [
                    match ctx.target {
                        Target::Minion(t) => Some(t),
                        _ => None,
                    },
                    ctx.picks[0],
                ]
                .into_iter()
                .flatten()
                {
                    let v = &self.state.minions[t.index()];
                    if v.present() && v.in_torpor {
                        self.leave_torpor_or_rescue(ctx, t, true);
                    }
                }
            }
            Effect::DamageTargets(n) => {
                for t in [
                    match ctx.target {
                        Target::Minion(t) => Some(t),
                        _ => None,
                    },
                    ctx.picks[0],
                ]
                .into_iter()
                .flatten()
                {
                    if self.state.minions[t.index()].present() {
                        self.damage_out_of_combat(t, n, false);
                    }
                }
            }
            // Named copy checked in `succeed`; no-op if none.
            Effect::TargetDiscardsNamed { then } => {
                let (Target::Seat(t), Some(named)) = (ctx.target, ctx.ash_names[0]) else {
                    return;
                };
                let name = LIBRARY[named as usize].name;
                let hand = &self.state.seats[t.index()].hand;
                if let Some(i) = hand.iter().position(|&c| LIBRARY[c as usize].name == name) {
                    let seat = &mut self.state.seats[t.index()];
                    let (card, copy) = seat.hand.take(i);
                    seat.to_ash(card, copy);
                    self.replace(t, 1, None);
                    if let (Some((blood, pool)), Some(m)) = (then, ctx.actor) {
                        if self.state.minions[m.index()].blood >= blood {
                            self.interrupts.push(Interrupt::MayBurnBloodToBurnPool {
                                seat: s,
                                minion: m,
                                of: t,
                                blood,
                                pool,
                            });
                        }
                    }
                }
            }
            Effect::DiscardNamedFromHand(name) => {
                let hand = &self.state.seats[s.index()].hand;
                if let Some(i) = hand.iter().position(|&c| LIBRARY[c as usize].name == name) {
                    let seat = &mut self.state.seats[s.index()];
                    let (card, copy) = seat.hand.take(i);
                    seat.to_ash(card, copy);
                    self.replace(s, 1, None);
                }
            }
            Effect::ShatterAtCopies { copies, burn } => {
                let host = in_play.and_then(|id| self.state.cards[id.index()].host);
                let on: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        let k = &self.state.cards[c.index()];
                        host.is_some() && k.present() && k.host == host && k.card == ctx.card
                    })
                    .collect();
                if on.len() >= copies as usize {
                    for c in on {
                        self.burn_card_in_play(c);
                    }
                    for (i, seat) in self.state.seats.iter_mut().enumerate() {
                        if i != s.index() && !seat.ousted && seat.shattered.0 == 0 {
                            seat.shattered.0 = burn;
                        }
                    }
                }
            }
            Effect::RaiseAshAllyWithThis { extra } => {
                let Some((from, card)) = ctx.ash else {
                    unreachable!("an ash ally named at play");
                };
                let heap = &self.state.seats[from.index()];
                if ctx.ash_crypt {
                    let found = heap
                        .ash_crypt
                        .pairs()
                        .position(|(c, copy)| c == card && heap.was_burned_from_play(copy));
                    if let Some(k) = found {
                        let heap = &mut self.state.seats[from.index()];
                        let (card, copy) = heap.ash_crypt.take(k);
                        heap.unmark_burned(copy);
                        let m = self.raise_crypt_ally(s, card, copy, from);
                        self.state.minions[m.index()].blood += extra;
                        if self.state.minions[m.index()].present() {
                            *in_play = self.place_now(
                                CardInPlay {
                                    by: ctx.actor,
                                    ..CardInPlay::entering(
                                        ctx.card,
                                        *ctx.copy,
                                        s,
                                        Some(m),
                                        ctx.mode,
                                    )
                                },
                                ModeLayers::FromEffects,
                                false,
                            );
                        }
                    }
                    return;
                }
                let found = heap
                    .ash
                    .pairs()
                    .position(|(c, copy)| c == card && heap.burned_allies.0.contains(&copy));
                if let Some(k) = found {
                    let heap = &mut self.state.seats[from.index()];
                    let (card, copy) = heap.ash.take(k);
                    heap.burned_allies.0.retain(|&c| c != copy);
                    let m = self.put_ally_in_play(s, card, copy);
                    if let crate::state::MinionKind::Ally { id, .. } =
                        self.state.minions[m.index()].kind
                    {
                        self.state.cards[id.index()].owner = from;
                    }
                    self.state.minions[m.index()].blood += extra;
                    if self.state.minions[m.index()].present() {
                        *in_play = self.place_now(
                            CardInPlay {
                                by: ctx.actor,
                                ..CardInPlay::entering(ctx.card, *ctx.copy, s, Some(m), ctx.mode)
                            },
                            ModeLayers::FromEffects,
                            false,
                        );
                    }
                }
            }
            Effect::ActingBloodToNew(n) => {
                let to = in_play.and_then(|id| self.state.cards[id.index()].body);
                if let (Some(from), Some(to)) = (ctx.actor, to) {
                    let n = n.min(self.state.minions[from.index()].blood);
                    self.state.lose_blood(from, n);
                    self.state.minions[to.index()].blood += n;
                }
            }
            Effect::BankBloodToNew(n) => {
                if let Some(to) = in_play.and_then(|id| self.state.cards[id.index()].body) {
                    self.state.gain_blood(to, n);
                }
            }
            // Missing or re-entered ash fails (RTR 19980928); enters as new
            // minion, no NRA (LSJ 20010627). "Since last turn" is actor's
            // (LSJ 20020429); keeps owner, controlled by actor.
            Effect::AshMinionCardToHand | Effect::AshMinionCardToPlay => {
                let Some((from, card)) = ctx.ash else { return };
                let since = self.state.seats[s.index()].previous_turn;
                let heap = &self.state.seats[from.index()];
                let recent =
                    crate::state::Seat::burned_since(&heap.burned_minion_cards.0, since, |_| true);
                let Some(k) = heap
                    .ash
                    .pairs()
                    .position(|(c, copy)| c == card && recent.contains(&copy))
                else {
                    return;
                };
                if effect == Effect::AshMinionCardToPlay
                    && !LIBRARY[card as usize].types.contains(&CardType::Ally)
                    && ctx.actor.is_some_and(|a| {
                        !self.state.minions[a.index()].present() || self.state.no_retainers(a)
                    })
                {
                    return;
                }
                let heap = &mut self.state.seats[from.index()];
                let (card, copy) = heap.ash.take(k);
                heap.burned_minion_cards.0.retain(|&(c, _, _)| c != copy);
                heap.burned_allies.0.retain(|&c| c != copy);
                if effect == Effect::AshMinionCardToHand {
                    self.state.seats[s.index()].hand.put(card, copy);
                } else if LIBRARY[card as usize].types.contains(&CardType::Ally) {
                    let m = self.put_ally_in_play(s, card, copy);
                    if let crate::state::MinionKind::Ally { id, .. } =
                        self.state.minions[m.index()].kind
                    {
                        self.state.cards[id.index()].owner = from;
                    }
                } else {
                    let acting = ctx.actor.expect("acting minion");
                    let play = PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..PlayCtx::new(s, card, 0, Some(acting), Target::None, 0)
                    };
                    let id = self.put_retainer(s, acting, play, true);
                    self.state.cards[id.index()].owner = from;
                }
            }
            // Any ash heap, keeps owner; actor moves whatever blood remains
            // at resolution (LSJ 20100216).
            Effect::AshVampireToReadyWithActorBlood => {
                let Some((from, card)) = ctx.ash else { return };
                let heap = &self.state.seats[from.index()];
                let Some(k) = heap.ash_crypt.iter().position(|&c| c == card) else {
                    return;
                };
                let heap = &mut self.state.seats[from.index()];
                let (card, copy) = heap.ash_crypt.take(k);
                heap.unmark_burned(copy);
                let forced = self.state.controls_copy(s, card);
                let m = self.add_minion(s, card, 0, false);
                let v = &mut self.state.minions[m.index()];
                v.copy = crate::copies::Untracked(copy);
                v.origin = (from != s).then_some(from);
                if let Some(id) = *in_play {
                    self.state.cards[id.index()].chosen = vec![m];
                }
                self.vampire_entered(s, m, card, forced);
                if let Some(a) = ctx.actor {
                    let n = ctx.x.min(self.state.minions[a.index()].blood);
                    self.state.lose_blood(a, n);
                    self.state.gain_blood(m, n);
                }
            }
            Effect::SearchNamedToHandOrUncontrolled => {
                if let Some(c) = ctx.ash_names[0] {
                    self.interrupts.push(Interrupt::LibraryToHand {
                        seat: s,
                        filter: cards::CardFilter::Named(LIBRARY[c as usize].name),
                        haven_on: None,
                        top: false,
                        shown: true,
                        may: None,
                    });
                } else if let Some((_, c)) = ctx.ash {
                    self.interrupts.push(Interrupt::CryptSearch {
                        seat: s,
                        clan: None,
                        blood: 0,
                        below: None,
                        max_level: None,
                        name: Some(crate::crypt::CRYPT[c as usize].name),
                        scarce: false,
                        with: None,
                    });
                }
            }
            Effect::ChoosePicks => {
                if let Some(id) = *in_play {
                    self.state.cards[id.index()].chosen = ctx
                        .picks
                        .iter()
                        .flatten()
                        .copied()
                        .filter(|m| self.state.minions[m.index()].present())
                        .collect();
                }
            }
            // Each pick still qualifying (D13).
            Effect::PicksLoseTitle => {
                for p in self.standing_picks(ctx) {
                    self.lose_title(p);
                }
            }
            Effect::DamagePicks(n) => {
                for p in self.standing_picks(ctx) {
                    self.damage_out_of_combat(p, n, false);
                }
            }
            Effect::PicksLasting(l, until) => {
                for p in self.standing_picks(ctx) {
                    self.state.minions[p.index()].timed.push((l, until, s));
                }
            }
            // Picks no longer qualifying are spared (rules-digest D13).
            Effect::LockXPicks => {
                let def = cards::lookup(ctx.card).expect("definition");
                let Some(Terms::XMinionPicks {
                    filter,
                    one_exempt,
                    boost,
                    fewer,
                    extra,
                }) = def.modes[ctx.mode as usize].terms
                else {
                    unreachable!("Command the Legion's picks")
                };
                let spec = TargetSpec {
                    kind: TargetKind::Minion,
                    filter,
                };
                let actor = ctx.actor;
                let mut exempt = one_exempt;
                // Boost bought at play, checked against live capacities (D13).
                let picks = ctx.picks.iter().flatten().count() as u8;
                let gained = ctx.x.saturating_sub((picks + fewer).saturating_sub(extra));
                for &p in ctx.picks.iter().flatten() {
                    let v = &self.state.minions[p.index()];
                    if !v.present() {
                        continue;
                    }
                    let older = boost
                        && actor.is_some_and(|a| self.capacity_boost_for(ctx.seat, a, p) > gained);
                    let ok = !older && self.minion_target_qualifies(ctx.seat, spec, actor, p)
                        || (exempt && v.is_vampire() && std::mem::take(&mut exempt));
                    if ok {
                        self.state.minions[p.index()].locked = true;
                    }
                }
            }
            Effect::LockYoungerOfChosenClan { burn } => {
                let (Some(clan), Some(actor)) = (ctx.clan, ctx.actor) else {
                    return;
                };
                for m in self.state.younger_of_clan(clan, actor, ctx.seat) {
                    self.state.minions[m.index()].locked = true;
                    if burn > 0 {
                        self.state.burn_blood(m, burn);
                    }
                }
            }
            Effect::ChooseActorAndPicksUnlock => {
                if let Some(id) = *in_play {
                    let chosen: Vec<MinionId> = ctx
                        .actor
                        .into_iter()
                        .chain(ctx.picks.iter().flatten().copied())
                        .filter(|m| self.state.minions[m.index()].present())
                        .collect();
                    for &m in &chosen {
                        self.unlock_minion(m);
                    }
                    self.state.cards[id.index()].chosen = chosen;
                }
            }
            Effect::PreyBurnsPoolPerNamed { name, per } => {
                let named: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&c| {
                        let x = &self.state.cards[c.index()];
                        x.present()
                            && LIBRARY[x.card as usize].name == name
                            && self.state.card_controller(c) == s
                    })
                    .collect();
                if !named.is_empty() {
                    let mut loss = vec![0i32; self.state.seats.len()];
                    loss[self.state.prey(s).index()] = (per as usize * named.len()) as i32;
                    self.burn_pool_batch(&loss);
                }
                for c in named {
                    if self.state.cards[c.index()].present() {
                        self.burn_card_in_play(c);
                    }
                }
            }
            Effect::EachOtherMayDraw(n) => {
                let prey = self.state.prey(s);
                for t in self.state.clockwise_from(prey) {
                    if t != s && !self.state.seats[t.index()].library.is_empty() {
                        self.interrupts.push(Interrupt::MayDrawExtra {
                            seat: t,
                            source: crate::draws::DrawSource::Card { card: ctx.card, n },
                            replaces: false,
                            group: 0,
                        });
                    }
                }
            }
            Effect::DrawAfterOthers { n, may_top } => {
                self.interrupts.push(Interrupt::DrawRise {
                    seat: s,
                    left: n,
                    may_top,
                });
            }
            Effect::SearchRecruit => {
                if let Some(minion) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                {
                    self.interrupts.push(Interrupt::AllySearch {
                        seat: s,
                        minion,
                        recruit: true,
                    });
                }
            }
            Effect::MastersFromHandOntoNew(n) => {
                if let Some(minion) = in_play.and_then(|id| self.state.cards[id.index()].body) {
                    self.interrupts.push(Interrupt::MastersFromHand {
                        seat: s,
                        minion,
                        left: n,
                    });
                }
            }
            // Amount moved is decided at resolution (PIB 20150418).
            Effect::ActingBloodToNewUpTo(n) => {
                let to = in_play.and_then(|id| self.state.cards[id.index()].body);
                if let (Some(from), Some(to)) = (ctx.actor, to) {
                    self.interrupts.push(Interrupt::MoveBloodUpTo {
                        seat: s,
                        from,
                        to,
                        max: n,
                    });
                }
            }
            Effect::DiablerieUndone => {
                let Some(crate::actions::ActionState::AfterDiablerie(d, v)) =
                    self.action.as_ref().map(|a| a.state)
                else {
                    return;
                };
                let copy = self.state.minions[v.index()].copy.0;
                let home = (0..self.state.seats.len()).find_map(|i| {
                    let k = self.state.seats[i]
                        .ash_crypt
                        .pairs()
                        .position(|(_, c)| c == copy)?;
                    Some((SeatId(i as u8), k))
                });
                if let Some((f, k)) = home {
                    let m = self.ash_vampire_enters(f, k, 0);
                    if self.state.minions[d.index()].present() {
                        let n = self.state.minions[d.index()].blood;
                        self.state.lose_blood(d, n);
                        self.state.gain_blood(m, n);
                    }
                }
                if self.state.minions[d.index()].present() {
                    self.remove_from_game(d);
                }
            }
            // Chosen as played (rules-qa default); enters as new minion.
            Effect::AshVampireToReady => {
                let seat = &self.state.seats[s.index()];
                let found = ctx.ash.and_then(|(_, card)| {
                    seat.ash_crypt
                        .pairs()
                        .position(|(c, copy)| c == card && seat.was_burned_from_play(copy))
                });
                if let Some(k) = found {
                    self.ash_vampire_enters(s, k, 0);
                }
            }
            // Any ash vampire card; prior attachments are gone (LSJ 20040726).
            Effect::NamedAshVampireTo { ready_blood } => {
                let seat = &self.state.seats[s.index()];
                let found = ctx
                    .ash
                    .and_then(|(_, card)| seat.ash_crypt.iter().position(|&c| c == card));
                match (found, ready_blood) {
                    (Some(k), Some(n)) => {
                        self.ash_vampire_enters(s, k, n);
                    }
                    (Some(k), None) => {
                        let seat = &mut self.state.seats[s.index()];
                        let (card, copy) = seat.ash_crypt.take(k);
                        seat.unmark_burned(copy);
                        seat.uncontrolled.push(crate::state::UncontrolledSlot {
                            card,
                            copy: crate::copies::Untracked(copy),
                            counters: 0,
                            banished: None,
                        });
                    }
                    _ => {}
                }
            }
            Effect::BloodToPickedUncontrolled(n) => {
                if let Some(i) = self.picked_uncontrolled(ctx) {
                    self.state.add_uncontrolled_blood(s, i, n);
                }
            }
            Effect::PickedUncontrolledToReady => {
                if let Some(i) = self.picked_uncontrolled(ctx) {
                    let m = self.slot_to_ready(s, i);
                    if self.entry_tolls(s, m) {
                        self.oust(s);
                    }
                }
            }
            Effect::SearchLibraryToResearch(n) => {
                self.interrupts
                    .push(Interrupt::ResearchSearch { seat: s, left: n });
            }
            Effect::RedeemAshVampire => {
                let seat = &mut self.state.seats[s.index()];
                if let Some(i) = ctx
                    .ash
                    .and_then(|(_, card)| seat.ash_crypt.iter().position(|&c| c == card))
                {
                    let (card, copy) = seat.ash_crypt.take(i);
                    seat.removed_crypt.put(card, copy);
                    let cap = crate::crypt::CRYPT[card as usize].capacity;
                    self.state.gain_pool(s, (cap / 2) as i32);
                }
            }
            Effect::StealBloodFromTarget(n) => {
                let t = ctx.target.minion();
                let taken = n.min(self.state.minions[t.index()].blood);
                self.state.lose_blood(t, taken);
                self.stealer_damaged(ctx.actor, t, taken);
                let v = &self.state.minions[t.index()];
                let lifeless = v.is_ally() && v.blood == 0;
                if let Some(a) = ctx.actor {
                    if self.state.minions[a.index()].present() {
                        self.state.gain_blood(a, taken);
                        self.state.note_taken(a, t, taken);
                    }
                }
                if lifeless {
                    self.lifeless(t);
                }
            }
            Effect::UnlockTargetAtDiscard => {
                let t = ctx.target.minion();
                if self.state.minions[t.index()].present() {
                    self.state.minions[t.index()].pending_discard_unlock =
                        Some(crate::state::PendingDiscardUnlock::Always);
                }
            }
            Effect::EnslaveTargetToActingClan => {
                let t = ctx.target.minion();
                let clan = ctx.actor.and_then(|a| self.state.minions[a.index()].clan());
                if let (true, Some(clan)) = (self.state.minions[t.index()].present(), clan) {
                    let v = &mut self.state.minions[t.index()];
                    v.slave_of = Some(clan);
                    v.freed_slave = false;
                }
            }
            Effect::UnlockTargetHostAtDiscard => {
                if let Target::Card(c) = ctx.target {
                    if let Some(h) = self.state.cards[c.index()]
                        .host
                        .filter(|h| self.state.minions[h.index()].present())
                    {
                        self.state.minions[h.index()].pending_discard_unlock =
                            Some(crate::state::PendingDiscardUnlock::Always);
                    }
                }
            }
            Effect::RemoveAshPick => {
                self.take_ash_pick(ctx);
            }
            // Hunt for printed capacity/life; bonuses apply (spec §3.1.1).
            Effect::EatAshPick => {
                let (Some((card, crypt)), Some(acting)) = (self.take_ash_pick(ctx), ctx.actor)
                else {
                    return;
                };
                let x = if crypt {
                    crate::crypt::CRYPT[card as usize].capacity
                } else {
                    LIBRARY[card as usize].body.map_or(0, |b| b.life)
                };
                if self.state.minions[acting.index()].present() {
                    let n = self.state.hunt_amount(acting, x);
                    if self.hunt_gain(acting, n) {
                        self.successful_hunt_riders(acting);
                    }
                }
            }
            Effect::AshEquipmentToActor => unreachable!("resolved in `succeed`"),
            Effect::TargetSeatBurnsPool(n) => {
                if let Target::Seat(t) = ctx.target {
                    let mut loss = vec![0i32; self.state.seats.len()];
                    loss[t.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            // Yield burns rival (rulebook "Contested Cards"); alone unlocks
            // now.
            Effect::TargetSeatYieldsContestedVampire => {
                let (Target::Seat(t), Some(own)) = (ctx.target, ctx.chosen) else {
                    unreachable!("Clio's Kiss without its vampire");
                };
                let rivals: Vec<MinionId> = self
                    .state
                    .card_rivals(own)
                    .into_iter()
                    .filter(|&r| self.state.minions[r.index()].owner == t)
                    .collect();
                for r in rivals {
                    self.burn_minion(r);
                }
                let v = &self.state.minions[own.index()];
                if v.in_play
                    && (v.contested || v.contested_in_play)
                    && self.state.card_rivals(own).is_empty()
                {
                    self.release_contest(crate::game::Contest::Card(own));
                    self.state.minions[own.index()].locked = false;
                }
            }
            // Up to library size (LSJ 20060620), then return up to n from hand.
            Effect::DrawThenHandToTop(n) => {
                for _ in 0..n {
                    let seat = &mut self.state.seats[s.index()];
                    if let Some((c, copy)) = seat.library.take_top() {
                        seat.hand.put(c, copy);
                        self.offer_redraw(s, c);
                    }
                }
                let held = self.state.seats[s.index()].hand.len();
                let left = (n as usize).min(held) as u8;
                if left > 0 {
                    self.interrupts.push(Interrupt::Bottom {
                        seat: s,
                        left,
                        top: true,
                    });
                }
            }
            Effect::SpareNamedAtInfluence(name) => {
                self.state.seats[s.index()].spared_at_influence =
                    crate::state::SparseOption(Some((name, self.state.turn)));
            }
            // Named as played; as hunt gains capacity+bonuses (RTR 20030519;
            // rules-qa 89.1).
            Effect::EatAshAlly { blood, unlock } => {
                let (Some((from, card)), Some(acting)) = (ctx.ash, ctx.actor) else {
                    unreachable!("an ash ally named at play");
                };
                let hunt = cards::lookup(ctx.card).is_some_and(|d| {
                    d.modes[ctx.mode as usize]
                        .effects
                        .contains(&Effect::HuntAction)
                });
                let blood = if hunt {
                    self.state.hunt_amount(acting, blood)
                } else {
                    blood
                };
                let seat = &mut self.state.seats[from.index()];
                if let Some(k) = seat.ash.iter().rposition(|&c| c == card) {
                    let (_, copy) = seat.ash.take(k);
                    seat.removed.put(card, copy);
                    if self.state.minions[acting.index()].present() {
                        let successful = if hunt {
                            self.hunt_gain(acting, blood)
                        } else {
                            // Not a hunt: no "successfully hunts" (rules-qa
                            // 89.1).
                            self.state.gain_blood(acting, blood);
                            false
                        };
                        if unlock {
                            self.unlock_minion(acting);
                        }
                        if successful {
                            self.successful_hunt_riders(acting);
                        }
                    }
                }
            }
            Effect::EatAshAllyToTarget(n) => {
                let Some((from, card)) = ctx.ash else {
                    unreachable!("an ash ally named at play");
                };
                let seat = &mut self.state.seats[from.index()];
                if let Some(k) = seat.ash.iter().rposition(|&c| c == card) {
                    let (_, copy) = seat.ash.take(k);
                    seat.removed.put(card, copy);
                    if let Target::Minion(t) = ctx.target {
                        if self.state.minions[t.index()].present() {
                            let b = self.state.minions[t.index()].blood + n;
                            self.state.set_blood(t, b);
                        }
                    }
                }
            }
            Effect::BloodToTargetFull => {
                let t = ctx.target.minion();
                if let Some(cap) = self.state.capacity_of(t) {
                    let b = self.state.minions[t.index()].blood.max(cap);
                    self.state.set_blood(t, b);
                }
            }
            Effect::MoveBloodXToUncontrolledTarget => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("a move without an uncontrolled target");
                };
                let a = ctx.actor.expect("the vampire moving the blood");
                let n = ctx.x.min(self.state.minions[a.index()].blood);
                self.state.lose_blood(a, n);
                self.state.add_uncontrolled_blood(s, i as usize, n);
            }
            // Gehenna/conviction burn; small vampires torpored (RTR 19960112).
            Effect::FourthCycle(cap) => {
                self.burn_in_play_where(|lib| {
                    lib.labels.contains(&Label::Gehenna)
                        || lib.types.contains(&CardType::Conviction)
                });
                let small: Vec<MinionId> = (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready()
                            && v.is_vampire()
                            && self
                                .state
                                .capacity_by(m, ctx.seat)
                                .is_some_and(|c| c <= cap)
                    })
                    .collect();
                if !small.is_empty() {
                    self.minions_to_torpor(&small);
                }
            }
            Effect::BurnAllBoons => {
                self.burn_in_play_where(|lib| lib.labels.contains(&Label::Boon));
            }
            Effect::GameOfMalkav => {
                let others: Vec<SeatId> = self
                    .state
                    .clockwise_from(s)
                    .into_iter()
                    .filter(|&o| o != s && !self.state.seats[o.index()].ousted)
                    .collect();
                for o in others {
                    self.interrupts.push(Interrupt::SecretNumber {
                        seat: o,
                        max: 5,
                        last: false,
                        game: crate::draws::SecretGame::Numbers,
                    });
                }
                self.interrupts.push(Interrupt::SecretNumber {
                    seat: s,
                    max: 6,
                    last: true,
                    game: crate::draws::SecretGame::Numbers,
                });
            }
            Effect::RockPaperScissors(stakes) => {
                if let Target::Seat(o) = ctx.target {
                    if !self.state.seats[o.index()].ousted {
                        self.push_rock_paper_scissors(
                            crate::draws::SecretGame::RockPaperScissors {
                                player: s,
                                other: o,
                                stakes,
                            },
                        );
                    }
                }
            }
            Effect::EachMethuselahDiscardsThenDrawsUp(n) => {
                for o in self.state.clockwise_from(s) {
                    let left = (n as usize).min(self.state.seats[o.index()].hand.len()) as u8;
                    if !self.state.seats[o.index()].ousted {
                        self.interrupts.push(Interrupt::DiscardChosen {
                            seat: o,
                            left,
                            done: 0,
                            of: None,
                            optional: false,
                            hold: false,
                        });
                    }
                }
            }
            // Leftward from prey; player never bids (LSJ 20030604).
            Effect::AuctionAmongOthers => {
                let first = self.state.prey(s);
                if first != s {
                    self.interrupts.push(Interrupt::TimeAuction {
                        seat: first,
                        player: s,
                        lot: ctx.target,
                        high: None,
                        second: None,
                        passes: 0,
                    });
                }
            }
            // Player opens the bidding (LSJ 19990104).
            Effect::AuctionControlOfTarget => {
                if let Target::Minion(t) = ctx.target {
                    self.interrupts.push(Interrupt::Bid {
                        seat: s,
                        target: t,
                        high: None,
                        passes: 0,
                    });
                }
            }
            Effect::GuessSecretNumbers(max) => {
                let others: Vec<SeatId> = self
                    .state
                    .clockwise_from(s)
                    .into_iter()
                    .filter(|&o| o != s && !self.state.seats[o.index()].ousted)
                    .collect();
                for &o in &others {
                    self.interrupts.push(Interrupt::SecretNumber {
                        seat: o,
                        max,
                        last: false,
                        game: crate::draws::SecretGame::Numbers,
                    });
                }
                for (i, &o) in others.iter().enumerate() {
                    self.interrupts.push(Interrupt::GuessNumber {
                        seat: s,
                        of: o,
                        max,
                        last: i + 1 == others.len(),
                    });
                }
            }
            // Own location: no control change (LSJ 20080803-2).
            Effect::StealLocation => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].present()
                        && self.state.card_controller(c) != s
                        && !self.state.contests_itself(c, s)
                    {
                        self.give_location(c, s);
                    }
                }
            }
            Effect::LookTopTakeToHand { look, take } => {
                self.interrupts.push(Interrupt::LookedToHand {
                    seat: s,
                    n: look,
                    left: take,
                });
            }
            Effect::GainPoolByOwnPool {
                at_most,
                then,
                otherwise,
            } => {
                let n = if self.state.seats[s.index()].pool <= at_most as i32 {
                    then
                } else {
                    otherwise
                };
                self.state.gain_pool(s, n as i32);
            }
            Effect::TargetCardToOwnersLibraryForCost => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].present() {
                        let controller = self.state.card_controller(c);
                        let x = self.state.effective_card_cost_in_play(c).0;
                        self.shuffle_into_library(c);
                        self.state.gain_pool(controller, x);
                    }
                }
            }
            Effect::LiftBloodCurse(clan) => {
                if !self.state.curse_lifted.0.contains(&clan) {
                    self.state.curse_lifted.0.push(clan);
                }
            }
            Effect::BlockVoided => self.void_block(),
            Effect::PreyMayTakeFreeEdge => {
                let prey = self.state.prey(s);
                if self.state.seats.iter().all(|x| !x.has_edge) {
                    self.interrupts.push(Interrupt::MayTakeEdge { seat: prey });
                }
            }
            Effect::BurnActorConvictions => {
                if let Some(m) = ctx.actor {
                    for c in self.state.convictions(m) {
                        self.burn_card_in_play(c);
                    }
                }
            }
            Effect::RememberAshNamed => {
                let named = ctx.ash.map(|(_, c)| c);
                if let Some(id) = *in_play {
                    if ctx.ash_crypt {
                        self.state.cards[id.index()].chosen_crypt = named;
                    } else {
                        self.state.cards[id.index()].named = crate::state::SparseOption(named);
                    }
                }
            }
            Effect::ActionStealthThisTurn { vampires_only } => {
                let stat = if vampires_only {
                    TimedStat::VampireActionStealth
                } else {
                    TimedStat::MinionActionStealth
                };
                self.state.seats[s.index()]
                    .timed
                    .add(stat, crate::state::Expiry::EndOfTurn, 1);
            }
            Effect::DamageTargetCardHost(n) | Effect::UnpreventableDamageTargetCardHost(n) => {
                let preventable = matches!(effect, Effect::DamageTargetCardHost(_));
                if let Target::Card(c) = ctx.target {
                    let card = &self.state.cards[c.index()];
                    if let Some(h) = card
                        .host
                        .filter(|h| card.present() && self.state.minions[h.index()].present())
                    {
                        if preventable {
                            self.damage_out_of_combat_preventable(h, n, false);
                        } else {
                            self.damage_out_of_combat(h, n, false);
                        }
                    }
                }
            }
            Effect::StolenToReadyForBlood(n) => {
                let t = ctx.target.minion();
                if let Some(a) = ctx.actor {
                    self.interrupts.push(Interrupt::MoveForBlood {
                        seat: s,
                        payer: a,
                        minion: t,
                        n,
                    });
                }
            }
            // Read before target card burns.
            Effect::ActingControllerBurnsPool(n) => {
                if let Some(a) = self.action.as_ref() {
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[a.seat.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            // Ally burns life (burned if 0, rules-qa 73.5).
            Effect::ActingBurnsBlood(n) => {
                if let Some(acting) = self.action.as_ref().map(|a| a.acting) {
                    if self.state.burn_blood_or_life(acting, n) {
                        self.lifeless(acting);
                    }
                }
            }
            Effect::TargetControllerBurnsPool(n) if matches!(ctx.target, Target::Minion(_)) => {
                let t = self.state.minions[ctx.target.minion().index()].owner;
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[t.index()] = n as i32;
                self.burn_pool_batch(&loss);
            }
            Effect::TargetControllerBurnsPool(n) => {
                if let Target::Card(c) = ctx.target {
                    let controller = self.state.card_controller(c);
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[controller.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            Effect::DiscardFromTargetHand => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a discard without a seat target");
                };
                self.interrupts
                    .push(crate::draws::Interrupt::DiscardFromHandOf {
                        seat: s,
                        of: Some(t),
                        up_to: None,
                    });
            }
            // Replaced unseen (PIB 20121031).
            Effect::EachOtherDiscardsAtRandom(n) => {
                for t in self.state.clockwise_from(s) {
                    if t == s {
                        continue;
                    }
                    let k = (n as usize).min(self.state.seats[t.index()].hand.len());
                    self.discard_at_random(t, k);
                    self.replace(t, k, None);
                }
            }
            Effect::StealFromTorpid {
                steal,
                younger,
                clan,
            } => {
                let actor = ctx.actor.expect("the acting vampire");
                self.interrupts.push(Interrupt::MinionOf {
                    seat: s,
                    of: s,
                    purpose: crate::draws::MinionPurpose::StealFromTorpid {
                        actor,
                        more: false,
                        steal,
                        younger,
                        clan,
                    },
                });
            }
            Effect::EachOtherLocksYoungerVampire => {
                let actor = ctx.actor.expect("the acting anarch");
                for t in self.state.clockwise_from(s) {
                    if t != s {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: t,
                            of: t,
                            purpose: crate::draws::MinionPurpose::LockYoungerThan(actor),
                        });
                    }
                }
            }
            Effect::DiscardFromAllHands => {
                for i in 0..self.state.seats.len() {
                    let t = SeatId(i as u8);
                    if t != s && !self.state.seats[i].ousted {
                        self.peek(s, t);
                    }
                }
                self.interrupts
                    .push(crate::draws::Interrupt::DiscardFromHandOf {
                        seat: s,
                        of: None,
                        up_to: None,
                    });
            }
            Effect::LockPlayedCard => {
                if let Some(id) = *in_play {
                    self.state.cards[id.index()].locked = true;
                }
            }
            Effect::ActorTakesAggravated { damage, avoid_for } => {
                let m = ctx.actor.expect("actor");
                let v = &self.state.minions[m.index()];
                if avoid_for > 0 && v.blood >= avoid_for {
                    self.interrupts.push(crate::draws::Interrupt::AvoidDamage {
                        seat: s,
                        minion: m,
                        blood: avoid_for,
                        damage,
                    });
                } else if v.present() {
                    self.damage_out_of_combat(m, damage, true);
                }
            }
            Effect::StealPoolFromTarget(n) => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a pool steal without a seat target");
                };
                let taken = (n as i32).min(self.state.seats[t.index()].pool);
                self.state.gain_pool(s, taken);
                let mut loss = vec![0; self.state.seats.len()];
                loss[t.index()] = taken;
                self.burn_pool_batch(&loss);
            }
            Effect::RemovePreyAshToBurnPool { remove, pool } => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("an ash removal without a seat target");
                };
                self.interrupts
                    .push(crate::draws::Interrupt::RemoveFromAsh {
                        seat: s,
                        of: t,
                        left: remove,
                        pool,
                    });
            }
            Effect::BurnChosenInPlay => {
                if let Some(id) = ctx.burn {
                    self.burn_card_in_play(id);
                }
            }
            // Read live in `ActionCtx::stealth`.
            Effect::If {
                then: Effect::AddStealth(_),
                ..
            } => {}
            Effect::If { on, requires, then } => {
                let a = self
                    .action
                    .as_mut()
                    .expect("a conditional bonus during an action");
                let on = match on {
                    cards::On::Actor => ctx.actor.expect("actor"),
                    cards::On::Acting => a.acting,
                };
                let (stat, n, to, limited) = match *then {
                    Effect::BleedMod { n, limited } => {
                        (cards::Stat::Bleed, n as i8, a.acting, limited)
                    }
                    Effect::ReduceBleed(n) => (cards::Stat::Bleed, -(n as i8), a.acting, false),
                    Effect::AddIntercept(n) => {
                        let to = ctx
                            .actor
                            .or(match a.state {
                                crate::actions::ActionState::Attempt(m) => Some(m),
                                _ => None,
                            })
                            .expect("intercepting minion");
                        (cards::Stat::Intercept, n as i8, to, false)
                    }
                    other => unreachable!("not a live conditional bonus: {other:?}"),
                };
                a.conditional.push(crate::actions::Conditional {
                    stat,
                    to,
                    on,
                    seat: s,
                    requires,
                    n,
                    limited,
                });
            }
            // As-played wake before action declares (rules-qa 96.4).
            Effect::Wake if self.action.is_none() => {
                self.state.pre_woken.push(ctx.actor.expect("waking minion"));
            }
            Effect::WakeTarget if self.action.is_none() => {
                self.state.pre_woken.push(ctx.target.minion());
            }
            e => match e.family() {
                Family::Shared => self.apply_shared_effect(e, ctx, By::Play(*in_play)),
                Family::Action => self.apply_action_effect(e, ctx),
                Family::Combat => self.apply_combat_effect(e, ctx),
                // Dual-use bleed/vote modes skip the inapplicable half.
                Family::Vote => {
                    if self.referendum.is_some() {
                        self.apply_vote_effect(e, ctx)
                    }
                }
                Family::Marker => {}
                Family::Play => unreachable!("a play effect without its arm: {e:?}"),
                f @ (Family::Ability | Family::Success | Family::Entry | Family::Rider) => {
                    unreachable!("{f:?} effect in a play: {e:?}")
                }
            },
        }
    }

    /// Record latest sect override, ordered after Writs if any Writ exists.
    pub(crate) fn consider(&mut self, m: MinionId, sect: crate::crypt::Sect, id: CardId) {
        let writs: Vec<(crate::crypt::Sect, CardId)> = self
            .state
            .borne(m)
            .filter_map(|l| match l.modifier {
                cards::Modifier::BearerConsideredSect(s) => Some((s, l.source)),
                _ => None,
            })
            .collect();
        let v = &mut self.state.minions[m.index()];
        v.considered.0.retain(|&(_, c)| c != id);
        // No Writ: `deranged` alone suffices (preserves golden hashes).
        if writs.is_empty() && v.considered.0.is_empty() {
            return;
        }
        for w in writs {
            if !v.considered.0.contains(&w) {
                v.considered.0.push(w);
            }
        }
        v.considered.0.push((sect, id));
    }

    /// Record clan override, latest governing (LSJ 20021209, adv. §5.9.2).
    pub(crate) fn clan_override(
        &mut self,
        m: MinionId,
        clan: &'static str,
        id: CardId,
        always: bool,
    ) {
        let v = &mut self.state.minions[m.index()];
        v.clan_overrides.0.retain(|&(_, c)| c != id);
        if !always && v.clan_overrides.0.is_empty() {
            return;
        }
        if let Some((dc, _, did)) = v.deranged.filter(|&(.., d)| d != id) {
            if v.clan_overrides.0.is_empty() {
                v.clan_overrides.0.push((dc, did));
            }
        }
        v.clan_overrides.0.push((clan, id));
    }

    pub(crate) fn become_sect(&mut self, m: MinionId, sect: crate::crypt::Sect) {
        if sect == crate::crypt::Sect::Anarch {
            self.make_anarch(m);
        } else {
            self.state.minions[m.index()].sect_override = Some(sect);
        }
    }

    /// Clear Red List status and burn cards granting it.
    pub(crate) fn lift_red_list(&mut self, m: MinionId) {
        let v = &mut self.state.minions[m.index()];
        v.made_red_list = false;
        v.red_list_lifted = crate::state::Sparse(1);
        let on: Vec<CardId> = self
            .state
            .borne(m)
            .filter(|l| {
                l.modifier == cards::Modifier::HostRedList
                    && self.state.cards[l.source.index()].host == Some(m)
            })
            .map(|l| l.source)
            .collect();
        for c in on {
            if self.state.cards[c.index()].present() {
                self.burn_card_in_play(c);
            }
        }
    }

    pub(crate) fn card_becomes_vampire(
        &mut self,
        s: SeatId,
        id: CardId,
        clan: Option<&'static str>,
        sect: crate::crypt::Sect,
        born: &'static crate::state::Born,
    ) -> MinionId {
        let m = MinionId(self.state.minions.len() as u32);
        let card = self.state.cards[id.index()].card;
        self.state.minions.push(crate::state::Minion::new(
            s,
            crate::state::MinionKind::Created {
                card,
                id,
                clan,
                sect,
                born,
            },
            0,
        ));
        self.state.cards[id.index()].body = Some(m);
        self.entered_play_riders(m);
        m
    }

    pub(crate) fn apply_shared_effect(&mut self, effect: Effect, ctx: &PlayCtx, by: By) {
        match effect {
            Effect::Stun => {
                let t = ctx.target.minion();
                let v = &mut self.state.minions[t.index()];
                v.locked = true;
                v.skip_unlock = true;
            }
            Effect::GainEdgeAsPlayed => self.gain_edge(ctx.seat),
            Effect::BurnSelfWithoutCounters => {
                let id = match by {
                    By::Play(id) => id,
                    By::Ability(src) => Some(src.card()),
                };
                if let Some(id) = id {
                    if self.state.cards[id.index()].present()
                        && self.state.cards[id.index()].counters == 0
                    {
                        self.burn_without_counters(id);
                    }
                }
            }
            Effect::SearchEmploy {
                filter,
                extra_life,
                off,
                hand,
            } => {
                if let Some(minion) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                {
                    self.interrupts.push(Interrupt::RetainerSearch {
                        seat: ctx.seat,
                        minion,
                        filter,
                        extra_life,
                        off,
                        hand,
                    });
                }
            }
            Effect::SearchLibraryToHand { filter, shown } => {
                self.interrupts.push(Interrupt::LibraryToHand {
                    seat: ctx.seat,
                    filter,
                    haven_on: None,
                    top: false,
                    shown,
                    may: None,
                });
            }
            Effect::OathCounterOnTarget => {
                let (giver, t) = (ctx.actor.expect("the Oath's vampire"), ctx.target.minion());
                if self.state.minions[t.index()].present() {
                    self.state.minions[t.index()].add_oath(giver);
                }
            }
            // Reactions run before combat starts (LSJ 20090531), then lock.
            Effect::FailsIntoCombatWithTarget => {
                if let (Target::Minion(t), Some(a)) = (ctx.target, self.action.as_mut()) {
                    if self.state.minions[t.index()].ready() {
                        a.failed = true;
                        let next = crate::actions::PsycheNext {
                            pair: [a.acting, t],
                            at_resolution: false,
                            after_resolution: false,
                            queued: false,
                            yawp: None,
                        };
                        a.psyche_next = Some((next, a.state));
                        a.state = crate::actions::ActionState::QueuedCombat;
                        a.lock_at_combat = Some(t);
                        a.fresh_window();
                    }
                }
            }
            Effect::FailsIntoCombatWithActor => self.fail_into_combat(ctx.actor.expect("actor")),
            Effect::ReduceActionCost(n) => {
                let for_equipped = matches!(by, By::Play(_))
                    && cards::lookup(ctx.card).is_some_and(|d| {
                        d.modes.get(ctx.mode as usize).is_some_and(|md| {
                            md.effects.contains(&Effect::PutOnEquippedIfSuccessful)
                        })
                    });
                let pool_only = matches!(
                    by,
                    By::Ability(AbilitySource::Card(c))
                        if matches!(self.state.cost_source_of(c), Some(cards::CostSource::LockPool(_)))
                );
                let to_named = self.action.as_ref().is_some_and(|a| {
                    if a.kind == ActionKind::Equip
                        || !a.mode_effects(&self.state).contains(&Effect::EquipNamed)
                    {
                        return false;
                    }
                    if for_equipped {
                        return true;
                    }
                    let action_pool = a.card.map_or(0, |p| {
                        cards::pool_cost(&self.state, a.seat, p.card, Target::Minion(a.acting))
                    });
                    if pool_only && action_pool <= 0 {
                        return true;
                    }
                    a.card
                        .and_then(|p| {
                            let (card, mode) = p.named?;
                            let mut pool = cards::pool_cost(
                                &self.state,
                                a.seat,
                                card,
                                Target::Minion(a.acting),
                            );
                            let mut blood = cards::blood_cost(&self.state, card, 0);
                            crate::plays::reduce(
                                &mut pool,
                                &mut blood,
                                self.state.equip_discount(a.acting, card),
                            );
                            self.state
                                .printed_cost_off(a.acting, card, mode)
                                .apply(&mut pool, &mut blood);
                            named_card_off(&p, &mut pool, &mut blood);
                            let (pool, blood, _) = self.reduced(
                                pool,
                                blood,
                                (
                                    a.named_equip_reduction,
                                    a.named_equip_blood_reduction,
                                    &a.named_equip_counters,
                                ),
                            );
                            Some(pool > 0 || blood > 0)
                        })
                        .unwrap_or(false)
                });
                let a = self.action.as_mut().expect("action context");
                if to_named {
                    a.named_equip_reduction += n;
                } else {
                    a.cost_reduction += n;
                }
            }
            Effect::AddCounterToTargetCard(n) => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].in_play {
                        let n = n.min(self.state.counter_room(c));
                        self.state.cards[c.index()].counters += n;
                    }
                }
            }
            Effect::VandalCounterOnTargetCard => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].in_play {
                        self.state.cards[c.index()].vandal.0 += 1;
                    }
                }
            }
            Effect::TargetCardCounterToPool => {
                if let Target::Card(c) = ctx.target {
                    let card = &mut self.state.cards[c.index()];
                    if card.in_play && card.counters > 0 {
                        card.counters -= 1;
                        self.state.gain_pool(ctx.seat, 1);
                        self.note_emptied(c, ctx.seat);
                        self.burn_if_emptied(c);
                    }
                }
            }
            Effect::LockActorHeld(h, n) => {
                let m = ctx
                    .actor
                    .or(self.action.as_ref().map(|a| a.acting))
                    .expect("the actor");
                self.lock_held(m, h, n, None);
            }
            Effect::ShowHandButOne { every } => {
                let shown: Vec<SeatId> = match (every, ctx.target) {
                    (true, _) => self
                        .state
                        .clockwise_from(ctx.seat)
                        .into_iter()
                        .filter(|&t| t != ctx.seat)
                        .collect(),
                    (false, Target::Seat(t)) => vec![t],
                    _ => Vec::new(),
                };
                for t in shown {
                    if self.state.seats[t.index()].hand.len() > 1 {
                        self.interrupts.push(crate::draws::Interrupt::HideOneCard {
                            seat: t,
                            viewer: ctx.seat,
                        });
                    }
                }
            }
            Effect::LookAtRandomPreyHandCard { discard_if } => {
                let prey = self.state.prey(ctx.seat);
                let n = self.state.seats[prey.index()].hand.len();
                if prey != ctx.seat && n > 0 {
                    let i = self.rng.effect().below(n);
                    let card = self.state.seats[prey.index()].hand[i];
                    self.push_note(crate::notes::Note::Look(crate::game::Look {
                        viewer: ctx.seat,
                        seat: prey,
                        cards: vec![card],
                        zone: crate::game::LookedZone::Hand,
                    }));
                    if discard_if.is_some_and(|f| f.matches(card)) {
                        let s = &mut self.state.seats[prey.index()];
                        let (c, copy) = s.hand.take(i);
                        s.to_ash(c, copy);
                        self.replace(prey, 1, None);
                    }
                }
            }
            // Placed without equip; unholdable burns to owner's ash
            // (TOM 19950407).
            Effect::RandomTargetHandCardOntoActor => {
                let (Target::Seat(t), Some(actor)) = (ctx.target, ctx.actor) else {
                    return;
                };
                let n = self.state.seats[t.index()].hand.len();
                if t == ctx.seat || n == 0 {
                    return;
                }
                let i = self.rng.effect().below(n);
                let card = self.state.seats[t.index()].hand[i];
                self.push_note(crate::notes::Note::Look(crate::game::Look {
                    viewer: ctx.seat,
                    seat: t,
                    cards: vec![card],
                    zone: crate::game::LookedZone::Hand,
                }));
                let types = LIBRARY[card as usize].types;
                let retainer = types.contains(&CardType::Retainer);
                if !retainer && !types.contains(&CardType::Equipment) {
                    return;
                }
                let (card, copy) = self.state.seats[t.index()].hand.take(i);
                self.replace(t, 1, None);
                if !self.state.minions[actor.index()].present()
                    || !self.state.can_hold(actor, card, &[])
                {
                    self.state.seats[t.index()].to_ash(card, copy);
                    return;
                }
                let play = PlayCtx {
                    copy: crate::copies::Untracked(copy),
                    ..PlayCtx::new(ctx.seat, card, 0, Some(actor), Target::None, 0)
                };
                let id = if retainer {
                    Some(self.put_retainer(ctx.seat, actor, play, true))
                } else {
                    self.put_equipment(ctx.seat, actor, play)
                };
                if let Some(id) = id {
                    self.state.cards[id.index()].owner = t;
                }
            }
            Effect::ClanBleedThisTurn(clan, n) => {
                self.state.clan_bleed_this_turn.push((clan, n as i8));
            }
            Effect::DrawThenHandCardAway => {
                let s = &mut self.state.seats[ctx.seat.index()];
                if let Some((c, copy)) = s.library.take_top() {
                    s.hand.put(c, copy);
                    self.offer_redraw(ctx.seat, c);
                }
                self.interrupts
                    .push(crate::draws::Interrupt::HandCardAway { seat: ctx.seat });
            }
            Effect::DiscardUpTo(n) => {
                self.interrupts
                    .push(crate::draws::Interrupt::DiscardChosen {
                        seat: ctx.seat,
                        left: n,
                        done: 0,
                        of: None,
                        optional: true,
                        hold: false,
                    });
            }
            Effect::TargetToUncontrolled => {
                let t = ctx.target.minion();
                if self.state.minions[t.index()].present() {
                    self.banish_to_owner(t);
                }
            }
            Effect::BurnEdge => self.lose_edge(ctx.seat),
            Effect::BurnCopiesYouControl => {
                let card = match by {
                    By::Ability(AbilitySource::Card(c)) => self.state.cards[c.index()].card,
                    _ => ctx.card,
                };
                let name = LIBRARY[card as usize].name;
                let ids: Vec<CardId> = (0..self.state.cards.len())
                    .map(|i| CardId(i as u32))
                    .filter(|&id| {
                        let c = &self.state.cards[id.index()];
                        c.in_play
                            && LIBRARY[c.card as usize].name == name
                            && self.state.card_controller(id) == ctx.seat
                    })
                    .collect();
                for id in ids {
                    self.burn_card_in_play(id);
                }
            }
            Effect::UnlockActing => {
                if let Some(m) = self.action.as_ref().map(|a| a.acting) {
                    self.effect_unlock(m);
                }
            }
            Effect::LookAtLibraryTopPerGehenna => {
                let n = self.state.gehenna_in_play() as u8;
                self.look_library_top(ctx.seat, ctx.seat, n);
            }
            Effect::BurnPreyLibraryTop(n) => {
                let prey = self.state.prey(ctx.seat);
                if prey != ctx.seat {
                    self.burn_library_top(prey, n);
                }
            }
            Effect::BurnBledLibraryTop(n) => {
                if let Some(t) = self.action.as_ref().and_then(|a| a.bleed_target) {
                    self.burn_library_top(t, n);
                }
            }
            Effect::RemoveOwnAshCards(n) => self.interrupts.push(Interrupt::RemoveFromAsh {
                seat: ctx.seat,
                of: ctx.seat,
                left: n,
                pool: 0,
            }),
            Effect::BurnActorBlood(n) => self.state.burn_blood(ctx.actor.expect("actor"), n),
            Effect::PeekActingControllersHand => {
                if let Some(t) = self.action.as_ref().map(|a| a.seat) {
                    self.peek(ctx.seat, t);
                }
            }
            // Uses final bleed target after redirects.
            Effect::PeekBledHand => {
                if let Some(t) = self.action.as_ref().and_then(|a| a.bleed_target) {
                    self.peek(ctx.seat, t);
                }
            }
            Effect::LookAtBledLibraryTop(n) => {
                if let Some(t) = self.action.as_ref().and_then(|a| a.bleed_target) {
                    self.look_library_top(ctx.seat, t, n);
                }
            }
            Effect::BledDiscardsFromLibraryTop { n, of } => {
                if let Some(t) = self.action.as_ref().and_then(|a| a.bleed_target) {
                    let lib = &self.state.seats[t.index()].library;
                    if lib.iter().rev().take(n as usize).any(|&c| of.matches(c)) {
                        self.interrupts.push(Interrupt::BurnFromLibraryTop {
                            seat: ctx.seat,
                            of: t,
                            n,
                            filter: of,
                            optional: false,
                        });
                    }
                }
            }
            Effect::PeekEachHandThisTurn => {
                for t in self.state.clockwise_from(ctx.seat) {
                    if t != ctx.seat && !self.state.seats[t.index()].ousted {
                        self.peek_this_turn(ctx.seat, t);
                    }
                }
            }
            Effect::PeekNeighborHands => {
                let (pred, prey) = (self.state.predator(ctx.seat), self.state.prey(ctx.seat));
                self.peek(ctx.seat, pred);
                if prey != pred {
                    self.peek(ctx.seat, prey);
                }
            }
            Effect::ActorLooksAtLibraryTop(n) => self.look_library_top(ctx.seat, ctx.seat, n),
            Effect::AshToLibraryTop {
                n,
                filter,
                cut,
                bottom,
                up_to,
            } => {
                let seat = ctx.seat;
                self.interrupts
                    .push(crate::draws::Interrupt::AshToLibraryTop {
                        seat,
                        left: n,
                        filter,
                        bottom,
                        up_to,
                        discarded: false,
                    });
                if cut {
                    self.interrupts
                        .push(crate::draws::Interrupt::CutLibrary { seat });
                }
            }
            Effect::TakeControlOfTargetUntilUnlock => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.take_control(t, ctx.seat, crate::control::ControlTerm::UntilUnlock);
                    }
                }
            }
            Effect::TakeControlOfTargetUntilNextActionEnd { forced_bleed } => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        let term = crate::control::ControlTerm::UntilNextActionEnd;
                        self.take_control(t, ctx.seat, term);
                        if forced_bleed {
                            self.state.forced_bleeds.0.push((t, ctx.seat));
                        }
                    }
                }
            }
            Effect::TakeControlOfTargetUntilEndOfTurn => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        let term = crate::control::ControlTerm::UntilEndOfTurn;
                        self.take_control(t, ctx.seat, term);
                    }
                }
            }
            Effect::TakeControlOfTargetUntilMinionPhaseEnd => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        let term = crate::control::ControlTerm::UntilMinionPhaseEnd;
                        self.take_control(t, ctx.seat, term);
                    }
                }
            }
            Effect::MayBleedAgainThisTurn => {
                let m = &mut self.state.minions[ctx.actor.expect("actor").index()];
                m.extra_bleeds = m.extra_bleeds.saturating_add(1);
            }
            Effect::UnlockActorAtDiscard => {
                self.state.minions[ctx.actor.expect("actor").index()].pending_discard_unlock =
                    Some(crate::state::PendingDiscardUnlock::Always);
            }
            // Up to library size (LSJ 20060620).
            Effect::DrawThenDiscardDown(n) => {
                for _ in 0..n {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    if let Some((c, copy)) = seat.library.take_top() {
                        seat.hand.put(c, copy);
                        self.offer_redraw(ctx.seat, c);
                    }
                }
            }
            Effect::BurnTargetCryptTop {
                only_vampire_with,
                pool_if,
            } => {
                if let Target::Seat(t) = ctx.target {
                    let top = self.state.seats[t.index()].crypt.last().copied();
                    let mut burns = true;
                    if let (Some(d), Some(card)) = (only_vampire_with, top) {
                        if self.notes.is_some() {
                            self.push_note(crate::notes::Note::Look(crate::game::Look {
                                viewer: ctx.seat,
                                seat: t,
                                cards: vec![card],
                                zone: crate::game::LookedZone::Crypt,
                            }));
                        }
                        let c = &crate::crypt::CRYPT[card as usize];
                        burns =
                            !c.imbued && c.disciplines.iter().any(|k| k.eq_ignore_ascii_case(d));
                    }
                    let seat = &mut self.state.seats[t.index()];
                    if let Some((card, copy)) = burns.then(|| seat.crypt.take_top()).flatten() {
                        seat.burn_vampire(card, copy, None);
                        if let Some((class, n)) = pool_if {
                            if class.matches(crate::crypt::CRYPT[card as usize].title) {
                                self.state.gain_pool(ctx.seat, n as i32);
                            }
                        }
                    }
                }
            }
            Effect::RemoveBledCryptTop => {
                if let Some(t) = self.action.as_ref().and_then(|a| a.bleed_target) {
                    let seat = &mut self.state.seats[t.index()];
                    if let Some((card, copy)) = seat.crypt.take_top() {
                        seat.removed_crypt.put(card, copy);
                    }
                }
            }
            Effect::RemoveCryptTop => {
                let seat = &mut self.state.seats[ctx.seat.index()];
                if let Some((card, copy)) = seat.crypt.take_top() {
                    seat.removed_crypt.put(card, copy);
                }
            }
            Effect::TargetBecomesBlackHand => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.state.minions[t.index()].gained_black_hand = true;
                    }
                }
            }
            // Re-check eligibility; earlier removed slots shift indices down.
            Effect::CommandUncontrolled { blood, .. } => {
                let (s, than) = (ctx.seat, ctx.actor.expect("the acting vampire"));
                let mut taken: Vec<u8> = Vec::new();
                let mut members = Vec::new();
                let mut oust = false;
                for &(k, card) in ctx.commanded.iter().flatten() {
                    let i = k - taken.iter().filter(|&&t| t < k).count() as u8;
                    let here = self.state.seats[s.index()]
                        .uncontrolled
                        .get(i as usize)
                        .is_some_and(|u| u.card == card);
                    if here && self.commandable(s, than).contains(&i) {
                        taken.push(k);
                        let m = self.slot_to_ready(s, i as usize);
                        oust |= self.entry_tolls(s, m);
                        self.state.gain_blood(m, blood);
                        members.push(m);
                    }
                }
                if oust {
                    self.oust(s);
                }
                self.state.commands.push(crate::state::Command {
                    seat: s,
                    members,
                    done: false,
                });
            }
            Effect::StealTargetVampire => {
                let (t, s) = (ctx.target.minion(), ctx.seat);
                if self.state.minions[t.index()].present() {
                    self.take_control(t, s, crate::control::ControlTerm::ForGood);
                }
            }
            Effect::RemoveTargetFromGame => match ctx.target {
                Target::Minion(t) if self.state.minions[t.index()].present() => {
                    self.remove_from_game(t)
                }
                Target::Card(c) if self.state.cards[c.index()].present() => {
                    self.remove_card_in_play(c)
                }
                _ => {}
            },
            // Ready vampires are targets (LSJ 20071024), untargetable spared
            // (RTR 20080808), simultaneous (LSJ 20050805).
            Effect::ReadyVampiresOfTargetSeatBurnBlood(n) => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a Methuselah target")
                };
                let hit: Vec<MinionId> = self
                    .state
                    .minions_of(t)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.is_vampire()
                    })
                    .collect();
                for m in hit {
                    self.state.burn_blood(m, n);
                }
            }
            Effect::TargetCannotBlockClanThisTurn(clan) => {
                if let Target::Minion(t) = ctx.target {
                    self.state.blocker_clan_bans.0.push((t, clan));
                }
            }
            // Allies read at resolution (LSJ 20090324).
            Effect::LockAllAllies => {
                for v in self.state.minions.iter_mut() {
                    if v.present() && v.is_ally() {
                        v.locked = true;
                    }
                }
            }
            Effect::DamageEachReadyMinionOfTargetSeat(n) => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a Methuselah target")
                };
                let actor = ctx.actor.expect("actor");
                let hit: Vec<MinionId> = self
                    .state
                    .minions_of(t)
                    .filter(|&m| {
                        self.state.minions[m.index()].ready() && self.state.may_direct_at(actor, m)
                    })
                    .collect();
                self.damage_out_of_combat_at_once(&hit, n, false);
            }
            // Without Edge no pool burns, bleed bar applies (LSJ 20100527).
            Effect::BurnEdgeForTargetPool(n) => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a Methuselah target")
                };
                if self.state.seats[ctx.seat.index()].has_edge {
                    self.lose_edge(ctx.seat);
                    let mut loss = vec![0i32; self.state.seats.len()];
                    loss[t.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            Effect::OwnMinionsCannotBleedThisTurn => {
                if !self.state.no_bleed_this_turn.0.contains(&ctx.seat) {
                    self.state.no_bleed_this_turn.0.push(ctx.seat);
                }
            }
            Effect::OwnMinionsBleedThisTurn(n) => {
                self.state.seat_bleed_this_turn.0.push((ctx.seat, n));
            }
            Effect::RemoveTargetForPool => {
                let t = ctx.target.minion();
                let v = &self.state.minions[t.index()];
                if v.present() {
                    let controller = v.owner;
                    // X-cost allies use X set when recruited (ANK 20170716).
                    let x = match v.kind.ally_card() {
                        Some(card) => {
                            let lib = &LIBRARY[card as usize];
                            match (lib.pool_cost, lib.blood_cost) {
                                (crate::library::Cost::Fixed(n), _)
                                | (_, crate::library::Cost::Fixed(n)) => n,
                                _ => v
                                    .ally_id()
                                    .map_or(0, |id| self.state.cards[id.index()].fixed_x),
                            }
                        }
                        None => self.state.capacity_by(t, ctx.seat).unwrap_or(0),
                    };
                    self.remove_from_game(t);
                    self.state.gain_pool(controller, x as i32);
                }
            }
            Effect::HandSizeThisAction(n) => {
                self.state.seats[ctx.seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Action,
                    n,
                );
            }
            Effect::HandSizeUntilUnlock(n) => {
                self.state.seats[ctx.seat.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::UnlockPhase,
                    n,
                );
            }
            Effect::IfActingUnlockAndFill => {
                let acting = self.action.as_ref().map(|a| a.acting);
                if let Some(m) = ctx.actor.filter(|&m| Some(m) == acting) {
                    self.effect_unlock(m);
                    if let Some(cap) = self.state.capacity_of(m) {
                        let b = self.state.minions[m.index()].blood;
                        self.state.gain_blood(m, cap.saturating_sub(b));
                    }
                }
            }
            Effect::ActorGainsBlood(n) => {
                if let Some(m) = ctx
                    .actor
                    .filter(|&m| self.state.minions[m.index()].present())
                {
                    self.state.gain_blood(m, n);
                }
            }
            Effect::ActorGainsBloodIfAtLeast { min, n } => {
                if let Some(m) = ctx.actor.filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    v.present() && v.is_vampire() && v.blood >= min
                }) {
                    self.state.gain_blood(m, n);
                }
            }
            Effect::ActorBloodToCapacity => {
                if let Some(m) = ctx
                    .actor
                    .filter(|&m| self.state.minions[m.index()].present())
                {
                    if let Some(cap) = self.state.capacity_of(m) {
                        let b = self.state.minions[m.index()].blood;
                        self.state.gain_blood(m, cap.saturating_sub(b));
                    }
                }
            }
            Effect::BurnRememberedContract => {
                let contract = ctx.actor.zip(self.action.as_ref()).and_then(|(m, a)| {
                    a.last_contracts
                        .iter()
                        .find(|(h, _, chosen)| *h != m && chosen.contains(&m))
                        .map(|&(_, id, _)| id)
                });
                if let Some(id) = contract.filter(|id| self.state.cards[id.index()].present()) {
                    self.burn_card_in_play(id);
                }
            }
            Effect::TargetBecomesRedList => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.state.minions[t.index()].made_red_list = true;
                    }
                }
            }
            Effect::TargetNoLongerRedList => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.lift_red_list(t);
                    }
                }
            }
            Effect::DamageTarget(n) | Effect::UnpreventableDamageTarget(n) => {
                let preventable = matches!(effect, Effect::DamageTarget(_));
                if let Target::Minion(t) = ctx.target {
                    // Chosen by Gehenna event: immune targets spared (LSJ
                    // 20081120-2).
                    let card = match by {
                        By::Ability(AbilitySource::Card(c)) => {
                            Some(self.state.cards[c.index()].card)
                        }
                        By::Ability(AbilitySource::Vampire(_)) => None,
                        By::Play(_) => Some(ctx.card),
                    };
                    let gehenna = card.is_some_and(|c| {
                        LIBRARY
                            .get(c as usize)
                            .is_some_and(|l| l.labels.contains(&Label::Gehenna))
                    });
                    let ally = match by {
                        By::Ability(AbilitySource::Card(c)) => self.state.cards[c.index()].body,
                        _ => None,
                    };
                    if self.state.minions[t.index()].present()
                        && !(gehenna && self.state.gehenna_immune(t))
                        && !ally.is_some_and(|a| self.state.spared_damage_by(t, a))
                    {
                        if preventable {
                            self.damage_out_of_combat_preventable(t, n, false);
                        } else {
                            self.damage_out_of_combat(t, n, false);
                        }
                    }
                }
            }
            // Unpreventable outside combat.
            Effect::AggravatedDamageTarget(n) => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.damage_out_of_combat(t, n, true);
                    }
                }
            }
            // 0 blood is fine (LSJ 20010816).
            Effect::TargetCardHostBurnsBlood(n) => {
                if let Target::Card(c) = ctx.target {
                    let card = &self.state.cards[c.index()];
                    if let Some(h) = card
                        .host
                        .filter(|h| card.present() && self.state.minions[h.index()].present())
                    {
                        self.state.burn_blood(h, n);
                    }
                }
            }
            // Read before card burns.
            Effect::TargetCardHostGainsCostAsBlood { no_cost } => {
                if let Target::Card(c) = ctx.target {
                    let card = &self.state.cards[c.index()];
                    if let Some(h) = card
                        .host
                        .filter(|h| card.present() && self.state.minions[h.index()].present())
                    {
                        let (pool, blood) = self.state.effective_card_cost_in_play(c);
                        let total = pool + blood as i32;
                        let x = if total > 0 { total as u8 } else { no_cost };
                        self.state.gain_blood(h, x);
                    }
                }
            }
            Effect::LockReadyOfClan(clan) => {
                let ms: Vec<MinionId> = (0..self.state.minions.len() as u32)
                    .map(MinionId)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.present() && v.is_vampire() && v.ready() && v.clan() == Some(clan)
                    })
                    .collect();
                for m in ms {
                    self.state.minions[m.index()].locked = true;
                }
            }
            Effect::LockOwnReadyOfClan(clan) => {
                let ms: Vec<MinionId> = self
                    .state
                    .minions_of(ctx.seat)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.is_vampire() && v.ready() && v.clan() == Some(clan)
                    })
                    .collect();
                for m in ms {
                    self.state.minions[m.index()].locked = true;
                }
            }
            Effect::ActorBecomesClan(clan) => {
                if let Some(m) = ctx
                    .actor
                    .filter(|&m| self.state.minions[m.index()].present())
                {
                    self.state.minions[m.index()].clan_change = Some(clan);
                }
            }
            Effect::TargetBecomesClan(clan) => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.state.minions[t.index()].clan_change = Some(clan);
                    }
                }
            }
            Effect::TargetBecomesActingClan => {
                let clan = ctx.actor.and_then(|a| self.state.minions[a.index()].clan());
                if let (Target::Minion(t), Some(clan)) = (ctx.target, clan) {
                    if self.state.minions[t.index()].present() {
                        if let By::Play(Some(id)) = by {
                            if self.state.cards[id.index()].host == Some(t) {
                                let before = self.state.minions[t.index()].clan_change;
                                self.state.cards[id.index()].clan_change =
                                    crate::state::SparseOption(Some((before, clan)));
                            }
                        }
                        self.state.minions[t.index()].clan_change = Some(clan);
                    }
                }
            }
            Effect::TargetBecomesSterile => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.state.minions[t.index()].made_sterile = crate::state::Sparse(1);
                    }
                }
            }
            Effect::TargetGainsLevel(d) => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.state.minions[t.index()].gained_levels.push(d);
                    }
                }
            }
            Effect::TaintTarget => {
                if let Target::Minion(t) = ctx.target {
                    let v = &mut self.state.minions[t.index()];
                    if v.present() {
                        v.taint += 1;
                        if v.taint >= 2 {
                            v.taint = 0;
                            v.made_infernal = true;
                        }
                    }
                }
            }
            Effect::ActorBecomesBlackHand => {
                if let Some(m) = ctx.actor {
                    self.state.minions[m.index()].gained_black_hand = true;
                }
            }
            Effect::UnlockChosen => {
                if let Some(m) = ctx
                    .chosen
                    .filter(|m| self.state.minions[m.index()].present())
                {
                    self.unlock_minion(m);
                }
            }
            Effect::TargetBecomesSect(sect) | Effect::ActorBecomesSect(sect) => {
                let who = match (effect, ctx.target) {
                    (Effect::ActorBecomesSect(_), _) => ctx.actor,
                    (_, Target::Minion(t)) => Some(t),
                    _ => None,
                };
                if let Some(t) = who.filter(|t| self.state.minions[t.index()].present()) {
                    // Card put on it holds the change (rules-qa 104.3).
                    if let By::Play(Some(id)) = by {
                        if self.state.cards[id.index()].host == Some(t) {
                            let before = self.state.minions[t.index()].sect_override;
                            self.state.cards[id.index()].sect_change = Some((before, sect));
                        }
                    }
                    self.become_sect(t, sect);
                }
            }
            Effect::PeekOpponentControllersHand => {
                let m = match by {
                    By::Play(_) => ctx.actor,
                    By::Ability(AbilitySource::Card(c)) => self.state.cards[c.index()].host,
                    By::Ability(AbilitySource::Vampire(v)) => Some(v),
                };
                let opp = self.combat.as_ref().and_then(|c| {
                    m.and_then(|m| c.side_of_minion(m))
                        .map(|i| c.sides[1 - i].minion)
                });
                if let Some(o) = opp {
                    let t = self.state.minions[o.index()].owner;
                    self.peek(ctx.seat, t);
                }
            }
            Effect::ReadyVampiresGainBurnedBlood => {
                let burned = self.combat.as_ref().and_then(|c| {
                    ctx.actor
                        .and_then(|m| c.side_of_minion(m))
                        .and_then(|i| c.sides[1 - i].burned_blood)
                });
                let x = burned.unwrap_or(self.state.victim_blood.0);
                let mine: Vec<MinionId> = self
                    .state
                    .minions_of(ctx.seat)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.is_vampire()
                    })
                    .collect();
                for m in mine {
                    self.state.gain_blood(m, x);
                }
            }
            Effect::ActorLasting(l, until) => {
                if let Some(m) = ctx.actor {
                    self.state.minions[m.index()]
                        .timed
                        .push((l, until, ctx.seat));
                }
            }
            Effect::TargetLasting(l, until) => {
                if let Target::Minion(m) = ctx.target {
                    if self.state.minions[m.index()].present() {
                        self.state.minions[m.index()]
                            .timed
                            .push((l, until, ctx.seat));
                    }
                }
            }
            Effect::SaveFromHuntBurn { cancels } => {
                if self.save_answer(crate::control::Wait::Hunt, ctx.target) {
                    if let Some(a) = self.action.as_mut().filter(|_| cancels) {
                        a.referendum_passed = false;
                    }
                }
            }
            Effect::SaveFromCombatBurn => {
                self.save_answer(crate::control::Wait::CombatBurn, ctx.target);
            }
            Effect::TargetLifeIfNone { n, to_start } => {
                if let Target::Minion(m) = ctx.target {
                    let v = &self.state.minions[m.index()];
                    if v.present() && v.is_ally() && v.blood == 0 {
                        let n = if to_start {
                            self.state.cap_starting(m, n)
                        } else {
                            n
                        };
                        self.state.minions[m.index()].raise_blood(n);
                    }
                }
            }
            // No combat, actions, or blocks this turn (ANK 20220429).
            Effect::SidelineTargetThisTurn => {
                if let Target::Minion(m) = ctx.target {
                    let seat = self.state.active;
                    let v = &mut self.state.minions[m.index()];
                    if v.present() {
                        v.recruited = true;
                        v.timed
                            .push((cards::Lasting::Sidelined, Expiry::EndOfTurn, seat));
                    }
                }
            }
            Effect::SaveFromTorpor => {
                if self.save_answer(crate::control::Wait::Torpor, ctx.target) {
                    if let Target::Minion(m) = ctx.target {
                        self.state.minions[m.index()].in_torpor = false;
                    }
                }
            }
            Effect::StopControlChange => {
                if let Some(c) = self.state.control_change.as_mut() {
                    if Target::Minion(c.minion) == ctx.target {
                        c.stopped = true;
                    }
                }
            }
            Effect::StealReplacedByBurnNow(n) => {
                if let Some(c) = self.state.control_change.as_mut() {
                    if Target::Minion(c.minion) == ctx.target {
                        c.stopped = true;
                        let (m, to) = (c.minion, c.to);
                        self.steal_burns_instead(m, to, n);
                    }
                }
            }
            Effect::BloodToTarget(n) => {
                let t = ctx.target.minion();
                self.state.gain_blood(t, n);
            }
            Effect::BloodToUncontrolledTarget(n) => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("blood to the uncontrolled region without a slot");
                };
                self.state.add_uncontrolled_blood(ctx.seat, i as usize, n);
            }
            Effect::LockHeldToUncontrolledX(h) => {
                let (Target::Minion(t), Some(a)) = (ctx.target, ctx.actor) else {
                    unreachable!("a minion sent without its target");
                };
                let small = self
                    .state
                    .capacity_or_cost_by(t, ctx.seat)
                    .is_some_and(|c| c <= 2 * ctx.x);
                if self.state.minions[t.index()].present()
                    && small
                    && self.state.holds_unlocked(a, h) >= ctx.x
                {
                    self.lock_held(a, h, ctx.x, None);
                    self.banish_to_owner(t);
                }
            }
            Effect::LockHeldForUncontrolledBloodX(h) => {
                let (Target::Uncontrolled(i), Some(a)) = (ctx.target, ctx.actor) else {
                    unreachable!("blood to the uncontrolled region without a slot");
                };
                if self.state.holds_unlocked(a, h) >= ctx.x {
                    self.lock_held(a, h, ctx.x, None);
                    self.state
                        .add_uncontrolled_blood(ctx.seat, i as usize, ctx.x);
                }
            }
            Effect::PoolToUncontrolledTarget(n) => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("pool to the uncontrolled region without a slot");
                };
                self.state.add_uncontrolled_blood(ctx.seat, i as usize, n);
                self.state.seats[ctx.seat.index()].lose_pool(n as i32);
                self.note_pool_burned(ctx.seat);
                self.oust_if_out(ctx.seat);
            }
            Effect::BloodToTargetToStart(n) => {
                if let Target::Minion(t) = ctx.target {
                    let v = &self.state.minions[t.index()];
                    if v.present() {
                        let b = self.state.cap_starting(t, v.blood.saturating_add(n));
                        self.state.set_blood(t, b);
                    }
                }
            }
            // Play's actor, or action's acting minion for an ability.
            Effect::BloodToActing(n) => {
                let to = match by {
                    By::Play(_) => ctx.actor,
                    By::Ability(_) => self.action.as_ref().map(|a| a.acting),
                };
                if let Some(a) = to {
                    if self.state.minions[a.index()].present() {
                        self.state.gain_blood(a, n);
                    }
                }
            }
            Effect::TargetBurnsBlood(n) => {
                if let Target::Minion(t) = ctx.target {
                    self.state.burn_blood(t, n);
                }
            }
            Effect::TargetBurnLife(n) => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.burn_blood_or_life(t, n) {
                        self.lifeless(t);
                    }
                }
            }
            Effect::TargetRetainerBurnsLife(n) => {
                if let Target::Card(c) = ctx.target {
                    let immune = ctx
                        .actor
                        .is_some_and(|a| self.state.immune_to_employer(c, a));
                    if self.state.cards[c.index()].present() && !immune {
                        self.retainer_loses_life(c, n);
                    }
                }
            }
            Effect::SacrificeTarget => {
                if let (Target::Minion(t), Some(actor)) = (ctx.target, ctx.actor) {
                    let v = &self.state.minions[t.index()];
                    // Burn replaced: no equipment, no blood (LSJ 20100423).
                    let then = crate::control::BurnThen::Sacrifice {
                        taker: actor,
                        seat: ctx.seat,
                    };
                    if v.in_play && v.in_torpor && !self.ask_burn(t, then) {
                        self.sacrifice(ctx.seat, actor, t);
                    }
                }
            }
            // Persists across torpor/control changes; distinct turns
            // (ANK 20170202).
            Effect::BurnTargetOnSecondAction => {
                if let (Target::Minion(t), Some(a)) = (ctx.target, ctx.actor) {
                    if self.state.minions[t.index()].in_play {
                        let turn = self.state.turn;
                        let p = &mut self.state.minions[a.index()].progress;
                        if p.iter().any(|&(m, at)| m == t && at < turn) {
                            p.retain(|&(m, _)| m != t);
                            self.burn_minion(t);
                        } else if !p.contains(&(t, turn)) {
                            p.push((t, turn));
                        }
                    }
                }
            }
            Effect::PlayerBurnsPool(n) => {
                self.state.seats[ctx.seat.index()].lose_pool(n as i32);
                self.note_pool_burned(ctx.seat);
                self.oust_if_out(ctx.seat);
            }
            Effect::ChooseBlindSpot => {
                if let Target::Minion(first) = ctx.target {
                    self.interrupts.push(Interrupt::MinionOf {
                        seat: ctx.seat,
                        of: self.state.prey(ctx.seat),
                        purpose: crate::draws::MinionPurpose::BlindSpot(first),
                    });
                }
            }
            Effect::FollowActing { maneuver } => {
                let m = ctx.actor.expect("reacting minion");
                self.state.minions[m.index()].locked = true;
                if let Some(acting) = self.action.as_ref().map(|a| a.acting) {
                    if self.state.minions[acting.index()].ready()
                        && self.state.minions[m.index()].ready()
                    {
                        self.start_combat_after_resolution(acting, m);
                        let c = self.combat.as_mut().expect("combat");
                        let i = c.side_of_minion(m).expect("combatant");
                        let tags = crate::combat::played_tags(ctx);
                        if maneuver {
                            c.sides[i].bank(crate::combat::Bank::CombatManeuvers, tags);
                        } else {
                            c.sides[i].bank(crate::combat::Bank::CombatPresses, tags);
                        }
                    }
                }
            }
            Effect::LockOtherAnarch => {
                let actor = ctx.actor.expect("the reacting Anarch");
                self.interrupts.push(Interrupt::MinionOf {
                    seat: ctx.seat,
                    of: ctx.seat,
                    purpose: crate::draws::MinionPurpose::LockOtherAnarch(actor),
                });
            }
            // Slot named at declaration (rules-digest D1; LSJ 20040728).
            Effect::BurnHalfPreySlot => {
                if let (Some((t, _)), Some((j, card))) = (ctx.ash, ctx.commanded[0]) {
                    let region = &mut self.state.seats[t.index()].uncontrolled;
                    if let Some(u) = region.get_mut(j as usize).filter(|u| u.card == card) {
                        u.counters -= u.counters / 2;
                    }
                }
            }
            Effect::MergeWithAdvanced => {
                if let Some(m) = ctx.actor {
                    self.merge_with_advanced(ctx.seat, m, false);
                }
            }
            Effect::TargetLosesTitle => {
                if let Target::Minion(m) = ctx.target {
                    self.lose_title(m);
                }
            }
            Effect::BurnTargetMinion => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].in_play {
                        if let Some(a) = ctx.actor {
                            self.burned_by(a, t);
                        }
                        self.burn_minion(t);
                    }
                }
            }
            Effect::EndTargetCardHold => {
                if let Target::Card(c) = ctx.target {
                    if let Some((h, at)) = self.state.cards[c.index()].hold.take() {
                        let seat = &mut self.state.seats[h.index()];
                        if seat.held[at] > 0 {
                            seat.held[at] -= 1;
                            self.replace(h, 1, None);
                        }
                    }
                }
            }
            Effect::LockTargetCardHost => {
                if let Target::Card(c) = ctx.target {
                    let card = &self.state.cards[c.index()];
                    if let Some(h) = card.host.filter(|_| card.in_play) {
                        self.state.minions[h.index()].locked = true;
                    }
                }
            }
            Effect::BurnTargetCard => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].in_play {
                        self.burn_location_by(c, ctx.seat);
                    }
                }
            }
            Effect::TargetLeavesTorpor => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.leave_torpor_or_rescue(ctx, t, matches!(by, By::Play(_)));
                    }
                }
            }
            Effect::TargetLeavesIncapacitated => {
                if let Target::Minion(t) = ctx.target {
                    self.recover(t);
                }
            }
            Effect::LockTarget => {
                if let Target::Minion(t) = ctx.target {
                    self.state.minions[t.index()].locked = true;
                }
            }
            Effect::CorruptTargetMinion => {
                if let Target::Minion(t) = ctx.target {
                    self.state.minions[t.index()].add_corruption(ctx.seat, 1);
                }
            }
            Effect::BurnOwnCorruptionFromTarget(n) => {
                if let Target::Minion(t) = ctx.target {
                    self.state.burn_corruption(t, ctx.seat, n, ctx.seat);
                }
            }
            // Card stays on top; cardless bleed (LSJ 20020221, 20030922); one
            // bleed/turn still caps (LSJ 20021118).
            Effect::RevealPreyCryptTopBands(b) => {
                let (Target::Seat(t), Some(a)) = (ctx.target, ctx.actor) else {
                    return;
                };
                let Some(&card) = self.state.seats[t.index()].crypt.last() else {
                    return;
                };
                self.reveal_top(t, true);
                if !self.state.minions[a.index()].present() {
                    return;
                }
                let c = &crate::crypt::CRYPT[card as usize];
                let own = Cause::Effect(Source::Played {
                    card: ctx.card,
                    copy: *ctx.copy,
                });
                if c.clan == b.clan {
                    self.caused(own, |e| e.state.burn_blood(a, b.clan_burn));
                }
                if c.capacity < b.low_below {
                    self.caused(own, |e| e.state.gain_blood(a, b.low_gain));
                } else if c.capacity <= b.high_above {
                    self.effect_unlock(a);
                    if self.state.may_bleed_now(a) {
                        self.state.forced_bleeds.0.push((a, ctx.seat));
                        self.state.cardless_bleeds.0.push((a, b.bleed, b.stealth));
                    }
                } else {
                    self.caused(own, |e| e.state.burn_blood(a, b.high_burn));
                }
            }
            Effect::TargetToTorpor => {
                if let Target::Minion(t) = ctx.target {
                    let v = &self.state.minions[t.index()];
                    if v.ready() && v.is_vampire() {
                        self.minions_to_torpor(&[t]);
                    }
                }
            }
            // Ready requirement depends on caller (action re-checks).
            Effect::UnlockTarget => {
                if let Target::Minion(t) = ctx.target {
                    self.effect_unlock(t);
                }
            }
            Effect::AllySkipsNextUnlock => {
                let m = &mut self.state.minions[ctx.actor.expect("actor").index()];
                if m.is_ally() {
                    m.skip_unlock = true;
                }
            }
            Effect::LockActor => {
                self.state.minions[ctx.actor.expect("actor").index()].locked = true;
            }
            // During an action, action rules ("does not unlock") take
            // precedence.
            Effect::UnlockActor => self.effect_unlock(ctx.actor.expect("actor")),
            Effect::SpendOffActionEquip(l) => {
                let m = ctx.actor.expect("actor");
                let equips = &mut self.state.equipped_off_action.0;
                if let Some(i) = equips
                    .iter()
                    .position(|&(x, c)| x == m && LIBRARY[c as usize].labels.contains(&l))
                {
                    equips.remove(i);
                }
            }
            Effect::ActorLeavesTorpor => {
                let m = ctx.actor.expect("actor");
                if self.state.minions[m.index()].in_torpor {
                    self.leave_torpor(m);
                }
            }
            Effect::CombatantsDamageAfterCombat(n) => {
                let from = match by {
                    By::Ability(AbilitySource::Vampire(m)) => m,
                    _ => ctx.actor.expect("the user"),
                };
                if let Some(c) = self.combat.as_mut() {
                    for i in 0..2 {
                        let m = c.sides[i].minion;
                        c.after_combat_damage.push((
                            m,
                            n + c.sides[i].more_damage_taken,
                            from,
                            false,
                        ));
                        c.after_combat_retainer_damage.push((m, n, from));
                    }
                }
            }
            Effect::EndCombat => {
                if self.combat.is_some() {
                    self.end_combat_now();
                }
            }
            Effect::GainPool(n) => self.state.gain_pool(ctx.seat, n as i32),
            Effect::GainPoolIfReadyClan { n, clan } => {
                if cards::controls_ready_clan(&self.state, ctx.seat, clan, 1) {
                    self.state.gain_pool(ctx.seat, n as i32);
                }
            }
            Effect::LoseVictoryPoints(n) => {
                let seat = &mut self.state.seats[ctx.seat.index()];
                seat.half_vps = seat.half_vps.saturating_sub(2 * n as u32);
            }
            Effect::PreyBurnsPoolIfRicher(n) => {
                let prey = self.state.prey(ctx.seat);
                if self.state.seats[prey.index()].pool > self.state.seats[ctx.seat.index()].pool {
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[prey.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            Effect::PreyBurnsPool(n) => {
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[self.state.prey(ctx.seat).index()] = n as i32;
                self.burn_pool_batch(&loss);
            }
            Effect::BurnOwnPool(n) => {
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[ctx.seat.index()] = n as i32;
                self.burn_pool_batch(&loss);
            }
            Effect::CircleBloodMoves { equipment } => {
                if let Some(c) = ctx
                    .actor
                    .and_then(|m| self.state.minions[m.index()].circle())
                {
                    self.interrupts.push(Interrupt::CircleBlood {
                        seat: ctx.seat,
                        among: crate::draws::MoveAmong::Circle(c),
                        from: None,
                        to: None,
                        equipment,
                        moving: None,
                        paired: [None; 12],
                    });
                }
            }
            // Moves to other ready vampires (rules-qa 68.10).
            Effect::BloodMovesFromActing { equipment } => {
                if let Some(f) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                {
                    self.interrupts.push(Interrupt::CircleBlood {
                        seat: ctx.seat,
                        among: crate::draws::MoveAmong::From(f),
                        from: None,
                        to: None,
                        equipment,
                        moving: None,
                        paired: [None; 12],
                    });
                }
            }
            Effect::StoreTopCards(n) => {
                let id = match by {
                    By::Play(in_play) => in_play.expect("cards stored on a card that entered play"),
                    By::Ability(source) => source.card(),
                };
                self.store_top_cards(id, n);
            }
            other => unreachable!("not a shared effect: {other:?}"),
        }
    }

    /// Equip the named hand card if still in hand, legal, and payable (with
    /// `extra_off` / `extra_counters` from action-level effects), returning
    /// the equipped card id.
    pub(crate) fn equip_named_from_hand(
        &mut self,
        ctx: &PlayCtx,
        extra_off: u8,
        extra_blood: u8,
        extra_counters: &[(CardId, u8)],
    ) -> Option<CardId> {
        let s = ctx.seat;
        // Scrubbed in `rollout_clone`.
        let (card, mode) = ctx.named?;
        let m = equip_bearer(ctx);
        let equip = |t: &Option<Terms>| matches!(t, Some(Terms::EquipFromHand { .. }));
        let terms = match (ctx.card != u16::MAX).then(|| cards::lookup(ctx.card)) {
            Some(d) => d.and_then(|d| {
                d.modes
                    .get(ctx.mode as usize)
                    .map(|m| m.terms)
                    .filter(equip)
                    .or_else(|| d.abilities.iter().map(|a| a.terms).find(equip))
                    .flatten()
            }),
            None => cards::vampire_of(&self.state.minions[m.index()])
                .and_then(|d| d.abilities.get(ctx.mode as usize))
                .and_then(|a| a.terms),
        };
        let Some(Terms::EquipFromHand {
            filter,
            blood_share,
        }) = terms
        else {
            unreachable!("an equip without its terms");
        };
        let as_action = cards::lookup(ctx.card).is_some_and(|d| {
            d.modes.get(ctx.mode as usize).is_some_and(|md| {
                md.effects.contains(&Effect::EquipNamed)
                    && md
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::DeclareAction(_)))
            })
        });
        let raw_pool = cards::pool_cost(&self.state, s, card, Target::Minion(m));
        let mut live_pool = raw_pool;
        let mut live_blood = cards::blood_cost(&self.state, card, 0);
        self.state
            .printed_cost_off(m, card, 0)
            .apply(&mut live_pool, &mut live_blood);
        let cheap = filter != cards::CardFilter::ConcealableWeapon || live_pool < 3;
        let legal = self.state.minions[m.index()].present()
            && self.state.seats[s.index()].hand.contains(&card)
            && filter.matches(card)
            && cheap
            && cards::lookup(card).is_some()
            && self.equip_requirements_met(m, card)
            && crate::plays::version_modes(card, self.equip_versions(m, card)).contains(&mode);
        if !legal {
            return None;
        }
        // Compute final cost once before mutating hand, reducers, or counters
        // (ANK 20210913: printed reductions before optional reducers).
        let (mut pool, mut blood) = (raw_pool, cards::blood_cost(&self.state, card, 0));
        crate::plays::reduce(&mut pool, &mut blood, self.state.equip_discount(m, card));
        self.state
            .printed_cost_off(m, card, mode)
            .apply(&mut pool, &mut blood);
        named_card_off(ctx, &mut pool, &mut blood);
        let reducer_ok = !ctx.reducer.is_some_and(|b| {
            self.reducer_discards(ctx, b) && self.state.seats[s.index()].hand.len() <= 1
        });
        let has_reducer = reducer_ok && self.reducer_off(ctx, &mut pool, &mut blood);
        let (either, blood_off, counters) = if as_action {
            (extra_off, extra_blood, extra_counters.to_vec())
        } else {
            self.discount_offs(s, ctx.discounts.into_iter().flatten())
        };
        let (mut pool, mut blood, used) = self.reduced(pool, blood, (either, blood_off, &counters));
        blood = self.blood_if_any(m, card, mode, blood);
        let payer = self.blood_payment(ctx.blood_payer, &mut pool, &mut blood);
        let share = if blood_share {
            ctx.x.min(self.blood_share_max(s, m, card))
        } else {
            0
        };
        let share_eff = share.min(pool.max(0) as u8);
        let extra_blood = u8::from(payer == Some(m));
        let payable = self.state.minions[m.index()].blood >= blood + share_eff + extra_blood
            && self.state.seats[s.index()].pool >= pool - share_eff as i32;
        if !payable {
            return None;
        }
        let hand = &mut self.state.seats[s.index()].hand;
        let i = hand.iter().position(|&c| c == card).expect("in hand");
        let (_, copy) = hand.take(i);
        self.state.seats[s.index()].resolving.0 += 1;
        if has_reducer {
            self.spend_reducer(ctx);
        }
        if !as_action {
            let _ = self.take_discounts(ctx);
        }
        self.spend_counters(&used);
        if let Some(r) = payer {
            self.state.lose_blood(r, 1);
        }
        self.state.seats[s.index()].lose_pool(pool - share_eff as i32);
        self.state.lose_blood(m, blood + share_eff);
        let play = PlayCtx {
            copy: crate::copies::Untracked(copy),
            ..PlayCtx::new(s, card, mode, Some(m), Target::Minion(m), 0)
        };
        let id = self.equip_from_hand(s, m, play);
        self.ask_x_convictions(s, m, id);
        let terms = cards::lookup(card).filter(|_| as_action);
        if as_action {
            self.state.equipped_named = Some((card, mode));
        } else {
            // Off-action equip tracked until phase ends (PIB 20150105-2).
            self.state.equipped_off_action.0.push((m, card));
        }
        self.state.seats[s.index()].resolving.0 -= 1;
        if terms.is_some_and(|d| d.delayed_replacement == Some(Until::EndOfAction)) {
            self.state.seats[s.index()].held[Release::EndOfAction] += 1;
        } else {
            self.replace(s, 1, None);
        }
        id
    }

    /// Rescue when played as rescue action (owner, rules-qa 131.2).
    fn leave_torpor_or_rescue(&mut self, ctx: &PlayCtx, t: MinionId, played: bool) {
        let rescue = played
            && cards::lookup(ctx.card).is_some_and(|d| {
                d.modes[ctx.mode as usize]
                    .effects
                    .contains(&Effect::RescueAction)
            });
        match ctx.actor.filter(|_| rescue) {
            Some(acting) => {
                self.rescue_clots(acting, t);
                let gain = self.state.rescue_discount(acting, t).1;
                self.rescued(acting, t, gain);
            }
            None => self.leave_torpor(t),
        }
    }
}
