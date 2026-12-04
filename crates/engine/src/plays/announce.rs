//! Play announcement, play terms, cost reductions, and the as-played cancel
//! stack.

use super::*;

impl Engine {
    /// X for terms the game determines, no decision: the state's
    /// (`cards::terms_x`), or the copies of the card already played in the
    /// combat, canceled ones too (Groaning Corpse).
    pub(crate) fn terms_x(&self, seat: SeatId, card: u16, mode: &cards::ModeDef) -> Option<u8> {
        match mode.terms {
            Some(Terms::NamePlayedThisCombat) => Some(self.combat.as_ref().map_or(0, |c| {
                let name = LIBRARY[card as usize].name;
                c.played_cards
                    .iter()
                    .filter(|&&(_, k, _)| LIBRARY[k as usize].name == name)
                    .count() as u8
            })),
            _ => cards::terms_x(&self.state, seat, card, mode),
        }
    }

    /// The play limits `card` played counts for, even if canceled: "only
    /// one … in a game" (an event once each game, rulebook "Event Cards"),
    /// "… by each Methuselah", "… each turn", "… during your last turn".
    /// Charming Lobby's named card counts too (rules-qa 116.24).
    pub(crate) fn note_play_limits(&mut self, seat: SeatId, card: u16, mode: u8) {
        let requires = cards::lookup(card).expect("definition").modes[mode as usize].requires;
        if (requires.contains(&Requirement::NotPlayedThisGame)
            || LIBRARY[card as usize].types.contains(&CardType::Event))
            && !self.state.once_played.contains(&card)
        {
            self.state.once_played.push(card);
        }
        if requires.contains(&Requirement::NotPlayedThisGameBySeat)
            && !self.state.once_played_by.contains(&(seat, card))
        {
            self.state.once_played_by.push((seat, card));
        }
        if requires.contains(&Requirement::NotPlayedThisTurn)
            && !self.state.turn_played.contains(&card)
        {
            self.state.turn_played.push(card);
        }
        if requires.contains(&Requirement::NotPlayedByYouLastTurn) {
            let turn = self.state.turn;
            self.state.seats[seat.index()]
                .played_at
                .0
                .push((card, turn));
        }
    }

    /// Announce a play (rulebook "Playing Cards"): the card paying a
    /// missing Discipline (its player's pick among several), out-of-turn
    /// accounting charged even if canceled, terms, then the as-played
    /// window; the flow returns to `resume` once it settles.
    pub(crate) fn announce_play(
        &mut self,
        s: SeatId,
        hand: u8,
        mode: u8,
        actor: Option<MinionId>,
        target: Target,
        resume: Flow,
    ) {
        let (card, from) = self.virtual_hand(s)[hand as usize];
        // Shadow Court Satyr's use plays no card (advanced rules §1.8):
        // nothing counts it as played.
        let stored_use = self.stored_use(from);
        if let (true, Some(m)) = (stored_use, actor) {
            self.state.stored_use = crate::state::SparseOption(Some((m, card)));
        }
        // "Each time a card is played this combat, reset the number of
        // counters on this card to 3" (Trap, Conquer the Beast).
        if let Some(c) = self.combat.as_ref().filter(|_| !stored_use) {
            for &(id, _) in &c.traps {
                if self.state.cards[id.index()].present() {
                    self.state.cards[id.index()].counters = 3;
                }
            }
        }
        let copy = match from {
            None => self.state.seats[s.index()].hand.take(hand as usize).1,
            // Spiritual Guidance's play, from the ash heap.
            Some(crate::state::ASH_PLAY) => {
                let seat = &mut self.state.seats[s.index()];
                let k = seat.ash.iter().position(|&c| c == card).expect("ash card");
                seat.ash_combat_play = false;
                seat.ash.take(k).1
            }
            Some(
                crate::state::ASH_UNLOCK
                | crate::state::ASH_NEXT_ACTION
                | crate::state::ASH_GRANTED,
            ) => {
                let seat = &mut self.state.seats[s.index()];
                let k = seat.ash.iter().position(|&c| c == card).expect("ash card");
                seat.ash.take(k).1
            }
            // Mikael Birkholm's aim, the library shuffled after the search.
            Some(crate::state::LIBRARY_PLAY) => {
                if let Some(c) = self.combat.as_mut() {
                    for side in &mut c.sides {
                        side.library_aim = None;
                    }
                }
                let seat = &mut self.state.seats[s.index()];
                let k = seat
                    .library
                    .iter()
                    .rposition(|&c| c == card)
                    .expect("library card");
                let copy = seat.library.take(k).1;
                self.shuffle_library(s);
                copy
            }
            Some(loc) if crate::state::minion_store_of(loc).is_some() => {
                let m = crate::state::minion_store_of(loc).expect("a minion");
                let stored = &mut self.state.minions[m.index()].stored.0;
                let k = stored.iter().position(|&c| c == card).expect("stored card");
                stored.take(k).1
            }
            Some(loc) if crate::state::others_ash(loc).is_some() => {
                let o = crate::state::others_ash(loc).expect("an ash heap");
                let seat = &mut self.state.seats[o.index()];
                let k = seat.ash.iter().position(|&c| c == card).expect("ash card");
                seat.ash.take(k).1
            }
            Some(loc) if crate::state::mirrored_ash(loc).is_some() => {
                let o = crate::state::mirrored_ash(loc).expect("an ash heap");
                self.state.seats[s.index()].mirror_play.0 = None;
                let seat = &mut self.state.seats[o.index()];
                let k = seat.ash.iter().position(|&c| c == card).expect("ash card");
                seat.ash.take(k).1
            }
            Some(loc) => {
                let stored = &mut self.state.cards[loc.index()].stored;
                let k = stored.iter().position(|&c| c == card).expect("stored card");
                let copy = stored.take(k).1;
                // Gift of Proteus: "burn this card if it has no cards on it";
                // Persistent Echo burned to play its card.
                let gift = store_markers(&self.state, loc).iter().any(|e| {
                    matches!(
                        e,
                        Effect::BearerStore(_)
                            | Effect::VampiresPlayStoredAsIf { .. }
                            | Effect::BearerUsesStoredAsIf { .. }
                    )
                });
                if gift && self.state.cards[loc.index()].stored.is_empty() {
                    self.burn_card_in_play(loc);
                }
                copy
            }
        };
        let mut ctx = PlayCtx {
            from,
            copy: crate::copies::Untracked(copy),
            ..PlayCtx::new(s, card, mode, actor, target, 0)
        };
        if let Some(m) = actor {
            let payers = self.grant_payers(&ctx, m);
            if payers.len() > 1 {
                ctx.paying = true;
                self.park_play_terms(ctx, resume);
                return;
            }
            if let Some(&(source, blood)) = payers.first() {
                self.pay_grant(&mut ctx, m, source, blood);
            }
        }
        self.announce_granted(ctx, resume);
    }

    /// A choice among `ctx`'s announcement terms (`Flow::PlayTerms`): a
    /// nested play's outer as-played window parked as its resume, in
    /// place of `resume`.
    fn park_play_terms(&mut self, ctx: PlayCtx, resume: Flow) {
        let resume = match std::mem::replace(&mut self.flow, Flow::GameOver) {
            outer @ Flow::AsPlayed { .. } => outer,
            _ => resume,
        };
        self.flow = Flow::PlayTerms {
            ctx,
            resume: Box::new(resume),
        };
    }

    /// `park_play_terms` undone: a nested play's outer as-played window
    /// back where the rest of the announcement reads it.
    fn unpark_play_terms(&mut self, resume: Flow) -> Flow {
        if matches!(resume, Flow::AsPlayed { .. }) {
            self.flow = resume;
            Flow::GameOver
        } else {
            resume
        }
    }

    /// Matteus: the blood his title grant adds to `ctx`'s card and whether
    /// the requirements naming its titles are met without it.
    pub(super) fn title_grant(&self, ctx: &PlayCtx) -> Option<(u8, bool)> {
        let st = &self.state;
        let m = ctx.actor?;
        let g = cards::title_grant(st, m, ctx.card)?;
        let names = |r: &Requirement| matches!(r, Requirement::ActorTitleIn(cs) if cs.iter().any(|c| g.classes.contains(c)));
        let mode = &cards::lookup(ctx.card)?.modes[ctx.mode as usize];
        let reqs: Vec<Requirement> = mode
            .requires
            .iter()
            .copied()
            .filter(|r| match r {
                Requirement::AnyOf(alts) => alts.iter().any(|a| a.iter().any(names)),
                r => names(r),
            })
            .collect();
        if reqs.is_empty() {
            return None;
        }
        let met = reqs
            .iter()
            .all(|&r| cards::holds(r, st, ctx.seat, Some(m), None, None, None, None, false));
        Some((g.blood, met))
    }

    /// `announce_paid` past Matteus's title grant: its blood burned as he
    /// plays the card (LSJ 20090722), kept if it is blocked or canceled;
    /// offered when the card does not need it (LSJ 20020223; rules-qa 17.4).
    fn announce_granted(&mut self, mut ctx: PlayCtx, resume: Flow) {
        match self.title_grant(&ctx) {
            Some((blood, false)) => self.state.lose_blood(ctx.actor.expect("granted"), blood),
            Some((blood, true))
                if self.state.minions[ctx.actor.expect("granted").index()].blood >= blood =>
            {
                ctx.titling = true;
                self.park_play_terms(ctx, resume);
                return;
            }
            _ => {}
        }
        self.announce_paid(ctx, resume);
    }

    /// Matteus's grant paid (`ChooseMinion`) or not (`Pass`), then the rest
    /// of the announcement.
    fn title_grant_chosen(&mut self, mut ctx: PlayCtx, resume: Flow, choice: &Choice) {
        ctx.titling = false;
        if let (Choice::ChooseMinion(m), Some((blood, _))) = (choice, self.title_grant(&ctx)) {
            self.state.lose_blood(*m, blood);
        }
        let resume = self.unpark_play_terms(resume);
        self.announce_paid(ctx, resume);
    }

    /// What may pay for `ctx`'s card the Discipline its vampire `m` lacks
    /// (`cards::paid_disciplines`): an Amulet or Phagian only if its blood
    /// leaves the card's own; one of copies alike (two unspent Amulets, two
    /// Familiars with as many counters), the choice between them none.
    fn grant_payers(&self, ctx: &PlayCtx, m: MinionId) -> Vec<(GrantPayer, u8)> {
        let st = &self.state;
        let alike = |p: (GrantPayer, u8)| match p.0 {
            GrantPayer::Card(c) => {
                let c = &st.cards[c.index()];
                (Some((c.card, c.counters)), None, p.1)
            }
            GrantPayer::Printed(v) => (None, Some(v), p.1),
        };
        let mut payers: Vec<(GrantPayer, u8)> = Vec::new();
        for p in cards::paid_disciplines(st, m, ctx.card, ctx.mode as usize) {
            if !payers.iter().any(|&q| alike(q) == alike(p)) {
                payers.push(p);
            }
        }
        let have = self.state.minions[m.index()].blood;
        let cost = cards::blood_cost(&self.state, ctx.card, ctx.x);
        let fits: Vec<(GrantPayer, u8)> = payers
            .iter()
            .copied()
            .filter(|&(_, b)| b.saturating_add(cost) <= have)
            .collect();
        if fits.is_empty() {
            payers
        } else {
            fits
        }
    }

    /// Amulet of Temporal Perception: its blood burned and its turn's use
    /// spent as the card is played, canceled or not; Infernal Familiar:
    /// its counter (LSJ 20000424); Phagian: the card's cost increased, paid
    /// with it (not if canceled).
    fn pay_grant(&mut self, ctx: &mut PlayCtx, m: MinionId, payer: GrantPayer, blood: u8) {
        let source = match payer {
            GrantPayer::Card(c) => c,
            GrantPayer::Printed(_) => {
                ctx.grant_surcharge = blood;
                return;
            }
        };
        self.caused(Cause::Cost(Source::Card(source)), |e| {
            e.state.lose_blood(m, blood);
            let familiar = e.state.layers.iter().any(|l| {
                l.source == source && l.modifier == cards::Modifier::BearerPlaysMissingAsBasic
            });
            let c = &mut e.state.cards[source.index()];
            if familiar {
                c.counters = c.counters.saturating_add(1);
            } else {
                c.spent_turn = e.state.turn;
            }
        });
    }

    /// The payment chosen among several (rules-qa 122.85): the card in
    /// play paying, then the rest of the announcement.
    fn pay_grant_chosen(&mut self, mut ctx: PlayCtx, resume: Flow, choice: &Choice) {
        let chosen = match *choice {
            Choice::ChooseCard(c) => GrantPayer::Card(CardId(c)),
            Choice::ChooseMinion(v) => GrantPayer::Printed(v),
            _ => unreachable!("illegal grant payer choice {choice:?}"),
        };
        let m = ctx.actor.expect("a paying vampire");
        let (source, blood) = self
            .grant_payers(&ctx, m)
            .into_iter()
            .find(|p| p.0 == chosen)
            .expect("an offered payer");
        ctx.paying = false;
        self.pay_grant(&mut ctx, m, source, blood);
        let resume = self.unpark_play_terms(resume);
        self.announce_granted(ctx, resume);
    }

    /// The payers of `ctx`'s missing Discipline: a card's `ChooseCard`, a
    /// vampire's `ChooseMinion`.
    fn grant_payer_request(&self, ctx: &PlayCtx) -> DecisionRequest {
        let m = ctx.actor.expect("a paying vampire");
        let options = self
            .grant_payers(ctx, m)
            .into_iter()
            .map(|(p, _)| match p {
                GrantPayer::Card(c) => Choice::ChooseCard(c.0),
                GrantPayer::Printed(v) => Choice::ChooseMinion(v),
            })
            .collect();
        DecisionRequest::new(ctx.seat, WindowLabel::PlayTerms, options)
    }

    /// `announce_play` past the payment of a missing Discipline.
    fn announce_paid(&mut self, ctx: PlayCtx, resume: Flow) {
        let (s, card, mode, actor, target, from) = (
            ctx.seat, ctx.card, ctx.mode, ctx.actor, ctx.target, ctx.from,
        );
        let copy = *ctx.copy;
        let stored_use = self.stored_use(from);
        let def = cards::lookup(card).expect("played card has a definition");
        // Read before this play is recorded (Groaning Corpse: "already
        // played").
        let terms_x = self.terms_x(s, card, &def.modes[mode as usize]);
        if stored_use {
            let ctx = PlayCtx {
                from,
                copy: crate::copies::Untracked(copy),
                grant_surcharge: ctx.grant_surcharge,
                ..PlayCtx::new(s, card, mode, actor, target, terms_x.unwrap_or(0))
            };
            self.announce_terms(ctx, resume);
            return;
        }
        if let Some(c) = self.combat.as_mut() {
            c.card_played_round = true;
        }
        // Marthe Dizier: played in the normal manner, canceled or not (LSJ
        // 20041119, 19980212).
        if let (Some(c), Some(m)) = (self.combat.as_mut(), actor) {
            if let Some(i) = c.side_of_minion(m) {
                c.played_cards.push((m, card, copy));
                // One aim each strike, canceled or not (LSJ 20100511).
                if LIBRARY[card as usize].labels.contains(&Label::Aim) {
                    c.sides[i].aim_played = true;
                }
            }
        }
        // Shroudsight [NEC]: every card played during the action, canceled
        // ones too (ANK 20190104).
        if let Some(a) = self.action.as_mut() {
            a.played_copies.push((s, card, copy));
            if let Some(m) = actor {
                a.played_by.push((m, card, copy));
            }
        }
        // The Disciplines a minion uses to play cards during an action,
        // canceled ones too (Dabbler; ANK 20220411).
        if let (Some(a), Some(m)) = (self.action.as_mut(), actor) {
            for t in LIBRARY[card as usize].modes[cards::library_mode(card, mode as usize)].tags {
                if cards::is_discipline(t) {
                    a.disciplines_played.push((m, cards::discipline_key(t)));
                }
            }
        }
        self.freeze_auspex_foes();
        self.bar_small_foes_first_round();
        // An action modifier or a reaction, once per minion per action; an
        // inscribed card's use no play of it (ANK 20180627-1).
        let used = from.is_some_and(|f| store_used_free(&self.state, f));
        if let (Some(a), Some(m), None) = (self.action.as_mut(), actor, self.combat.as_ref()) {
            if once_per_action(card) && !used {
                a.played.push((m, LIBRARY[card as usize].name));
            }
            if self.state.played_as(Some(m), card, mode) == Some(CardType::Reaction) {
                a.reactions_by.push((m, card, mode));
            }
        }
        self.record_play_limits(s, card, mode, actor);
        // Out of turn only outside the master phase: Mundane's other mode is
        // a plain master.
        if def.out_of_turn
            && !def.modes[mode as usize]
                .windows
                .contains(&Window::MasterPhase)
        {
            self.state.seats[s.index()].out_of_turn = Some(OutOfTurn { trifle: def.trifle });
        }
        // A reaction card played during an action, canceled or not
        // (Perfectionist; LSJ 20070330).
        if LIBRARY[card as usize].types.contains(&CardType::Reaction) {
            if let Some(a) = self.action.as_mut() {
                a.reaction_played = true;
            }
        }
        let mut ctx = PlayCtx {
            from,
            copy: crate::copies::Untracked(copy),
            grant_surcharge: ctx.grant_surcharge,
            ..PlayCtx::new(s, card, mode, actor, target, 0)
        };
        // Will of the Council: a prince requirement met only by burning it.
        if let Some(will) = actor.and_then(|m| self.will_for_prince(s, m, card, mode)) {
            self.burn_card_in_play(will);
            ctx.as_prince = true;
        }
        if let Some(x) = terms_x {
            ctx.x = x;
        }
        // Cost reductions to announce with the card, if any apply.
        if self.cost_choices(&ctx) {
            let resume = match std::mem::replace(&mut self.flow, Flow::GameOver) {
                outer @ Flow::AsPlayed { .. } => outer,
                _ => resume,
            };
            self.flow = Flow::CostTerms {
                ctx,
                resume: Box::new(resume),
                pending: None,
                then: CostThen::Terms,
            };
            return;
        }
        self.announce_terms(ctx, resume);
    }

    /// `from` is the store of an ally using the card on it (Shadow Court
    /// Satyr), or an Inscription, burned as it is used (LSJ 20031203: "It
    /// is not a card play").
    pub(crate) fn stored_use(&self, from: Option<CardId>) -> bool {
        from.filter(|&loc| !crate::state::virtual_source(loc))
            .and_then(|loc| self.state.cards[loc.index()].body.map(|b| (loc, b)))
            .is_some_and(|(loc, b)| cards::stored_use_source(&self.state, b) == Some(loc))
            || from.is_some_and(|f| store_used_free(&self.state, f))
    }

    /// `from` is a store whose cards are used, never played (Shadow Court
    /// Satyr, Inscription), whether or not its use is still open.
    pub(super) fn used_store(&self, from: Option<CardId>) -> bool {
        from.filter(|&loc| !crate::state::virtual_source(loc))
            .is_some_and(|loc| {
                cards::lookup(self.state.cards[loc.index()].card)
                    .is_some_and(|d| d.modes[0].effects.contains(&Effect::UsesStoredCard))
                    || store_used_free(&self.state, loc)
            })
    }

    /// The card a stored use played back on its store, if the store is
    /// still there; else to its owner's ash heap (Shadow Court Satyr: it
    /// stays on him, never played; Inscription's burned with it).
    pub(super) fn back_to_store(&mut self, ctx: &PlayCtx) {
        self.state.stored_use = crate::state::SparseOption(None);
        let loc = ctx.from.expect("a store");
        if self.state.cards[loc.index()].present() && !store_used_free(&self.state, loc) {
            self.state.cards[loc.index()]
                .stored
                .put(ctx.card, *ctx.copy);
        } else {
            let owner = self.played_card_owner(ctx.seat, ctx.from);
            self.state.seats[owner.index()].to_ash(ctx.card, *ctx.copy);
        }
    }

    /// The card on `m` burned to meet the prince requirement of `card`'s
    /// mode, when nothing else meets it (Will of the Council).
    fn will_for_prince(&self, s: SeatId, m: MinionId, card: u16, mode: u8) -> Option<CardId> {
        let st = &self.state;
        let def = cards::lookup(card)?;
        let modes = &def.modes[mode as usize];
        let needs = modes.requires.iter().find(|r| {
            matches!(r, Requirement::ActorTitleIn(cs) if cs.contains(&cards::TitleClass::Prince))
        })?;
        let met = cards::holds(*needs, st, s, Some(m), None, None, None, None, false)
            || st.printed_mod(
                m,
                cards::Stat::PlaysAsPrince,
                crate::state::PrintedCtx {
                    card: Some((card, mode)),
                    ..Default::default()
                },
            ) > 0;
        if met {
            return None;
        }
        st.prince_by_burn(m)
    }

