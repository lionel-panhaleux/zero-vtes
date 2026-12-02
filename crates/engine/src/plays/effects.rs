//! Play resolution, placement, `apply_card_effect`, and
//! `apply_shared_effect`.

use super::*;

impl Engine {
    /// The most stealth the acting minion may burn blood for, to 1 above
    /// the attempting minion's intercept (Forest of Shadows).
    pub(super) fn stealth_to_one_above(&self) -> u8 {
        self.action.as_ref().map_or(0, |a| {
            let room = a.attempt_intercept(&self.state) - a.stealth(&self.state) + 1;
            (room.max(0) as u8).min(self.state.minions[a.acting.index()].blood)
        })
    }

    /// Resolution: pay the cost, apply the effects, move the card, replace.
    /// Returns true when the play declared an action (the flow is now the
    /// action's).
    pub(super) fn resolve_play(&mut self, ctx: PlayCtx, stack: &mut [PendingPlay]) -> bool {
        let s = ctx.seat;
        let own_turn = s == self.state.active;
        let def = cards::lookup(ctx.card).expect("definition");
        let mode = &def.modes[ctx.mode as usize];
        let is_reaction = LIBRARY[ctx.card as usize]
            .types
            .contains(&CardType::Reaction);
        // An action card: the action is declared now (cost at the action's
        // resolution) and the card is replaced before any modifier (spec
        // §1.9.1).
        if let Some(Effect::DeclareAction(kind)) = mode
            .effects
            .iter()
            .find(|e| matches!(e, Effect::DeclareAction(_)))
        {
            let actor = ctx.actor.expect("acting minion");
            // Gift of Proteus: the cards it may take, before the
            // replacement is drawn (PIB 20150428).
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
            // Not from the hand (Fleshforge Chamber): nothing to replace.
            // Blood Weakens holds a Discipline action card until its action
            // ends (LSJ 20080809; rules-qa 40.4); Bum's Rush's "after this
            // action" too, after every combat and after-resolution effect
            // (LSJ 20001120, LSJ 20101021).
            if ctx.from.is_none() {
                let extra = self.extra_draws(&ctx, true);
                let held_before = self.state.seats[s.index()].held;
                let taken = self.replacements_taken(s, None, 1) > 0;
                // The card's own longer delay (Pandora's Whisper: "until your
                // unlock phase"; spec §1.9.2: the longest delay wins).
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
            // A diablerie card names its victim as a rulebook one does.
            let victim = (*kind == ActionKind::Diablerie).then(|| ctx.target.minion());
            self.spend_turn_grant(&ctx);
            self.declare_action(actor, *kind, victim, Some(ctx), None);
            self.state.seats[s.index()].earmarked = earmarked;
            self.may_mill_copy(&ctx);
            // An action card's conviction, named as it is announced (RTR
            // 20111202), burned as the action resolves (rules-qa 102.1); an
            // equipment's are paid as it resolves, like its blood.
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
        let outer = self.begin_cause(Cause::Cost(played));
        let mut pool = self.played_pool_cost(&ctx);
        // Choosing is targeting (Secure Haven; LSJ 20031010): a master card
        // choosing a vampire as it is played, or played for one (Piper),
        // costs 1 more for its haven.
        if LIBRARY[ctx.card as usize].types.contains(&CardType::Master) {
            let for_minion = matches!(mode.actor, Actor::MasterForMinion)
                .then_some(ctx.actor)
                .flatten();
            // Archon Investigation targets the bleeding vampire (LSJ
            // 20010817).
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
        // A card playing another from hand (Piper, Contraband): its
        // reductions are the named card's, taken as that card is paid.
        let names = names_another(mode);
        // The playing minion's printed reductions (Roger de Camden).
        if !names {
            blood_off += self.printed_off_play(&ctx, &mut pool);
            let blood = cards::blood_cost(&self.state, ctx.card, ctx.x).saturating_sub(blood_off);
            let once = self.once_off_amount(&ctx, blood);
            blood_off += once;
            self.spend_once_cost_off(&ctx, once);
            self.take_announced(&ctx, &mut pool, &mut blood_off, false);
        }
        pool += self.frenzy_toll_due(&ctx, blood_off).0;
        // Inscription's card: paid as it was stored.
        let free = ctx.from.is_some_and(|f| store_used_free(&self.state, f));
        if free {
            pool = 0;
        }
        self.state.seats[s.index()].lose_pool(pool);
        if pool > 0 {
            self.note_pool_burned(s);
        }
        // An ally playing "as a vampire" pays in life: its last life
        // burns it, and the card has no effect — an action modifier so
        // played fails the action, a strike ends the combat (ANK
        // 20180928-1).
        let payer_burned = !free && self.pay_play_blood(&ctx, blood_off);
        self.pay_play_conviction(&ctx);
        self.end_cause(outer);
        // Resolved, an action card's action declared instead (its end the
        // action's); no effect when its payer burned paying.
        self.note_play(&ctx, false, payer_burned);
        let mut in_play: Option<CardId> = None;
        let mut search = None;
        // A card whose delayed effect is represented in play takes its
        // layers then (the card itself goes to the ash heap now).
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
        let outer = self.begin_cause(Cause::Effect(played));
        for effect in mode.effects.iter().filter(|_| !payer_burned) {
            // Ousted by an effect (True Faith's 2 pool): nothing more of the
            // card resolves, its cards having left play.
            if self.state.seats[s.index()].ousted {
                break;
            }
            match *effect {
                Effect::Layer(_) if held => {}
                // Once the card is replaced (rules-qa 12.4).
                Effect::SearchStore { n, filter, from } => search = Some((n, filter, from)),
                Effect::CancelPlayed { refund } => {
                    // The play beneath this one on the stack is the card
                    // being played that this cancel targets.
                    if let Some(below) = stack.last_mut() {
                        below.canceled = true;
                        below.cost_paid = !refund;
                        let caller = political_caller(&below.ctx);
                        self.canceler_toll(ctx.seat, caller);
                    }
                }
                // Botched Move: the top n of its player's library shown,
                // the rest left in order.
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
                        // From the top down, so the indices stay valid.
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
                // Tranquility [DOM]: the frenzy card's target, if in the
                // combat (rules-digest 3.19: `frenzy_on_all`).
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
                // Evil Eye [MAL]: the minion that played the canceled card.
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
        // Not canceled as played (Permanency [chi]).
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
        // Its lasting effect alone in play (Inner Essence): the card goes
        // where a card that never entered play goes.
        let in_play = in_play.filter(|id| !self.state.cards[id.index()].effect_only);
        match in_play {
            // Its search puts its cards on it first: the search's end
            // enters the contest (Black Market Cache).
            Some(_) if search.is_some() => {}
            // Entered play: a unique copy contests once its own entry
            // effects have resolved (spec §1.13.2).
            Some(id) => {
                if self.played_from_removing_store(ctx.from) {
                    let owner = self.played_card_owner(s, ctx.from);
                    let c = &mut self.state.cards[id.index()];
                    c.removed_when_burned = true;
                    c.owner = owner;
                }
                if LIBRARY[ctx.card as usize].labels.contains(&Label::Gehenna) {
                    let player = self.state.cards[id.index()].controller;
                    self.gehenna_played(player, Some(id));
                }
                if cards::is_investment(ctx.card) {
                    let player = self.state.cards[id.index()].controller;
                    self.investment_played(player, Some(id));
                }
                self.enter_library_contest(id)
            }
            None if self.played_from_removing_store(ctx.from) => {
                let owner = self.played_card_owner(s, ctx.from);
                self.state.seats[owner.index()]
                    .removed
                    .put(ctx.card, *ctx.copy)
            }
            None if self.used_store(ctx.from) => self.back_to_store(&ctx),
            // "Remove this card from the game when it is played" (The Art of
            // Memory): an action card's goes in `place_action_card`.
            None if cards::removed_once_played(ctx.card, ctx.mode) => {
                self.state.seats[s.index()].removed.put(ctx.card, *ctx.copy)
            }
            None => {
                let owner = self.played_card_owner(s, ctx.from);
                self.state.seats[owner.index()].to_ash(ctx.card, *ctx.copy);
                self.offer_aim_store(&ctx);
            }
        }
        // A stored card's use over, gone into play or not (Weighted Walking
        // Stick: no longer stored).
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
        let deferred = is_reaction
            && self
                .action
                .as_ref()
                .is_some_and(|a| a.defer_reaction_replacement);
        // Extra draws: this play's, now or with its replacement.
        let extra = self.extra_draws(&ctx, false);
        let held_before = self.state.seats[s.index()].held;
        let taken = self.replacements_taken(s, in_play, 1) > 0;
        let cursed = self.cursed_hold(ctx.actor, false);
        // The card's own "do not replace until" clause outlasts an
        // end-of-action deferral (spec §1.9.2: the longest delay wins).
        match def.delayed_replacement {
            _ if ctx.from.is_some() => {}
            // The replacement waits on the condition, not on the card: a
            // burned card still waits (LSJ 20080805).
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
                // "As long as this card is in play".
                (None, Some(id)) => self.state.seats[s.index()].held_in_play.push(id),
                (None, None) => self.replace(s, 1, None),
            },
            // Nedal: "combat cards Nedal plays are not replaced until your
            // next unlock phase", the longest delay.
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
            // Blood Weakens: a minion's card played using a Discipline
            // during an action waits for its end, or for the hand to empty.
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
        self.others_master_draws(&ctx);
        // A forced attempt's library toll, once the card is replaced (ANK
        // 20260317).
        let tolls = self
            .action
            .as_mut()
            .map(|a| std::mem::take(&mut a.library_toll))
            .unwrap_or_default();
        for (seat, n) in tolls {
            self.burn_library_top(seat, n);
        }
        // Black Market Cache's search, chosen as it resolves after its
        // replacement is drawn (rules-qa 12.4): queued behind that draw's
        // choices, if any.
        if let (Some((left, filter, from)), Some(card)) = (search, in_play) {
            self.interrupts.push(Interrupt::StoreSearch {
                seat: s,
                card,
                left,
                filter,
                from,
            });
        }
        // Its effects may have ousted the player already (Piper's ally,
        // paid down to 0 as it resolves): on their turn, the turn passes,
        // unless the oust passed it (`oust_and_pass`; a pool burn's batch
        // oust does not: Cyscek's Gehenna toll).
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
                // An out-of-turn play paid down to 0 (Archon Investigation
                // at 3 pool): ousted, the turn goes on without them.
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
                    // A combatant's: the combat ends at once, the play's
                    // flow with it (rules-qa 45.4: Pack Alpha's employ).
                    if self.combat.is_some() && self.combat_ousts() {
                        self.ousted_during_play = true;
                    }
                }
            }
        } else if self.state.seats[self.state.active.index()].ousted {
            // A rider fired by the play's effects (Archon Investigation's
            // burn under Tension in the Ranks) ousted the active Methuselah:
            // the turn passes with the action.
            if self.state.living() > 1 {
                self.next_turn();
            }
            self.ousted_during_play = true;
        }
        false
    }

    /// A library card enters play (the single entry point: contests are
    /// checked by the caller once the card's entry effects resolved).
    pub(crate) fn enter_play(&mut self, mut card: CardInPlay) -> CardId {
        // Another's card in hand (Agaitas's draw) is still theirs in play,
        // at once: an oust before `settle_foreign_cards` reads the owner.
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

    /// Any vampire's printed rider on an ally or retainer of a label
    /// entering play, in torpor too (Paolo Sardenzo).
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

    /// Basir: a master Discipline card its player put on him in their
    /// master phase (a master phase action spent), its layers in place
    /// first: "gains 1 blood after", within the capacity it gave.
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

    /// "Put this card on … / in play" as the card resolves: the card itself
    /// enters play (rules-qa 47.1; from the ash heap: `place_held`,
    /// rules-qa 21.1); with `one_per_vampire`, not a second of its name on
    /// its host (a legal no-op, rules-qa 17.4); a title card gives its
    /// title, a unique one's once its contest is over (rules-qa 19.1).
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
        // Joseph DiGiaccomo: any vampire's, in torpor too.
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
            let unique = LIBRARY[c as usize].labels.contains(&Label::Unique);
            if !unique || self.state.library_rivals(id).is_empty() {
                self.gain_title(h, t, Some(id));
            }
        }
        Some(id)
    }

    /// The capacity points actor `a` needs for vampire `q` to be younger
    /// (Blessed Audience [MEL]); none for an ally.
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

    /// The card `Terms::AnyAshPick` named, out of its ash heap and the
    /// game: the card, and whether a crypt card.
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

    /// Kiss of Lachesis [TEM]: the equipment named as played, still in its
    /// ash heap, onto the actor at its inferior version, requirements
    /// ignored and X 0 (LSJ 20100204); from another's heap free and still
    /// that Methuselah's (Filchware's Pawn Shop's reading); from its
    /// player's own, the play returned to pay half its printed cost rounded
    /// down, its reductions on the half (rules-qa 36.5, 41.13), unpayable
    /// even so leaving it there (38.5's reading); no equip action, so a
    /// card played once a game comes back (LSJ 20060209).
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

    /// The uncontrolled vampire `Terms::OwnUncontrolled` picked, still in
    /// the region and still meeting the filter against the target (D1).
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

    /// One effect of a card resolving (a play, or an action card on
    /// success): its own (`Family::Play`: entering play, blood moves,
    /// layers), the others passed to their family's interpreter.
    pub(crate) fn apply_card_effect(
        &mut self,
        effect: Effect,
        ctx: &PlayCtx,
        in_play: &mut Option<CardId>,
    ) {
        let s = ctx.seat;
        // Resilient Mind: no effect of this card on its vampire.
        if self.state.spares(*ctx.copy, ctx.target, effect) {
            return;
        }
        match effect {
            // The hunt's blood back to the bank; a later copy on the same
            // hunt takes nothing more (TOM 19950921).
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
                // Charming Lobby, the action's card, not the one it named.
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
            // Ties all count; locked ones are ready, torpid ones not (D28).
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
            // Tribute to the Master: each ready vampire's, none needed
            // (ANK 20210717).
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
            // Betrayer: the vampire named as it is played (RTR 19980928),
            // one even if several qualify (LSJ 19990419).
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
            // Major Boon: in play now, remembering the bled Methuselah.
            Effect::TakeBleedForTarget => {
                if let (Some(a), Some(id)) = (self.action.as_mut(), *in_play) {
                    if let Some(t) = a.bleed_target {
                        a.bleed_payer = Some((s, Some(id)));
                        self.state.cards[id.index()].against = crate::ids::SeatSet::single(t);
                    }
                }
            }
            // Sudario Refraction: the named cards on top, drawn into a hand
            // not full (LSJ 20080612-2), then 3 discarded at random and
            // replaced.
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
            // Trochomancy: from the ash heap of the Methuselah bled.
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
            // Legacy: unlocked, then the search (an action effect: the
            // action's own rule not barring an "unlock this vampire").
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
            // Liquidation: "burn 7 cards from the top of your library to
            // gain 3 pool".
            Effect::BurnLibraryTop(n) => self.burn_library_top(s, n),
            Effect::BloodToEachUncontrolledOfSect(sect, n) => {
                for i in 0..self.state.seats[s.index()].uncontrolled.len() {
                    if self.state.slot_sect(s, i) == Some(sect) {
                        self.state.add_uncontrolled_blood(s, i, n);
                    }
                }
            }
            Effect::FuryEnters => {
                // A token whose card has left play is taken again (no leak
                // over a long game).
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
            // Call the Great Beast: X counters, X the Baali's capacity — 11
            // or more, it rises at once (ANK 20180723).
            Effect::CountersFromTargetCapacity => {
                if let (Some(id), Target::Minion(t)) = (*in_play, ctx.target) {
                    self.state.cards[id.index()].counters = self.state.capacity_of(t).unwrap_or(0);
                    if self.state.cards[id.index()].counters == 0 {
                        self.burn_card_in_play(id);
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
            // Condemnation: Mute: the other condemnation cards on its
            // minion.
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
            // Vampiric Disease: one counter at most.
            Effect::DiseaseTarget => {
                let t = ctx.target.minion();
                self.state.minions[t.index()].disease = true;
            }
            // Chosen as the card was played (rules-qa 28.5).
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
            // Not one meeting its requirement once or as if (Vidal
            // Jarbeaux, Mata Hari): chosen by the card in play, not as it is
            // played (LSJ 20070708, LSJ 20071109).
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
                // Younger than the acting vampire, read now (Mesu Bedshet).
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
            // The card put in play is the vampire (its `body`), ready and
            // unlocked with no blood, as the ally's card is its ally.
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
            // Mozambique Allure: the crypt draw ends in the uncontrolled
            // region; the new sect replaces the old, its title none
            // (required untitled). Vidal meeting Laibon is Laibon for it
            // (116.128).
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
                // A clanless acting vampire (the Great Beast): clanless.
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
                // "Cannot perform actions this turn" (Third Tradition:
                // Progeny), as a recruited ally.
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
            // Frenzy: the chosen vampire this round, unless frenzy cards do
            // not affect it (Tranquility Shield); the round's press either
            // way.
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
            // Played after this round's normal pair: its strike this round
            // too.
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
            // The latest override applies (a red reading, rules-qa Batch 124).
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
            // Reliquary: Shango Remains, however it enters.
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
            // The entry and the capacity read as it resolves.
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
            // Three copies controlled: every copy in play removed from the
            // game (to their owners'), 3 pool, then the picks.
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
            // The master card in play as its ally (Jake Washington): the
            // card and the minion linked, as a recruited ally's; a unique
            // one another Methuselah has is contested.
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
            // Consume the Dead: removed instead of burned, nothing keyed to
            // a burn firing; a card's printed cost (none, X = 0).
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
            // Conscripted Statue [VIS]: the card in play as its ally, fighting
            // the blocker in the acting minion's stead.
            // The acting minion's other plays of this action, in the ash
            // heap now, moved onto the card; the action card as it ends.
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
            // "Put this card on this vampire" as the combat card resolves
            // (Wall of Filth): the card itself enters play, not the ash heap
            // — one of its name a vampire: the play masked by the mode's
            // own requirement (rules-qa 99.1), a second come by another
            // route to the ash heap;
            // `LastingOnActor`: its effect alone, the card to the ash heap
            // (rules-qa 68.12).
            Effect::PutOnActorNow | Effect::PutOnActorNowStacking | Effect::LastingOnActor => {
                let actor = ctx.actor.expect("a combatant");
                let effect_only = effect == Effect::LastingOnActor;
                // A lasting grant is one ability, however often granted
                // (The Oath's Ⓓ action).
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
                    // Inner Essence: for this combat only.
                    let ends = cards::burns_at_combat_end(ctx.card, ctx.mode);
                    if let (true, Some(c)) = (ends, self.combat.as_mut()) {
                        c.burn_at_end.push(id);
                    }
                    // Into Thin Air: for this action only.
                    let ends = cards::burns_at_action_end(ctx.card, ctx.mode);
                    if let (true, Some(a)) = (ends, self.action.as_mut()) {
                        a.burn_at_end.push(id);
                    }
                }
            }
            // Cleave: the weapon chosen, or this card put on as one; +1
            // damage and burned as the action ends, Living Wood Staff
            // spared; not if out of play by then (LSJ 20100211-2).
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
            // Trap, Conquer the Beast: in play for the combat, 3 counters.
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
            // Morbidity, Vitae Block: "put this card in play" with up to n
            // of the opposing vampire's blood, as much as it has (rules-qa
            // 55.2): until the combat ends, or the vampire recorded.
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
            // Command [DOM]: the card itself on the ally attempting to block,
            // before its attempt fails.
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
            // Disarm: on the opposing vampire as it resolves, the card
            // itself (rules-qa 47.1); "only one" and a burned opponent
            // masked as it is played (`OpponentWithout`, `OpponentPresent`).
            // "Put this card on the acting minion" (Shattered Mirror): the
            // card itself (rules-qa 47.1), "only one" a legal no-op here
            // where the card prints it (its mask); a second Vendetta or Fata
            // Amria goes on too.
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
            // Instead of its burn (`BurnWait`): not burned, nothing keyed
            // to a burn fires (LSJ 20021010).
            // Reform Body: its burn replaced by torpor, the vampire there
            // already staying (LSJ 19970224).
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
            // Crimson Fury [ani]: unsuccessful, as a replaced burn's (rules-qa
            // 121.20); the diablerist's blood an effect, none burns nothing.
            Effect::CancelDiablerie { diablerist_burns } => {
                let diablerist = self.burning_diablerist();
                if self.save_burning().is_some() {
                    if let Some(d) = diablerist {
                        self.state.burn_blood(d, diablerist_burns);
                    }
                }
            }
            // Crimson Fury [ANI]: the diablerist burned now; the diablerie
            // goes on, its victim burned once (LSJ 20011008).
            Effect::BurnDiablerist => {
                // Asked of its controller like any burn (rules-qa 122.1).
                if let Some(d) = self
                    .burning_diablerist()
                    .filter(|d| self.state.minions[d.index()].present())
                {
                    self.burn_minion(d);
                }
            }
            // Soul Stealing: the burn its requirement found, the latest.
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
            // Dismemberment of Osiris: any Methuselah's, the clan read now.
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
                // The title it had: claimed, read after its sect change.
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
                    // Vlad Tepes: a city in play instead (PIB 20150306).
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
            // Memory's Fading Glimpse: the cards on it burn (SFC 19960919);
            // merged, both cards, the advanced lowest (LSJ 20030422); a
            // created vampire burned (LSJ 20041201-2).
            Effect::UncontrolledToCryptBottom { to_actor } => {
                let (Some((region, _)), Some((i, card))) = (ctx.ash, ctx.commanded[0]) else {
                    return;
                };
                // The named card gone from the region (its prey ousted: the
                // region emptied, rules-qa 124.42), no effect.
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
            // Brainwash: the card named, still on its slot (D1).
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
                // "A vampire can have only one" is a requirement of these
                // modes (`ActorWithout`, `TargetWithout`: Heart of the City,
                // Secure Haven), masked as the card is played (rules-qa
                // 99.1); put on after the play, `PutOnActorOnlyOne` (99.2).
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
            // An action card's steal, on success: nothing if the target left
            // play meanwhile (PIB 20121031: still successful, and paid).
            // Through `take_control`: Sound of a Breaking Oath reads it.
            Effect::StealTargetAlly => {
                if let Target::Minion(m) = ctx.target {
                    if self.state.minions[m.index()].present() {
                        self.take_control(m, s, crate::control::ControlTerm::ForGood);
                    }
                }
            }
            // Still in hand, still allowed and payable: equipped, not an
            // action (LSJ 20080815).
            Effect::EquipNamed => {
                let Some((card, mode)) = ctx.named else {
                    unreachable!("an equip without its named card");
                };
                let m = equip_bearer(ctx);
                // The card's mode's terms, its ability's (Pier 13), or its
                // vampire's ability's (Fatima al-Faqadi, White Lily: no
                // library card).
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
                let ok = self.state.minions[m.index()].present()
                    && self
                        .equippable_from_hand(s, m, filter, blood_share)
                        .contains(&(card, mode));
                let share = ctx.x.min(self.blood_share_max(s, m, card));
                let ok = ok && share >= self.blood_share_min(s, m, card);
                if ok {
                    let hand = &mut self.state.seats[s.index()].hand;
                    let i = hand.iter().position(|&c| c == card).expect("in hand");
                    let (_, copy) = hand.take(i);
                    let (mut pool, mut blood) = (
                        cards::pool_cost(&self.state, s, card, Target::Minion(m)),
                        cards::blood_cost(&self.state, card, 0),
                    );
                    // Baldesar: 1 off, announced with the card.
                    if self.reducer_off(ctx, &mut pool, &mut blood) {
                        self.spend_reducer(ctx);
                    }
                    named_card_off(ctx, &mut pool, &mut blood);
                    let (pool, blood) = self.pay_named_discounts(ctx, pool, blood);
                    let share = share.min(pool.max(0) as u8);
                    self.state.seats[s.index()].lose_pool(pool - share as i32);
                    self.state.lose_blood(m, blood + share);
                    let play = PlayCtx {
                        copy: crate::copies::Untracked(copy),
                        ..PlayCtx::new(s, card, mode, Some(m), Target::Minion(m), 0)
                    };
                    // Paid down to 0 pool: ousted by the caller
                    // (`resolve_play`; `resolve_ability_now` for an ability).
                    let id = self.equip_from_hand(s, m, play);
                    self.ask_x_convictions(s, m, id);
                    // Equipped by an equip action (Anonymous Freight): its
                    // own terms hold, of that action (Baseball Bat).
                    // (An ability's index is no mode: Pier 13's equip mode
                    // is not the one equipping here.)
                    let as_action = cards::lookup(ctx.card).is_some_and(|d| {
                        d.modes.get(ctx.mode as usize).is_some_and(|md| {
                            md.effects.contains(&Effect::EquipNamed)
                                && md
                                    .effects
                                    .iter()
                                    .any(|e| matches!(e, Effect::DeclareAction(_)))
                        })
                    });
                    let terms = cards::lookup(card).filter(|_| as_action);
                    if as_action {
                        self.state.equipped_named = Some((card, mode));
                    } else {
                        // An equip from hand outside an action: Synner-G's
                        // and Vulture's (PIB 20150105-2), till the phase ends.
                        self.state.equipped_off_action.0.push((m, card));
                    }
                    if terms.is_some_and(|d| d.delayed_replacement == Some(Until::EndOfAction)) {
                        self.state.seats[s.index()].held[Release::EndOfAction] += 1;
                    } else {
                        self.replace(s, 1, None);
                    }
                }
            }
            // Blood of the Cobra [QUI]: named strike played by Cobra, not in
            // the normal way (no as-played cancel window; owner, rules-qa
            // 131.5).
            Effect::PlayStrikeFromHandAsRanged(d) => {
                let Some((card, mode)) = ctx.named else {
                    unreachable!("a ranged strike without its named card");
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
            // Summon Spirit Beast: put in play, not employed (LSJ 20100204):
            // no requirement, the inferior version.
            Effect::AshRetainersOnActor { next_own_phase } => {
                let Some(m) = ctx
                    .actor
                    .filter(|m| self.state.minions[m.index()].present())
                else {
                    return;
                };
                // "This minion phase", or "your next": past this one if it
                // is the player's own.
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
            // The named retainer from hand, if still there and affordable:
            // its cost paid, requirements as normal, not an action (Pack
            // Alpha [ani]); a card played from hand is replaced.
            Effect::EmployNamed => {
                let (Some((card, mode)), Some(m)) = (ctx.named, ctx.actor) else {
                    unreachable!("an employ without its named card");
                };
                // The card's mode's terms, or its ability's (Nosferatu
                // Bestial's unlock-phase employ).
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
                    // What the card costs this minion more, played by
                    // another card too (Darlene Killian, rules-qa 113.13).
                    let blood = blood + self.card_surcharge(m, card, mode, 0);
                    self.hire_paid(s, m, (card, mode), pool, blood);
                    self.replace(s, 1, None);
                    // Paid down to 0 on one's own turn (Piper): ousted, the
                    // turn passed with it; out of turn, the caller ousts
                    // them and the turn goes on (`resolve_play`;
                    // `resolve_ability_now` for an ability).
                    if pool > 0 && self.state.seats[s.index()].pool == 0 && s == self.state.active {
                        self.oust_and_pass(s);
                    }
                }
            }
            // A steal (Reformation) or a move (Clockwerx): no requirement
            // checked (spec §3.7.3.2).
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
            // Darkness Within: the card itself in play, the blood moving to
            // it each round (`CombatCtx::drains`).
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
            // Its own too: one on an ally of the player's must move (LSJ
            // 20080803-2), one on a vampire of theirs may stay.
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
            // The source still holding that vampire (D1); none left on it,
            // nothing.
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
                // The Great Beast's copy is clanless as it is.
                let clan = self.state.minions[a.index()].clan();
                let sect = self.state.sect_of(a).expect("a vampire");
                let m = MinionId(self.state.minions.len() as u32);
                self.state.minions.push(crate::state::Minion {
                    locked: true,
                    copy_of: Some((cap, levels)),
                    // A copy's copy joins the original's set (LSJ 20050117).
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
            // Slave Auction: the Methuselahs not ousted, as it resolves.
            Effect::EnterWithCountersPerMethuselah => {
                let id = in_play.expect("counters on a card that entered play");
                self.state.cards[id.index()].counters = self.state.living().min(255) as u8;
            }
            // Sermon of Caine: its vampire still ready as it resolves.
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
            // Secret Horde: 2X; none, it burns at once (LSJ 20070308).
            Effect::EnterWithCountersPerX { per, plus } => {
                let id = in_play.expect("counters on a card that entered play");
                let n = per * ctx.x + plus;
                self.state.cards[id.index()].counters = n;
                if n == 0 {
                    self.burn_card_in_play(id);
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
                            // Named as the action was announced (D1).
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
            // Searched (Magic of the Smith), the hand as it resolves (LSJ
            // 20091206).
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
            // None to put there, it burns at once ("if it has no cards on
            // it").
            // Persistent Echo: chosen as it resolves, from the hand as
            // announced (PIB 20150428); none left, it stays empty.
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
                // A master (Blessing of the Beast): the hand as it resolves,
                // before its replacement (PIB 20150428).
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
                // "If this location has no counters, burn it."
                if n == 0 {
                    self.burn_card_in_play(id);
                }
            }
            Effect::MoveBloodTargetToPoolX => {
                let t = ctx.target.minion();
                let moved = ctx.x.min(self.state.minions[t.index()].blood);
                self.state.lose_blood(t, moved);
                self.state.gain_pool(s, moved as i32);
            }
            Effect::Layer(modifier) => {
                // A placement that left nothing in play holds no layer:
                // Pressing Flesh's Reanimated Corpse, raised at X 0, is
                // removed as it enters (LSJ 20071015). A trophy has no effect
                // until moved to a vampire (rulebook "Trophy"): its layers
                // come with the award.
                let Some(source) = *in_play else {
                    return;
                };
                if cards::is_trophy(ctx.card) && self.state.cards[source.index()].host.is_none() {
                    return;
                }
                self.state.layers.push(Layer {
                    scope: Scope::InPlay,
                    modifier,
                    source,
                });
            }
            // Kaymakli Nightmares: each Methuselah's crypt cards in the
            // uncontrolled region back to the crypt, their blood to the pool,
            // the cards on them burned; a created vampire burned instead (LSJ
            // 20041201-2), not counted; the crypt shuffled, as many drawn
            // out.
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
            // The tops revealed, not moved; a crypt emptied since shows
            // nothing.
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
            // Little Mountain Cemetery: "younger" read against the actor's
            // capacity in play, the slot's printed one (rules-qa 60.18).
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
            // All at once, then replaced unseen (Revelations' LSJ 20100119).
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
                // Sleight of Hand [CHI]: one of them onto its vampire, the
                // pick at resolution (a revealed result, D1).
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
            // Each still a legal target; one is enough for the action
            // (Lord of Serenity's ANK 20210124).
            // Shadow of Taint: the destination chosen as played, re-checked
            // (D1); the card keeps its controller, mode and counters.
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
            // After the card itself is placed (its id the link).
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
            // Off Kilter: the Edge gotten anew (its riders fire), or traded.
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
            // Each target still in torpor rescued, no blood paid (ANK
            // 20181017); one gone, the other still is (D1).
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
            // Its copy checked as the action succeeded (`succeed`).
            // "If possible": no copy, nothing (Precision).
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
            // Still in that ash heap, burned from play: under the actor's
            // controller, its card its owner's, this card on it.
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
            // What the sire has (Third Tradition: Progeny's "1 blood").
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
            // Gone from the ash heap, or moved out and back: nothing (RTR
            // 19980928); a new minion, no NRA carried (LSJ 20010627). From
            // any heap (Resurrection): "since your last turn" the player's
            // (LSJ 20020429), the card its owner's still, controlled by the
            // player.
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
                // A retainer the actor cannot have stays (The Wildebeest).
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
            // Any ash heap, not burned from play only; the vampire's owner
            // kept (its ash heap's Methuselah); what the actor has left at
            // resolution moves (LSJ 20100216).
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
            // Gramle: none found, nothing moves; the library or crypt
            // shuffled by the search.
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
            // Inquisition: each pick still qualifying (D13).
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
            // A pick no longer qualifying (no longer younger, gone) is
            // spared (rules-digest D13).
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
                // The capacity points bought as announced (X less the picks'
                // share), read against the capacities now (D13).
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
            // "Each other Methuselah can draw 2 cards. You draw 5": queued
            // behind their choices (the printed order).
            Effect::DrawAfterOthers { n, may_top } => {
                self.interrupts.push(Interrupt::DrawRise {
                    seat: s,
                    left: n,
                    may_top,
                });
            }
            // Third Tradition: Progeny: up to n of the acting vampire's
            // blood to the new vampire, decided now (PIB 20150418).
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
            // Still there, burned from play (rules-qa default readings: chosen
            // as played): a new minion, contesting as any entering vampire.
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
            // Any vampire card of the heap, burned from play or not; what was
            // on it before is gone (LSJ 20040726).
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
            // Redeem the Lost Soul: the vampire still in the ash heap.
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
            // "Steal 1 blood or life from a minion" (Tier of Souls): an ally
            // left with no life is burned; blood the acting vampire cannot
            // hold goes to the bank.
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
            // A hunt for the card's printed capacity or starting life, hunt
            // bonuses included (Psychophagia's reading, rules-qa 59.1).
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
            // A yield burns the copy (rulebook "Contested Cards"); alone, the
            // player's copy turns face up at once, unlocked (Clio's Kiss
            // [TEM]: its text).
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
            // As much as the library holds (LSJ 20060620), then as many
            // cards as asked, or the hand holds, to its top.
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
            // The ally named as the card was played, if still in that ash
            // heap (else no effect); the acting vampire gains the blood (a
            // hunt: successful, at capacity too, rules-qa 89.26), a hunt
            // bonus more from the bank (The Hungry Coyote; owner,
            // 2026-10-08: rules-qa 53.8).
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
                            // Not a hunt: no "successfully hunts" (89.26).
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
            // Putrescent Sustenance: the named ash heap ally out of the game,
            // life to the zombie ally chosen.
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
            // "Gains enough blood to reach full capacity" (Giant's Blood).
            Effect::BloodToTargetFull => {
                let t = ctx.target.minion();
                if let Some(cap) = self.state.capacity_of(t) {
                    let b = self.state.minions[t.index()].blood.max(cap);
                    self.state.set_blood(t, b);
                }
            }
            // "Move up to 3 blood from a ready vampire you control to a
            // younger vampire of the same clan in your uncontrolled region"
            // (Grooming the Protégé): X named at play, what the vampire has.
            Effect::MoveBloodXToUncontrolledTarget => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("a move without an uncontrolled target");
                };
                let a = ctx.actor.expect("the vampire moving the blood");
                let n = ctx.x.min(self.state.minions[a.index()].blood);
                self.state.lose_blood(a, n);
                self.state.add_uncontrolled_blood(s, i as usize, n);
            }
            // Its control changes; one on a minion moves onto a minion of
            // the player's, their choice, or is burned if none can hold it
            // (RTR 19960112, rules-qa 88.9).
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
            // The others first, clockwise, the player last; the last pick
            // reveals.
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
            // The other Methuselah chosen as played; ousted by then,
            // nothing.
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
            // Each Methuselah, the player first, discards n of their choice,
            // drawn back up once theirs are made.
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
            // Malkavian Time Auction: from the player's left, the player
            // never bidding (LSJ 20030604).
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
            // The player opens the bidding (LSJ 19990104).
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
            // The others' picks first, clockwise; then a guess for each, the
            // last revealing all.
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
            // One's own location: no change of control (New Management;
            // LSJ 20080803-2).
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
            // Zoning Board: the location's controller as it moves.
            Effect::TargetCardToOwnersLibraryForCost => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].present() {
                        let controller = self.state.card_controller(c);
                        let x = match LIBRARY[self.state.cards[c.index()].card as usize].pool_cost {
                            crate::library::Cost::Fixed(k) => k,
                            crate::library::Cost::None | crate::library::Cost::X => 0,
                        };
                        self.shuffle_into_library(c);
                        self.state.gain_pool(controller, x as i32);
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
            // Read before the card burns (Rewilding: "burn a location and
            // burn 2 pool from its controller").
            Effect::ActingControllerBurnsPool(n) => {
                if let Some(a) = self.action.as_ref() {
                    let mut loss = vec![0; self.state.seats.len()];
                    loss[a.seat.index()] = n as i32;
                    self.burn_pool_batch(&loss);
                }
            }
            // An ally its life, burned at none (rules-qa 73.5: Voice of
            // Madness [DEM]).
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
            // Vaticination: every hand looked at, then one card discarded
            // from among them, its owner replacing it unseen (PIB 20121031).
            // Border Skirmish: each other Methuselah, at random, replaced.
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
            // Rutor's Hand: the damage, or [THA] 3 blood instead if the
            // vampire has them (its controller's choice).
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
            // An action card's own conditional stealth, read live
            // (`ActionCtx::stealth`): nothing to push.
            Effect::If {
                then: Effect::AddStealth(_),
                ..
            } => {}
            // A bonus whose condition is read live for the rest of the
            // action.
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
                    // A conditional reduction (Nest of Eagles), never limited.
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
            // A wake in an action card's as-played window, its action not
            // declared yet (rules-qa 96.4).
            Effect::Wake if self.action.is_none() => {
                self.state.pre_woken.push(ctx.actor.expect("waking minion"));
            }
            // Its target alike (Shadow Sentinel [OBL], Fillip).
            Effect::WakeTarget if self.action.is_none() => {
                self.state.pre_woken.push(ctx.target.minion());
            }
            e => match e.family() {
                Family::Shared => self.apply_shared_effect(e, ctx, By::Play(*in_play)),
                Family::Action => self.apply_action_effect(e, ctx),
                Family::Combat => self.apply_combat_effect(e, ctx),
                // A mode shared between a bleed and the polling step
                // (Protected District) carries both effects; the one
                // without a context does nothing.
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

    /// Card `id`'s sect override on `m` is the latest, after the Writs on
    /// it arrived unlisted (`GameState::considered_sect`); listed only
    /// beside a Writ.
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
        // No Writ: `deranged` alone says it (the fuzz goldens' hashes).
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

    /// Clan override `clan` from card `id` arrives on `m`, the latest
    /// governing (LSJ 20021209, adv. §5.9.2): pushed by a clan-only override
    /// (`always`, Clan Impersonation), and by Derange or Feral Spirit beside
    /// one; with none, `deranged` alone says it (the fuzz goldens' hashes).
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

    /// `m` joins `sect` (Out of the Frying Pan, Ravnos Acceptance).
    pub(crate) fn become_sect(&mut self, m: MinionId, sect: crate::crypt::Sect) {
        if sect == crate::crypt::Sect::Anarch {
            self.make_anarch(m);
        } else {
            self.state.minions[m.index()].sect_override = Some(sect);
        }
    }

    /// `m` is no longer Red List: made, printed or by a card, the cards on
    /// it making it so burned ("burn this card if the minion is no longer
    /// Red List": Trumped-Up Charges; Priority Shift).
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

    /// The card in play `id` becomes a vampire of `s` (Childe of the
    /// Revolution, Trophy: Progeny): its body, no blood yet, its entry told.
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

    /// One effect resolved the same from a play and from an in-play ability
    /// (`Family::Shared`): `ctx` is the play's or the ability's, whose actor
    /// is its host (or the user's combatant).
    pub(crate) fn apply_shared_effect(&mut self, effect: Effect, ctx: &PlayCtx, by: By) {
        match effect {
            // Mind Numb's action, Mummy's Tongue's burn.
            Effect::Stun => {
                let t = ctx.target.minion();
                let v = &mut self.state.minions[t.index()];
                v.locked = true;
                v.skip_unlock = true;
            }
            Effect::GainEdgeAsPlayed => self.gain_edge(ctx.seat),
            // An employ action's card, or Trophy: Retainers' unlock-phase
            // employ by its vampire (no action).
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
            // The Oath: from "this vampire", its play's or its action's.
            Effect::OathCounterOnTarget => {
                let (giver, t) = (ctx.actor.expect("the Oath's vampire"), ctx.target.minion());
                if self.state.minions[t.index()].present() {
                    self.state.minions[t.index()].add_oath(giver);
                }
            }
            // Brujah Frenzy: the window of the reactions to a minion about
            // to enter combat with the acting one first (Obedience: LSJ
            // 20090531), the chosen locked as the combat begins.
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
            // Szlachta Assistant's ability, Forger's Hammer [POT]'s play.
            Effect::ReduceActionCost(n) => {
                self.action.as_mut().expect("action context").cost_reduction += n;
            }
            // Khazar's Diary's action too: the target still in play.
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
            // Celestial Harmony: each shown Methuselah keeps one hidden; a
            // hand of one shows nothing.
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
            // Put, not equipped (Sleight of Hand's path); one the actor
            // cannot hold burned to its owner's ash heap (TOM 19950407).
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
            // "The target Methuselah" of a successful bleed: its target as it
            // resolved, redirected or not (Patterns in the Chaos, Courier).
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
            // Mandatory, none pushed when no top card matches.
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
            // As much as the library holds (LSJ 20060620).
            Effect::DrawThenDiscardDown(n) => {
                for _ in 0..n {
                    let seat = &mut self.state.seats[ctx.seat.index()];
                    if let Some((c, copy)) = seat.library.take_top() {
                        seat.hand.put(c, copy);
                        self.offer_redraw(ctx.seat, c);
                    }
                }
            }
            // Sabbat Inquisitor: seen by the user, burned only if a vampire
            // (not an imbued) with the Discipline at either level.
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
            // The vampires named as played, each still there and still
            // eligible; a slot taken shifts the later ones down.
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
            // For good: the cards on it go with it; its ash heap stays its
            // owner's; a title it carries may now be contested
            // (Graverobbing, Form of Corruption).
            Effect::StealTargetVampire => {
                let (t, s) = (ctx.target.minion(), ctx.seat);
                if self.state.minions[t.index()].present() {
                    self.take_control(t, s, crate::control::ControlTerm::ForGood);
                }
            }
            // Removed from the game, not burned; its controller gains pool
            // equal to its capacity, an ally its printed cost (Golconda:
            // Inner Peace, Khobar Towers).
            // Chair of Hades: not burned, no burn rider.
            Effect::RemoveTargetFromGame => match ctx.target {
                Target::Minion(t) if self.state.minions[t.index()].present() => {
                    self.remove_from_game(t)
                }
                Target::Card(c) if self.state.cards[c.index()].present() => {
                    self.remove_card_in_play(c)
                }
                _ => {}
            },
            // Edged Illusion [CHI]: "each ready minion" a target (LSJ
            // 20071024), one it cannot target spared (RTR 20080808), all
            // at once (LSJ 20050805).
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
            // The allies as it resolves (rules-qa 121.116's reading).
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
            // Enticement: the Edge gone, no pool burned, the bleed bar
            // still applies (LSJ 20100527).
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
                    // An X-cost ally: the X set when it was recruited (ANK
                    // 20170716).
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
            // A card action's own gain (Rapid Healing [FOR]); a bleed's is
            // the bleed's (Keystone Kine).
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
                    // Chosen by a Gehenna event (The New Inquisition),
                    // Karen takes none (LSJ 20081120-2).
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
                    // An ally's own damage: its victim's immunity (Carolina
                    // Vález, "immune to damage from allies").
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
            // Jar of Skin Eaters: no prevention outside combat.
            Effect::AggravatedDamageTarget(n) => {
                if let Target::Minion(t) = ctx.target {
                    if self.state.minions[t.index()].present() {
                        self.damage_out_of_combat(t, n, true);
                    }
                }
            }
            // Mehemet: the vampire, 0 blood fine (LSJ 20010816).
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
            // Tara: read before the card burns.
            Effect::TargetCardHostGainsCostAsBlood { no_cost } => {
                if let Target::Card(c) = ctx.target {
                    let card = &self.state.cards[c.index()];
                    if let Some(h) = card
                        .host
                        .filter(|h| card.present() && self.state.minions[h.index()].present())
                    {
                        let lib = &LIBRARY[card.card as usize];
                        let x = match (lib.pool_cost, lib.blood_cost) {
                            (crate::library::Cost::Fixed(p), _) if p > 0 => p,
                            (_, crate::library::Cost::Fixed(b)) if b > 0 => b,
                            _ => no_cost,
                        };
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
            // Revelation of the Sire: the acting vampire's clan as it
            // resolves, held by the card put on the target.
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
                    // The card put on it holds the change (rules-qa 104.3).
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
            // Ritual of the Bitter Rose: the actor's opposing combatant's
            // blood as it burned, else the diablerized victim's.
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
            // The target of a master card (Life in the City) or the
            // vampire in the uncontrolled region an action card chose
            // (Govern the Unaligned [DOM]); re-checked at resolution.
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
            // "They cannot enter (or be involved in) combat, perform
            // actions, or block this turn" (Heaven's Gate; ANK 20220429).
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
            // "Move a counter from your pool to …" (Paul "Sixofswords29"
            // Moreton): the counter moved, the pool's last ousting.
            Effect::PoolToUncontrolledTarget(n) => {
                let Target::Uncontrolled(i) = ctx.target else {
                    unreachable!("pool to the uncontrolled region without a slot");
                };
                self.state.add_uncontrolled_blood(ctx.seat, i as usize, n);
                self.state.seats[ctx.seat.index()].lose_pool(n as i32);
                self.note_pool_burned(ctx.seat);
                self.oust_if_out(ctx.seat);
            }
            // "Add 3 blood or life to a minion, not to exceed their starting
            // life" (Touch of Valeren [ACTION]); "add enough life to …
            // reach their starting life" (Mobile HQ): up to it, no further.
            Effect::BloodToTargetToStart(n) => {
                if let Target::Minion(t) = ctx.target {
                    let v = &self.state.minions[t.index()];
                    if v.present() {
                        // Renewed Vigor's "enough … to reach" passes u8::MAX.
                        let b = self.state.cap_starting(t, v.blood.saturating_add(n));
                        self.state.set_blood(t, b);
                    }
                }
            }
            // "This vampire gains n blood": the minion playing the card
            // (Restoration); an ability's actor is its host, not the acting
            // minion it helps.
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
            // Loki's Gift [PRO]: "burn 1 blood from any vampire".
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
                    // Not burned (Byzar, Charigger): no equipment, no blood
                    // (LSJ 20100423).
                    let then = crate::control::BurnThen::Sacrifice {
                        taker: actor,
                        seat: ctx.seat,
                    };
                    if v.in_play && v.in_torpor && !self.ask_burn(t, then) {
                        self.sacrifice(ctx.seat, actor, t);
                    }
                }
            }
            // Quincy: kept through torpor and control changes, the two
            // actions in two different turns (ANK 20170202).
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
            // Vulnerability: the vampire still in play (re-checked).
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
            // After resolution, the acting vampire still ready.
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
            // The World's a Canvas [dom]: slot named at declaration (D1;
            // rules-qa 130.1).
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
            // The target card, if still in play (Pack Alpha [ANI]: the
            // animal retainer burned; War Ghoul's location).
            Effect::BurnTargetCard => {
                if let Target::Card(c) = ctx.target {
                    if self.state.cards[c.index()].in_play {
                        self.burn_location_by(c, ctx.seat);
                    }
                }
            }
            // Renewed Vigor [obe]: a vampire out of torpor (the card action
            // re-checked its target).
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
            // The Portrait: the card stays on top; a bleed after one
            // already this turn is lost, the unlock kept (LSJ 20021118); a
            // cardless bleed (LSJ 20020221), the bonus the Portrait-taker's
            // on it only (LSJ 20030922).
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
            // The target's filter decides whether it must be ready: an
            // action card's is re-checked as it succeeds (Hive Mind's), an
            // ability's met as it is used (Zizi and Metro Underground
            // unlock a locked vampire, ready or not).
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
            // In an action or out of one (Piper's Anarch in the master
            // phase, Daria's lock).
            Effect::LockActor => {
                self.state.minions[ctx.actor.expect("actor").index()].locked = true;
            }
            // Hive Mind [san]: the acting Blood Brother, at its action's
            // resolution; during an action, the action's own rule ("does
            // not unlock", Daring the Dawn) applies (Kalinda's unlock).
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
            // Mariel, Lady Thunder: queued for after the combat ends, a
            // combatant's Dam the Heart's River counted now.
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
            // A played combat card ending the combat before range (Alpha
            // Glint [ANI][FOR]).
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
            // "Your prey burns n pool" (Predator's Transformation [ABO]);
            // "burn 1 pool from your prey" (Privileged Position).
            // Read after its cost is paid.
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
            // Redistribution: the acting vampire's circle; Jerry: his
            // circle's blood moved among his Methuselah's.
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
            // Rave: from the acting minion to the player's other ready
            // vampires (rules-qa 68.10's moves).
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
            // On the card that entered play, or on the ability's (Shilmulo
            // Tarot, on equip and in its unlock ability).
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

    /// `t` out of torpor by `ctx`'s card (`played`, not an ability): a
    /// rescue by its acting vampire where the mode is one (owner, rules-qa
    /// 124.204), else a move.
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
