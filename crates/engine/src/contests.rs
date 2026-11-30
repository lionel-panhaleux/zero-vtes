//! Card and title contests (rulebook "Contested Cards" / "Contested
//! Titles"): entry, and upkeep in each owner's unlock phase (DESIGN §4.4:
//! each Methuselah settles their own side, in arena order).

use crate::decision::Choice;
use crate::game::{Contest, Engine};
use crate::ids::MinionId;
use crate::library::{Label, LIBRARY};
use crate::notes::{Cause, Rule, Source};
use crate::state::CardId;

impl Engine {
    /// The active seat's contested objects, in arena order.
    pub(crate) fn collect_contests(&self) -> Vec<Contest> {
        let s = self.state.active;
        let mut items: Vec<Contest> = self
            .state
            .minions
            .iter()
            .enumerate()
            .filter(|(_, m)| m.owner == s && m.in_play && !m.out_of_play)
            .flat_map(|(i, m)| {
                let id = MinionId(i as u32);
                let card = (m.contested || m.contested_in_play).then_some(Contest::Card(id));
                let title = (m.title_contested && !m.contested).then_some(Contest::Title(id));
                card.into_iter().chain(title)
            })
            .collect();
        items.extend(
            self.state
                .cards
                .iter()
                .enumerate()
                // An ally's card is contested as its minion, a non-unique
                // title card as its vampire's title (above).
                .filter(|(i, c)| {
                    c.in_play
                        && c.contested
                        && contests_as_card(c)
                        && self.state.card_controller(CardId(*i as u32)) == s
                })
                .map(|(i, _)| Contest::Library(CardId(i as u32))),
        );
        items
    }

    /// Whether `item` is still in play, controlled by the active seat, and
    /// contested (an earlier unlock effect may have burned or moved it).
    pub(crate) fn contest_live(&self, item: Contest) -> bool {
        let st = &self.state;
        let s = st.active;
        match item {
            Contest::Card(m) => {
                let v = &st.minions[m.index()];
                v.owner == s && v.in_play && !v.out_of_play && (v.contested || v.contested_in_play)
            }
            Contest::Title(m) => {
                let v = &st.minions[m.index()];
                v.owner == s && v.in_play && !v.out_of_play && v.title_contested && !v.contested
            }
            Contest::Library(c) => {
                let card = &st.cards[c.index()];
                card.in_play
                    && card.contested
                    && contests_as_card(card)
                    && st.card_controller(c) == s
            }
        }
    }

    /// The upkeep choices for one contested object: none without a rival,
    /// a forced yield for a title on a torpid or empty vampire or a card
    /// whose cost its Methuselah lacks (Democritus's toll; Olugbenga's
    /// blood counted), else pay or yield (paying down to 0 is legal, D3).
    pub(crate) fn contest_choices(&self, item: Contest) -> Vec<Choice> {
        if !self.contest_live(item) {
            return vec![];
        }
        let st = &self.state;
        match item {
            Contest::Card(m) if st.card_rivals(m).is_empty() => vec![],
            Contest::Title(m) if st.title_rivals(m).is_empty() => vec![],
            Contest::Library(c) if st.library_rivals(c).is_empty() => vec![],
            // Thanks for the Donation: the prey pays, short or not; the
            // decision the contester's.
            Contest::Card(_) | Contest::Library(_) if self.contest_paid_by_prey(item).is_some() => {
                vec![Choice::PayContest(item), Choice::YieldContest(item)]
            }
            Contest::Card(_) | Contest::Library(_) => {
                let blood: i32 = match item {
                    Contest::Card(m) => self
                        .contest_blood_sources(m)
                        .iter()
                        .map(|v| st.minions[v.index()].blood as i32)
                        .sum(),
                    _ => 0,
                };
                let has = st.seats[st.active.index()].pool + blood;
                if has < st.card_contest_cost(item) as i32 {
                    vec![Choice::YieldContest(item)]
                } else {
                    vec![Choice::PayContest(item), Choice::YieldContest(item)]
                }
            }
            Contest::Title(m) => {
                let v = &st.minions[m.index()];
                // Rafael de Corazon: his rivals yield.
                let forced = st.title_rivals(m).into_iter().any(|r| {
                    st.printed_mod(
                        r,
                        crate::cards::Stat::RivalsYieldTitle,
                        crate::state::PrintedCtx::default(),
                    ) > 0
                });
                if v.in_torpor || v.blood < st.title_contest_cost(m) || forced {
                    vec![Choice::YieldContest(item)]
                } else {
                    vec![Choice::PayContest(item), Choice::YieldContest(item)]
                }
            }
        }
    }