    /// The rest of a play's announcement: its terms, then its as-played
    /// window.
    fn announce_terms(&mut self, mut ctx: PlayCtx, resume: Flow) {
        // Vidal Jarbeaux: the requirements he meets, spent as the card is
        // played; an alternative to choose asked first.
        if let Some(m) = self.spend_once_keys(&mut ctx) {
            ctx.meeting = Some(m);
            self.park_play_terms(ctx, resume);
            return;
        }
        let def = cards::lookup(ctx.card).expect("played card has a definition");
        let mode = ctx.mode;
        // Command the Legion: X-1 picks, none yet, X is 1.
        if let Some(Terms::XMinionPicks { fewer, .. }) = def.modes[mode as usize].terms {
            ctx.x = fewer;
        }
        match def.modes[mode as usize].terms {
            Some(
                Terms::CopiesControlled
                | Terms::OwnReadyUnlockedOfClan(_)
                | Terms::NamePlayedThisCombat,
            ) => self.open_as_played(ctx, resume),
            Some(_) => self.park_play_terms(ctx, resume),
            None => self.open_as_played(ctx, resume),
        }
    }

    /// The cost reductions that could apply to `ctx`'s card, not yet
    /// picked: the source and what it takes off at most.
    pub(crate) fn cost_sources(&self, ctx: &PlayCtx) -> Vec<(CardId, u8)> {
        let st = &self.state;
        let Some(def) = cards::lookup(ctx.card) else {
            return Vec::new();
        };
        let played_mode = &def.modes[ctx.mode as usize];
        // A card that plays another from hand (Piper, Contraband): the
        // reductions are for the card it names, once named.
        let names = names_another(played_mode);
        let (card, mode) = match (names, ctx.named) {
            (true, None) => return Vec::new(),
            (true, Some((c, m))) => match cards::lookup(c) {
                Some(d) => (c, &d.modes[m as usize]),
                None => return Vec::new(),
            },
            (false, _) => (ctx.card, played_mode),
        };
        let played_mi = match (names, ctx.named) {
            (true, Some((_, m))) => m,
            _ => ctx.mode,
        };
        let action_card = mode
            .effects
            .iter()
            .any(|e| matches!(e, Effect::DeclareAction(_)));
        let equip = mode
            .effects
            .contains(&Effect::DeclareAction(ActionKind::Equip));
        let (blood, pool) = if names {
            (
                cards::blood_cost(st, card, 0),
                ctx.actor
                    .map_or(0, |m| {
                        cards::pool_cost(st, ctx.seat, card, Target::Minion(m))
                    })
                    .max(0) as u8,
            )
        } else {
            (
                cards::blood_cost(st, card, ctx.x),
                cards::pool_cost(st, ctx.seat, card, ctx.target).max(0) as u8,
            )
        };
        let actor = ctx.actor.map(|m| &st.minions[m.index()]);
        let vampire = actor.is_some_and(|v| v.is_vampire());
        let mut out = Vec::new();
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            if !c.present()
                || st.card_controller(id) != ctx.seat
                || ctx.discounts.iter().flatten().any(|(d, _)| *d == id)
            {
                continue;
            }
            let n = match st.cost_source_of(id) {
                Some(cards::CostSource::Line)
                    if !c.locked && action_card && vampire && blood > 0 =>
                {
                    1
                }
                Some(cards::CostSource::Shard)
                    if !c.locked
                        && st.seats[ctx.seat.index()].has_edge
                        && (blood > 0 || pool > 0) =>
                {
                    2
                }
                // Not a political action card's cost (LSJ 20091021).
                Some(cards::CostSource::Carnival(clan))
                    if action_card
                        && actor.is_some_and(|v| v.clan() == Some(clan))
                        && blood > 0
                        && !mode
                            .effects
                            .contains(&Effect::DeclareAction(ActionKind::Political)) =>
                {
                    c.counters.min(blood)
                }
                Some(cards::CostSource::Cache) if !c.locked && equip && (blood > 0 || pool > 0) => {
                    c.counters.min(blood.max(pool))
                }
                Some(cards::CostSource::SunsetStrip)
                    if !c.locked && cards::mortal_hire(card) && (blood > 0 || pool > 0) =>
                {
                    1
                }
                // Pool only (advanced rules §1.7.3): "blood or pool" taken
                // off the pool first, offered with a pool cost.
                Some(cards::CostSource::LockPool(n)) if !c.locked && pool > 0 => n,
                // "Only one Billionaire may be used to reduce the cost".
                Some(cards::CostSource::Billionaire)
                    if pool > 0
                        && c.body.is_some_and(|b| {
                            st.minions[b.index()].ready() && !st.minions[b.index()].locked
                        })
                        && (LIBRARY[card as usize].types.contains(&CardType::Equipment)
                            || LIBRARY[card as usize].labels.contains(&Label::Location))
                        && !ctx.discounts.iter().flatten().any(|(d, _)| {
                            st.cost_source_of(*d) == Some(cards::CostSource::Billionaire)
                        }) =>
                {
                    1
                }
                // Soul of the Earth: any hire of its controller's, its
                // Gargoyle burning it.
                Some(cards::CostSource::HireRequiringClan { clan, n })
                    if c.host.is_some_and(|h| st.minions[h.index()].present())
                        && (LIBRARY[card as usize].types.contains(&CardType::Ally)
                            || LIBRARY[card as usize].types.contains(&CardType::Retainer))
                        && LIBRARY[card as usize].clans.contains(&clan)
                        && (blood > 0 || pool > 0) =>
                {
                    n
                }
                // Focus the Blood: a combat card its host plays.
                Some(cards::CostSource::FocusBlood)
                    if c.host.is_some()
                        && c.host == ctx.actor
                        && blood > 0
                        && LIBRARY[card as usize].types.contains(&CardType::Combat)
                        && mode.windows.iter().all(|w| w.is_combat()) =>
                {
                    1
                }
                // Succulent Vitae: a card its host plays requiring Quietus.
                Some(cards::CostSource::HostBurnedForDiscipline(d))
                    if c.host.is_some()
                        && c.host == ctx.actor
                        && blood > 0
                        && played_disciplines(card, played_mi)
                            .iter()
                            .any(|t| t.eq_ignore_ascii_case(d)) =>
                {
                    1
                }
                // Fatuus Mastery: a card its host plays with Chimerstry, any
                // type (rules-digest D29); Masochism: any card.
                Some(cards::CostSource::HostCounters { discipline })
                    if c.host.is_some()
                        && c.host == ctx.actor
                        && blood > 0
                        && discipline.is_none_or(|d| {
                            played_disciplines(card, played_mi)
                                .iter()
                                .any(|t| t.eq_ignore_ascii_case(d))
                        }) =>
                {
                    c.counters.min(blood)
                }
                // Alan Sovereign (advanced): an equip's pool only.
                Some(cards::CostSource::Investment) if equip && pool > 0 => c.counters.min(pool),
                // Its host's equipment (Trophy: Wealth).
                Some(cards::CostSource::BearerEquip)
                    if equip
                        && c.host.is_some()
                        && c.host == ctx.actor
                        && (blood > 0 || pool > 0) =>
                {
                    c.counters.min(blood.max(pool))
                }
                // An Anarch's equipment (Hackerspace).
                Some(cards::CostSource::Hackerspace)
                    if equip
                        && ctx
                            .actor
                            .is_some_and(|m| st.sect_of(m) == Some(crate::crypt::Sect::Anarch))
                        && (blood > 0 || pool > 0) =>
                {
                    c.counters.min(blood.max(pool))
                }
                _ => 0,
            };
            if n > 0 {
                out.push((id, n));
            }
        }
        out
    }

    /// The vampires whose blood may pay 1 of `ctx`'s card's cost (Regina
    /// Blake): a location, in torpor too (LSJ 20011022), a locquipment as
    /// equipment (LSJ 20080107), one another card puts in play (rules-qa
    /// 41.13).
    pub(crate) fn blood_payers(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let st = &self.state;
        // A card playing another (Piper, Contraband): the one it names.
        let names =
            cards::lookup(ctx.card).is_some_and(|d| names_another(&d.modes[ctx.mode as usize]));
        let (card, mode, target) = match (names, ctx.named) {
            (true, None) => return Vec::new(),
            (true, Some((c, m))) => (c, m, ctx.actor.into()),
            (false, _) => (ctx.card, ctx.mode, ctx.target),
        };
        if ctx.blood_payer.is_some() {
            return Vec::new();
        }
        let costs = cards::pool_cost(st, ctx.seat, card, target) > 0
            || cards::blood_cost(st, card, ctx.x) > 0;
        let pctx = crate::state::PrintedCtx {
            card: Some((card, mode)),
            ..Default::default()
        };
        st.minions_of(ctx.seat)
            .filter(|&m| {
                costs
                    && st.minions[m.index()].blood > 0
                    && st.printed_mod(m, cards::Stat::BloodPaysCost, pctx) > 0
            })
            .collect()
    }

    /// The vampires that may lock to take 1 pool off a location master
    /// card their Methuselah plays (Jack), in torpor too (LSJ 20011022):
    /// none once one is announced.
    pub(crate) fn location_lockers(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let st = &self.state;
        let lib = &LIBRARY[ctx.card as usize];
        if ctx.locker.is_some()
            || !lib.types.contains(&CardType::Master)
            || !lib.labels.contains(&Label::Location)
        {
            return Vec::new();
        }
        let pctx = crate::state::PrintedCtx {
            card: Some((ctx.card, ctx.mode)),
            ..Default::default()
        };
        st.minions_of(ctx.seat)
            .filter(|&m| {
                !st.minions[m.index()].locked
                    && st.printed_mod(m, cards::Stat::LockForLocationDiscount, pctx) > 0
            })
            .collect()
    }

    /// The next requirement of `ctx`'s card that only a vampire meeting them
    /// once each game meets (Vidal Jarbeaux), not met yet for this play: the
    /// vampire and the alternatives it may still spend, in printed order.
    /// The clan, the titles first (each bringing its sect, LSJ 20050128),
    /// the sects and traits, an either/or requirement's, the path, flight.
    /// For a master card, the first ready vampire of the seat meeting them.
    fn once_slot(&self, ctx: &PlayCtx) -> Option<(MinionId, Vec<cards::MetKey>)> {
        let st = &self.state;
        let (s, card, mode, actor) = (ctx.seat, ctx.card, ctx.mode, ctx.actor);
        let m = match actor {
            Some(m) => Some(m).filter(|&m| st.meets_once_at_all(m)),
            None => st
                .minions_of(s)
                .find(|&m| st.minions[m.index()].ready() && st.meets_once_at_all(m)),
        }?;
        let def = cards::lookup(card).expect("played card has a definition");
        let md = &def.modes[mode as usize];
        let clans = LIBRARY[card as usize].clans;
        let natural = |r: Requirement| {
            actor.is_some_and(|m| cards::plays_as_sect_or_title(st, m, r, Some((card, mode))))
                || !actor.is_some_and(|m| cards::title_dormant_as_camarilla(st, m, md, r))
                    && cards::holds(
                        r,
                        st,
                        s,
                        actor,
                        None,
                        self.action.as_ref(),
                        self.combat.as_ref(),
                        self.referendum.as_ref(),
                        md.waives_needed,
                    )
        };
        let ready_of = |f: &dyn Fn(MinionId) -> bool| {
            st.minions_of(s)
                .any(|m| st.minions[m.index()].ready() && f(m))
        };
        let clan_met = clans.is_empty()
            || match actor {
                Some(m) => st.meets_clan(m, clans, false) || st.recruits_as_if(m, card),
                None => ready_of(&|m| st.meets_clan(m, clans, true)),
            };
        let path = LIBRARY[card as usize].path.filter(|p| match actor {
            Some(m) => !st.follows(m, p),
            None => !ready_of(&|m| st.follows(m, p)),
        });
        let flight = actor.is_some()
            && LIBRARY[card as usize].modes[cards::library_mode(card, mode as usize)]
                .tags
                .contains(&"FLIGHT")
            && !st.has_discipline(m, "FLIGHT");
        // Each requirement's alternatives, with the sects a title brings.
        let mut slots: Vec<(Vec<cards::MetKey>, &[crate::crypt::Sect])> = Vec::new();
        if !clan_met {
            slots.push((clans.iter().map(|&c| cards::MetKey::Clan(c)).collect(), &[]));
        }
        let wanted = |r: &&Requirement| !cards::once_keys(**r).is_empty() && !natural(**r);
        let title = |r: &Requirement| matches!(r, Requirement::ActorTitleIn(_));
        for &r in md.requires.iter().filter(wanted).filter(|r| title(r)) {
            slots.push((cards::once_keys(r), &[]));
        }
        for &r in md.requires.iter().filter(wanted).filter(|r| !title(r)) {
            let sects: &[crate::crypt::Sect] = match r {
                Requirement::ActorSectIn(ss) => ss,
                _ => &[],
            };
            slots.push((cards::once_keys(r), sects));
        }
        if actor.is_some() {
            for &r in md.requires {
                let keys = cards::any_of_once_keys(r, natural);
                if !keys.is_empty() {
                    slots.push((keys, &[]));
                }
            }
        }
        if let Some(p) = path {
            slots.push((vec![cards::MetKey::Path(p)], &[]));
        }
        if flight {
            slots.push((vec![cards::MetKey::Flight], &[]));
        }
        let spent = &st.minions[m.index()].met_once.0;
        let mine = ctx.met_from.map_or(&[][..], |k| &spent[k as usize..]);
        let met = || mine.iter().map(|(k, _)| k);
        slots.into_iter().find_map(|(keys, sects)| {
            let brought = met().any(|k| {
                matches!(k, cards::MetKey::Title(c) if c.sect().is_some_and(|x| sects.contains(&x)))
            });
            if brought || keys.iter().any(|k| met().any(|x| x == k)) {
                return None;
            }
            let open: Vec<cards::MetKey> = keys
                .into_iter()
                .filter(|&k| st.once_key(m, &[k]).is_some())
                .collect();
            (!open.is_empty()).then_some((m, open))
        })
    }

    /// Spends, as `ctx`'s card is played (canceled or not, ANK 20200710),
    /// each requirement met once with a single alternative left; the vampire
    /// whose player chooses which alternative it meets when one has several
    /// (owner, 2026-11-12).
    fn spend_once_keys(&mut self, ctx: &mut PlayCtx) -> Option<MinionId> {
        while let Some((m, keys)) = self.once_slot(ctx) {
            if keys.len() > 1 {
                return Some(m);
            }
            self.spend_once_key(ctx, m, keys[0]);
        }
        None
    }

    fn spend_once_key(&mut self, ctx: &mut PlayCtx, m: MinionId, k: cards::MetKey) {
        let spent = &mut self.state.minions[m.index()].met_once.0;
        ctx.met_from.get_or_insert(spent.len() as u16);
        spent.push((k, ctx.card));
    }

    /// The alternatives of the requirement `ctx`'s card has its vampire meet
    /// once, each a `Choice::MeetAs`.
    pub(crate) fn meet_as_request(&self, ctx: &PlayCtx) -> DecisionRequest {
        let (m, keys) = self.once_slot(ctx).expect("a requirement to meet");
        let options = keys
            .into_iter()
            .map(|key| Choice::MeetAs { minion: m, key })
            .collect();
        DecisionRequest::new(ctx.seat, WindowLabel::PlayTerms, options)
    }

    /// The ready, unlocked vampires that may lock to pay the whole pool cost
    /// left of a location their Methuselah plays with their blood (Zelios),
    /// with that much blood (rules-digest D3): none once one is announced.
    pub(crate) fn location_blood_lockers(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let st = &self.state;
        if ctx.blood_locker.is_some()
            || !LIBRARY[ctx.card as usize].labels.contains(&Label::Location)
        {
            return Vec::new();
        }
        let pool = self.play_cost(ctx).0;
        if pool <= 0 {
            return Vec::new();
        }
        let pctx = crate::state::PrintedCtx {
            card: Some((ctx.card, ctx.mode)),
            ..Default::default()
        };
        st.minions_of(ctx.seat)
            .filter(|&m| {
                let v = &st.minions[m.index()];
                v.ready()
                    && !v.locked
                    && v.blood as i32 >= pool
                    && st.printed_mod(m, cards::Stat::LockPaysLocationPoolWithBlood, pctx) > 0
            })
            .collect()
    }

    /// The vampires whose text may buy +1 master phase action with this
    /// out-of-turn master for 1 pool (Synesios), in torpor too: none once
    /// one is announced.
    pub(crate) fn action_buyers(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let st = &self.state;
        let out_of_turn = cards::lookup(ctx.card).is_some_and(|d| {
            d.out_of_turn
                && !d.modes[ctx.mode as usize]
                    .windows
                    .contains(&cards::Window::MasterPhase)
        });
        if ctx.action_buyer.is_some() || !out_of_turn || st.seats[ctx.seat.index()].pool < 1 {
            return Vec::new();
        }
        st.minions_of(ctx.seat)
            .filter(|&m| {
                st.printed_mod(m, cards::Stat::PoolForNextMasterAction, Default::default()) > 0
            })
            .collect()
    }

    /// The ready vampires that may take 1 blood or pool off a card their
    /// Methuselah plays, once each turn (Baldesar Rossellini; Kali, pool
    /// only, with a card in hand to discard): none once one is announced,
    /// nor for a card costing nothing.
    pub(crate) fn seat_reducers(&self, ctx: &PlayCtx) -> Vec<MinionId> {
        let st = &self.state;
        // The card another card names (Contraband's equipment).
        let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
        if ctx.reducer.is_some()
            || (cards::blood_cost(st, card, ctx.x) == 0
                && cards::pool_cost(st, ctx.seat, card, ctx.target) <= 0)
        {
            return Vec::new();
        }
        let pctx = crate::state::PrintedCtx {
            card: Some((card, mode)),
            master_phase_of: (st.in_master_phase.0 > 0).then_some(st.active),
            ..Default::default()
        };
        let pool = cards::pool_cost(st, ctx.seat, card, ctx.target) > 0;
        let hand = !st.seats[ctx.seat.index()].hand.is_empty();
        st.minions_of(ctx.seat)
            .filter(|&m| {
                !st.turn_uses
                    .contains(&crate::state::once_seat_cost_off_key(m))
                    && (st.printed_mod(m, cards::Stat::SeatCostOffOncePerTurn, pctx) > 0
                        || pool
                            && hand
                            && st.printed_mod(m, cards::Stat::SeatPoolOffForRandomDiscard, pctx)
                                > 0)
            })
            .collect()
    }

    /// The reducer takes pool only, for a card discarded at random (Kali).
    fn reducer_discards(&self, ctx: &PlayCtx, b: MinionId) -> bool {
        let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
        let pctx = crate::state::PrintedCtx {
            card: Some((card, mode)),
            ..Default::default()
        };
        self.state
            .printed_mod(b, cards::Stat::SeatPoolOffForRandomDiscard, pctx)
            > 0
    }

    /// The reducer's 1 off `(pool, blood)` — the pool while the card costs
    /// some, Kali's pool only —, if still ready and unspent this turn;
    /// spent with `spend_reducer` as the cost is paid.
    pub(crate) fn reducer_off(&self, ctx: &PlayCtx, pool: &mut i32, blood: &mut u8) -> bool {
        let Some(b) = ctx.reducer else {
            return false;
        };
        let v = &self.state.minions[b.index()];
        if !v.ready()
            || self
                .state
                .turn_uses
                .contains(&crate::state::once_seat_cost_off_key(b))
        {
            return false;
        }
        let discards = self.reducer_discards(ctx, b);
        if discards && self.state.seats[ctx.seat.index()].hand.is_empty() {
            return false;
        }
        if *pool > 0 {
            *pool -= 1;
        } else if *blood > 0 && !discards {
            *blood -= 1;
        } else {
            return false;
        }
        true
    }

    /// The reducer's once each turn spent, its discard made (Kali).
    pub(crate) fn spend_reducer(&mut self, ctx: &PlayCtx) {
        if let Some(b) = ctx.reducer {
            self.state
                .turn_uses
                .push(crate::state::once_seat_cost_off_key(b));
            if self.reducer_discards(ctx, b) {
                self.discard_at_random(ctx.seat, 1);
                self.replace(ctx.seat, 1, None);
            }
        }
    }

    /// Anything to announce with the card: a reduction, a vampire's blood, a
    /// master phase action bought (Synesios).
    pub(crate) fn cost_choices(&self, ctx: &PlayCtx) -> bool {
        !self.cost_sources(ctx).is_empty()
            || !self.blood_payers(ctx).is_empty()
            || self.once_off_available(ctx)
            || !self.location_lockers(ctx).is_empty()
            || !self.action_buyers(ctx).is_empty()
            || !self.seat_reducers(ctx).is_empty()
            || !self.location_blood_lockers(ctx).is_empty()
            || self.toll_choice(ctx)
    }

    /// What reduction `c` could take off `ctx`'s card at most.
    fn cost_source_max(&self, ctx: &PlayCtx, c: CardId) -> u8 {
        self.cost_sources(ctx)
            .iter()
            .find(|(d, _)| *d == c)
            .map_or(0, |&(_, n)| n)
    }

    pub(crate) fn cost_terms_request(
        &self,
        ctx: &PlayCtx,
        pending: Option<CardId>,
    ) -> DecisionRequest {
        let options = match pending {
            // How many counters (Ravnos Carnival, Ravnos Cache).
            Some(c) => (1..=self.cost_source_max(ctx, c))
                .map(Choice::SetX)
                .collect(),
            None => {
                let mut options = Vec::new();
                if self.affordable_with_discounts(ctx) {
                    options.push(Choice::Pass);
                }
                options.extend(
                    self.cost_sources(ctx)
                        .into_iter()
                        .map(|(c, _)| Choice::ResolveRider { card: c.0 }),
                );
                options.extend(self.blood_payers(ctx).into_iter().map(Choice::ChooseMinion));
                // Nergal: his blood off, for this card (rules-qa 60.7).
                if let (true, Some(m)) = (self.once_off_available(ctx), ctx.actor) {
                    options.push(Choice::ResolvePrinted { minion: m });
                }
                // Jack: locked for 1 pool off a location.
                options.extend(
                    self.location_lockers(ctx)
                        .into_iter()
                        .map(|m| Choice::ResolvePrinted { minion: m }),
                );
                // Synesios: 1 pool for a master phase action.
                options.extend(
                    self.action_buyers(ctx)
                        .into_iter()
                        .map(|m| Choice::ResolvePrinted { minion: m }),
                );
                // Baldesar: 1 off, once each turn.
                options.extend(
                    self.seat_reducers(ctx)
                        .into_iter()
                        .map(|m| Choice::ResolvePrinted { minion: m }),
                );
                // Zelios: locked, the pool cost paid in his blood.
                options.extend(
                    self.location_blood_lockers(ctx)
                        .into_iter()
                        .map(|m| Choice::ResolvePrinted { minion: m }),
                );
                // Lord Aaron: the frenzy toll in pool, not blood.
                if self.toll_choice(ctx) {
                    options.push(Choice::BurnPool);
                }
                options
            }
        };
        DecisionRequest::new(ctx.seat, WindowLabel::PlayTerms, options)
    }

    /// Could the card's cost be paid with every reduction it may take
    /// (British Museum's, then those announced: a searched equipment,
    /// rules-qa 38.5)? A pool cost paid down to 0 counts; with
    /// `pool_may_oust`, any pool cost does (Vast Wealth, RTR 19941109).
    /// Equipment searched for only: no surcharge reaches it, unlike
    /// `play_cost`'s.
    pub(crate) fn payable_with_potential(&self, ctx: &PlayCtx, pool_may_oust: bool) -> bool {
        self.payable_adjusted(ctx, 0, pool_may_oust)
    }

    /// `payable_with_potential` with Filchware's Pawn Shop's adjustment
    /// (`ActionCtx::ash_cost_adjust`), taken after the equip discount as
    /// `equip_found_now` pays it.
    pub(super) fn payable_adjusted(&self, ctx: &PlayCtx, ash: i8, pool_may_oust: bool) -> bool {
        let st = &self.state;
        let m = ctx.actor.expect("minion");
        let mut blood = cards::blood_cost(st, ctx.card, ctx.x);
        let mut pool = cards::pool_cost(st, ctx.seat, ctx.card, ctx.target);
        if ctx.half_cost {
            (pool, blood) = (pool / 2, blood / 2);
        }
        st.printed_cost_off(m, ctx.card, ctx.mode)
            .apply(&mut pool, &mut blood);
        let mut either = st.equip_discount(m, ctx.card);
        if ash != 0 {
            reduce(&mut pool, &mut blood, std::mem::take(&mut either));
            match ash {
                k if k > 0 => pool += i32::from(k),
                k => reduce(&mut pool, &mut blood, k.unsigned_abs()),
            }
        }
        let (pool, blood) = self.with_potential(ctx, pool, blood, either);
        let have = (st.seats[ctx.seat.index()].pool, st.minions[m.index()].blood);
        payable((pool, blood), have, pool_may_oust)
    }

    /// `(pool, blood)` less every reduction `ctx`'s card may still take
    /// (`Engine::reduced`), `either` more "blood or pool" besides, with the
    /// payer's surcharge on what is left (Jenna Cross), Regina Blake's
    /// payment off it and Zelios's blood paying the pool: what it costs at
    /// best, as it is offered.
    pub(crate) fn with_potential(
        &self,
        ctx: &PlayCtx,
        pool: i32,
        blood: u8,
        either: u8,
    ) -> (i32, u8) {
        let (more, blood_off, counters) = self.discount_offs(ctx.seat, self.cost_sources(ctx));
        let either = either
            + more
            + u8::from(!self.location_lockers(ctx).is_empty())
            + u8::from(!self.seat_reducers(ctx).is_empty());
        let blood_off = blood_off + u8::from(self.once_off_available(ctx));
        let (mut pool, mut blood, _) = self.reduced(pool, blood, (either, blood_off, &counters));
        if let Some(m) = ctx.actor {
            blood = self.blood_if_any(m, ctx.card, ctx.mode, blood);
        }
        // A vampire's blood paying 1 of what is left (Regina Blake).
        if !self.blood_payers(ctx).is_empty() {
            reduce(&mut pool, &mut blood, 1);
        }
        // Zelios's blood paying the pool.
        if !self.location_blood_lockers(ctx).is_empty() {
            pool = 0;
        }
        (pool, blood)
    }

    /// Record card-level and mode-level play limits (called both by
    /// `announce_paid` and when another card plays a card from hand;
    /// rules-qa 119.2, 127.53).
    pub(super) fn record_play_limits(
        &mut self,
        s: SeatId,
        card: u16,
        mode: u8,
        actor: Option<MinionId>,
    ) {
        self.note_play_limits(s, card, mode);
        let Some(def) = cards::lookup(card) else {
            return;
        };
        if let (Some(limit), Some(m)) = (def.modes[mode as usize].limit, actor) {
            let name = LIBRARY[card as usize].name;
            match limit {
                Limit::PerRound | Limit::NotAfterLastRound => {
                    if let Some(c) = self.combat.as_mut() {
                        c.played_round.push((m, name));
                    }
                }
                Limit::PerCombat | Limit::OnePerCombat => {
                    if let Some(c) = self.combat.as_mut() {
                        c.played_combat.push((m, name));
                    }
                }
                Limit::PerCombatThisMode => {
                    if let Some(c) = self.combat.as_mut() {
                        c.played_combat_modes.push((m, card, mode));
                    }
                }
                Limit::PerAction | Limit::OnePerAction => {
                    if let Some(a) = self.action.as_mut() {
                        a.played.push((m, name));
                    }
                }
                Limit::OnePerActionThisMode => {
                    if let Some(a) = self.action.as_mut() {
                        a.played_modes.push((card, mode));
                    }
                }
                Limit::BetweenUnlockPhases => {
                    self.state.minions[m.index()].played_since_unlock.push(card);
                }
                Limit::PerTurn => self.state.turn_plays.push((m, card)),
                Limit::PerExchange => {
                    if let Some(c) = self.combat.as_mut() {
                        c.played_exchange.push((m, name));
                    }
                }
                Limit::PerPhaseEach
                | Limit::PerPhaseEachTarget
                | Limit::PerReferendum
                | Limit::PerReferendumCard
                | Limit::PerReferendumEachUser
                | Limit::PerReferendumEachSeat
                | Limit::PerActionCard
                | Limit::PerCombatCard
                | Limit::PerRoundCard
                | Limit::PerTurnCard
                | Limit::PerGame
                | Limit::TwicePerCombat => {}
            }
        }
    }

    /// Can the card's cost be paid with the reductions picked so far (an
    /// unaffordable card must announce them: LSJ 20090705)?
    pub(super) fn affordable_with_discounts(&self, ctx: &PlayCtx) -> bool {
        let st = &self.state;
        // Blood of the Cobra [QUI]: reductions are announced for the named
        // strike card, so affordability must check the named strike too
        // (rules-qa 41.13, 119.2).
        if let Some((nc, nm)) = ctx.named {
            if cards::lookup(ctx.card).is_some_and(|d| {
                d.modes[ctx.mode as usize]
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::PlayStrikeFromHandAsRanged(..)))
            }) {
                let inner = PlayCtx {
                    discounts: ctx.discounts,
                    once_off: ctx.once_off,
                    locker: ctx.locker,
                    reducer: ctx.reducer,
                    blood_payer: ctx.blood_payer,
                    blood_locker: ctx.blood_locker,
                    ..PlayCtx::new(
                        ctx.seat,
                        nc,
                        nm,
                        ctx.actor,
                        ctx.chosen_card.map_or(Target::None, Target::Card),
                        0,
                    )
                };
                if !self.affordable_with_discounts(&inner) {
                    return false;
                }
            }
        }
        let (pool, blood) = self.play_cost(ctx);
        // An ally has no blood to pay with, unless playing this card "as a
        // vampire".
        let have_blood = ctx.actor.map_or(u8::MAX, |m| {
            let v = &st.minions[m.index()];
            if v.is_ally()
                && cards::plays_card_as_vampire(st, m, ctx.card, ctx.mode as usize).is_none()
            {
                0
            } else {
                v.blood
            }
        });
        payable(
            (pool, blood),
            (st.seats[ctx.seat.index()].pool, have_blood),
            false,
        )
    }

    /// The pool and blood the card of `ctx` costs as announced so far: the
    /// acting minion's surcharges in, its printed reductions, Charisma's, the
    /// mode's own (Hay Ride) and the reductions announced with the card out,
    /// a maneuver's strike tolls past them (`maneuver_strike_toll`), Lord
    /// Aaron's frenzy toll (`frenzy_toll`).
    /// Not the payment itself: `resolve_play` also adds a master card's
    /// surcharge (Secure Haven) and reads the Shard's and Nergal's reductions
    /// as they stand then.
    pub(super) fn play_cost(&self, ctx: &PlayCtx) -> (i32, u8) {
        let st = &self.state;
        // Inscription's card: paid as it was stored.
        if ctx.from.is_some_and(|f| store_used_free(st, f)) {
            return (0, 0);
        }
        let mut pool = self.played_pool_cost(ctx);
        let mut blood = cards::blood_cost(st, ctx.card, ctx.x).saturating_sub(mode_blood_off(ctx));
        if ctx.half_cost {
            (pool, blood) = (pool / 2, blood / 2);
        }
        let (mut either, blood_off, counters) =
            self.discount_offs(ctx.seat, ctx.discounts.iter().flatten().copied());
        either += u8::from(ctx.locker.is_some()) + u8::from(ctx.reducer.is_some());
        let blood_off = blood_off + u8::from(ctx.once_off);
        if let Some(m) = ctx.actor {
            blood += self.reaction_surcharge(ctx.card, ctx.mode)
                + ctx.grant_surcharge
                + self.discipline_surcharge(m, ctx.card, ctx.mode, ctx.x)
                + self.combat_card_surcharge(m, ctx.card, ctx.mode, ctx.target)
                - self.maneuver_strike_toll(ctx);
            let mode = &cards::lookup(ctx.card).expect("played card").modes[ctx.mode as usize];
            // A card playing another from hand: its reductions are the
            // named card's.
            let names = names_another(mode);
            if !names {
                // The extra on before the reductions off, as paid.
                blood = (blood + self.printed_extra(ctx))
                    .saturating_sub(self.printed_off_play(ctx, &mut pool));
            }
            either += recruit_off(st, (ctx.card, ctx.mode), mode, m);
        }
        let (mut pool, mut blood, _) = self.reduced(pool, blood, (either, blood_off, &counters));
        blood += self.maneuver_strike_toll(ctx);
        if let Some(m) = ctx.actor {
            let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
            blood = self.blood_if_any(m, card, mode, blood);
        }
        // A vampire's blood paying 1 of what is left (Regina Blake).
        if ctx.blood_payer.is_some() {
            reduce(&mut pool, &mut blood, 1);
        }
        if ctx.blood_locker.is_some() {
            pool = 0;
        }
        let toll = self.frenzy_toll(ctx);
        if toll > 0 && self.toll_in_pool(ctx, blood) {
            pool += i32::from(toll);
        } else {
            blood += toll;
        }
        (pool, blood)
    }

    pub(crate) fn cost_terms_apply(
        &mut self,
        mut ctx: PlayCtx,
        resume: Flow,
        pending: Option<CardId>,
        then: CostThen,
        choice: &Choice,
    ) {
        let counter_source = |e: &Engine, c: CardId| {
            matches!(
                e.state.cost_source_of(c),
                Some(
                    cards::CostSource::Carnival(_)
                        | cards::CostSource::Cache
                        | cards::CostSource::Hackerspace
                        | cards::CostSource::BearerEquip
                        | cards::CostSource::Investment
                        | cards::CostSource::HostCounters { .. }
                )
            )
        };
        match (pending, choice) {
            (Some(c), Choice::SetX(n)) => {
                if let Some(slot) = ctx.discounts.iter_mut().find(|d| d.is_none()) {
                    *slot = Some((c, *n));
                }
            }
            (None, Choice::ResolveRider { card }) => {
                let c = CardId(*card);
                if counter_source(self, c) {
                    self.flow = Flow::CostTerms {
                        ctx,
                        resume: Box::new(resume),
                        pending: Some(c),
                        then,
                    };
                    return;
                }
                let n = self.cost_source_max(&ctx, c);
                if let Some(slot) = ctx.discounts.iter_mut().find(|d| d.is_none()) {
                    *slot = Some((c, n));
                }
            }
            (None, Choice::ChooseMinion(m)) => ctx.blood_payer = Some(*m),
            (None, Choice::ResolvePrinted { minion })
                if self.location_lockers(&ctx).contains(minion) =>
            {
                ctx.locker = Some(*minion)
            }
            (None, Choice::ResolvePrinted { minion })
                if self.action_buyers(&ctx).contains(minion) =>
            {
                ctx.action_buyer = Some(*minion)
            }
            // One encoding for Jack's lock, Synesios's purchase, Baldesar's
            // reducer, Zelios's lock and Nergal's once-off, told apart in this
            // order: no vampire prints two.
            (None, Choice::ResolvePrinted { minion })
                if self.seat_reducers(&ctx).contains(minion) =>
            {
                ctx.reducer = Some(*minion)
            }
            (None, Choice::ResolvePrinted { minion })
                if self.location_blood_lockers(&ctx).contains(minion) =>
            {
                ctx.blood_locker = Some(*minion)
            }
            (None, Choice::ResolvePrinted { .. }) => ctx.once_off = true,
            (None, Choice::BurnPool) => ctx.toll_in_pool = true,
            (None, Choice::Pass) => {
                self.cost_terms_done(ctx, resume, then);
                return;
            }
            (p, c) => unreachable!("illegal cost terms choice {c:?} ({p:?})"),
        }
        // More to pick, or done when nothing else applies.
        if !self.cost_choices(&ctx) {
            self.cost_terms_done(ctx, resume, then);
        } else {
            self.flow = Flow::CostTerms {
                ctx,
                resume: Box::new(resume),
                pending: None,
                then,
            };
        }
    }

    /// A named card's cost after the reductions announced with the card
    /// that played it, those taken now: The Line and The Shard locked, the
    /// counters spent for what they cover ("blood or pool" first, then
    /// blood-only, then counters: rules-qa 36.2) — after the paying
    /// minion's printed ones (Kuyén: ANK 20210913).
    pub(crate) fn pay_named_discounts(&mut self, ctx: &PlayCtx, pool: i32, blood: u8) -> (i32, u8) {
        let (mut pool, mut blood) = (pool, blood);
        if let Some(m) = ctx.actor {
            let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
            self.state
                .printed_cost_off(m, card, mode)
                .apply(&mut pool, &mut blood);
        }
        let (either, blood_off, counters) = self.take_discounts(ctx);
        let (p, b, used) = self.reduced(pool, blood, (either, blood_off, &counters));
        (pool, blood) = (p, b);
        self.spend_counters(&used);
        // Jenna Cross's surcharge, then a vampire's blood paying 1 of what
        // is left (Regina Blake: a payment, not a reduction).
        if let Some(m) = ctx.actor {
            let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
            blood = self.blood_if_any(m, card, mode, blood);
        }
        if let Some(r) = self.blood_payment(ctx.blood_payer, &mut pool, &mut blood) {
            self.state.lose_blood(r, 1);
        }
        (pool, blood)
    }

    /// The reductions announced: the card's terms next, or (named by them
    /// already) its as-played window.
    fn cost_terms_done(&mut self, ctx: PlayCtx, resume: Flow, then: CostThen) {
        match (then, resume) {
            (CostThen::Terms, r @ Flow::AsPlayed { .. }) => {
                self.flow = r;
                self.announce_terms(ctx, Flow::GameOver);
            }
            (CostThen::Terms, r) => self.announce_terms(ctx, r),
            (CostThen::AsPlayed, r @ Flow::AsPlayed { .. }) => {
                self.flow = r;
                self.open_as_played(ctx, Flow::GameOver);
            }
            (CostThen::AsPlayed, r) => self.open_as_played(ctx, r),
            (CostThen::EquipFound, _) => self.equip_found(ctx),
            (CostThen::AllyFound { recruit, from_hand }, r) => {
                self.flow = r;
                self.ally_found(ctx, recruit, from_hand);
            }
            (CostThen::RetainerFound { extra_life, off }, r) => {
                self.flow = r;
                self.retainer_found(ctx, extra_life, off, true);
            }
            (CostThen::ExtraHire { left, hired }, r) => {
                self.flow = r;
                self.extra_hire(ctx, left, hired);
            }
            (then @ (CostThen::EquipFree | CostThen::AshNamed), r) => {
                self.flow = r;
                self.found_versioned(ctx, then, None);
            }
        }
    }

    /// `card` (mode `mode`) from `s`'s hand recruited or employed by `m` as
    /// another card or ability has it, not played in the normal way (no
    /// as-played window), requirements and cost as normal
    /// (`employable_from_hand`; Zhenga's extra hires), not replaced yet
    /// (LSJ 20060530-1).
    pub(crate) fn hire_from_hand(&mut self, ctx: PlayCtx) {
        let (s, card, mode) = (ctx.seat, ctx.card, ctx.mode);
        let m = ctx.actor.expect("the hiring minion");
        let (pool, blood) = self.employ_cost(s, m, card, mode);
        let offs = self.take_discounts(&ctx);
        let (pool, blood, used) = self.reduced(pool, blood, (offs.0, offs.1, &offs.2));
        self.spend_counters(&used);
        let blood = self.blood_if_any(m, card, mode, blood);
        self.hire_paid(s, m, (card, mode), pool, blood);
    }

    /// The cost reductions of a card put in play otherwise than played (a
    /// searched or found ally, retainer or equipment, Zhenga's hires)
    /// asked first when there are any (LSJ 20090920-2; rules-qa 38.5), then
    /// `then`, `resume` or else the flow under way resumed after.
    pub(crate) fn found_cost_choices(
        &mut self,
        ctx: PlayCtx,
        then: CostThen,
        resume: Option<Flow>,
    ) -> bool {
        if !self.cost_choices(&ctx) {
            return false;
        }
        let under_way = std::mem::replace(&mut self.flow, Flow::GameOver);
        self.flow = Flow::CostTerms {
            ctx,
            resume: Box::new(resume.unwrap_or(under_way)),
            pending: None,
            then,
        };
        true
    }

    /// A card a search, a storage card or Patrizia Giovanni puts in play,
    /// `versions` (a bit a mode) the ones its vampire's Disciplines meet:
    /// asked (`Interrupt::FoundVersion`) when more than one is offered
    /// (owner, 2026-11-19: the player's choice, as from hand), then
    /// `found_versioned`. `resume`: an action's flow, taken while the
    /// choice finding it applies, to wait in.
    pub(crate) fn found_version(
        &mut self,
        ctx: PlayCtx,
        versions: u16,
        then: CostThen,
        resume: Option<Flow>,
    ) {
        let modes = version_modes(ctx.card, versions);
        if modes.len() > 1 {
            if let Some(r) = resume {
                self.flow = r;
            }
            self.interrupts.insert(
                0,
                crate::draws::Interrupt::FoundVersion {
                    seat: ctx.seat,
                    ctx,
                    versions,
                    then,
                },
            );
            return;
        }
        let mode = modes.first().copied().unwrap_or(ctx.mode);
        self.found_versioned(PlayCtx { mode, ..ctx }, then, resume);
    }

    /// `found_version` past its version: the cost reductions asked
    /// (`found_cost_choices`), then `then`.
    pub(crate) fn found_versioned(&mut self, ctx: PlayCtx, then: CostThen, resume: Option<Flow>) {
        match then {
            CostThen::EquipFree => {
                let m = ctx.actor.expect("equipping minion");
                self.put_equipment(ctx.seat, m, ctx);
                self.after_resolution();
            }
            CostThen::AshNamed => {
                if let Some(a) = self.action.as_mut() {
                    a.ash_named_mode = Some(ctx.mode);
                }
            }
            _ if self.found_cost_choices(ctx, then, resume) => {}
            CostThen::EquipFound => self.equip_found(ctx),
            CostThen::AllyFound { recruit, from_hand } => self.ally_found(ctx, recruit, from_hand),
            CostThen::RetainerFound { extra_life, off } => {
                self.retainer_found(ctx, extra_life, off, true)
            }
            CostThen::ExtraHire { left, hired } => self.extra_hire(ctx, left, hired),
            CostThen::Terms | CostThen::AsPlayed => unreachable!("a played card: no version step"),
        }
    }

    /// `hire_from_hand` past its cost: `pool` and `blood` paid (the card's
    /// surcharges on `m` included by the caller).
    pub(super) fn hire_paid(
        &mut self,
        s: SeatId,
        m: MinionId,
        (card, mode): (u16, u8),
        pool: i32,
        blood: u8,
    ) {
        let hand = &mut self.state.seats[s.index()].hand;
        let i = hand.iter().position(|&c| c == card).expect("in hand");
        let (_, copy) = hand.take(i);
        let paid = Cause::Cost(Source::Played { card, copy });
        self.caused(paid, |e| {
            e.state.seats[s.index()].lose_pool(pool);
            if pool > 0 {
                e.note_pool_burned(s);
            }
            e.state.burn_blood(m, blood);
        });
        let play = PlayCtx {
            copy: crate::copies::Untracked(copy),
            ..PlayCtx::new(s, card, mode, Some(m), Target::Minion(m), 0)
        };
        // An ally recruited so cannot act this turn (RBK recruit-ally).
        if LIBRARY[card as usize].types.contains(&CardType::Ally) {
            self.recruit_ally(s, card, copy, mode, 0);
        } else {
            self.put_retainer(s, m, play, true);
        }
        // Baba Yaga's unlock: a recruit or employ by another card counts
        // (PIB 20150105-2).
        self.recruits_or_employs_riders(m);
    }

    /// The unique vampires of `s`'s ash heap, one entry each, but those
    /// `me` already controls a copy of (no voluntary self-contest) (The
    /// Eternal Mask; created vampires are library cards there, rules-qa
    /// 116.1).
    fn unique_ash_vampires(&self, s: SeatId, me: SeatId) -> Vec<u16> {
        if self.state.seats[s.index()].ousted {
            return Vec::new();
        }
        crate::state::distinct(&self.state.seats[s.index()].ash_crypt, |c| {
            crate::crypt::CRYPT[c as usize].unique && !self.state.controls_copy(me, c)
        })
    }

    /// The X in `min..=max` whose blood cost the actor can pay as announced,
    /// its surcharges in (Thin-Blooded Seer's doubling, X chosen then
    /// doubled: rules-qa 70.17).
    pub(super) fn x_blood_in(&self, ctx: &PlayCtx, min: u8, max: u8) -> Vec<u8> {
        let have = self.state.minions[ctx.actor.expect("actor").index()].blood;
        (min..=max)
            .filter(|&x| self.play_cost(&PlayCtx { x, ..*ctx }).1 <= have)
            .collect()
    }

    /// Any Methuselah's vampire of `clan` in play, or one of `seat`'s
    /// playing as it (`Terms::AnyVampireOfClan`).
    pub(super) fn clan_vampires_to_choose(
        &self,
        seat: SeatId,
        clan: &'static str,
    ) -> impl Iterator<Item = MinionId> + '_ {
        let st = &self.state;
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(move |&m| {
                let v = &st.minions[m.index()];
                v.in_play
                    && v.is_vampire()
                    && (v.clan() == Some(clan)
                        || v.owner == seat && st.meets_clan(m, &[clan], true))
            })
    }

    pub(crate) fn terms_request(&self, ctx: &PlayCtx) -> DecisionRequest {
        if ctx.paying {
            return self.grant_payer_request(ctx);
        }
        if ctx.titling {
            let m = ctx.actor.expect("a granted vampire");
            let options = vec![Choice::Pass, Choice::ChooseMinion(m)];
            return DecisionRequest::new(ctx.seat, WindowLabel::PlayTerms, options);
        }
        if ctx.meeting.is_some() {
            return self.meet_as_request(ctx);
        }
        let def = cards::lookup(ctx.card).expect("definition");
        let options = match def.modes[ctx.mode as usize].terms {
            Some(Terms::NamedReferendum) => {
                self.named_referendums(ctx.seat, ctx.actor.expect("actor"), (ctx.card, ctx.mode))
            }
            // The amount is announced in the printed range; at resolution
            // you take what you can (Villein rulings, LSJ 20100216).
            // From the actor (Unburdening the Bestial Soul): what it has.
            Some(Terms::BloodRange { min, max }) => {
                let max = ctx
                    .actor
                    .map_or(max, |a| max.min(self.state.minions[a.index()].blood));
                (min..=max).map(Choice::SetX).collect()
            }
            // An X pool cost (Secret Horde): 0 or more (LSJ 20030502), up to
            // the last pool, its payer ousted (rules-digest D3, D14; rules-qa
            // 101.3).
            Some(Terms::XPool) => {
                let pool = self.state.seats[ctx.seat.index()].pool;
                (0..=pool.clamp(0, u8::MAX as i32) as u8)
                    .map(Choice::SetX)
                    .collect()
            }
            Some(Terms::BoonPool) => {
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a Boon without its Methuselah");
                };
                let need = (1 - self.state.seats[t.index()].pool).max(1);
                let max = self.state.seats[ctx.seat.index()].pool - 1;
                (need..=max)
                    .map(|x| Choice::SetX(x.min(u8::MAX as i32) as u8))
                    .collect()
            }
            Some(Terms::UpToTargetBlood) => {
                let t = ctx.target.minion();
                (0..=self.state.minions[t.index()].blood)
                    .map(Choice::SetX)
                    .collect()
            }
            // X may exceed what is needed but never the actor's blood
            // (Hidden Strength rulings); a fixed blood cost besides
            // (Lightning Reflexes [CEL]) is paid first, as paid: Terror
            // Frenzy's surcharge in, the reductions announced out.
            Some(Terms::XBlood) => {
                let blood = self.state.minions[ctx.actor.expect("actor").index()].blood;
                let (_, fixed) = self.play_cost(ctx);
                (0..=blood.saturating_sub(fixed))
                    .map(Choice::SetX)
                    .collect()
            }
            // Eruption of Vitae [QUI]: the X discards possible too
            // (rules-digest D3: what the payer does not have is not offered).
            Some(Terms::XBloodWithinHand) => {
                let blood = self.state.minions[ctx.actor.expect("actor").index()].blood;
                let (_, fixed) = self.play_cost(ctx);
                let held = self.state.seats[ctx.seat.index()]
                    .hand
                    .len()
                    .min(u8::MAX as usize) as u8;
                (0..=blood.saturating_sub(fixed).min(held))
                    .map(Choice::SetX)
                    .collect()
            }
            Some(Terms::XBloodIn { min, max }) => self
                .x_blood_in(ctx, min, max)
                .into_iter()
                .map(Choice::SetX)
                .collect(),
            Some(Terms::XConvictions) => {
                let held = self.state.convictions(ctx.actor.expect("actor")).len();
                (0..=held as u8).map(Choice::SetX).collect()
            }
            Some(Terms::XHeldForTarget(h)) => {
                let a = ctx.actor.expect("actor");
                let cap = match ctx.target {
                    Target::Minion(m) => self.state.capacity_or_cost_by(m, ctx.seat).unwrap_or(0),
                    _ => 0,
                };
                (cap.div_ceil(2)..=self.state.holds_unlocked(a, h))
                    .map(Choice::SetX)
                    .collect()
            }
            Some(Terms::XUnlockedHeld(h)) => {
                let held = self.state.holds_unlocked(ctx.actor.expect("actor"), h);
                (0..=held).map(Choice::SetX).collect()
            }
            Some(Terms::UpToMargin(n)) => {
                let margin = self.action.as_ref().map_or(0, |a| a.margin) as u8;
                (0..=n.min(margin)).map(Choice::SetX).collect()
            }
            Some(Terms::XAnimalsInHand) => {
                let n = self.state.seats[ctx.seat.index()]
                    .hand
                    .iter()
                    .filter(|&&c| LIBRARY[c as usize].labels.contains(&Label::Animal))
                    .count() as u8;
                (0..=n).map(Choice::SetX).collect()
            }
            // Choosing is targeting (Secure Haven; LSJ 20031010).
            Some(Terms::CardDestination(h)) => match ctx.target {
                Target::Card(c) => (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        self.card_destination_ok(ctx.seat, c, h, m)
                            && ctx.actor.is_none_or(|a| self.state.may_direct_at(a, m))
                    })
                    .map(Choice::ChooseMinion)
                    .collect(),
                _ => unreachable!("a destination without its card"),
            },
            // The card itself out of the hand as it is played.
            Some(Terms::XHandCardsUpTo(n)) => {
                let held = self.state.seats[ctx.seat.index()].hand.len();
                (0..=n.min(held.min(u8::MAX as usize) as u8))
                    .map(Choice::SetX)
                    .collect()
            }
            Some(Terms::AnyBlackHandVampire) => (0..self.state.minions.len())
                .map(|i| MinionId(i as u32))
                .filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    v.in_play && v.is_vampire() && self.state.is_black_hand(m)
                })
                .map(Choice::ChooseMinion)
                .collect(),
            Some(Terms::AnyVampireOfClan(clan)) => self
                .clan_vampires_to_choose(ctx.seat, clan)
                .map(Choice::ChooseMinion)
                .collect(),
            Some(Terms::OwnAllyOfSubtype(labels)) => self
                .state
                .minions_of(ctx.seat)
                .filter(|&m| self.state.ally_of(m, labels))
                .map(Choice::ChooseMinion)
                .collect(),
            Some(Terms::OwnOfClan { clan, other }) => self
                .state
                .minions_of(ctx.seat)
                .filter(|&m| {
                    let v = &self.state.minions[m.index()];
                    // A vampire playing as the clan the card requires may
                    // be chosen (ANK 20220816-2).
                    let of_clan = if LIBRARY[ctx.card as usize].clans.contains(&clan) {
                        self.state.meets_clan(m, &[clan], true)
                    } else {
                        v.clan() == Some(clan)
                    };
                    v.ready() && of_clan && !(other && ctx.target == Target::Minion(m))
                })
                .map(Choice::ChooseMinion)
                .collect(),
            // The equipment, then its blood share (Contraband [OBF]).
            Some(Terms::EquipFromHand {
                filter,
                blood_share,
            }) => match ctx.named {
                None => self
                    .equippable_from_hand(ctx.seat, equip_bearer(ctx), filter, blood_share)
                    .into_iter()
                    .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                    .collect(),
                // At least what the pool cannot pay.
                Some((card, _)) => {
                    let m = ctx.actor.expect("actor");
                    let max = self.blood_share_max(ctx.seat, m, card);
                    let min = self.blood_share_min(ctx.seat, m, card);
                    (min..=max).map(Choice::SetX).collect()
                }
            },
            Some(Terms::StrikeFromHand(d)) => {
                let m = ctx.actor.expect("actor");
                let all = self.strike_from_hand_targets(ctx.seat, m, d);
                match ctx.named {
                    None => {
                        let mut seen = Vec::new();
                        for (card, mode, _) in all {
                            if !seen.contains(&(card, mode)) {
                                seen.push((card, mode));
                            }
                        }
                        seen.into_iter()
                            .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                            .collect()
                    }
                    Some((card, mode)) => all
                        .into_iter()
                        .filter_map(|(c, md, t)| match t {
                            Target::Card(w) if c == card && md == mode => {
                                Some(Choice::ChooseCard(w.0))
                            }
                            _ => None,
                        })
                        .collect(),
                }
            }
            Some(Terms::EmployFromHand(filter)) => self
                .employable_from_hand_via(
                    ctx.seat,
                    ctx.actor.expect("actor"),
                    Some(filter),
                    false,
                    ctx.card,
                )
                .into_iter()
                .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                .collect(),
            Some(Terms::EmployFromHandIgnoring(filter)) => self
                .employable_from_hand(ctx.seat, ctx.actor.expect("actor"), Some(filter), true)
                .into_iter()
                .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                .collect(),
            Some(Terms::RecruitOrEmployFromHand) => self
                .employable_from_hand(ctx.seat, ctx.actor.expect("actor"), None, false)
                .into_iter()
                .map(|(card, mode)| Choice::EmployFromHand { card, mode })
                .collect(),
            Some(Terms::TargetCapacity) => {
                let t = ctx.target.minion();
                vec![Choice::SetX(
                    self.state.capacity_by(t, ctx.seat).unwrap_or(0),
                )]
            }
            Some(Terms::AnyCardName) => {
                let mut seen = std::collections::HashSet::new();
                (0..LIBRARY.len() as u16)
                    .filter(|&c| seen.insert(LIBRARY[c as usize].name))
                    .map(Choice::FindCard)
                    .collect()
            }
            Some(Terms::OwnAshVampire) => crate::state::distinct(
                &self.state.seats[ctx.seat.index()].ash_crypt,
                crate::state::vampire_card,
            )
            .into_iter()
            .map(Choice::AshVampire)
            .collect(),
            Some(Terms::OwnAshBurnedVampire {
                superior,
                yours_since_last_turn,
            }) => self
                .state
                .ash_burned_vampires(ctx.seat, superior, yours_since_last_turn)
                .into_iter()
                .map(Choice::AshVampire)
                .collect(),
            Some(Terms::OwnUncontrolled(filter)) => {
                cards::uncontrolled_picks(&self.state, ctx.seat, ctx.target.minion(), filter)
                    .into_iter()
                    .map(Choice::Slot)
                    .collect()
            }
            // The ash heap, then the ally in it (Psychophagia).
            Some(Terms::AnyAshAlly) => match ctx.ash {
                None => self
                    .ash_ally_heaps()
                    .into_iter()
                    .map(Choice::ChooseSeat)
                    .collect(),
                Some((s, _)) => self
                    .ash_allies(s, &[])
                    .into_iter()
                    .map(Choice::FindCard)
                    .collect(),
            },
            Some(Terms::PreySlot) => {
                let prey = self.state.prey(ctx.seat);
                (0..self.state.seats[prey.index()].uncontrolled.len() as u8)
                    .map(Choice::Slot)
                    .collect()
            }
            // The ash heap, then its card (D1): a library card by
            // `FindCard`, a crypt card by `AshVampire`.
            Some(Terms::UncontrolledSourceAny) => match ctx.ash {
                None => (0..self.state.seats.len() as u8)
                    .map(SeatId)
                    .filter(|&s| !self.uncontrolled_sources(ctx, s).is_empty())
                    .map(Choice::ChooseSeat)
                    .collect(),
                Some((s, _)) => self
                    .uncontrolled_sources(ctx, s)
                    .into_iter()
                    .map(Choice::Slot)
                    .collect(),
            },
            Some(Terms::OthersAshReferendum) => {
                let m = ctx.actor.expect("actor");
                match ctx.ash {
                    None => (0..self.state.seats.len() as u8)
                        .map(SeatId)
                        .filter(|&s| !self.others_ash_referendums(ctx.seat, m, s).is_empty())
                        .map(Choice::ChooseSeat)
                        .collect(),
                    Some((s, _)) => {
                        let mut cards: Vec<u16> = self
                            .others_ash_referendums(ctx.seat, m, s)
                            .into_iter()
                            .map(|(c, _)| c)
                            .collect();
                        cards.dedup();
                        cards.into_iter().map(Choice::FindCard).collect()
                    }
                }
            }
            Some(Terms::AnyAshPick(pick)) => match ctx.ash {
                None => (0..self.state.seats.len() as u8)
                    .map(SeatId)
                    .filter(|&s| {
                        let (library, crypt) = self.state.ash_picks(ctx.seat, s, pick);
                        !library.is_empty() || !crypt.is_empty()
                    })
                    .map(Choice::ChooseSeat)
                    .collect(),
                Some((s, _)) => {
                    let (library, crypt) = self.state.ash_picks(ctx.seat, s, pick);
                    library
                        .into_iter()
                        .map(Choice::FindCard)
                        .chain(crypt.into_iter().map(Choice::AshVampire))
                        .collect()
                }
            },
            Some(Terms::OwnContestedCard) => self
                .state
                .contested_groups()
                .into_iter()
                .flatten()
                .filter(|&i| self.state.contest_owner(i) == ctx.seat)
                .map(|i| match i {
                    crate::game::Contest::Card(m) => Choice::ChooseMinion(m),
                    crate::game::Contest::Library(c) => Choice::ChooseCard(c.0),
                    crate::game::Contest::Title(_) => unreachable!("no title among the cards"),
                })
                .collect(),
            Some(Terms::OwnContestedVampire) => match ctx.target {
                Target::Seat(t) => self
                    .state
                    .contested_vampires_with(ctx.seat, t, true)
                    .map(Choice::ChooseMinion)
                    .collect(),
                _ => unreachable!("Clio's Kiss without its Methuselah"),
            },
            // Pressing Flesh: only an ally burned from play (LSJ
            // 20100325-2), or an imbued (LSJ 20100211).
            Some(Terms::AnyAshBurnedAlly) => match ctx.ash {
                None => (0..self.state.seats.len() as u8)
                    .map(SeatId)
                    .filter(|&s| {
                        !self.state.seats[s.index()].ousted
                            && !(self.state.ash_burned_allies(s).is_empty()
                                && self.state.ash_burned_imbued(s).is_empty())
                    })
                    .map(Choice::ChooseSeat)
                    .collect(),
                Some((s, _)) => self
                    .state
                    .ash_burned_allies(s)
                    .into_iter()
                    .map(Choice::FindCard)
                    .chain(
                        self.state
                            .ash_burned_imbued(s)
                            .into_iter()
                            .map(Choice::AshVampire),
                    )
                    .collect(),
            },
            // Sanguine Instruction: the actor's superior Disciplines the
            // target lacks at superior.
            Some(terms @ (Terms::SuperiorDiscipline | Terms::ActorSuperiorDiscipline)) => {
                let m = ctx.actor.expect("actor");
                let t = match ctx.target {
                    Target::Minion(t) if terms == Terms::SuperiorDiscipline => Some(t),
                    _ => None,
                };
                crate::state::disciplines()
                    .into_iter()
                    .filter(|d| {
                        self.state.discipline_level(m, d) == 2
                            && t.is_none_or(|t| self.state.discipline_level(t, d) < 2)
                    })
                    .map(Choice::ChooseDiscipline)
                    .collect()
            }
            Some(Terms::Discipline) => crate::state::disciplines()
                .into_iter()
                .map(Choice::ChooseDiscipline)
                .collect(),
            Some(Terms::Clan) => crate::referendum::clans()
                .into_iter()
                .map(Choice::ChooseClan)
                .collect(),
            Some(Terms::AnyDiscipline) => {
                let t = match ctx.target {
                    Target::Minion(t) => Some(t),
                    _ => None,
                };
                crate::state::disciplines()
                    .into_iter()
                    .filter(|d| t.is_none_or(|t| self.state.discipline_level(t, d) < 2))
                    .map(Choice::ChooseDiscipline)
                    .collect()
            }
            // Slake the Thirst: each amount the actor gained, by one effect.
            Some(Terms::HandCards(of)) => {
                let n = self.state.seats[ctx.seat.index()]
                    .hand
                    .iter()
                    .filter(|&&c| of.matches(c))
                    .count() as u8;
                (0..=n).map(Choice::SetX).collect()
            }
            Some(Terms::ActorGain) => {
                let m = ctx.actor.expect("actor");
                let mut amounts: Vec<u8> = self
                    .state
                    .blood_gains
                    .iter()
                    .filter(|&&(g, _, _)| g == m)
                    .map(|&(_, n, _)| n)
                    .collect();
                amounts.sort_unstable();
                amounts.dedup();
                amounts.into_iter().map(Choice::SetX).collect()
            }
            // Taunt the Caged Beast [ANI]: the predator's ready vampire, the
            // prey's the target.
            Some(Terms::TauntPair) => {
                let of = self.state.predator(ctx.seat);
                self.state
                    .minions_of(of)
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.is_vampire()
                            && v.ready()
                            && !matches!(ctx.target, Target::Minion(p)
                                if self.state.sworn_apart(m, p))
                    })
                    .map(Choice::ChooseMinion)
                    .collect()
            }
            // "Up to two" (Liberty Club Intrigue): another of the target
            // filter, or none.
            // Shattering Crescendo [mel]: "controlled by a single
            // Methuselah".
            // Esbat's "each of two": mandatory, the mode masked with none.
            Some(Terms::SecondTarget { paired }) => {
                let spec = cards::lookup(ctx.card)
                    .and_then(|d| d.modes[ctx.mode as usize].target)
                    .expect("a minion target");
                (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        ctx.target != Target::Minion(m)
                            && (!paired
                                || self.state.same_clan_and_controller(ctx.target.minion(), m))
                            && self.state.minions[m.index()].present()
                            && ctx.actor.is_none_or(|a| self.state.may_direct_at(a, m))
                            && self.minion_target_qualifies(ctx.seat, spec, ctx.actor, m)
                    })
                    .map(Choice::ChooseMinion)
                    .collect()
            }
            Some(Terms::OptionalSecondTarget { same_controller }) => {
                let spec = cards::lookup(ctx.card)
                    .and_then(|d| d.modes[ctx.mode as usize].target)
                    .expect("a minion target");
                let first = match ctx.target {
                    Target::Minion(t) => Some(self.state.minions[t.index()].owner),
                    _ => None,
                };
                std::iter::once(Choice::Pass)
                    .chain(
                        (0..self.state.minions.len())
                            .map(|i| MinionId(i as u32))
                            .filter(|&m| {
                                ctx.target != Target::Minion(m)
                                    && self.state.minions[m.index()].present()
                                    && (!same_controller
                                        || first == Some(self.state.minions[m.index()].owner))
                                    // Choosing is targeting (Secure Haven; LSJ
                                    // 20031010).
                                    && ctx.actor.is_none_or(|a| self.state.may_direct_at(a, m))
                                    && self.minion_target_qualifies(ctx.seat, spec, ctx.actor, m)
                            })
                            .map(Choice::ChooseMinion),
                    )
                    .collect()
            }
            // Other minions of the player's, torpid ones too (rules-digest
            // D28), one at a time; Pass stops (none chosen: a legal no-op,
            // rules-qa 17.4).
            Some(Terms::OwnOtherMinionsUpTo(n)) => {
                let mut options = vec![Choice::Pass];
                if ctx.picks.iter().flatten().count() < n as usize {
                    options.extend(
                        self.state
                            .minions_of(ctx.seat)
                            .filter(|&m| {
                                Some(m) != ctx.actor
                                    && self.state.minions[m.index()].present()
                                    && !ctx.picks.contains(&Some(m))
                            })
                            .map(Choice::ChooseMinion),
                    );
                }
                options
            }
            // Blood Brothers of the actor's circle, one at a time; Pass
            // stops (X may be 0: a legal no-op, rules-qa 17.4).
            Some(Terms::CirclePicks(kind)) => {
                let mut options = vec![Choice::Pass];
                if ctx.picks.iter().any(Option::is_none) {
                    options.extend(
                        self.circle_candidates(ctx, kind)
                            .into_iter()
                            .map(Choice::ChooseMinion),
                    );
                }
                options
            }
            // Any Methuselah's minions (rules-digest D11), torpid ones too
            // (D28), one at a time within the actor's blood; Pass once the
            // picks X needs at least are in (X 0: a legal no-op, D14).
            Some(Terms::XMinionPicks {
                filter,
                extra,
                fewer,
                one_exempt,
                boost,
            }) => {
                let m = ctx.actor.expect("actor");
                let picked = ctx.picks.iter().flatten().count();
                let mut options = Vec::new();
                if picked >= extra as usize {
                    options.push(Choice::Pass);
                }
                let blood = self.state.minions[m.index()].blood as usize;
                // The cost at that X, its waivers applied (Helena: any X,
                // LSJ 20051117).
                let cost = |x: usize| {
                    self.play_cost(&PlayCtx {
                        x: x.min(u8::MAX as usize) as u8,
                        ..*ctx
                    })
                    .1 as usize
                };
                let x_with = |p: Option<MinionId>| {
                    let picks = ctx.picks.iter().flatten().copied().chain(p);
                    let boost = if boost {
                        picks
                            .map(|q| self.capacity_boost_for(ctx.seat, m, q))
                            .max()
                            .unwrap_or(0)
                    } else {
                        0
                    };
                    (picked + 1 + fewer as usize).saturating_sub(extra as usize) + boost as usize
                };
                let affordable = cost(x_with(None)) <= blood;
                if picked < ctx.picks.len() && (affordable || boost) {
                    let spec = TargetSpec {
                        kind: TargetKind::Minion,
                        filter,
                    };
                    let exempt_used =
                        one_exempt
                            && ctx.picks.iter().flatten().any(|&p| {
                                !self.minion_target_qualifies(ctx.seat, spec, Some(m), p)
                            });
                    let frenzy = LIBRARY[ctx.card as usize].labels.contains(&Label::Frenzy);
                    options.extend(
                        (0..self.state.minions.len())
                            .map(|i| MinionId(i as u32))
                            .filter(|&p| {
                                let v = &self.state.minions[p.index()];
                                v.present()
                                    && !ctx.picks.contains(&Some(p))
                                    && (p == m || self.state.may_direct_at(m, p))
                                    && !(frenzy && self.state.frenzy_immune(p))
                                    && (self.minion_target_qualifies(ctx.seat, spec, Some(m), p)
                                        || one_exempt && !exempt_used && v.is_vampire())
                                    && (!boost || cost(x_with(Some(p))) <= blood)
                            })
                            .map(Choice::ChooseMinion),
                    );
                }
                if options.is_empty() {
                    options.push(Choice::Pass);
                }
                options
            }
            // Any Methuselah's minions (D11), `min` to `max`.
            Some(Terms::MinionPicks { filter, min, max }) => {
                let m = ctx.actor.expect("actor");
                let picked = ctx.picks.iter().flatten().count();
                let mut options = Vec::new();
                if picked >= min as usize {
                    options.push(Choice::Pass);
                }
                if picked < (max as usize).min(ctx.picks.len()) {
                    options.extend(
                        self.minion_pick_candidates(ctx.seat, m, filter, &ctx.picks)
                            .into_iter()
                            .map(Choice::ChooseMinion),
                    );
                }
                if options.is_empty() {
                    options.push(Choice::Pass);
                }
                options
            }
            // Any Methuselah's minions (rules-digest D11), a point at a
            // time within the actor's blood; Pass once `more` are placed.
            Some(Terms::XPointsAmongMinions { more }) => {
                let m = ctx.actor.expect("actor");
                let placed: u8 = ctx.points.iter().sum();
                let mut options = Vec::new();
                if placed >= more {
                    options.push(Choice::Pass);
                }
                let blood = self.state.minions[m.index()].blood;
                let (_, fixed) = self.play_cost(&PlayCtx { x: 0, ..*ctx });
                let affordable = (placed + 1).saturating_sub(more) <= blood.saturating_sub(fixed);
                let free = ctx.picks.iter().any(Option::is_none);
                if affordable && placed < u8::MAX {
                    options.extend(
                        (0..self.state.minions.len())
                            .map(|i| MinionId(i as u32))
                            // Choosing is targeting, as the picks (rules-qa
                            // 35.1).
                            .filter(|&p| {
                                self.state.minions[p.index()].present()
                                    && (p == m || self.state.may_direct_at(m, p))
                                    && (free || ctx.picks.contains(&Some(p)))
                            })
                            .map(Choice::ChooseMinion),
                    );
                }
                options
            }
            // Gramle: every name of a card in play (a minion's card, a card
            // on one or alone) or in an ash heap, once.
            Some(Terms::NameInPlayOrAsh) => {
                let st = &self.state;
                let mut lib: Vec<u16> = st
                    .cards
                    .iter()
                    .filter(|c| c.present() && !c.effect_only)
                    .map(|c| c.card)
                    .chain(st.seats.iter().flat_map(|s| s.ash.iter().copied()))
                    .collect();
                lib.sort_unstable();
                lib.dedup_by_key(|c| LIBRARY[*c as usize].name);
                let mut crypt: Vec<u16> = st
                    .minions
                    .iter()
                    .filter(|m| m.present())
                    .filter_map(|m| m.crypt_card())
                    .chain(st.seats.iter().flat_map(|s| s.ash_crypt.iter().copied()))
                    .collect();
                crypt.sort_unstable();
                crypt.dedup_by_key(|c| crate::crypt::CRYPT[*c as usize].name);
                lib.into_iter()
                    .map(Choice::FindCard)
                    .chain(crypt.into_iter().map(Choice::AshVampire))
                    .collect()
            }
            // The Eternal Mask: the heap, the unique vampire, then the
            // blood (Minion Tap's way, rules-qa 38.1).
            Some(Terms::AnyAshUniqueVampireWithBlood) => match ctx.ash {
                None => (0..self.state.seats.len())
                    .map(|i| SeatId(i as u8))
                    .filter(|s| !self.unique_ash_vampires(*s, ctx.seat).is_empty())
                    .map(Choice::ChooseSeat)
                    .collect(),
                Some((s, u16::MAX)) => self
                    .unique_ash_vampires(s, ctx.seat)
                    .into_iter()
                    .map(Choice::AshVampire)
                    .collect(),
                Some(_) => {
                    let blood = self.state.minions[ctx.actor.expect("actor").index()].blood;
                    let (_, fixed) = self.play_cost(ctx);
                    (0..=blood.saturating_sub(fixed))
                        .map(Choice::SetX)
                        .collect()
                }
            },
            Some(Terms::OwnAshMinionCardBurnedSinceLastTurn) => self
                .state
                .ash_minion_cards_burned_since_last_turn(ctx.seat)
                .into_iter()
                .map(Choice::FindCard)
                .collect(),
            // Condemn the Sins of the Father: a clan with a younger vampire
            // in play (none: nothing to choose, D14).
            Some(Terms::ChooseYoungerClan) => {
                let m = ctx.actor.expect("actor");
                crate::referendum::clans()
                    .into_iter()
                    .filter(|&k| !self.state.younger_of_clan(k, m, ctx.seat).is_empty())
                    .map(Choice::ChooseClan)
                    .collect()
            }
            // Sudario Refraction: a library card of the ash heap with a copy
            // not named yet; none left, the naming ends.
            Some(Terms::AshCards(_)) => {
                let ash = &self.state.seats[ctx.seat.index()].ash;
                let named = |c: u16| ctx.ash_names.iter().filter(|&&n| n == Some(c)).count();
                let options: Vec<Choice> = crate::state::distinct(ash, |c| {
                    ash.iter().filter(|&&a| a == c).count() > named(c)
                })
                .into_iter()
                .map(Choice::FindCard)
                .collect();
                if options.is_empty() {
                    vec![Choice::Pass]
                } else {
                    options
                }
            }
            // Summon Spirit Beast: one more card of the filter with a copy not
            // named yet, X within the actor's blood; Pass ending.
            Some(Terms::XOwnAshCards(of)) => {
                let ash = &self.state.seats[ctx.seat.index()].ash;
                let named = |c: u16| ctx.ash_names.iter().filter(|&&n| n == Some(c)).count();
                let picked = ctx.ash_names.iter().flatten().count();
                let blood = ctx.actor.map_or(0, |m| self.state.minions[m.index()].blood);
                let mut options = vec![Choice::Pass];
                if picked < ctx.ash_names.len() && picked < blood as usize {
                    options.extend(
                        crate::state::distinct(ash, |c| {
                            of.matches(c) && ash.iter().filter(|&&a| a == c).count() > named(c)
                        })
                        .into_iter()
                        .map(Choice::FindCard),
                    );
                }
                options
            }
            // Shock Troops: one more hand card of the filter, a copy not
            // named yet, X within the pool; Pass ending.
            Some(Terms::XHandCards(of)) => {
                let hand = &self.state.seats[ctx.seat.index()].hand;
                let named = |c: u16| ctx.ash_names.iter().filter(|&&n| n == Some(c)).count();
                let picked = ctx.ash_names.iter().flatten().count();
                let pool = self.state.seats[ctx.seat.index()].pool.max(0);
                let mut options = vec![Choice::Pass];
                if picked < ctx.ash_names.len() && (picked as i32) < pool {
                    options.extend(
                        crate::state::distinct(hand, |c| {
                            of.matches(c) && hand.iter().filter(|&&a| a == c).count() > named(c)
                        })
                        .into_iter()
                        .map(Choice::FindCard),
                    );
                }
                options
            }
            // Chain of Command: a younger vampire not named yet, X within
            // the actor's blood; Pass once the mode's extra one is named.
            Some(Terms::CommandPicks) => {
                let m = ctx.actor.expect("actor");
                let more = command_more(ctx);
                let named = ctx.commanded.iter().flatten().count();
                let blood = self.state.minions[m.index()].blood;
                let (_, fixed) = self.play_cost(&PlayCtx { x: 0, ..*ctx });
                let mut options = Vec::new();
                if named >= more as usize {
                    options.push(Choice::Pass);
                }
                let region = &self.state.seats[ctx.seat.index()].uncontrolled;
                let name = |i: u8| crate::crypt::CRYPT[region[i as usize].card as usize].name;
                let taken = |i: u8| {
                    ctx.commanded.iter().flatten().any(|&(k, c)| {
                        k == i || (crate::crypt::CRYPT[c as usize].unique && name(k) == name(i))
                    })
                };
                // Eight names at most (`PlayCtx::commanded`).
                if named < ctx.commanded.len()
                    && (named + 1).saturating_sub(more as usize)
                        <= blood.saturating_sub(fixed) as usize
                {
                    options.extend(
                        self.commandable(ctx.seat, m)
                            .into_iter()
                            .filter(|&i| !taken(i))
                            .map(Choice::Slot),
                    );
                }
                if options.is_empty() {
                    options.push(Choice::Pass);
                }
                options
            }
            Some(Terms::PreyAshCard) => {
                let ps = &self.state.seats[self.state.prey(ctx.seat).index()];
                let lib = crate::state::distinct(&ps.ash, |_| true);
                let mut crypt: Vec<u16> = ps.ash_crypt.iter().copied().collect();
                crypt.sort_unstable_by_key(|&c| (crate::crypt::CRYPT[c as usize].name, c));
                crypt.dedup_by_key(|c| crate::crypt::CRYPT[*c as usize].name);
                crypt.sort_unstable();
                lib.into_iter()
                    .map(Choice::FindCard)
                    .chain(crypt.into_iter().map(Choice::AshVampire))
                    .collect()
            }
            Some(Terms::HoldCardOfTarget) => {
                let mode = &cards::lookup(ctx.card).expect("definition").modes[ctx.mode as usize];
                let of = cards::hold_of(mode).expect("a Hold");
                let Target::Seat(t) = ctx.target else {
                    unreachable!("a Methuselah target")
                };
                crate::state::distinct(&self.state.seats[t.index()].ash, |c| {
                    LIBRARY[c as usize].types.contains(&of)
                })
                .into_iter()
                .map(Choice::FindCard)
                .collect()
            }
            // "You can burn a card named X (if any)": any copy in play,
            // whoever controls it, or none; nothing in play elides it.
            Some(Terms::BurnNamedInPlay(name)) => {
                let mut options = vec![Choice::Pass];
                for (i, c) in self.state.cards.iter().enumerate() {
                    if c.present() && LIBRARY[c.card as usize].name == name {
                        options.push(Choice::BurnInPlay { card: i as u32 });
                    }
                }
                options
            }
            Some(Terms::CopiesControlled)
            | Some(Terms::OwnReadyUnlockedOfClan(_))
            | Some(Terms::NamePlayedThisCombat)
            | Some(Terms::Discard { .. })
            | Some(Terms::DiscardAny { .. })
            | Some(Terms::RemoveFromAnyAsh { .. })
            | Some(Terms::RemoveFromPreyAsh { .. })
            | Some(Terms::Count { .. })
            | Some(Terms::LifeFromTarget)
            | Some(Terms::AshCard)
            | Some(Terms::CombatPlayedAshCard)
            | Some(Terms::ActionCombatPlayedAshCard)
            | Some(Terms::PreyAshPair)
            | Some(Terms::VampireToHoldTarget { .. })
            | Some(Terms::XCounters)
            | Some(Terms::XCountersAboveTargetCapacity)
            | Some(Terms::XBloodToOneAboveIntercept)
            | Some(Terms::XPoolUpTo(_))
            | Some(Terms::DirectedHandCard)
            | Some(Terms::ActingHandCard(_))
            | Some(Terms::InferiorDiscipline)
            | Some(Terms::OtherOwnReadySuperiorDiscipline)
            | Some(Terms::DiscardSameName(_))
            | None => {
                unreachable!("terms window without a choice")
            }
        };
        DecisionRequest::new(ctx.seat, WindowLabel::PlayTerms, options)
    }

    /// The Blood Brothers a `Terms::CirclePicks` still offers: ready, its
    /// player's, of the actor's circle, not picked yet.
    fn circle_candidates(&self, ctx: &PlayCtx, kind: cards::CirclePick) -> Vec<MinionId> {
        let st = &self.state;
        let Some(actor) = ctx.actor else {
            return Vec::new();
        };
        st.minions_of(ctx.seat)
            .filter(|&m| {
                let v = &st.minions[m.index()];
                let circle = if m == actor {
                    matches!(
                        kind,
                        cards::CirclePick::SelfIncluded | cards::CirclePick::WithBloodSelfIncluded
                    ) && v.clan() == Some("Blood Brother")
                        && v.circle().is_some()
                } else {
                    st.same_circle_for_play(actor, m)
                };
                circle
                    && v.ready()
                    && !ctx.picks.contains(&Some(m))
                    && match kind {
                        cards::CirclePick::OthersUnlocked => !v.locked,
                        cards::CirclePick::WithBloodSelfIncluded => v.blood > 0,
                        cards::CirclePick::Others | cards::CirclePick::SelfIncluded => true,
                    }
            })
            .collect()
    }

    pub(crate) fn terms_apply(&mut self, mut ctx: PlayCtx, resume: Flow, choice: &Choice) {
        if ctx.paying {
            self.pay_grant_chosen(ctx, resume, choice);
            return;
        }
        if ctx.titling {
            self.title_grant_chosen(ctx, resume, choice);
            return;
        }
        if let Choice::MeetAs { minion, key } = *choice {
            ctx.meeting = None;
            self.spend_once_key(&mut ctx, minion, key);
            self.announce_terms(ctx, resume);
            return;
        }
        let ash_cards =
            cards::lookup(ctx.card).and_then(|d| match d.modes[ctx.mode as usize].terms {
                Some(Terms::AshCards(n)) => Some(n),
                _ => None,
            });
        let terms = cards::lookup(ctx.card).and_then(|d| d.modes[ctx.mode as usize].terms);
        let circle_picks = matches!(
            terms,
            Some(
                Terms::CirclePicks(_)
                    | Terms::TauntPair
                    | Terms::OptionalSecondTarget { .. }
                    | Terms::SecondTarget { .. }
                    | Terms::OwnOtherMinionsUpTo(_)
                    | Terms::XMinionPicks { .. }
                    | Terms::MinionPicks { .. }
            )
        );
        if let Some(Terms::XPointsAmongMinions { more }) = terms {
            if let Choice::ChooseMinion(m) = *choice {
                let slot = ctx
                    .picks
                    .iter()
                    .position(|&p| p == Some(m))
                    .or_else(|| ctx.picks.iter().position(Option::is_none))
                    .expect("a slot for the point");
                ctx.picks[slot] = Some(m);
                ctx.points[slot] += 1;
                ctx.x = ctx.points.iter().sum::<u8>().saturating_sub(more);
                self.flow = Flow::PlayTerms {
                    ctx,
                    resume: Box::new(resume),
                };
                return;
            }
            if let Flow::AsPlayed { .. } = resume {
                self.flow = resume;
                self.open_as_played(ctx, Flow::GameOver);
            } else {
                self.open_as_played(ctx, resume);
            }
            return;
        }
        if circle_picks {
            if let Choice::ChooseMinion(m) = choice {
                let free = ctx
                    .picks
                    .iter()
                    .position(Option::is_none)
                    .expect("a free pick");
                ctx.picks[free] = Some(*m);
                if let Some(Terms::XMinionPicks {
                    extra,
                    fewer,
                    boost,
                    ..
                }) = terms
                {
                    // Blessed Audience [MEL]: the capacity points the oldest
                    // pick needs, paid with X.
                    let gained = match (boost, ctx.actor) {
                        (true, Some(a)) => ctx
                            .picks
                            .iter()
                            .flatten()
                            .map(|&q| self.capacity_boost_for(ctx.seat, a, q))
                            .max()
                            .unwrap_or(0),
                        _ => 0,
                    };
                    ctx.x = (free as u8 + 1 + fewer).saturating_sub(extra) + gained;
                }
                // Taunt the Caged Beast: its one pick made, on to the play.
                let pair_done = matches!(
                    terms,
                    Some(
                        Terms::TauntPair
                            | Terms::OptionalSecondTarget { .. }
                            | Terms::SecondTarget { .. }
                    )
                ) && free == 0;
                if !pair_done {
                    self.flow = Flow::PlayTerms {
                        ctx,
                        resume: Box::new(resume),
                    };
                    return;
                }
            }
            // Lord Aaron picked by a frenzy card's terms (Bloodlust): its
            // player chooses blood or pool now (LSJ 20060831).
            if frenzy_on_picks(ctx.card, ctx.mode) && self.toll_choice(&ctx) {
                self.flow = Flow::CostTerms {
                    ctx,
                    resume: Box::new(resume),
                    pending: None,
                    then: CostThen::AsPlayed,
                };
                return;
            }
            if let Flow::AsPlayed { .. } = resume {
                self.flow = resume;
                self.open_as_played(ctx, Flow::GameOver);
            } else {
                self.open_as_played(ctx, resume);
            }
            return;
        }
        if terms == Some(Terms::CommandPicks) {
            if let Choice::Slot(i) = choice {
                let card = self.state.seats[ctx.seat.index()].uncontrolled[*i as usize].card;
                let free = ctx
                    .commanded
                    .iter()
                    .position(Option::is_none)
                    .expect("a free name");
                ctx.commanded[free] = Some((*i, card));
                ctx.x = (free as u8 + 1).saturating_sub(command_more(&ctx));
                self.flow = Flow::PlayTerms {
                    ctx,
                    resume: Box::new(resume),
                };
                return;
            }
            if let Flow::AsPlayed { .. } = resume {
                self.flow = resume;
                self.open_as_played(ctx, Flow::GameOver);
            } else {
                self.open_as_played(ctx, resume);
            }
            return;
        }
        if let Some(Terms::XOwnAshCards(_) | Terms::XHandCards(_)) = terms {
            if let Choice::FindCard(card) = choice {
                let named = ctx.ash_names.iter().flatten().count();
                ctx.ash_names[named] = Some(*card);
                ctx.x = named as u8 + 1;
                self.flow = Flow::PlayTerms {
                    ctx,
                    resume: Box::new(resume),
                };
                return;
            }
            if let Flow::AsPlayed { .. } = resume {
                self.flow = resume;
                self.open_as_played(ctx, Flow::GameOver);
            } else {
                self.open_as_played(ctx, resume);
            }
            return;
        }
        if let Some(n) = ash_cards {
            // One name more, until n are named or none is left.
            let named = ctx.ash_names.iter().filter(|c| c.is_some()).count();
            if let Choice::FindCard(card) = choice {
                ctx.ash_names[named] = Some(*card);
                if named + 1 < n as usize {
                    self.flow = Flow::PlayTerms {
                        ctx,
                        resume: Box::new(resume),
                    };
                    return;
                }
            }
            if let Flow::AsPlayed { .. } = resume {
                self.flow = resume;
                self.open_as_played(ctx, Flow::GameOver);
            } else {
                self.open_as_played(ctx, resume);
            }
            return;
        }
        match choice {
            Choice::SetX(n) => ctx.x = *n,
            Choice::BurnInPlay { card } => ctx.burn = Some(CardId(*card)),
            Choice::UseAbility {
                source, ability, ..
            } => ctx.named_ability = Some((*source, *ability)),
            Choice::EmployFromHand { card, mode } => {
                ctx.named = Some((*card, *mode));
                // A blood share to choose next (Contraband [OBF]).
                let share = cards::lookup(ctx.card).is_some_and(|d| {
                    matches!(
                        d.modes[ctx.mode as usize].terms,
                        Some(Terms::EquipFromHand {
                            blood_share: true,
                            ..
                        })
                    )
                });
                if share && self.blood_share_max(ctx.seat, ctx.actor.expect("actor"), *card) > 0 {
                    self.flow = Flow::PlayTerms {
                        ctx,
                        resume: Box::new(resume),
                    };
                    return;
                }
                if matches!(terms, Some(Terms::StrikeFromHand(_)))
                    && cards::lookup(*card)
                        .is_some_and(|d| d.modes[*mode as usize].target.is_some())
                {
                    self.flow = Flow::PlayTerms {
                        ctx,
                        resume: Box::new(resume),
                    };
                    return;
                }
            }
            Choice::ChooseMinion(m) => ctx.chosen = Some(*m),
            Choice::ChooseCard(c)
                if matches!(
                    terms,
                    Some(Terms::OwnContestedCard | Terms::StrikeFromHand(_))
                ) =>
            {
                ctx.chosen_card = Some(CardId(*c))
            }
            Choice::ChooseDiscipline(d) => ctx.discipline = Some(*d),
            Choice::ChooseClan(k) => ctx.clan = Some(*k),
            Choice::ChooseSeat(s) => {
                ctx.ash = Some((*s, u16::MAX));
                self.flow = Flow::PlayTerms {
                    ctx,
                    resume: Box::new(resume),
                };
                return;
            }
            Choice::FindCard(card)
                if matches!(terms, Some(Terms::AnyCardName | Terms::NameInPlayOrAsh)) =>
            {
                ctx.ash_names[0] = Some(*card);
            }
            Choice::FindCard(card) => {
                let s = match (ctx.ash, terms, ctx.target) {
                    (Some((s, _)), ..) => s,
                    (None, Some(Terms::HoldCardOfTarget), Target::Seat(t)) => t,
                    (None, Some(Terms::PreyAshCard), _) => self.state.prey(ctx.seat),
                    (None, Some(Terms::OwnAshMinionCardBurnedSinceLastTurn), _) => ctx.seat,
                    _ => unreachable!("the ash heap chosen"),
                };
                ctx.ash = Some((s, *card));
            }
            // Redeem the Lost Soul: the burned vampire, by crypt card; Pressing
            // Flesh's imbued, in the heap chosen.
            Choice::AshVampire(card) => {
                let s = match (ctx.ash, terms) {
                    (Some((s, _)), _) => s,
                    (None, Some(Terms::PreyAshCard)) => self.state.prey(ctx.seat),
                    _ => ctx.seat,
                };
                ctx.ash = Some((s, *card));
                ctx.ash_crypt = matches!(
                    terms,
                    Some(Terms::AnyAshBurnedAlly | Terms::AnyAshPick(_) | Terms::PreyAshCard)
                );
                // The Eternal Mask: its blood next.
                if terms == Some(Terms::AnyAshUniqueVampireWithBlood) {
                    self.flow = Flow::PlayTerms {
                        ctx,
                        resume: Box::new(resume),
                    };
                    return;
                }
            }
            Choice::Slot(i) if terms == Some(Terms::PreySlot) => {
                let prey = self.state.prey(ctx.seat);
                let card = self.state.seats[prey.index()].uncontrolled[*i as usize].card;
                ctx.ash = Some((prey, card));
                ctx.commanded[0] = Some((*i, card));
            }
            Choice::Slot(i) if terms == Some(Terms::UncontrolledSourceAny) => {
                let (s, _) = ctx.ash.expect("the region chosen");
                let card = self.state.seats[s.index()].uncontrolled[*i as usize].card;
                ctx.commanded[0] = Some((*i, card));
            }
            Choice::Slot(i) => {
                let card = self.state.seats[ctx.seat.index()].uncontrolled[*i as usize].card;
                ctx.commanded[0] = Some((*i, card));
            }
            Choice::Pass => ctx.burn = None,
            other => unreachable!("illegal terms choice {other:?}"),
        }
        // The card just named may take reductions (Piper's ally,
        // Contraband's equipment; ANK 20230824, RTR 20070707).
        if ctx.named.is_some() && self.cost_choices(&ctx) {
            self.flow = Flow::CostTerms {
                ctx,
                resume: Box::new(resume),
                pending: None,
                then: CostThen::AsPlayed,
            };
            return;
        }
        // A nested play resumes the outer as-played stack it interrupted;
        // restore it so the new window stacks on top.
        if let Flow::AsPlayed { .. } = resume {
            self.flow = resume;
            self.open_as_played(ctx, Flow::GameOver);
        } else {
            self.open_as_played(ctx, resume);
        }
    }

    /// Open the as-played window of `ctx`: an ordered window over the other
    /// living Methuselahs, clockwise from the player. Nested inside another
    /// as-played window (a cancel being canceled), it stacks.
    fn open_as_played(&mut self, ctx: PlayCtx, resume: Flow) {
        let order: Vec<SeatId> = self
            .state
            .clockwise_from(ctx.seat)
            .into_iter()
            .filter(|&s| s != ctx.seat)
            .collect();
        let mut pending = PendingPlay {
            ctx,
            window: OrderedWindow::new(order),
            canceled: false,
            cost_paid: false,
        };
        self.opening = Some(ctx);
        // Andrew Stuart: the top card revealed as he plays a card requiring
        // his Discipline; requiring it too, the play canceled at once (LSJ
        // 20100728), its cost paid (RBK cancel-a-card), his blood burned.
        if let Some(m) = ctx.actor {
            for r in self.printed_riders(m, Hook::HostPlaysCard, None) {
                for e in r.effects {
                    let Effect::RevealTopCancels { disc, burn } = *e else {
                        unreachable!("not a play rider effect: {e:?}");
                    };
                    let uses = played_disciplines(ctx.card, ctx.mode)
                        .iter()
                        .any(|t| t.eq_ignore_ascii_case(disc));
                    if uses {
                        self.reveal_top(ctx.seat, false);
                    }
                    let top = self.state.seats[ctx.seat.index()].library.last().copied();
                    if uses && top.is_some_and(|c| cards::CardFilter::Discipline(disc).matches(c)) {
                        pending.canceled = true;
                        pending.cost_paid = true;
                        let own = Cause::Effect(Source::Minion(m));
                        self.caused(own, |e| e.state.burn_blood(m, burn));
                    }
                }
            }
        }
        // Vicissitude Poisoning: the cards on the minion playing it count
        // the plays requiring their Discipline, a canceled one too.
        if let Some(m) = ctx.actor {
            let tags = played_disciplines(ctx.card, ctx.mode);
            let fired: Vec<(CardId, &'static cards::Rider)> = self
                .state
                .card_riders(Hook::HostPlaysCard)
                .into_iter()
                .filter(|&(id, r)| {
                    self.state.cards[id.index()].present()
                        && self.state.cards[id.index()].bearer() == Some(m)
                        && !self.state.text_suppressed(id)
                        && r.requires.iter().all(|req| match *req {
                            Requirement::PlayedRequiresDiscipline(d) => {
                                tags.iter().any(|t| t.eq_ignore_ascii_case(d))
                            }
                            other => unreachable!("not a play rider requirement: {other:?}"),
                        })
                })
                .collect();
            for (id, r) in fired {
                for &e in r.effects {
                    self.apply_rider_effect(id, e, Hook::HostPlaysCard);
                }
            }
        }
        // Phased Motion Detector: as a vampire of the acting side plays an
        // action modifier (rules-digest D18), before any cancel (LSJ
        // 20100728).
        if let Some((m, a)) = ctx.actor.zip(self.action.as_ref()) {
            let acting_side = self.state.minions[a.acting.index()].owner;
            let modifier = self.state.minions[m.index()].owner == acting_side
                && self.state.minions[m.index()].is_vampire()
                && LIBRARY[ctx.card as usize]
                    .types
                    .contains(&crate::library::CardType::ActionModifier);
            let discs = played_disciplines(ctx.card, ctx.mode);
            let gives: Vec<(CardId, MinionId)> = self
                .state
                .in_play_layers()
                .filter_map(|l| match l.modifier {
                    cards::Modifier::BearerInterceptOnModifier(ds)
                        if modifier
                            && !a.modifier_intercepts.contains(&l.source)
                            && discs
                                .iter()
                                .any(|t| ds.iter().any(|d| t.eq_ignore_ascii_case(d))) =>
                    {
                        Some((l.source, self.state.cards[l.source.index()].bearer()?))
                    }
                    _ => None,
                })
                .collect();
            let a = self.action.as_mut().expect("action");
            for (card, bearer) in gives {
                a.modifier_intercepts.push(card);
                a.intercept_given.push((bearer, 1));
            }
        }
        // Veil of Darkness: a vampire's first card requiring a Discipline
        // this turn, canceled unpaid before anyone could answer (LSJ
        // 20100728, 20090213); not an ally playing as a vampire (LSJ
        // 20050606).
        if let Some(m) = ctx
            .actor
            .filter(|&m| self.state.minions[m.index()].is_vampire())
        {
            let discs = played_disciplines(ctx.card, ctx.mode);
            let turn = self.state.turn;
            let first = !discs.is_empty()
                && self.state.minions[m.index()].discipline_card_turn != Some(turn);
            if !discs.is_empty() {
                self.state.minions[m.index()].discipline_card_turn = Some(turn);
            }
            let veil = self.state.in_play_layers().find_map(|l| match l.modifier {
                cards::Modifier::FirstDisciplineCardRevealsTop { disc, burn } => Some((disc, burn)),
                _ => None,
            });
            if let Some((disc, burn)) = veil.filter(|_| first && !self.state.gehenna_immune(m)) {
                let seat = self.state.minions[m.index()].owner;
                self.reveal_top(seat, false);
                let top = self.state.seats[seat.index()].library.last().copied();
                let master =
                    top.is_some_and(|c| LIBRARY[c as usize].types.contains(&CardType::Master));
                if master {
                    pending.canceled = true;
                    pending.cost_paid = false;
                    if discs.iter().any(|t| t.eq_ignore_ascii_case(disc)) {
                        let own = Cause::Effect(Source::Minion(m));
                        self.caused(own, |e| e.state.burn_blood(m, burn));
                    }
                }
            }
        }
        // Two Wrongs: the next card that would change the bleed's target,
        // canceled as it is played, its cost paid (RBK cancel-a-card).
        let redirects = cards::mode_redirects_bleed(ctx.card, ctx.mode);
        if let Some(a) = self
            .action
            .as_mut()
            .filter(|a| a.redirect_shield && redirects)
        {
            a.redirect_shield = false;
            pending.canceled = true;
            pending.cost_paid = true;
        }
        // Blood of Sandman [THA]: a reaction card its locked host plays,
        // canceled as played, its cost paid (ANK 20260216); a card the
        // acting minion plays is a modifier, not a reaction.
        if ctx.actor.is_some_and(|m| {
            self.state.minions[m.index()].locked
                && self.action.as_ref().is_none_or(|a| a.acting != m)
                && LIBRARY[ctx.card as usize]
                    .types
                    .contains(&CardType::Reaction)
                && self
                    .state
                    .bears(m, cards::Modifier::HostReactionsCanceledWhileLocked)
        }) {
            pending.canceled = true;
            pending.cost_paid = true;
        }
        // Canceled as it is played, before anyone could answer (Andrew
        // Stuart, Veil of Darkness, Two Wrongs): settled at once, nothing
        // being played any more; an open stack's window goes on.
        if pending.canceled {
            self.settle_canceled(pending.ctx, pending.cost_paid);
            self.opening = None;
            if std::mem::take(&mut self.ousted_during_play) {
                return;
            }
            if !matches!(self.flow, Flow::AsPlayed { .. }) {
                self.flow = resume;
            }
            return;
        }
        self.opening = None;
        let flow = std::mem::replace(&mut self.flow, Flow::GameOver);
        match flow {
            Flow::AsPlayed { mut stack, resume } => {
                // Dark Influences: a cancel of another Methuselah's minion
                // card is canceled unpaid, the shield burned instead.
                if let Some(shield) = self.cancel_shield(&stack, &pending.ctx) {
                    pending.canceled = true;
                    pending.cost_paid = false;
                    self.burn_card_in_play(shield);
                }
                stack.push(pending);
                self.flow = Flow::AsPlayed { stack, resume };
            }
            _ => {
                self.flow = Flow::AsPlayed {
                    stack: vec![pending],
                    resume: Box::new(resume),
                }
            }
        }
    }

    /// The Dark Influences in play a cancel `ctx` of the stack's top card
    /// runs into: the canceled card a minion card of another Methuselah
    /// than the canceling one.
    fn cancel_shield(&self, stack: &[PendingPlay], ctx: &PlayCtx) -> Option<CardId> {
        let below = stack.last()?;
        let cancels = cards::lookup(ctx.card).is_some_and(|d| {
            d.modes[ctx.mode as usize]
                .effects
                .iter()
                .any(|e| matches!(e, Effect::CancelPlayed { .. }))
        });
        let t = LIBRARY[below.ctx.card as usize].types;
        let minion_card = !t.contains(&CardType::Master) && !t.contains(&CardType::Event);
        if !cancels || !minion_card || below.ctx.seat == ctx.seat {
            return None;
        }
        (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .find(|&c| {
                self.state.cards[c.index()].present()
                    && cards::lookup(self.state.cards[c.index()].card)
                        .is_some_and(|d| d.modes[0].effects.contains(&Effect::CancelShield))
            })
    }

    /// The as-played window admits cancels, and wakes during an action
    /// (rules-qa 2.4; the Wake mode lists CardAsPlayed among its windows).
    pub(crate) fn as_played_request(&self, stack: &[PendingPlay]) -> Option<DecisionRequest> {
        let top = stack.last().expect("as-played stack");
        let seat = top.window.current()?;
        let mut options = vec![Choice::Pass];
        // A stored card's use is no card played: only its own text cancels
        // it (LSJ 20010716, ANK 20221011).
        if !self.used_store(top.ctx.from) {
            options.extend(self.play_options(seat, &[Window::CardAsPlayed], Some(&top.ctx)));
        }
        // "The blocking minion's controller can burn 1 pool to cancel this
        // card as it is played" (True Love's Face [OBF][PRE]): a last pool
        // too, a cost (Default readings; rules-qa 101.3).
        if let Some(n) = cards::lookup(top.ctx.card).and_then(|d| {
            d.modes[top.ctx.mode as usize]
                .effects
                .iter()
                .find_map(|e| match e {
                    Effect::CancelableForPool(n) => Some(*n),
                    _ => None,
                })
        }) {
            let blocker_seat = self.action.as_ref().and_then(|a| match a.state {
                crate::actions::ActionState::Attempt(m) => {
                    Some(self.state.minions[m.index()].owner)
                }
                _ => None,
            });
            if blocker_seat == Some(seat) && self.state.seats[seat.index()].pool >= n as i32 {
                options.push(Choice::PayToCancel);
            }
        }
        // "The blocking minion can burn 1 blood or life to cancel this card
        // as it is played" (Crocodile's Tongue): while it has them.
        if let Some(n) = cards::lookup(top.ctx.card).and_then(|d| {
            d.modes[top.ctx.mode as usize]
                .effects
                .iter()
                .find_map(|e| match e {
                    Effect::CancelableForBlockerBlood(n) => Some(*n),
                    _ => None,
                })
        }) {
            if let Some(m) = self.action.as_ref().and_then(|a| match a.state {
                crate::actions::ActionState::Attempt(m) => Some(m),
                _ => None,
            }) {
                if self.state.minions[m.index()].owner == seat
                    && self.state.minions[m.index()].blood >= n
                {
                    options.push(Choice::PayToCancel);
                }
            }
        }
        // "Their controller can burn 2 pool to cancel this card as it is
        // played" (Golconda: Inner Peace): the target vampire's controller.
        if let (Some(n), Target::Minion(t)) = (
            cards::lookup(top.ctx.card).and_then(|d| {
                d.modes[top.ctx.mode as usize]
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::CancelableForPoolByTargetController(n) => Some(*n),
                        _ => None,
                    })
            }),
            top.ctx.target,
        ) {
            if self.state.minions[t.index()].owner == seat
                && self.state.seats[seat.index()].pool >= n as i32
            {
                options.push(Choice::PayToCancel);
            }
        }
        // "Any Methuselah can cancel this card as it is played by burning 2
        // pool (the cost of this card is not paid in that case)" (Personal
        // Involvement).
        if let Some(n) = cards::lookup(top.ctx.card).and_then(|d| {
            d.modes[top.ctx.mode as usize]
                .effects
                .iter()
                .find_map(|e| match e {
                    Effect::CancelableForPoolByAny(n) => Some(*n),
                    _ => None,
                })
        }) {
            if self.state.seats[seat.index()].pool >= n as i32 {
                options.push(Choice::PayToCancel);
            }
        }
        // "They can discard two combat cards to cancel this card as it is
        // played" (Target Vitals): the opposing minion's controller.
        if let Some(n) = cards::lookup(top.ctx.card).and_then(|d| {
            d.modes[top.ctx.mode as usize]
                .effects
                .iter()
                .find_map(|e| match e {
                    Effect::CancelableByDiscardingCombat(n) => Some(*n),
                    _ => None,
                })
        }) {
            let opposing_seat = self.combat.as_ref().and_then(|c| {
                let i = c.side_of_minion(top.ctx.actor?)?;
                Some(c.sides[1 - i].seat)
            });
            let combat_cards = self.state.seats[seat.index()]
                .hand
                .iter()
                .filter(|&&c| LIBRARY[c as usize].types.contains(&CardType::Combat))
                .count();
            if opposing_seat == Some(seat) && combat_cards >= n as usize {
                options.push(Choice::PayToCancel);
            }
        }
        // Abilities cancelling a card as it is played (The Vozhd of
        // Gravesend: a strike card of the minion opposing it); none for a
        // stored card's use.
        let stored_use = self.used_store(top.ctx.from);
        options.extend(
            self.ability_options(seat, Window::CardAsPlayed)
                .into_iter()
                .filter(|_| !stored_use)
                .filter(|o| match *o {
                    Choice::UseAbility {
                        source, ability, ..
                    } => {
                        let mode = source.mode(&self.state, ability);
                        (!mode.requires.contains(&Requirement::PlayedStrikeByOpponent)
                            || self.played_strike_by_opponent(source, &top.ctx))
                            && mode.requires.iter().all(|r| match *r {
                                Requirement::PlayedFrenzyOnYour(clan) => {
                                    self.played_frenzy_on(seat, clan, &top.ctx)
                                }
                                Requirement::PlayedFrenzyOnHost => {
                                    let host = self.state.cards[source.card().index()].host;
                                    let p = &top.ctx;
                                    host.is_some_and(|h| {
                                        !self.frenzy_cancel_barred(h)
                                            && self.frenzy_on_all(p).contains(&h)
                                    })
                                }
                                Requirement::PlayedLabeledByOpponent(labels) => {
                                    self.played_labeled_by_opponent(source, labels, &top.ctx)
                                }
                                Requirement::PlayedCombatByOpponent => {
                                    self.played_combat_by_opponent(source, &top.ctx)
                                }
                                Requirement::HostBloodAtLeastPlayedCost => {
                                    let (pool, blood) = self.play_cost(&top.ctx);
                                    let host = match source {
                                        AbilitySource::Vampire(m) => Some(m),
                                        AbilitySource::Card(c) => {
                                            self.state.cards[c.index()].bearer()
                                        }
                                    };
                                    host.is_some_and(|h| {
                                        i32::from(self.state.minions[h.index()].blood)
                                            >= pool.max(0) + i32::from(blood)
                                    })
                                }
                                Requirement::PlayedActionCardAtYour(label) => {
                                    cards::played_action_card_at(&self.state, seat, label, &top.ctx)
                                }
                                _ => true,
                            })
                    }
                    _ => true,
                }),
        );
        // A card an ability canceled is canceled: no cancel of it again
        // (Santaleous, Khalu).
        if top.canceled {
            let cancel = |m: &cards::ModeDef| {
                m.effects
                    .iter()
                    .any(|e| matches!(e, Effect::CancelPlayed { .. }))
            };
            options.retain(|o| match *o {
                Choice::UseAbility {
                    source, ability, ..
                } => !cancel(source.mode(&self.state, ability)),
                Choice::Play { card, mode, .. } => {
                    let c = self.virtual_hand(seat)[card as usize].0;
                    !cards::lookup(c).is_some_and(|d| cancel(&d.modes[mode as usize]))
                }
                Choice::PayToCancel => false,
                _ => true,
            });
        }
        Some(DecisionRequest::new(
            seat,
            WindowLabel::CardAsPlayed,
            options,
        ))
    }

    /// Is the card being played a frenzy card (a frenzy mode, Deep Song
    /// [ANI], or the Frenzy label) on a vampire of `clan` that `seat`
    /// controls, its target or its player (Meditative Grove)?
    fn played_frenzy_on(&self, seat: SeatId, clan: &str, ctx: &PlayCtx) -> bool {
        self.frenzy_on_all(ctx).into_iter().any(|m| {
            let v = &self.state.minions[m.index()];
            v.owner == seat && v.clan() == Some(clan)
        })
    }

    /// The pool a played card costs before reductions: its printed cost, X
    /// chosen as played for an X cost (Secret Horde), Burden the Mind's
    /// toll.
    pub(super) fn played_pool_cost(&self, ctx: &PlayCtx) -> i32 {
        let effects = cards::lookup(ctx.card).map_or(&[][..], |d| {
            d.modes
                .get(ctx.mode as usize)
                .map_or(&[][..], |m| m.effects)
        });
        let pool = cards::pool_cost(&self.state, ctx.seat, ctx.card, ctx.target)
            + self.unlock_toll(effects, ctx.actor, ctx.target, None, &ctx.picks);
        if LIBRARY[ctx.card as usize].pool_cost == crate::library::Cost::X {
            pool + ctx.x as i32
        } else {
            pool
        }
    }

    /// Every minion the frenzy card being played is played on: the
    /// minions it chose (Bloodlust; rules-qa 28.11), else `frenzy_on`'s.
    pub(super) fn frenzy_on_all(&self, p: &PlayCtx) -> Vec<MinionId> {
        if frenzy_on_picks(p.card, p.mode) {
            return p.picks.iter().flatten().copied().collect();
        }
        self.frenzy_on(p.card, p.mode, p.actor, p.target)
            .into_iter()
            .collect()
    }

    /// `m` cannot cancel frenzy cards this combat (Taming the Beast).
    pub(super) fn frenzy_cancel_barred(&self, m: MinionId) -> bool {
        self.combat.as_ref().is_some_and(|c| {
            c.side_of_minion(m)
                .is_some_and(|i| c.sides[i].no_frenzy_cancel)
        })
    }

    /// The minion a card with no target is aimed at: a combat card's
    /// opposing combatant, a reaction's acting minion.
    pub(super) fn aimed_at(&self, card: u16, actor: Option<MinionId>) -> Option<MinionId> {
        let types = LIBRARY[card as usize].types;
        if let (Some(c), Some(m)) = (self.combat.as_ref(), actor) {
            if types.contains(&CardType::Combat) {
                if let Some(o) = c.opponent_of(m) {
                    return Some(o);
                }
            }
        }
        self.action
            .as_ref()
            .filter(|a| types.contains(&CardType::Reaction) && actor != Some(a.acting))
            .map(|a| a.acting)
    }

    /// The minion a frenzy card is played on: the one it targets, chooses
    /// or affects (LSJ 20051113) — the opposing minion for a combat card
    /// affecting it (Terror Frenzy; ANK 20220409), else its player's own.
    /// None for a card that is no frenzy card.
    pub(crate) fn frenzy_on(
        &self,
        card: u16,
        mode: u8,
        actor: Option<MinionId>,
        target: Target,
    ) -> Option<MinionId> {
        let effects = cards::lookup(card).map_or(&[][..], |d| d.modes[mode as usize].effects);
        let frenzy = LIBRARY[card as usize].labels.contains(&Label::Frenzy)
            || effects.contains(&Effect::Frenzy);
        if !frenzy {
            return None;
        }
        // Brujah Frenzy: the acting Brujah, "frenzied whilst performing"
        // its action (LSJ 20000814), not the minion it fights.
        if effects.contains(&Effect::FailsIntoCombatWithTarget) {
            return self.action.as_ref().map(|a| a.acting);
        }
        if let Target::Minion(m) = target {
            return Some(m);
        }
        let on_opponent = effects.iter().any(|e| {
            matches!(
                e,
                Effect::OpposingRestraint { .. }
                    | Effect::OpposingCombatCardsCost(_)
                    | Effect::OpposingTakesMoreThisCombat(_)
            )
        });
        match (on_opponent, self.combat.as_ref(), actor) {
            (true, Some(c), Some(m)) => c.opponent_of(m),
            _ => actor,
        }
    }

    pub(crate) fn as_played_apply(
        &mut self,
        mut stack: Vec<PendingPlay>,
        resume: Box<Flow>,
        choice: &Choice,
    ) {
        match choice {
            Choice::Pass => {
                stack.last_mut().expect("as-played stack").window.pass();
                self.flow = Flow::AsPlayed { stack, resume };
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let seat = stack
                    .last()
                    .and_then(|p| p.window.current())
                    .expect("as-played impulse holder");
                // The play voids prior passes on the window it interrupts.
                stack.last_mut().expect("as-played stack").window.play();
                self.flow = Flow::AsPlayed { stack, resume };
                self.announce_play(seat, *card, *mode, *actor, *target, Flow::GameOver);
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                // Watenda: the card's cost as its player pays it, in blood.
                if source
                    .mode(&self.state, *ability)
                    .effects
                    .contains(&Effect::HostBurnBloodPlayedCost)
                {
                    let (pool, blood) = self.play_cost(&stack.last().expect("as-played stack").ctx);
                    let n = (pool.max(0) + i32::from(blood)) as u8;
                    if let AbilitySource::Vampire(h) = *source {
                        let by = Cause::Effect(crate::notes::Source::Minion(h));
                        self.caused(by, |e| e.state.burn_blood(h, n));
                    }
                }
                let top = stack.last_mut().expect("as-played stack");
                let seat = top.window.current().expect("as-played impulse holder");
                top.window.play();
                // "Cancel a card as it is played": the play below is
                // canceled, settled as the window closes.
                if let Some(refund) =
                    source
                        .mode(&self.state, *ability)
                        .effects
                        .iter()
                        .find_map(|e| match e {
                            Effect::CancelPlayed { refund } => Some(*refund),
                            _ => None,
                        })
                {
                    top.canceled = true;
                    top.cost_paid = !refund;
                    let caller = political_caller(&top.ctx);
                    self.canceler_toll(seat, caller);
                }
                // Resilient Mind: its vampire immune to the card played.
                if source
                    .mode(&self.state, *ability)
                    .effects
                    .contains(&Effect::HostImmuneToPlayed)
                {
                    let copy = *top.ctx.copy;
                    if let Some(h) = self.state.cards[source.card().index()]
                        .host
                        .filter(|_| copy != crate::copies::CopyId::NONE)
                    {
                        self.state.immune_to.0.push((copy, h));
                    }
                }
                // "That Methuselah gains another master phase action"
                // (Bleeding the Vine), as Wash's.
                if source
                    .mode(&self.state, *ability)
                    .effects
                    .contains(&Effect::CanceledGetsMasterAction)
                {
                    let t = top.ctx.seat;
                    let out_of_turn = cards::lookup(top.ctx.card).is_some_and(|d| d.out_of_turn);
                    let seat = &mut self.state.seats[t.index()];
                    if out_of_turn {
                        seat.mpa_next += 1;
                    } else {
                        seat.mpa += 1;
                    }
                }
                let flow = Flow::AsPlayed { stack, resume };
                if !self.use_ability(seat, *source, *ability, *actor, *target, flow.clone()) {
                    self.flow = flow;
                }
            }
            Choice::PayToCancel
                if cards::lookup(stack.last().expect("as-played stack").ctx.card).is_some_and(
                    |d| {
                        let ctx = &stack.last().expect("as-played stack").ctx;
                        d.modes[ctx.mode as usize]
                            .effects
                            .iter()
                            .any(|e| matches!(e, Effect::CancelableByDiscardingCombat(_)))
                    },
                ) =>
            {
                // Target Vitals: two combat cards of their choice discarded.
                let top = stack.last_mut().expect("as-played stack");
                let n = cards::lookup(top.ctx.card)
                    .and_then(|d| {
                        d.modes[top.ctx.mode as usize]
                            .effects
                            .iter()
                            .find_map(|e| match e {
                                Effect::CancelableByDiscardingCombat(n) => Some(*n),
                                _ => None,
                            })
                    })
                    .expect("a cancel by discarding");
                let seat = top.window.current().expect("as-played impulse holder");
                top.window.play();
                top.canceled = true;
                // Its cost still paid, a surcharge included (PIB 20121031).
                top.cost_paid = true;
                self.interrupts.push(Interrupt::DiscardChosen {
                    seat,
                    left: n,
                    done: 0,
                    of: Some(cards::CardFilter::Type(CardType::Combat)),
                    optional: false,
                    hold: false,
                });
                self.flow = Flow::AsPlayed { stack, resume };
            }
            Choice::PayToCancel => {
                let top = stack.last_mut().expect("as-played stack");
                // Crocodile's Tongue: the blocking minion's blood or life.
                let blocker = cards::lookup(top.ctx.card).and_then(|d| {
                    d.modes[top.ctx.mode as usize]
                        .effects
                        .iter()
                        .find_map(|e| match e {
                            Effect::CancelableForBlockerBlood(n) => Some(*n),
                            _ => None,
                        })
                });
                if let Some(n) = blocker {
                    top.window.play();
                    top.canceled = true;
                    let m = match self.action.as_ref().map(|a| a.state) {
                        Some(crate::actions::ActionState::Attempt(m)) => m,
                        _ => unreachable!("a blocking minion"),
                    };
                    let canceled = Cause::Cost(Source::Played {
                        card: top.ctx.card,
                        copy: *top.ctx.copy,
                    });
                    self.caused(canceled, |e| e.state.burn_blood(m, n));
                    let v = &self.state.minions[m.index()];
                    if v.is_ally() && v.blood == 0 {
                        self.lifeless(m);
                    }
                    self.flow = Flow::AsPlayed { stack, resume };
                    return;
                }
                let n = cards::lookup(top.ctx.card)
                    .and_then(|d| {
                        d.modes[top.ctx.mode as usize]
                            .effects
                            .iter()
                            .find_map(|e| match e {
                                Effect::CancelableForPool(n)
                                | Effect::CancelableForPoolByTargetController(n)
                                | Effect::CancelableForPoolByAny(n) => Some(*n),
                                _ => None,
                            })
                    })
                    .expect("a cancel for pool");
                let seat = top.window.current().expect("as-played impulse holder");
                top.window.play();
                top.canceled = true;
                // Personal Involvement: its own cost not paid then.
                if cards::lookup(top.ctx.card).is_some_and(|d| {
                    d.modes[top.ctx.mode as usize]
                        .effects
                        .iter()
                        .any(|e| matches!(e, Effect::CancelableForPoolByAny(_)))
                }) {
                    top.cost_paid = false;
                }
                let canceled = Cause::Cost(Source::Played {
                    card: top.ctx.card,
                    copy: *top.ctx.copy,
                });
                self.caused(canceled, |e| e.pay_pool_for_ability(seat, n as i32));
                // Its last pool, one Methuselah left: the game over, not
                // resumed (Golconda's cancel has no action to end it).
                if self.state.living() <= 1 {
                    return;
                }
                self.flow = Flow::AsPlayed { stack, resume };
            }
            other => unreachable!("illegal as-played choice {other:?}"),
        }
    }

    /// Is the card being played one of `labels` (a grapple, an aim) played
    /// by the minion opposing `source`'s bearer in combat (Sword of the
    /// Archangel, Joumlon's Axe), or the vampire whose ability it is
    /// (Michaela)?
    fn played_labeled_by_opponent(
        &self,
        source: AbilitySource,
        labels: &[Label],
        ctx: &PlayCtx,
    ) -> bool {
        let kind = labels
            .iter()
            .any(|l| LIBRARY[ctx.card as usize].labels.contains(l));
        let host = match source {
            AbilitySource::Card(c) => self.state.cards[c.index()].bearer(),
            AbilitySource::Vampire(m) => Some(m),
        };
        kind && self
            .combat
            .as_ref()
            .zip(host)
            .is_some_and(|(cb, h)| cb.opponent_of(h).is_some_and(|o| ctx.actor == Some(o)))
    }

    /// The card played (`ctx`) is played as a combat card (its mode's
    /// windows all combat ones, rules-digest D18) by the minion opposing
    /// `source`'s user (Asguresh).
    fn played_combat_by_opponent(&self, source: AbilitySource, ctx: &PlayCtx) -> bool {
        let host = match source {
            AbilitySource::Card(c) => self.state.cards[c.index()].bearer(),
            AbilitySource::Vampire(m) => Some(m),
        };
        let combat = LIBRARY[ctx.card as usize].types.contains(&CardType::Combat)
            && cards::lookup(ctx.card)
                .and_then(|d| d.modes.get(ctx.mode as usize))
                .is_some_and(|m| m.windows.iter().all(|w| w.is_combat()));
        combat
            && self
                .combat
                .as_ref()
                .zip(host)
                .is_some_and(|(cb, h)| cb.opponent_of(h).is_some_and(|o| ctx.actor == Some(o)))
    }

    /// The card played (`ctx`) is a strike card of the minion opposing
    /// `source`'s host in its combat (The Vozhd of Gravesend).
    fn played_strike_by_opponent(&self, source: AbilitySource, ctx: &PlayCtx) -> bool {
        let host = match source {
            AbilitySource::Card(c) => self.state.cards[c.index()].bearer(),
            AbilitySource::Vampire(m) => Some(m),
        };
        host.is_some_and(|h| self.strike_card_against(h, ctx))
    }

    /// `ctx` plays an aim, frenzy or grapple card for the minion opposing
    /// `m` in combat (Bollix [pre]).
    pub(crate) fn aim_frenzy_grapple_against(&self, m: MinionId, ctx: &PlayCtx) -> bool {
        let Some(cb) = self.combat.as_ref() else {
            return false;
        };
        let Some(i) = cb.side_of_minion(m) else {
            return false;
        };
        let labels = LIBRARY[ctx.card as usize].labels;
        let frenzy = cards::lookup(ctx.card).is_some_and(|d| {
            d.modes
                .get(ctx.mode as usize)
                .is_some_and(|md| md.effects.contains(&Effect::Frenzy))
        });
        ctx.actor == Some(cb.sides[1 - i].minion)
            && (frenzy
                || [Label::Aim, Label::Frenzy, Label::Grapple]
                    .iter()
                    .any(|l| labels.contains(l)))
    }

    /// `ctx` plays, for `m`'s combat opponent, a card restricting `m`'s
    /// strikes (Groundfighting): hand strikes only (Immortal Grapple), no
    /// dodge or no combat ends (Sanguine Entrapment, rules-qa 77.9), no
    /// equipment while `m` is armed (Drawing Out the Beast), or `m`'s strike
    /// card it cancels barred (Shape Mastery); not range, undodgeable
    /// strikes, strike counts, equipment or Disciplines (LSJ 20050221).
    pub(crate) fn restricts_strikes_of(&self, m: MinionId, ctx: &PlayCtx) -> bool {
        let Some(cb) = self.combat.as_ref() else {
            return false;
        };
        let Some(i) = cb.side_of_minion(m) else {
            return false;
        };
        let armed = self
            .state
            .holds_a(m, cards::Holding::Label(crate::library::Label::Weapon));
        // Shape Mastery canceling this minion's strike card, it barred for
        // the action (LSJ 20050224-2).
        let below = match &self.flow {
            Flow::AsPlayed { stack, .. } if stack.last().is_some_and(|p| p.ctx == *ctx) => {
                stack.len().checked_sub(2).map(|k| &stack[k].ctx)
            }
            _ => None,
        };
        let strike_barred =
            below.is_some_and(|b| b.actor == Some(m) && is_strike_mode(b.card, b.mode));
        ctx.actor == Some(cb.sides[1 - i].minion)
            && cards::lookup(ctx.card).is_some_and(|d| {
                d.modes.get(ctx.mode as usize).is_some_and(|md| {
                    md.effects.iter().any(|e| match e {
                        Effect::BarCanceledForActorThisAction => strike_barred,
                        Effect::OnlyHandStrikes
                        | Effect::OpposingNoDodgeThisRound
                        | Effect::OpposingNoCombatEndsThisRound
                        | Effect::OpposingNoStrikeCardsThisCombat => true,
                        Effect::DrawOutBeast { .. } => armed,
                        _ => false,
                    })
                })
            })
    }

    /// The card played (`ctx`) is a grapple card of the minion opposing `m`
    /// in its combat.
    pub(crate) fn grapple_card_against(&self, m: MinionId, ctx: &PlayCtx) -> bool {
        let Some(cb) = self.combat.as_ref() else {
            return false;
        };
        let Some(i) = cb.side_of_minion(m) else {
            return false;
        };
        LIBRARY[ctx.card as usize].labels.contains(&Label::Grapple)
            && ctx.actor == Some(cb.sides[1 - i].minion)
    }

    /// The card played (`ctx`) is a strike card (at strike declaration or
    /// the maneuver, Slam) of the minion in combat with `m` (Anticipation
    /// [AUS]).
    pub(crate) fn strike_card_against(&self, m: MinionId, ctx: &PlayCtx) -> bool {
        let Some(cb) = self.combat.as_ref() else {
            return false;
        };
        let Some(i) = cb.side_of_minion(m) else {
            return false;
        };
        is_strike_mode(ctx.card, ctx.mode) && ctx.actor == Some(cb.sides[1 - i].minion)
    }

    /// The top as-played window closed: resolve (or discard) that play, then
    /// continue beneath it. A play canceled by the one just resolved is
    /// settled immediately: nothing is "being played" any more.
    pub(crate) fn as_played_advance(&mut self, mut stack: Vec<PendingPlay>, resume: Box<Flow>) {
        let top = stack.pop().expect("as-played stack");
        debug_assert!(top.window.is_closed());
        let mut declared_action = false;
        let had_combat = self.combat.is_some();
        self.as_played_resolving(&stack);
        if top.canceled {
            self.settle_canceled(top.ctx, top.cost_paid);
        } else {
            declared_action = self.resolve_play(top.ctx, &mut stack);
        }
        while stack.last().is_some_and(|p| p.canceled) {
            let p = stack.pop().expect("canceled play");
            self.as_played_resolving(&stack);
            self.settle_canceled(p.ctx, p.cost_paid);
        }
        self.in_as_played = false;
        // Resolution may have ousted the player (pool paid down to 0), in
        // which case the flow already moved on and must not be resumed; a
        // resolved action card has opened its action instead.
        if self.ousted_during_play {
            self.ousted_during_play = false;
            self.state.pre_woken.clear();
            // The stack dropped with the oust: its window closed.
            self.as_played_closed();
            return;
        }
        if declared_action {
            debug_assert!(stack.is_empty());
            return;
        }
        if stack.is_empty() {
            // No action declared: a wake for it is gone.
            self.state.pre_woken.clear();
            // A play that opened a new combat (Follow the Blood, Hidden
            // Lurker, Fast Reaction) has already moved the flow to Combat.
            if !(!had_combat && self.combat.is_some()) {
                self.flow = *resume;
            }
        } else {
            self.flow = Flow::AsPlayed { stack, resume };
        }
    }

    /// A card of the as-played stack about to resolve or settle, `stack`
    /// the cards below it: in their window, its draws wait; the last
    /// one's window closed, those held in it come before it resolves
    /// (rules-qa 110.1).
    fn as_played_resolving(&mut self, stack: &[PendingPlay]) {
        if stack.is_empty() {
            self.as_played_closed();
        } else {
            self.in_as_played = true;
        }
    }

    /// The as-played windows closed: the replacements held in them drawn,
    /// then the extra draws that wait on them offered.
    fn as_played_closed(&mut self) {
        self.in_as_played = false;
        self.release_held(Release::AsPlayedWindow);
        for (s, source, replaces, group) in std::mem::take(&mut self.window_draws) {
            self.offer_extra_draw(s, source, replaces, group);
        }
    }

    /// Lord Ephraim Wainwright: after an action card he plays, played or
    /// canceled (ANK 20190104), a library copy may go to the ash heap.
    pub(super) fn may_mill_copy(&mut self, ctx: &PlayCtx) {
        let Some(m) = ctx.actor else {
            return;
        };
        let pc = crate::state::PrintedCtx {
            card: Some((ctx.card, ctx.mode)),
            ..Default::default()
        };
        if cards::CardFilter::ActionCard.matches(ctx.card)
            && self
                .state
                .printed_mod(m, cards::Stat::MillsPlayedActionCopy, pc)
                > 0
        {
            self.interrupts.push(Interrupt::MayMillCopy {
                seat: ctx.seat,
                minion: m,
                card: ctx.card,
            });
        }
    }

    /// A canceled card was still played (spec §1.8.3): to its owner's ash
    /// heap and replaced (§1.9.3), not from a Fleshforge Chamber (rules-qa
    /// 37.1); a stored card's use back to its store.
    /// Costs are paid at resolution (§1.7.1): only a "still paid" cancel
    /// (Meditative Grove) pays a non-action card's now, surcharges included
    /// (ANK 20260216), the reductions announced with it taken (rules-qa
    /// 101.1).
    fn settle_canceled(&mut self, ctx: PlayCtx, cost_paid: bool) {
        self.note_play(&ctx, true, true);
        if LIBRARY[ctx.card as usize].labels.contains(&Label::Gehenna) {
            self.gehenna_played(ctx.seat, None);
        }
        if cards::is_investment(ctx.card) {
            self.investment_played(ctx.seat, None);
        }
        let action_card = cards::lookup(ctx.card).is_some_and(|d| {
            d.modes[ctx.mode as usize]
                .effects
                .iter()
                .any(|e| matches!(e, Effect::DeclareAction(_)))
        });
        if action_card {
            self.may_mill_copy(&ctx);
            // Spirit Marionette [OBE]: the next action's card canceled, the
            // minion still returns (RTR 20020501).
            self.next_action_ended();
        }
        if cost_paid && !action_card {
            let mut pool = cards::pool_cost(&self.state, ctx.seat, ctx.card, ctx.target);
            // Less the playing minion's printed reductions, as at resolution
            // (Roger de Camden, Ragnar Nordstrom) — not a card naming
            // another's (Piper): those are the named card's.
            let names =
                cards::lookup(ctx.card).is_some_and(|d| names_another(&d.modes[ctx.mode as usize]));
            let mut blood_off = if names {
                0
            } else {
                self.printed_off_play(&ctx, &mut pool)
            };
            // Paid, so Nergal's reduction is spent (advanced rules §1.8.3).
            if !names {
                let blood =
                    cards::blood_cost(&self.state, ctx.card, ctx.x).saturating_sub(blood_off);
                let once = self.once_off_amount(&ctx, blood);
                blood_off += once;
                self.spend_once_cost_off(&ctx, once);
            }
            let canceled = Cause::Cost(Source::Played {
                card: ctx.card,
                copy: *ctx.copy,
            });
            self.caused(canceled, |e| {
                if !names {
                    e.take_announced(&ctx, &mut pool, &mut blood_off, true);
                }
                let toll = e.frenzy_toll_due(&ctx, blood_off).0;
                e.state.seats[ctx.seat.index()].lose_pool(pool.max(0) + toll);
                e.pay_play_blood(&ctx, blood_off);
                e.pay_play_conviction(&ctx);
            });
        }
        // "Remove this card from the game, even if … canceled"
        // (Reinforcements).
        if self.used_store(ctx.from) {
            self.back_to_store(&ctx);
        } else if self.played_from_removing_store(ctx.from) {
            let owner = self.played_card_owner(ctx.seat, ctx.from);
            self.state.seats[owner.index()]
                .removed
                .put(ctx.card, *ctx.copy);
        } else if cards::removed_once_played(ctx.card, ctx.mode) {
            self.state.seats[ctx.seat.index()]
                .removed
                .put(ctx.card, *ctx.copy);
        } else {
            let owner = self.played_card_owner(ctx.seat, ctx.from);
            self.state.seats[owner.index()].ash.put(ctx.card, *ctx.copy);
            self.offer_aim_store(&ctx);
        }
        if ctx.from.is_none() {
            let held_before = self.state.seats[ctx.seat.index()].held;
            let taken = self.replacements_taken(ctx.seat, None, 1) > 0;
            self.replace_played(ctx.seat, None);
            let extra = self.extra_draws(&ctx, false);
            self.offer_extra_draws(ctx.seat, extra, held_before, taken);
        }
        self.others_master_draws(&ctx);
        // Victor Donaldson: his Methuselah's canceled card back to the
        // library, if they will — once it is replaced.
        let pc = crate::state::PrintedCtx {
            card: Some((ctx.card, ctx.mode)),
            ..Default::default()
        };
        if let Some(m) = self
            .state
            .minions_of(ctx.seat)
            .find(|&m| self.state.printed_mod(m, cards::Stat::RecyclesCanceled, pc) > 0)
        {
            self.interrupts.push(Interrupt::MayRecycleCanceled {
                seat: ctx.seat,
                minion: m,
                card: ctx.card,
            });
        }
    }

    /// An aim card its bearer just used, resolved or canceled, now in the
    /// ash heap: its player may move it onto the Light Intensifying Goggles
    /// it bears, asked each time (owner, 2026-10-18; rules-qa 80.42).
    pub(super) fn offer_aim_store(&mut self, ctx: &PlayCtx) {
        let Some(m) = ctx.actor else {
            return;
        };
        if !LIBRARY[ctx.card as usize].labels.contains(&Label::Aim) {
            return;
        }
        let store = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .find(|&id| {
                let c = &self.state.cards[id.index()];
                c.present()
                    && c.host == Some(m)
                    && cards::lookup(c.card)
                        .is_some_and(|d| d.modes[0].effects.contains(&Effect::BearerAimStore))
            });
        if let Some(store) = store {
            self.interrupts.push(Interrupt::MayStoreAim {
                seat: self.state.card_controller(store),
                store,
                card: ctx.card,
            });
        }
    }

    /// The owner of a card played by `seat` from `from` (The Erciyes
    /// Fragments: the prey's card stays its owner's — its removal and its
    /// return to hand, rules-qa 60.19; Vestgeir's from another's ash heap).
    pub(crate) fn played_card_owner(&self, seat: SeatId, from: Option<CardId>) -> SeatId {
        if let Some(o) =
            from.and_then(|f| crate::state::others_ash(f).or_else(|| crate::state::mirrored_ash(f)))
        {
            return o;
        }
        from.filter(|&f| !crate::state::virtual_source(f))
            .and_then(|f| self.state.cards[f.index()].stored_owner)
            .unwrap_or(seat)
    }

    /// Sacrificial Lamb's burn of `victim`, its controller asked: its
    /// equipment to `taker`, then its blood; not burned (Byzar,
    /// Charigger): no equipment, no blood (LSJ 20100423).
    pub(crate) fn sacrifice(&mut self, seat: SeatId, taker: MinionId, victim: MinionId) {
        if !self.burn_replaced(victim, true) {
            self.interrupts.push(Interrupt::DiablerieEquipment {
                seat,
                diablerist: taker,
                victim,
                diablerie: false,
            });
        }
    }

    /// Was a card played from a store whose cards are removed instead of
    /// burned (The Erciyes Fragments; another's ash heap: Vestgeir)?
    pub(crate) fn played_from_removing_store(&self, from: Option<CardId>) -> bool {
        // Spiritual Guidance: "if that card would be burned, instead remove
        // it from the game".
        if from == Some(crate::state::ASH_PLAY) || from.and_then(crate::state::others_ash).is_some()
        {
            return true;
        }
        from.filter(|&f| !crate::state::virtual_source(f))
            .is_some_and(|f| {
                cards::lookup(self.state.cards[f.index()].card).is_some_and(|d| {
                    let e = d.modes[0].effects;
                    e.contains(&Effect::StoredRemovedWhenBurned)
                        || e.contains(&Effect::BearerAimStore)
                })
            })
    }

    /// Can Nergal take his once-each-turn blood off `ctx`'s card: his to
    /// play, costing blood, unspent this turn, not yet chosen?
    pub(crate) fn once_off_available(&self, ctx: &PlayCtx) -> bool {
        let st = &self.state;
        let Some(m) = ctx.actor else {
            return false;
        };
        let (card, mode) = ctx.named.unwrap_or((ctx.card, ctx.mode));
        let pctx = crate::state::PrintedCtx {
            card: Some((card, mode)),
            ..Default::default()
        };
        !ctx.once_off
            && cards::blood_cost(st, card, ctx.x) > 0
            && !st.turn_uses.contains(&crate::state::once_cost_off_key(m))
            && st.printed_mod(m, cards::Stat::BloodCostOffOncePerTurn, pctx) > 0
    }

    /// Nergal's blood off, if chosen for `ctx`'s card, off a cost of
    /// `blood`: spent only as the cost is paid (LSJ 20091021-2: not by a
    /// card canceled unpaid nor an action left unpayable).
    pub(crate) fn once_off_amount(&self, ctx: &PlayCtx, blood: u8) -> u8 {
        match (ctx.once_off, ctx.actor) {
            (true, Some(m))
                if blood > 0
                    && !self
                        .state
                        .turn_uses
                        .contains(&crate::state::once_cost_off_key(m)) =>
            {
                1
            }
            _ => 0,
        }
    }

    /// Nergal's blood off taken: spent for the turn.
    pub(crate) fn spend_once_cost_off(&mut self, ctx: &PlayCtx, taken: u8) {
        if let (true, Some(m)) = (taken > 0, ctx.actor) {
            self.state
                .turn_uses
                .push(crate::state::once_cost_off_key(m));
        }
    }

    /// The reductions announced with `ctx`'s card, one naming no other
    /// (Piper's are the named card's), taken as its cost is paid (`pool`,
    /// `blood_off`): at resolution, or for a card canceled with its cost
    /// still paid (`canceled`; rules-qa 101.1), then without the lock-type
    /// locations, never locked by a canceled card (`Taken::Lock`: The Shard,
    /// Sunset Strip; ANK 20230620).
    pub(super) fn take_announced(
        &mut self,
        ctx: &PlayCtx,
        pool: &mut i32,
        blood_off: &mut u8,
        canceled: bool,
    ) {
        let mut ctx = *ctx;
        if canceled {
            let seat = ctx.seat;
            for d in &mut ctx.discounts {
                let lock = d.is_some_and(|(c, _)| {
                    matches!(
                        self.discount_kind(seat, c),
                        Some((
                            _,
                            crate::actions::Taken::Lock | crate::actions::Taken::LockBody
                        ))
                    )
                });
                if lock {
                    *d = None;
                }
            }
        }
        // The Shard and Sunset Strip locked, Focus the Blood burned; no
        // counters pay a card that is no action.
        let (either, blood, _) = self.take_discounts(&ctx);
        if *pool > 0 {
            *pool = (*pool - either as i32).max(0);
        } else {
            *blood_off += either;
        }
        *blood_off += blood;
        // A vampire's blood paying 1 of it (Regina Blake).
        if let Some(r) = ctx.blood_payer {
            let before = cards::blood_cost(&self.state, ctx.card, ctx.x).saturating_sub(*blood_off);
            let mut blood = before;
            if let Some(r) = self.blood_payment(Some(r), pool, &mut blood) {
                self.state.lose_blood(r, 1);
                *blood_off += before - blood;
            }
        }
        // Baldesar: 1 off, if still ready.
        let mut blood = cards::blood_cost(&self.state, ctx.card, ctx.x).saturating_sub(*blood_off);
        let before = blood;
        if self.reducer_off(&ctx, pool, &mut blood) {
            *blood_off += before - blood;
            self.spend_reducer(&ctx);
        }
        // Synesios: 1 pool burned for a master phase action, but with a card
        // canceled (rules-qa Batch 127).
        if let (Some(_), false) = (ctx.action_buyer, canceled) {
            let seat = &mut self.state.seats[ctx.seat.index()];
            seat.lose_pool(1);
            seat.mpa_next += 1;
        }
        // Jack: locked for 1 pool off, if still unlocked.
        if let Some(j) = ctx.locker {
            let v = &self.state.minions[j.index()];
            if v.in_play && !v.locked {
                self.state.minions[j.index()].locked = true;
                *pool = (*pool - 1).max(0);
            }
        }
        // Zelios: locked, the pool left paid in his blood, if he still can.
        if let Some(z) = ctx.blood_locker {
            let v = &self.state.minions[z.index()];
            if *pool > 0 && v.ready() && !v.locked && v.blood as i32 >= *pool {
                self.state.minions[z.index()].locked = true;
                self.state.burn_blood(z, *pool as u8);
                *pool = 0;
            }
        }
    }

    /// The playing minion's printed reductions on `ctx`'s card: taken off
    /// `pool` — "blood or pool" off the pool while some is left —, the
    /// blood they take off returned.
    pub(super) fn printed_off_play(&self, ctx: &PlayCtx, pool: &mut i32) -> u8 {
        let on = self
            .state
            .played_on_cost_off(ctx.target, ctx.actor, ctx.card, ctx.mode);
        let Some(m) = ctx.actor else {
            let blood = if *pool > 0 { 0 } else { on };
            *pool = (*pool - on as i32).max(0);
            return blood;
        };
        let mut off = self.state.printed_cost_off_x(m, ctx.card, ctx.mode, ctx.x);
        off.either += on;
        *pool = (*pool - off.pool as i32).max(0);
        if *pool > 0 {
            *pool = (*pool - off.either as i32).max(0);
            off.blood
        } else {
            off.blood + off.either
        }
    }

    /// The playing minion's printed surcharge on `ctx`'s card ("cards that
    /// require Sanguinus cost Tom an additional blood"), not on a card
    /// naming another's.
    fn printed_extra(&self, ctx: &PlayCtx) -> u8 {
        match ctx.actor {
            Some(m)
                if !cards::lookup(ctx.card)
                    .is_some_and(|d| names_another(&d.modes[ctx.mode as usize])) =>
            {
                self.state
                    .printed_cost_off_x(m, ctx.card, ctx.mode, ctx.x)
                    .blood_extra
            }
            _ => 0,
        }
    }

    /// "[n CONVICTION]" as a card's cost is paid: n of the playing imbued's
    /// convictions burned, its player choosing which (rules-qa 87.10).
    pub(super) fn pay_play_conviction(&mut self, ctx: &PlayCtx) {
        let n = cards::conviction_cost(ctx.card, ctx.mode, ctx.x);
        if let (true, Some(m)) = (n > 0, ctx.actor) {
            self.interrupts
                .push(crate::draws::Interrupt::BurnConvictions {
                    seat: self.state.minions[m.index()].owner,
                    minion: m,
                    n,
                });
        }
    }

    /// The blood `ctx`'s card costs its minion as it is paid, less
    /// `blood_off`, the frenzy toll apart.
    fn play_blood_due(&self, ctx: &PlayCtx, m: MinionId, blood_off: u8) -> u8 {
        let late = self.maneuver_strike_toll(ctx);
        let blood = (cards::blood_cost(&self.state, ctx.card, ctx.x)
            + self.reaction_surcharge(ctx.card, ctx.mode)
            + ctx.grant_surcharge
            + self.discipline_surcharge(m, ctx.card, ctx.mode, ctx.x)
            + self.combat_card_surcharge(m, ctx.card, ctx.mode, ctx.target)
            - late
            + self.printed_extra(ctx))
        .saturating_sub(blood_off)
            + late;
        self.blood_if_any(m, ctx.card, ctx.mode, blood)
    }

    /// The toll on a frenzy card played on minions printing one (Lord Aaron
    /// Wesley Wilkshire: "+1 blood or pool").
    pub(crate) fn frenzy_toll(&self, ctx: &PlayCtx) -> u8 {
        let stat = cards::Stat::FrenzyPlayedOnToll;
        if !self.state.printed_in_play(stat) {
            return 0;
        }
        self.frenzy_on_all(ctx)
            .into_iter()
            .map(|m| self.state.printed_mod(m, stat, Default::default()).max(0) as u8)
            .sum()
    }

    /// The frenzy toll is paid in pool: its player chose so (LSJ
    /// 20060831), or no minion's blood can pay it beside `blood` (a
    /// master, an ally).
    fn toll_in_pool(&self, ctx: &PlayCtx, blood: u8) -> bool {
        let toll = self.frenzy_toll(ctx);
        ctx.toll_in_pool
            || ctx.actor.is_none_or(|m| {
                let v = &self.state.minions[m.index()];
                let bleeds = v.is_vampire()
                    || cards::plays_card_as_vampire(&self.state, m, ctx.card, ctx.mode as usize)
                        .is_some();
                !bleeds || v.blood < blood + toll
            })
    }

    /// The frenzy toll as `ctx`'s card is paid: `(pool, blood)`.
    pub(super) fn frenzy_toll_due(&self, ctx: &PlayCtx, blood_off: u8) -> (i32, u8) {
        let toll = self.frenzy_toll(ctx);
        let blood = ctx
            .actor
            .map_or(0, |m| self.play_blood_due(ctx, m, blood_off));
        match toll {
            0 => (0, 0),
            t if self.toll_in_pool(ctx, blood) => (i32::from(t), 0),
            t => (0, t),
        }
    }

    /// May `ctx`'s player choose to pay its frenzy toll in pool rather
    /// than blood: both payable.
    fn toll_choice(&self, ctx: &PlayCtx) -> bool {
        if ctx.toll_in_pool || self.frenzy_toll(ctx) == 0 {
            return false;
        }
        let in_pool = PlayCtx {
            toll_in_pool: true,
            ..*ctx
        };
        let (pool, blood) = self.play_cost(&in_pool);
        !self.toll_in_pool(ctx, blood)
            && payable(
                (pool, blood),
                (self.state.seats[ctx.seat.index()].pool, u8::MAX),
                false,
            )
    }

    /// Pay the blood (or, for an ally playing as a vampire, life) a card
    /// costs its player, surcharges included, less `blood_off`: true if
    /// that burned the ally paying it.
    pub(super) fn pay_play_blood(&mut self, ctx: &PlayCtx, blood_off: u8) -> bool {
        let Some(m) = ctx.actor else {
            return false;
        };
        let blood = self.play_blood_due(ctx, m, blood_off) + self.frenzy_toll_due(ctx, blood_off).1;
        if self.reaction_surcharge(ctx.card, ctx.mode) > 0 {
            // "The next reaction card": this one takes it.
            self.action.as_mut().expect("action").reaction_surcharge = 0;
        }
        let before = self.state.minions[m.index()].blood;
        self.state.burn_blood(m, blood);
        let spent = before - self.state.minions[m.index()].blood;
        if let Some(i) = self.state.keep_spent_blood(m, ctx.card, ctx.mode, spent) {
            self.interrupts.push(i);
        }
        let v = &mut self.state.minions[m.index()];
        if blood > 0 && v.is_ally() && v.blood == 0 {
            let combatant = self
                .combat
                .as_ref()
                .is_some_and(|c| c.side_of_minion(m).is_some());
            self.lifeless(m);
            // A combatant gone, the combat ends: no strike resolves (ANK
            // 20180928-1).
            if combatant && self.combat.is_some() {
                self.end_combat_now();
            }
            return true;
        }
        false
    }

    /// The card in its as-played window, if one is (the top of the stack):
    /// what an ability's "played card" predicates read (Diana Iadanza's
    /// "cancel a reaction card as it is played").
    pub(crate) fn as_played_top(&self) -> Option<&PlayCtx> {
        match &self.flow {
            Flow::AsPlayed { stack, .. } => stack.last().map(|p| &p.ctx),
            _ => None,
        }
    }
}
