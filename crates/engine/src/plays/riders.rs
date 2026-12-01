//! Unlock/phase rotations, rider collection, and unlock/discard/leave/bleed
//! hooks.

use super::*;

impl Engine {
    /// Week of Nightmares with no counters left: "each Ravnos burns 1 blood
    /// for each nightmare counter on them or is burned, then burn this card
    /// and the nightmare counters" — paying if it can.
    pub(crate) fn nightmares_end(&mut self, card: CardId, clan: &str) {
        for i in 0..self.state.minions.len() {
            let m = MinionId(i as u32);
            let v = &self.state.minions[i];
            let n = v.nightmare;
            if n == 0 || !v.present() || v.clan() != Some(clan) {
                continue;
            }
            if v.blood >= n {
                self.state.lose_blood(m, n);
            } else {
                self.burn_minion(m);
            }
        }
        for v in &mut self.state.minions {
            v.nightmare = 0;
        }
        self.burn_card_in_play(card);
    }

    /// "Burn this card after this acting vampire leaves the ready region"
    /// (Slaughtering the Herd [DOM]): the cards `m` played that say so.
    pub(crate) fn by_left_ready(&mut self, m: MinionId) {
        let on = |c: &CardInPlay| c.by == Some(m);
        for (id, r) in self.fired_riders(Hook::ByLeavesReady, &HookAt::on(&on)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::ByLeavesReady);
            }
        }
    }

    /// The unlock-phase riders printed on vampire `m` due in its
    /// controller's unlock phase, their requirements read on it now.
    pub(crate) fn printed_unlock_riders(&self, m: MinionId) -> Vec<&'static cards::Rider> {
        if !self.state.minions[m.index()].present() {
            return Vec::new();
        }
        self.printed_riders(m, Hook::UnlockPhase, Some(self.state.active))
    }

    /// A card whose unlock rider is read as the phase ends
    /// (`Hook::UnlockPhaseEnd`): resolved as its Methuselah passes, not
    /// ordered among the other effects (rules-qa 88.5).
    fn read_at_phase_end(&self, id: CardId) -> bool {
        cards::lookup(self.state.cards[id.index()].card)
            .is_some_and(|d| d.riders.iter().any(|r| r.hook == Hook::UnlockPhaseEnd))
    }

    /// A card whose phase-end rider only burns it without counters, the
    /// active Methuselah's: idempotent, read again after its ability.
    fn empty_check_at_phase_end(&self, id: CardId) -> bool {
        let at = HookAt::of(self.state.active);
        cards::lookup(self.state.cards[id.index()].card).is_some_and(|d| {
            d.riders.iter().any(|r| {
                r.hook == Hook::UnlockPhaseEnd
                    && r.effects == [Effect::BurnSelfWithoutCounters]
                    && self.rider_fires(id, r, &at)
            })
        })
    }

    /// Unlock-phase effects: an ordered window clockwise from the active
    /// seat; its Methuselah resolves every pending mandatory rider,
    /// ordered among their optional abilities, before passing (rules-qa
    /// 6.1), Anarch Revolt's as they pass (88.5); then the others use
    /// theirs (Homunculus).
    pub(crate) fn abilities_request(
        &self,
        window: &OrderedWindow,
        pending: &[Pending],
        edge_taken: bool,
    ) -> Option<DecisionRequest> {
        let seat = window.current()?;
        let mut options = Vec::new();
        // A contest whose rivals are gone since the window opened (another
        // unlock effect removed them) is no longer due: it is released as
        // the impulse passes.
        let live: Vec<&Pending> = pending
            .iter()
            .filter(|p| !matches!(p, Pending::Contest(i) if self.contest_choices(*i).is_empty()))
            .filter(|p| !matches!(p, Pending::Rider(c) if self.read_at_phase_end(*c)))
            .collect();
        if seat == self.state.active && !live.is_empty() {
            for p in live {
                match *p {
                    Pending::Rider(c) => options.push(Choice::ResolveRider { card: c.0 }),
                    Pending::Printed(m) => options.push(Choice::ResolvePrinted { minion: m }),
                    // Re-read: a title's vampire may have lost its blood
                    // to another unlock effect since (a forced yield now).
                    Pending::Contest(item) => options.extend(self.contest_choices(item)),
                }
            }
        } else {
            options.push(Choice::Pass);
        }
        // The Edge's pool ("if you have the Edge, you may gain 1 pool"), once,
        // ordered among the other unlock effects (Dreams of the Sphinx's
        // Edge lock first, then the pool).
        if seat == self.state.active && self.state.seats[seat.index()].has_edge && !edge_taken {
            options.push(Choice::BurnEdge);
        }
        if seat == self.state.active && self.state.may_announce_withdrawal(seat) {
            options.push(Choice::WithdrawFromGame);
        }
        // An infernal minion locked: 1 pool to unlock it, any time in the
        // phase — again if locked again (advanced rules §5.7.3).
        if seat == self.state.active && self.state.seats[seat.index()].pool > 0 {
            options.extend(
                self.state
                    .minions_of(seat)
                    .filter(|&m| {
                        self.state.minions[m.index()].locked && self.state.unlocks_as_infernal(m)
                    })
                    .map(|minion| Choice::UnlockInfernal { minion }),
            );
        }
        options.extend(self.ability_options(seat, Window::UnlockPhaseAny));
        if seat == self.state.active {
            options.extend(self.ability_options(seat, Window::UnlockPhaseOwn));
            options.extend(self.play_options(seat, &[Window::UnlockConviction], None));
        }
        options.extend(self.any_impulse_options(seat));
        options.extend(self.burn_option_discards(seat));
        Some(DecisionRequest::new(
            seat,
            WindowLabel::UnlockAbilities,
            options,
        ))
    }

    /// Rulebook (advanced) "Burn option": a Methuselah with no minion
    /// meeting the card's requirements may discard and replace it in any
    /// unlock phase, once each; a unique card's copy in play changes
    /// nothing (LSJ 20100203-2). The rulebook's "or is not a legal target"
    /// is the minion's own readiness, never the card's targets: a Chanjelin
    /// Ward on each vampire opens nothing (owner, rules-qa 90.6).
    fn burn_option_discards(&self, seat: SeatId) -> Vec<Choice> {
        let st = &self.state;
        if st.seats[seat.index()].burn_option_used {
            return Vec::new();
        }
        let hand = &st.seats[seat.index()].hand;
        hand.iter()
            .enumerate()
            .filter(|&(i, _)| crate::state::first_copy(hand, i))
            .filter(|&(_, &card)| {
                let lib = &LIBRARY[card as usize];
                lib.burn_option
                    && !st.minions_of(seat).any(|m| {
                        let v = &st.minions[m.index()];
                        // A torpid minion meets the requirement of any card
                        // with an action-modifier type, an AM/reaction too
                        // (his own leave-torpor action; High Orun, ANK
                        // 20240610); every other card needs a ready one
                        // (rules-qa 33.8). Its own clan, not one it plays as
                        // (LSJ 20050225).
                        let torpid = lib.types.contains(&CardType::ActionModifier);
                        (v.ready() || torpid && v.in_torpor && v.in_play)
                            && st.of_card_clan(m, card)
                            && (lib.disciplines.is_empty()
                                || lib.disciplines.iter().any(|d| st.has_discipline(m, d)))
                            && cards::trait_requirements(card).all(|r| {
                                cards::holds(r, st, seat, Some(m), None, None, None, None, false)
                            })
                            && cards::trait_target_requirements(card)
                                .all(|r| cards::holds_for_minion(r, st, seat, None, None, m, None))
                    })
            })
            .map(|(i, _)| Choice::Discard(i as u8))
            .collect()
    }

    pub(crate) fn abilities_apply(
        &mut self,
        mut window: OrderedWindow,
        mut pending: Vec<Pending>,
        mut edge_taken: bool,
        choice: &Choice,
    ) {
        match choice {
            Choice::Pass => {
                // Contests whose object left play mid-phase are dropped;
                // live ones left without a rival are released now.
                let stale: Vec<(crate::game::Contest, bool)> = pending
                    .iter()
                    .filter_map(|p| match *p {
                        Pending::Contest(i) if self.contest_choices(i).is_empty() => {
                            Some((i, self.contest_live(i)))
                        }
                        _ => None,
                    })
                    .collect();
                for (i, live) in stale {
                    pending.retain(|p| *p != Pending::Contest(i));
                    if live {
                        self.release_contest(i);
                    }
                }
                let due: Vec<CardId> = pending
                    .iter()
                    .filter_map(|p| match *p {
                        Pending::Rider(c) if self.read_at_phase_end(c) => Some(c),
                        _ => None,
                    })
                    .collect();
                window.pass();
                if !due.is_empty() {
                    pending.retain(|p| !matches!(p, Pending::Rider(c) if due.contains(c)));
                    for id in due {
                        let resume = Flow::Abilities {
                            window: window.clone(),
                            pending: pending.clone(),
                            edge_taken,
                        };
                        self.resolve_unlock_rider(id, resume);
                        if !matches!(self.flow, Flow::Abilities { .. }) {
                            return; // ousted: the turn has passed
                        }
                    }
                    return;
                }
            }
            Choice::PayContest(item) | Choice::YieldContest(item) => {
                pending.retain(|p| *p != Pending::Contest(*item));
                if self.settle_contest(*item, matches!(choice, Choice::PayContest(_))) {
                    return; // ousted: the turn has passed
                }
                window.play();
            }
            // A conviction played on an imbued, from hand or ash heap; or a
            // card of the seat holding the impulse (Angel of Berlin).
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let s = window.current().expect("impulse holder");
                window.play();
                let resume = Flow::Abilities {
                    window,
                    pending,
                    edge_taken,
                };
                self.announce_play(s, *card, *mode, *actor, *target, resume);
                return;
            }
            // The Edge's pool (the Edge is kept).
            Choice::BurnEdge => {
                let s = self.state.active;
                // Heather Florent's: the pool may go to her instead.
                let heather = self.state.minions_of(s).find(|&m| {
                    self.state
                        .printed_mod(m, cards::Stat::EdgePoolToHost, Default::default())
                        > 0
                });
                if let Some(minion) = heather {
                    self.interrupts
                        .push(Interrupt::MayMoveEdgePool { seat: s, minion });
                } else {
                    let edge = Cause::Effect(Source::Rule(Rule::Edge));
                    self.caused(edge, |e| e.state.gain_pool(s, 1));
                }
                edge_taken = true;
                window.play();
            }
            Choice::WithdrawFromGame => {
                let s = self.state.active;
                self.state.seats[s.index()].withdrawal = crate::state::Withdrawal::Announced;
                window.play();
            }
            // Infernal: 1 pool, a last one included (a cost may oust).
            Choice::UnlockInfernal { minion } => {
                let s = self.state.active;
                let infernal = Cause::Cost(Source::Minion(*minion));
                self.caused(infernal, |e| e.state.seats[s.index()].lose_pool(1));
                // Ruins of Charizel: the pool onto it (LSJ 20050228-2).
                if let Some(ruins) = self.state.collects_infernal_unlock_pool(s) {
                    self.state.cards[ruins.index()].counters += 1;
                }
                self.unlock_minion(*minion);
                if self.state.seats[s.index()].pool <= 0 && self.oust_and_pass(s) {
                    return;
                }
                window.play();
            }
            // A burn-option discard, replaced.
            Choice::Discard(i) => {
                let s = window.current().expect("impulse holder");
                let seat = &mut self.state.seats[s.index()];
                let (card, copy) = seat.hand.take(*i as usize);
                seat.to_ash(card, copy);
                seat.burn_option_used = true;
                self.replace(s, 1, None);
                window.play();
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                let seat = window.current().expect("impulse holder");
                window.play();
                // A burn-when-empty check read again at the next pass, the
                // ability emptying the card after its controller passed
                // once (Powerbase: Barranquilla; LSJ 20050105-1).
                if let AbilitySource::Card(id) = *source {
                    if self.empty_check_at_phase_end(id) && !pending.contains(&Pending::Rider(id)) {
                        pending.push(Pending::Rider(id));
                    }
                }
                let resume = Flow::Abilities {
                    window: window.clone(),
                    pending: pending.clone(),
                    edge_taken,
                };
                if self.use_ability(seat, *source, *ability, *actor, *target, resume) {
                    return; // ousted (the turn has passed) or terms pending
                }
            }
            Choice::ResolvePrinted { minion } => {
                pending.retain(|p| *p != Pending::Printed(*minion));
                window.play();
                // Its requirements read again as it resolves.
                let outer = self.begin_cause(Cause::Effect(Source::Minion(*minion)));
                for r in self.printed_unlock_riders(*minion) {
                    for e in r.effects {
                        match *e {
                            // Arika, in her controller's prey's (the active
                            // Methuselah's) unlock phase: each location they
                            // control now.
                            Effect::PreyPaysOrBurnsLocations(n) => {
                                let s = self.state.active;
                                for ci in 0..self.state.cards.len() {
                                    let id = CardId(ci as u32);
                                    let c = &self.state.cards[ci];
                                    if c.present()
                                        && self.state.card_controller(id) == s
                                        && LIBRARY[c.card as usize]
                                            .labels
                                            .contains(&Label::Location)
                                    {
                                        self.interrupts.push(Interrupt::PayOrBurn {
                                            seat: s,
                                            card: id,
                                            pool: n,
                                            by: self.state.minions[minion.index()].owner,
                                        });
                                    }
                                }
                            }
                            // Leandro, in each other Methuselah's unlock
                            // phase: theirs to choose.
                            Effect::BurnPoolOrNoTransfers(n) => {
                                self.interrupts.push(Interrupt::PoolOrNoTransfers {
                                    seat: self.state.active,
                                    pool: n,
                                });
                            }
                            // Claudio Severino: his controller's pool.
                            Effect::BurnPool(n) => {
                                let mut loss = vec![0i32; self.state.seats.len()];
                                loss[self.state.active.index()] = n as i32;
                                self.burn_pool_batch(&loss);
                            }
                            // Egothha: the prey as it resolves (rules-qa
                            // 124.42), by printed type.
                            Effect::PreyBurnsLibraryTopHostGainsIf { of, blood } => {
                                let s = self.state.active;
                                let prey = self.state.prey(s);
                                if prey != s {
                                    let top =
                                        self.state.seats[prey.index()].library.last().copied();
                                    self.burn_library_top(prey, 1);
                                    if top.is_some_and(|c| LIBRARY[c as usize].types.contains(&of))
                                    {
                                        self.state.gain_blood(*minion, blood);
                                    }
                                }
                            }
                            Effect::OtherReadyImbuedDamaged(n) => {
                                let s = self.state.active;
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: s,
                                    of: s,
                                    purpose: crate::draws::MinionPurpose::DamageImbued {
                                        n,
                                        except: *minion,
                                    },
                                });
                            }
                            // Rico Loco: another ready minion, his
                            // controller's choice (Béatrice's: none,
                            // nothing).
                            Effect::OtherReadyMinionDamaged(n) => {
                                let s = self.state.active;
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: s,
                                    of: s,
                                    purpose: crate::draws::MinionPurpose::DamageOtherMinion {
                                        n,
                                        except: *minion,
                                    },
                                });
                            }
                            // Rico Loco: one Bomb, two held or not.
                            Effect::BurnOneHeld(h) => {
                                let held = (0..self.state.cards.len())
                                    .map(|i| CardId(i as u32))
                                    .find(|&id| {
                                        let c = &self.state.cards[id.index()];
                                        c.present()
                                            && c.host == Some(*minion)
                                            && crate::state::holding_matches(c.card, h)
                                    });
                                if let Some(id) = held {
                                    self.burn_card_in_play(id);
                                }
                            }
                            Effect::OtherReadyVampireDamaged(n) => {
                                let s = self.state.active;
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: s,
                                    of: s,
                                    purpose: crate::draws::MinionPurpose::DamageOtherVampire {
                                        n,
                                        except: *minion,
                                    },
                                });
                            }
                            // Environmental, out of combat (RTR 19970630).
                            Effect::PoxDamage(n) => {
                                let s = self.state.active;
                                let poxed: Vec<MinionId> = self
                                    .state
                                    .minions_of(s)
                                    .filter(|&m| self.state.minions[m.index()].pox > 0)
                                    .collect();
                                for m in poxed {
                                    self.damage_out_of_combat(m, n, false);
                                }
                            }
                            // Lucina, with the Edge as it resolves.
                            Effect::AddHostBlood(n) => self.state.gain_blood(*minion, n),
                            // Gwen Brand: one counter, whatever the events.
                            Effect::HostCounter(k) => {
                                self.state.minions[minion.index()].add_counter(k, 1);
                            }
                            // Jeremy Talbot: the pool total read now.
                            Effect::BloodByPoolParity { even, odd } => {
                                let owner = self.state.minions[minion.index()].owner;
                                if self.state.seats[owner.index()].pool % 2 == 0 {
                                    self.state.gain_blood(*minion, even);
                                } else {
                                    self.state.burn_blood(*minion, odd);
                                }
                            }
                            // Mukhtar Bey: five Gehenna cards, he burns.
                            Effect::BurnHostVampire => self.burn_minion(*minion),
                            Effect::HostBurnsConviction(n) => {
                                self.interrupts.push(Interrupt::BurnConvictions {
                                    seat: self.state.active,
                                    minion: *minion,
                                    n,
                                });
                            }
                            // Ozzy: until his controller's next unlock phase.
                            Effect::UnlockDieRoll(table) => {
                                let s = self.state.active;
                                let roll = (self.rng.effect().below(6) + 1) as u8;
                                let lasting = table
                                    .iter()
                                    .filter(|&&(low, high, _)| (low..=high).contains(&roll))
                                    .flat_map(|&(_, _, l)| l.iter().copied());
                                for l in lasting.collect::<Vec<_>>() {
                                    self.state.minions[minion.index()].timed.push((
                                        l,
                                        Expiry::UnlockPhase,
                                        s,
                                    ));
                                }
                            }
                            Effect::PreyChoosesMinionDamaged(n) => {
                                let prey = self.state.prey(self.state.active);
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: prey,
                                    of: prey,
                                    purpose: crate::draws::MinionPurpose::Damage(n),
                                });
                            }
                            Effect::ChooseBlockMark => {
                                let s = self.state.active;
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat: s,
                                    of: s,
                                    purpose: crate::draws::MinionPurpose::BlockMark(*minion),
                                });
                            }
                            other => unreachable!("not a printed unlock rider effect: {other:?}"),
                        }
                    }
                }
                self.end_cause(outer);
                // A pool burn ousted the active Methuselah (Marianna): the
                // turn passes.
                let s = self.state.active;
                if self.state.seats[s.index()].ousted {
                    if self.state.living() > 1 {
                        self.next_turn();
                    }
                    return;
                }
            }
            Choice::ResolveRider { card } => {
                pending.retain(|p| *p != Pending::Rider(CardId(*card)));
                let id = CardId(*card);
                // Web of Knives Recruit: two at most each unlock phase.
                if self.state.cards[id.index()].training {
                    self.train(id);
                    let seat = &mut self.state.seats[self.state.active.index()];
                    seat.training_burned += 1;
                    if seat.training_burned >= 2 {
                        pending.retain(|p| {
                            !matches!(p, Pending::Rider(o) if self.state.cards[o.index()].training)
                        });
                    }
                    window.play();
                    self.flow = Flow::Abilities {
                        window,
                        pending,
                        edge_taken,
                    };
                    return;
                }
                // Once a turn by name: the other copies' are no longer due.
                let once = cards::lookup(self.state.cards[id.index()].card).is_some_and(|d| {
                    d.riders.iter().any(|r| {
                        r.hook == Hook::UnlockPhase
                            && r.requires.contains(&Requirement::OneCopyPerTurn)
                    })
                });
                if once {
                    let (name, controller) = (
                        self.state.cards[id.index()].card,
                        self.state.card_controller(id),
                    );
                    pending.retain(|p| {
                        !matches!(p, Pending::Rider(o)
                            if self.state.cards[o.index()].card == name
                                && self.state.card_controller(*o) == controller)
                    });
                }
                window.play();
                let resume = Flow::Abilities {
                    window,
                    pending,
                    edge_taken,
                };
                // Sets the flow: the resume, a choice window the rider
                // needs, or the next turn (the active Methuselah ousted).
                self.resolve_unlock_rider(CardId(*card), resume);
                return;
            }
            other => unreachable!("illegal ability choice {other:?}"),
        }
        self.flow = Flow::Abilities {
            window,
            pending,
            edge_taken,
        };
    }

    /// A training counter burned from `id` (Web of Knives Recruit); the
    /// last one, it moves to the ready region as the vampire it becomes,
    /// its card that vampire — no action put it in play (LSJ 20060616-2).
    pub(crate) fn train(&mut self, id: CardId) {
        let c = &mut self.state.cards[id.index()];
        c.counters = c.counters.saturating_sub(1);
        if c.counters > 0 {
            return;
        }
        let (card, mode, owner) = (c.card, c.mode, c.controller);
        let Some(t) = cards::lookup(card).and_then(|d| {
            d.modes[mode as usize]
                .effects
                .iter()
                .find_map(|e| match *e {
                    Effect::TrainInUncontrolled { becomes, .. } => Some(becomes),
                    _ => None,
                })
        }) else {
            unreachable!("a training card without its vampire")
        };
        let c = &mut self.state.cards[id.index()];
        c.training = false;
        c.in_play = true;
        let m = MinionId(self.state.minions.len() as u32);
        self.state.minions.push(crate::state::Minion::new(
            owner,
            crate::state::MinionKind::Created {
                card,
                id,
                clan: Some(t.clan),
                sect: t.sect,
                born: &t.born,
            },
            t.blood,
        ));
        self.state.cards[id.index()].body = Some(m);
    }

    /// Resolve a card in play's unlock-phase rider on the active
    /// Methuselah's turn, then set the flow: `resume`, a choice window the
    /// rider needs (Smiling Jack's payments), or the next turn if the
    /// active Methuselah is ousted (or the game over).
    fn resolve_unlock_rider(&mut self, id: CardId, resume: Flow) {
        self.caused(Cause::Effect(Source::Card(id)), |e| {
            e.resolve_unlock_rider_now(id, resume)
        })
    }

    fn resolve_unlock_rider_now(&mut self, id: CardId, resume: Flow) {
        let s = self.state.active;
        let c = &self.state.cards[id.index()];
        if !c.present() {
            self.flow = resume;
            return;
        }
        let def = cards::lookup(c.card).expect("definition");
        let mut own_loss = 0i32;
        let mut guess = None;
        let mut to_counters = 0u8;
        let mut add_counters = 0u8;
        let mut burn_at: Option<u8> = None;
        let mut burn_gain: Option<(u8, u8)> = None;
        let mut per_counter = false;
        let mut burn_self = false;
        let mut emptied = false;
        let mut remove_self = false;
        let mut loss = vec![0i32; self.state.seats.len()];
        let controller = self.state.card_controller(id);
        let at = HookAt::of(s);
        let riders: Vec<&cards::Rider> = def
            .riders
            .iter()
            .filter(|r| {
                matches!(r.hook, Hook::UnlockPhase | Hook::UnlockPhaseEnd)
                    && self.rider_fires(id, r, &at)
            })
            .collect();
        let mut lifeless = None;
        let mut host_damage = None;
        for r in riders {
            for e in r.effects {
                match *e {
                    Effect::BurnPool(n) => own_loss += n as i32,
                    // Condemnation: Betrayed [DAI].
                    Effect::HostControllerBurnsLibraryTop(n) => self.burn_library_top(s, n),
                    Effect::GuessChosenForPool(n) => guess = Some(n),
                    // Leadership Vacuum: its burn checked first, the pool
                    // burned only if it stays.
                    Effect::BurnSelfIfActiveControlsReadyCapacityOrTitled(cap) => {
                        let st = &self.state;
                        burn_self |= st.minions_of(s).any(|m| {
                            let v = &st.minions[m.index()];
                            v.is_vampire()
                                && v.ready()
                                && (st
                                    .capacity_by(m, st.cards[id.index()].owner)
                                    .is_some_and(|c| c >= cap)
                                    || st.title_of(m) != crate::crypt::Title::None)
                        });
                    }
                    Effect::ActiveBurnsPoolFixedX => {
                        if !burn_self {
                            own_loss += self.state.cards[id.index()].fixed_x as i32;
                        }
                    }
                    // Sabbat Threat: its counters as the rider resolves.
                    Effect::BurnPoolPerCounter => {
                        own_loss += self.state.cards[id.index()].counters as i32;
                    }
                    Effect::BurnPoolPerHuntingGround => {
                        own_loss += (0..self.state.cards.len())
                            .map(|i| CardId(i as u32))
                            .filter(|&c| {
                                let k = &self.state.cards[c.index()];
                                k.present()
                                    && !k.effect_only
                                    && self.state.card_controller(c) == s
                                    && LIBRARY[k.card as usize]
                                        .labels
                                        .contains(&Label::HuntingGround)
                            })
                            .count() as i32;
                    }
                    // Augury of Doom, in its controller's prey's phase: 1
                    // pool for each of their vampires in torpor; none, the
                    // card burns (rules-qa 54.2).
                    Effect::PreyBurnsPoolPerTorpor => {
                        let n = self
                            .state
                            .minions_of(s)
                            .filter(|&m| self.state.minions[m.index()].in_torpor)
                            .count();
                        if n == 0 {
                            burn_self = true;
                        } else {
                            own_loss += n as i32;
                        }
                    }
                    Effect::PoolToCounter(n) => {
                        own_loss += n as i32;
                        to_counters += n;
                    }
                    Effect::PoolOrBloodPerCounter
                    | Effect::PoolOrRandomCardsPerCounter
                    | Effect::PoolOrAshCardsPerCounter => per_counter = true,
                    Effect::AddCounter(n) => add_counters += n,
                    Effect::BurnSelfAtCounters(n) => burn_at = Some(n),
                    Effect::AtCountersBurnAndGain { at, pool } => burn_gain = Some((at, pool)),
                    Effect::BurnHostUnlessUnlockPaid => {
                        if let Some(h) = self.state.cards[id.index()].bearer() {
                            if !self.unlock_paid(id) {
                                lifeless = Some(h);
                            }
                        }
                    }
                    Effect::MoveToYoungerLockedUnlessUnlockPaid => {
                        if let Some(h) = self.state.cards[id.index()].host {
                            if !self.unlock_paid(id) {
                                let seat = self.state.minions[h.index()].owner;
                                let purpose = crate::draws::MinionPurpose::MoveToYoungerLocked(id);
                                if self.minion_of_options(seat, seat, purpose).is_empty() {
                                    burn_self = true;
                                } else {
                                    self.interrupts.push(Interrupt::MinionOf {
                                        seat,
                                        of: seat,
                                        purpose,
                                    });
                                }
                            }
                        }
                    }
                    Effect::UnlockBurnPoolUnlessReady { sect, pool } => {
                        let has = self.state.minions_of(s).any(|m| {
                            self.state.minions[m.index()].ready()
                                && self.state.sect_of(m) == Some(sect)
                        });
                        if !has {
                            own_loss += pool as i32;
                        }
                    }
                    Effect::PreyBurnsPool(n) => {
                        loss[self.state.prey(s).index()] += n as i32;
                    }
                    // Each copy its own due; only its controller's pool
                    // counts toward burning it (LSJ 20031011, RTR 19941222).
                    Effect::BurnPoolTowardBurnSelf { n, total } => {
                        own_loss += n as i32;
                        if controller == s {
                            let paid = (n as i32).min(self.state.seats[s.index()].pool.max(0));
                            let t = &mut self.state.cards[id.index()].tally.0;
                            *t = t.saturating_add(paid as u8);
                            burn_self |= *t >= total;
                        }
                    }
                    Effect::TortureBurnPool(n) => {
                        for (seat, l) in loss.iter_mut().enumerate() {
                            let tortured = self.state.minions_of(SeatId(seat as u8)).any(|m| {
                                let v = &self.state.minions[m.index()];
                                v.is_vampire() && v.torture > 0
                            });
                            if tortured {
                                *l += n as i32;
                            }
                        }
                    }
                    // "During your unlock phase, burn this ally" (Spectral
                    // Servitor).
                    Effect::BurnSelf => burn_self = true,
                    Effect::BurnSelfWithoutCounters => {
                        emptied |= self.state.cards[id.index()].counters == 0;
                        burn_self |= emptied;
                    }
                    // Powerbase: Mexico City, mandatory ("move", no "may").
                    Effect::CounterToPool => {
                        let c = &mut self.state.cards[id.index()];
                        if c.counters > 0 {
                            c.counters -= 1;
                            c.emptied_by.0 = None;
                            self.state.gain_pool(controller, 1);
                        }
                    }
                    // Vitae Block: the blood back to the vampire it came
                    // from, in torpor too; gone, to the bank.
                    Effect::CountersToChosenAsBlood => {
                        let c = &mut self.state.cards[id.index()];
                        let n = std::mem::take(&mut c.counters);
                        if let Some(&m) = c.chosen.first() {
                            if self.state.minions[m.index()].present() {
                                self.caused(Cause::Effect(Source::Card(id)), |e| {
                                    e.state.gain_blood(m, n)
                                });
                            }
                        }
                    }
                    // Reanimated Corpse: a pathos counter, then out of the
                    // game with none left.
                    Effect::RemoveCounter(n) => {
                        let c = &mut self.state.cards[id.index()];
                        c.counters = c.counters.saturating_sub(n);
                        c.emptied_by.0 = None;
                    }
                    Effect::RemoveSelfWithoutCounters => {
                        remove_self |= self.state.cards[id.index()].counters == 0;
                    }
                    Effect::BurnSelfUnlessPool(_) => per_counter = true,
                    // Antediluvian Awakening: the active Methuselah's pool,
                    // or one of their vampires to burn it.
                    Effect::BurnPoolUnlessBurnVampire { pool, cap } => {
                        self.interrupts.push(Interrupt::PoolOrVampire {
                            seat: s,
                            card: id,
                            pool,
                            cap,
                        });
                    }
                    // Waiting Game: every Methuselah's anarchs and allies.
                    Effect::AnarchsBloodOrCamarillaAlliesBurn => {
                        for i in 0..self.state.minions.len() {
                            let m = MinionId(i as u32);
                            let v = &self.state.minions[i];
                            if !v.present() {
                                continue;
                            }
                            if v.is_ally() {
                                // An incapacitated imbued has no life to burn.
                                if v.incapacitated {
                                    continue;
                                }
                                self.state.burn_blood(m, 1);
                                if self.state.minions[i].blood == 0 {
                                    self.lifeless(m);
                                }
                            } else if self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch) {
                                self.interrupts.push(Interrupt::BloodOrCamarilla {
                                    seat: v.owner,
                                    minion: m,
                                });
                            }
                        }
                    }
                    // Bleeding the Vine: its controller locks it or burns
                    // the pool.
                    Effect::LockOrBurnPool(n) => {
                        self.interrupts.push(Interrupt::LockOrPay {
                            seat: controller,
                            card: id,
                            pool: n,
                        });
                    }
                    // Path of the Void: "must [discard or lock]" (PIB
                    // 20140313), its bearer's controller.
                    Effect::DiscardOfElseLockHost(of) => {
                        if let Some(m) = self.state.cards[id.index()].bearer() {
                            self.interrupts.push(Interrupt::LockOrDiscard {
                                seat: self.state.minions[m.index()].owner,
                                minion: m,
                                of: Some(of),
                            });
                        }
                    }
                    Effect::LockUnlessDiscard => {
                        let n = self.state.gehenna_in_play();
                        let ms: Vec<MinionId> = self.state.minions_of(s).collect();
                        for m in ms {
                            let v = &self.state.minions[m.index()];
                            let mortal = self.state.is_mortal(m);
                            let big = v.is_vampire()
                                && self
                                    .state
                                    .capacity_by(m, self.state.cards[id.index()].owner)
                                    .is_some_and(|c| c as usize > n);
                            if !mortal && !big {
                                self.interrupts.push(Interrupt::LockOrDiscard {
                                    seat: s,
                                    minion: m,
                                    of: None,
                                });
                            }
                        }
                    }
                    Effect::BurnOfCrowdedClan => {
                        if !self.state.seats[s.index()].recalled_ignored {
                            self.interrupts.push(Interrupt::MinionOf {
                                seat: s,
                                of: s,
                                purpose: crate::draws::MinionPurpose::BurnOfCrowdedClan(
                                    self.state.cards[id.index()].owner,
                                ),
                            });
                        }
                    }
                    // Fear of Mekhet: 5 blood or the vampire; then the
                    // card moves on (rules-qa 49.4).
                    Effect::HostBurnsBloodOrBurnedThenMoves(n) => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        if self.state.minions[host.index()].blood >= n {
                            self.state.burn_blood(host, n);
                            self.interrupts.push(Interrupt::MoveCardToTitled {
                                seat: self.state.minions[host.index()].owner,
                                card: id,
                            });
                        } else {
                            lifeless = Some(host);
                        }
                    }
                    // Cultivated Blood Shortage: torpid too; one without
                    // the blood locked, burning none.
                    Effect::ActiveClanBurnsBloodElseLocked { clan, n } => {
                        let ms: Vec<MinionId> = self
                            .state
                            .minions_of(s)
                            .filter(|&m| {
                                let v = &self.state.minions[m.index()];
                                v.is_vampire() && v.clan() == Some(clan)
                            })
                            .collect();
                        for m in ms {
                            if self.state.minions[m.index()].blood >= n {
                                self.state.burn_blood(m, n);
                            } else {
                                self.state.minions[m.index()].locked = true;
                            }
                        }
                    }
                    // Society of Leopold: the controller's choice.
                    Effect::HostBurnsBloodOrIsBurned(n) => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        self.interrupts.push(Interrupt::BloodOrBurned {
                            seat: self.state.minions[host.index()].owner,
                            minion: host,
                            n,
                            card: None,
                        });
                    }
                    // Consignment to Duat: torpid too (D25); an ally can
                    // always burn its life, burned at none.
                    Effect::HostBurnsBloodOrLifeElseTorpor(n) => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        let v = &self.state.minions[host.index()];
                        if !v.is_vampire() {
                            if self.state.burn_blood_or_life(host, n) {
                                lifeless = Some(host);
                            }
                        } else if v.blood >= n {
                            self.state.burn_blood(host, n);
                        } else if v.ready() {
                            self.minions_to_torpor(&[host]);
                        }
                    }
                    // Robert Carter: the employer's blood, or the retainer.
                    Effect::HostBurnsBloodOrThisBurns(n) => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        self.interrupts.push(Interrupt::BloodOrBurned {
                            seat: self.state.minions[host.index()].owner,
                            minion: host,
                            n,
                            card: Some(id),
                        });
                    }
                    // Unburdening the Bestial Soul: the vampire that played
                    // it, torpid too (D25); gone, the card burns.
                    Effect::ByBurnsBloodOrThisBurns(n) => match self.state.cards[id.index()]
                        .by
                        .filter(|b| self.state.minions[b.index()].in_play)
                    {
                        Some(by) => self.interrupts.push(Interrupt::BloodOrBurned {
                            seat: self.state.minions[by.index()].owner,
                            minion: by,
                            n,
                            card: Some(id),
                        }),
                        None => self.burn_card_in_play(id),
                    },
                    // "He gains 1 life" (Double Deuce): the ally its card is.
                    Effect::AddHostBlood(n) => {
                        let h = self.state.cards[id.index()].bearer().expect("host");
                        self.state.gain_blood(h, n);
                    }
                    Effect::HostHuntingGroundBlood(n) => {
                        if let Some(h) = self.state.cards[id.index()].bearer() {
                            if !self.state.minions[h.index()].hunting_ground_fed {
                                self.state.gain_blood(h, n);
                                self.state.minions[h.index()].hunting_ground_fed = true;
                            }
                        }
                    }
                    // Concert Tour: torpid too (D25).
                    Effect::HostBloodToCapacity => {
                        let h = self.state.cards[id.index()].bearer().expect("host");
                        if let Some(cap) = self.state.capacity_of(h) {
                            let b = self.state.minions[h.index()].blood;
                            self.state.gain_blood(h, cap.saturating_sub(b));
                        }
                    }
                    Effect::LockChosen => {
                        for m in self.state.cards[id.index()].chosen.clone() {
                            if self.state.minions[m.index()].present() {
                                self.state.minions[m.index()].locked = true;
                            }
                        }
                    }
                    // Its controller orders the copies' dues, so picks which
                    // excess burns (rules-qa 6.1).
                    Effect::BurnBodyIfExcessCreated { clan } => {
                        let st = &self.state;
                        let card = st.cards[id.index()].card;
                        let ready = |m: &MinionId| st.minions[m.index()].ready();
                        let created = st
                            .minions_of(controller)
                            .filter(ready)
                            .filter(|&m| {
                                matches!(st.minions[m.index()].kind,
                                    crate::state::MinionKind::Created { card: c, .. } if c == card)
                            })
                            .count();
                        let unique = st
                            .minions_of(controller)
                            .filter(ready)
                            .filter(|&m| {
                                let v = &st.minions[m.index()];
                                v.crypt_card().is_some() && v.clan() == Some(clan)
                            })
                            .count();
                        let body = st.cards[id.index()].body.filter(ready);
                        if let Some(m) = body.filter(|_| created > unique) {
                            self.burn_minion(m);
                        }
                    }
                    Effect::DamageHost(n) => {
                        host_damage = self.state.cards[id.index()].bearer().map(|h| (h, n));
                    }
                    // Cobra Fangs [SER]: read as it resolves (rules-qa 6.1).
                    Effect::HostGoesToTorpor => {
                        if let Some(h) = self.state.cards[id.index()].host {
                            let v = &self.state.minions[h.index()];
                            if v.ready() && v.is_vampire() {
                                self.minions_to_torpor(&[h]);
                            }
                        }
                    }
                    Effect::PreyPoolToController(n) => {
                        let prey = self.state.prey(controller);
                        let k = (n as i32).min(self.state.seats[prey.index()].pool.max(0));
                        if prey != controller && k > 0 {
                            self.state.seats[prey.index()].lose_pool(k);
                            self.state.gain_pool(controller, k);
                        }
                    }
                    Effect::ActiveChoosesVampireDamaged(n) => {
                        let active = self.state.active;
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: active,
                            of: active,
                            purpose: crate::draws::MinionPurpose::DamageVampire(n),
                        });
                    }
                    Effect::ControllerChoosesVampireGainsBlood(n) => {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: controller,
                            of: controller,
                            purpose: crate::draws::MinionPurpose::GainBlood {
                                n,
                                below_capacity: false,
                            },
                        });
                    }
                    // Talbot's Chainsaw: the weapon's damage (LSJ 20090304-1).
                    Effect::ControllerChoosesMinionDamaged(n) => {
                        let purpose = if cards::is_weapon(self.state.cards[id.index()].card) {
                            crate::draws::MinionPurpose::WeaponDamage(n)
                        } else {
                            crate::draws::MinionPurpose::Damage(n)
                        };
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: controller,
                            of: controller,
                            purpose,
                        });
                    }
                    Effect::LockOwnCopies => {
                        let card = self.state.cards[id.index()].card;
                        let copies: Vec<MinionId> = self
                            .state
                            .minions_of(controller)
                            .filter(|&m| {
                                self.state.minions[m.index()].kind.ally_card() == Some(card)
                            })
                            .collect();
                        for m in copies {
                            self.state.minions[m.index()].locked = true;
                        }
                    }
                    Effect::HostDamagesOwnReadyVampire(n) => {
                        if let Some(by) = self.state.cards[id.index()].bearer() {
                            self.interrupts.push(Interrupt::MinionOf {
                                seat: controller,
                                of: controller,
                                purpose: crate::draws::MinionPurpose::DamageVampireBy { n, by },
                            });
                        }
                    }
                    // Baltimore Purge: burned, then the picks.
                    Effect::Purge { chooser_clan } => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        self.burn_card_in_play(id);
                        self.start_purge(host, chooser_clan);
                    }
                    // "The attached minion burns 1 blood or life" (Sculpt the
                    // Flesh [PRO]): an ally with no life left is burned.
                    Effect::HostBurnBlood(n) => {
                        let host = self.state.cards[id.index()].bearer().expect("host");
                        if self.state.burn_blood_or_life(host, n) {
                            lifeless = Some(host);
                        }
                    }
                    Effect::HostBurnsBloodOrBurnSelf { .. } => {
                        self.apply_rider_effect(id, *e, Hook::UnlockPhase);
                    }
                    // Swarm: its own life burned, not damage; a steal from
                    // none takes nothing.
                    Effect::RetainerDwindlesElseFeeds => {
                        let c = &self.state.cards[id.index()];
                        if c.counters > 1 {
                            self.state.cards[id.index()].counters -= 1;
                        } else if let Some(h) = c.host {
                            if self.state.minions[h.index()].blood > 0 {
                                if self.state.burn_blood_or_life(h, 1) {
                                    lifeless = Some(h);
                                }
                                self.state.cards[id.index()].counters += 1;
                            }
                        }
                    }
                    // Reliquary: Akunanse Remains: its controller's, each
                    // unlock phase (rules-digest D10).
                    Effect::ChooseCardDiscipline(among) => {
                        self.interrupts.push(Interrupt::PlacedDiscipline {
                            seat: controller,
                            card: id,
                            among,
                        });
                    }
                    // Informant: the look free, taken (as Tunnel Runner's).
                    Effect::HandSeenByReadyClanControllers(clan) => {
                        for i in 0..self.state.seats.len() {
                            let t = SeatId(i as u8);
                            let st = &self.state;
                            let has = st.minions_of(t).any(|m| {
                                let v = &st.minions[m.index()];
                                v.ready() && v.clan() == Some(clan)
                            });
                            if t != controller && has && !st.seats[i].ousted {
                                self.peek(t, controller);
                            }
                        }
                    }
                    Effect::BurnPoolPerGehennaOrSelf => {
                        let pool = self.state.gehenna_in_play().max(1) as u8;
                        self.interrupts.push(Interrupt::PayOrBurn {
                            seat: controller,
                            card: id,
                            pool,
                            by: controller,
                        });
                    }
                    Effect::AnarchMayHealHost => {
                        // Any Methuselah's anarch, its controller choosing
                        // (owner, 2026-11-02: rules-qa 107.25); healed, the
                        // later offers lapse.
                        if let Some(h) = self.state.cards[id.index()].bearer() {
                            for seat in self.state.clockwise_from(self.state.active) {
                                self.interrupts.push(Interrupt::MinionOf {
                                    seat,
                                    of: seat,
                                    purpose: crate::draws::MinionPurpose::HealHost(h),
                                });
                            }
                        }
                    }
                    // Caiaphas Smith: his card, the ally for good.
                    Effect::PredatorTakesControl => self.predator_takes_control(id, controller),
                    other => unreachable!("not a rider effect: {other:?}"),
                }
            }
        }
        if loss.iter().any(|&n| n > 0) {
            // Another Methuselah's loss: ousted at once if at 0, the active
            // seat scoring; the unlock phase goes on.
            self.burn_pool_batch(&loss);
            if self.state.living() <= 1 {
                return;
            }
        }
        if own_loss > 0 {
            let seat = &mut self.state.seats[s.index()];
            let moved = own_loss.min(seat.pool) as u8;
            seat.set_pool((seat.pool - own_loss).max(0));
            // Counters move even as the last pool goes (the card leaves
            // with its ousted controller anyway).
            self.state.cards[id.index()].counters += to_counters.min(moved);
            if self.state.seats[s.index()].pool == 0 && self.oust_and_pass(s) {
                return;
            }
        }
        // Betrayer: "an additional pool to attempt to guess", after it.
        if let Some(pool) = guess {
            self.interrupts.push(Interrupt::MinionOf {
                seat: s,
                of: s,
                purpose: crate::draws::MinionPurpose::GuessChosen { card: id, pool },
            });
        }
        if let Some(host) = lifeless {
            self.lifeless(host);
            self.flow = resume;
            return;
        }
        // Charnas the Imp: out of combat, its employer may burn or go to
        // torpor (the card moving on, `Interrupt::MoveOffBurnedBearer`).
        if let Some((h, n)) = host_damage.filter(|&(h, _)| self.state.minions[h.index()].present())
        {
            self.damage_out_of_combat(h, n, false);
        }
        if burn_self {
            if emptied {
                self.burn_without_counters(id);
            } else {
                self.burn_card_in_play(id);
            }
            self.flow = resume;
            return;
        }
        if let Some(m) = self.state.cards[id.index()].body.filter(|_| remove_self) {
            self.remove_from_game(m);
            self.flow = resume;
            return;
        }
        // Burn 1 pool or the ally (Spectral Servitor [OBL]): one choice.
        if per_counter && self.rider_effect(id, Effect::BurnSelfUnlessPool(1)) {
            self.flow = Flow::RiderTerms {
                card: id,
                left: 1,
                resume: Box::new(resume),
            };
            return;
        }
        self.state.cards[id.index()].counters += add_counters;
        let counters = self.state.cards[id.index()].counters;
        // Total Insanity: "Burn this card if it has 3 counters."
        if burn_at.is_some_and(|n| counters >= n) {
            self.burn_card_in_play(id);
            self.flow = resume;
            return;
        }
        // Brothers Grimm: its controller's pool (rules-qa 32.7).
        if let Some((_, pool)) = burn_gain.filter(|&(at, _)| counters >= at) {
            self.burn_card_in_play(id);
            self.state.gain_pool(controller, pool as i32);
            self.flow = resume;
            return;
        }
        if per_counter && counters > 0 {
            self.flow = Flow::RiderTerms {
                card: id,
                left: counters,
                resume: Box::new(resume),
            };
            return;
        }
        self.flow = resume;
    }

    /// One unit of a rider's payment (Smiling Jack): 1 pool, or 1 blood
    /// from a vampire the active Methuselah controls that has some (LSJ
    /// 19971212: an empty vampire does not lessen the obligation).
    pub(crate) fn rider_terms_request(&self, card: CardId, left: u8) -> DecisionRequest {
        let s = self.state.active;
        let mut options = Vec::new();
        if self.rider_effect(card, Effect::BurnSelfUnlessPool(1)) {
            options.push(Choice::BurnPool);
            options.push(Choice::BurnInPlay { card: card.0 });
        } else if self.rider_effect(card, Effect::PoolOrRandomCardsPerCounter) {
            // Constant Revolution: how many cards (the rest is pool), at
            // most the hand (LSJ 20090618) — one announcement.
            let hand = self.state.seats[s.index()].hand.len() as u8;
            options.extend((0..=left.min(hand)).map(Choice::SetX));
        } else if self.rider_effect(card, Effect::PoolOrAshCardsPerCounter) {
            // The Gate of Acheron: as many ash heap cards as there are, the
            // rest pool — cards at random, so one announcement.
            let ash = self.state.seats[s.index()].ash.len().min(255) as u8;
            options.extend((0..=left.min(ash)).map(Choice::SetX));
        } else {
            options.push(Choice::BurnPool);
            // "1 blood from a vampire you control": never an ally's life.
            for m in self.state.minions_of(s) {
                let v = &self.state.minions[m.index()];
                if v.is_vampire() && v.blood > 0 {
                    options.push(Choice::BurnBloodFrom { minion: m });
                }
            }
        }
        DecisionRequest::new(s, WindowLabel::RiderTerms, options)
    }

    /// The riders at `hook` of the cards in play that fire, in arena order:
    /// present, text not lost, on the cards `at` names, scope read against
    /// `at.seat`, requirements met (the action's at a `Hook::reads_action`
    /// hook). A site applying them one by one re-checks `present`.
    pub(crate) fn fired_riders(&self, hook: Hook, at: &HookAt) -> Vec<(CardId, &'static Rider)> {
        self.state
            .card_riders(hook)
            .into_iter()
            .filter(|&(id, r)| self.rider_fires(id, r, at))
            .collect()
    }

    /// `fired_riders`' test of card `id`'s rider `r`, also read as a
    /// rider chosen earlier resolves.
    pub(crate) fn rider_fires(&self, id: CardId, r: &Rider, at: &HookAt) -> bool {
        let st = &self.state;
        let c = &st.cards[id.index()];
        if !c.present() || !(at.on)(c) {
            return false;
        }
        if at
            .seat
            .is_some_and(|s| !r.scope.applies(st, st.card_controller(id), s))
        {
            return false;
        }
        if !r.hook.reads_action(false) {
            return st.rider_holds(r, id);
        }
        let (seat, acting) = at.acting.expect("an action hook's acting minion");
        !st.text_suppressed(id)
            && r.requires.iter().all(|&req| {
                st.rider_card_holds(req, id).unwrap_or(true)
                    && cards::holds(
                        req,
                        st,
                        seat,
                        Some(acting),
                        None,
                        self.action.as_ref(),
                        None,
                        None,
                        false,
                    )
            })
    }

    /// The riders at `hook` printed on vampire `m` that fire, in printed
    /// order: scope read against `seat`, requirements met on `m` (at a
    /// `Hook::reads_action` hook, in the action's context, `m` the actor);
    /// whether `m` must be ready or present is the site's.
    pub(crate) fn printed_riders(
        &self,
        m: MinionId,
        hook: Hook,
        seat: Option<SeatId>,
    ) -> Vec<&'static Rider> {
        let st = &self.state;
        let v = &st.minions[m.index()];
        cards::vampire_of(v)
            .map_or(&[][..], |d| d.riders)
            .iter()
            .filter(|r| {
                r.hook == hook
                    && seat.is_none_or(|s| r.scope.applies(st, v.owner, s))
                    && r.requires.iter().all(|&req| {
                        cards::holds_for_host(req, st, m)
                            && (!hook.reads_action(true)
                                || cards::holds(
                                    req,
                                    st,
                                    v.owner,
                                    Some(m),
                                    None,
                                    self.action.as_ref(),
                                    None,
                                    None,
                                    false,
                                ))
                    })
            })
            .collect()
    }

    /// The rider effects resolved the same at every hook, on the rider's
    /// card `id`; any other is not a rider effect of `hook`. A site
    /// batching its burns (the riders of one event, at once) takes
    /// `BurnSelf` first.
    pub(crate) fn apply_rider_effect(&mut self, id: CardId, e: Effect, hook: Hook) {
        match e {
            // Carrion Coffin: offered after the turn passes, so the next
            // Methuselah's vampire, unlocked by then, is offered nothing.
            Effect::HostMayUnlockForBlood(n) => {
                let c = &self.state.cards[id.index()];
                if let Some(h) = c.host.filter(|_| c.present()) {
                    self.interrupts.push(Interrupt::MayUnlock {
                        seat: self.state.minions[h.index()].owner,
                        minion: h,
                        once_each_turn: false,
                        blood: n,
                    });
                }
            }
            // Unless an earlier rider of the event took it out of play.
            Effect::BurnSelf => {
                if self.state.cards[id.index()].present() {
                    self.burn_card_in_play(id);
                }
            }
            // The controller's choice, reversal (ANK 20220503): none to burn,
            // the card burns.
            // Polaris Coach: "move 1 blood from this vampire", none from
            // an ally (rules-digest D16).
            Effect::HostBurnsBloodOrBurnSelf { n, to_card } => {
                let c = &self.state.cards[id.index()];
                let Some(host) = c.host else { return };
                let v = &self.state.minions[host.index()];
                if v.blood >= n && (!to_card || v.is_vampire()) {
                    self.interrupts.push(Interrupt::BurnOrFail {
                        seat: self.state.card_controller(id),
                        minion: host,
                        n,
                        card: Some(id),
                        by: self.state.card_controller(id),
                        to_card,
                    });
                } else {
                    self.burn_card_in_play(id);
                }
            }
            Effect::ClearChosen => self.state.cards[id.index()].chosen.clear(),
            // Read as the host leaves the ready region (ANK 20211009).
            Effect::ChosenGainsHostVotes => {
                let c = &self.state.cards[id.index()];
                if let (Some(h), Some(&to)) = (c.host, c.chosen.first()) {
                    let x = self.state.votes_held(h).min(i8::MAX as u8) as i8;
                    let v = &self.state.minions[to.index()];
                    if x > 0 && v.present() && v.is_vampire() {
                        let seat = self.state.card_controller(id);
                        self.state.minions[to.index()].timed.push((
                            cards::Lasting::Votes(x),
                            Expiry::Never,
                            seat,
                        ));
                    }
                }
            }
            Effect::AddCounter(n) => self.state.cards[id.index()].counters += n,
            Effect::ClearCounters => self.state.cards[id.index()].counters = 0,
            Effect::RemoveCounter(n) => {
                let c = &mut self.state.cards[id.index()];
                c.counters = c.counters.saturating_sub(n);
                c.emptied_by.0 = None;
            }
            Effect::BurnSelfWithoutCounters => {
                if self.state.cards[id.index()].counters == 0 {
                    self.burn_without_counters(id);
                }
            }
            // Reanimated Corpse: its body leaves the game.
            Effect::RemoveSelfWithoutCounters => {
                let c = &self.state.cards[id.index()];
                if c.counters == 0 && c.present() {
                    if let Some(m) = c.body {
                        self.remove_from_game(m);
                    }
                }
            }
            Effect::BurnSelfWithoutStored => {
                if self.state.cards[id.index()].stored.is_empty() {
                    self.burn_card_in_play(id);
                }
            }
            Effect::LockSelf => self.lock_card(id),
            Effect::AddHostBlood(n) => {
                if let Some(h) = self.state.cards[id.index()].bearer() {
                    self.state.gain_blood(h, n);
                }
            }
            // Servitor of Irad: its controller may draw n cards, then discard
            // down to hand size.
            Effect::DrawThenDiscardDown(n) => {
                let c = &self.state.cards[id.index()];
                self.interrupts.push(Interrupt::MayDrawExtra {
                    seat: c.controller,
                    source: crate::draws::DrawSource::Card { card: c.card, n },
                    replaces: false,
                    group: 0,
                });
            }
            other => unreachable!("not a {hook:?} rider effect: {other:?}"),
        }
    }

    /// Whether a card in play carries a rider with this effect.
    fn rider_effect(&self, card: CardId, effect: Effect) -> bool {
        cards::lookup(self.state.cards[card.index()].card)
            .is_some_and(|d| d.riders.iter().any(|r| r.effects.contains(&effect)))
    }

    pub(crate) fn rider_terms_apply(
        &mut self,
        card: CardId,
        left: u8,
        resume: Box<Flow>,
        choice: &Choice,
    ) {
        self.caused(Cause::Effect(Source::Card(card)), |e| {
            e.rider_terms_now(card, left, resume, choice)
        })
    }

    fn rider_terms_now(&mut self, card: CardId, left: u8, resume: Box<Flow>, choice: &Choice) {
        let s = self.state.active;
        match choice {
            Choice::SetX(k) if self.rider_effect(card, Effect::PoolOrAshCardsPerCounter) => {
                // k ash heap cards at random removed from the game, then
                // the rest from the pool.
                for _ in 0..*k {
                    let seat = &mut self.state.seats[s.index()];
                    let i = self.rng.effect().below(seat.ash.len());
                    let (c, copy) = seat.ash.take(i);
                    seat.removed.put(c, copy);
                }
                let seat = &mut self.state.seats[s.index()];
                seat.set_pool((seat.pool - (left - k) as i32).max(0));
                if seat.pool == 0 && self.oust_and_pass(s) {
                    return;
                }
                self.flow = *resume;
                return;
            }
            Choice::SetX(k) => {
                // k cards burned at random, all at once, then the rest of
                // the units from the pool; the hand is drawn up afterward.
                self.discard_at_random(s, *k as usize);
                let seat = &mut self.state.seats[s.index()];
                seat.set_pool((seat.pool - (left - k) as i32).max(0));
                if seat.pool == 0 && self.oust_and_pass(s) {
                    return;
                }
                self.replace(s, *k as usize, None);
                self.flow = *resume;
                return;
            }
            Choice::BurnPool => {
                let seat = &mut self.state.seats[s.index()];
                seat.lose_pool(1);
                // Ousted on their own unlock phase: the turn passes.
                if seat.pool == 0 && self.oust_and_pass(s) {
                    return;
                }
            }
            Choice::BurnBloodFrom { minion } => {
                self.state.lose_blood(*minion, 1);
            }
            Choice::BurnInPlay { card: c } => self.burn_card_in_play(CardId(*c)),
            other => unreachable!("illegal rider terms choice {other:?}"),
        }
        if left > 1 {
            self.flow = Flow::RiderTerms {
                card,
                left: left - 1,
                resume,
            };
        } else {
            self.flow = *resume;
        }
    }

    /// "During your discard phase" riders the seat holding the impulse
    /// must resolve in the active Methuselah's discard phase: The Coven's
    /// transfer is the predator's, taken when they get the opportunity to
    /// play effects (LSJ 20100723).
    fn discard_pending(&self, seat: SeatId) -> Vec<CardId> {
        let s = self.state.active;
        // The Coven's control change, its predator's to take (its
        // controller's own riders are `discard_dues`).
        let mut out: Vec<CardId> = self
            .fired_riders(Hook::DiscardPhase, &HookAt::of(s))
            .into_iter()
            .filter(|&(id, r)| {
                r.effects.contains(&Effect::PredatorTakesControl)
                    && self.state.predator(self.state.card_controller(id)) == seat
            })
            .map(|(id, _)| id)
            .collect();
        out.dedup();
        out
    }

    pub(super) fn resolve_discard_rider(&mut self, id: CardId) {
        let ci = id.index();
        let def = cards::lookup(self.state.cards[ci].card).expect("definition");
        let controller = self.state.card_controller(id);
        let host = self.state.cards[ci].host;
        let effects: Vec<Effect> = def
            .riders
            .iter()
            .filter(|r| r.hook == Hook::DiscardPhase)
            .flat_map(|r| r.effects.iter().copied())
            .collect();
        for e in effects {
            match e {
                Effect::PredatorTakesControl => self.predator_takes_control(id, controller),
                Effect::PassesToSect(sect) => self.passes_to_sect(id, controller, sect),
                Effect::DamageUnbledThisTurn { clan, label, n } => {
                    let st = &self.state;
                    let hit: Vec<MinionId> = st
                        .minions_of(controller)
                        .filter(|&m| {
                            let v = &st.minions[m.index()];
                            (v.clan() == Some(clan) || st.has_subtype(m, label))
                                && !v.bleeds.iter().any(|&(t, _, _)| t == st.turn)
                        })
                        .collect();
                    let card = Cause::Effect(crate::notes::Source::Card(id));
                    for m in hit {
                        self.caused(card, |e| e.damage_out_of_combat(m, n, false));
                    }
                }
                // Mind of a Killer: another ready minion of its host's
                // controller, their choice; none, nothing.
                Effect::OtherReadyMinionDamaged(n) => {
                    if let Some(h) = host {
                        self.interrupts.push(Interrupt::MinionOf {
                            seat: controller,
                            of: controller,
                            purpose: crate::draws::MinionPurpose::DamageOtherMinion {
                                n,
                                except: h,
                            },
                        });
                    }
                }
                Effect::TorporMassacre => {
                    self.burn_card_in_play(id);
                    self.interrupts.push(Interrupt::TorporMassacre {
                        seat: controller,
                        card: self.state.cards[ci].card,
                    });
                }
                other => self.apply_rider_effect(id, other, Hook::DiscardPhase),
            }
        }
    }

    /// Card `id` passes counter-clockwise from `controller` to the first
    /// Methuselah controlling a ready vampire of `sect`, `controller`
    /// last; burned if none (The Admonitions; LSJ 20031121).
    fn passes_to_sect(&mut self, id: CardId, controller: SeatId, sect: crate::crypt::Sect) {
        let mut s = controller;
        loop {
            s = self.state.predator(s);
            let ready = self.state.minions_of(s).any(|m| {
                self.state.minions[m.index()].ready() && self.state.sect_of(m) == Some(sect)
            });
            if ready {
                if s != controller {
                    self.take_card_control(id, s);
                }
                return;
            }
            if s == controller {
                self.burn_card_in_play(id);
                return;
            }
        }
    }

    /// `controller`'s predator takes control of card `id` (The Coven,
    /// Scourge of the Enochians).
    pub(crate) fn predator_takes_control(&mut self, id: CardId, controller: SeatId) {
        let predator = self.state.predator(controller);
        // An ally's own card: the ally, for good (Informant).
        if let Some(m) = self.state.cards[id.index()].body {
            self.take_control(m, predator, crate::control::ControlTerm::ForGood);
            return;
        }
        self.take_card_control(id, predator);
    }

    /// `to` takes control of card `id`.
    pub(crate) fn take_card_control(&mut self, id: CardId, to: SeatId) {
        let ci = id.index();
        // A forced contest with a unique copy the receiver already controls
        // burns the incoming copy (spec §1.13.1).
        let lib = &LIBRARY[self.state.cards[ci].card as usize];
        let unique = lib.labels.contains(&crate::library::Label::Unique);
        let held = unique
            && self.state.cards.iter().enumerate().any(|(j, o)| {
                j != ci
                    && o.present()
                    && LIBRARY[o.card as usize].name == lib.name
                    && self.state.card_controller(CardId(j as u32)) == to
            });
        if held {
            self.burn_card_in_play(id);
        } else {
            self.give_card_control(id, to);
        }
    }

    /// The impulse round the other seats at the end of a phase (rules-qa
    /// 7.9): mandatory effects first (Pass masked), then untimed abilities.
    pub(crate) fn phase_rotation_request(
        &self,
        resume: &Flow,
        window: &OrderedWindow,
    ) -> Option<DecisionRequest> {
        let seat = window.current()?;
        let mut options = Vec::new();
        let pending = match resume {
            Flow::Discard => self.discard_pending(seat),
            _ => Vec::new(),
        };
        if pending.is_empty() {
            options.push(Choice::Pass);
            options.extend(self.any_impulse_options(seat));
            if matches!(resume, Flow::Discard) {
                options.extend(self.ability_options(seat, Window::OthersDiscardPhase));
            }
            if matches!(resume, Flow::Influence { .. }) {
                options.extend(self.ability_options(seat, Window::OthersInfluencePhase));
            }
            // Enkil Cog, as the minion phase is about to end (rules-qa
            // 49.6): offered while its vampire has an action to take.
            if matches!(resume, Flow::MinionPhase) {
                options.extend(
                    self.ability_options(seat, Window::OthersMinionPhaseEnd)
                        .into_iter()
                        .filter(|o| match *o {
                            // A vampire's own action out of turn (The
                            // Ankou): offered as gated.
                            Choice::UseAbility {
                                source: AbilitySource::Vampire(_),
                                ..
                            } => true,
                            Choice::UseAbility { source, actor, .. } => {
                                // The Cog's vampire, or the Malkavian using
                                // Madness Network.
                                let m = actor
                                    .or(self.state.cards[source.card().index()].host)
                                    .expect("the vampire to act");
                                self.action_options(seat, Some(m)).len() > 1
                            }
                            _ => true,
                        }),
                );
            }
        } else {
            options.extend(pending.iter().map(|c| Choice::ResolveRider { card: c.0 }));
        }
        Some(DecisionRequest::new(
            seat,
            WindowLabel::PhaseImpulse,
            options,
        ))
    }

    pub(crate) fn phase_rotation_apply(
        &mut self,
        resume: Box<Flow>,
        mut window: OrderedWindow,
        choice: &Choice,
    ) {
        match choice {
            Choice::Pass => {
                window.pass();
                if window.is_closed() {
                    self.close_phase(*resume);
                } else {
                    self.flow = Flow::PhaseRotation { resume, window };
                }
            }
            Choice::ResolveRider { card } => {
                self.resolve_discard_rider(CardId(*card));
                self.flow = Flow::PhaseRotation { resume, window };
            }
            Choice::UseAbility {
                source,
                ability,
                actor,
                target,
            } => {
                // An effect: the impulse returns to the active Methuselah,
                // back in their phase.
                let seat = window.current().expect("impulse holder");
                let phase = *resume;
                self.flow = phase.clone();
                if !self.use_ability(seat, *source, *ability, *actor, *target, phase.clone()) {
                    self.flow = phase;
                }
            }
            // A card played (Angel of Berlin), the impulse back after it.
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                let seat = window.current().expect("impulse holder");
                let phase = *resume;
                self.flow = phase.clone();
                self.announce_play(seat, *card, *mode, *actor, *target, phase);
            }
            other => unreachable!("illegal phase-rotation choice {other:?}"),
        }
    }

    /// Printed on `m` as it left the ready region, by any route (advanced
    /// rules §6.4.4): Bez Dunsirn's `controller` discards at random, then
    /// replaces.
    pub(crate) fn printed_left_ready(&mut self, m: MinionId, controller: SeatId) {
        for r in self.printed_riders(m, Hook::HostLeftReady, None) {
            for e in r.effects {
                match *e {
                    Effect::DiscardAtRandom(n) => {
                        let hand = self.state.seats[controller.index()].hand.len();
                        let k = (n as usize).min(hand);
                        self.discard_at_random(controller, k);
                        self.replace(controller, k, None);
                    }
                    // Beckett (advanced): the whole hand, replaced.
                    Effect::DiscardHand => {
                        let k = self.state.seats[controller.index()].hand.len();
                        self.discard_at_random(controller, k);
                        self.replace(controller, k, None);
                    }
                    Effect::BurnAllPox => {
                        for v in &mut self.state.minions {
                            v.pox = 0;
                        }
                    }
                    other => unreachable!("not a left-ready rider effect: {other:?}"),
                }
            }
        }
    }

    /// The riders of the cards on each of `ms` about to be burned or sent to
    /// torpor, still where it is (Political Struggle).
    pub(crate) fn host_burned_or_to_torpor(&mut self, ms: &[MinionId]) {
        for &m in ms {
            if !self.state.minions[m.index()].present() {
                continue;
            }
            let on = |c: &CardInPlay| c.host == Some(m);
            for (id, r) in self.fired_riders(Hook::HostBurnedOrToTorpor, &HookAt::on(&on)) {
                for &e in r.effects {
                    self.caused(Cause::Effect(Source::Card(id)), |eng| {
                        eng.apply_rider_effect(id, e, Hook::HostBurnedOrToTorpor)
                    });
                }
            }
        }
    }

    /// Riders of `hook` fired for each minion of `subjects` that left the
    /// ready region: a host's own (`HostToTorpor`) or every card in play's
    /// (`ReadyMinionBurnedOrTorpor`). Their pool losses go to
    /// `burn_separately`, burned as the event ends (`lost_together`); the
    /// caller tears the combat or action down.
    pub(crate) fn leave_riders(&mut self, hook: Hook, subjects: &[MinionId]) {
        if hook == Hook::ReadyMinionBurnedOrTorpor {
            for &m in subjects {
                self.by_left_ready(m);
                self.dead_pool_counters(m);
                self.flames_offers(m);
                self.torture_offers(m);
                self.unlock_after_minion_phase_earned(m);
            }
        }
        let mut loss = vec![0i32; self.state.seats.len()];
        // The source of the burns, paid in one batch (simultaneous ousts):
        // the first's.
        let mut by = None;
        for &subject in subjects {
            let controller = self.state.minions[subject.index()].owner;
            let on = |c: &CardInPlay| {
                !matches!(
                    hook,
                    Hook::HostToTorpor | Hook::HostIncapacitated | Hook::HostLeavesTorpor
                ) || c.host == Some(subject)
            };
            for (id, r) in self.fired_riders(hook, &HookAt::on(&on)) {
                // Out of play by an earlier rider's burn.
                if !self.state.cards[id.index()].present() {
                    continue;
                }
                for &e in r.effects {
                    match e {
                        Effect::TheirControllerBurnsPool(n) => {
                            loss[controller.index()] += n as i32;
                            by = by.or(Some(Source::Card(id)));
                        }
                        // A vampire of capacity n or less gone to torpor,
                        // not burned (Carver's Meat Packing and Storage).
                        Effect::HostageOnTorpor(n) => {
                            let cap = self
                                .state
                                .capacity_by(subject, self.state.cards[id.index()].owner);
                            let v = &mut self.state.minions[subject.index()];
                            if v.in_play && v.in_torpor && cap.is_some_and(|c| c <= n) {
                                v.hostage += 1;
                            }
                        }
                        // Bounty: sent to torpor in combat only.
                        Effect::CountersToVanquisher { up_to: Some(n) } => {
                            let opponent = self.combat.as_ref().and_then(|cb| {
                                cb.side_of_minion(subject)?;
                                cb.sides.iter().map(|s| s.minion).find(|&o| o != subject)
                            });
                            let c = &self.state.cards[id.index()];
                            if let Some(o) = opponent.filter(|_| c.counters > 0) {
                                self.interrupts.push(Interrupt::TakeCountersUpTo {
                                    seat: self.state.minions[o.index()].owner,
                                    card: id,
                                    max: n.min(c.counters),
                                });
                            }
                        }
                        // "You gain 1 pool after a ready minion controlled
                        // by your prey is burned or sent to torpor"
                        // (Frontal Assault): each copy.
                        Effect::ControllerGainsPoolIfPrey(n) => {
                            let me = self.state.card_controller(id);
                            if controller == self.state.prey(me) && me != controller {
                                let gain = Cause::Effect(Source::Card(id));
                                self.caused(gain, |e| e.state.gain_pool(me, n as i32));
                            }
                        }
                        other => self.caused(Cause::Effect(Source::Card(id)), |e| {
                            e.apply_rider_effect(id, other, hook)
                        }),
                    }
                }
            }
            // Printed on the subject itself (Thomas De Lutrius: "burn 1 pool
            // after Thomas goes to torpor").
            if hook == Hook::HostToTorpor {
                for r in self.printed_riders(subject, Hook::HostToTorpor, None) {
                    for e in r.effects {
                        match *e {
                            Effect::TheirControllerBurnsPool(n) => {
                                loss[controller.index()] += n as i32;
                                by = by.or(Some(Source::Minion(subject)));
                            }
                            Effect::EachMethuselahBurnsPool(n) => {
                                for (s, seat) in self.state.seats.iter().enumerate() {
                                    if !seat.ousted {
                                        loss[s] += n as i32;
                                    }
                                }
                                by = by.or(Some(Source::Minion(subject)));
                            }
                            // Jaggedy Andy: as many as there are (ANK
                            // 20211010), then drawn up.
                            Effect::DiscardAtRandom(n) => {
                                let hand = self.state.seats[controller.index()].hand.len();
                                let k = (n as usize).min(hand);
                                self.discard_at_random(controller, k);
                                self.replace(controller, k, None);
                            }
                            other => unreachable!("not a torpor rider effect: {other:?}"),
                        }
                    }
                }
            }
            if hook == Hook::ReadyMinionBurnedOrTorpor {
                self.printed_left_ready(subject, controller);
            }
            // Printed on the vampire in combat with the subject (Egidia
            // Arrú), even if it left in the same event (advanced rules
            // §6.4.4).
            if hook == Hook::ReadyMinionBurnedOrTorpor {
                let opponent = self.combat.as_ref().and_then(|cb| {
                    cb.side_of_minion(subject)?;
                    cb.sides.iter().map(|s| s.minion).find(|&o| o != subject)
                });
                // Sociopath: "remains ready", read after the event; once
                // each turn per copy, spent only when it applies.
                if let Some(o) = opponent.filter(|&o| self.state.minions[o.index()].ready()) {
                    let on = |c: &CardInPlay| c.host == Some(o);
                    for (id, r) in
                        self.fired_riders(Hook::CombatOpponentLeftReady, &HookAt::on(&on))
                    {
                        for e in r.effects {
                            match *e {
                                Effect::AddHostBlood(n) => {
                                    let key = AbilitySource::Card(id).use_key(128);
                                    if !(r.requires.contains(&cards::Requirement::OncePerTurn)
                                        && self.state.turn_uses.contains(&key))
                                    {
                                        self.state.turn_uses.push(key);
                                        self.state.gain_blood(o, n);
                                    }
                                }
                                other => unreachable!("not a leave rider effect: {other:?}"),
                            }
                        }
                    }
                }
                // Amam the Devourer: an opposing minion burned, he still
                // ready (burned with it, nothing: LSJ 20080701).
                if let Some(o) = opponent.filter(|&o| {
                    self.state.minions[o.index()].ready()
                        && !self.state.minions[subject.index()].in_play
                }) {
                    let on = |c: &CardInPlay| c.bearer() == Some(o);
                    for (_, r) in self.fired_riders(Hook::CombatOpponentBurned, &HookAt::on(&on)) {
                        for e in r.effects {
                            match *e {
                                Effect::MayAddHostBlood(n) => {
                                    let seat = self.state.minions[o.index()].owner;
                                    self.interrupts.push(Interrupt::MayGainBlood {
                                        seat,
                                        minion: o,
                                        n,
                                    });
                                }
                                other => unreachable!("not a leave rider effect: {other:?}"),
                            }
                        }
                    }
                }
                let riders = opponent.map_or(Vec::new(), |o| {
                    self.printed_riders(o, Hook::CombatOpponentLeftReady, None)
                });
                for r in riders {
                    for e in r.effects {
                        match *e {
                            Effect::TheirControllerBurnsPool(n) => {
                                loss[controller.index()] += n as i32;
                                by = by.or(opponent.map(Source::Minion));
                            }
                            Effect::MayGainPool(n) => {
                                let o = opponent.expect("the vampire in combat");
                                let seat = self.state.minions[o.index()].owner;
                                self.interrupts
                                    .push(Interrupt::MayGainPool { seat, minion: o, n });
                            }
                            // Sascha Vykos: a vampire gone to torpor (not
                            // burned), however it went.
                            Effect::MayHandSizeOncePerTurn(n) => {
                                let v = &self.state.minions[subject.index()];
                                let o = opponent.expect("the vampire in combat");
                                if v.is_vampire()
                                    && v.in_play
                                    && v.in_torpor
                                    && !self
                                        .state
                                        .turn_uses
                                        .contains(&crate::state::once_hand_size_key(o))
                                {
                                    let seat = self.state.minions[o.index()].owner;
                                    self.interrupts.push(Interrupt::MayGainHandSize {
                                        seat,
                                        minion: o,
                                        n,
                                    });
                                }
                            }
                            other => unreachable!("not a leave rider effect: {other:?}"),
                        }
                    }
                }
            }
        }
        if loss.iter().any(|&n| n > 0) {
            self.burn_separately(loss, by);
        }
    }

    /// "After a vampire in combat with a Lasombra you control leaves the
    /// ready region, you can add 1 counter to this card" (Dead Pool):
    /// added, never a loss.
    fn dead_pool_counters(&mut self, subject: MinionId) {
        if !self.state.minions[subject.index()].is_vampire() {
            return;
        }
        let Some(opponent) = self.combat.as_ref().and_then(|cb| {
            cb.side_of_minion(subject)?;
            cb.sides.iter().map(|s| s.minion).find(|&o| o != subject)
        }) else {
            return;
        };
        let o = &self.state.minions[opponent.index()];
        let owner = o.owner;
        let Some(clan) = o.clan() else {
            return;
        };
        let hook = Hook::CombatOpponentOfOwnClanLeft(clan);
        for (id, r) in self.fired_riders(hook, &HookAt::of(owner)) {
            for &e in r.effects {
                self.apply_rider_effect(id, e, hook);
            }
        }
    }

    /// "When a minion opposing an anarch in combat leaves the ready region,
    /// the controller of that anarch may move a counter from the bank to a
    /// vampire in his or her uncontrolled region" (Flames of
    /// Insurrection): one offer for each copy in play; both Anarchs of a
    /// combat leaving, both controllers (ANK 20180627-2).
    fn flames_offers(&mut self, subject: MinionId) {
        let Some(opponent) = self.combat.as_ref().and_then(|cb| {
            cb.side_of_minion(subject)?;
            cb.sides.iter().map(|s| s.minion).find(|&o| o != subject)
        }) else {
            return;
        };
        if self.state.sect_of(opponent) != Some(crate::crypt::Sect::Anarch) {
            return;
        }
        let seat = self.state.minions[opponent.index()].owner;
        for (id, r) in self.fired_riders(Hook::CombatOpponentOfAnarchLeft, &HookAt::ANY) {
            for e in r.effects {
                match *e {
                    Effect::AnarchControllerMayBloodToUncontrolled(n) => {
                        self.interrupts.push(Interrupt::UncontrolledBlood {
                            seat,
                            clan: None,
                            n,
                            may: true,
                            cause: Cause::Effect(Source::Card(id)),
                            older_than: None,
                        })
                    }
                    other => unreachable!("not an Anarch-combat rider effect: {other:?}"),
                }
            }
        }
    }

    /// A vampire of the clan a `Modifier::UnlockAfterMinionPhaseForClan`
    /// names burned the ready `subject` or sent it to torpor: in combat, its
    /// opponent; out of it, the acting vampire of a directed action (Code of
    /// Samiel). It may unlock as the minion phase ends.
    fn unlock_after_minion_phase_earned(&mut self, subject: MinionId) {
        let st = &self.state;
        if !st.minions[subject.index()].is_vampire() {
            return;
        }
        let by = match self
            .combat
            .as_ref()
            .filter(|cb| cb.side_of_minion(subject).is_some())
        {
            Some(cb) => cb.sides.iter().map(|s| s.minion).find(|&o| o != subject),
            None => self
                .action
                .as_ref()
                .filter(|a| a.acting != subject && a.directed_seat(st).is_some())
                .map(|a| a.acting),
        };
        let Some(by) = by.filter(|&b| {
            let v = &st.minions[b.index()];
            v.present()
                && v.is_vampire()
                && st.layers.iter().any(|l| {
                    st.layer_active(l)
                        && matches!(l.modifier,
                            cards::Modifier::UnlockAfterMinionPhaseForClan(c) if v.clan() == Some(c))
                })
        }) else {
            return;
        };
        let entry = (
            cards::Lasting::MayUnlockAfterMinionPhase,
            crate::state::Expiry::EndOfTurn,
            st.active,
        );
        let timed = &mut self.state.minions[by.index()].timed;
        if !timed.contains(&entry) {
            timed.push(entry);
        }
    }

    /// "When a non-Camarilla vampire you control sends an opposing vampire
    /// to torpor in combat, you may lock this card to put a torture counter
    /// on the opposing vampire" (The Path of Lilith): offered at once.
    fn torture_offers(&mut self, subject: MinionId) {
        let v = &self.state.minions[subject.index()];
        if !v.is_vampire() || !v.in_torpor {
            return;
        }
        let Some(opponent) = self.combat.as_ref().and_then(|cb| {
            cb.side_of_minion(subject)?;
            cb.sides.iter().map(|s| s.minion).find(|&o| o != subject)
        }) else {
            return;
        };
        let o = &self.state.minions[opponent.index()];
        if !o.is_vampire() || self.state.sect_of(opponent) == Some(crate::crypt::Sect::Camarilla) {
            return;
        }
        let seat = o.owner;
        let on = |c: &CardInPlay| !c.locked;
        let at = HookAt {
            seat: Some(seat),
            ..HookAt::on(&on)
        };
        for (id, r) in self.fired_riders(Hook::OwnNonCamarillaSendsToTorpor, &at) {
            for e in r.effects {
                match *e {
                    Effect::MayLockForTorture => self.interrupts.push(Interrupt::MayTorture {
                        seat,
                        card: id,
                        minion: subject,
                    }),
                    other => unreachable!("not a torture rider effect: {other:?}"),
                }
            }
        }
    }

    /// The acting Methuselah's `clan` vampire bled for `amount`: the cards
    /// counting it (Alamut: "put the pool lost by that Methuselah on this
    /// card").
    pub(crate) fn own_bleed_riders(
        &mut self,
        seat: SeatId,
        acting: MinionId,
        bled: SeatId,
        amount: u8,
    ) {
        // Printed on the acting vampire (Fotini Katsikaris: "+1 hand size
        // until your next discard phase").
        // The action is out of `self.action` here: its requirements read
        // on the bled seat (Ganhuru's "your prey": a deflected bleed is not,
        // rules-qa 50.3).
        for r in self.printed_riders(acting, Hook::OwnBleedSuccessful, None) {
            if r.requires
                .contains(&cards::Requirement::BledControlsReadyTitled)
                && !self.state.minions_of(bled).any(|m| {
                    let v = &self.state.minions[m.index()];
                    v.ready()
                        && v.is_vampire()
                        && self.state.title_of(m) != crate::crypt::Title::None
                })
            {
                continue;
            }
            if r.requires.contains(&cards::Requirement::BleedAgainstPrey)
                && self.state.prey_counting(seat, bled) != bled
            {
                continue;
            }
            for e in r.effects {
                match *e {
                    Effect::HandSizeUntilDiscard(n) => {
                        self.state.seats[seat.index()].timed.add(
                            TimedStat::HandSize,
                            Expiry::DiscardPhase,
                            n as i8,
                        );
                    }
                    Effect::SkipNextUnlock => self.state.minions[acting.index()].skip_unlock = true,
                    // Another's turn: transfers there are not this seat's.
                    Effect::TransfersThisTurn(n) => {
                        if seat == self.state.active && self.state.in_minion_phase {
                            self.state.seats[seat.index()].transfers_next += n;
                        }
                    }
                    // Icarus: his own text, he its bearer.
                    Effect::PeekBledHandIfBearer => self.peek(seat, bled),
                    Effect::DamageBledAnarchs(n) => {
                        let anarchs: Vec<MinionId> = self
                            .state
                            .minions_of(bled)
                            .filter(|&m| {
                                self.state.minions[m.index()].is_vampire()
                                    && self.state.sect_of(m) == Some(crate::crypt::Sect::Anarch)
                            })
                            .collect();
                        for m in anarchs {
                            if self.state.minions[m.index()].present() {
                                self.damage_out_of_combat(m, n, false);
                            }
                        }
                    }
                    Effect::GainPool(n) => self.state.gain_pool(seat, n as i32),
                    // Doctor Streck: the bled Methuselah, replaced at once.
                    Effect::TargetSeatDiscardsAtRandom(n) => {
                        let k = (n as usize).min(self.state.seats[bled.index()].hand.len());
                        self.discard_at_random(bled, k);
                        self.replace(bled, k, None);
                    }
                    other => unreachable!("not an own-bleed rider effect: {other:?}"),
                }
            }
        }
        let clan = self.state.minions[acting.index()].clan();
        for (id, r) in self.fired_riders(Hook::OwnBleedSuccessful, &HookAt::of(seat)) {
            for e in r.effects {
                match *e {
                    Effect::CountersFromOwnBleed(k) if clan == Some(k) => {
                        self.state.cards[id.index()].counters += amount;
                    }
                    Effect::CountersFromOwnBleed(_) => {}
                    Effect::PeekBledHandIfBearer => {
                        if self.state.cards[id.index()].bearer() == Some(acting) {
                            self.peek(seat, bled);
                        }
                    }
                    // Its prey as the bleed resolves; the turn's use spent
                    // only when it applies (ANK 20180719-4).
                    Effect::BearerBloodIfBledPrey(n) => {
                        let key = AbilitySource::Card(id).use_key(128);
                        if self.state.cards[id.index()].bearer() == Some(acting)
                            && bled == self.state.prey(seat)
                            && !(r.requires.contains(&cards::Requirement::OncePerTurn)
                                && self.state.turn_uses.contains(&key))
                        {
                            self.state.turn_uses.push(key);
                            self.state.gain_blood(acting, n);
                        }
                    }
                    other => unreachable!("not an own-bleed rider effect: {other:?}"),
                }
            }
        }
    }

    /// `bled` was successfully bled by `acting`: the riders printed on
    /// their vampires (Keller Thiel: "minions burn 1 blood or life after
    /// bleeding you successfully"), each read live.
    pub(crate) fn bled_riders(&mut self, bled: SeatId, acting: MinionId) {
        let ms: Vec<MinionId> = self.state.minions_of(bled).collect();
        for m in ms {
            for r in self.printed_riders(m, Hook::BledSuccessfully, None) {
                for e in r.effects {
                    match *e {
                        Effect::ActingBurnsBloodOrLife(n) => {
                            if !self.state.minions[acting.index()].present() {
                                continue;
                            }
                            let by = Cause::Effect(crate::notes::Source::Minion(m));
                            self.caused(by, |e| e.state.burn_blood(acting, n));
                            let v = &self.state.minions[acting.index()];
                            if v.is_ally() && v.blood == 0 {
                                self.lifeless(acting);
                            }
                        }
                        other => unreachable!("not a bled rider effect: {other:?}"),
                    }
                }
            }
        }
    }
}