    /// A contested object with no rival left returns for free "during your
    /// next unlock phase".
    pub(crate) fn release_contest(&mut self, item: Contest) {
        match item {
            Contest::Card(m) => {
                self.set_card_contest(m, false);
                self.enter_title_contest(m);
            }
            Contest::Title(m) => {
                self.set_title_contested(m, false);
                self.title_became_effective(m, crate::crypt::Title::None);
            }
            // "Unlocked and turned face up during your next unlock phase".
            Contest::Library(c) => {
                let card = &mut self.state.cards[c.index()];
                card.contested = false;
                card.locked = false;
                card.contests_as.0 = None;
                // A title card face up again: its vampire gains the title.
                if let (Some(t), Some(h)) = (card.represented_title(), card.host) {
                    self.gain_title(h, t, Some(c));
                }
                // Its hand size applies again: draw up at once.
                let controller = self.state.card_controller(c);
                self.draw_up(controller);
            }
        }
    }

    /// The prey paying `item`'s contest for the active Methuselah: a card
    /// of theirs in play chose it (Thanks for the Donation), the prey read
    /// as it is paid.
    pub(crate) fn contest_paid_by_prey(&self, item: Contest) -> Option<crate::ids::SeatId> {
        let st = &self.state;
        let s = st.active;
        st.in_play_layers()
            .any(|l| {
                let c = &st.cards[l.source.index()];
                l.modifier == crate::cards::Modifier::ContestCostPaidByPrey
                    && st.card_controller(l.source) == s
                    && match item {
                        Contest::Card(m) => c.chosen.contains(&m),
                        Contest::Library(id) => c.chosen_card.0 == Some(id),
                        Contest::Title(_) => false,
                    }
            })
            .then(|| st.prey(s))
            .filter(|&p| p != s)
    }

    /// Yield a contested card outside its upkeep (Praxis Solomon): burned,
    /// no burn from play (rules-qa 126.17); its rivals return at their
    /// next unlock phase (LSJ 20051105).
    pub(crate) fn yield_contest(&mut self, item: Contest) {
        match item {
            Contest::Card(m) => self.burn_minion(m),
            // Political Seizure: the seized card's last copy yielded, the
            // seizure burns and its player takes the card, face up.
            Contest::Library(c) if self.seizer_of(c).is_some() => {
                let by = self.seizer_of(c).expect("a seizer");
                self.seize(c, by);
            }
            Contest::Library(c) => self.burn_card_in_play(c),
            Contest::Title(m) => {
                self.set_title_contested(m, false);
                self.lose_title(m);
            }
        }
    }

