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
    /// Sequencing order during an action: the acting Methuselah, then the
    /// target of a directed action, or the prey then the predator of an
    /// undirected one, then the rest clockwise (rulebook "Sequencing").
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

    /// Seats entitled to attempt a block: `normal_blockers`, and those of
    /// a vampire blocking anyone (Anneke), for her only.
    fn eligible_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        let mut v = self.normal_blockers(a);
        // Madness Network: any unlocked Malkavian at its burn.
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
        // Lord of Serenity [for]: every other Methuselah's vampires.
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

    /// Vampires may block this action ignoring the prey, predator and
    /// target restrictions (Lord of Serenity [for]).
    fn vampires_block_anywhere(&self) -> bool {
        self.state.layers.iter().any(|l| {
            l.scope == Scope::Action && l.modifier == cards::Modifier::VampiresBlockAnywhere
        })
    }

    /// The seats the rulebook lets block ("Who May Attempt to Block"): the
    /// target of a directed action; prey and predator of an undirected one.
    fn normal_blockers(&self, a: &ActionCtx) -> Vec<SeatId> {
        match self.directed_target(a) {
            // Every Methuselah it is directed at, clockwise from the acting
            // one (Vaticination: all of them, rules-qa 80.35).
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

    /// Does `m` print "may attempt to block … ignoring the normal prey,
    /// predator or target restrictions" (Anneke)?
    fn blocks_anyone(&self, a: &ActionCtx, m: MinionId) -> bool {
        let ctx = a.printed_ctx(&self.state, Some(a.acting));
        self.state
            .printed_mod(m, cards::Stat::BlocksAnyVampire, ctx)
            > 0
    }

    /// The Methuselah a directed action is directed at, if any.
    fn directed_target(&self, a: &ActionCtx) -> Option<SeatId> {
        a.directed_seat(&self.state)
    }

    /// Minions of `seat` that may attempt to block: ready and unlocked, or
    /// woken for this action.
    fn block_candidates(&self, a: &ActionCtx, seat: SeatId) -> Vec<MinionId> {
        self.block_candidates_locked(a, seat, false)
            .into_iter()
            .filter(|&m| self.may_block_from(a, seat, m))
            .collect()
    }

    /// `m` of an eligible `seat` may block by the who-may-block rule, or
    /// blocks anyone (Anneke), her other restrictions standing (RTR
    /// 20020501).
    fn may_block_from(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> bool {
        self.normal_blockers(a).contains(&seat)
            || self.state.minions[a.acting.index()].is_vampire() && self.blocks_anyone(a, m)
            || self.vampires_block_anywhere() && self.state.minions[m.index()].is_vampire()
            || self
                .burn_blocking_clan(a)
                .is_some_and(|c| self.state.minions[m.index()].clan() == Some(c))
    }

    /// The clan any unlocked vampire of which may attempt to block `a`, the
    /// action burning the card naming it (Madness Network; LSJ 20041022-2:
    /// woken too).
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

    /// Could a Methuselah other than the acting one strip the stealth to 0
    /// (Night Terrors), as `seat` sees it? Another's hand is hidden from
    /// `seat`: any card held counts (DESIGN §4.3).
    fn stealth_strippable(&self, a: &ActionCtx, seat: SeatId) -> bool {
        // Night Terrors' strip to 0, a reaction's -n during the action
        // (Scobax [str], Ignis Fatuus [chi]).
        let strips_stealth = |m: &cards::ModeDef| {
            m.effects.contains(&Effect::ReduceStealthToZero)
                || m.windows.contains(&Window::ReactionDuringAction)
                    && m.effects.iter().any(|e| {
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
        let playable = |s: SeatId, card: u16| {
            cards::lookup(card).is_some_and(|def| {
                def.modes.iter().enumerate().any(|(mi, mode)| {
                    strips_stealth(mode)
                        && st.minions_of(s).any(|r| {
                            let v = &st.minions[r.index()];
                            let clans = LIBRARY[card as usize].clans;
                            v.ready()
                                && (!v.locked || a.woken.contains(&r))
                                && (clans.is_empty()
                                    || v.clan().is_some_and(|c| clans.contains(&c)))
                                && cards::has_disciplines(st, r, card, mi)
                        })
                })
            })
        };
        // Draba: burned by its controller to strip the minion it is on.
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
                let hand = &st.seats[s.index()].hand;
                s != a.seat
                    && !st.seats[s.index()].ousted
                    && if s == seat {
                        hand.iter().any(|&card| playable(s, card))
                    } else {
                        !hand.is_empty() && strips.iter().any(|&card| playable(s, card))
                    }
            })
    }

    /// Can `m` of `seat` attempt to block, its lock aside ("unlocks and
    /// attempts to block")? The normal restrictions apply (ANK 20180623;
    /// LSJ 20010714-2), the toll too; one attempting may (ANK 20181122-2).
    pub(crate) fn can_attempt_block(&self, seat: SeatId, m: MinionId) -> bool {
        self.can_attempt_block_with(seat, m, false)
    }

    /// As `can_attempt_block`, `locked`: a locked minion attempting without
    /// an unlock (Open Dossier), The Sleeping Mind not barring it.
    pub(crate) fn can_attempt_block_with(&self, seat: SeatId, m: MinionId, locked: bool) -> bool {
        let Some(a) = self.action.as_ref() else {
            return false;
        };
        let switching = a.changes_blocker(&self.state, seat, m);
        match a.state {
            ActionState::Attempt(x) if !switching => x == m,
            ActionState::Open | ActionState::Attempt(_) => {
                !a.failed
                    && !a.ended_early
                    && self.eligible_blockers(a).contains(&seat)
                    && !a.declined.contains(&seat)
                    // An unlock-and-block card needs the unlock (The
                    // Sleeping Mind [DOM] bars it).
                    && self.block_candidates_locked(a, seat, locked || !a.no_unlock).contains(&m)
                    && self.may_block_from(a, seat, m)
                    // The attempt's toll payable (Sergio Bueno, Mithras).
                    && self.block_toll(a, m).is_some()
            }
            _ => false,
        }
    }

    /// Could `m`, of `seat`, attempt to block now, whoever may normally
    /// block (Eagle's Sight [AUS])? Unlocked, not the acting Methuselah's,
    /// no decliner; one attempt only (LSJ 20030227).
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

    /// What `m` pays to attempt to block, (blood, library cards), if it
    /// can: Where the Veil Thins (an ally cannot), Parijat's card (none
    /// from an empty library: ANK 20260317), Sergio Bueno's printed toll.
    pub(crate) fn block_toll(&self, a: &ActionCtx, m: MinionId) -> Option<(u8, u8)> {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let veil = a
            .veil_thins
            .iter()
            .filter(|&&d| !st.has_discipline(m, d))
            .count() as u8;
        // A printed toll on the acting vampire (Sergio Bueno), in torpor too
        // (LSJ 20011022): an ally pays it in life, its last one too — it
        // burns and the attempt fails (rules-qa 41.4).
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
        // Giovanni Discrimination: the clan read live.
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
        // Archon: burned as far as it goes, the attempt allowed anyway.
        let archon = if v.is_vampire() {
            st.blockers_of_burn(a.acting)
        } else {
            0
        };
        // Transcendent Laibon: an ally or a younger vampire.
        let small = st.small_blockers_of_burn(a.acting, m);
        Some((blood + archon + small, cards))
    }

    /// Pay `m`'s block toll: the blood now, the library cards now or (a
    /// forced attempt) once its card is replaced; then its attempt's
    /// printed riders (`Hook::HostAttemptsBlock`: Arnulf Jormungandrsson).
    pub(crate) fn pay_block_toll(&mut self, m: MinionId, deferred: bool) {
        let a = self.action.as_ref().expect("action context");
        let (blood, cards) = self.block_toll(a, m).expect("an affordable toll");
        let owner = self.state.minions[m.index()].owner;
        self.state.burn_blood(m, blood);
        let locked = self.burn_to_attempt(m);
        let v = &mut self.state.minions[m.index()];
        // An ally paying its last life burns: its attempt fails (rules-qa
        // 41.4).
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
        // Its attempt made: Arnulf Jormungandrsson's and Valerius Maior's
        // bars, outliving them.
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

    /// Lock: a monster burns its blood or life as it attempts an action or
    /// a block, what it has if short (Archon's, LSJ 19970707); Art's
    /// Traumatic Essence any minion. True if it burned any.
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

    /// Note an attempt failed short of the stealth, `owner`'s decline, when
    /// `Engine::short_declines` keeps them: the seats from the acting
    /// Methuselah through `owner` with more than one option in the block
    /// window an engine before rules-qa 82.1 reopened.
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

    /// The attempting minion resigns its attempt: back to A, where it may
    /// attempt again (LSJ 20031121-2).
    pub(crate) fn resign_attempt(&mut self) {
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Open;
        a.joint = None;
        a.fresh_window();
    }

    /// Burn the top `n` cards of `s`'s library.
    pub(crate) fn burn_library_top(&mut self, s: SeatId, n: u8) {
        for _ in 0..n {
            if let Some((c, copy)) = self.state.seats[s.index()].library.take_top() {
                self.state.seats[s.index()].to_ash(c, copy);
            }
        }
    }

    /// The cards burning as their host's attempt to block a vampire failed
    /// (No Secrets From the Magaji), read at each settle and as the action
    /// ends.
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

    /// As `block_candidates`, locked minions included if `ignore_lock`.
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

    /// The action's and the cards' bars on `m` blocking it, read live: as
    /// attempts are offered, and against the attempt under way after each
    /// effect resolves in the action (`apply_action_effect`: Daring the Dawn
    /// played into a vampire's attempt fails it, owner, rules-qa 92.1).
    pub(super) fn blocker_barred(&self, a: &ActionCtx, m: MinionId) -> bool {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let vampire_acting = !st.minions[a.acting.index()].is_ally();
        // Ravager: "non-changelings cannot block this Kiasyd's undirected
        // hunt actions".
        let only = st
            .only_subtype_blocks_undirected_hunts(a.acting)
            .filter(|_| a.is_hunt() && a.directed_seat(st).is_none());
        // Sonja Blue "may block as an ally": the bars reading the blocker's
        // status, barred only if barred as either (LSJ 20050224-1).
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

    /// `blocker_barred`'s bars reading whether the blocker is an ally or a
    /// vampire, `m` read as `ally` / `vampire`.
    fn status_barred(&self, a: &ActionCtx, m: MinionId, ally: bool, vampire: bool) -> bool {
        let st = &self.state;
        // "Allies cannot block this action / this Anarch" (Visions of
        // Gehenna, Invigorate [dom], Libertas).
        let no_allies = a.allies_cannot_block || st.allies_cannot_block(a.acting);
        // "Vampires with capacity 3 or less cannot block Rexton".
        let small = st
            .printed_mod(
                a.acting,
                cards::Stat::SmallVampiresCannotBlock,
                crate::state::PrintedCtx::default(),
            )
            .max(0);
        // The action's own bars (Project, Notorious Brutality) read
        // capacities as the acting player does (Orun's; rules-qa 109.50);
        // the Signet by its card's player; Rexton's printed bar plainly.
        let acting_seat = st.minions[a.acting.index()].owner;
        let v = &st.minions[m.index()];
        (vampire && st.big_cannot_block(a.acting, m))
            // Polaris Coach: only in a directed action targeting it.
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
                    // A pool cost printed, read narrowly: an ally costing
                    // blood is not barred.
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

    /// Unleash Hell's Fury of `seat`'s, in play, against an action directed
    /// at them: its token, out of play until it attempts (the same minion
    /// for every attempt, LSJ 20100210).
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

    /// Could `m`'s block attempt, made by `seat`, still meet the action's
    /// stealth, as `seat` sees it (rules-qa 48.5, 66.2)? Every attempt is
    /// offered all the same (73.8): for an interface hiding futile ones and
    /// the scripted bots declining them.
    /// True with no action under way.
    pub fn block_can_reach(&self, seat: SeatId, m: MinionId) -> bool {
        self.action
            .as_ref()
            .is_none_or(|a| self.intercept_reachable(a, seat, m) >= a.stealth(&self.state))
    }

    /// Is `req` a block window offering, beside its pass, only attempts
    /// that cannot reach the stealth: the window elided before rules-qa
    /// 73.8?
    pub fn futile_blocks(&self, req: &DecisionRequest) -> bool {
        req.window == WindowLabel::ActionBlock
            && req.options.contains(&Choice::Pass)
            && req.options.iter().all(|o| match *o {
                Choice::Pass => true,
                Choice::DeclareBlock { minion } => !self.block_can_reach(req.seat, minion),
                _ => false,
            })
    }

    /// Would `seat`'s pass in the block window be its final decline to
    /// block: no attempt pending, `seat` entitled to one and not declined
    /// yet (rules-qa 1.3, rulebook A.3)?
    pub fn pass_declines_block(&self, seat: SeatId) -> bool {
        self.action.as_ref().is_some_and(|a| {
            a.state == ActionState::Open
                && !a.declined.contains(&seat)
                && self.eligible_blockers(a).contains(&seat)
        })
    }

    /// Is it `seat`'s moment to block the action under way: its own
    /// minion attempting, or it may attempt now and every would-be blocker
    /// before it in the order declined (the prey's before the predator's)?
    /// For an interface showing a wake only then (the owner, 2026-10-17).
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

    /// An upper bound on the intercept `m`'s attempt could reach (rules-qa
    /// 48.5). `action_advance`'s closure comparison is the rule.
    fn intercept_reachable(&self, a: &ActionCtx, seat: SeatId, m: MinionId) -> i32 {
        let st = &self.state;
        // A Methuselah other than the acting one who could strip the
        // stealth (Night Terrors), the blocker's own or a third party
        // (rules-qa 1.2): any attempt may still succeed.
        if self.stealth_strippable(a, seat) {
            return i32::MAX;
        }
        // Intercept gained earlier counts (rules-qa 15.2); conditional
        // intercept too, its condition may hold by closure.
        let conditional: i32 = a
            .conditional
            .iter()
            .filter(|c| c.stat == cards::Stat::Intercept && c.to == m)
            .map(|c| c.n as i32)
            .sum();
        // What the attempt has already (may be negative: Form of the Bat
        // [pro]), then what it could still gain.
        let base = a.host_intercept(st, m) + a.given_intercept(m) + conditional;
        let mut total = self.printed_intercept_reach(seat, m);
        // Burns for intercept granted, once each (rules-qa 79.1), and one a
        // vampire ability could still grant (Marciana Giovanni).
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
        // Special Report's pool grant, while there is pool to burn.
        if a.pool_for_intercept.contains(&(m, seat)) && st.seats[seat.index()].pool > 0 {
            total = total.saturating_add(1);
        }
        for &card in &st.seats[seat.index()].hand {
            let Some(def) = cards::lookup(card) else {
                continue;
            };
            let mut per_card = 0u8;
            for (mi, mode) in def.modes.iter().enumerate() {
                if !cards::has_disciplines(st, m, card, mi) {
                    continue;
                }
                if mode.requires.contains(&cards::Requirement::DirectedAtYou)
                    && !a.directed_seats(st).contains(seat)
                {
                    continue;
                }
                // One play per card: the best mode of each card adds, its
                // conditional intercept counted (optimistic).
                let best = mode
                    .effects
                    .iter()
                    .map(|e| match e {
                        Effect::AddIntercept(n)
                        | Effect::If {
                            then: Effect::AddIntercept(n),
                            ..
                        } => *n,
                        // Given to the attempting minion (Organized
                        // Resistance: a baron's +1 to an attempting Anarch,
                        // itself included).
                        Effect::AttemptingIntercept(n) if *n > 0 => *n as u8,
                        // Coterie Tactics: the best partner's own
                        // intercept, its bars aside.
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
                            })
                            .map(|o| a.own_intercept(st, o).clamp(0, u8::MAX as i32) as u8)
                            .max()
                            .unwrap_or(0),
                        // Gestalt: at most its circle's Blood Brothers
                        // with blood, itself included.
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
            total = total.saturating_add(per_card);
            // Each intercept card played is replaced from the library, and
            // the draw may be another (rules-qa 48.5): with one to play and
            // a library to draw from, any stealth may yet be met.
            if per_card > 0 && !st.seats[seat.index()].library.is_empty() {
                return i32::MAX;
            }
        }
        // Unused intercept abilities of the cards on `m` (Bowl of
        // Convergence [AUS]).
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
                        // Dogged Pursuit's burn for +1 intercept.
                        Effect::AttemptingIntercept(n) if n > 0 => {
                            total = total.saturating_add(n as u8)
                        }
                        _ => {}
                    }
                }
            }
        }
        // Intercept a card on another of `seat`'s minions gives the
        // attempting minion (Donate: an imbued's power for another mortal),
        // its host able to react; the rest optimistic.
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

    /// The stealth any reacting Methuselah's abilities in play can still
    /// take off (Screamer, Aranthebes): as good as intercept (rules-qa 66.2).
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

    /// An upper bound on the intercept unlocked cards in play (not on `m`)
    /// can give `m`'s attempt, any Methuselah's (Market Square, KRCG News
    /// Radio; rules-qa 1.3).
    fn location_intercept_reach(&self, seat: SeatId, m: MinionId) -> u8 {
        let st = &self.state;
        let v = &st.minions[m.index()];
        let mut total = 0u8;
        for (ci, c) in st.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            // An ally's own card locks through its body (Political
            // Antagonist).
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
                            // no intercept (rules-qa 101.3).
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
                            // Powerbase: Berlin's X, up to its blood.
                            Effect::AttemptingInterceptX => c.counters,
                            _ => 0,
                        })
                        .sum::<u8>()
                })
                // The Rumor Mill: any vampire with blood may be chosen to buy
                // 1 intercept, by a third party too (ANK 20200607).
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

    /// An upper bound on the intercept `m` can get from abilities printed on
    /// `seat`'s vampires, or any Methuselah's for "a blocking minion" (Maris
    /// Streck): a use per blood burned or card discarded (Maris Streck,
    /// rules-qa 79.3), once per action when so limited (rules-qa 15.2).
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

    /// Windows open for `seat` in the action's current state.
    fn action_windows(a: &ActionCtx, seat: SeatId) -> Vec<Window> {
        // Ended by Change of Target or Mirror Walk: nothing more is played
        // (LSJ 20010803-1, RTR 20180719), though its after-resolution
        // window still opens for the effects due there (Daring the Dawn).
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
            // After a Major Boon, only what is played "when the action would
            // be successful" (LSJ 20090205).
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
            ActionState::WouldSucceed if !a.failed => vec![Window::ActionWouldBeSuccessful],
            ActionState::WouldSucceed => vec![],
            // Siren's Lure's combat still to come: "after block resolution"
            // waits for every chained combat (ANK 20250716).
            ActionState::AfterCombat if a.queued_combat.is_some_and(|q| q.after_resolution) => {
                vec![]
            }
            // A wake after combat or resolution, for the reactions played
            // there (LSJ 20091123: "Can be played or used after action
            // resolution").
            ActionState::AfterCombat if acting => vec![Window::ActionAfterCombat],
            ActionState::AfterCombat => vec![Window::ActionAfterCombat, Window::Wake],
            ActionState::AfterResolution if acting => vec![Window::ActionAfterResolution],
            ActionState::AfterResolution => vec![Window::ActionAfterResolution, Window::Wake],
            ActionState::AfterDiablerie(..) => vec![Window::ActionAfterDiablerie],
            ActionState::QueuedCombat => vec![Window::ActionQueuedCombat],
            // Continued as if unblocked (Crypt's Sons): no combat to react
            // to (ANK 20210131).
            ActionState::Blocked(_) if a.continued || a.combat_at_once => vec![],
            ActionState::Blocked(_) => vec![Window::ActionBlocked],
        }
    }

    pub(crate) fn action_request(&self) -> Option<DecisionRequest> {
        let a = self.action.as_ref().expect("action context");
        if self.acting_gone(a) || a.fail_combat.is_some() {
            return None;
        }
        let seat = a.window.current()?;
        let mut options = vec![Choice::Pass];
        // A failed action cannot be blocked any more (it ends as the
        // blocks close).
        if a.state == ActionState::Open
            && !a.failed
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
        // A change of blocker (rules-qa 48.3).
        if matches!(a.state, ActionState::Attempt(_))
            && !a.failed
            && !a.declined.contains(&seat)
            && self.eligible_blockers(a).contains(&seat)
        {
            for m in self.block_candidates(a, seat) {
                if a.changes_blocker(&self.state, seat, m) && !a.failed_alike(&self.state, m) {
                    options.push(Choice::DeclareBlock { minion: m });
                }
            }
        }
        // Only after a block's combat: an unblocked action has nothing to
        // continue (rules-qa 17.3).
        // Not while a combat is queued (ANK 20250613).
        if a.state == ActionState::AfterCombat
            && seat == a.seat
            && !a.resolved
            && a.queued_combat.is_none_or(|q| q.after_resolution)
        {
            if let Some((blood, _)) = a.continuation {
                let m = &self.state.minions[a.acting.index()];
                // A directed action whose target Methuselah left the game
                // mid-combat (DESIGN §10.8) has nothing to continue against.
                let target_gone = self
                    .directed_target(a)
                    .is_some_and(|t| self.state.seats[t.index()].ousted);
                if m.ready() && m.blood >= blood && !target_gone {
                    options.push(Choice::ContinueAction);
                }
            }
        }
        // Special Report: 1 pool for +1 intercept, likewise.
        if let ActionState::Attempt(m) = a.state {
            if a.pool_for_intercept.contains(&(m, seat))
                && self.state.seats[seat.index()].pool > 0
                && a.stealth(&self.state) > a.intercept_of(&self.state, m)
            {
                options.push(Choice::BurnPool);
            }
        }
        // Burn 1 blood for +1 intercept while the attempt needs intercept,
        // once each grant, or once the acting vampire's printed one.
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
        // Enchanting Gaze [PRE][PRO]: the acting Methuselah's counter on the
        // minion attempting to block.
        if let ActionState::Attempt(m) = a.state {
            if seat == a.seat
                && a.corruption_fails > 0
                && self.state.minions[m.index()].corruption_of(seat) > 0
            {
                options.push(Choice::BurnCorruptionToFail { minion: m });
            }
        }
        // Revelation of the Serpent [PRE][PRO]: none if the bled Methuselah
        // was ousted (ANK 20220210); an unlocked vampire may, to no effect
        // (rules-qa 25.5), as may one under "cannot unlock".
        if a.state == ActionState::AfterResolution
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
        // Shroudsight: once, after resolution, a blocked action's too
        // (rules-qa 55.5).
        if a.state == ActionState::AfterResolution && seat == a.seat {
            options.extend(
                self.ash_to_top_cards(a)
                    .into_iter()
                    .map(|card| Choice::TakeFrom {
                        zone: crate::decision::Zone::AshHeap,
                        card,
                    }),
            );
        }
        // Paths in Two Worlds [OBL]: after a successful action.
        if a.state == ActionState::AfterResolution
            && matches!(a.outcome, Some(Outcome::Successful | Outcome::Fizzled))
        {
            for &(m, n) in &a.after_resolution_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Shell Game: its locked Blood Brothers, up to its count.
        if a.state == ActionState::AfterResolution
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
        // Gifts From Hereafter [DOM]/[OBL]: its vampire's blood for the
        // acting ally's unlock, a blocked bleed's too (rules-qa 55.5).
        if a.state == ActionState::AfterResolution {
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
        // Enthrall [OBF]/[PRE]: "this vampire can burn 1 blood to draw 1
        // card from your crypt" — from an empty one too, drawing nothing
        // (LSJ 20060620).
        if a.state == ActionState::AfterResolution && a.bleed_successful && seat == a.seat {
            if let Some((m, n)) = a.crypt_for_blood {
                let v = &self.state.minions[m.index()];
                if v.present() && v.blood >= n {
                    options.push(Choice::DrawCrypt);
                }
            }
        }
        // Truth in Darkness [OBL]: the blocker's unlock for blood, after
        // block resolution.
        if a.state == ActionState::AfterCombat {
            for &(m, n) in &a.after_block_unlocks {
                let v = &self.state.minions[m.index()];
                if v.owner == seat && v.locked && v.ready() && v.blood >= n {
                    options.push(Choice::UnlockForBlood { minion: m });
                }
            }
        }
        // Damage after resolution (Daring the Dawn): the acting Methuselah
        // orders it among the after-resolution effects, and resolves it
        // before passing (owner, 2026-09-26: rules-qa 23.3).
        let damage_pending = a.state == ActionState::AfterResolution
            && seat == a.seat
            && (a.damage_after.total() > 0 || a.zero_bleed_burn() > 0 || a.burn_after > 0)
            && a.outcome.is_some();
        if damage_pending {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TakeDamageAfterResolution);
        }
        // Day Operation's torpor: ordered alike (LSJ 20040120-2).
        if a.state == ActionState::AfterResolution
            && seat == a.seat
            && a.torpor_after
            && a.outcome.is_some()
        {
            options.retain(|o| *o != Choice::Pass);
            options.push(Choice::TorporAfterResolution);
        }
        let windows = Self::action_windows(a, seat);
        options.extend(self.impulse_options(seat, &windows));
        // A diablerie its combat made, the combat suspended: the combat
        // cards keyed to a diablerie (Slake the Thirst [san]; advanced rules
        // §3.7.8.1, ANK 20201228), no other (rules-qa 88.4).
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
            ActionState::AfterCombat | ActionState::QueuedCombat => WindowLabel::ActionAfterCombat,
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
                // Unleash Hell's Fury: a vampire for its attempt.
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
                self.flow = Flow::Action;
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
                // An ally played the card as a vampire: it burns (rules-qa
                // 121.179; LSJ 20060409).
                if self.state.minions[m.index()].ready() {
                    self.minions_to_torpor(&[m]);
                }
                self.flow = Flow::Action;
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
                let list = if a.state == ActionState::AfterResolution {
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
                if a.lasting_unlock == Some(m) && a.state == ActionState::AfterResolution {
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
                // Form of Mist [PRO]: the blood is a burn, not a card cost.
                let (blood, stealth) = a.continuation.take().expect("continuation");
                a.stealth_mods += stealth;
                a.continued = true;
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
                // An untimed ability (The Barrens) is an effect: the impulse
                // returns to the acting Methuselah.
                a.window.play();
                self.flow = Flow::Action;
                self.use_ability(seat, *source, *ability, *actor, *target, Flow::Action);
            }
            other => unreachable!("illegal action choice {other:?}"),
        }
    }

    /// The acting minion left play before the action resolved (an ally
    /// paying its last life for a modifier, ANK 20180928-1).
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

    /// The action window closed on consecutive passes: the state transition
    /// (rulebook A.4, B.4, C.3; spec §2.2).
    pub(crate) fn action_advance(&mut self) {
        // Its acting minion gone, the action fails.
        if self.acting_gone(self.action.as_ref().expect("action context")) {
            // Gone before block resolution: the blocker does not lock (RBK
            // resolve-the-action; Revelation of Despair [ser]).
            let a = self.action.as_ref().expect("action context");
            if let (ActionState::Blocked(b), true) = (a.state, a.blocker_was_unlocked) {
                self.state.minions[b.index()].locked = false;
            }
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Failed);
            self.end_action();
            return;
        }
        // Failed into combat (Champion, Ensconced): the combat at once, the
        // action going on until it ends (LSJ 20070217).
        if let Some(m) = self.action.as_mut().and_then(|a| a.fail_combat.take()) {
            let acting = self.action.as_ref().expect("action context").acting;
            if self.state.minions[acting.index()].ready() && self.state.minions[m.index()].ready() {
                self.start_combat(acting, m);
            } else {
                self.flow = Flow::Action;
            }
            return;
        }
        if self.action.as_ref().expect("action context").state == ActionState::AsAnnounced
            && self.announced_at_target_riders()
        {
            return;
        }
        // A combat queued from the after-combat window itself (Fast
        // Reaction, Pocket Out of Time) begins as it closes; Hedonism's
        // began in `after_combat` (rules-qa 53.3).
        let a = self.action.as_ref().expect("action context");
        if a.state == ActionState::AfterCombat
            && !a.queued_combat.is_some_and(|q| q.after_resolution)
            && self.begin_queued_combat().is_some()
        {
            return;
        }
        let a = self.action.as_mut().expect("action context");
        debug_assert!(a.window.is_closed());
        // A blocked action whose card is in play (Swarm on its actor at the
        // block) is not in the ash heap: it cannot continue as if unblocked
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
                a.state = ActionState::Declined;
                a.fresh_window();
                self.flow = Flow::Action;
                self.failed_block_feeds();
            }
            ActionState::Attempt(blocker) => {
                // Locked during its attempt without waking (Visions of
                // Zapathasura; LSJ 20010702, RTR 19941006), or gone (47th
                // Street Royals), a minion fails it.
                // A joint attempt fails with either of its vampires (Coterie
                // Tactics).
                // Open Dossier's locked attempt: this one only (LSJ
                // 20030227).
                let waived = a.locked_attempt.take();
                let out = |m: MinionId| {
                    !self.state.minions[m.index()].present()
                        || self.state.minions[m.index()].locked
                            && !a.woken.contains(&m)
                            && waived != Some(m)
                            && !a.blocks_locked(&self.state, m)
                };
                let locked_out = out(blocker) || a.joint.is_some_and(out);
                if locked_out {
                    a.attempt_failed(&self.state, false);
                    self.flow = Flow::Action;
                } else if a.intercept_of(&self.state, blocker) >= a.stealth(&self.state) {
                    match a.joint {
                        // "Both lock and then you choose one to be the
                        // blocking vampire" (Coterie Tactics).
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
                    // Short of the stealth after the table's round: its
                    // Methuselah's pass in it, short, was the decline, and
                    // the impulse goes on from the next seat (rules-qa 82.1).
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
            // Canceled before resolution (The Kiss of Ra): no outcome, no
            // NRA mark, no after-resolution window.
            ActionState::Declined if a.canceled => {
                self.end_action();
            }
            // Obedience against the resolution's combat: failed, no combat
            // (rules-qa 55.7, 56.2); NRA holds (LSJ 20070709).
            ActionState::Declined if a.ended_early => self.resolved_as(Outcome::Failed),
            ActionState::Declined | ActionState::WouldSucceed => {
                // A bleed for 1 or more, or a political action before its
                // referendum (Yawp Court: "if a political action is
                // successful, before the referendum").
                let would_succeed = a.state == ActionState::Declined
                    && !a.failed
                    && (a.kind == ActionKind::Bleed
                        && a.bleed_amount(&self.state) > 0
                        && a.bleed_target
                            .is_some_and(|t| !self.state.seats[t.index()].ousted)
                        || a.kind == ActionKind::Political);
                if would_succeed {
                    a.state = ActionState::WouldSucceed;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if a.failed {
                    // Failed at resolution (Archon Investigation, Spying
                    // Mission [OBF]): it reached resolution, so NRA holds
                    // (ANK 20211015, RTR 20180719).
                    self.resolved_as(Outcome::Failed);
                } else if !self.offer_reduction_at_resolution() && !self.offer_named_x() {
                    let source = self.action.as_ref().expect("action").cause_source();
                    self.caused(Cause::Effect(source), Self::succeed);
                }
            }
            ActionState::AfterCombat => {
                if a.resolved {
                    // A combat the resolution began: the action succeeded.
                    self.after_resolution();
                } else if a.continued || std::mem::take(&mut a.continue_free) {
                    // Continue as if unblocked (rules-qa 3.4): back to A,
                    // modifiers, reactions and declines standing.
                    a.continued = false;
                    a.state = ActionState::Open;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if a.failed && a.blocked_by.is_empty() {
                    // Champion's combat: the action failed, not blocked (LSJ
                    // 20070219); it reached resolution (NRA).
                    self.resolved_as(Outcome::Failed);
                } else {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                }
            }
            // Go-getter [OBF]: a blocked action continued as if unblocked.
            ActionState::AfterResolution if a.continued => {
                a.continued = false;
                a.outcome = None;
                a.state = ActionState::Open;
                a.fresh_window();
                self.flow = Flow::Action;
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
                    // Obedience against a rush's: failed, NRA (LSJ 20070709).
                    self.resolved_as(Outcome::Failed);
                } else {
                    // Ended after a block (Promise of 1528): blocked.
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                }
            }
            // Change of Target: failed before block resolution, no combat
            // nor diablerie (LSJ 20050105-2), the blocker not locked (LSJ
            // 19980224, RTR 19991206).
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
                // Unleash Hell's Fury, burned as it blocked: no combat.
                let fury = matches!(
                    self.state.minions[blocker.index()].kind,
                    crate::state::MinionKind::Fury { .. }
                );
                if a.continued {
                    // Continued as if unblocked before block resolution:
                    // back to A, declines standing (ANK 20190116).
                    a.continued = false;
                    a.state = ActionState::Open;
                    a.fresh_window();
                    self.flow = Flow::Action;
                } else if fury {
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.entrant_to.is_some() && a.slave.is_none() {
                    // Set's Call: successful, its cost paid, no combat.
                    self.succeed();
                } else if (a.kind == ActionKind::LeaveTorpor || a.from_torpor)
                    // A statue's combat replaces the torpor block: no
                    // diablerie (RTR 20010711).
                    && !(a.statue.is_some() && a.framed == a.statue)
                {
                    self.flow = Flow::TorporBlock;
                } else if let Some(f) = a.framed {
                    // The Framing: no combat if that one cannot occur.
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
                    // Gone to torpor before block resolution (Cry Wolf), or
                    // stolen by the blocker's Methuselah (Revelation of
                    // Despair [SER], rules-qa 121.129): no combat.
                    a.outcome = Some(Outcome::Blocked);
                    self.after_resolution();
                } else if a.stand_in.is_none()
                    && a.slave.is_none()
                    && self.state.sworn_apart(a.acting, blocker)
                {
                    // The Oath: blocked, no combat (LSJ 20090210).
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
                    // Not the blocked minion's combat: "when blocking"
                    // equipment does not carry over (ANK 20200115).
                    let c = self.combat.as_mut().expect("the slave's combat");
                    c.held_at_block.clear();
                } else {
                    // Ohoyo Hopoksia: asked as the combat would begin.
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
                    // Caiaphas Smith's blocker: burned as the action ends
                    // if no combat burned it first ("(if any)", a red
                    // reading, rules-qa Batch 125).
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
                    // The block stands, its blocker locked (ANK 20200714);
                    // Ohoyo's combat is not the block's resulting one: every
                    // effect bound to that combat lapses, either side's
                    // (owner, rules-qa 124.154).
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
                    // Ensnare a Beast [ANI]/[CEL]: its vampire blocked.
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
                    // Brigitte Gebauer: her last life a side effect, no
                    // minion's burn (LSJ 20090922, ANK 20181022).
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
                    // Ghoul Escort: "burn this retainer and unlock instead
                    // of entering combat", one offer a copy.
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
                    // Divine Sign [NEC]: blocking its chosen minion.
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
                    // Spiritual Protector: either side's, the block's own
                    // combat only (TOM 19951208-2).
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

    /// Riders on the combatants of the combat just begun (a block's, or one
    /// an action's resolution began); the unlocks for blood they grant
    /// after it.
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

    /// A blocked leave-torpor (rulebook "Leave Torpor"): no combat; the
    /// blocking vampire may diablerise the acting vampire, else — or if the
    /// blocker is an ally — the action simply fails (no cost paid).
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

    /// A blocked leave-torpor's diablerie, its victim's controller asked.
    pub(crate) fn torpor_block_diablerie(&mut self, blocker: MinionId, acting: MinionId) {
        let rule = Cause::Effect(crate::notes::Source::Rule(crate::notes::Rule::Diablerie));
        if self.caused(rule, |e| e.diablerise_to(blocker, acting, true)) {
            self.after_diablerie(blocker, acting);
        } else {
            self.after_resolution();
        }
    }

    /// Block resolution: the blocker locks; combat, except a blocked
    /// leave-torpor (no combat; the blocker may diablerise).
    /// A joint block succeeded (Coterie Tactics): `other` locks as it
    /// blocked, and `chosen` is the blocking vampire. Each keeps its own
    /// no-lock effects (Guardian Vigil [for], Read the Winds).
    pub(crate) fn joint_blocked(&mut self, chosen: MinionId, other: MinionId) {
        let a = self.action.as_mut().expect("action context");
        a.joint = None;
        let unlocked = std::mem::take(&mut a.joint_unlocked);
        let was_unlocked = unlocked.contains(&other);
        a.joint_blocked = Some((other, was_unlocked));
        if was_unlocked && a.no_lock_blockers.contains(&other) {
            self.state.minions[other.index()].locked = false;
        }
        // The blocker's lock as any block's (`blocked`), from where it was.
        if unlocked.contains(&chosen) {
            self.state.minions[chosen.index()].locked = false;
        }
        self.blocked(chosen);
    }

    pub(crate) fn blocked(&mut self, blocker: MinionId) {
        // Dream World [PRE]: "until a bleed action is blocked".
        if self
            .action
            .as_ref()
            .is_some_and(|a| a.kind == ActionKind::Bleed)
        {
            self.state.seat_bleed_this_turn.0.clear();
        }
        let owner = self.state.minions[blocker.index()].owner;
        self.profiles[owner.index()].add(crate::profile::Count::BlocksLanded, 1);
        // Unleash Hell's Fury: its damage and burn before any other effect,
        // even if the action is ended (ANK 20210627, LSJ 20100301); then
        // before block resolution, modifiers may still be played (Change of
        // Target; ANK 20220116; rules-qa 60.21 superseded), no combat.
        if let crate::state::MinionKind::Fury { id, .. } = self.state.minions[blocker.index()].kind
        {
            let (acting, kind) = {
                let a = self.action.as_mut().expect("action context");
                a.blocker = Some(blocker);
                (a.acting, a.kind)
            };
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
            return;
        }
        self.awakening_burns(Some(blocker));
        let was_unlocked = !self.state.minions[blocker.index()].locked;
        let (acting, kind, no_lock) = {
            let a = self.action.as_mut().expect("action context");
            a.blocker = Some(blocker);
            a.blocker_was_unlocked = was_unlocked;
            (a.acting, a.kind, a.no_lock_blockers.contains(&blocker))
        };
        // Reverend Adams: "older vampires do not lock for successfully
        // blocking" him, read as the block succeeds.
        let no_lock = no_lock
            || self.state.printed_mod(
                acting,
                Stat::BlockerDoesNotLock,
                crate::state::PrintedCtx {
                    opponent: Some(blocker),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            // Durga Syn: the acting minion's kind and capacity, read now.
            || self.state.printed_mod(
                blocker,
                Stat::NoLockForBlocking,
                crate::state::PrintedCtx {
                    opponent: Some(acting),
                    ..crate::state::PrintedCtx::default()
                },
            ) > 0
            // Atonement: a vampire not older, read now (rules-digest D30).
            || self.state.bears(blocker, cards::Modifier::HostNoLockBlockingNotOlder)
                && self.state.minions[acting.index()].is_vampire()
                && !self.state.younger_than(blocker, acting);
        // "This vampire does not lock for the block" (Read the Winds).
        // Lucas Halton, once each turn, may burn a blood instead, chosen
        // before anything else of the block resolves.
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
            // Lucubratio: its printed filter met by a card in hand.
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
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayBurnForBlock {
                        seat: st.minions[blocker.index()].owner,
                        minion: blocker,
                        n: n as u8,
                    },
                );
            } else if lucubratio {
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayDiscardForBlock {
                        seat: st.minions[blocker.index()].owner,
                        minion: blocker,
                    },
                );
            } else if let Some(card) = self.lock_instead_card(acting, blocker) {
                // Elysium: Sforzesco Castle: the card may lock instead.
                self.interrupts.insert(
                    0,
                    crate::draws::Interrupt::MayLockCardForBlock {
                        seat: self.state.minions[blocker.index()].owner,
                        card,
                        minion: blocker,
                    },
                );
            } else {
                self.state.minions[blocker.index()].locked = true;
            }
        }
        // NRA triggers on resolution, blocked included (rules-qa 1.4).
        self.mark_resolved(acting, kind);
        // Powerbase: Zürich's Edge, then the "if blocked" riders of the
        // acting minion's cards (Unlicensed Taxicab), before any other card
        // or effect (ANK 20220116).
        let a = self.action.as_ref().expect("action context");
        if self.granted_effects(a).contains(&Effect::BurnEdgeIfBlocked) {
            let seat = self.state.minions[acting.index()].owner;
            self.lose_edge(seat);
        }
        self.host_blocked_riders(acting, blocker);
        // Truth of Blood: the action card's own, before any other effect.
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
        // Loose Cannon: before block resolution, at the blocker's
        // controller.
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
                // Burning Touch [val]: what it has; an ally's last life
                // burns it, blocked with no combat (rules-qa 53.1).
                cards::BlockRider::BlockerBurnsBloodOrLife(n) => {
                    if self.state.minions[blocker.index()].present() {
                        // Its card: the modifier carrying the rider.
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
        // Its controller ousted by such a rider (Terrifying Visage): the
        // blocker left play, the action is blocked with no combat (rules-qa
        // 53.1).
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
        // The blocker burned by its own rider (Member of the Entourage):
        // blocked with no combat (rules-qa 53.1).
        if self.action.is_some() && !self.state.minions[blocker.index()].present() {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        // Mirror Walk [THA]: the action ends before block resolution — no
        // combat, no diablerie opportunity on a blocked leave-torpor (PIB
        // 20121216), nothing more played on it (RTR 20180719).
        if self.action.as_ref().is_some_and(|a| a.end_on_block) {
            self.action.as_mut().expect("action context").outcome = Some(Outcome::Blocked);
            self.after_resolution();
            return;
        }
        // Before block resolution: the acting Methuselah's "if blocked"
        // effects (elided when there are none).
        let a = self.action.as_mut().expect("action context");
        a.state = ActionState::Blocked(blocker);
        a.blocked_by.push(blocker);
        // A new block's combat, a canceled one's continued past (Crypt's Sons).
        a.block_combat_canceled = a.no_combat_if_blocked;
        a.fresh_window();
        self.flow = Flow::Action;
        // "If this vampire blocks, put this card on the acting minion; you
        // still control this card" (Melange [AUS]).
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
        // Swarm: on the acting minion at once, before combat, no cost paid
        // (LSJ 20090601); one there already, a legal no-op.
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

    /// The successful block fails (Phantom Speaker [mel]): not a successful
    /// block, the blocker back to its lock state before it and barred from
    /// attempting again; the action continues, declines standing (rules-qa
    /// 121.85, advanced rules §3.3; ANK 20190116).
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

    /// Those Who Endure Judge: a younger vampire whose block would succeed
    /// burns its toll before anything of the block, or its attempt fails,
    /// the action going on as unblocked (declines standing). Whether it did.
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

    /// The ally of `replaced`'s controller that may lock to take its combat
    /// with the acting minion (Ohoyo Hopoksia): its own card.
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

    /// An unlocked card of the blocker's controller that may lock instead
    /// of it, blocking a Camarilla vampire (Elysium: Sforzesco Castle).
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

    /// Riders fired as the acting minion's action is blocked (the cards on
    /// it, and those watching for a block: Curmudgeon, Millicent Smith, Dr.
    /// Marisa Fletcher), their conditions read on the blocker.
    fn host_blocked_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[acting.index()].owner;
        let mut burns = Vec::new();
        let mut bleeds: Vec<(u8, CardId)> = Vec::new();
        // "The blocking minion's controller burns n pool" (Terrifying
        // Visage, Aelswith).
        let mut toll = 0;
        let mut toll_by = crate::notes::Source::Minion(acting);
        // Its version read on the card (Phantasmagoria [PRE]).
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
                    // "They burn 1 blood or life before block
                    // resolution" (Phantasmagoria [PRE]).
                    Effect::HostBurnBlood(n) => bleeds.push((n, id)),
                    // Paragon (a younger vampire), Hierophant: blocking its
                    // host, before combat.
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
                    // Condemnation: Doomed [DAI]: before block resolution.
                    Effect::HostControllerBurnsPool(n) => {
                        let mut loss = vec![0i32; self.state.seats.len()];
                        loss[seat.index()] = n as i32;
                        self.burn_pool_batch(&loss);
                    }
                    other => unreachable!("not a host-blocked rider effect: {other:?}"),
                }
            }
        }
        // Curmudgeon: the minion its player chose this turn blocked.
        for (id, _) in self.fired_riders(Hook::ChosenMinionBlocked, &HookAt::ANY) {
            let c = &self.state.cards[id.index()];
            let seat = self.state.card_controller(id);
            if !c.locked && c.chosen.first() == Some(&acting) {
                self.interrupts
                    .push(crate::draws::Interrupt::MayLockForBlood { seat, card: id });
            }
        }
        // Millicent Smith: a vampire of her controller's blocked — she and
        // it burn, without combat.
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
        // Dr. Marisa Fletcher, CDC: any Methuselah's small vampire blocked
        // hunting, its counters burned with it.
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
        // Printed on the acting vampire (Marialena).
        for r in self.printed_riders(acting, Hook::HostBlocked, None) {
            // Spleen: capacity, an ally never older.
            if r.requires.contains(&Requirement::BlockedByOlder)
                && !self.state.younger_than(acting, blocker)
            {
                continue;
            }
            // Gengis: the blocker's title as it blocks.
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
            // Portia: her hunt; Tears: his bleed, his political action.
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
                    // Dónal O'Connor (G2): a vampire blocking him (TOM
                    // 19951215-1, RTR 19960530).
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
                    // Schuyler: his controller's prey, whoever blocks.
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

    /// The pool burned by the blocker's controller as the action is blocked
    /// (`host_blocked_riders`), the last ousting them: their minion leaves
    /// play with them and no combat follows (rules-qa 53.1).
    fn blocker_controller_burns(&mut self, blocker: MinionId, n: u8) {
        if n == 0 {
            return;
        }
        let mut loss = vec![0; self.state.seats.len()];
        loss[self.state.minions[blocker.index()].owner.index()] = n as i32;
        self.burn_pool_batch(&loss);
    }

    /// Riders of the cards on the blocker fired as it blocks, before block
    /// resolution, their conditions read on the acting minion (Rebel).
    fn host_blocks_riders(&mut self, acting: MinionId, blocker: MinionId) {
        let seat = self.state.minions[blocker.index()].owner;
        let mut gains = Vec::new();
        // An ally's own card too (Member of the Entourage).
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
        // The blocker's own printed text (Assad Salhoum): gains before
        // combat, as the cards'.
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
                    // Member of the Entourage: the blocking ally burns.
                    Effect::BurnSelf => {
                        if self.state.minions[blocker.index()].present() {
                            self.caused(by, |e| e.burn_minion(blocker));
                        }
                    }
                    // Banshee Ironwail: the acting minion burns blood, an
                    // ally life (burned at none).
                    Effect::ActingBurnsBloodOrLife(n) => {
                        self.caused(by, |e| e.state.burn_blood(acting, n));
                        let v = &mut self.state.minions[acting.index()];
                        if v.is_ally() && v.blood == 0 {
                            self.lifeless(acting);
                        }
                    }
                    // Asanbonsam Ghoul: after the as-announced setters
                    // (PIB 20120214).
                    Effect::BlockedCombatRider(r) => {
                        if let Some(a) = self.action.as_mut() {
                            a.block_riders.push((blocker, r, &[]));
                        }
                    }
                    other => unreachable!("not a host-blocks rider effect: {other:?}"),
                }
            }
        }
        // The acting minion gone before block resolution: the action ends
        // and the blocker does not lock (RBK resolve-the-action).
        if !self.state.minions[acting.index()].in_play {
            let was_unlocked = self.action.as_ref().is_some_and(|a| a.blocker_was_unlocked);
            if was_unlocked && self.state.minions[blocker.index()].present() {
                self.state.minions[blocker.index()].locked = false;
            }
        }
    }

    /// Rigby: her attempt to block a Sabbat vampire failed once blocks end
    /// without her block, declined or another's block succeeding, before
    /// resolution, once an action (LSJ 20001219); the acting vampire's sect
    /// read now; her controller picks the bishop, none: nothing.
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

    /// Ogwon: each failed attempt to block burns its minion's blood or life
    /// before resolution, a minion failing twice burning twice (rules-qa
    /// 121.108).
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

    /// Maskini: as the action ends, n blood, once, if its action was
    /// blocked or failed (a fizzle succeeds, rules-qa 56.1) or its
    /// attempts to block failed.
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
            // A later attempt of its blocked: it blocked.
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

    /// Kamiri wa Itherero: an ally whose block of his action led to
    /// combat burns as the action ends; the rule's burn, not his (ANK
    /// 20181022: no "acting minion burned" reader sees it).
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
