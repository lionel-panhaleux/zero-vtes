//! Action declaration, scoping, control changes, and action-time
//! costs/discounts.

use super::{
    equip_at_target, names_referendum, printed_stealth, second_target_of, ActionCtx, ActionNote,
    ActionState, Off, Outcome, Taken,
};
use crate::cards::{self, Effect, Hook, PlayCtx, Scope, Stat, Target};
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::notes::Cause;
use crate::plays::HookAt;
use crate::state::{CardId, CardInPlay};
use crate::window::OrderedWindow;

impl Engine {
    /// Announce an action (rulebook "Detailed action flow"): lock the acting
    /// minion, compute base stealth and the block-eligible seats, open the
    /// as-announced window. Card actions arrive with their play context.
    pub(crate) fn declare_action(
        &mut self,
        minion: MinionId,
        kind: ActionKind,
        torpor_target: Option<MinionId>,
        card: Option<PlayCtx>,
        source: Option<cards::AbilitySource>,
    ) {
        for v in &mut self.state.minions {
            v.blood_lost_action.0 = 0;
        }
        let owner = self.state.minions[minion.index()].owner;
        // A printed mandatory action (advanced rules §3.9, rules-qa 32.10):
        // Massassi's Honor's hand-off, Chain of Command's or Spirit
        // Marionette's bleed (an ability's own: `use_ability`).
        let st = &self.state;
        let forced = st
            .handed_off
            .0
            .iter()
            .any(|h| h.minion == minion && !h.begun && st.cards[h.card.index()].present())
            || kind == ActionKind::Bleed
                && (st
                    .forced_bleeds
                    .0
                    .iter()
                    .any(|&(m, by)| m == minion && by == owner)
                    || st
                        .commands
                        .iter()
                        .any(|c| c.seat == owner && !c.done && c.members.contains(&minion)));
        self.state.forced_bleeds.0.retain(|&(m, _)| m != minion);
        let cardless = self
            .state
            .cardless_bleeds
            .0
            .iter()
            .position(|e| e.0 == minion)
            .map(|i| self.state.cardless_bleeds.0.remove(i))
            .filter(|_| kind == ActionKind::Bleed && card.is_none() && source.is_none());
        self.profiles[owner.index()].add(crate::profile::Count::Actions, 1);
        // Massassi's Honor: the handed-off action declared.
        for h in &mut self.state.handed_off.0 {
            if h.minion == minion {
                h.begun = true;
            }
        }
        // Hay Ride's play from the ash heap: this action, taken or not.
        self.state.seats[owner.index()].next_from_ash = crate::state::SparseOption(None);
        // Marlena "does not lock when performing a recruit ally action".
        let unlocked_recruit = kind == ActionKind::Recruit
            && self.state.printed_mod(
                minion,
                Stat::RecruitsUnlockedOncePerTurn,
                crate::state::PrintedCtx::default(),
            ) > 0;
        if !unlocked_recruit {
            self.state.minions[minion.index()].locked = true;
        }
        if kind == ActionKind::Recruit {
            self.state.minions[minion.index()].recruited_ally_this_turn = true;
        }
        self.state.action_serial += 1;
        self.state.corruption_burned.clear();
        self.state.acting = Some(minion);
        if kind == ActionKind::Hunt {
            self.state.minions[minion.index()].hunted = true;
        }
        self.state.action_vps = self.state.seats.iter().map(|s| s.half_vps).collect();
        // "When the action is announced, … lock X Orun" (Brutal Influence).
        if let Some(p) = card {
            let def = cards::lookup(p.card).expect("definition");
            for &e in def.modes[p.mode as usize].effects {
                if let Effect::LockActorHeldX(h) = e {
                    self.lock_held(minion, h, p.x, None);
                }
            }
        }
        self.state.phase_actions = self.state.phase_actions.saturating_add(1);
        // Lock: an ally burning its last life is burned, its action
        // announced (as a block's attempt, rules-qa 41.4).
        if self.burn_to_attempt(minion) {
            let v = &self.state.minions[minion.index()];
            if v.is_ally() && v.blood == 0 {
                self.lifeless(minion);
            }
        }
        // The acting minion's controller: the active Methuselah, or another
        // one's vampire taking an action in their phase (Enkil Cog).
        let seat = self.state.minions[minion.index()].owner;
        self.state.seats[seat.index()].acted_this_turn = true;
        self.state.minions[minion.index()].attempted_this_turn = true;
        let own_target = torpor_target.map(|t| self.state.minions[t.index()].owner == seat);
        // Donatello Giovanni: the chosen vampire attempting to bleed moves
        // 1 blood to him, each attempt (rules-qa 67.3).
        if kind == ActionKind::Bleed {
            let marks: Vec<MinionId> = self
                .state
                .unlock_marks
                .iter()
                .filter(|&&(k, c, _)| (k, c) == (crate::state::UnlockMark::BleedToll, minion))
                .map(|&(_, _, d)| d)
                .collect();
            for d in marks {
                if self.state.minions[d.index()].present()
                    && self.state.minions[minion.index()].blood > 0
                {
                    let mark = Cause::Effect(crate::notes::Source::Minion(d));
                    self.caused(mark, |e| {
                        e.state.lose_blood(minion, 1);
                        e.state.gain_blood(d, 1);
                    });
                }
            }
        }
        let (base_stealth, bleed_target, directed_seat) = match kind {
            // "Bleed any Methuselah" (Kindred Spirits): the card's seat target.
            ActionKind::Bleed => {
                let t = match card.map(|p| p.target) {
                    Some(Target::Seat(t)) => t,
                    _ => self.state.prey(seat),
                };
                // A bleed card's "+1 stealth action" (Illegalism [chi], The
                // Platinum Protocol [obf], Night Moves).
                let printed = card.map_or(0, |p| {
                    let def = cards::lookup(p.card).expect("definition");
                    printed_stealth(def.modes[p.mode as usize].effects)
                });
                (printed, Some(t), Some(t))
            }
            // "+1 stealth Ⓓ action if the target minion is controlled by
            // another Methuselah" (Charnas the Imp): the employ stays an
            // employ (ANK 20230408).
            ActionKind::Employ => {
                let at = match card.map(|p| p.target) {
                    Some(Target::Minion(m)) => Some(self.state.minions[m.index()].owner),
                    _ => None,
                };
                (1, None, at.filter(|&c| c != seat))
            }
            ActionKind::Hunt
            | ActionKind::LeaveTorpor
            | ActionKind::Recruit
            | ActionKind::EquipFrom
            | ActionKind::BecomeAnarch
            | ActionKind::Power => (1, None, None),
            // Directed at the marked minion's controller (rulebook "Red
            // List").
            ActionKind::RedListHunt => {
                let t = torpor_target.map(|t| self.state.minions[t.index()].owner);
                (1, None, t)
            }
            // Granted by a card in play: its printed stealth only (rules-qa
            // 6.2), added by `use_ability`.
            ActionKind::EquipFound => (0, None, None),
            ActionKind::Equip => {
                // +1 stealth, and what the equipment prints for the action
                // to equip with it (Unlicensed Taxicab).
                let play = card.expect("equipment card");
                let def = cards::lookup(play.card).expect("definition");
                // Bloodstone: directed at another Methuselah's bearer, still
                // an equip (ANK 20230408); the Videotape at its chosen's.
                let at = match play.target {
                    Target::Minion(m) if equip_at_target(def.modes[play.mode as usize].effects) => {
                        Some(self.state.minions[m.index()].owner).filter(|&c| c != seat)
                    }
                    _ => None,
                };
                (
                    1 + printed_stealth(def.modes[play.mode as usize].effects),
                    None,
                    at,
                )
            }
            ActionKind::Political => match card {
                Some(_) => (1, None, None),
                None => (0, None, None),
            },
            ActionKind::Card => {
                // Directed at its target's controller, unless that is the
                // acting Methuselah (Ⓓ is a reminder; rules-qa 17.4).
                let play = card.expect("action card");
                let def = cards::lookup(play.card).expect("definition");
                let controller = match play.target {
                    Target::Minion(m) => Some(self.state.minions[m.index()].owner),
                    Target::Card(c) => Some(self.state.card_controller(c)),
                    Target::Seat(s) => Some(s),
                    _ => None,
                };
                (
                    printed_stealth(def.modes[play.mode as usize].effects),
                    None,
                    controller.filter(|&c| c != seat),
                )
            }
            ActionKind::BurnCard | ActionKind::StealCard => {
                // Directed at the card's controller; one's own card makes
                // it undirected. No default stealth for an action granted
                // by a card in play — only what its text prints (rules-qa
                // 6.2).
                let controller = self.state.card_controller(source.expect("source").card());
                (0, None, (controller != seat).then_some(controller))
            }
            // A granted action with its effects at resolution: its printed
            // stealth only, added by `use_ability`, which sets the target
            // (and so the directed seat) before the as-announced window.
            ActionKind::Ability => (0, None, None),
            ActionKind::Rescue | ActionKind::Diablerie | ActionKind::BurnImbued => {
                let t = torpor_target.expect("torpor target");
                // A diablerie card's stealth is its own (Stealing Years).
                let printed = card.map_or(0, |p| {
                    cards::lookup(p.card)
                        .map_or(0, |d| printed_stealth(d.modes[p.mode as usize].effects))
                });
                if own_target == Some(true) {
                    (1 + printed, None, None)
                } else {
                    (printed, None, Some(self.state.minions[t.index()].owner))
                }
            }
        };
        let mut order = self.action_order(seat, directed_seat);
        // A second target's Methuselah next (Taunt the Caged Beast [ANI]).
        if let Some(s) = second_target_of(card.as_ref())
            .map(|m| self.state.minions[m.index()].owner)
            .filter(|&s| s != seat)
        {
            order.retain(|&o| o != s);
            let at = order.len().min(2);
            order.insert(at, s);
        }
        // Woken as its card was played (rules-qa 96.4).
        let woken = std::mem::take(&mut self.state.pre_woken);
        let tolled: Vec<CardId> = self
            .state
            .borne(minion)
            .filter(|l| matches!(l.modifier, cards::Modifier::HostActionToll(_)))
            .map(|l| l.source)
            .collect();
        self.action = Some(ActionCtx {
            tolled,
            woken,
            cardless_bonus: cardless,
            seat,
            acting: minion,
            kind,
            card,
            source,
            // An action card's target (Entrancement's ally); a granted
            // action's is set by `use_ability`.
            target: match (kind, card) {
                (ActionKind::Card, Some(p)) => p.target,
                _ => Target::None,
            },
            torpor_target,
            bleed_target,
            base_stealth,
            state: ActionState::AsAnnounced,
            window: OrderedWindow::new(order.clone()),
            order,
            titled_cannot_block: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::TitledCannotBlock)
                })
            }),
            rescue_cost: 2,
            // An action card's own "allies cannot block this action"
            // (Slaughtering the Herd [dom]).
            allies_cannot_block: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::AlliesCannotBlock)
                })
            }),
            pool_if_successful: 0,
            // "Gain 1 pool if the bleed is successful (for 1 or more)"
            // (Kindred Spirits): paid only when bleed resolves for >= 1.
            bleed_pool_if_successful: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .map(|e| match e {
                    Effect::PoolIfSuccessful(n) => *n,
                    _ => 0,
                })
                .sum(),
            from_torpor: card
                .and_then(|p| cards::lookup(p.card).map(|d| &d.modes[p.mode as usize]))
                .is_some_and(|m| m.requires.contains(&cards::Requirement::ActorInTorpor)),
            // The action card's own damage after resolution (Force of Will).
            damage_after: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .fold(crate::combat::Damage::default(), |mut d, e| {
                    if let Effect::DamageAfterResolution { n, aggravated } = *e {
                        if aggravated {
                            d.aggravated += n;
                        } else {
                            d.normal += n;
                        }
                    }
                    d
                }),
            // "If this action is blocked … cancel combat" (Sowing
            // Dissension).
            cancel_combat_if_blocked: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .find_map(|e| match *e {
                    Effect::MayCancelCombatIfBlocked {
                        blood,
                        unlock,
                        untitled_blocker,
                    } => Some((blood, unlock, untitled_blocker)),
                    _ => None,
                }),
            // "If this action is blocked" riders of the action card (Show
            // of Force), the acting minion's in the block's combat.
            block_riders: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .filter_map(|e| match e {
                    Effect::IfBlocks(r) => Some((
                        minion,
                        *r,
                        card.map_or(&[][..], |p| crate::combat::played_tags(&p)),
                    )),
                    _ => None,
                })
                .collect(),
            // The action card's own Disciplines, played by the acting
            // minion.
            disciplines_played: card
                .map(|p| {
                    crate::library::LIBRARY[p.card as usize].modes
                        [cards::library_mode(p.card, p.mode as usize)]
                    .tags
                    .iter()
                    .filter(|t| cards::is_discipline(t))
                    .map(|t| (minion, cards::discipline_key(t)))
                    .collect()
                })
                .unwrap_or_default(),
            // An action card's hunt (Psychophagia).
            card_hunt: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::HuntAction)
                })
            }),
            mandatory: forced
                || self.state.minions[minion.index()].must_hunt
                    && (kind == ActionKind::Hunt
                        || card.is_some_and(|p| {
                            cards::lookup(p.card).is_some_and(|d| {
                                d.modes[p.mode as usize]
                                    .effects
                                    .contains(&Effect::HuntAction)
                            })
                        })),
            // "This vampire cannot play other cards requiring 1 or more
            // Disciplines this action" (Cheat the Fates [tem]).
            no_discipline_cards: card.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&Effect::NoDisciplineCardsThisAction)
                })
            }),
            // "Anarchs get -1 intercept during this action" (Fiendish
            // Tongue).
            sect_intercept: card
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .unwrap_or(&[])
                .iter()
                .filter_map(|e| match *e {
                    Effect::SectInterceptThisAction(sect, n) => Some((sect, n)),
                    _ => None,
                })
                .collect(),
            // The action card's own "that minion may not attempt to block
            // this action" (Red List).
            barred_blockers: match card {
                Some(p)
                    if cards::lookup(p.card).is_some_and(|d| {
                        d.modes[p.mode as usize]
                            .effects
                            .contains(&Effect::TargetCannotBlock)
                    }) =>
                {
                    match p.target {
                        Target::Minion(t) => vec![t],
                        _ => Vec::new(),
                    }
                }
                _ => Vec::new(),
            },
            ..Default::default()
        });
        self.note_action(false);
        // The action card's own layers for the whole action (The Ailing
        // Spirit [obe], Cheat the Fates [tem]).
        if let Some(def) = card.and_then(|p| cards::lookup(p.card).map(|d| (d, p.mode))) {
            for e in def.0.modes[def.1 as usize].effects {
                if let Effect::DeclaredActionLayer(modifier) = *e {
                    self.state.layers.push(cards::Layer {
                        scope: Scope::Action,
                        modifier,
                        source: crate::state::CardId(u32::MAX),
                    });
                }
            }
        }
        // Hazimel's, Tainted Vitae's toll: burned as the action is
        // announced, its card no longer cancelable as played.
        let a = self.action.as_ref().expect("action");
        let toll = if a.directed_seat(&self.state).is_some() {
            let target = a.torpor_target.map_or(a.target, Target::Minion);
            let through = match a.source {
                Some(cards::AbilitySource::Card(c))
                    if matches!(a.kind, ActionKind::BurnCard | ActionKind::StealCard)
                        || self
                            .granted_effects(a)
                            .contains(&Effect::DirectedAtSourceController) =>
                {
                    Some(c)
                }
                _ => None,
            };
            let bleed_at = a.bleed_target.filter(|_| a.kind == ActionKind::Bleed);
            self.announce_toll(minion, target, through, bleed_at)
        } else {
            0
        };
        if toll > 0 {
            self.paying(|e| e.state.burn_blood(minion, toll));
        }
        // The reductions announced with the card: a lock is made now —
        // once the card is no longer cancelable as played (The Line: not
        // locked if the card is canceled, ANK 20230620).
        if let Some(play) = card {
            self.apply_announced_discounts(&play);
            // Gear Up [nec], Scarlet Lore [nec]: the card named with the
            // announcement (LSJ 20010627).
            let of = cards::lookup(play.card).and_then(|d| {
                d.modes[play.mode as usize]
                    .effects
                    .iter()
                    .find_map(|e| match e {
                        Effect::AshCardOfToHand(of) | Effect::AshCardOfToLibraryTop(of) => {
                            Some(*of)
                        }
                        _ => None,
                    })
            });
            if let Some(of) = of {
                self.interrupts
                    .push(crate::draws::Interrupt::NameOwnAshCard {
                        seat,
                        of,
                        upto: false,
                    });
            }
        }
        // Veil the Legions [OBF]: one of the next X actions this turn gets
        // +1 stealth, counted as it is announced (a later cancel does not
        // give it back: LSJ 20070526).
        let seat_state = &mut self.state.seats[seat.index()];
        if seat_state.veil_left > 0 {
            seat_state.veil_left -= 1;
            self.action.as_mut().expect("action").stealth_mods += 1;
        }
        // Tangle Atropos' Hand [TEM]: its vampire's next action this turn.
        let next = std::mem::take(&mut self.state.minions[minion.index()].next_action_stealth);
        self.action.as_mut().expect("action").stealth_mods += next;
        self.flow = Flow::Action;
        // Clio's Kiss [tem]: both cards named with the announcement (LSJ
        // 20000222).
        if card.is_some_and(|p| {
            cards::lookup(p.card).is_some_and(|d| {
                d.modes[p.mode as usize]
                    .effects
                    .iter()
                    .any(|e| matches!(e, Effect::ExchangeHandForAsh(_)))
            })
        }) {
            self.flow = Flow::Exchange { ash: None };
        }
        self.host_announces_riders(minion);
        self.non_anarch_acts_riders(minion);
        // Who pays the rescue's blood: chosen as it is announced, paid as
        // it resolves (rules-qa 48.8, 3.6).
        if kind == ActionKind::Rescue {
            self.flow = Flow::RescueCost;
        }
    }

    /// The acting Methuselah's pool paid for the action (`self.action`
    /// set), its last ousting them: the action ends with them, the turn
    /// passing on their turn, else (Enkil Cog's action) the active
    /// Methuselah's phase going on (rules-qa 49.6). Whether it ended (not
    /// for an oust a Life Boon defers).
    pub(crate) fn acting_pool_out(&mut self, seat: SeatId) -> bool {
        self.acting_pool_out_with(seat, &[])
    }

    /// `acting_pool_out`, `with` ousted in the same batch (the prey its
    /// bleed runs out: no 6 pool to the payer, `oust_now`).
    pub(super) fn acting_pool_out_with(&mut self, seat: SeatId, with: &[SeatId]) -> bool {
        // An oust held earlier in the action (a toll's last pool) is this
        // one: the action may end in it (`drop_action`).
        if let Some(a) = self.action.as_mut().filter(|a| a.seat == seat) {
            a.oust_held = false;
        }
        let batch: Vec<SeatId> = std::iter::once(seat).chain(with.iter().copied()).collect();
        self.oust_batch(&batch);
        if !self.state.seats[seat.index()].ousted {
            return false;
        }
        if seat == self.state.active && self.state.living() > 1 {
            self.next_turn();
        }
        if self.action.is_some() {
            self.acting_seat_ousted();
        }
        true
    }

    /// The oust an action's last pool held for its effect (`oust_held`),
    /// now the effect is applied — before a combat or referendum it leads
    /// to (PIB 20130627, vekn-50461 #m23, #m24), a pool it gained counted
    /// (#m25): whether the action ended with it.
    pub(crate) fn release_held_oust(&mut self) -> bool {
        let Some(a) = self.action.as_mut().filter(|a| a.oust_held) else {
            return false;
        };
        a.oust_held = false;
        let seat = a.seat;
        let s = &self.state.seats[seat.index()];
        !s.ousted && s.pool <= 0 && self.acting_pool_out(seat)
    }

    /// An action whose Methuselah is out of the game is over (rules-qa
    /// 49.6, 51.5), however the last pool went (an interrupt's cost behind
    /// others, a Life Boon declined): read once the interrupts and any Boon
    /// are settled, a combat's own oust left to `combat_ousts`, and never
    /// past a game over (the time limit's half VPs are not paid twice).
    pub(crate) fn settle_acting_ousted(&mut self) {
        let out = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.seats[a.seat.index()].ousted);
        let settled =
            self.interrupts.is_empty() && self.ousting.is_none() && !self.answer_pending();
        let suspended = self
            .action
            .as_ref()
            .is_some_and(|a| a.hunt_in_combat.is_some());
        let combat = self.combat.is_some() && !suspended;
        if out && settled && !combat && !matches!(self.flow, Flow::GameOver) {
            self.acting_seat_ousted();
        }
    }

    /// What lasts for the action goes with it, at its end, resolved or cut
    /// short: its layers, the cards held back until its end, its timed
    /// effects.
    pub(crate) fn release_action_scope(&mut self) {
        self.state.layers.retain(|l| l.scope != Scope::Action);
        self.release_action_holds();
        // High Orun's hand size.
        for seat in &mut self.state.seats {
            seat.timed.expire(crate::state::Expiry::Action);
        }
        for m in &mut self.state.minions {
            m.timed
                .retain(|&(_, until, _)| until != crate::state::Expiry::Action);
        }
    }

    /// The action under way ended for good (resolved, or cut short by an
    /// oust or the turn's end), noted for a narrator.
    pub(crate) fn drop_action(&mut self) -> Option<ActionCtx> {
        // No release here: `acting_seat_ousted` ends the action mid-oust.
        debug_assert!(
            !self.action.as_ref().is_some_and(|a| a.oust_held),
            "an action ended with its oust held (release_held_oust)"
        );
        // Massassi's Honor: burned at the end of the handed-off action.
        let acting = self.action.as_ref()?.acting;
        let done: Vec<CardId> = self
            .state
            .handed_off
            .0
            .iter()
            .filter(|h| h.begun && h.minion == acting)
            .map(|h| h.card)
            .collect();
        self.state.handed_off.0.retain(|h| !done.contains(&h.card));
        for c in done {
            if self.state.cards[c.index()].present() {
                self.burn_card_in_play(c);
            }
        }
        let a = self.action.as_ref()?;
        if matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled)) {
            let m = a.acting;
            self.state.turn_successes.push(m);
        }
        self.note_action(true);
        self.state.gain_split = None;
        // Enrage [PRE]: burned after the vampire's action resolves.
        for id in self.action.as_ref()?.tolled.clone() {
            if self.state.cards[id.index()].present() {
                self.burn_card_in_play(id);
            }
        }
        self.action.take()
    }

    /// The action under way, declared or ending, noted for a narrator.
    fn note_action(&mut self, ended: bool) {
        let ousted = self
            .action
            .as_ref()
            .is_some_and(|a| self.state.seats[a.seat.index()].ousted);
        if let (Some(_), Some(a)) = (self.notes.as_ref(), self.action.as_ref()) {
            let action = Box::new(a.clone());
            self.push_note(crate::notes::Note::Action(ActionNote {
                action,
                ended,
                ousted,
            }));
        }
    }

    /// "Each time the attached vampire announces an action, they move 1
    /// blood from themselves to this acting vampire" (Slaughtering the Herd
    /// [DOM]): riders of the cards on the acting minion.
    fn host_announces_riders(&mut self, acting: MinionId) {
        let on = |c: &CardInPlay| c.host == Some(acting);
        for (id, r) in self.fired_riders(Hook::HostAnnouncesAction, &HookAt::on(&on)) {
            let by = self.state.cards[id.index()].by;
            for e in r.effects {
                match *e {
                    Effect::HostBloodToBy(n) => {
                        let Some(to) = by.filter(|b| self.state.minions[b.index()].present())
                        else {
                            continue;
                        };
                        let moved = n.min(self.state.minions[acting.index()].blood);
                        self.caused(Cause::Effect(crate::notes::Source::Card(id)), |e| {
                            e.state.lose_blood(acting, moved);
                            e.state.gain_blood(to, moved);
                        });
                    }
                    // Putrefaction [THN]: unpreventable, as it takes an
                    // action.
                    Effect::DamageHost(n) => self.damage_out_of_combat(acting, n, false),
                    other => self.apply_rider_effect(id, other, Hook::HostAnnouncesAction),
                }
            }
        }
    }

    /// Waiting Game: a counter burned for a non-Anarch vampire's action;
    /// none left, the card burns.
    fn non_anarch_acts_riders(&mut self, acting: MinionId) {
        let v = &self.state.minions[acting.index()];
        if !v.is_vampire() || self.state.sect_of(acting) == Some(crate::crypt::Sect::Anarch) {
            return;
        }
        for (id, r) in self.fired_riders(Hook::NonAnarchVampireActs, &HookAt::ANY) {
            if !self.state.cards[id.index()].present() {
                continue;
            }
            for &e in r.effects {
                self.apply_rider_effect(id, e, Hook::NonAnarchVampireActs);
            }
        }
    }

    /// `to` takes control of `m` (Puppet Master [DOM]), its cards with it:
    /// its block attempt fails, not barred (LSJ 20080326, PIB 20150501); a
    /// combat it is in ends, pending damage first (LSJ 20020618).
    pub(crate) fn take_control_now(&mut self, m: MinionId, to: SeatId) {
        let from = self.state.minions[m.index()].owner;
        if from == to {
            return;
        }
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.state == ActionState::Attempt(m))
        {
            self.resign_attempt();
        }
        if self
            .combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            let pending = self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pending.total() > 0 || s.unpreventable > 0)
            });
            // Damage still pending resolves first; the combat may end with
            // it (a combatant burned, a Methuselah ousted).
            if !(pending && self.apply_damage()) && self.combat.is_some() {
                self.end_combat_now();
            }
        }
        // A forced self-contest: the incoming copy burns (advanced rules
        // 1.13.1); but the other copy held temporarily from the same
        // Methuselah goes back, its hold broken by the contest, and that
        // Methuselah chooses which copy burns (LSJ 20030304, 20030305).
        if self.state.controls_vampire_copy(to, m) {
            let name = self.state.minions[m.index()].name();
            let held = self.state.minions_of(to).find(|&o| {
                let v = &self.state.minions[o.index()];
                o != m && v.name() == name && v.temp_from() == Some(from)
            });
            if let Some(o) = held.filter(|_| self.state.minions[m.index()].temp.is_none()) {
                self.return_temporary(o.index(), from);
                let card = self.state.minions[m.index()]
                    .crypt_card()
                    .expect("a vampire");
                self.interrupts.push(crate::draws::Interrupt::MinionOf {
                    seat: from,
                    of: from,
                    purpose: crate::draws::MinionPurpose::BurnSelfContested(card),
                });
                return;
            }
            self.burn_minion(m);
            return;
        }
        let v = &mut self.state.minions[m.index()];
        v.owner = to;
        let back = v.temp_from().unwrap_or(from);
        v.temp = Some(crate::state::TempControl {
            from: back,
            until: crate::state::TempUntil::EndOfTurn(0),
        });
    }

    /// `to` takes `m` for good, its cards with it, a combat it is in ended
    /// first (Contagion [DAI]), damage still pending resolving before (as
    /// `take_control_now`); a title it carries may now be contested.
    pub(crate) fn take_for_good_now(&mut self, m: MinionId, to: SeatId) {
        if self
            .combat
            .as_ref()
            .is_some_and(|c| c.side_of_minion(m).is_some())
        {
            let pending = self.combat.as_ref().is_some_and(|c| {
                c.sides
                    .iter()
                    .any(|s| s.pending.total() > 0 || s.unpreventable > 0)
            });
            if !(pending && self.apply_damage()) && self.combat.is_some() {
                self.end_combat_now();
            }
            if !self.state.minions[m.index()].in_play {
                return;
            }
        }
        let v = &mut self.state.minions[m.index()];
        if v.owner != to {
            v.take_for_good(to);
            if v.is_ally() {
                self.enter_card_contest(m);
            } else {
                self.enter_title_contest(m);
            }
        }
    }

    /// A corruption counter of `seat`'s on `t`; enough of them, `seat` may
    /// burn them to steal it (Cave of Apples, Reformation [ser]).
    pub(crate) fn corrupt_may_steal(&mut self, seat: SeatId, t: MinionId) {
        self.state.minions[t.index()].add_corruption(seat, 1);
        if self.corruption_steal_reached(seat, t) {
            self.interrupts
                .push(crate::draws::Interrupt::StealForCorruption { seat, minion: t });
        }
    }

    /// `seat`'s corruption counters on `t` equal or exceed "their capacity
    /// or cost" (Cave of Apples, Contagion): a vampire's capacity, an
    /// ally's printed cost (rules-qa 35.2), a mummy's capacity (121.131);
    /// `t` is not `seat`'s (rules-qa 90.4) nor a copy of one of `seat`'s
    /// (58.19).
    pub(crate) fn corruption_steal_reached(&self, seat: SeatId, t: MinionId) -> bool {
        let v = &self.state.minions[t.index()];
        let need = self.state.capacity_or_cost_by(t, seat).unwrap_or(u8::MAX);
        v.owner != seat
            && v.corruption_of(seat) >= need
            && !self.state.controls_vampire_copy(seat, t)
    }

    /// A card action's cost after its reductions (`reduced`), with what
    /// each counter source covers.
    pub(crate) fn reduced_cost_with(
        &self,
        a: &ActionCtx,
        pool: i32,
        blood: u8,
    ) -> (i32, u8, Vec<(CardId, u8)>) {
        self.reduced(
            pool,
            blood,
            (a.cost_reduction, a.blood_reduction, &a.counter_payments),
        )
    }

    /// An action card's cost as its action resolves: X read now (spec
    /// §1.7.1), the surcharge, the printed reductions, Nergal's if chosen
    /// (rules-qa 60.7) and the action's: X, the pool and blood due, Nergal's
    /// blood off, the counters taken.
    pub(super) fn action_card_cost(
        &self,
        a: &ActionCtx,
        play: PlayCtx,
    ) -> (u8, i32, u8, u8, Vec<(CardId, u8)>) {
        let def = cards::lookup(play.card).expect("definition");
        let mode = &def.modes[play.mode as usize];
        let x = cards::terms_x(&self.state, a.seat, play.card, mode).unwrap_or(play.x);
        let mut pool = cards::pool_cost(&self.state, a.seat, play.card, play.target);
        let mut blood = cards::blood_cost(&self.state, play.card, x)
            + play.grant_surcharge
            + self.card_surcharge(a.acting, play.card, play.mode, x);
        self.state
            .printed_cost_off_x(a.acting, play.card, play.mode, x)
            .apply(&mut pool, &mut blood);
        // A card rescue takes both rescue discounts and rescue surcharges
        // (owner, rules-qa 124.204, 131.2).
        if let (true, Target::Minion(t)) =
            (mode.effects.contains(&Effect::RescueAction), play.target)
        {
            let own =
                self.state
                    .printed_mod(t, Stat::RescueCost, crate::state::PrintedCtx::default());
            let surcharge = self.state.torpid_surcharge(Some(a.acting), t) as i32;
            let discount = self.state.rescue_discount(a.acting, t).0 as i32;
            blood = (blood as i32 + own + surcharge - discount).max(0) as u8;
        }
        let once = self.once_off_amount(&play, blood);
        let (pool, cost, used) = self.reduced_cost_with(a, pool, blood - once);
        let cost = self.blood_if_any(a.acting, play.card, play.mode, cost);
        // Lord Aaron: the frenzy toll, blood or pool.
        let (toll_pool, toll_blood) = match self.frenzy_toll(&play) {
            0 => (0, 0),
            t if play.toll_in_pool || self.state.minions[a.acting.index()].blood < cost + t => {
                (i32::from(t), 0)
            }
            t => (0, t),
        };
        (x, pool + toll_pool, cost + toll_blood, once, used)
    }

    /// Whether the action's card `play` can be paid as it resolves: an
    /// action card's cost, a bleed card's blood, a political card's blood
    /// and pool; `None` for another action.
    fn action_card_payable(&self, a: &ActionCtx, play: PlayCtx) -> Option<bool> {
        let blood = self.state.minions[a.acting.index()].blood;
        match a.kind {
            ActionKind::Card => {
                let (_, pool, cost, ..) = self.action_card_cost(a, play);
                Some(cost <= blood && pool <= self.state.seats[a.seat.index()].pool)
            }
            ActionKind::Bleed => Some(self.card_blood_due(a, play).0 <= blood),
            ActionKind::Political => {
                let pool = cards::pool_cost(&self.state, a.seat, play.card, play.target);
                Some(
                    self.card_blood_due(a, play).0 <= blood
                        && pool <= self.state.seats[a.seat.index()].pool,
                )
            }
            _ => None,
        }
    }

    /// Nergal's reduction declined as the card was announced, the card now
    /// unpayable without it and payable with it: offered (LSJ 20091021-2:
    /// "if he lost a blood during the course of an action that he could
    /// have paid for when announced"; rules-qa 96.3) — once.
    /// Charming Lobby's card with an X cost: X chosen as the action
    /// succeeds (LSJ 20100819).
    pub(super) fn offer_named_x(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let x = a.card.filter(names_referendum).and_then(|p| {
            let (card, mode) = p.named?;
            let def = cards::lookup(card)?;
            matches!(def.modes[mode as usize].terms, Some(cards::Terms::XBlood)).then_some(())
        });
        if x.is_none() || a.named_x.is_some() {
            return false;
        }
        let (seat, minion) = (a.seat, a.acting);
        self.interrupts
            .push(crate::draws::Interrupt::NamedX { seat, minion });
        self.flow = Flow::Action;
        true
    }

    pub(super) fn offer_reduction_at_resolution(&mut self) -> bool {
        let a = self.action.as_ref().expect("action context");
        let Some(play) = a.card.filter(|p| !p.once_off) else {
            return false;
        };
        let with = PlayCtx {
            once_off: true,
            ..play
        };
        if a.once_off_asked
            || a.cost_paid_early
            || !self.once_off_available(&play)
            || self.action_card_payable(a, play) != Some(false)
            || self.action_card_payable(a, with) != Some(true)
        {
            return false;
        }
        let (seat, minion) = (a.seat, a.acting);
        self.action.as_mut().expect("action context").once_off_asked = true;
        self.interrupts
            .push(crate::draws::Interrupt::ReductionAtResolution { seat, minion });
        self.flow = Flow::Action;
        true
    }

    /// The blood a bleed or political action card `play` costs as it is
    /// paid, Nergal's reduction (the second value, spent with
    /// `spend_once_cost_off` once paid: rules-qa 60.7, 93.9) and the
    /// action's off, with the counters it takes.
    pub(crate) fn card_blood_due(
        &self,
        a: &ActionCtx,
        play: PlayCtx,
    ) -> (u8, u8, Vec<(CardId, u8)>) {
        let blood = self.card_blood(a.acting, play, play.x);
        let once = self.once_off_amount(&play, blood);
        let (_, blood, used) = self.reduced_cost_with(a, 0, blood - once);
        let blood = self.blood_if_any(a.acting, play.card, play.mode, blood);
        (blood, once, used)
    }

    /// A vampire's blood paying 1 of a `(pool, blood)` cost (Regina Blake),
    /// if it still has one and something is left to pay: the cost less it,
    /// and the payer, whose blood the caller burns as the cost is paid.
    pub(crate) fn blood_payment(
        &self,
        payer: Option<MinionId>,
        pool: &mut i32,
        blood: &mut u8,
    ) -> Option<MinionId> {
        let r = payer.filter(|r| {
            let v = &self.state.minions[r.index()];
            v.present() && v.blood > 0
        })?;
        if *pool > 0 {
            *pool -= 1;
        } else if *blood > 0 {
            *blood -= 1;
        } else {
            return None;
        }
        Some(r)
    }

    /// A card in play whose text burns it without counters (Secret Horde,
    /// Swiss Cut), emptied by another card's effect: burned now, unless its
    /// burn waits for its unlock phase's end (Powerbase: Barranquilla, LSJ
    /// 20050105-1).
    pub(crate) fn burn_if_emptied(&mut self, c: CardId) {
        let card = &self.state.cards[c.index()];
        if card.present()
            && card.counters == 0
            && cards::burns_without_counters(card.card)
            && !cards::burns_empty_at_unlock_phase_end(card.card)
        {
            self.burn_without_counters(c);
        }
    }

    /// Spend the counters paying a cost (`reduced_cost_with`'s usage); a
    /// Ravnos Carnival with none left is burned, and a card burning without
    /// counters (`burn_if_emptied`).
    pub(crate) fn spend_counters(&mut self, used: &[(CardId, u8)]) {
        for &(c, n) in used {
            let card = &mut self.state.cards[c.index()];
            card.counters -= n.min(card.counters);
            card.emptied_by.0 = None;
            if card.counters == 0
                && matches!(
                    self.state.cost_source_of(c),
                    Some(cards::CostSource::Carnival(_))
                )
            {
                self.burn_card_in_play(c);
            }
            self.burn_if_emptied(c);
        }
    }

    /// The cost reductions announced with an action card, taken now
    /// (`take_discounts`), the counters spent as the cost is paid.
    pub(crate) fn apply_announced_discounts(&mut self, play: &PlayCtx) {
        let (either, blood, counters) = self.take_discounts(play);
        let a = self.action.as_mut().expect("action");
        a.cost_reduction += either;
        a.blood_reduction += blood;
        a.counter_payments.extend(counters);
        a.blood_payer = play.blood_payer;
    }

    /// What an announced reduction takes off, if it still can (The Line and
    /// Ravnos Cache unlocked, The Shard with the Edge): blood or pool, blood
    /// only, or counters spent as the cost is paid; and how its card is
    /// taken (locked, burned: Focus the Blood).
    pub(crate) fn discount_kind(&self, seat: SeatId, c: CardId) -> Option<(Off, Taken)> {
        use cards::CostSource as S;
        let card = &self.state.cards[c.index()];
        if !card.present() {
            return None;
        }
        let free = !card.locked;
        match self.state.cost_source_of(c)? {
            S::Line if free => Some((Off::Blood, Taken::Lock)),
            S::Shard if free && self.state.seats[seat.index()].has_edge => {
                Some((Off::Either, Taken::Lock))
            }
            S::Cache if free => Some((Off::Counters, Taken::Lock)),
            S::Investment => Some((Off::Counters, Taken::Kept)),
            S::SunsetStrip if free => Some((Off::Either, Taken::Lock)),
            S::LockPool(_) if free => Some((Off::Either, Taken::Lock)),
            S::Billionaire => Some((Off::Either, Taken::LockBody)),
            S::Carnival(_) | S::Hackerspace | S::BearerEquip | S::HostCounters { .. } => {
                Some((Off::Counters, Taken::Kept))
            }
            S::FocusBlood | S::HostBurnedForDiscipline(_) => Some((Off::Blood, Taken::Burned)),
            S::HireRequiringClan { .. } => Some((Off::Either, Taken::Burned)),
            _ => None,
        }
    }

    /// `discounts` by what they take off (`discount_kind`): ("blood or
    /// pool", blood only, counters).
    pub(crate) fn discount_offs(
        &self,
        seat: SeatId,
        discounts: impl IntoIterator<Item = (CardId, u8)>,
    ) -> (u8, u8, Vec<(CardId, u8)>) {
        let (mut either, mut blood, mut counters) = (0, 0, Vec::new());
        for (c, n) in discounts {
            match self.discount_kind(seat, c) {
                Some((Off::Either, _)) => either += n,
                Some((Off::Blood, _)) => blood += n,
                Some((Off::Counters, _)) => counters.push((c, n)),
                None => {}
            }
        }
        (either, blood, counters)
    }

    /// The reductions picked for `ctx`'s card, taken (The Line, The Shard
    /// with the Edge, Ravnos Cache locked; Focus the Blood burned):
    /// `discount_offs`, the counters spent as the cost is paid.
    pub(crate) fn take_discounts(&mut self, ctx: &PlayCtx) -> (u8, u8, Vec<(CardId, u8)>) {
        let discounts: Vec<(CardId, u8)> = ctx.discounts.into_iter().flatten().collect();
        let offs = self.discount_offs(ctx.seat, discounts.iter().copied());
        for (c, _) in discounts {
            match self.discount_kind(ctx.seat, c) {
                Some((_, Taken::Lock)) => self.state.cards[c.index()].locked = true,
                Some((_, Taken::LockBody)) => {
                    if let Some(b) = self.state.cards[c.index()].body {
                        self.state.minions[b.index()].locked = true;
                    }
                }
                Some((_, Taken::Burned)) => self.burn_card_in_play(c),
                _ => {}
            }
        }
        offs
    }

    /// `(pool, blood)` after its reductions, as paid (rules-qa 36.2): "blood or
    /// pool" first, then blood only, then each counter source for what it
    /// covers (Ravnos Cache, Hackerspace, Trophy: Wealth: pool first; Ravnos
    /// Carnival: blood only; Alan Sovereign's investments: pool only), with the
    /// counters each takes. The one reckoning of a cost: the payment, the cost
    /// terms' pass (`play_cost`) and the play's offer (`with_potential`).
    pub(crate) fn reduced(
        &self,
        pool: i32,
        blood: u8,
        (either, blood_only, counters): (u8, u8, &[(CardId, u8)]),
    ) -> (i32, u8, Vec<(CardId, u8)>) {
        let (mut pool, mut blood) = (pool, blood);
        crate::plays::reduce(&mut pool, &mut blood, either);
        blood = blood.saturating_sub(blood_only);
        let mut used = Vec::new();
        for &(c, x) in counters {
            let avail = x.min(self.state.cards[c.index()].counters);
            let source = self.state.cost_source_of(c);
            // Alan Sovereign's investments: the pool cost only.
            let pool_only = source == Some(cards::CostSource::Investment);
            let pool_first = matches!(
                source,
                Some(
                    cards::CostSource::Cache
                        | cards::CostSource::Hackerspace
                        | cards::CostSource::BearerEquip
                )
            ) && pool > 0;
            let n = if pool_first || pool_only {
                let n = avail.min(pool.max(0) as u8);
                pool -= n as i32;
                n
            } else {
                let n = avail.min(blood);
                blood -= n;
                n
            };
            used.push((c, n));
        }
        (pool, blood, used)
    }

    /// Blood `m`'s printed text adds to its directed actions (Daria), the
    /// action read by `ctx`.
    pub(crate) fn action_toll(&self, m: MinionId, ctx: crate::state::PrintedCtx) -> u8 {
        let free = ctx.kind == Some(ActionKind::Hunt) || ctx.card_hunt || ctx.enters_combat;
        let card = if free {
            0
        } else {
            self.state.card_action_toll(
                m,
                ctx.directed == Some(true),
                ctx.kind == Some(ActionKind::Bleed),
            )
        };
        // Bureaucratic Overload: every political action.
        let kind: u8 = self
            .state
            .in_play_layers()
            .map(|l| match l.modifier {
                cards::Modifier::ActionKindToll { kind, n } if ctx.kind == Some(kind) => n,
                _ => 0,
            })
            .sum();
        self.state
            .printed_mod(m, cards::Stat::ActionCost, ctx)
            .max(0) as u8
            + card
            + kind
    }

    /// Blood vampire `m` burns to announce a directed action at `target`,
    /// or at `through` (a card it burns or steals, or is directed through):
    /// Hazimel's, at him or a card on him; Tainted Vitae's on its host, a
    /// bleed at its controller (`bleed_at`).
    pub(crate) fn announce_toll(
        &self,
        m: MinionId,
        target: Target,
        through: Option<CardId>,
        bleed_at: Option<SeatId>,
    ) -> u8 {
        let st = &self.state;
        // Tainted Vitae: a bleed at the card's controller.
        let vitae: u8 = st
            .borne(m)
            .map(|l| match l.modifier {
                cards::Modifier::HostBleedAnnounceTollVsController(n)
                    if bleed_at == Some(st.card_controller(l.source)) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        let host = |c: CardId| st.cards[c.index()].host;
        let at = match target {
            Target::Minion(t) => Some(t),
            Target::Card(c) => host(c),
            _ => None,
        };
        let ctx = crate::state::PrintedCtx {
            opponent: Some(m),
            ..Default::default()
        };
        at.into_iter()
            .chain(through.and_then(host))
            .map(|t| st.printed_mod(t, Stat::DirectedAtAnnounceBlood, ctx).max(0) as u8)
            .max()
            .unwrap_or(0)
            + vitae
    }

    /// The target of action `o` and the card in play it acts through (a
    /// card it burns or steals, or is directed at the controller of), for
    /// `announce_toll`.
    pub(super) fn option_toll_target(&self, o: &Choice) -> (Target, Option<CardId>) {
        match *o {
            Choice::TakeAction {
                target: Some(t), ..
            } => (Target::Minion(t), None),
            Choice::Play { target, .. } => (target, None),
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => {
                let effects = source.mode(&self.state, ability).effects;
                let through = matches!(
                    effects.iter().find_map(|e| match e {
                        Effect::DeclareAction(k) => Some(*k),
                        _ => None,
                    }),
                    Some(ActionKind::BurnCard | ActionKind::StealCard)
                ) || effects.contains(&Effect::DirectedAtSourceController);
                let card = match source {
                    cards::AbilitySource::Card(c) if through => Some(c),
                    _ => None,
                };
                (target, card)
            }
            _ => (Target::None, None),
        }
    }

    /// The blood `o`, an action `m` announces, costs it before any toll:
    /// an action card's (surcharges and printed reductions in, less the
    /// reductions it could announce), a granted action's printed blood;
    /// none for a rulebook action (a rescue's may be the rescued one's).
    pub(super) fn announced_blood(&self, seat: SeatId, m: MinionId, o: &Choice) -> u8 {
        match *o {
            Choice::Play {
                card, mode, target, ..
            } => {
                let Some(&(lib, _)) = self.virtual_hand(seat).get(card as usize) else {
                    return 0;
                };
                let Some(def) = cards::lookup(lib) else {
                    return 0;
                };
                let x = self
                    .terms_x(seat, lib, &def.modes[mode as usize])
                    .unwrap_or(0);
                let ctx = PlayCtx::new(seat, lib, mode, Some(m), target, x);
                // The printed reductions off both, as the payment reads them.
                let mut pool = cards::pool_cost(&self.state, seat, lib, target);
                let mut blood =
                    cards::blood_cost(&self.state, lib, x) + self.card_surcharge(m, lib, mode, x);
                self.state
                    .printed_cost_off_x(m, lib, mode, x)
                    .apply(&mut pool, &mut blood);
                self.with_potential(&ctx, pool, blood, 0).1
            }
            Choice::UseAbility {
                source, ability, ..
            } => source
                .mode(&self.state, ability)
                .effects
                .iter()
                .map(|e| match e {
                    Effect::PayBlood(n) => *n,
                    Effect::PayBloodPerCounter => match source {
                        cards::AbilitySource::Card(c) => self.state.cards[c.index()].counters,
                        _ => 0,
                    },
                    _ => 0,
                })
                .sum(),
            _ => 0,
        }
    }

    /// A granted action's printed pool and blood costs.
    pub(super) fn granted_cost(&self, a: &ActionCtx) -> (u8, u8) {
        let counters = match a.source {
            Some(cards::AbilitySource::Card(c)) => self.state.cards[c.index()].counters,
            _ => 0,
        };
        self.granted_effects(a)
            .iter()
            .fold((0, 0), |(pool, blood), e| match e {
                Effect::PayPool(n) => (pool + n, blood),
                Effect::PayBlood(n) => (pool, blood + n),
                Effect::PayBloodPerCounter => (pool, blood + counters),
                _ => (pool, blood),
            })
    }

    /// The equipment an equip action takes from `giver`, announced one at
    /// a time with the action (rulebook "Equip": several at once); `Pass`
    /// once at least one is taken.
    pub(crate) fn action_terms_request(
        &self,
        minion: MinionId,
        giver: MinionId,
        picked: &[CardId],
    ) -> DecisionRequest {
        let st = &self.state;
        let with: Vec<u16> = picked.iter().map(|p| st.cards[p.index()].card).collect();
        let mut options = Vec::new();
        if !picked.is_empty() {
            options.push(Choice::Pass);
        }
        for id in st.equipment_on(giver) {
            if !picked.contains(&id) && st.can_hold(minion, st.cards[id.index()].card, &with) {
                options.push(Choice::TakeEquipment { card: id.0 });
            }
        }
        DecisionRequest::new(
            st.minions[minion.index()].owner,
            WindowLabel::ActionTerms,
            options,
        )
    }

    pub(crate) fn action_terms_apply(
        &mut self,
        minion: MinionId,
        giver: MinionId,
        mut picked: Vec<CardId>,
        choice: &Choice,
    ) {
        match choice {
            Choice::TakeEquipment { card } => {
                picked.push(CardId(*card));
                self.flow = Flow::ActionTerms {
                    minion,
                    giver,
                    picked,
                };
            }
            Choice::Pass => {
                self.declare_action(minion, ActionKind::EquipFrom, None, None, None);
                // Each equipment's own bonus for the action to equip with it
                // applies (Unlicensed Taxicab, LSJ 20060222).
                let stealth: u8 = picked
                    .iter()
                    .filter_map(|p| cards::lookup(self.state.cards[p.index()].card))
                    .flat_map(|def| def.modes.iter().take(1))
                    .map(|mode| printed_stealth(mode.effects))
                    .sum();
                let a = self.action.as_mut().expect("action");
                a.base_stealth += stealth;
                a.giver = Some(giver);
                a.taken = picked;
            }
            other => unreachable!("illegal action terms choice {other:?}"),
        }
    }
}