    /// Pay or yield one contest. Returns true when the active Methuselah
    /// paid themselves to 0: ousted, the turn has passed.
    pub(crate) fn settle_contest(&mut self, item: Contest, pay: bool) -> bool {
        let s = self.state.active;
        // Thanks for the Donation: a short prey pays all, is ousted, and the
        // card is yielded anyway (RTR 20010711).
        if let (true, Some(prey)) = (pay, self.contest_paid_by_prey(item)) {
            let cost = self.state.card_contest_cost(item) as i32;
            let has = self.state.seats[prey.index()].pool.max(0);
            let contest = Cause::Cost(Source::Rule(Rule::Contest));
            self.caused(contest, |e| {
                e.state.seats[prey.index()].lose_pool(cost.min(has))
            });
            if has < cost {
                self.oust(prey);
                self.yield_contest(item);
            } else if self.state.seats[prey.index()].pool == 0 {
                self.oust(prey);
            }
            return self.state.seats[s.index()].ousted;
        }
        match (item, pay) {
            // Olugbenga: blood as pool, chosen as it is paid.
            (Contest::Card(m), true) if !self.contest_blood_sources(m).is_empty() => {
                let left = self.state.card_contest_cost(item);
                self.interrupts
                    .push(crate::draws::Interrupt::ContestPayment {
                        seat: s,
                        minion: m,
                        left,
                    });
                return false;
            }
            (Contest::Card(_) | Contest::Library(_), true) => {
                let cost = self.state.card_contest_cost(item) as i32;
                let contest = Cause::Cost(Source::Rule(Rule::Contest));
                self.caused(contest, |e| e.state.seats[s.index()].lose_pool(cost));
            }
            (Contest::Title(m), true) => {
                let cost = self.state.title_contest_cost(m);
                let contest = Cause::Cost(Source::Rule(Rule::Contest));
                self.caused(contest, |e| e.state.lose_blood(m, cost));
            }
            // Yielded: burned with everything on it (not ready: no "ready
            // minion burned" rider), a card counters and all.
            (_, false) => self.yield_contest(item),
        }
        if self.state.seats[s.index()].pool == 0 {
            return self.oust_and_pass(s);
        }
        false
    }

    /// The Political Seizure in play contesting card `c`, of another
    /// Methuselah, and no other copy of `c` contested with it.
    pub(crate) fn seizer_of(&self, c: CardId) -> Option<CardId> {
        let st = &self.state;
        let mine = st.card_controller(c);
        let others = st
            .library_rivals(c)
            .into_iter()
            .any(|r| st.cards[r.index()].contests_as.0.is_none());
        if others {
            return None;
        }
        (0..st.cards.len()).map(|i| CardId(i as u32)).find(|&s| {
            let k = &st.cards[s.index()];
            k.in_play
                && !k.out_of_play
                && k.contests_as.0 == Some(c)
                && st.card_controller(s) != mine
        })
    }

    /// Political Seizure: `by` burned, its controller takes `c` face up
    /// (LSJ 19970703: "untapped"), its choices re-made (LSJ 20030120).
    pub(crate) fn seize(&mut self, c: CardId, by: CardId) {
        let to = self.state.card_controller(by);
        self.state.cards[by.index()].contests_as.0 = None;
        self.burn_card_in_play(by);
        let card = &mut self.state.cards[c.index()];
        card.contested = false;
        card.locked = false;
        self.give_card_control(c, to);
        let rivals = self.state.library_rivals(c);
        if !rivals.is_empty() {
            self.state.cards[c.index()].contested = true;
        }
    }

    /// The vampires whose blood may pay the contest of vampire `m` as pool
    /// (Olugbenga: "the blood on that vampire or on Olugbenga"): with
    /// an uncontested Olugbenga of its controller's (his text, ready or
    /// torpid), `m` and each such Olugbenga, those with blood.
    pub(crate) fn contest_blood_sources(&self, m: MinionId) -> Vec<MinionId> {
        let st = &self.state;
        let s = st.minions[m.index()].owner;
        if !st.minions[m.index()].is_vampire() {
            return Vec::new();
        }
        let olugbengas: Vec<MinionId> = st
            .minions_of(s)
            .filter(|&o| {
                let v = &st.minions[o.index()];
                !v.contested
                    && st.printed_mod(
                        o,
                        crate::cards::Stat::ContestPaidWithBlood,
                        crate::state::PrintedCtx::default(),
                    ) > 0
            })
            .collect();
        if olugbengas.is_empty() {
            return Vec::new();
        }
        let mut out: Vec<MinionId> = std::iter::once(m).chain(olugbengas).collect();
        out.dedup();
        out.retain(|&v| st.minions[v.index()].blood > 0);
        out
    }

