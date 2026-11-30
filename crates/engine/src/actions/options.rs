//! Minion-phase action offers, free actions, mandatory actions, and
//! `Engine::dues`.

use super::{burned_card, is_hunt, Due};
use crate::cards::{self, Effect, Target, Window};
use crate::decision::{ActionKind, Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::state::{ActionId, CardId};

impl Engine {
    /// The Methuselah of the action under way, else the active one (an
    /// action is the acting minion's controller's: Enkil Cog's in another
    /// Methuselah's phase).
    pub(crate) fn acting_seat(&self) -> SeatId {
        self.action.as_ref().map_or(self.state.active, |a| a.seat)
    }

    /// Rulebook "Minion Phase": the active Methuselah's actions. A vampire
    /// with no blood must hunt, the phase not ending before; an ally takes
    /// no hunt, rescue or diablerie, nor any action the turn it is
    /// recruited (rulebook "Recruit Ally").
    pub(crate) fn minion_phase_options(&self) -> Vec<Choice> {
        self.action_options(self.state.active, None)
    }

    /// The actions `s` may take now: in their minion phase, with any ready
    /// unlocked minion; with `only`, that one alone — Enkil Cog's action in
    /// another Methuselah's phase, which may also be let go (Pass).
    pub(crate) fn action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let options = self.seat_action_options(s, only);
        let Some(m) = only else {
            return options;
        };
        std::iter::once(Choice::Pass)
            .chain(options.into_iter().filter(|o| {
                matches!(*o, Choice::TakeAction { minion, .. } if minion == m)
                    || matches!(*o, Choice::Play { actor: Some(a), .. }
                        | Choice::UseAbility { actor: Some(a), .. } if a == m)
            }))
            .collect()
    }

    /// The ready unlocked vampires of `s` that must hunt before any other
    /// action (rulebook "Minion Phase": no blood; a card's `must_hunt`), an
    /// ally never; with `only`, that one alone.
    fn starving(&self, s: SeatId, only: Option<MinionId>) -> Vec<MinionId> {
        let st = &self.state;
        st.ready_unlocked(s)
            .into_iter()
            .filter(|&m| only.is_none_or(|o| o == m))
            .filter(|m| {
                // Not one that cannot act this turn (Bamba, Third
                // Tradition: Progeny).
                st.must_hunt(*m) && !st.minions[m.index()].recruited
            })
            .collect()
    }

    /// What a minion phase decision withholding its end (`req` offering
    /// no Pass) waits for: the hunts due (rules-qa 17.2), the mandatory
    /// actions (Elen Kamjian's printed one, Lunatic Eruption's on its
    /// bearer), a card taking control of its host (Puppet Master); for
    /// interfaces telling what the phase must do before it ends.
    pub fn dues(&self, req: &DecisionRequest) -> Vec<Due> {
        if req.window != WindowLabel::MinionPhase || req.options.contains(&Choice::Pass) {
            return Vec::new();
        }
        let hunts = |o: &Choice, m: MinionId| {
            self.option_action(req.seat, o)
                .is_some_and(|(a, k, card_hunt)| a == m && (k == ActionKind::Hunt || card_hunt))
        };
        let mut out: Vec<Due> = self
            .starving(req.seat, None)
            .into_iter()
            .chain(self.hunts_first(req.seat))
            .filter(|&m| req.options.iter().any(|o| hunts(o, m)))
            .map(Due::Hunt)
            .collect();
        out.extend(
            self.bleeds_due(req.seat, &req.options)
                .into_iter()
                .map(Due::Bleed),
        );
        for o in self.mandatory_split(req.seat, &req.options).0 {
            let v = match o {
                Choice::UseAbility {
                    source: cards::AbilitySource::Vampire(v),
                    ..
                } => Some(v),
                // A card on the minion (Lunatic Eruption).
                Choice::UseAbility {
                    source: cards::AbilitySource::Card(c),
                    ..
                } => self.state.cards[c.index()].bearer(),
                // An action of a type (Phillipe Rigaud's diablerie).
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::Play { actor, .. } => actor,
                _ => None,
            };
            if let Some(v) = v.filter(|v| !out.contains(&Due::Action(*v))) {
                out.push(Due::Action(v));
            }
        }
        // Massassi's Honor: the handed-off action.
        if let Some(h) = self.handoff_due(req.seat).filter(|h| {
            req.options
                .iter()
                .any(|o| self.is_handed_off(req.seat, h, o))
        }) {
            if !out.contains(&Due::Action(h.minion)) {
                out.push(Due::Action(h.minion));
            }
        }
        for c in req.options.iter().filter_map(|o| self.takes_control(o)) {
            if !out.contains(&Due::TakeControl(c)) {
                out.push(Due::TakeControl(c));
            }
        }
        out
    }

    /// The card `o` uses to take control of its host, if it must (Puppet
    /// Master): due this minion phase.
    fn takes_control(&self, o: &Choice) -> Option<CardId> {
        match *o {
            Choice::UseAbility {
                source: cards::AbilitySource::Card(c),
                ability,
                ..
            } => cards::AbilitySource::Card(c)
                .mode(&self.state, ability)
                .effects
                .contains(&Effect::DueThisMinionPhase)
                .then_some(c),
            _ => None,
        }
    }

    /// `s`'s actions, a handed-off action due the only ones (Massassi's
    /// Honor): its minion's, matching it.
    fn seat_action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let options = self.hunt_first(s, self.free_action_options(s, only));
        let Some(h) = self.handoff_due(s) else {
            return options;
        };
        let forced: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| self.is_handed_off(s, &h, o))
            .collect();
        if forced.is_empty() {
            options
        } else {
            forced
        }
    }

    /// `s`'s minions that must hunt as their first action this minion
    /// phase (Triole's Revenge), not yet hunted.
    fn hunts_first(&self, s: SeatId) -> Vec<MinionId> {
        let st = &self.state;
        st.minions_of(s)
            .filter(|&m| {
                !st.minions[m.index()].hunted && st.hosts(m, cards::Modifier::HostHuntsFirst)
            })
            .collect()
    }

    /// Triole's Revenge: its vampire's other actions masked before its hunt,
    /// none at all with no hunt to take; with one, the phase not ending
    /// (TOM 19951214: other minions act freely).
    fn hunt_first(&self, s: SeatId, mut options: Vec<Choice>) -> Vec<Choice> {
        for m in self.hunts_first(s) {
            let hunts = |o: &Choice| {
                self.option_action(s, o)
                    .is_some_and(|(a, k, card_hunt)| a == m && is_hunt(k, card_hunt))
            };
            let by_m = |o: &Choice| {
                matches!(*o, Choice::TakeAction { minion, .. } if minion == m)
                    || matches!(*o, Choice::Play { actor: Some(a), .. }
                        | Choice::UseAbility { actor: Some(a), .. } if a == m)
            };
            let hunt_offered = options.iter().any(hunts);
            options.retain(|o| !by_m(o) || hunts(o));
            if hunt_offered {
                options.retain(|o| *o != Choice::Pass);
            }
        }
        options
    }

    /// The handed-off action `s` owes, not yet declared, its card in play.
    pub(crate) fn handoff_due(&self, s: SeatId) -> Option<crate::state::HandOff> {
        let st = &self.state;
        st.handed_off.0.iter().copied().find(|h| {
            !h.begun
                && st.minions[h.minion.index()].owner == s
                && st.cards[h.card.index()].present()
        })
    }

    /// Does `o` declare the handed-off action `h`: its minion, kind and
    /// target, the stored copy of its action card or its granting ability?
    pub(crate) fn is_handed_off(&self, s: SeatId, h: &crate::state::HandOff, o: &Choice) -> bool {
        match *o {
            Choice::TakeAction {
                minion,
                action,
                target,
            } => {
                minion == h.minion
                    && h.action_card.is_none()
                    && h.ability.is_none()
                    && action == h.kind
                    && target == h.torpor_target
            }
            Choice::Play {
                card,
                actor: Some(m),
                target,
                ..
            } => {
                m == h.minion
                    && target == h.target
                    && h.action_card.is_some_and(|ac| {
                        self.virtual_hand(s)
                            .get(card as usize)
                            .is_some_and(|&(c, loc)| c == ac && loc == Some(h.card))
                    })
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                target,
            } => m == h.minion && h.ability == Some((source, ability)) && target == h.target,
            _ => false,
        }
    }

    /// Massassi's Honor: a hand-off whose card left play is gone; one its
    /// minion cannot take as its controller's minion phase asks burns.
    pub(crate) fn settle_handed_off(&mut self) {
        if self.state.handed_off.0.is_empty() {
            return;
        }
        let st = &self.state;
        let live: Vec<crate::state::HandOff> = st
            .handed_off
            .0
            .iter()
            .copied()
            .filter(|h| st.cards[h.card.index()].present())
            .collect();
        self.state.handed_off.0 = live;
        if !matches!(self.flow, Flow::MinionPhase)
            || self.action.is_some()
            || !self.interrupts.is_empty()
        {
            return;
        }
        let s = self.state.active;
        let Some(h) = self.handoff_due(s) else {
            return;
        };
        let v = &self.state.minions[h.minion.index()];
        let possible = v.ready()
            && !v.locked
            && self
                .free_action_options(s, None)
                .iter()
                .any(|o| self.is_handed_off(s, &h, o));
        if !possible {
            self.state.handed_off.0.retain(|x| x.card != h.card);
            self.burn_card_in_play(h.card);
        }
    }

    /// The vampires in torpor `m`, bearing Undying Thirst, could diablerize
    /// now (as `free_action_options` offers them); none for one barred from
    /// diablerie (LSJ 20050324-2).
    fn thirst_victims(&self, s: SeatId, m: MinionId) -> Vec<MinionId> {
        let st = &self.state;
        if !st.bears(m, cards::Modifier::OnlyDiablerieWhileAble)
            || !st.minions[m.index()].is_vampire()
            || st.cannot_diablerize(m)
        {
            return Vec::new();
        }
        st.in_torpor()
            .into_iter()
            .filter(|&t| {
                t != m
                    && st.minions[t.index()].hostage == 0
                    && self.may_direct(s, m, Target::Minion(t))
            })
            .collect()
    }

    // A path here withholding Pass says why in `dues`.
    fn free_action_options(&self, s: SeatId, only: Option<MinionId>) -> Vec<Choice> {
        let st = &self.state;
        let starving = self.starving(s, only);
        // A vampire that does not hunt as normal must take the hunt it can
        // (Week of Nightmares), else takes no action (rules-qa 28.8); so
        // does one a card forbade the hunt (Change of Target, LSJ 19980112).
        let (unusual, starving): (Vec<MinionId>, Vec<MinionId>) =
            starving.into_iter().partition(|&m| {
                st.cannot_hunt(m)
                    || st.minions[m.index()]
                        .acted
                        .contains(&ActionId::Rulebook(ActionKind::Hunt, None))
            });
        let special: Vec<Choice> = self
            .ability_options(s, Window::ActionDeclare)
            .into_iter()
            .filter(|o| match *o {
                Choice::UseAbility {
                    source,
                    ability,
                    actor: Some(m),
                    ..
                } => {
                    // Or any vampire that must hunt (Restricted Vitae's
                    // special hunt).
                    (unusual.contains(&m) || starving.contains(&m))
                        && source
                            .mode(st, ability)
                            .effects
                            .contains(&Effect::HuntAction)
                }
                _ => false,
            })
            .collect();
        // A hunt action card is a hunt too, for any vampire that must hunt
        // (Psychophagia; owner, 2026-09-26: rules-qa 32.13).
        let hunt_cards: Vec<Choice> = self
            .play_options(s, &[Window::ActionDeclare], None)
            .into_iter()
            .filter(|o| match *o {
                Choice::Play {
                    card,
                    mode,
                    actor: Some(m),
                    ..
                } => {
                    (unusual.contains(&m) || starving.contains(&m))
                        && cards::lookup(self.virtual_hand(s)[card as usize].0).is_some_and(|d| {
                            d.modes[mode as usize].effects.contains(&Effect::HuntAction)
                        })
                }
                _ => false,
            })
            .collect();
        let special: Vec<Choice> = special.into_iter().chain(hunt_cards).collect();
        let frozen: Vec<MinionId> = unusual
            .iter()
            .copied()
            .filter(|&m| {
                !special.iter().any(|o| {
                    matches!(*o, Choice::UseAbility { actor: Some(a), .. }
                        | Choice::Play { actor: Some(a), .. } if a == m)
                })
            })
            .collect();
        if !starving.is_empty() || !special.is_empty() {
            // The forced hunt, after any untimed ability first (The Coven's
            // blood spares it; owner, 2026-09-06), beside any other
            // mandatory action in the player's order (rules-qa 17.2); under
            // Undying Thirst, a diablerie instead (LSJ 20081213-2).
            let thirst: Vec<Choice> = starving
                .iter()
                .flat_map(|&minion| {
                    self.thirst_victims(s, minion)
                        .into_iter()
                        .map(move |t| Choice::TakeAction {
                            minion,
                            action: ActionKind::Diablerie,
                            target: Some(t),
                        })
                })
                .collect();
            let mut options: Vec<Choice> = starving
                .into_iter()
                .map(|minion| Choice::TakeAction {
                    minion,
                    action: ActionKind::Hunt,
                    target: None,
                })
                .collect();
            options.extend(thirst);
            options.extend(special);
            let (forced, _) =
                self.mandatory_split(s, &self.ability_options(s, Window::ActionDeclare));
            options.extend(forced);
            // Phillipe Rigaud's diablerie: an action of a type, not an
            // ability.
            if only.is_none() && st.printed_in_play(cards::Stat::MustDiablerizeOlder) {
                for m in st.ready_unlocked(s).into_iter().filter(|&m| {
                    st.printed_mod(m, cards::Stat::MustDiablerizeOlder, Default::default()) > 0
                }) {
                    let own = self.free_action_options(s, Some(m));
                    options.extend(self.diableries_due(s, m, &own));
                }
            }
            // Spirit Marionette [OBE]'s bleed, mandatory too: in the
            // player's order (owner, rules-qa 124.218).
            for m in st
                .forced_bleeds
                .0
                .iter()
                .filter(|&&(_, by)| by == s)
                .map(|&(m, _)| m)
            {
                if only.is_some() || unusual.contains(&m) || st.must_hunt(m) {
                    continue;
                }
                options.extend(
                    self.free_action_options(s, Some(m))
                        .into_iter()
                        .filter(|o| self.forced_bleed_option(s, o)),
                );
            }
            options.extend(self.any_impulse_options(s));
            return options;
        }
        let mut options = vec![Choice::Pass];
        let torpid = st.in_torpor();
        // A rulebook action a card forbade repeating this turn (Change of
        // Target).
        let forbidden = |minion: MinionId, kind: ActionKind, target: Option<MinionId>| {
            st.minions[minion.index()]
                .acted
                .contains(&ActionId::Rulebook(kind, target))
        };
        for id in st.minions_of(s) {
            let m = &st.minions[id.index()];
            if m.locked
                || m.recruited
                || m.incapacitated
                || !st.tether_holds(id)
                || only.is_some_and(|o| o != id)
            {
                continue;
            }
            if m.in_torpor {
                // Leave torpor: its blood cost must be payable; a hostage
                // cannot be moved to the ready region (Carver's Meat
                // Packing and Storage).
                if m.blood >= st.leave_torpor_cost(id)
                    && m.hostage == 0
                    && !st.hosts(id, cards::Modifier::HostNoLeaveTorporAction)
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::LeaveTorpor,
                        target: None,
                    });
                }
                continue;
            }
            if st.may_bleed_now(id) && !st.bleed_barred(id, st.prey(s)) {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::Bleed,
                    target: None,
                });
            }
            let vampire = !m.is_ally();
            // Become Anarch: its cost payable as it is announced.
            if vampire
                && st.may_become_anarch(id)
                && m.blood >= st.become_anarch_cost(id)
                && !forbidden(id, ActionKind::BecomeAnarch, None)
            {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::BecomeAnarch,
                    target: None,
                });
            }
            // Rulebook "Red List": once each turn, at a minion its
            // Methuselah marked, 1 blood payable.
            if vampire
                && m.blood >= 1
                && !m
                    .acted
                    .iter()
                    .any(|a| matches!(a, ActionId::Rulebook(ActionKind::RedListHunt, _)))
            {
                for &(_, t) in st.red_list_marks.iter().filter(|(by, _)| *by == s) {
                    if st.minions[t.index()].ready()
                        && st.is_red_list(t)
                        && st.minions[t.index()].owner != s
                        && st.may_rush(id, t)
                    {
                        options.push(Choice::TakeAction {
                            minion: id,
                            action: ActionKind::RedListHunt,
                            target: Some(t),
                        });
                    }
                }
            }
            // "Ravnos … do not hunt as normal" (Week of Nightmares).
            if vampire && !st.cannot_hunt(id) {
                options.push(Choice::TakeAction {
                    minion: id,
                    action: ActionKind::Hunt,
                    target: None,
                });
            }
            // Equip from another minion the Methuselah controls, ready or
            // in torpor (rules-qa 9.2), with something this one could hold.
            for g in st.minions_of(s).filter(|&g| g != id) {
                if st
                    .equipment_on(g)
                    .iter()
                    .any(|&e| st.can_hold(id, st.cards[e.index()].card, &[]) && !st.pinned(e))
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::EquipFrom,
                        target: Some(g),
                    });
                }
            }
            // An incapacitated imbued, any Methuselah's, burned (rulebook
            // "Appendix: Imbued Rules" 5).
            for t in (0..st.minions.len()).map(|i| MinionId(i as u32)) {
                let v = &st.minions[t.index()];
                if v.present() && v.incapacitated && self.may_direct(s, id, Target::Minion(t)) {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::BurnImbued,
                        target: Some(t),
                    });
                }
            }
            // Hostages can be neither rescued nor diablerized.
            for &t in torpid
                .iter()
                .filter(|&&t| vampire && st.minions[t.index()].hostage == 0)
            {
                // Rescue: its cost as announced (rules-qa 48.8), payable by
                // acting, rescued, or split.
                let cost = self.rescue_cost_now(id, t);
                if m.blood + st.minions[t.index()].blood >= cost
                    && self.may_direct(s, id, Target::Minion(t))
                {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::Rescue,
                        target: Some(t),
                    });
                }
                if self.may_direct(s, id, Target::Minion(t)) && !st.cannot_diablerize(id) {
                    options.push(Choice::TakeAction {
                        minion: id,
                        action: ActionKind::Diablerie,
                        target: Some(t),
                    });
                }
            }
        }
        // Card actions from hand (employ …), declared by a ready unlocked
        // minion; NRA by card name per minion per turn (rules-qa 1.4).
        let mut declared = self.play_options(
            s,
            &[
                Window::ActionDeclare,
                Window::ActionDeclarePolitical,
                Window::ActionDeclareEquip,
                Window::ActionDeclarePower,
                Window::ActionDeclareRecruit,
                Window::ActionDeclareEmploy,
            ],
            None,
        );
        // Actions granted by cards in play (Anarch Revolt's referendum, "burn
        // this card as a Ⓓ action").
        declared.extend(self.ability_options(s, Window::ActionDeclare));
        declared.extend(self.ability_options(s, Window::ActionDeclarePolitical));
        declared.retain(|o| {
            let actor = match *o {
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| st.minions[a.index()].recruited || !st.tether_holds(a))
        });
        options.retain(|o| match *o {
            Choice::TakeAction {
                minion,
                action,
                target,
            } => !forbidden(minion, action, target),
            _ => true,
        });
        options.extend(declared);
        options.extend(self.any_impulse_options(s));
        // "During your next minion phase, burn this card to … take control"
        // (Puppet Master [DOM]): at any point of it (LSJ 20001201), but the
        // phase cannot end before.
        let due = options.iter().any(|o| self.takes_control(o).is_some());
        if due {
            options.retain(|o| *o != Choice::Pass);
        }
        options.retain(|o| {
            let actor = match *o {
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| frozen.contains(&a))
        });
        // "Cannot perform directed actions" (The Guardian, Shadowed Eyes).
        let barred: Vec<MinionId> = st
            .minions_of(s)
            .filter(|&m| {
                st.no_directed_actions(m)
                    // A slave with no ready vampire of its master clan
                    // (rulebook "Slave"), a crypt card or a created one.
                    || st.slave_clan(m).is_some_and(|clan| {
                        !st.minions_of(s).any(|o| {
                            let w = &st.minions[o.index()];
                            w.is_vampire() && w.ready() && w.clan() == Some(clan)
                        })
                    })
            })
            .collect();
        if !barred.is_empty() {
            options.retain(|o| {
                !self
                    .directed_actor(s, o)
                    .is_some_and(|m| barred.contains(&m))
            });
        }
        // "Cannot take undirected actions other than hunting" (Pariah): a
        // card's hunt is a hunt (ANK 20180202).
        options.retain(|o| {
            !self
                .option_action(s, o)
                .is_some_and(|(m, kind, card_hunt)| {
                    kind != ActionKind::Hunt
                        && !card_hunt
                        && st.printed_mod(
                            m,
                            cards::Stat::NoUndirectedButHunt,
                            crate::state::PrintedCtx::default(),
                        ) > 0
                        && self.directed_actor(s, o).is_none()
                })
        });
        // Reality [chi]: only an action burning that card, each copy's.
        options.retain(|o| {
            let Some((m, _, _)) = self.option_action(s, o) else {
                return true;
            };
            st.borne(m)
                .filter(|l| l.modifier == cards::Modifier::OnlyActionsBurningThis)
                .all(|l| {
                    matches!(*o, Choice::UseAbility { source: cards::AbilitySource::Card(c), .. } if c == l.source)
                })
        });
        // "Cannot act" (Ponticulus), "cannot perform non-hunt actions"
        // (Nosferatu Bestial).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                st.only_actions(m).is_some_and(|only| !only.contains(&kind))
                    || kind != ActionKind::Diablerie && !self.thirst_victims(s, m).is_empty()
            })
        });
        // "Cannot perform an action if any minion has already performed an
        // action (successful or not) this turn" (Gharston Roland).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, _, _)| {
                st.printed_mod(
                    m,
                    cards::Stat::NoActionAfterAnother,
                    crate::state::PrintedCtx::default(),
                ) > 0
                    && st.minions.iter().any(|v| v.attempted_this_turn)
            })
        });
        // "Cannot rescue other vampires from torpor" (Boss Callihan), by a
        // card too (owner, rules-qa 124.204).
        let card_rescue = |o: &Choice| match *o {
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                target: Target::Minion(t),
            } if t != m => self
                .virtual_hand(s)
                .get(card as usize)
                .and_then(|&(lib, _)| cards::lookup(lib))
                .is_some_and(|d| {
                    d.modes[mode as usize]
                        .effects
                        .contains(&Effect::RescueAction)
                }),
            _ => false,
        };
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                (kind == ActionKind::Rescue || card_rescue(o))
                    && st.printed_mod(
                        m,
                        cards::Stat::CannotRescue,
                        crate::state::PrintedCtx::default(),
                    ) > 0
            })
        });
        // "Cannot perform political actions" (Bela).
        options.retain(|o| {
            !self.option_action(s, o).is_some_and(|(m, kind, _)| {
                kind == ActionKind::Political && st.cannot_act_politically(m)
            })
        });
        // "Directed actions cost her +1 blood" (Daria; Marcellus's
        // political surcharge): payable with the action's own blood as it
        // is announced (rules-qa 42.1).
        options.retain(|o| {
            let Some((m, kind, card_hunt)) = self.option_action(s, o) else {
                return true;
            };
            let ctx = crate::state::PrintedCtx {
                kind: Some(kind),
                card_hunt,
                directed: Some(self.directed_actor(s, o).is_some()),
                enters_combat: self.option_enters_combat(s, o),
                own_printed: matches!(*o, Choice::UseAbility {
                    source: cards::AbilitySource::Vampire(v), ..
                } if v == m),
                burned_card: self.option_burned_card(s, o),
                ..Default::default()
            };
            // Hazimel's: burned as it is announced.
            let announce = match ctx.directed {
                Some(true) => {
                    let (target, through) = self.option_toll_target(o);
                    let bleed_at = (kind == ActionKind::Bleed).then(|| match target {
                        Target::Seat(t) => t,
                        _ => st.prey(s),
                    });
                    self.announce_toll(m, target, through, bleed_at)
                }
                _ => 0,
            };
            let toll = self.action_toll(m, ctx) + announce;
            // A granted action's printed blood too, with no toll (Jayakumar).
            let granted = matches!(o, Choice::UseAbility { .. });
            // Condemnation: Betrayed: an ally cannot pay blood.
            let blood_only = kind == ActionKind::Bleed
                && st.minions[m.index()].is_ally()
                && st
                    .borne(m)
                    .any(|l| matches!(l.modifier, cards::Modifier::HostBleedTollBloodOnly(_)));
            !blood_only
                && (toll == 0 && !granted
                    || st.minions[m.index()].blood >= toll + self.announced_blood(s, m, o))
        });
        self.mandatory_actions(s, options)
    }

    /// The card in play action `o` burns (`burned_card`).
    fn option_burned_card(&self, seat: SeatId, o: &Choice) -> Option<CardId> {
        match *o {
            Choice::Play {
                card, mode, target, ..
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                burned_card(
                    cards::lookup(lib)?.modes[mode as usize].effects,
                    target,
                    None,
                )
            }
            Choice::UseAbility {
                source,
                ability,
                target,
                ..
            } => burned_card(
                source.mode(&self.state, ability).effects,
                target,
                Some(source),
            ),
            _ => None,
        }
    }

    /// Does action `o` enter combat, free of a card's toll (Enrage [PRE])?
    fn option_enters_combat(&self, seat: SeatId, o: &Choice) -> bool {
        let effects = match *o {
            Choice::Play { card, mode, .. } => self
                .virtual_hand(seat)
                .get(card as usize)
                .and_then(|c| cards::lookup(c.0))
                .map_or(&[][..], |d| d.modes[mode as usize].effects),
            Choice::UseAbility {
                source, ability, ..
            } => source.mode(&self.state, ability).effects,
            Choice::TakeAction {
                action: ActionKind::RedListHunt,
                ..
            } => return true,
            _ => &[],
        };
        effects.contains(&Effect::EnterCombatWithTarget)
    }

    /// The minion `o` has perform an action, the action's kind and whether
    /// a card makes it a hunt, if it is one: a rulebook action, an action
    /// card, a granted action.
    fn option_action(&self, seat: SeatId, o: &Choice) -> Option<(MinionId, ActionKind, bool)> {
        let declared = |effects: &[Effect]| {
            let kind = effects.iter().find_map(|e| match e {
                Effect::DeclareAction(k) => Some(*k),
                _ => None,
            })?;
            Some((kind, effects.contains(&Effect::HuntAction)))
        };
        match *o {
            Choice::TakeAction { minion, action, .. } => Some((minion, action, false)),
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                ..
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                let (kind, hunt) = declared(cards::lookup(lib)?.modes[mode as usize].effects)?;
                Some((m, kind, hunt))
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                ..
            } => {
                let (kind, hunt) = declared(source.mode(&self.state, ability).effects)?;
                Some((m, kind, hunt))
            }
            _ => None,
        }
    }

    /// The minion `o` has perform a directed action, if it does: a bleed, or
    /// an action at another Methuselah or what they control (rules-qa 17.2,
    /// 17.4); a political action is undirected.
    fn directed_actor(&self, seat: SeatId, o: &Choice) -> Option<MinionId> {
        let st = &self.state;
        let at_other = |t: Target| match t {
            Target::Minion(m) => st.minions[m.index()].owner != seat,
            Target::Card(c) => st.card_controller(c) != seat,
            Target::Seat(s) => s != seat,
            Target::None | Target::Uncontrolled(_) => false,
        };
        let declared = |effects: &[Effect]| {
            effects.iter().find_map(|e| match e {
                Effect::DeclareAction(k) => Some(*k),
                _ => None,
            })
        };
        match *o {
            Choice::TakeAction {
                minion,
                action: ActionKind::Bleed,
                ..
            } => Some(minion),
            Choice::TakeAction {
                minion,
                action:
                    ActionKind::Rescue
                    | ActionKind::Diablerie
                    | ActionKind::RedListHunt
                    | ActionKind::BurnImbued,
                target: Some(t),
            } => (st.minions[t.index()].owner != seat).then_some(minion),
            Choice::Play {
                card,
                mode,
                actor: Some(m),
                target,
            } => {
                let lib = self.virtual_hand(seat).get(card as usize)?.0;
                let kind = declared(cards::lookup(lib)?.modes[mode as usize].effects)?;
                (kind == ActionKind::Bleed || kind != ActionKind::Political && at_other(target))
                    .then_some(m)
            }
            Choice::UseAbility {
                source,
                ability,
                actor: Some(m),
                target,
            } => {
                let kind = declared(source.mode(st, ability).effects)?;
                let directed = match (kind, source) {
                    (ActionKind::Bleed, _) => true,
                    (ActionKind::Political, _) => false,
                    (
                        ActionKind::BurnCard | ActionKind::StealCard,
                        cards::AbilitySource::Card(c),
                    ) => st.card_controller(c) != seat,
                    _ => at_other(target),
                };
                directed.then_some(m)
            }
            _ => None,
        }
    }

    /// Mandatory printed actions (spec §3.9, Elen Kamjian): while one is
    /// due, the only action on offer, the phase not ending; a vampire that
    /// cannot take it is stuck.
    fn mandatory_actions(&self, s: SeatId, mut options: Vec<Choice>) -> Vec<Choice> {
        let (mut forced, stuck) = self.mandatory_split(s, &options);
        if !forced.is_empty() {
            forced.extend(self.any_impulse_options(s));
            return forced;
        }
        // Spirit Marionette [OBE]: its bleed of the prey before any other
        // action (LSJ 20011216-2), a bleed card too (LSJ 20021121-2).
        let marionette: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| self.forced_bleed_option(s, o))
            .collect();
        if !marionette.is_empty() {
            let mut forced = marionette;
            forced.extend(self.any_impulse_options(s));
            return forced;
        }
        // Chain of Command's vampires must bleed: the phase waits on them.
        if !self.bleeds_due(s, &options).is_empty() {
            options.retain(|o| *o != Choice::Pass);
        }
        options.retain(|o| {
            let actor = match *o {
                Choice::TakeAction { minion, .. } => Some(minion),
                Choice::UseAbility { actor, .. } | Choice::Play { actor, .. } => actor,
                _ => None,
            };
            !actor.is_some_and(|a| stuck.contains(&a))
        });
        options
    }

    /// Is `o` a bleed of `s`'s prey by a minion that must bleed it (Spirit
    /// Marionette [OBE]), not one that must hunt?
    fn forced_bleed_option(&self, s: SeatId, o: &Choice) -> bool {
        let st = &self.state;
        let Some((m, kind, _)) = self.option_action(s, o) else {
            return false;
        };
        let prey = st.prey(s);
        // The Portrait's: its cardless bleed only (LSJ 20020221).
        let cardless = st.cardless_bleeds.0.iter().any(|e| e.0 == m);
        kind == ActionKind::Bleed
            && (!cardless
                || matches!(
                    *o,
                    Choice::TakeAction {
                        action: ActionKind::Bleed,
                        target: None,
                        ..
                    }
                ))
            && st.forced_bleeds.0.contains(&(m, s))
            && st.minions[m.index()].owner == s
            && !st.must_hunt(m)
            && !matches!(
                *o,
                Choice::TakeAction {
                    target: Some(_),
                    ..
                }
            )
            && !matches!(*o, Choice::Play { target: Target::Seat(t), .. }
                | Choice::UseAbility { target: Target::Seat(t), .. } if t != prey)
    }

    /// Chain of Command's vampires of `s` that must still bleed, a bleed
    /// among `options`.
    fn bleeds_due(&self, s: SeatId, options: &[Choice]) -> Vec<MinionId> {
        let forced = self
            .state
            .forced_bleeds
            .0
            .iter()
            .filter(|&&(_, by)| by == s)
            .map(|&(m, _)| m);
        self.state
            .commands
            .iter()
            .filter(|c| c.seat == s && !c.done)
            .flat_map(|c| c.members.iter().copied())
            .chain(forced)
            .filter(|&m| {
                options.iter().any(|o| {
                    matches!(*o, Choice::TakeAction { minion, action: ActionKind::Bleed, .. } if minion == m)
                })
            })
            .collect()
    }

    /// `s`'s uncontrolled vampires Chain of Command may put in play for
    /// `than`: younger, no unique one already in play.
    pub(crate) fn commandable(&self, s: SeatId, than: MinionId) -> Vec<u8> {
        let st = &self.state;
        let Some(cap) = st.capacity_of(than) else {
            return Vec::new();
        };
        let in_play = |name: &str| st.minions.iter().any(|v| v.in_play && v.name() == name);
        st.seats[s.index()]
            .uncontrolled
            .iter()
            .enumerate()
            .filter(|(_, u)| {
                let c = &crate::crypt::CRYPT[u.card as usize];
                c.capacity < cap && !(c.unique && in_play(c.name))
            })
            .map(|(i, _)| i as u8)
            .collect()
    }

    /// Before any decision, between actions: a command whose vampire bled
    /// successfully, or none of whose can bleed any more, ends — its
    /// vampires in play to the bottom of their crypt (LSJ 20040518-2).
    pub(crate) fn settle_commands(&mut self) {
        if self.action.is_some() || !self.interrupts.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.state.commands.len() {
            let st = &self.state;
            let c = &st.commands[i];
            let present: Vec<MinionId> = c
                .members
                .iter()
                .copied()
                .filter(|m| st.minions[m.index()].in_play)
                .collect();
            let can = st.active == c.seat
                && present.iter().any(|&m| {
                    let v = &st.minions[m.index()];
                    v.ready() && !v.locked && st.may_bleed_now(m) && !st.no_directed_actions(m)
                });
            if c.done || !can {
                self.state.commands.remove(i);
                for m in present {
                    self.minion_to_crypt_bottom(m);
                }
            } else {
                i += 1;
            }
        }
    }

    /// The mandatory actions among `options`, printed on a minion or on a
    /// card on it, and the minions stuck under one they cannot take (two
    /// copies of one card forcing theirs included). A vampire with no
    /// blood must hunt instead ("unless she must hunt", Elen Kamjian).
    fn mandatory_split(&self, s: SeatId, options: &[Choice]) -> (Vec<Choice>, Vec<MinionId>) {
        let st = &self.state;
        let mut forced = Vec::new();
        let mut stuck = Vec::new();
        for m in st.ready_unlocked(s) {
            let v = &st.minions[m.index()];
            if v.is_vampire() && v.blood == 0 {
                continue;
            }
            // A vampire's printed text, or an ally's card (Cry Wolf); the
            // cards on it (Lunatic Eruption).
            let own = match cards::vampire_of(v) {
                Some(_) => Some(cards::AbilitySource::Vampire(m)),
                None => st
                    .cards
                    .iter()
                    .position(|c| c.in_play && c.body == Some(m))
                    .map(|k| cards::AbilitySource::Card(CardId(k as u32))),
            };
            let on = (0..st.cards.len()).filter_map(|k| {
                let c = &st.cards[k];
                (c.present() && !c.effect_only && c.host == Some(m))
                    .then_some(cards::AbilitySource::Card(CardId(k as u32)))
            });
            let mut due: Vec<(cards::AbilitySource, u8)> = Vec::new();
            for source in own.into_iter().chain(on) {
                for (ai, ability) in source.abilities(st).iter().enumerate() {
                    let ai = ai as u8;
                    if ability.effects.contains(&Effect::MandatoryAction)
                        && !v.acted.iter().any(|a| a.same(source.action_id(st, ai)))
                        && ability.requires.iter().all(|&r| {
                            cards::holds(r, st, s, Some(m), None, None, None, None, false)
                        })
                    {
                        due.push((source, ai));
                    }
                }
            }
            // Two copies of one card forcing it: stuck (LSJ 20041103;
            // advanced rules §3.9.3).
            let name = |src: cards::AbilitySource| match src {
                cards::AbilitySource::Card(id) => Some(st.cards[id.index()].card),
                cards::AbilitySource::Vampire(_) => None,
            };
            let twice = due.iter().enumerate().any(|(i, &(a, _))| {
                name(a).is_some()
                    && due[i + 1..]
                        .iter()
                        .any(|&(b, _)| b != a && name(b) == name(a))
            });
            if twice {
                stuck.push(m);
                continue;
            }
            for (source, ai) in due {
                let offered: Vec<Choice> = options
                    .iter()
                    .copied()
                    .filter(|o| {
                        matches!(o, Choice::UseAbility {
                            source: src,
                            ability,
                            ..
                        } if *src == source && *ability == ai)
                    })
                    .collect();
                if offered.is_empty() {
                    stuck.push(m);
                }
                forced.extend(offered);
            }
            forced.extend(self.diableries_due(s, m, options));
        }
        (forced, stuck)
    }

    /// Phillipe Rigaud's diablerie actions among `options`, any of them
    /// (a type required: advanced rules §3.9.1), while one at an older
    /// torpid vampire is offered; none, he is free (LSJ 20050514).
    fn diableries_due(&self, s: SeatId, m: MinionId, options: &[Choice]) -> Vec<Choice> {
        let st = &self.state;
        if st.printed_mod(m, cards::Stat::MustDiablerizeOlder, Default::default()) <= 0
            || st.must_hunt(m)
        {
            return Vec::new();
        }
        let diableries: Vec<Choice> = options
            .iter()
            .copied()
            .filter(|o| {
                matches!(self.option_action(s, o), Some((a, ActionKind::Diablerie, _)) if a == m)
            })
            .collect();
        let at_older = diableries.iter().any(|o| match *o {
            Choice::TakeAction {
                target: Some(t), ..
            }
            | Choice::Play {
                target: Target::Minion(t),
                ..
            }
            | Choice::UseAbility {
                target: Target::Minion(t),
                ..
            } => st.younger_by(m, t, s),
            _ => false,
        });
        if at_older {
            diableries
        } else {
            Vec::new()
        }
    }
}