    /// A copy of a unique vampire entering play while another Methuselah has
    /// one: every copy is contested (face down, out of play), but one in play
    /// removed as it leaves (Sonja Blue).
    pub(crate) fn enter_card_contest(&mut self, m: MinionId) {
        // Illusions of the Kindred: no contest, no Jimmy Dunn burn (LSJ
        // 19991110, LSJ 20100213).
        if self.state.illusions.0.contains(&m) {
            return;
        }
        // Jimmy Dunn: the copy already in play burns instead (any
        // Methuselah's; the newcomer's controller does not burn it, LSJ
        // 19990719).
        if self.state.printed_mod(
            m,
            crate::cards::Stat::NeverContested,
            crate::state::PrintedCtx::default(),
        ) > 0
        {
            let name = self.state.minions[m.index()].name();
            let firsts: Vec<MinionId> = (0..self.state.minions.len())
                .map(|i| MinionId(i as u32))
                .filter(|&o| {
                    let v = &self.state.minions[o.index()];
                    o != m
                        && v.in_play
                        && !v.out_of_play
                        && v.name() == name
                        && !self.state.illusions.0.contains(&o)
                })
                .collect();
            // Burned by the rule, not by the acting minion (LSJ 19990719):
            // kept out of the action's burns.
            let burned = self.action.as_ref().map(|a| a.burned_owners.len());
            let card_burned = self.card_burns.as_ref().map(Vec::len);
            self.lost_together(|e| {
                for o in firsts {
                    if !e.ask_burn(o, crate::control::BurnThen::Uncontested) {
                        e.burn_minion_now(o);
                    }
                }
            });
            if let (Some(a), Some(n)) = (self.action.as_mut(), burned) {
                a.burned_owners.truncate(n);
            }
            if let (Some(b), Some(n)) = (self.card_burns.as_mut(), card_burned) {
                b.truncate(n);
            }
            return;
        }
        let rivals = self.state.card_rivals(m);
        if !rivals.is_empty() {
            self.set_card_contest(m, true);
            for r in rivals {
                // Sonja Blue: the copy in play leaves it as the contest
                // starts, removed, the incoming copy contested still (LSJ
                // 20070829-2); a two-player contest leaves it in play.
                if self.state.format != crate::state::Format::TwoPlayer
                    && self.removed_on_leaving(r)
                {
                    self.remove_from_game(r);
                } else {
                    self.set_card_contest(r, true);
                }
            }
        }
    }

    /// `m` put out of play with its cards (Descent into Darkness): it
    /// leaves its contests until it returns (LSJ 20080816, rules-qa
    /// 78.54); a rival left alone is uncontested.
    pub(crate) fn leave_contests(&mut self, m: MinionId) {
        for r in self.state.card_rivals(m) {
            self.set_card_contest(m, false);
            if self.state.card_rivals(r).iter().all(|&o| o == m) {
                self.set_card_contest(r, false);
                self.enter_title_contest(r);
            }
        }
        if self.state.minions[m.index()].title_contested {
            self.set_title_contested(m, false);
            for r in self.state.title_rivals(m) {
                if self.state.title_rivals(r).is_empty() {
                    self.set_title_contested(r, false);
                    self.title_became_effective(r, crate::crypt::Title::None);
                }
            }
        }
    }

    /// A minion's card contest: a crypt card's in a two-player game stays
    /// in play and usable (`Minion::contested_in_play`), else face down
    /// and out of play.
    fn set_card_contest(&mut self, m: MinionId, contested: bool) {
        if contested {
            self.state.minions[m.index()].was_contested = crate::state::Unhashed(true);
        }
        let crypt_card = matches!(
            self.state.minions[m.index()].kind,
            crate::state::MinionKind::Vampire(_)
                | crate::state::MinionKind::Imbued(_)
                | crate::state::MinionKind::CryptAlly(_)
        );
        if self.state.format == crate::state::Format::TwoPlayer && crypt_card {
            self.state.minions[m.index()].contested_in_play = contested;
        } else {
            self.set_minion_contested(m, contested);
        }
    }

    /// A minion's card contest state; an ally's card in play follows it
    /// (face down and out of play with it: its text does not apply), and
    /// so do the cards on it, unless it is out of play already (rules-qa
    /// 83.1).
    fn set_minion_contested(&mut self, m: MinionId, contested: bool) {
        // Righteous Aura etc. burn before the vampire leaves the ready
        // region into a contest (ANK 20180511-1; rules-qa 80.20).
        if contested && self.state.minions[m.index()].ready() {
            self.by_left_ready(m);
        }
        // Out of play, temporary control broken: face down to its permanent
        // controller (advanced rules §6.4.1; LSJ 20030305).
        if let Some(back) = self.state.minions[m.index()]
            .temp_from()
            .filter(|_| contested)
        {
            self.return_temporary(m.index(), back);
            if !self.state.minions[m.index()].in_play {
                return;
            }
        }
        self.state.minions[m.index()].contested = contested;
        if let Some(id) = self.state.minions[m.index()].ally_id() {
            self.state.cards[id.index()].contested = contested;
        }
        if !self.state.minions[m.index()].out_of_play {
            if contested {
                self.cards_out_with(m, None);
            } else {
                self.cards_back_with(m);
            }
        }
    }

    /// The cards on `m` but `except` out of play with it (Descent into
    /// Darkness, a contest): each leaves its own contest until it returns,
    /// a rival left alone uncontested (advanced rules §1.13.3, rules-qa
    /// 83.1).
    pub(crate) fn cards_out_with(&mut self, m: MinionId, except: Option<CardId>) {
        let on: Vec<CardId> = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| Some(c) != except)
            .filter(|&c| {
                let card = &self.state.cards[c.index()];
                card.in_play && card.host == Some(m)
            })
            .collect();
        for &c in &on {
            self.state.cards[c.index()].out_of_play = true;
        }
        for c in on {
            let card = &self.state.cards[c.index()];
            if !card.contested || !contests_as_card(card) {
                continue;
            }
            self.state.cards[c.index()].contested = false;
            for r in self.state.library_rivals(c) {
                if self.state.library_rivals(r).is_empty() {
                    self.state.cards[r.index()].contested = false;
                }
            }
        }
    }

    /// The cards out of play with `m` back in play, unlocked (LSJ
    /// 20060908; advanced rules §6.4.1), each in its contests again.
    pub(crate) fn cards_back_with(&mut self, m: MinionId) {
        let back: Vec<CardId> = (0..self.state.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                let card = &self.state.cards[c.index()];
                card.in_play && card.host == Some(m) && card.out_of_play
            })
            .collect();
        for &c in &back {
            let card = &mut self.state.cards[c.index()];
            card.out_of_play = false;
            card.locked = false;
        }
        for c in back {
            self.enter_library_contest(c);
        }
    }

    /// A unique library card entering play while another Methuselah has a
    /// copy: every copy is contested (rulebook "Contested Cards"), once
    /// the card's own entry effects have resolved (spec §1.13.2).
    pub(crate) fn enter_library_contest(&mut self, id: CardId) {
        // Horrid Reality's weapon: no contest, either way.
        if std::mem::take(&mut self.uncontested_entry) {
            self.state.uncontesting.0.push(id);
            return;
        }
        let card = self.state.cards[id.index()].card;
        if !LIBRARY[card as usize].labels.contains(&Label::Unique) {
            return;
        }
        // A unique title card contests as a card first: face down, its
        // title is not claimed, so no title contest (rules-qa 19.1).
        let rivals = self.state.library_rivals(id);
        // San Nicolás de los Servitas: the copy that would contest is
        // burned instead (LSJ 2006-10-16).
        if !rivals.is_empty()
            && crate::cards::lookup(card).is_some_and(|d| {
                d.modes.iter().any(|md| {
                    md.effects
                        .contains(&crate::cards::Effect::IncomingCopyBurns)
                })
            })
        {
            self.burn_card_in_play(id);
            return;
        }
        if !rivals.is_empty() {
            self.state.cards[id.index()].contested = true;
            for r in rivals {
                self.state.cards[r.index()].contested = true;
            }
        }
    }

    /// A vampire (re-)entering play, or gaining a title, whose unique title
    /// is already claimed: the title is contested for every claimant.
    pub(crate) fn enter_title_contest(&mut self, m: MinionId) {
        if !self.state.minions[m.index()].present()
            || self.state.claimed_title(m) == crate::crypt::Title::None
        {
            return;
        }
        let rivals = self.state.title_rivals(m);
        if rivals.is_empty() {
            return;
        }
        // Victor Pelletier: "if his title would be contested, he
        // immediately yields instead of contesting"; a vampire under two No
        // Confidence too (LSJ 20080602).
        let yields = |e: &Self, v: MinionId| {
            e.state.printed_mod(
                v,
                crate::cards::Stat::YieldsTitleInsteadOfContest,
                crate::state::PrintedCtx::default(),
            ) > 0
                || e.state.title_benefit_lost(v)
        };
        if yields(self, m) {
            self.lose_title(m);
            return;
        }
        let rivals: Vec<MinionId> = rivals
            .into_iter()
            .filter(|&r| {
                let y = yields(self, r);
                if y {
                    self.lose_title(r);
                }
                !y
            })
            .collect();
        if !rivals.is_empty() {
            self.set_title_contested(m, true);
            for r in rivals {
                self.set_title_contested(r, true);
            }
        }
    }

    /// A vampire's title contest state; its title card, if any, follows it
    /// (face down and out of play: its abilities are suspended).
    fn set_title_contested(&mut self, m: MinionId, contested: bool) {
        // The card found while the flag still shows it: a contested card is
        // found only while its vampire's title is contested.
        let card = self.state.title_card_on(m).map(|(id, _)| id);
        self.state.minions[m.index()].title_contested = contested;
        if let Some(id) = card.or_else(|| self.state.title_card_on(m).map(|(id, _)| id)) {
            self.state.cards[id.index()].contested = contested;
        }
    }

    /// Vampire `m` loses the title it claims: its card burned, else a
    /// granted title gone, else its printed title lost for the game.
    pub(crate) fn lose_title(&mut self, m: MinionId) {
        if let Some((id, _)) = self.state.title_card_on(m) {
            self.state.cards[id.index()].contested = false;
            self.burn_card_in_play(id);
        } else if self.state.minions[m.index()].granted_title.is_some() {
            self.state.minions[m.index()].granted_title = None;
        } else {
            self.state.minions[m.index()].title_lost = true;
        }
    }

    /// Vampire `m` yields its contested title outside the unlock phase
    /// (Ephor): as a yield in upkeep, its rivals' claims return free.
    pub(crate) fn yield_title(&mut self, m: MinionId) {
        self.set_title_contested(m, false);
        self.lose_title(m);
    }

    /// `thief` steals the title `from` holds, its card burned (Valerius,
    /// rules-qa 19.6).
    pub(crate) fn steal_title(&mut self, thief: MinionId, from: MinionId) {
        let title = self.state.title_of(from);
        // A thief who cannot gain it (Persona Non Grata) takes nothing: the
        // steal is that gain, a legal no-op.
        if title == crate::crypt::Title::None || !self.state.may_gain_title(thief, title) {
            return;
        }
        self.lose_title(from);
        self.gain_title(thief, title, None);
    }

    /// Vampire `m` gains `title`, from `card` or without one (Valerius),
    /// losing any title it had (rulebook "Vampiric Sects": one title).
    pub(crate) fn gain_title(
        &mut self,
        m: MinionId,
        title: crate::crypt::Title,
        card: Option<CardId>,
    ) {
        // Persona Non Grata: a title gained without a card is a legal no-op;
        // a title card is masked from its bearer where it is played or
        // moved (`GameState::may_gain_title`).
        if card.is_none() && !self.state.may_gain_title(m, title) {
            return;
        }
        // The title held before, the gained card already on it set aside.
        let before = match card.filter(|c| self.state.cards[c.index()].in_play) {
            Some(c) => {
                self.state.cards[c.index()].in_play = false;
                let t = self.state.title_of(m);
                self.state.cards[c.index()].in_play = true;
                t
            }
            None => self.state.title_of(m),
        };
        let old = self
            .state
            .title_card_on(m)
            .map(|(id, _)| id)
            .filter(|&id| Some(id) != card);
        if self.state.minions[m.index()].title_contested {
            self.set_title_contested(m, false);
        }
        if let Some(id) = old {
            self.burn_card_in_play(id);
        }
        let v = &mut self.state.minions[m.index()];
        v.title_lost = true;
        v.granted_title = if card.is_some() { None } else { Some(title) };
        self.enter_title_contest(m);
        if !self.state.minions[m.index()].title_contested {
            self.title_became_effective(m, before);
        }
    }

    /// `m` now holds its claimed title, uncontested: its printed
    /// `HostGainsTitle` riders (Damaskenos; a contested gain makes no holder,
    /// rules-qa 76.3).
    pub(crate) fn title_became_effective(&mut self, m: MinionId, before: crate::crypt::Title) {
        if !self.state.minions[m.index()].present() {
            return;
        }
        let title = self.state.claimed_title(m);
        // "Becomes an archbishop": not already one (LSJ 20031117).
        let now = self.state.title_of(m);
        let mut classes: Vec<crate::cards::TitleClass> = Vec::new();
        for r in
            crate::cards::vampire_of(&self.state.minions[m.index()]).map_or(&[][..], |d| d.riders)
        {
            if let crate::cards::Hook::HostBecomesTitled(c) = r.hook {
                if c.matches(now) && !c.matches(before) && !classes.contains(&c) {
                    classes.push(c);
                }
            }
        }
        let became: Vec<&'static crate::cards::Rider> = classes
            .into_iter()
            .flat_map(|c| self.printed_riders(m, crate::cards::Hook::HostBecomesTitled(c), None))
            .collect();
        for r in became {
            for &e in r.effects {
                match e {
                    crate::cards::Effect::PreyReadyTitledBurnBlood { title, n } => {
                        let prey = self.state.prey(self.state.minions[m.index()].owner);
                        let ready: Vec<MinionId> = self
                            .state
                            .minions_of(prey)
                            .filter(|&v| {
                                let x = &self.state.minions[v.index()];
                                x.ready() && x.is_vampire() && title.matches(self.state.title_of(v))
                            })
                            .collect();
                        let by = Cause::Effect(Source::Minion(m));
                        for v in ready {
                            self.caused(by, |e| e.state.burn_blood(v, n));
                        }
                    }
                    other => unreachable!("not a title-class rider effect: {other:?}"),
                }
            }
        }
        for r in self.printed_riders(m, crate::cards::Hook::HostGainsTitle(title), None) {
            for &e in r.effects {
                match e {
                    crate::cards::Effect::ReadyOfClanBurnBlood { clan, n } => {
                        let ready: Vec<MinionId> = (0..self.state.minions.len())
                            .map(|i| MinionId(i as u32))
                            .filter(|&v| {
                                let x = &self.state.minions[v.index()];
                                x.in_play && x.ready() && x.is_vampire() && x.clan() == Some(clan)
                            })
                            .collect();
                        let by = Cause::Effect(Source::Minion(m));
                        for v in ready {
                            self.caused(by, |e| e.state.burn_blood(v, n));
                        }
                    }
                    other => unreachable!("not a title-gained rider effect: {other:?}"),
                }
            }
        }
    }
}

/// A card in play whose `contested` is its own library contest: not an
/// ally's card (contested as its minion) nor a non-unique title card
/// (contested as its vampire's title, rules-qa 19.1).
pub(crate) fn contests_as_card(c: &crate::state::CardInPlay) -> bool {
    c.body.is_none()
        && (c.represented_title().is_none()
            || LIBRARY[c.card as usize].labels.contains(&Label::Unique))
}
