//! Referendums (rulebook "The Referendum"): terms (rules-qa 3.5), polling
//! (vote sources per rules-qa 1.1; card plays as commitments, DESIGN §4.2),
//! tally. The blood hunt has no cards and no terms
//! (rulebook "The Blood Hunt"). The context sits on the engine so plays
//! resolved from the as-played stack can modify it.

use crate::actions::Outcome;
use crate::cards::{self, Points, RefEffect, ReferendumDef, Term, Window};
use crate::crypt::{Sect, CRYPT};
use crate::decision::{Choice, DecisionRequest, WindowLabel};
use crate::game::{Engine, Flow};
use crate::ids::{MinionId, SeatId};
use crate::library::{CardType, LIBRARY};
use crate::notes::{self, Cause, Rule};
use crate::plays::{HookAt, ModeLayers};
use crate::state::{title_votes, ActionId, CardId, Expiry, TimedStat, UncontrolledSlot};
use crate::window::{OrderedWindow, PollingWindow};

enum PollingPost {
    None,
    Play(u8, u8, Option<MinionId>, cards::Target, SeatId),
    EdgeBurned(SeatId),
    Replace(SeatId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    /// Called automatically after a diablerie; passes: the diablerist is
    /// burned.
    BloodHunt { diablerist: MinionId },
    /// Called by a political action (part of its resolution).
    Political,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefStep {
    Terms,
    Polling,
    /// Passed, but the chosen Methuselah's pool falls short of the points
    /// allocated from it (Parity Shift): the caller re-allocates what there
    /// is within the terms (LSJ 20010606).
    Shortfall {
        points: u8,
    },
    /// Passed: each Methuselah in `terms.pending`, clockwise from the
    /// acting one, can choose a ready vampire they control, in the open
    /// (Ancient Influence, Reins of Power; rules-qa 49.1).
    Choose,
}

/// A vote source (rules-qa 1.1): atomic, commits once, all its votes one
/// way. Methuselah ballots (the Edge, a political action card) are
/// independent of each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Vampire(MinionId),
    /// Votes printed on a vampire that it does not cast (Styles Margs).
    Printed(MinionId),
    /// A card's counters, a vote each, cast by no Methuselah (National
    /// Guard Support): its record's seat is its controller's.
    Counters(crate::state::CardId),
    Edge(SeatId),
    Card(SeatId),
    /// Votes a card in play gives its Methuselah (Ventrue Headquarters).
    InPlay(crate::state::CardId),
    /// Votes a Methuselah got for a pool burned (Business Pressure): one
    /// record per pool, each its own side.
    Pool(SeatId),
    /// Votes an event in play adds, cast by no Methuselah (Urban Jungle):
    /// its record's seat is its controller's.
    Event(crate::state::CardId),
    /// Votes the calling card gives a Methuselah, cast on a side of their
    /// choosing (Trumped-Up Charges).
    Granted(SeatId),
}

/// Business Pressure resolving: in turn, clockwise from its player, each
/// Methuselah burns one pool for votes on a side, or passes; the card
/// resolves once all have passed in a row (give and take, RTR 19960530;
/// rules-qa 51.5 superseded).
#[derive(Clone, Debug)]
pub struct Pressure {
    /// The card's player: `own` votes a pool; the others `per`.
    pub player: SeatId,
    pub per: u8,
    pub own: u8,
    /// The Methuselah whose turn it is.
    pub turn: SeatId,
    /// Passes in a row.
    pub passes: usize,
}

impl Pressure {
    /// The votes `seat` gets for each pool it burns.
    pub fn rate(&self, seat: SeatId) -> u8 {
        if seat == self.player {
            self.own
        } else {
            self.per
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoteRecord {
    pub source: Source,
    pub seat: SeatId,
    pub favor: bool,
    pub n: u8,
    /// Canceled by an abstention (Scalpel Tongue): not tallied.
    pub canceled: bool,
    /// The source's ballots in the prisci sub-referendum, on the same side
    /// (rulebook "The Prisci Block"): a priscus casting's, and printed ones
    /// (Gratiano's, title or not: LSJ 20040519).
    pub ballots: u8,
}

impl VoteRecord {
    /// Cast by its record's Methuselah: not a card's own votes (National
    /// Guard Support's counters, Urban Jungle).
    pub fn by_methuselah(&self) -> bool {
        !matches!(self.source, Source::Counters(_) | Source::Event(_))
    }
}

/// What a per-count vote source counts, read again wherever its record's
/// votes are read, the tally included: a count changed during the polling
/// changes its votes (owner, 2026-11-19, overturning rules-qa 124.27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveCount {
    /// The seat's ready vampires of the sect (Aisha az-Zahra).
    ReadySect(SeatId, crate::crypt::Sect),
    /// The counters on the card while in play (Powerbase: Madrid).
    Counters(crate::state::CardId),
    /// The seat's ready vampires of the clan (Bastille Opera House).
    ReadyClan(SeatId, &'static str),
    /// n per Red List minion in play (Trumped-Up Charges).
    RedList(u8),
    /// The vampire's printed per-count votes (Ayo Igoli, Gerald Windham,
    /// Carter Vanderweyden, Xeper).
    Printed(MinionId),
}

/// A per-count source's votes in the record of `source`: `cast` counted
/// in its `n`, the count read again replacing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LiveVotes {
    pub source: Source,
    pub count: LiveCount,
    pub cast: i32,
}

/// A recipient of referendum points: a Methuselah, or a card in play
/// (Revolutionary Council's locations and equipment).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Seat(SeatId),
    Card(crate::state::CardId),
}

/// An allocation of points under way (`Engine::allocation`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Allocation {
    /// Points still to allocate: all of them, in the end.
    pub points: u8,
    /// Recipients still to allocate to, in the order the decisions ask.
    pub recipients: Vec<Recipient>,
    /// At most this many to each (a shortfall: what the terms gave), in
    /// `recipients` order; `None`: no cap.
    pub caps: Vec<Option<u8>>,
    /// How many of `recipients` must get at least 1 point (the terms'
    /// minimum of Methuselahs, less those given points already).
    pub min_nonzero: u8,
}

/// Terms under construction (rulebook "The Referendum" step 1).
#[derive(Clone, Debug, Default)]
pub struct TermsState {
    /// Index of the term being chosen.
    pub term: usize,
    /// How many minions the terms before the current one chose: a
    /// distribution's own picks follow them (Public Vilification).
    pub term_start: usize,
    /// Points allocated so far, in allocation order.
    pub alloc: Vec<(SeatId, u8)>,
    /// Seats still to allocate for the current `Allocate` (or shortfall)
    /// step.
    pub pending: Vec<SeatId>,
    /// Chosen Methuselahs (`ChooseSeats`).
    pub seats: Vec<SeatId>,
    /// The chosen Methuselah (`ChooseSeat`).
    pub chosen: Option<SeatId>,
    pub minions: Vec<MinionId>,
    pub clan: Option<&'static str>,
    /// Chosen cards in play (`ChooseCard`).
    pub cards: Vec<crate::state::CardId>,
    /// The number chosen (`ChooseNumber`).
    pub number: Option<u8>,
    /// Ash heap cards named (`ChooseAshCards`), by name.
    pub ash: Vec<u16>,
    /// Cards still to allocate points to, after the seats
    /// (`AllocatePerChosenWithCards`), and the points they got.
    pub card_pending: Vec<crate::state::CardId>,
    pub card_alloc: Vec<(crate::state::CardId, u8)>,
    /// The shortfall re-allocation, in allocation order.
    pub realloc: Vec<(SeatId, u8)>,
    /// The vampires the Methuselahs chose as it passed (`RefStep::Choose`).
    pub picks: Vec<(SeatId, MinionId)>,
    /// The weapons the Methuselahs kept as it passed (Peace Treaty).
    pub kept_cards: Vec<(SeatId, crate::state::CardId)>,
    /// The uncontrolled slots the Methuselahs chose as it passed (Might of
    /// the Camarilla).
    pub slot_picks: Vec<(SeatId, u8)>,
    /// The copy each contested card's chosen Methuselah yields
    /// (`ChooseYielderPerContest`).
    pub yields: Vec<(crate::game::Contest, SeatId)>,
}

#[derive(Clone, Debug)]
pub struct ReferendumCtx {
    pub kind: RefKind,
    /// The acting Methuselah (political) or the diablerist's controller.
    pub caller: SeatId,
    /// The vampire calling it (a political action's acting minion).
    pub calling: Option<MinionId>,
    pub def: Option<&'static ReferendumDef>,
    pub step: RefStep,
    pub window: PollingWindow,
    pub records: Vec<VoteRecord>,
    /// The per-count sources among the records' votes.
    pub live: Vec<LiveVotes>,
    /// Vote bonuses granted to vampires that have not cast yet.
    pub bonus: Vec<(MinionId, u8)>,
    /// Unexpected Coalition's vampire, and the clan voting with it.
    pub coalition: Vec<(MinionId, &'static str, Vec<MinionId>)>,
    /// Vote grants in force this referendum (the calling card's, all
    /// Methuselahs'; a card in play's, its Methuselah's), read live.
    pub grants: Vec<(Option<SeatId>, cards::VoteGrant)>,
    /// Vampires forced to abstain: they cast nothing more.
    pub abstaining: Vec<MinionId>,
    /// Vampires whose bonus votes are against the referendum (Protected
    /// District): they can only cast against.
    pub forced_against: Vec<MinionId>,
    /// The votes against a card gave each vampire (Protected District):
    /// not counted once it is forced to vote in favor (LSJ 20031115).
    pub against_only: Vec<(MinionId, u8)>,
    /// Only vampires of these clans cast votes or ballots in favor, if any
    /// (Warding the Beast [VAL]'s blood hunt).
    pub favor_only_clans: &'static [&'static str],
    /// The votes and ballots vampires with these titles cast in favor are
    /// ignored at the tally (Overseer).
    pub favor_ignored: &'static [cards::TitleClass],
    /// The vampires that forced another's cast this referendum (Mustafa's
    /// Toreador: once each, "during the polling step").
    pub forcers: Vec<MinionId>,
    /// Vampires not cast yet whose votes a change set to a side: they cast
    /// on it only, if they cast (Kindred Manipulation; RTR 19991001).
    pub sides_set: Vec<(MinionId, bool)>,
    /// Blood each vampire casting against burns at the tally (Cheval de
    /// Bataille).
    pub blood_against: u8,
    /// Vampires whose votes are doubled at the tally (Hall of Hades' Court
    /// [TEM]): a multiplier played on them.
    pub doubled: Vec<MinionId>,
    /// Vampires whose side feeds its voters `gain` blood and bleeds the
    /// other side's `burn` at the tally (Madrigal [MEL]).
    pub side_blood: Vec<(MinionId, u8, u8)>,
    /// Methuselahs who used their one political-action-card vote.
    pub card_voted: Vec<SeatId>,
    /// Only vampires of this sect vote (Closed Session, Fall of the
    /// Camarilla's ban, Private Audience, Cardinal Benediction).
    pub only_sect: Option<Sect>,
    /// The vampire that played Closed Session as a Camarilla vampire,
    /// voting under its bar (`cards::plays_as_camarilla`).
    pub only_sect_caller: Option<MinionId>,
    /// Vampires of this sect do not vote (Bruce de Guy).
    pub barred_sect: Option<Sect>,
    /// Votes each non-Camarilla vampire loses (Camarilla Conclave), but
    /// the vampire a reaction does not affect (Perfect Clarity).
    pub penalties: Vec<(cards::Penalized, u8, Option<MinionId>)>,
    /// Business Pressure's round under way: the polling step waits on it.
    pub pressure: Option<Pressure>,
    /// Passes automatically, the polling step skipped (Día de los Muertos):
    /// nothing "during the polling step" or "during a referendum" is
    /// played, a margin it passed by is none (LSJ 19980107).
    pub auto_pass: bool,
    /// A political referendum's opening stage, before the polling proper:
    /// the cards usable "before any votes" (Confusion of the Eye [OBF],
    /// Fakir al Sidi) and nothing else, no vote, in the action's normal
    /// sequencing, the acting Methuselah first (rules-qa 64.12).
    pub pre_vote: Option<OrderedWindow>,
    /// Made to fail (Yoruba Shrine): no tally.
    pub forced_fail: bool,
    /// Corrupted minions cast no votes or ballots (Velvet Tongue [SER]).
    pub corrupted_barred: bool,
    /// Malkavian Rider Clause: the players whose next referendum passes
    /// automatically if this one passes.
    pub rider_clauses: Vec<SeatId>,
    /// Scorn of Adonis: pool burned at the tally by each Methuselah who
    /// cast against (one per Scorn).
    pub scorn: u8,
    /// Bribes: the Methuselahs who played one, a copy each, and its pool.
    pub bribes: Vec<(SeatId, u8)>,
    /// Rant!: damage to the acting vampire if this referendum fails.
    pub fail_damage: Vec<(MinionId, u8)>,
    /// Elder Kindred Network: the caller's pool burn if this referendum
    /// fails, (base, per vote it failed by), one per copy.
    pub fail_pool: Vec<(u8, u8)>,
    /// Disarming Presence: (its player, sparing their vampires) — each
    /// vampire casting locks.
    pub lock_casters: Vec<(SeatId, bool)>,
    /// Treachery [PRE]: pool burned at the tally by each Methuselah but the
    /// caller's controller with a cast in favor, one per copy.
    pub favor_penalty: Vec<u8>,
    /// Loyalist: (its player, its vampire, up to, the acting vampire's sect)
    /// — blood moved if this referendum fails.
    pub fail_moves: Vec<(SeatId, MinionId, u8, crate::crypt::Sect)>,
    /// Aura of Invincibility: cards put on the calling vampire if this
    /// referendum passes, from the ash heap.
    pub place_if_passes: Vec<crate::combat::Held>,
    /// King's Favor: the card, its voter's, entering play with this layer
    /// if the referendum passes by no more than the votes that vampire cast
    /// in favor.
    pub narrow_pass: Vec<(crate::combat::Held, cards::Modifier)>,
    /// Poison Pill: the Methuselahs whose pool lost to the referendum's
    /// effect the acting vampire's controller loses as well.
    pub poison: Vec<SeatId>,
    pub terms: TermsState,
    pub canceled: bool,
    /// A term had no legal choice when its turn came (Parity Shift with no
    /// Methuselah left with more pool): the action fizzles, no referendum
    /// is held (rules-qa 43.1).
    pub fizzled: bool,
    /// Abilities used this referendum (`Limit::PerReferendum`).
    pub abilities_used: Vec<(cards::AbilitySource, u8)>,
    /// Those used by each minion (`Limit::PerReferendumEachUser`).
    pub user_uses: Vec<(cards::AbilitySource, u8, MinionId)>,
    /// The title the calling political action card represents (Praxis
    /// Seizure), for `title_given`.
    pub card_title: Option<crate::crypt::Title>,
    /// Tallied, a choice at the tally waiting before the effects
    /// (Terrifisto): the effects follow it as the referendum advances.
    pub tallied: bool,
    /// The sources used by each Methuselah (`Limit::PerReferendumEachSeat`).
    pub seat_uses: Vec<(cards::AbilitySource, SeatId)>,
}

impl ReferendumCtx {
    /// A blood hunt referendum: after a diablerie, or called by a political
    /// action on a chosen minion (Veles' Hunt).
    pub fn is_blood_hunt(&self) -> bool {
        matches!(self.kind, RefKind::BloodHunt { .. })
            || self
                .def
                .is_some_and(|d| d.effect == RefEffect::BloodHuntChosen)
    }

    /// The minion a blood hunt referendum is called on: the diablerist, or
    /// the one chosen in the terms once chosen.
    pub fn blood_hunt_on(&self) -> Option<MinionId> {
        match self.kind {
            RefKind::BloodHunt { diablerist } => Some(diablerist),
            RefKind::Political if self.is_blood_hunt() => self.terms.minions.first().copied(),
            RefKind::Political => None,
        }
    }

    /// The side a vote change set for `m` before it cast (Kindred
    /// Manipulation).
    pub fn side_set(&self, m: MinionId) -> Option<bool> {
        self.sides_set
            .iter()
            .find(|&&(x, _)| x == m)
            .map(|&(_, favor)| favor)
    }

    /// `m` cannot cast in favor: its bonus votes forced against (Protected
    /// District), its votes changed against (Kindred Manipulation), or not
    /// of the clans Warding the Beast [VAL] allows.
    pub fn barred_favor(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        self.forced_against.contains(&m)
            || self.side_set(m) == Some(false)
            || self.clan_barred_favor(st, m)
    }

    /// Not of the clans Warding the Beast [VAL] allows in favor: the one
    /// bar a move at the tally keeps (Astrid Thomas). A force against is
    /// silenced instead (LSJ 20031115), a side set is a change her later
    /// one overrides (advanced rules §3.7.6.3, LSJ 20090304-2).
    fn clan_barred_favor(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        !self.favor_only_clans.is_empty()
            && !st.minions[m.index()]
                .clan()
                .is_some_and(|c| self.favor_only_clans.contains(&c))
    }

    /// The title a vampire gets if this referendum passes (Jezebelle's "to
    /// declare a prince"), the chosen vampire's read live.
    pub fn title_given(&self, st: &crate::state::GameState) -> Option<crate::crypt::Title> {
        match self.def?.effect {
            RefEffect::CallerTitle(t) => Some(t),
            RefEffect::PutOnCaller { .. } | RefEffect::PutOnChosen { .. } => self.card_title,
            RefEffect::CallerContestsChosenTitle => {
                self.terms.minions.first().map(|&m| st.title_of(m))
            }
            RefEffect::ChosenPrinceLosesCityToChosen => match self.terms.minions.get(1) {
                Some(&m) => match st.title_of(m) {
                    crate::crypt::Title::Prince(c) => Some(crate::crypt::Title::Archbishop(c)),
                    _ => None,
                },
                None => None,
            },
            _ => None,
        }
    }

    /// The votes record `r` stands for now: its per-count sources read
    /// again.
    pub fn n_of(&self, st: &crate::state::GameState, r: &VoteRecord) -> u32 {
        let delta: i32 = self
            .live
            .iter()
            .filter(|l| l.source == r.source)
            .map(|l| self.live_count(st, l.count) - l.cast)
            .sum();
        (r.n as i32 + delta).max(0) as u32
    }

    /// What `count` reads now.
    pub fn live_count(&self, st: &crate::state::GameState, count: LiveCount) -> i32 {
        let ready = |seat: SeatId, f: &dyn Fn(MinionId) -> bool| {
            st.minions_of(seat)
                .filter(|&m| st.minions[m.index()].ready() && f(m))
                .count() as i32
        };
        match count {
            LiveCount::ReadySect(seat, sect) => ready(seat, &|m| st.sect_of(m) == Some(sect)),
            LiveCount::ReadyClan(seat, clan) => {
                ready(seat, &|m| st.minions[m.index()].clan() == Some(clan))
            }
            LiveCount::Counters(c) => {
                let c = &st.cards[c.index()];
                if c.in_play {
                    c.counters as i32
                } else {
                    0
                }
            }
            LiveCount::RedList(per) => {
                per as i32
                    * (0..st.minions.len())
                        .map(|i| MinionId(i as u32))
                        .filter(|&k| st.minions[k.index()].present() && st.is_red_list(k))
                        .count() as i32
            }
            LiveCount::Printed(m) => st.printed_per_count(
                m,
                crate::cards::Stat::Votes,
                crate::state::PrintedCtx {
                    calling: self.calling,
                    referendum_title: self.title_given(st),
                    ..Default::default()
                },
            ),
        }
    }

    /// `source`'s votes now carry `count`, as read now (`cast`).
    pub(crate) fn track(&mut self, st: &crate::state::GameState, source: Source, count: LiveCount) {
        let cast = self.live_count(st, count);
        self.live.push(LiveVotes {
            source,
            count,
            cast,
        });
    }

    /// Vampire `m`'s record cast now: its printed per-count votes as read
    /// now; `turned` (cast again with what it stood for), every count
    /// joined to it too. A first cast keeps the counts joined before it:
    /// their bonus entered it as counted then.
    pub(crate) fn rebase(&mut self, st: &crate::state::GameState, m: MinionId, turned: bool) {
        let source = Source::Vampire(m);
        self.live
            .retain(|l| !(l.source == source && l.count == LiveCount::Printed(m)));
        if turned {
            let mut live = std::mem::take(&mut self.live);
            for l in live.iter_mut().filter(|l| l.source == source) {
                l.cast = self.live_count(st, l.count);
            }
            self.live = live;
        }
        self.track(st, source, LiveCount::Printed(m));
    }

    /// Votes a vampire can cast right now: its title (ready holder,
    /// uncontested) plus bonuses granted this referendum; none while
    /// abstaining, expelled, or barred by sect.
    pub fn votes_of(&self, st: &crate::state::GameState, m: MinionId) -> u8 {
        if !self.may_vote(st, m) {
            return 0;
        }
        let bonus: u8 = self
            .bonus
            .iter()
            .filter(|(b, _)| *b == m)
            .map(|(_, n)| *n)
            .sum();
        let granted: u8 = self
            .grants
            .iter()
            .filter(|(s, g)| {
                s.is_none_or(|s| st.minions[m.index()].owner == s) && g.voters.reach(st, m)
            })
            .map(|(_, g)| g.n)
            .sum();
        // Printed votes (Neserian) count only while ready, as title votes.
        let printed = st.printed_mod(
            m,
            crate::cards::Stat::Votes,
            crate::state::PrintedCtx {
                calling: self.calling,
                referendum_title: self.title_given(st),
                ..Default::default()
            },
        );
        // "Each non-priscus titled vampire gets -1 vote" (Eat the Rich).
        let rich = i32::from(
            self.def.is_some_and(|d| d.titled_minus)
                && !matches!(
                    st.title_of(m),
                    crate::crypt::Title::None | crate::crypt::Title::Priscus
                ),
        );
        // "Non-Anarch titles are worth -1 vote" (Fee Stake: Boston), netted
        // like every reduction: a priscus's title, worth none, takes a vote
        // gained later (ANK 20251125; rules-qa 90.3); a title card's "+1
        // vote during referendums they call".
        let title = st.title_of(m);
        let penalty = i32::from(
            self.def.is_some_and(|d| d.non_anarch_titles_minus)
                && !matches!(
                    title,
                    crate::crypt::Title::None | crate::crypt::Title::Baron(_)
                ),
        );
        // Rastacourere: "the vampire's title is worth 1 less vote", netted
        // as Fee Stake's; the prisci ballots untouched (LSJ 20041202).
        let penalty = penalty
            + if title == crate::crypt::Title::None {
                0
            } else {
                st.hosted(m)
                    .map(|l| match l.modifier {
                        crate::cards::Modifier::HostTitleVoteMinus(n) => n as i32,
                        _ => 0,
                    })
                    .sum()
            };
        let own_call = if self.calling == Some(m) {
            st.calling_votes(m)
        } else {
            0
        };
        // Skaald: the caller's clan.
        let calling = own_call + st.caller_clan_votes(m, self.calling);
        // "+1 vote after a Methuselah burns the Edge for a vote" (Tyler
        // McGill).
        let edge = if self.edge_burned() {
            st.printed_mod(
                m,
                crate::cards::Stat::VotesAfterEdgeBurned,
                crate::state::PrintedCtx::default(),
            )
        } else {
            0
        };
        let conclave: i32 = self
            .penalties
            .iter()
            .filter(|&&(p, _, spared)| p.reaches(st, m) && spared != Some(m))
            .map(|&(_, n, _)| n as i32)
            .sum();
        (title_votes(title) as i32 - penalty
            + st.clan_votes_in(m, self.kind == RefKind::Political)
            + st.host_votes(m)
            + st.lasting_votes(m)
            + bonus as i32
            + granted as i32
            + printed
            + calling
            + edge
            - conclave
            - rich)
            .max(0) as u8
    }

    pub(crate) fn may_vote(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        let v = &st.minions[m.index()];
        v.ready()
            && !v.is_expelled()
            && !self.abstaining.contains(&m)
            && !st.bears(m, crate::cards::Modifier::CastsNoVotes)
            && !(self.blood_hunt_on() == Some(m)
                && st.bears(m, crate::cards::Modifier::CastsNoVotesInBloodHuntOnBearer))
            && !st.minions[m.index()]
                .timed
                .iter()
                .any(|&(l, ..)| l == crate::cards::Lasting::CastsNoVotes)
            && !(self.corrupted_barred && v.corruption.iter().any(|&(_, n)| n > 0))
            // Printed on the calling vampire (Legba).
            && !self.calling.is_some_and(|c| {
                st.printed_mod(
                    m,
                    crate::cards::Stat::CastsNoVotesInCallersReferendum,
                    crate::state::PrintedCtx {
                        opponent: Some(c),
                        ..Default::default()
                    },
                ) > 0
            })
            && st.sect_of(m).is_some_and(|s| {
                (self.only_sect.is_none_or(|o| s == o) || self.only_sect_caller == Some(m))
                    && self.barred_sect != Some(s)
            })
    }

    /// The votes `m` casts on `favor`'s side: its votes, plus printed votes
    /// for that side (Jason "Son" Newberry's +2 against a blood hunt).
    pub fn votes_cast(&self, st: &crate::state::GameState, m: MinionId, favor: bool) -> u8 {
        if !self.may_vote(st, m) || !favor && self.barred_against(st, m) {
            return 0;
        }
        let blood_hunt = self.is_blood_hunt();
        let read = |stat| st.printed_mod(m, stat, crate::state::PrintedCtx::default());
        let mut side = 0;
        if blood_hunt {
            side += read(crate::cards::Stat::VotesInBloodHunt);
            if !favor {
                side += read(crate::cards::Stat::VotesAgainstBloodHunt);
            }
        }
        // Votes against only, uncounted in favor (a cast turned: LSJ
        // 20031115).
        let against_only: i32 = if favor {
            self.against_only
                .iter()
                .filter(|&&(x, _)| x == m)
                .map(|&(_, n)| n as i32)
                .sum()
        } else {
            0
        };
        (self.votes_of(st, m) as i32 + side - against_only).max(0) as u8
    }

    /// "Cannot cast votes or ballots against blood hunt referendums"
    /// (Troius), "against referendums called by a prince" (Samira).
    pub(crate) fn barred_against(&self, st: &crate::state::GameState, m: MinionId) -> bool {
        self.is_blood_hunt()
            && st.printed_mod(
                m,
                crate::cards::Stat::NoVotesAgainstBloodHunt,
                crate::state::PrintedCtx::default(),
            ) > 0
            || st.printed_mod(
                m,
                crate::cards::Stat::NoVotesAgainst,
                crate::state::PrintedCtx {
                    calling: self.calling,
                    opponent: self.calling,
                    ..Default::default()
                },
            ) > 0
    }

    /// Has this vampire cast votes or ballots that still stand?
    pub fn has_cast(&self, m: MinionId) -> bool {
        self.records
            .iter()
            .any(|r| r.source == Source::Vampire(m) && !r.canceled)
    }

    /// Is this vampire's standing cast in favor?
    pub fn voting_for(&self, m: MinionId) -> bool {
        self.records
            .iter()
            .any(|r| r.source == Source::Vampire(m) && !r.canceled && r.favor)
    }

    /// Has any vote or ballot been cast ("before votes and ballots are
    /// cast")?
    pub fn any_cast(&self) -> bool {
        !self.records.is_empty()
    }

    fn spent(&self, source: Source) -> bool {
        self.records.iter().any(|r| r.source == source)
    }

    /// Has a Methuselah burned the Edge for a vote?
    fn edge_burned(&self) -> bool {
        self.records
            .iter()
            .any(|r| matches!(r.source, Source::Edge(_)))
    }

    /// Astrid Thomas: as the votes are tallied, the standing casts of the
    /// vampires another's text draws (`Stat::VotesCastWithIt`) move to that
    /// vampire's side, for every reader of how they voted (advanced rules
    /// §3.7.6.3); one a "cannot" bars from that side keeps its own, but
    /// votes a card gave against only are silenced instead (LSJ 20031115),
    /// and a vote change, made before or after the cast, yields to hers, the
    /// last used (owner, 2026-11-19; LSJ 20090304-2). A vampire that
    /// never cast abstains (RTR 19941006); the leader's votes canceled, or
    /// none cast, nothing moves (RTR 19960530).
    fn cast_with_leaders(&mut self, st: &crate::state::GameState) {
        if !st.printed_in_play(crate::cards::Stat::VotesCastWithIt) {
            return;
        }
        let leaders: Vec<(MinionId, bool)> = self
            .records
            .iter()
            .filter(|r| !r.canceled)
            .filter_map(|r| match r.source {
                Source::Vampire(l) => Some((l, r.favor)),
                _ => None,
            })
            .collect();
        for (l, favor) in leaders {
            let drawn: Vec<MinionId> = self
                .records
                .iter()
                .filter(|r| !r.canceled)
                .filter_map(|r| match r.source {
                    Source::Vampire(m) if m != l => Some(m),
                    _ => None,
                })
                .filter(|&m| {
                    let ctx = crate::state::PrintedCtx {
                        opponent: Some(m),
                        ..Default::default()
                    };
                    st.printed_mod(l, crate::cards::Stat::VotesCastWithIt, ctx) > 0
                        && !(if favor {
                            self.clan_barred_favor(st, m)
                        } else {
                            self.barred_against(st, m)
                        })
                })
                .collect();
            for r in self.records.iter_mut().filter(|r| !r.canceled) {
                let Source::Vampire(m) = r.source else {
                    continue;
                };
                if !drawn.contains(&m) {
                    continue;
                }
                if favor && !r.favor {
                    let silenced: u8 = self
                        .against_only
                        .iter()
                        .filter(|&&(x, _)| x == m)
                        .map(|&(_, n)| n)
                        .sum();
                    r.n -= silenced;
                }
                r.favor = favor;
            }
        }
    }

    /// (for, against) over the standing records, the prisci block's 3 votes
    /// to the side with more prisci ballots, none on a tie
    /// (rulebook "The Prisci Block"; rules-qa 52.9); a vampire's votes
    /// doubled while a ready vampire of its controller's doubles them, read
    /// as it is tallied (Orlando Oriundus), or by a card (`doubled`); a
    /// title's votes in favor ignored (`favor_ignored`: Overseer).
    pub fn tally(&self, st: &crate::state::GameState) -> (u32, u32) {
        let doubles = |s: SeatId| {
            st.minions_of(s).any(|m| {
                st.printed_mod(
                    m,
                    crate::cards::Stat::DoublesControllersVotes,
                    crate::state::PrintedCtx::default(),
                ) > 0
            })
        };
        // Overseer: a magaji's in favor, read at the tally.
        let ignored = |r: &&VoteRecord| {
            r.favor
                && matches!(r.source, Source::Vampire(m)
                    if self.favor_ignored.iter().any(|t| t.matches(st.title_of(m))))
        };
        // A corruption counter gained after casting voids the cast, the
        // vampire abstaining (PIB 20141026-2: Velvet Tongue, Khay'tall).
        let voided = |r: &&VoteRecord| {
            matches!(r.source, Source::Vampire(m) if {
                let corrupted = st.minions[m.index()].corruption.iter().any(|&(_, n)| n > 0);
                corrupted && (self.corrupted_barred || !r.favor && self.barred_against(st, m))
            })
        };
        let live = self
            .records
            .iter()
            .filter(|r| !r.canceled)
            .filter(|r| !ignored(r))
            .filter(|r| !voided(r));
        let (mut f, mut a) = live.clone().fold((0, 0), |(f, a), r| {
            let k = if matches!(r.source, Source::Vampire(m)
                if doubles(r.seat) || self.doubled.contains(&m))
            {
                2
            } else {
                1
            };
            let n = self.n_of(st, r) * k;
            if r.favor {
                (f + n, a)
            } else {
                (f, a + n)
            }
        });
        let ballots = live.fold((0u32, 0u32), |(f, a), r| {
            if r.favor {
                (f + r.ballots as u32, a)
            } else {
                (f, a + r.ballots as u32)
            }
        });
        // Unexpected Coalition: its votes count only if the clan stands
        // together behind its vampire, abstaining losing them too.
        for (who, clan, gave) in &self.coalition {
            let of_clan = |m: MinionId| st.minions[m.index()].clan() == Some(*clan);
            let voted =
                self.records
                    .iter()
                    .filter(|r| !r.canceled)
                    .filter_map(|r| match r.source {
                        Source::Vampire(m) if of_clan(m) => Some((m, r.favor)),
                        _ => None,
                    });
            let side = voted.clone().find(|v| v.0 == *who).map(|v| v.1);
            if side.is_none() || voted.clone().any(|v| Some(v.1) != side) {
                for (m, favor) in voted {
                    if gave.contains(&m) {
                        if favor {
                            f = f.saturating_sub(1);
                        } else {
                            a = a.saturating_sub(1);
                        }
                    }
                }
            }
        }
        match ballots.0.cmp(&ballots.1) {
            std::cmp::Ordering::Greater => f += 3,
            std::cmp::Ordering::Less => a += 3,
            std::cmp::Ordering::Equal => {}
        }
        (f, a)
    }

    pub fn current_term(&self) -> Option<Term> {
        self.def.and_then(|d| d.terms.get(self.terms.term).copied())
    }

    fn next_term(&self) -> Option<Term> {
        self.def
            .and_then(|d| d.terms.get(self.terms.term + 1).copied())
    }
}

/// A location or equipment in play (Revolutionary Council's recipients).
fn allocatable_card(st: &crate::state::GameState, c: crate::state::CardId) -> bool {
    chooseable_card(st, c, cards::CardFilter::Location)
        || chooseable_card(st, c, cards::CardFilter::Type(CardType::Equipment))
}

/// A card in play a `ChooseCard` term may pick.
pub(crate) fn chooseable_card(
    st: &crate::state::GameState,
    c: crate::state::CardId,
    filter: cards::CardFilter,
) -> bool {
    let card = &st.cards[c.index()];
    card.present()
        && !card.effect_only
        && !cards::became(card.card, card.mode)
        && st.card_in_play_matches(c, filter)
}

/// Clans of the V5 crypt, in crypt order (Consanguineous Boon's choice);
/// an imbued's creed is none.
pub fn clans() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in CRYPT.iter().filter(|c| !c.imbued) {
        if !out.contains(&c.clan) {
            out.push(c.clan);
        }
    }
    out
}

/// Feasible point values for the next seat of a stepwise allocation: `rem`
/// points left, `nonzero` recipients so far, `after` seats still to come
/// with their caps (`None`: unlimited), at least `min_seats` recipients in
/// the end.
fn feasible_points(
    rem: u8,
    cap: Option<u8>,
    nonzero: u8,
    after: &[Option<u8>],
    min_seats: u8,
) -> Vec<u8> {
    let after_cap: u32 = after
        .iter()
        .map(|c| c.map_or(u32::from(u8::MAX), u32::from))
        .sum();
    (0..=cap.map_or(rem, |c| c.min(rem)))
        .filter(|&n| {
            let left = rem - n;
            let nz = nonzero + (n > 0) as u8;
            if left == 0 {
                nz >= min_seats
            } else {
                u32::from(left) <= after_cap && nz + left.min(after.len() as u8) >= min_seats
            }
        })
        .collect()
}

impl Engine {
    /// The first of `def`'s terms has no legal choice (rules-qa 43.1), as
    /// its referendum would find it once called.
    pub(crate) fn terms_unchoosable(&self, caller: SeatId, def: &'static ReferendumDef) -> bool {
        if def.terms.is_empty() {
            return false;
        }
        let mut ctx = self.referendum_ctx(RefKind::Political, caller, Some(def));
        ctx.step = RefStep::Terms;
        self.begin_term(&mut ctx);
        ctx.fizzled
    }

    fn referendum_ctx(
        &self,
        kind: RefKind,
        caller: SeatId,
        def: Option<&'static ReferendumDef>,
    ) -> ReferendumCtx {
        let order = self.state.clockwise_from(caller);
        ReferendumCtx {
            coalition: Vec::new(),
            calling: match kind {
                RefKind::Political => self.action.as_ref().map(|a| a.acting),
                RefKind::BloodHunt { .. } => None,
            },
            kind,
            caller,
            def,
            step: RefStep::Polling,
            window: PollingWindow::new(order),
            records: Vec::new(),
            live: Vec::new(),
            // Those Who Endure Judge: any referendum during the action.
            bonus: self
                .action
                .as_ref()
                .filter(|a| a.acting_votes > 0)
                .map(|a| vec![(a.acting, a.acting_votes)])
                .unwrap_or_default(),
            grants: def
                .map(|d| d.grants.iter().map(|&g| (None, g)).collect())
                .unwrap_or_default(),
            abstaining: Vec::new(),
            forced_against: Vec::new(),
            against_only: Vec::new(),
            favor_only_clans: &[],
            favor_ignored: match kind {
                RefKind::Political => self
                    .action
                    .as_ref()
                    .and_then(|a| a.card)
                    .and_then(|p| {
                        cards::lookup(p.card)?.modes[p.mode as usize]
                            .effects
                            .iter()
                            .find_map(|e| match e {
                                cards::Effect::FavorIgnoredFromTitled(t) => Some(*t),
                                _ => None,
                            })
                    })
                    .unwrap_or(&[]),
                RefKind::BloodHunt { .. } => &[],
            },
            forcers: Vec::new(),
            sides_set: Vec::new(),
            blood_against: 0,
            doubled: Vec::new(),
            side_blood: Vec::new(),
            card_voted: Vec::new(),
            only_sect: def.and_then(|d| d.only_sect),
            only_sect_caller: None,
            barred_sect: match kind {
                RefKind::Political => self.action.as_ref().and_then(|a| a.barred_vote_sect),
                RefKind::BloodHunt { .. } => None,
            },
            penalties: Vec::new(),
            pressure: None,
            auto_pass: false,
            pre_vote: None,
            forced_fail: false,
            corrupted_barred: false,
            rider_clauses: Vec::new(),
            scorn: 0,
            bribes: Vec::new(),
            fail_damage: Vec::new(),
            fail_pool: Vec::new(),
            lock_casters: Vec::new(),
            favor_penalty: Vec::new(),
            fail_moves: Vec::new(),
            place_if_passes: Vec::new(),
            narrow_pass: Vec::new(),
            poison: Vec::new(),
            terms: TermsState::default(),
            canceled: false,
            fizzled: false,
            user_uses: Vec::new(),
            abilities_used: Vec::new(),
            card_title: match kind {
                RefKind::Political => self
                    .action
                    .as_ref()
                    .and_then(|a| a.card)
                    .and_then(|p| cards::card_title(p.card)),
                RefKind::BloodHunt { .. } => None,
            },
            tallied: false,
            seat_uses: Vec::new(),
        }
    }

    /// Open a referendum. Rotations start at the caller, clockwise (DESIGN
    /// §4.2); a political one's pre-vote stage follows the action's order.
    /// Terms first, if the card has any.
    pub(crate) fn start_referendum(
        &mut self,
        kind: RefKind,
        caller: SeatId,
        def: Option<&'static ReferendumDef>,
    ) {
        let mut ctx = self.referendum_ctx(kind, caller, def);
        self.hunted_votes(&mut ctx);
        // "Each counter represents a vote in favor" (National Guard
        // Support): the card's, as polling opens.
        if def.is_some_and(|d| d.effect == RefEffect::BurnSourceCountersInFavor) {
            if let Some(cards::AbilitySource::Card(c)) = self.action.as_ref().and_then(|a| a.source)
            {
                let n = self.state.cards[c.index()].counters;
                if n > 0 {
                    ctx.records.push(VoteRecord {
                        source: Source::Counters(c),
                        seat: self.state.card_controller(c),
                        favor: true,
                        n,
                        canceled: false,
                        ballots: 0,
                    });
                }
            }
        }
        // Día de los Muertos: the first referendum a Sabbat vampire of
        // theirs calls this turn, if the card was played before it.
        if let Some(m) = ctx.calling {
            if self.state.sect_of(m) == Some(Sect::Sabbat) {
                let seat = &mut self.state.seats[caller.index()];
                if seat.auto_pass_pending && !seat.sabbat_referendum_called {
                    ctx.auto_pass = true;
                    ctx.window = PollingWindow::new(Vec::new());
                }
                seat.sabbat_referendum_called = true;
            }
        }
        // Cryptic Rider: the next referendum a vampire of theirs calls.
        if let Some(m) = ctx.calling {
            let seat = &mut self.state.seats[caller.index()];
            if (seat.auto_pass_next || seat.auto_pass_lasting)
                && self.state.minions[m.index()].is_vampire()
            {
                // The turn's (Cryptic Rider) used first: the lasting one
                // keeps for a later referendum.
                if seat.auto_pass_next {
                    seat.auto_pass_next = false;
                } else {
                    seat.auto_pass_lasting = false;
                }
                ctx.auto_pass = true;
                ctx.window = PollingWindow::new(Vec::new());
            }
        }
        // Charming Lobby: the next referendum any vampire calls (PIB
        // 20110719), a blood hunt not one (TOM 19950921).
        if let Some(m) = ctx.calling {
            if self.state.auto_pass_any.0 > 0 && self.state.minions[m.index()].is_vampire() {
                self.state.auto_pass_any.0 = 0;
                ctx.auto_pass = true;
                ctx.window = PollingWindow::new(Vec::new());
            }
        }
        // Charming Lobby [PRE], Bujo: its vampire's votes in this
        // referendum.
        if let (RefKind::Political, Some(a)) = (kind, self.action.as_ref()) {
            let n = a
                .lobby
                .or(a.card.filter(crate::actions::names_ash_referendum))
                .and_then(|p| cards::lookup(p.card).map(|d| d.modes[p.mode as usize].effects))
                .and_then(|es| {
                    es.iter().find_map(|e| match e {
                        cards::Effect::ActingVotesInReferendum(n) => Some(*n),
                        _ => None,
                    })
                });
            if let Some(n) = n {
                ctx.bonus.push((a.acting, n));
            }
        }
        if kind == RefKind::Political && !ctx.auto_pass {
            let order = self
                .action
                .as_ref()
                .expect("a political referendum inside its action")
                .order
                .clone();
            ctx.pre_vote = Some(OrderedWindow::new(order));
        }
        if def.is_some_and(|d| !d.terms.is_empty()) {
            ctx.step = RefStep::Terms;
            self.begin_term(&mut ctx);
        }
        self.referendum = Some(ctx);
        self.flow = Flow::Referendum;
    }

    /// The votes a blood hunt on its minion brings, counted as it is called
    /// on it: Styles Margs' printed votes in favor, Ilyana Ravidovich's
    /// controller's votes on her, Urban Jungle's against.
    fn hunted_votes(&self, ctx: &mut ReferendumCtx) {
        let Some(m) = ctx.blood_hunt_on() else {
            return;
        };
        let read = |stat| {
            self.state
                .printed_mod(m, stat, crate::state::PrintedCtx::default())
        };
        let n = read(cards::Stat::BloodHuntVotesInFavor);
        if n > 0 {
            ctx.records.push(VoteRecord {
                source: Source::Printed(m),
                seat: self.state.minions[m.index()].owner,
                favor: true,
                n: n as u8,
                canceled: false,
                ballots: 0,
            });
        }
        let own = read(cards::Stat::OwnerVotesInOwnBloodHunt);
        if own > 0 {
            ctx.bonus.push((m, own as u8));
        }
        for l in self.state.in_play_layers() {
            if let cards::Modifier::BloodHuntVotesAgainst(n) = l.modifier {
                ctx.records.push(VoteRecord {
                    source: Source::Event(l.source),
                    seat: self.state.card_controller(l.source),
                    favor: false,
                    n,
                    canceled: false,
                    ballots: 0,
                });
            }
        }
    }

    /// The card's abilities for the referendum: an effect-only stand-in on
    /// its actor, burned as the referendum ends (Rant!, Blood Siege).
    pub(crate) fn grant_for_referendum(&mut self, play: &crate::cards::PlayCtx) {
        let actor = play.actor.expect("the acting vampire");
        let chosen = match play.target {
            crate::cards::Target::Minion(t) => vec![t],
            _ => Vec::new(),
        };
        let id = self.place_now(
            crate::state::CardInPlay {
                effect_only: true,
                chosen,
                ..crate::state::CardInPlay::entering(
                    play.card,
                    crate::copies::CopyId::NONE,
                    play.seat,
                    Some(actor),
                    play.mode,
                )
            },
            crate::plays::ModeLayers::Push,
            false,
        );
        if let (Some(id), Some(a)) = (id, self.action.as_mut()) {
            a.referendum_grants.push(id);
        }
    }

    /// Move on to the next term with something to choose, or the polling.
    fn next_term(&self, ctx: &mut ReferendumCtx) {
        loop {
            ctx.terms.term += 1;
            ctx.terms.term_start = ctx.terms.minions.len();
            match ctx.current_term() {
                None => {
                    ctx.step = RefStep::Polling;
                    // A political blood hunt's minion is known now.
                    if ctx.kind == RefKind::Political {
                        self.hunted_votes(ctx);
                    }
                    return;
                }
                // No point to allocate: X = 0 (rules-qa 39.1).
                Some(Term::AllocatePerChosenWithCards { .. }) if ctx.terms.minions.is_empty() => {}
                Some(_) => {
                    self.begin_term(ctx);
                    return;
                }
            }
        }
    }

    /// Set up the current term's state (the seats an allocation runs over,
    /// clockwise from the caller); a term with no legal choice by then
    /// fizzles the action (rules-qa 43.1).
    fn begin_term(&self, ctx: &mut ReferendumCtx) {
        self.set_up_term(ctx);
        if self.terms_step_request(ctx).options.is_empty() {
            ctx.fizzled = true;
        }
    }

    fn set_up_term(&self, ctx: &mut ReferendumCtx) {
        ctx.terms.pending.clear();
        ctx.terms.card_pending.clear();
        match ctx.current_term() {
            Some(Term::Allocate { among, .. }) => {
                ctx.terms.pending =
                    cards::recipients(&self.state, ctx.caller, among, ctx.terms.chosen);
            }
            // Every Methuselah, clockwise from the caller, then every
            // location and equipment in play, arena order.
            Some(Term::AllocatePerChosenWithCards { .. }) => {
                let st = &self.state;
                ctx.terms.pending = st.clockwise_from(ctx.caller);
                ctx.terms.card_pending = (0..st.cards.len())
                    .map(|i| crate::state::CardId(i as u32))
                    .filter(|&c| allocatable_card(st, c))
                    .collect();
            }
            _ => {}
        }
    }

    fn points_of(&self, p: Points) -> u8 {
        match p {
            Points::Fixed(n) | Points::PoolOfChosen(n) => n,
            Points::Methuselahs => self.state.living() as u8,
            Points::HalfActorCapacity => self
                .action
                .as_ref()
                .and_then(|a| self.state.capacity_of(a.acting))
                .unwrap_or(0)
                .div_ceil(2),
        }
    }

    /// The point allocation under way, whole (for a client; the decisions
    /// still ask one recipient at a time); `None` outside those steps.
    pub fn allocation(&self) -> Option<Allocation> {
        let ctx = self.referendum.as_ref()?;
        if ctx.fizzled || ctx.canceled {
            return None;
        }
        let t = &ctx.terms;
        let nonzero = |a: &[(SeatId, u8)]| a.iter().filter(|(_, n)| *n > 0).count() as u8;
        let seats = t.pending.iter().map(|&s| Recipient::Seat(s));
        let (points, recipients, caps, min_nonzero) = match ctx.step {
            RefStep::Terms => match ctx.current_term()? {
                Term::Allocate {
                    points, min_seats, ..
                } => {
                    let given: u8 = t.alloc.iter().map(|(_, n)| *n).sum();
                    (
                        self.points_of(points) - given,
                        seats.collect::<Vec<_>>(),
                        vec![None; t.pending.len()],
                        min_seats.saturating_sub(nonzero(&t.alloc)),
                    )
                }
                Term::AllocatePerChosenWithCards { per } => {
                    let given: u8 = t.alloc.iter().map(|(_, n)| *n).sum::<u8>()
                        + t.card_alloc.iter().map(|(_, n)| *n).sum::<u8>();
                    let any = nonzero(&t.alloc) > 0 || t.card_alloc.iter().any(|(_, n)| *n > 0);
                    let recipients: Vec<Recipient> = seats
                        .chain(t.card_pending.iter().map(|&c| Recipient::Card(c)))
                        .collect();
                    let caps = vec![None; recipients.len()];
                    (
                        per * t.minions.len() as u8 - given,
                        recipients,
                        caps,
                        u8::from(!any),
                    )
                }
                _ => return None,
            },
            RefStep::Shortfall { points } => {
                let cap = |s: SeatId| t.alloc.iter().find(|(r, _)| *r == s).map(|(_, n)| *n);
                let given: u8 = t.realloc.iter().map(|(_, n)| *n).sum();
                (
                    points - given,
                    seats.collect(),
                    t.pending
                        .iter()
                        .map(|&s| Some(cap(s).unwrap_or(0)))
                        .collect(),
                    0,
                )
            }
            RefStep::Polling | RefStep::Choose => return None,
        };
        if recipients.is_empty() {
            return None;
        }
        Some(Allocation {
            points,
            recipients,
            caps,
            min_nonzero,
        })
    }

    pub(crate) fn referendum_request(&self) -> Option<DecisionRequest> {
        let ctx = self.referendum.as_ref().expect("referendum context");
        if ctx.fizzled {
            return None;
        }
        if ctx.canceled {
            // The returned card may put the hand over size: the engine's
            // discard-down comes first ("discard down afterward").
            return None;
        }
        match ctx.step {
            RefStep::Terms => Some(self.terms_step_request(ctx)),
            RefStep::Polling if ctx.pressure.is_some() => self.pressure_request(ctx),
            RefStep::Polling => self.polling_request(ctx),
            RefStep::Shortfall { points } => Some(self.shortfall_request(ctx, points)),
            RefStep::Choose => Some(self.choose_request(ctx)),
        }
    }

    /// The action's card or granted mode makes its vampire meet the
    /// requirements it chooses by (Vlad Tepes's as if).
    fn terms_as_if(&self) -> bool {
        let st = &self.state;
        self.action.as_ref().is_some_and(|a| {
            let mode = match (a.card, a.source, a.ability) {
                (Some(p), _, _) => cards::lookup(p.card).map(|d| &d.modes[p.mode as usize]),
                (None, Some(src), Some(ab)) => Some(src.mode(st, ab)),
                _ => None,
            };
            mode.is_some_and(|mode| cards::meets_as_if(st, a.acting, mode))
                || a.card.is_some_and(|p| {
                    let d = cards::lookup(p.card).expect("definition");
                    d.modes[p.mode as usize].requires.iter().any(|&r| {
                        matches!(
                            r,
                            cards::Requirement::ActorSectIn(_)
                                | cards::Requirement::ActorTitleIn(_)
                        ) && cards::met_once_for_card(st, a.acting, p.card, r)
                    })
                })
        })
    }

    /// `m` may be the chosen minion of a `ChooseMinions` term of `filter`:
    /// as chosen and again as the referendum resolves (rules-digest D1).
    fn choosable_minion(
        &self,
        ctx: &ReferendumCtx,
        filter: &[cards::Requirement],
        m: MinionId,
    ) -> bool {
        let st = &self.state;
        // Its title card cannot go on a vampire that cannot gain the title
        // (Persona Non Grata; LSJ 20100129).
        let title = ctx.card_title.filter(|_| {
            ctx.def
                .is_some_and(|d| matches!(d.effect, RefEffect::PutOnChosen { .. }))
        });
        st.minions[m.index()].present()
            && title.is_none_or(|t| st.may_gain_title(m, t))
            && filter.iter().all(|&r| {
                cards::term_filter_holds(
                    r,
                    st,
                    ctx.caller,
                    Some(ctx),
                    self.action.as_ref().map(|a| a.acting),
                    m,
                    self.action.as_ref(),
                    self.terms_as_if(),
                )
            })
    }

    /// How many cards a `ChooseCardsTitledMore` term may choose: more for a
    /// calling vampire with one of its titles, read as it is set.
    fn cards_term_cap(&self, ctx: &ReferendumCtx) -> u8 {
        match ctx.current_term() {
            Some(Term::ChooseCardsTitledMore {
                n, more, titles, ..
            }) => {
                let titled = ctx
                    .calling
                    .is_some_and(|m| titles.iter().any(|t| t.matches(self.state.title_of(m))));
                n + if titled { more } else { 0 }
            }
            _ => 0,
        }
    }

    /// The first chosen minion, still choosable as the referendum resolves
    /// (rules-digest D1: illegal, no effect).
    fn chosen_still_legal(&self, ctx: &ReferendumCtx) -> Option<MinionId> {
        self.chosen_legal_at(ctx, 0)
    }

    /// The minion the `i`-th one-minion `ChooseMinions` term chose, still
    /// choosable by its filter (Blood Siege's two).
    fn chosen_legal_at(&self, ctx: &ReferendumCtx, i: usize) -> Option<MinionId> {
        let m = *ctx.terms.minions.get(i)?;
        let filter = ctx
            .def?
            .terms
            .iter()
            .filter_map(|t| match t {
                Term::ChooseMinions { filter, .. } => Some(*filter),
                _ => None,
            })
            .nth(i)?;
        self.choosable_minion(ctx, filter, m).then_some(m)
    }

    /// Lock every vampire in play of `clan`, any Methuselah's, torpor too.
    fn lock_clan_vampires(&mut self, clan: &str) {
        for v in self.state.minions.iter_mut() {
            if v.present() && v.is_vampire() && v.clan() == Some(clan) {
                v.locked = true;
            }
        }
    }

    /// Minions a `ChooseMinions` term may pick, arena order.
    fn minion_choices(&self, ctx: &ReferendumCtx, filter: &[cards::Requirement]) -> Vec<MinionId> {
        let st = &self.state;
        (0..st.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                self.choosable_minion(ctx, filter, m)
                    // A distribution picks a vampire again as often as
                    // wished, or up to its cap.
                    && match ctx.current_term() {
                        Some(cards::Term::DistributeBlood { per_max, .. }) => {
                            per_max == 0
                                || (ctx.terms.minions[ctx.terms.term_start..]
                                    .iter()
                                    .filter(|&&k| k == m)
                                    .count() as u8)
                                    < per_max
                        }
                        _ => !ctx.terms.minions.contains(&m),
                    }
            })
            .collect()
    }

    fn terms_step_request(&self, ctx: &ReferendumCtx) -> DecisionRequest {
        let st = &self.state;
        let options = match ctx.current_term().expect("a term to choose") {
            Term::Allocate {
                points, min_seats, ..
            } => {
                let total = self.points_of(points);
                let given: u8 = ctx.terms.alloc.iter().map(|(_, n)| *n).sum();
                let nonzero = ctx.terms.alloc.iter().filter(|(_, n)| *n > 0).count() as u8;
                let seat = ctx.terms.pending[0];
                let after = vec![None; ctx.terms.pending.len() - 1];
                feasible_points(total - given, None, nonzero, &after, min_seats)
                    .into_iter()
                    .map(|n| Choice::AllocateTo { seat, n })
                    .collect()
            }
            Term::ChooseSeatsUnchosen { name, max } => {
                let taken = |s: SeatId| {
                    st.cards.iter().any(|c| {
                        c.present()
                            && crate::library::LIBRARY[c.card as usize].name == name
                            && c.against.contains(s)
                    })
                };
                let mut options = Vec::new();
                if !ctx.terms.seats.is_empty() {
                    options.push(Choice::Pass);
                }
                if (ctx.terms.seats.len() as u8) < max {
                    for s in st.clockwise_from(ctx.caller) {
                        if !ctx.terms.seats.contains(&s) && !taken(s) {
                            options.push(Choice::ChooseSeat(s));
                        }
                    }
                }
                options
            }
            Term::ChooseSeatsHalfOrMore => {
                let live = st.seats.iter().filter(|s| !s.ousted).count() as u8;
                let min = live.div_ceil(2);
                let mut options = Vec::new();
                if ctx.terms.seats.len() as u8 >= min {
                    options.push(Choice::Pass);
                }
                for s in st.clockwise_from(ctx.caller) {
                    if !ctx.terms.seats.contains(&s) {
                        options.push(Choice::ChooseSeat(s));
                    }
                }
                options
            }
            Term::ChooseSeats { min, max } => {
                let mut options = Vec::new();
                if ctx.terms.seats.len() as u8 >= min {
                    options.push(Choice::Pass);
                }
                if (ctx.terms.seats.len() as u8) < max {
                    for s in st.clockwise_from(ctx.caller) {
                        if !ctx.terms.seats.contains(&s) {
                            options.push(Choice::ChooseSeat(s));
                        }
                    }
                }
                options
            }
            // A Methuselah may be chosen only if the allocation that
            // follows stays feasible (Camarilla's Iron Fist with two
            // opponents: the beneficiary cannot be one of them).
            Term::ChooseSeat(filter) => st
                .clockwise_from(ctx.caller)
                .into_iter()
                .filter(|&c| {
                    cards::seat_filter_holds(filter, st, ctx.caller, c)
                        && (filter != cards::SeatFilter::Allocated
                            || ctx.terms.alloc.iter().any(|&(s, n)| s == c && n > 0))
                        && match ctx.next_term() {
                            Some(Term::Allocate {
                                among, min_seats, ..
                            }) => {
                                cards::recipients(st, ctx.caller, among, Some(c)).len() as u8
                                    >= min_seats
                            }
                            _ => true,
                        }
                })
                .map(Choice::ChooseSeat)
                .collect(),
            // The term's own picks: a term before it may have chosen some
            // (Blood Siege's two).
            Term::ChooseMinions { filter, min, max } => {
                let mut options = Vec::new();
                let picked = (ctx.terms.minions.len() - ctx.terms.term_start) as u8;
                if picked >= min {
                    options.push(Choice::Pass);
                }
                if picked < max {
                    options.extend(
                        self.minion_choices(ctx, filter)
                            .into_iter()
                            .map(Choice::ChooseMinion),
                    );
                }
                options
            }
            Term::ChooseMinionsX { filter } => {
                let x = self.action.as_ref().and_then(|a| a.card).map_or(0, |c| c.x);
                let left = self.minion_choices(ctx, filter);
                let mut options = Vec::new();
                if ctx.terms.minions.len() as u8 >= x || left.is_empty() {
                    options.push(Choice::Pass);
                }
                if (ctx.terms.minions.len() as u8) < x {
                    options.extend(left.into_iter().map(Choice::ChooseMinion));
                }
                options
            }
            Term::ChooseClan => clans().into_iter().map(Choice::ChooseClan).collect(),
            Term::ChooseCardsTitledMore { filter, n, .. } => {
                let mut options = Vec::new();
                let chosen = ctx.terms.cards.len() as u8;
                if chosen >= n {
                    options.push(Choice::Pass);
                }
                if chosen < self.cards_term_cap(ctx) {
                    options.extend(
                        (0..st.cards.len())
                            .map(|i| crate::state::CardId(i as u32))
                            .filter(|&c| chooseable_card(st, c, filter))
                            .filter(|c| !ctx.terms.cards.contains(c))
                            .map(|c| Choice::ChooseCard(c.0)),
                    );
                }
                options
            }
            Term::ChooseNumber { min, max } => (min..=max).map(Choice::SetX).collect(),
            // The owner of each copy of the next contested card, mandatory.
            Term::ChooseYielderPerContest => st
                .contested_groups()
                .get(ctx.terms.yields.len())
                .map(|g| {
                    g.iter()
                        .map(|&item| Choice::ChooseSeat(st.contest_owner(item)))
                        .collect()
                })
                .unwrap_or_default(),
            Term::ChooseCard(filter) => (0..st.cards.len())
                .filter(|&i| chooseable_card(st, crate::state::CardId(i as u32), filter))
                .map(|i| Choice::ChooseCard(i as u32))
                .collect(),
            // A name once per copy there not named yet.
            Term::ChooseAshCards { of, .. } => {
                let ash = &st.seats[ctx.caller.index()].ash;
                crate::state::distinct(&ash.to_cards(), |c| {
                    of.matches(c)
                        && ash.iter().filter(|&&a| a == c).count()
                            > ctx.terms.ash.iter().filter(|&&a| a == c).count()
                })
                .into_iter()
                .map(Choice::FindCard)
                .collect()
            }
            Term::SeatOrCard { card, .. } => {
                let (seat, cards) = (ctx.terms.chosen.is_none(), ctx.terms.cards.is_empty());
                let mut options = Vec::new();
                // The second of the two is optional.
                if !(seat && cards) {
                    options.push(Choice::Pass);
                }
                if seat {
                    options.extend(
                        st.clockwise_from(ctx.caller)
                            .into_iter()
                            .map(Choice::ChooseSeat),
                    );
                }
                if cards {
                    options.extend(
                        (0..st.cards.len())
                            .filter(|&i| chooseable_card(st, crate::state::CardId(i as u32), card))
                            .map(|i| Choice::ChooseCard(i as u32)),
                    );
                }
                options
            }
            Term::DistributeBlood { filter, .. } => self
                .minion_choices(ctx, filter)
                .into_iter()
                .map(Choice::ChooseMinion)
                .collect(),
            Term::AllocatePerChosenWithCards { per } => {
                let total = per * ctx.terms.minions.len() as u8;
                let given: u8 = ctx.terms.alloc.iter().map(|(_, n)| *n).sum::<u8>()
                    + ctx.terms.card_alloc.iter().map(|(_, n)| *n).sum::<u8>();
                let nonzero = (ctx.terms.alloc.iter().filter(|(_, n)| *n > 0).count()
                    + ctx.terms.card_alloc.iter().filter(|(_, n)| *n > 0).count())
                    as u8;
                let left = ctx.terms.pending.len() + ctx.terms.card_pending.len();
                let after = vec![None; left - 1];
                let ns = feasible_points(total - given, None, nonzero, &after, 1);
                match ctx.terms.pending.first() {
                    Some(&seat) => ns
                        .into_iter()
                        .map(|n| Choice::AllocateTo { seat, n })
                        .collect(),
                    None => {
                        let card = ctx.terms.card_pending[0].0;
                        ns.into_iter()
                            .map(|n| Choice::AllocateToCard { card, n })
                            .collect()
                    }
                }
            }
        };
        DecisionRequest::new(ctx.caller, WindowLabel::ReferendumTerms, options)
    }

    /// Re-allocation of a shortfall: each recipient may get at most what
    /// the terms gave it, and all `points` are distributed.
    fn shortfall_request(&self, ctx: &ReferendumCtx, points: u8) -> DecisionRequest {
        let cap_of = |s: SeatId| {
            ctx.terms
                .alloc
                .iter()
                .find(|(r, _)| *r == s)
                .map_or(0, |(_, n)| *n)
        };
        let given: u8 = ctx.terms.realloc.iter().map(|(_, n)| *n).sum();
        let seat = ctx.terms.pending[0];
        let after: Vec<Option<u8>> = ctx.terms.pending[1..]
            .iter()
            .map(|&s| Some(cap_of(s)))
            .collect();
        let options = feasible_points(points - given, Some(cap_of(seat)), 0, &after, 0)
            .into_iter()
            .map(|n| Choice::AllocateTo { seat, n })
            .collect();
        DecisionRequest::new(ctx.caller, WindowLabel::ReferendumTerms, options)
    }

    /// The blood `m` burns to cast votes against the referendum: printed on
    /// the vampire calling it (Alexander Silverson) — a political action's,
    /// not a blood hunt's, which has no calling vampire.
    fn vote_against_toll(&self, ctx: &ReferendumCtx, m: MinionId) -> u8 {
        self.state
            .printed_mod(
                m,
                cards::Stat::VoteAgainstToll,
                crate::state::PrintedCtx {
                    opponent: ctx.calling,
                    ..Default::default()
                },
            )
            .max(0) as u8
    }

    /// Business Pressure's round: the Methuselah whose turn it is burns a
    /// pool for votes on a side, or passes.
    fn pressure_request(&self, ctx: &ReferendumCtx) -> Option<DecisionRequest> {
        let p = ctx.pressure.as_ref().expect("pressure round");
        Some(DecisionRequest::new(
            p.turn,
            WindowLabel::ReferendumPolling,
            vec![
                Choice::Pass,
                Choice::CastCardVote { favor: true },
                Choice::CastCardVote { favor: false },
            ],
        ))
    }

    fn pressure_apply(&mut self, choice: &Choice) {
        let (seat, rate) = {
            let p = self
                .referendum
                .as_ref()
                .expect("referendum context")
                .pressure
                .as_ref()
                .expect("pressure round");
            (p.turn, p.rate(p.turn))
        };
        match *choice {
            Choice::Pass => {
                self.referendum
                    .as_mut()
                    .expect("referendum context")
                    .pressure
                    .as_mut()
                    .expect("pressure round")
                    .passes += 1;
            }
            Choice::CastCardVote { favor } => {
                self.referendum
                    .as_mut()
                    .expect("referendum context")
                    .pressure
                    .as_mut()
                    .expect("pressure round")
                    .passes = 0;
                // Burned at once: the last pool ousts (no votes if ousted,
                // LSJ 20081105).
                let mut loss = vec![0i32; self.state.seats.len()];
                loss[seat.index()] = 1;
                let votes = Cause::Cost(notes::Source::Rule(Rule::Vote));
                self.caused(votes, |e| e.burn_pool_batch(&loss));
                if !self.state.seats[seat.index()].ousted {
                    self.referendum
                        .as_mut()
                        .expect("referendum context")
                        .records
                        .push(VoteRecord {
                            source: Source::Pool(seat),
                            seat,
                            favor,
                            n: rate,
                            canceled: false,
                            ballots: 0,
                        });
                }
            }
            _ => unreachable!("illegal pressure choice {choice:?}"),
        }
        // The acting Methuselah burned their last pool: the action is over
        // (rules-qa 51.5).
        if self
            .action
            .as_ref()
            .is_some_and(|a| self.state.seats[a.seat.index()].ousted)
        {
            self.acting_seat_ousted();
            return;
        }
        if self.state.living() <= 1 {
            return;
        }
        if self.state.seats[self.state.active.index()].ousted {
            self.next_turn();
            return;
        }
        let n = self.state.seats.len();
        let live = self.state.seats.iter().filter(|s| !s.ousted).count();
        let ctx = self.referendum.as_mut().expect("referendum context");
        if let Some(p) = ctx.pressure.as_mut() {
            if p.passes >= live {
                ctx.pressure = None;
            } else if p.turn == seat {
                p.turn = (1..=n)
                    .map(|k| SeatId(((p.turn.index() + k) % n) as u8))
                    .find(|s| !self.state.seats[s.index()].ousted)
                    .expect("a Methuselah in the game");
            }
        }
        self.flow = Flow::Referendum;
    }

    fn polling_request(&self, ctx: &ReferendumCtx) -> Option<DecisionRequest> {
        let st = &self.state;
        if let Some(w) = &ctx.pre_vote {
            return Some(self.pre_vote_request(ctx, w.current()?));
        }
        let seat = ctx.window.current()?;
        let mut options = vec![Choice::Pass];
        for id in st.minions_of(seat) {
            if ctx.spent(Source::Vampire(id)) {
                continue;
            }
            // A priscus casts its prisci ballot even with no vote.
            let ballot = ctx.may_vote(st, id) && st.ballots(id) > 0;
            if (ctx.votes_cast(st, id, true) > 0 || ballot) && !ctx.barred_favor(st, id) {
                options.push(Choice::CastVotes {
                    minion: id,
                    favor: true,
                });
            }
            if (ctx.votes_cast(st, id, false) > 0 || ballot && !ctx.barred_against(st, id))
                && ctx.side_set(id) != Some(true)
                && st.minions[id.index()].blood >= self.vote_against_toll(ctx, id)
            {
                options.push(Choice::CastVotes {
                    minion: id,
                    favor: false,
                });
            }
        }
        if st.seats[seat.index()].has_edge && !ctx.spent(Source::Edge(seat)) {
            options.push(Choice::CastEdge { favor: true });
            options.push(Choice::CastEdge { favor: false });
        }
        if !ctx.spent(Source::Granted(seat))
            && self
                .granted_votes(ctx)
                .is_some_and(|(s, n, _)| s == seat && n > 0)
        {
            options.push(Choice::CastGrantedVotes { favor: true });
            options.push(Choice::CastGrantedVotes { favor: false });
        }
        // One political-action-card vote per Methuselah (rulebook "Gaining
        // Votes"); the calling card is the acting one's (rules-qa 5.4): they
        // burn no other (owner, 2026-09-30: rules-qa 46.2).
        if !ctx.card_voted.contains(&seat) {
            // A referendum granted by a card in play has no calling card.
            // Bujo's named card was not played: no vote (LSJ 20080219).
            let card_called = self.action.as_ref().is_some_and(|a| {
                a.card
                    .is_some_and(|p| !crate::actions::names_ash_referendum(&p))
            });
            let calling = ctx.kind == RefKind::Political && seat == ctx.caller && card_called;
            if calling {
                options.push(Choice::CastCardVote { favor: true });
                options.push(Choice::CastCardVote { favor: false });
            }
            let hand = &st.seats[seat.index()].hand;
            for (hi, &card) in hand.iter().enumerate() {
                // Copies alike: one choice (owner, 2026-10-04).
                if !calling
                    && crate::state::first_copy(hand, hi)
                    && LIBRARY[card as usize]
                        .types
                        .contains(&CardType::PoliticalAction)
                {
                    options.push(Choice::BurnForVote {
                        card: hi as u8,
                        favor: true,
                    });
                    options.push(Choice::BurnForVote {
                        card: hi as u8,
                        favor: false,
                    });
                }
            }
        }
        // Referendum abilities ("during the polling step of any referendum").
        options.extend(self.ability_options(seat, Window::Referendum));
        let window = match ctx.kind {
            // "During a referendum": a master played from hand (Vox Senis'
            // out-of-turn mode), no minion's card.
            RefKind::BloodHunt { .. } => {
                let hand = self.virtual_hand(seat);
                options.extend(
                    self.play_options(seat, &[Window::Referendum], None)
                        .into_iter()
                        .filter(|o| match *o {
                            Choice::Play { card, .. } => LIBRARY[hand[card as usize].0 as usize]
                                .types
                                .contains(&CardType::Master),
                            _ => false,
                        }),
                );
                WindowLabel::BloodHuntPolling
            }
            RefKind::Political => {
                // Other Methuselahs' locked minions may wake to react.
                let windows: &[Window] = if seat == ctx.caller {
                    &[Window::Referendum]
                } else {
                    options.extend(self.ability_options(seat, Window::Wake));
                    &[Window::Referendum, Window::Wake]
                };
                options.extend(self.play_options(seat, windows, None));
                options.extend(self.any_impulse_options(seat));
                WindowLabel::ReferendumPolling
            }
        };
        Some(DecisionRequest::new(seat, window, options))
    }

    /// The pre-vote stage's decision: the plays and abilities "only
    /// usable … before any votes and ballots are cast", or pass.
    fn pre_vote_request(&self, ctx: &ReferendumCtx, seat: SeatId) -> DecisionRequest {
        let st = &self.state;
        let before_votes =
            |m: &cards::ModeDef| m.requires.contains(&cards::Requirement::NoVotesCast);
        let windows: &[Window] = if seat == ctx.caller {
            &[Window::Referendum]
        } else {
            &[Window::Referendum, Window::Wake]
        };
        let mut options = vec![Choice::Pass];
        options.extend(
            self.play_options(seat, windows, None)
                .into_iter()
                .filter(|o| match *o {
                    Choice::Play { card, mode, .. } => {
                        cards::lookup(self.virtual_hand(seat)[card as usize].0)
                            .is_some_and(|d| before_votes(&d.modes[mode as usize]))
                    }
                    _ => false,
                }),
        );
        options.extend(
            self.ability_options(seat, Window::Referendum)
                .into_iter()
                .filter(|o| match *o {
                    Choice::UseAbility {
                        source, ability, ..
                    } => before_votes(source.mode(st, ability)),
                    _ => false,
                }),
        );
        DecisionRequest::new(seat, WindowLabel::ReferendumPolling, options)
    }

    pub(crate) fn referendum_apply(&mut self, choice: &Choice) {
        match self.action.as_ref().map(|a| a.cause_source()) {
            Some(source) => self.caused(Cause::Effect(source), |e| e.referendum_apply_now(choice)),
            None => self.referendum_apply_now(choice),
        }
    }

    fn referendum_apply_now(&mut self, choice: &Choice) {
        // Keep `self.referendum` intact during Business Pressure so nested
        // `caused` / oust checkpoints never snapshot `referendum: None`.
        if self
            .referendum
            .as_ref()
            .is_some_and(|r| r.step == RefStep::Polling && r.pressure.is_some())
        {
            self.pressure_apply(choice);
            return;
        }
        let mut ctx = self.referendum.take().expect("referendum context");
        match ctx.step {
            RefStep::Terms => self.terms_step_apply(&mut ctx, choice),
            RefStep::Polling if ctx.pre_vote.is_some() => {
                let w = ctx.pre_vote.as_mut().expect("the pre-vote stage");
                let seat = w.current().expect("impulse on a closed window");
                match *choice {
                    Choice::Pass => w.pass(),
                    Choice::UseAbility {
                        source,
                        ability,
                        actor,
                        target,
                    } => {
                        w.play();
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.use_ability(seat, source, ability, actor, target, Flow::Referendum);
                        return;
                    }
                    Choice::Play {
                        card,
                        mode,
                        actor,
                        target,
                    } => {
                        w.play();
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.announce_play(seat, card, mode, actor, target, Flow::Referendum);
                        return;
                    }
                    ref other => unreachable!("illegal pre-vote choice {other:?}"),
                }
            }
            RefStep::Polling => {
                if let Choice::UseAbility {
                    source,
                    ability,
                    actor,
                    target,
                } = choice
                {
                    // An untimed ability is a commitment of the rotation
                    // like a card play.
                    let seat = ctx.window.current().expect("commit on closed window");
                    ctx.window.commit();
                    self.referendum = Some(ctx);
                    self.flow = Flow::Referendum;
                    self.use_ability(seat, *source, *ability, *actor, *target, Flow::Referendum);
                    return;
                }
                match self.polling_apply(&mut ctx, choice) {
                    PollingPost::None => {}
                    PollingPost::Play(card, mode, actor, target, seat) => {
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.announce_play(seat, card, mode, actor, target, Flow::Referendum);
                        return;
                    }
                    PollingPost::EdgeBurned(seat) => {
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.lose_edge(seat);
                        // Melissa Barton: blood on any Methuselah's Edge,
                        // in torpor too (LSJ 20011022).
                        if self
                            .state
                            .printed_in_play(crate::cards::Stat::BloodWhenEdgeBurnedForVote)
                        {
                            for i in 0..self.state.minions.len() {
                                let m = MinionId(i as u32);
                                let n = self.state.printed_mod(
                                    m,
                                    crate::cards::Stat::BloodWhenEdgeBurnedForVote,
                                    crate::state::PrintedCtx::default(),
                                );
                                if n > 0 && self.state.minions[i].present() {
                                    self.caused(Cause::Effect(notes::Source::Minion(m)), |e| {
                                        e.state.gain_blood(m, n as u8)
                                    });
                                }
                            }
                        }
                        return;
                    }
                    PollingPost::Replace(seat) => {
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.replace(seat, 1, None);
                        return;
                    }
                }
            }
            RefStep::Shortfall { .. } => {
                let Choice::AllocateTo { seat, n } = choice else {
                    unreachable!("illegal shortfall choice {choice:?}");
                };
                debug_assert_eq!(ctx.terms.pending.first(), Some(seat));
                ctx.terms.pending.remove(0);
                ctx.terms.realloc.push((*seat, *n));
                if ctx.terms.pending.is_empty() {
                    self.resolve_political(ctx);
                    return;
                }
            }
            RefStep::Choose => {
                // Kindred Segregation: allies kept one by one, until a pass.
                let keeps = ctx.def.is_some_and(|d| {
                    d.effect.keeps_by_repaying() || d.effect == RefEffect::PutInPlayClanMayJoinSect
                });
                let seat = ctx.terms.pending[0];
                match *choice {
                    Choice::ChooseMinion(m) => ctx.terms.picks.push((seat, m)),
                    Choice::ChooseCard(c) => ctx.terms.kept_cards.push((seat, CardId(c))),
                    Choice::Slot(i) => ctx.terms.slot_picks.push((seat, i)),
                    Choice::Pass => {}
                    _ => unreachable!("illegal vampire choice {choice:?}"),
                }
                if !keeps || *choice == Choice::Pass {
                    ctx.terms.pending.remove(0);
                }
                if ctx.terms.pending.is_empty() {
                    self.resolve_political(ctx);
                    return;
                }
            }
        }
        self.referendum = Some(ctx);
        self.flow = Flow::Referendum;
    }

    fn terms_step_apply(&mut self, ctx: &mut ReferendumCtx, choice: &Choice) {
        let term = ctx.current_term().expect("a term to choose");
        let done = match (term, choice) {
            (Term::Allocate { .. }, Choice::AllocateTo { seat, n }) => {
                debug_assert_eq!(ctx.terms.pending.first(), Some(seat));
                ctx.terms.pending.remove(0);
                ctx.terms.alloc.push((*seat, *n));
                ctx.terms.pending.is_empty()
            }
            (
                Term::ChooseSeats { .. }
                | Term::ChooseSeatsHalfOrMore
                | Term::ChooseSeatsUnchosen { .. },
                Choice::ChooseSeat(s),
            ) => {
                ctx.terms.seats.push(*s);
                false
            }
            (
                Term::ChooseSeats { .. }
                | Term::ChooseSeatsHalfOrMore
                | Term::ChooseSeatsUnchosen { .. },
                Choice::Pass,
            ) => true,
            (Term::ChooseSeat(_), Choice::ChooseSeat(s)) => {
                ctx.terms.chosen = Some(*s);
                true
            }
            (Term::ChooseMinions { max, .. }, Choice::ChooseMinion(m)) => {
                ctx.terms.minions.push(*m);
                (ctx.terms.minions.len() - ctx.terms.term_start) as u8 >= max
            }
            (Term::ChooseMinions { .. } | Term::ChooseMinionsX { .. }, Choice::Pass) => true,
            (Term::ChooseMinionsX { .. }, Choice::ChooseMinion(m)) => {
                ctx.terms.minions.push(*m);
                let x = self.action.as_ref().and_then(|a| a.card).map_or(0, |c| c.x);
                ctx.terms.minions.len() as u8 >= x
            }
            (Term::DistributeBlood { points, .. }, Choice::ChooseMinion(m)) => {
                ctx.terms.minions.push(*m);
                (ctx.terms.minions.len() - ctx.terms.term_start) as u8 >= self.points_of(points)
            }
            (Term::ChooseClan, Choice::ChooseClan(c)) => {
                ctx.terms.clan = Some(c);
                true
            }
            (Term::ChooseCard(_), Choice::ChooseCard(c)) => {
                ctx.terms.cards.push(crate::state::CardId(*c));
                true
            }
            (Term::ChooseCardsTitledMore { .. }, Choice::ChooseCard(c)) => {
                ctx.terms.cards.push(crate::state::CardId(*c));
                ctx.terms.cards.len() as u8 >= self.cards_term_cap(ctx)
            }
            (Term::ChooseCardsTitledMore { .. }, Choice::Pass) => true,
            (Term::ChooseNumber { .. }, Choice::SetX(n)) => {
                ctx.terms.number = Some(*n);
                true
            }
            (Term::ChooseYielderPerContest, Choice::ChooseSeat(s)) => {
                let groups = self.state.contested_groups();
                let item = groups[ctx.terms.yields.len()]
                    .iter()
                    .copied()
                    .find(|&i| self.state.contest_owner(i) == *s)
                    .expect("a copy of the chosen Methuselah");
                ctx.terms.yields.push((item, *s));
                ctx.terms.yields.len() >= groups.len()
            }
            (Term::ChooseAshCards { n, .. }, Choice::FindCard(c)) => {
                ctx.terms.ash.push(*c);
                ctx.terms.ash.len() as u8 >= n
            }
            (Term::SeatOrCard { both, .. }, c) => {
                match *c {
                    Choice::ChooseSeat(s) => ctx.terms.chosen = Some(s),
                    Choice::ChooseCard(card) => ctx.terms.cards.push(crate::state::CardId(card)),
                    Choice::Pass => {}
                    _ => unreachable!("illegal seat-or-card choice {c:?}"),
                }
                // Both only for the titles named, read as the term is set.
                let titled = ctx
                    .calling
                    .is_some_and(|m| both.iter().any(|t| t.matches(self.state.title_of(m))));
                *c == Choice::Pass
                    || !titled
                    || (ctx.terms.chosen.is_some() && !ctx.terms.cards.is_empty())
            }
            (Term::AllocatePerChosenWithCards { .. }, Choice::AllocateTo { seat, n }) => {
                debug_assert_eq!(ctx.terms.pending.first(), Some(seat));
                ctx.terms.pending.remove(0);
                ctx.terms.alloc.push((*seat, *n));
                ctx.terms.pending.is_empty() && ctx.terms.card_pending.is_empty()
            }
            (Term::AllocatePerChosenWithCards { .. }, Choice::AllocateToCard { card, n }) => {
                let c = ctx.terms.card_pending.remove(0);
                debug_assert_eq!(c.0, *card);
                ctx.terms.card_alloc.push((c, *n));
                ctx.terms.card_pending.is_empty()
            }
            (t, c) => unreachable!("illegal terms choice {c:?} for {t:?}"),
        };
        if done {
            self.next_term(ctx);
        }
    }

    /// Apply a polling commitment; side effects that checkpoint (`caused`,
    /// `replace`, `announce_play`) run after `self.referendum` is restored.
    fn polling_apply(&mut self, ctx: &mut ReferendumCtx, choice: &Choice) -> PollingPost {
        let seat = ctx.window.current().expect("commit on closed window");
        let mut post = PollingPost::None;
        let (source, favor, n) = match choice {
            Choice::Pass => {
                ctx.window.pass();
                return PollingPost::None;
            }
            Choice::CastVotes { minion, favor } => {
                if let Some(record) = self.vampire_cast(ctx, *minion, *favor, true) {
                    ctx.records.push(record);
                    ctx.rebase(&self.state, *minion, false);
                }
                ctx.window.commit();
                return PollingPost::None;
            }
            // "Burning the Edge is worth 1 additional vote" (Eat the Rich).
            Choice::CastEdge { favor } => {
                post = PollingPost::EdgeBurned(seat);
                // Tyler McGill's +1 joins a cast already made (rules-qa
                // 74.8, as 5.1).
                if !ctx.edge_burned() {
                    for r in ctx.records.iter_mut().filter(|r| !r.canceled) {
                        if let Source::Vampire(m) = r.source {
                            let n = self.state.printed_mod(
                                m,
                                crate::cards::Stat::VotesAfterEdgeBurned,
                                crate::state::PrintedCtx::default(),
                            );
                            r.n = (r.n as i32 + n).max(0) as u8;
                        }
                    }
                }
                let bonus = ctx.def.map_or(0, |d| d.edge_bonus) as i32
                    + self
                        .state
                        .seat_printed(seat, crate::cards::Stat::EdgeVoteBonus);
                (Source::Edge(seat), *favor, (1 + bonus).max(0) as u8)
            }
            Choice::CastCardVote { favor } => {
                ctx.card_voted.push(seat);
                (Source::Card(seat), *favor, 1)
            }
            Choice::CastGrantedVotes { favor } => {
                let (_, n, per) = self.granted_votes(ctx).expect("granted votes");
                ctx.track(&self.state, Source::Granted(seat), LiveCount::RedList(per));
                (Source::Granted(seat), *favor, n)
            }
            Choice::BurnForVote { card, favor } => {
                let s = &mut self.state.seats[seat.index()];
                let (c, copy) = s.hand.take(*card as usize);
                s.to_ash(c, copy);
                post = PollingPost::Replace(seat);
                ctx.card_voted.push(seat);
                let bonus = self
                    .state
                    .seat_printed(seat, crate::cards::Stat::BurnVoteBonus);
                (Source::Card(seat), *favor, (1 + bonus).max(0) as u8)
            }
            Choice::Play {
                card,
                mode,
                actor,
                target,
            } => {
                // A card play is a commitment of the rotation: it reopens a
                // response opportunity for every other Methuselah.
                ctx.window.commit();
                return PollingPost::Play(*card, *mode, *actor, *target, seat);
            }
            other => unreachable!("illegal polling choice {other:?}"),
        };
        ctx.records.push(VoteRecord {
            source,
            seat,
            favor,
            n,
            canceled: false,
            ballots: 0,
        });
        ctx.window.commit();
        post
    }

    /// The Methuselah the calling card gives votes, how many and how many a
    /// Red List minion: the chosen minion's controller, n per Red List
    /// minion in play, torpor and allies included (Trumped-Up Charges;
    /// rules-digest D13), read as they are cast and again through the
    /// polling (`LiveCount::RedList`).
    fn granted_votes(&self, ctx: &ReferendumCtx) -> Option<(SeatId, u8, u8)> {
        if ctx.kind != RefKind::Political {
            return None;
        }
        let p = self.action.as_ref()?.card?;
        let per = cards::lookup(p.card)?.modes[p.mode as usize]
            .effects
            .iter()
            .find_map(|e| match *e {
                cards::Effect::ChosenControllerVotesPerRedList(n) => Some(n),
                _ => None,
            })?;
        let m = *ctx.terms.minions.first()?;
        let st = &self.state;
        if !st.minions[m.index()].present() {
            return None;
        }
        let n = ctx.live_count(st, LiveCount::RedList(per));
        Some((
            st.minions[m.index()].owner,
            n.clamp(0, u8::MAX as i32) as u8,
            per,
        ))
    }

    /// Vampire `m`'s cast on `favor`'s side, its toll against paid: its
    /// votes and, a priscus, its prisci ballot on the same side ("each
    /// priscus gets -1 ballot", Eat the Rich: a cast of nothing still
    /// spends the source). None if it may cast only one way (against, or
    /// in favor: Kindred Manipulation, `side_set`), or cannot pay the toll.
    fn vampire_cast(
        &mut self,
        ctx: &ReferendumCtx,
        m: MinionId,
        favor: bool,
        first: bool,
    ) -> Option<VoteRecord> {
        // A toll on votes against: the first cast only, not a turned one
        // (ANK 20221019).
        let toll = if favor || !first {
            0
        } else {
            self.vote_against_toll(ctx, m)
        };
        let n = ctx.votes_cast(&self.state, m, favor);
        let priscus = self.state.title_of(m) == crate::crypt::Title::Priscus;
        let minus = u8::from(ctx.def.is_some_and(|d| d.titled_minus) && priscus);
        let ballots =
            if ctx.may_vote(&self.state, m) && !(!favor && ctx.barred_against(&self.state, m)) {
                self.state.ballots(m).saturating_sub(minus)
            } else {
                0
            };
        if (favor && ctx.barred_favor(&self.state, m))
            || (!favor && ctx.side_set(m) == Some(true))
            || self.state.minions[m.index()].blood < toll
        {
            return None;
        }
        self.state.lose_blood(m, toll);
        // Disarming Presence: locked as it votes, a side effect (RTR
        // 19941109, RTR 19970425); a turned cast is no new vote.
        let owner = self.state.minions[m.index()].owner;
        if first
            && ctx
                .lock_casters
                .iter()
                .any(|&(s, spare)| !(spare && s == owner))
        {
            self.state.minions[m.index()].locked = true;
        }
        Some(VoteRecord {
            source: Source::Vampire(m),
            seat: self.state.minions[m.index()].owner,
            favor,
            n,
            canceled: false,
            ballots,
        })
    }

    /// The polling window closed (or the referendum was canceled): tally
    /// and resolve.
    pub(crate) fn referendum_advance(&mut self) {
        let source = match self.action.as_ref() {
            Some(a) => a.cause_source(),
            None => notes::Source::Rule(Rule::Diablerie),
        };
        self.caused(Cause::Effect(source), Self::referendum_advance_now)
    }

    fn referendum_advance_now(&mut self) {
        let mut ctx = self.referendum.take().expect("referendum context");
        // The pre-vote stage over: the polling proper, from the caller,
        // built now: a seat ousted in the stage is not polled, a referendum
        // made to fail in it still is (rules-qa 116.34).
        if ctx.pre_vote.take().is_some() && !ctx.fizzled && !ctx.canceled {
            ctx.window = PollingWindow::new(self.state.clockwise_from(ctx.caller));
            self.referendum = Some(ctx);
            self.flow = Flow::Referendum;
            return;
        }
        if ctx.fizzled {
            // Held neither to pass, fail nor be canceled: no rider keyed
            // to its result (rules-qa 43.1).
            self.referendum = Some(ctx);
            self.abort_referendum();
            self.after_referendum(false);
            return;
        }
        if ctx.canceled {
            // No tally: nothing keyed to the results happens (LSJ
            // 20010209).
            self.after_referendum(true);
            return;
        }
        if ctx.tallied {
            self.political_after_tally(ctx);
            return;
        }
        debug_assert!(ctx.step == RefStep::Polling && ctx.window.is_closed());
        ctx.cast_with_leaders(&self.state);
        let (favor, against) = ctx.tally(&self.state);
        let passed = (favor > against || ctx.auto_pass) && !ctx.forced_fail;
        if ctx.kind == RefKind::Political {
            let a = self.action.as_mut().expect("political action");
            a.referendum_passed = passed;
            a.referendum_failed = !passed;
            a.margin = if passed && !ctx.auto_pass {
                favor - against
            } else {
                0
            };
        }
        let votes: Vec<(MinionId, u8)> = ctx
            .records
            .iter()
            .filter(|r| !r.canceled)
            .filter_map(|r| match r.source {
                Source::Vampire(m) => Some((m, ctx.n_of(&self.state, r).min(255) as u8)),
                _ => None,
            })
            .collect();
        let turn = self.state.turn;
        self.state.cast_votes_before = std::mem::replace(&mut self.state.cast_votes, (turn, votes));
        // "When a referendum called by this vampire passes / fails" (Aura
        // of Invincibility): its cards already there, then the cards this
        // referendum puts on it — gone from the ash heap, nothing (ANK
        // 20220805).
        if let Some(c) = ctx.calling.filter(|_| ctx.kind == RefKind::Political) {
            let hook = if passed {
                cards::Hook::OwnReferendumPassed
            } else {
                cards::Hook::OwnReferendumFailed
            };
            let on = |x: &crate::state::CardInPlay| x.bearer() == Some(c);
            for (id, r) in self.fired_riders(hook, &HookAt::on(&on)) {
                for &e in r.effects {
                    match e {
                        cards::Effect::AddCounter(n) => self.state.cards[id.index()].counters += n,
                        cards::Effect::GoToTorpor => {
                            if self.state.minions[c.index()].ready() {
                                self.minions_to_torpor(&[c]);
                            }
                        }
                        cards::Effect::BurnSelf => {
                            if self.state.cards[id.index()].in_play {
                                self.burn_card_in_play(id);
                            }
                        }
                        other => unreachable!("not an own-referendum card rider: {other:?}"),
                    }
                }
            }
            if passed && self.state.minions[c.index()].in_play {
                for &h in &ctx.place_if_passes {
                    let ash = &self.state.seats[h.seat.index()].ash;
                    if ash.contains(&h.card) {
                        self.place_held(h, c);
                    }
                }
            }
        }
        // King's Favor: its vampire's final cast in favor, the margin no
        // more than it; the card out of the ash heap (none there: nothing).
        if passed && ctx.kind == RefKind::Political {
            let (favor, against) = ctx.tally(&self.state);
            for &(h, modifier) in &ctx.narrow_pass {
                let cast = ctx
                    .records
                    .iter()
                    .find(|r| !r.canceled && r.source == Source::Vampire(h.minion))
                    .filter(|r| r.favor)
                    .map(|r| ctx.n_of(&self.state, r));
                let Some(calling) = ctx.calling else { continue };
                if cast.is_some_and(|n| favor.saturating_sub(against) <= n) {
                    let ash = &mut self.state.seats[h.seat.index()].ash;
                    let k = (0..ash.len())
                        .rev()
                        .find(|&k| ash.copy(k) == *h.copy)
                        .or_else(|| ash.iter().rposition(|&c| c == h.card));
                    if let Some(k) = k {
                        let (card, copy) = ash.take(k);
                        let id = self.enter_play(crate::state::CardInPlay {
                            chosen: vec![h.minion, calling],
                            ..crate::state::CardInPlay::entering(card, copy, h.seat, None, h.mode)
                        });
                        self.state.layers.push(cards::Layer {
                            scope: cards::Scope::InPlay,
                            modifier,
                            source: id,
                        });
                    }
                }
            }
        }
        // Rant!: its acting vampire, the referendum failed.
        if !passed {
            for &(m, n) in &ctx.fail_damage {
                if self.state.minions[m.index()].present() {
                    self.damage_out_of_combat(m, n, false);
                }
            }
            // Loyalist: the acting vampire's sect read now (D13); up to its
            // blood, 0 offered (rules-qa 124.267).
            if let Some(acting) = self.action.as_ref().map(|a| a.acting) {
                for &(seat, to, up_to, sect) in &ctx.fail_moves {
                    let a = &self.state.minions[acting.index()];
                    if a.present()
                        && a.is_vampire()
                        && self.state.sect_of(acting) == Some(sect)
                        && self.state.minions[to.index()].present()
                        && to != acting
                    {
                        self.interrupts
                            .push(crate::draws::Interrupt::MoveBloodUpTo {
                                seat,
                                from: acting,
                                to,
                                max: up_to.min(a.blood),
                            });
                    }
                }
            }
            // The Final Nights: held and failed, not canceled (rules-qa 43.1).
            let burn = (ctx.kind == RefKind::Political)
                .then(|| self.action.as_ref().and_then(|a| a.card))
                .flatten()
                .and_then(|p| {
                    cards::lookup(p.card)?.modes[p.mode as usize]
                        .effects
                        .iter()
                        .find_map(|e| match *e {
                            cards::Effect::CallerBurnsBloodIfReferendumFails(n) => Some(n),
                            _ => None,
                        })
                });
            if let (Some(n), Some(m)) = (burn, ctx.calling) {
                if self.state.minions[m.index()].present() {
                    self.state.burn_blood(m, n);
                }
            }
            // A referendum made to fail with the votes for it: no
            // difference.
            let margin = against.saturating_sub(favor) as i32;
            let mut loss = vec![0; self.state.seats.len()];
            for &(base, per_vote) in &ctx.fail_pool {
                loss[ctx.caller.index()] += base as i32 + per_vote as i32 * margin;
            }
            if loss.iter().any(|&l| l > 0) {
                self.burn_pool_batch(&loss);
            }
        }
        // Traditionalist: once a turn, its vampire's votes against a failed
        // referendum.
        if !passed {
            let on = |x: &crate::state::CardInPlay| x.bearer().is_some();
            for (id, r) in
                self.fired_riders(cards::Hook::BearerVotedAgainstFailed, &HookAt::on(&on))
            {
                let host = self.state.cards[id.index()].bearer().expect("its bearer");
                let against = ctx
                    .records
                    .iter()
                    .any(|v| !v.canceled && !v.favor && v.source == Source::Vampire(host));
                if against
                    && self.state.cards[id.index()].spent_turn != turn
                    && self.state.minions[host.index()].ready()
                {
                    self.state.cards[id.index()].spent_turn = turn;
                    for &e in r.effects {
                        match e {
                            cards::Effect::AddHostBlood(n) => self.state.gain_blood(host, n),
                            other => unreachable!("not a voted-against rider: {other:?}"),
                        }
                    }
                }
            }
        }
        // Malkavian Rider Clause: no "this turn" — until it is used.
        if passed {
            for &s in &ctx.rider_clauses {
                self.state.seats[s.index()].auto_pass_lasting = true;
            }
        }
        // Charming Lobby's referendum passed: the next one passes (no "this
        // turn").
        let lobby = self
            .action
            .as_ref()
            .and_then(|a| a.lobby)
            .filter(|_| ctx.kind == RefKind::Political);
        if passed
            && lobby.is_some_and(|p| {
                cards::lookup(p.card).is_some_and(|d| {
                    d.modes[p.mode as usize]
                        .effects
                        .contains(&cards::Effect::NextReferendumPassesForAll)
                })
            })
        {
            self.state.auto_pass_any.0 = 1;
        }
        // "The attached vampire burns 1 blood after a referendum passes"
        // (Condemnation: Mute [DAI]): any referendum.
        if passed {
            let hook = cards::Hook::AnyReferendumPassed;
            let on = |c: &crate::state::CardInPlay| c.bearer().is_some();
            for (id, r) in self.fired_riders(hook, &HookAt::on(&on)) {
                let host = self.state.cards[id.index()].bearer().expect("its host");
                for &e in r.effects {
                    match e {
                        cards::Effect::HostBurnBlood(n) => {
                            if self.state.burn_blood_or_life(host, n) {
                                self.lifeless(host);
                            }
                        }
                        other => self.apply_rider_effect(id, other, hook),
                    }
                }
            }
        }
        // Merged Enzo Giovanni: any referendum failed, a forced fail too;
        // each vampire's controller's prey, read now (rules-qa 124.42).
        if !passed {
            let mut loss = vec![0i32; self.state.seats.len()];
            for m in 0..self.state.minions.len() {
                let v = &self.state.minions[m];
                if !v.present() {
                    continue;
                }
                let s = v.owner;
                let hook = cards::Hook::AnyReferendumFailed;
                for r in self.printed_riders(MinionId(m as u32), hook, None) {
                    for e in r.effects {
                        match *e {
                            cards::Effect::PreyBurnsPool(n) if self.state.prey(s) != s => {
                                loss[self.state.prey(s).index()] += n as i32;
                            }
                            cards::Effect::PreyBurnsPool(_) => {}
                            other => unreachable!("not a referendum rider effect: {other:?}"),
                        }
                    }
                }
            }
            if loss.iter().any(|&n| n > 0) {
                self.burn_pool_batch(&loss);
            }
        }
        // Carlak: any referendum's tally, a blood hunt's too; a Methuselah
        // casting against by any source, none in favor.
        let only_against = (0..self.state.seats.len())
            .filter(|&i| {
                let cast = |favor: bool| {
                    ctx.records.iter().any(|r| {
                        r.seat.index() == i && !r.canceled && r.favor == favor && r.by_methuselah()
                    })
                };
                cast(false) && !cast(true)
            })
            .count() as i32;
        if only_against > 0 {
            for i in 0..self.state.minions.len() {
                let m = MinionId(i as u32);
                if !self.state.minions[i].present() {
                    continue;
                }
                let n = self.state.printed_mod(
                    m,
                    cards::Stat::BloodPerOnlyAgainstMethuselah,
                    crate::state::PrintedCtx::default(),
                );
                if n > 0 {
                    self.state
                        .gain_blood(m, (n * only_against).min(u8::MAX as i32) as u8);
                }
            }
        }
        match ctx.kind {
            RefKind::BloodHunt { diablerist } => {
                if passed {
                    if self.defer_hunt_burn(diablerist) {
                        // Waiting in the referendum (`advance` left a
                        // placeholder), its end settled with the burn.
                        self.flow = Flow::Referendum;
                        return;
                    }
                    self.hunt_burn_now(diablerist);
                }
                self.end_blood_hunt();
            }
            RefKind::Political => {
                // Scorn of Adonis: paid at the tally, before the effects.
                if ctx.scorn > 0 {
                    let mut loss = vec![0i32; self.state.seats.len()];
                    for r in ctx
                        .records
                        .iter()
                        .filter(|r| !r.canceled && !r.favor && r.by_methuselah())
                    {
                        loss[r.seat.index()] = ctx.scorn as i32;
                    }
                    self.burn_pool_batch(&loss);
                }
                // Treachery [PRE]: at the tally, before the effects (RTR
                // 20010711), every Methuselah but the caller's controller.
                if !ctx.favor_penalty.is_empty() {
                    let n: i32 = ctx.favor_penalty.iter().map(|&n| n as i32).sum();
                    let mut loss = vec![0i32; self.state.seats.len()];
                    for r in ctx
                        .records
                        .iter()
                        .filter(|r| !r.canceled && r.favor && r.by_methuselah())
                    {
                        if r.seat != ctx.caller {
                            loss[r.seat.index()] = n;
                        }
                    }
                    self.burn_pool_batch(&loss);
                }
                // Bribes: gained at the tally, by the Methuselahs casting
                // only in favor.
                for &(p, n) in &ctx.bribes {
                    for i in 0..self.state.seats.len() {
                        let s = SeatId(i as u8);
                        let cast = |favor: bool| {
                            ctx.records.iter().any(|r| {
                                r.seat == s && !r.canceled && r.favor == favor && r.by_methuselah()
                            })
                        };
                        if s != p && cast(true) && !cast(false) {
                            self.state.gain_pool(s, n as i32);
                        }
                    }
                }
                // Hartmut Stover, Cheval de Bataille: not a cost (no blood,
                // none burned), and Methuselah ballots burn nothing (rules-qa
                // 49.2).
                {
                    let printed = ctx.calling.map_or(0, |c| {
                        self.state
                            .printed_mod(
                                c,
                                cards::Stat::AgainstCastersBurnBlood,
                                crate::state::PrintedCtx::default(),
                            )
                            .max(0) as u8
                    });
                    let n = printed.saturating_add(ctx.blood_against);
                    if n > 0 {
                        for r in ctx.records.iter().filter(|r| !r.canceled && !r.favor) {
                            if let Source::Vampire(m) = r.source {
                                if self.state.minions[m.index()].present() {
                                    self.state.burn_blood(m, n);
                                }
                            }
                        }
                    }
                }
                // Madrigal [MEL]: by the final sides, nothing if its vampire
                // abstained (LSJ 20020123); not a cost.
                for &(v, gain, burn) in &ctx.side_blood {
                    let side = |m: MinionId| {
                        ctx.records
                            .iter()
                            .find(|r| !r.canceled && r.source == Source::Vampire(m))
                            .map(|r| r.favor)
                    };
                    let Some(own) = side(v) else {
                        continue;
                    };
                    for r in ctx.records.iter().filter(|r| !r.canceled) {
                        if let Source::Vampire(m) = r.source {
                            if self.state.minions[m.index()].present() {
                                if r.favor == own {
                                    self.state.gain_blood(m, gain);
                                } else {
                                    self.state.burn_blood(m, burn);
                                }
                            }
                        }
                    }
                }
                // Marcos Belegrad: each Methuselah casting against, by any
                // source of theirs, burns pool once results are tallied —
                // once each (rules-qa 51.1).
                if let Some(c) = ctx.calling {
                    let n = self
                        .state
                        .printed_mod(
                            c,
                            cards::Stat::AgainstMethuselahsBurnPool,
                            crate::state::PrintedCtx::default(),
                        )
                        .max(0);
                    if n > 0 {
                        let mut loss = vec![0i32; self.state.seats.len()];
                        for r in ctx
                            .records
                            .iter()
                            .filter(|r| !r.canceled && !r.favor && r.by_methuselah())
                        {
                            loss[r.seat.index()] = n;
                        }
                        self.burn_pool_batch(&loss);
                    }
                }
                // Terrifisto: his choice once results are tallied, before the
                // effects (rules-qa 51.1's moment); the effects follow it
                // (`ReferendumCtx::tallied`).
                if let Some(c) = ctx.calling {
                    let n = self
                        .state
                        .printed_mod(
                            c,
                            cards::Stat::DamagesAgainstVoterForBlood,
                            crate::state::PrintedCtx::default(),
                        )
                        .max(0) as u8;
                    if n > 0 {
                        ctx.tallied = true;
                        let seat = self.state.minions[c.index()].owner;
                        self.referendum = Some(ctx);
                        self.flow = Flow::Referendum;
                        self.interrupts
                            .push(crate::draws::Interrupt::DamageVoterForBlood {
                                seat,
                                minion: c,
                                n,
                            });
                        return;
                    }
                }
                self.political_after_tally(ctx);
            }
        }
    }

    /// A political referendum tallied: its terms' shortfall, the passed
    /// referendum's choices, then its effects.
    fn political_after_tally(&mut self, mut ctx: ReferendumCtx) {
        let passed = self
            .action
            .as_ref()
            .expect("political action")
            .referendum_passed;
        let def = ctx.def.expect("political definition");
        if passed && def.effect == RefEffect::MoveAllocatedFromChosen {
            let chosen = ctx.terms.chosen.expect("chosen Methuselah");
            let total: u8 = ctx.terms.alloc.iter().map(|(_, n)| *n).sum();
            let available = self.state.seats[chosen.index()].pool.max(0) as u8;
            if available < total {
                ctx.step = RefStep::Shortfall { points: available };
                ctx.terms.pending = ctx
                    .terms
                    .alloc
                    .iter()
                    .filter(|(_, n)| *n > 0)
                    .map(|(s, _)| *s)
                    .collect();
                self.referendum = Some(ctx);
                self.flow = Flow::Referendum;
                return;
            }
        }
        let keeps = def.effect.keeps_by_repaying();
        let weapons = matches!(
            def.effect,
            RefEffect::BurnWeaponsUnlessKept | RefEffect::BurnLocationsUnlessKept
        );
        if passed && (def.effect.chooses_vampires() || keeps || def.effect.chooses_at_passage()) {
            ctx.step = RefStep::Choose;
            ctx.terms.pending = self
                .state
                .clockwise_from(ctx.caller)
                .into_iter()
                .filter(|&s| {
                    if weapons {
                        !self.kept_candidates(def.effect, s).is_empty()
                    } else if keeps {
                        !self.allies_of(s).is_empty()
                    } else if def.effect == RefEffect::PutInPlayClanMayJoinSect {
                        !self.sect_joiners(&ctx, s).is_empty()
                    } else if def.effect == RefEffect::EachBurnsOwnUncontrolledVampire {
                        !self.uncontrolled_vampires(s).is_empty()
                    } else {
                        !self.ready_vampires_of(s).is_empty()
                    }
                })
                .collect();
            if !ctx.terms.pending.is_empty() {
                self.referendum = Some(ctx);
                self.flow = Flow::Referendum;
                return;
            }
        }
        self.resolve_political(ctx);
    }

    /// The clan and sect the political action card offers to join (its
    /// `Modifier::ClanMayJoinSect` layer: Ravnos Acceptance).
    fn joined_sect(&self) -> Option<(&'static str, Sect)> {
        let p = self.action.as_ref()?.card?;
        cards::lookup(p.card)?.modes[p.mode as usize]
            .effects
            .iter()
            .find_map(|e| match *e {
                cards::Effect::Layer(cards::Modifier::ClanMayJoinSect { clan, sect }) => {
                    Some((clan, sect))
                }
                _ => None,
            })
    }

    /// `s`'s vampires in play, torpor too, of the card's clan, not of its
    /// sect yet and not picked yet, arena order (rules-digest D11, D28).
    fn sect_joiners(&self, ctx: &ReferendumCtx, s: SeatId) -> Vec<MinionId> {
        let Some((clan, sect)) = self.joined_sect() else {
            return Vec::new();
        };
        self.state
            .minions_of(s)
            .filter(|&m| {
                let v = &self.state.minions[m.index()];
                v.present()
                    && v.is_vampire()
                    && v.clan() == Some(clan)
                    && v.actual_sect() != Some(sect)
                    && !ctx.terms.picks.iter().any(|&(_, k)| k == m)
            })
            .collect()
    }

    /// The slots of `s`'s uncontrolled region holding a vampire, an imbued
    /// not one (rules-qa 87.8).
    fn uncontrolled_vampires(&self, s: SeatId) -> Vec<u8> {
        let st = &self.state;
        st.seats[s.index()]
            .uncontrolled
            .iter()
            .enumerate()
            .filter(|(_, slot)| match slot.card {
                crate::state::CREATED => slot
                    .banished
                    .as_ref()
                    .is_some_and(|b| st.minions[b.minion.index()].is_vampire()),
                c => !CRYPT[c as usize].imbued,
            })
            .map(|(i, _)| i as u8)
            .collect()
    }

    /// The ready vampires `s` controls, arena order (a choice of
    /// `RefStep::Choose`).
    pub(crate) fn ready_vampires_of(&self, s: SeatId) -> Vec<MinionId> {
        self.state
            .minions_of(s)
            .filter(|&m| {
                let v = &self.state.minions[m.index()];
                v.is_vampire() && v.ready()
            })
            .collect()
    }

    /// The allies `s` controls, arena order (Kindred Segregation's
    /// choice).
    fn allies_of(&self, s: SeatId) -> Vec<MinionId> {
        self.state
            .minions_of(s)
            .filter(|&m| self.state.minions[m.index()].is_ally())
            .collect()
    }

    /// An ally's pool cost to recruit (Kindred Segregation): its card's
    /// pool cost — 0 for a blood cost, or an ally with no card (RTR
    /// 20010711, LSJ 20060409).
    pub fn ally_pool_cost(&self, m: MinionId) -> i32 {
        match self.state.minions[m.index()]
            .kind
            .ally_card()
            .map(|c| crate::library::LIBRARY[c as usize].pool_cost)
        {
            Some(crate::library::Cost::Fixed(n)) => n as i32,
            _ => 0,
        }
    }

    /// The pool `s` has committed to keep allies so far (Kindred
    /// Segregation), paid as the referendum resolves.
    fn kept_cost(&self, ctx: &ReferendumCtx, s: SeatId) -> i32 {
        let allies: i32 = ctx
            .terms
            .picks
            .iter()
            .filter(|(p, _)| *p == s)
            .map(|&(_, m)| self.ally_pool_cost(m))
            .sum();
        let weapons: i32 = ctx
            .terms
            .kept_cards
            .iter()
            .filter(|(p, _)| *p == s)
            .map(|&(_, c)| card_pool_cost(self.state.cards[c.index()].card))
            .sum();
        allies + weapons
    }

    /// The cards in play of `s`'s a keep-by-repaying referendum burns: the
    /// weapons on their minions (Peace Treaty), or the locations they
    /// control, on a minion or not (Jericho Founding).
    fn kept_candidates(&self, effect: RefEffect, s: SeatId) -> Vec<CardId> {
        if effect != RefEffect::BurnLocationsUnlessKept {
            return self.weapons_of(s);
        }
        let st = &self.state;
        (0..st.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                let card = &st.cards[c.index()];
                card.present()
                    && crate::library::LIBRARY[card.card as usize]
                        .labels
                        .contains(&crate::library::Label::Location)
                    && st.card_controller(c) == s
            })
            .collect()
    }

    /// The weapons on `s`'s minions (Peace Treaty).
    fn weapons_of(&self, s: SeatId) -> Vec<CardId> {
        let st = &self.state;
        (0..st.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                let card = &st.cards[c.index()];
                card.present()
                    && cards::is_weapon(card.card)
                    && card
                        .bearer()
                        .is_some_and(|m| st.minions[m.index()].owner == s)
            })
            .collect()
    }

    fn choose_request(&self, ctx: &ReferendumCtx) -> DecisionRequest {
        let seat = ctx.terms.pending[0];
        let options = if let Some(d) = ctx.def.filter(|d| {
            matches!(
                d.effect,
                RefEffect::BurnWeaponsUnlessKept | RefEffect::BurnLocationsUnlessKept
            )
        }) {
            // Each card kept in turn, while the pool covers its cost.
            let left = self.state.seats[seat.index()].pool - self.kept_cost(ctx, seat);
            std::iter::once(Choice::Pass)
                .chain(
                    self.kept_candidates(d.effect, seat)
                        .into_iter()
                        .filter(|c| !ctx.terms.kept_cards.iter().any(|(_, k)| k == c))
                        .filter(|c| card_pool_cost(self.state.cards[c.index()].card) <= left)
                        .map(|c| Choice::ChooseCard(c.0)),
                )
                .collect()
        } else if ctx
            .def
            .is_some_and(|d| d.effect == RefEffect::BurnAlliesUnlessKept)
        {
            // Each ally kept in turn, while the pool covers its cost (down
            // to 0: the cost ousts).
            let left = self.state.seats[seat.index()].pool - self.kept_cost(ctx, seat);
            std::iter::once(Choice::Pass)
                .chain(
                    self.allies_of(seat)
                        .into_iter()
                        .filter(|m| !ctx.terms.picks.iter().any(|(_, k)| k == m))
                        .filter(|&m| self.ally_pool_cost(m) <= left)
                        .map(Choice::ChooseMinion),
                )
                .collect()
        } else if ctx
            .def
            .is_some_and(|d| d.effect == RefEffect::EachBurnsOwnUncontrolledVampire)
        {
            // "Burns a vampire": one, no pass.
            self.uncontrolled_vampires(seat)
                .into_iter()
                .map(Choice::Slot)
                .collect()
        } else if ctx
            .def
            .is_some_and(|d| d.effect == RefEffect::PutInPlayClanMayJoinSect)
        {
            // Each vampire's own choice, one at a time, until a pass.
            std::iter::once(Choice::Pass)
                .chain(
                    self.sect_joiners(ctx, seat)
                        .into_iter()
                        .map(Choice::ChooseMinion),
                )
                .collect()
        } else {
            std::iter::once(Choice::Pass)
                .chain(
                    self.ready_vampires_of(seat)
                        .into_iter()
                        .map(Choice::ChooseMinion),
                )
                .collect()
        };
        DecisionRequest::new(seat, WindowLabel::ReferendumTerms, options)
    }

    fn resolve_political(&mut self, ctx: ReferendumCtx) {
        let passed = self
            .action
            .as_ref()
            .expect("political action")
            .referendum_passed;
        if passed {
            let acting = self.action.as_ref().expect("political action").acting;
            self.state.minions[acting.index()].referendum_passed_turn = true;
            let def = ctx.def.expect("political definition");
            if def.effect != RefEffect::BloodHuntChosen {
                self.apply_referendum_effect(def.effect, &ctx);
            }
        }
        // Alvaro "abstained": no vote or ballot standing, title or not
        // (LSJ 20010526); never worse to take, so gained (rules-qa 53.5).
        for i in 0..self.state.minions.len() {
            let m = MinionId(i as u32);
            let v = &self.state.minions[m.index()];
            if !v.present()
                || ctx
                    .records
                    .iter()
                    .any(|r| !r.canceled && r.source == Source::Vampire(m))
            {
                continue;
            }
            let n = self.state.printed_mod(
                m,
                cards::Stat::BloodIfAbstained,
                crate::state::PrintedCtx::default(),
            );
            if n > 0 {
                self.state.gain_blood(m, n as u8);
            }
        }
        // A blood hunt referendum burns as a diablerie's does (Genina,
        // Redline): the burn may wait, the action's end with it.
        let hunted = if passed && ctx.is_blood_hunt() {
            self.chosen_still_legal(&ctx)
        } else {
            None
        };
        if let Some(m) = hunted {
            if !self.state.minions[m.index()].is_vampire() {
                self.burn_minion(m);
            } else if self.defer_hunt_burn(m) {
                self.flow = Flow::Referendum;
                return;
            } else {
                self.hunt_burn_now(m);
            }
        }
        self.after_referendum(true);
    }

    /// The political action card put in play, its caller's (Raising the
    /// Portcullis, Fanfare for Elysium [MEL]).
    fn political_card_in_play(&mut self, ctx: &ReferendumCtx) {
        let a = self.action.as_ref().expect("political action");
        let (seat, play) = (a.seat, a.card.expect("a political action card"));
        // "A Methuselah can have only one" (Raising the
        // Portcullis): not a second.
        let one = cards::lookup(play.card).is_some_and(|d| {
            d.modes[play.mode as usize]
                .requires
                .contains(&cards::Requirement::OnePerMethuselah)
        });
        if !(one && self.state.controls_card_copy(seat, play.card)) {
            // The Methuselahs its terms chose, remembered (Rumors of
            // Gehenna, The Meddling of Semsith).
            let mut against = crate::ids::SeatSet::EMPTY;
            for &s in ctx.terms.seats.iter().chain(ctx.terms.chosen.iter()) {
                against.0 |= crate::ids::SeatSet::single(s).0;
            }
            self.place_now(
                crate::state::CardInPlay {
                    against,
                    ..crate::state::CardInPlay::entering(
                        play.card, *play.copy, seat, None, play.mode,
                    )
                },
                ModeLayers::Push,
                false,
            );
            self.action
                .as_mut()
                .expect("political action")
                .card_entered_play = true;
        }
    }

    /// Effects of a passed referendum; pool losses are simultaneous, ousts
    /// resolved as a batch (spec §6.5.4).
    fn apply_referendum_effect(&mut self, effect: RefEffect, ctx: &ReferendumCtx) {
        let n_seats = self.state.seats.len();
        let mut loss = vec![0i32; n_seats];
        let mut gain = vec![0i32; n_seats];
        {
            let st = &self.state;
            match effect {
                RefEffect::BurnAllocated => {
                    for &(s, n) in &ctx.terms.alloc {
                        loss[s.index()] += n as i32;
                    }
                }
                RefEffect::BurnAllocatedChosenDiscardsUpTo(n) => {
                    for &(s, k) in &ctx.terms.alloc {
                        loss[s.index()] += k as i32;
                    }
                    self.interrupts
                        .push(crate::draws::Interrupt::DiscardFromHandOf {
                            seat: ctx.caller,
                            of: ctx.terms.chosen,
                            up_to: Some((n, 0, cards::CardFilter::Any)),
                        });
                }
                RefEffect::BurnAllocatedChosenGains(n) => {
                    for &(s, k) in &ctx.terms.alloc {
                        loss[s.index()] += k as i32;
                    }
                    gain[ctx.terms.chosen.expect("chosen").index()] += n as i32;
                }
                RefEffect::MoveAllocatedFromChosen => {
                    let alloc = if ctx.terms.realloc.is_empty() {
                        &ctx.terms.alloc
                    } else {
                        &ctx.terms.realloc
                    };
                    let chosen = ctx.terms.chosen.expect("chosen");
                    for &(s, n) in alloc {
                        gain[s.index()] += n as i32;
                        loss[chosen.index()] += n as i32;
                    }
                }
                RefEffect::BurnPerMinion { of, n, base } => {
                    for s in st.clockwise_from(ctx.caller) {
                        loss[s.index()] += base as i32;
                    }
                    for m in &st.minions {
                        let counted = match of {
                            cards::PerMinion::Any => true,
                            cards::PerMinion::Locked => m.locked,
                            cards::PerMinion::VampireInTorpor => m.is_vampire() && m.in_torpor,
                            cards::PerMinion::VampireOfClan(c) => {
                                m.is_vampire() && m.clan() == Some(c)
                            }
                        };
                        if m.present() && counted {
                            loss[m.owner.index()] += n as i32;
                        }
                    }
                }
                // Each Methuselah's pool read before any moves (spec §6.5.4);
                // as much as there is (rules-qa 17.4), never the caller's own.
                RefEffect::StealPoolFromEach { n, from } => {
                    for s in st.clockwise_from(ctx.caller) {
                        if s != ctx.caller && cards::seat_filter_holds(from, st, ctx.caller, s) {
                            let k = (n as i32).min(st.seats[s.index()].pool.max(0));
                            loss[s.index()] += k;
                            gain[ctx.caller.index()] += k;
                        }
                    }
                }
                RefEffect::ChosenBurnOthersGain(n) => {
                    for s in st.clockwise_from(ctx.caller) {
                        if ctx.terms.seats.contains(&s) {
                            loss[s.index()] += n as i32;
                        } else {
                            gain[s.index()] += n as i32;
                        }
                    }
                }
                RefEffect::GainPerReadyClan => {
                    for s in st.clockwise_from(ctx.caller) {
                        let mut clans: Vec<&str> = st
                            .minions_of(s)
                            .filter(|&m| {
                                let v = &st.minions[m.index()];
                                v.ready() && v.is_vampire()
                            })
                            .filter_map(|m| st.minions[m.index()].clan())
                            .collect();
                        clans.sort_unstable();
                        clans.dedup();
                        gain[s.index()] += clans.len() as i32;
                    }
                }
                RefEffect::BurnChosen {
                    base,
                    young_bonus,
                    young_cap,
                } => {
                    for &s in &ctx.terms.seats {
                        loss[s.index()] += base as i32;
                        if st.minions_of(s).any(|m| {
                            st.minions[m.index()].ready()
                                && st
                                    .capacity_by(m, ctx.caller)
                                    .is_some_and(|c| c <= young_cap)
                        }) {
                            loss[s.index()] += young_bonus as i32;
                        }
                    }
                }
                RefEffect::GainPerClanVampire => {
                    let clan = ctx.terms.clan.expect("chosen clan");
                    for m in &st.minions {
                        if m.present() && m.clan() == Some(clan) {
                            gain[m.owner.index()] += 1;
                        }
                    }
                }
                RefEffect::AnarchSalon => {
                    for (i, m) in st.minions.iter().enumerate() {
                        if m.present() && st.sect_of(MinionId(i as u32)) == Some(Sect::Anarch) {
                            gain[m.owner.index()] = 1;
                        }
                    }
                }
                RefEffect::LockChosenBurnAllocated => {
                    for &(s, n) in &ctx.terms.alloc {
                        loss[s.index()] += n as i32;
                    }
                }
                // A gain then a loss, the loss in all cases (ANK
                // 20180813); no choice gains (or burns) nothing (rules-qa
                // 49.1). The capacity is read as it resolves.
                RefEffect::GainChosenCapacityBurn(n) => {
                    for s in st.clockwise_from(ctx.caller) {
                        loss[s.index()] += n as i32;
                    }
                    for &(s, m) in &ctx.terms.picks {
                        gain[s.index()] += st.capacity_by(m, ctx.caller).unwrap_or(0) as i32;
                    }
                }
                RefEffect::GainBurnPredatorsChosenCapacity(n) => {
                    for s in st.clockwise_from(ctx.caller) {
                        gain[s.index()] += n as i32;
                        let predator = st.predator(s);
                        for &(p, m) in &ctx.terms.picks {
                            if p == predator && p != s {
                                loss[s.index()] +=
                                    st.capacity_by(m, ctx.caller).unwrap_or(0) as i32;
                            }
                        }
                    }
                }
                RefEffect::GainPerVampireCapacityAtLeast { cap, n } => {
                    for (i, m) in st.minions.iter().enumerate() {
                        if m.present()
                            && m.is_vampire()
                            && st
                                .capacity_by(MinionId(i as u32), ctx.caller)
                                .is_some_and(|c| c >= cap)
                        {
                            gain[m.owner.index()] += n as i32;
                        }
                    }
                }
                RefEffect::GainPerMinion(n) => {
                    for m in st.minions.iter().filter(|m| m.present()) {
                        gain[m.owner.index()] += n as i32;
                    }
                }
                // The gain then the burn (one batch below); a minion card on
                // a minion is its controller's (rules-digest D5).
                RefEffect::GainThenBurnPerControlled { gain: g, cards: of } => {
                    for (i, seat) in st.seats.iter().enumerate() {
                        if !seat.ousted {
                            gain[i] += g as i32;
                        }
                    }
                    for (i, c) in st.cards.iter().enumerate() {
                        if c.present()
                            && !c.effect_only
                            && c.body.is_none()
                            && !cards::became(c.card, c.mode)
                            && of
                                .iter()
                                .any(|&f| st.card_in_play_matches(CardId(i as u32), f))
                        {
                            loss[st.card_controller(CardId(i as u32)).index()] += 1;
                        }
                    }
                }
                RefEffect::Banish
                | RefEffect::Expel
                | RefEffect::BurnSource
                | RefEffect::BurnAlliesUnlessKept
                | RefEffect::BurnWeaponsUnlessKept
                | RefEffect::BurnLocationsUnlessKept
                | RefEffect::BurnBloodPerPick
                | RefEffect::PutOnChosen { .. }
                | RefEffect::PutOnCaller { .. }
                | RefEffect::CallerTitle(_)
                | RefEffect::PutInPlay
                | RefEffect::PutInPlayLockBelow(_)
                | RefEffect::BurnSourceVampire
                | RefEffect::StealSourceVampire
                | RefEffect::StealSource
                | RefEffect::BurnChosenMinion
                | RefEffect::NextOustPool
                | RefEffect::DamageYourCorrupted(_)
                | RefEffect::ChosenTakesChosenCard
                | RefEffect::BurnChosenCard
                | RefEffect::RemoveChosen
                | RefEffect::ChosenVampireTakesChosenCard
                | RefEffect::ChosenShuffleFromAsh(_)
                | RefEffect::ChosenDamagedByItsVotes
                | RefEffect::DamageChosen(_)
                | RefEffect::AshChosenToHand
                | RefEffect::BloodToCapacityAtLeast { .. }
                | RefEffect::BurnSourceCountersInFavor
                | RefEffect::BloodHuntChosen
                | RefEffect::BurnBloodCapacityBelow { .. }
                | RefEffect::ChosenLosesTitle
                | RefEffect::PoolOrBurnChosen { .. }
                | RefEffect::LastingOnChosen
                | RefEffect::LastingAgainstEachChosenSeat
                | RefEffect::PutInPlayClanMayJoinSect
                | RefEffect::EachBurnsOwnUncontrolledVampire
                | RefEffect::CounterAgainstEachChosenSeat { .. }
                | RefEffect::SourceAllyBecomesRedList
                | RefEffect::ChosenSeatLocksAllSkipUnlock
                | RefEffect::ChosenPrinceLosesCityToChosen
                | RefEffect::LockClanVampires
                | RefEffect::ClanBurnsBloodThenEmptyToTorpor { .. }
                | RefEffect::ChosenGainsEdge
                | RefEffect::ChosenSeatsYield
                | RefEffect::ReverseTurnOrder => {}
                RefEffect::CallerGainsPool(n) => gain[ctx.caller.index()] += n as i32,
                RefEffect::CallerPoolPerReadyClanVotersBlood(clan) => {
                    gain[ctx.caller.index()] += st
                        .minions_of(ctx.caller)
                        .filter(|&m| {
                            let v = &st.minions[m.index()];
                            v.ready() && v.is_vampire() && v.clan() == Some(clan)
                        })
                        .count() as i32;
                }
                RefEffect::ChosenGainBlood { .. } => {}
                RefEffect::PoolPerReadySect(sects) => {
                    for (i, v) in self.state.minions.iter().enumerate() {
                        let m = MinionId(i as u32);
                        if v.is_vampire()
                            && v.ready()
                            && self.state.sect_of(m).is_some_and(|s| sects.contains(&s))
                            && !self.state.seats[v.owner.index()].ousted
                        {
                            gain[v.owner.index()] += 1;
                        }
                    }
                }
                RefEffect::BloodToChosenEach
                | RefEffect::MoveDistributedFromFirst
                | RefEffect::CallerHandSizeForGame(_)
                | RefEffect::CallerContestsChosenTitle
                | RefEffect::BurnVampiresBleedAtLeast(_)
                | RefEffect::UnlockCallerAndChosen => {}
                RefEffect::BurnEdgeToUntitle(n) => {
                    if st.seats[ctx.caller.index()].has_edge {
                        if let Some(&m) = ctx.terms.minions.first() {
                            if st.minions[m.index()].in_play {
                                loss[st.minions[m.index()].owner.index()] += n as i32;
                            }
                        }
                    }
                }
                // The holder chosen as the terms are set, not re-read (LSJ
                // 19980623).
                RefEffect::ChosenBurnsPoolCardBurned(n) | RefEffect::ChosenBurnsPool(n) => {
                    if let Some(s) = ctx.terms.chosen {
                        loss[s.index()] += n as i32;
                    }
                }
                RefEffect::BurnEachPlusChosen { each, more } => {
                    for s in st.clockwise_from(ctx.caller) {
                        loss[s.index()] += each as i32;
                    }
                    if let Some(s) = ctx.terms.chosen {
                        loss[s.index()] += more as i32;
                    }
                }
                // Every vampire card in the prey's ash heap, an imbued not.
                RefEffect::BurnPerPreyAshVampires => {
                    for s in st.clockwise_from(ctx.caller) {
                        loss[s.index()] += st.seats[st.prey(s).index()]
                            .ash_crypt
                            .iter()
                            .filter(|&&c| !crate::crypt::CRYPT[c as usize].imbued)
                            .count() as i32;
                    }
                }
                // Each controller once (the card's cap), of the cards still
                // there.
                RefEffect::BurnChosenCardsControllersBurn(n) => {
                    let mut seats: Vec<SeatId> = ctx
                        .terms
                        .cards
                        .iter()
                        .filter(|c| st.cards[c.index()].present())
                        .map(|&c| st.card_controller(c))
                        .collect();
                    seats.sort_unstable_by_key(|s| s.0);
                    seats.dedup();
                    for s in seats {
                        loss[s.index()] += n as i32;
                    }
                }
                RefEffect::BurnChosenPlusIfTitled { base, bonus } => {
                    for &s in &ctx.terms.seats {
                        loss[s.index()] += base as i32;
                        if st.minions_of(s).any(|m| {
                            st.minions[m.index()].is_vampire()
                                && st.minions[m.index()].ready()
                                && st.title_of(m) != crate::crypt::Title::None
                        }) {
                            loss[s.index()] += bonus as i32;
                        }
                    }
                }
                RefEffect::BurnChosenPlusIfBig { base, bonus, cap } => {
                    for &s in &ctx.terms.seats {
                        loss[s.index()] += base as i32;
                        if st.minions_of(s).any(|m| {
                            st.minions[m.index()].is_vampire()
                                && st.minions[m.index()].ready()
                                && st.capacity_by(m, ctx.caller).is_some_and(|c| c >= cap)
                        }) {
                            loss[s.index()] += bonus as i32;
                        }
                    }
                }
            }
        }
        for (i, g) in gain.iter().enumerate() {
            if !self.state.seats[i].ousted {
                self.state.gain_pool(SeatId(i as u8), *g);
            }
        }
        match effect {
            // Each still in play, in torpor too (no "ready").
            RefEffect::ChosenGainBlood { n, put_in_play } => {
                for &m in &ctx.terms.minions {
                    if self.state.minions[m.index()].present() {
                        self.state.gain_blood(m, n);
                    }
                }
                if put_in_play {
                    self.political_card_in_play(ctx);
                }
            }
            // The votes and ballots standing in favor at the tally, a
            // canceled casting not (Scalpel Tongue).
            RefEffect::CallerPoolPerReadyClanVotersBlood(clan) => {
                let mut voters: Vec<MinionId> = ctx
                    .records
                    .iter()
                    .filter(|r| {
                        r.favor && !r.canceled && (ctx.n_of(&self.state, r) > 0 || r.ballots > 0)
                    })
                    .filter_map(|r| match r.source {
                        Source::Vampire(m) => Some(m),
                        _ => None,
                    })
                    .collect();
                voters.dedup();
                for m in voters {
                    let v = &self.state.minions[m.index()];
                    if v.present() && v.is_vampire() && v.clan() != Some(clan) {
                        self.state.gain_blood(m, 1);
                    }
                }
            }
            RefEffect::UnlockCallerAndChosen => {
                let caller = self.action.as_ref().map(|a| a.acting);
                for m in caller.into_iter().chain(ctx.terms.minions.iter().copied()) {
                    if self.state.minions[m.index()].present() {
                        self.effect_unlock(m);
                    }
                }
            }
            RefEffect::BurnVampiresBleedAtLeast(n) => {
                let burned: Vec<MinionId> = (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        // In torpor too (owner, 2026-10-09: rules-qa 59.9).
                        let v = &self.state.minions[m.index()];
                        v.present() && v.is_vampire() && self.state.current_bleed(m) >= n
                    })
                    .collect();
                self.lost_together(|e| {
                    for m in burned {
                        e.burn_minion(m);
                    }
                });
            }
            RefEffect::BurnChosenCardsControllersBurn(_) => {
                for &c in &ctx.terms.cards {
                    let card = &self.state.cards[c.index()];
                    if !card.present() {
                        continue;
                    }
                    match card.body {
                        Some(m) => self.burn_minion(m),
                        None => self.burn_card_in_play(c),
                    }
                }
            }
            RefEffect::BurnChosenMinion => {
                if let Some(m) = self.chosen_still_legal(ctx) {
                    self.burn_minion(m);
                }
            }
            RefEffect::NextOustPool => {
                self.state.next_oust_pool.0 = ctx.terms.number;
            }
            RefEffect::AnarchSalon => {
                for i in 0..self.state.minions.len() {
                    let m = &self.state.minions[i];
                    if m.ready()
                        && self.state.sect_of(crate::ids::MinionId(i as u32)) == Some(Sect::Anarch)
                    {
                        self.state.gain_blood(crate::ids::MinionId(i as u32), 1);
                    }
                }
            }
            RefEffect::ChosenDamagedByItsVotes => {
                let m = ctx.terms.minions[0];
                let n = self
                    .state
                    .cast_votes_before
                    .1
                    .iter()
                    .find(|v| v.0 == m)
                    .map_or(0, |v| v.1);
                if self.state.minions[m.index()].present() && n > 0 {
                    self.damage_out_of_combat(m, n, false);
                }
            }
            // By name: a copy still there of each (LSJ 20100917); the hand
            // discarded down as it settles.
            RefEffect::AshChosenToHand => {
                let s = &mut self.state.seats[ctx.caller.index()];
                for &c in &ctx.terms.ash {
                    if let Some((card, copy)) = s.ash.take_card(c) {
                        s.hand.put(card, copy);
                    }
                }
            }
            // Unpreventable: no prevention window opens.
            // Kahina the Sorceress: 1 each, whatever its counters (LSJ
            // 20030820).
            RefEffect::DamageYourCorrupted(n) => {
                let hit: Vec<MinionId> = (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.corruption_of(ctx.caller) > 0
                    })
                    .collect();
                for m in hit {
                    if self.state.minions[m.index()].ready() {
                        self.damage_out_of_combat_preventable(m, n, false);
                    }
                }
            }
            RefEffect::DamageChosen(n) => {
                let m = ctx.terms.minions[0];
                if self.state.minions[m.index()].ready() {
                    self.damage_out_of_combat(m, n, false);
                }
            }
            // Still a legal choice (rules-digest D1).
            RefEffect::Banish => {
                if let Some(m) = self.chosen_still_legal(ctx) {
                    self.banish_home(m);
                }
            }
            // Free States Rant: in torpor too, as it passes.
            RefEffect::BurnBloodPerPick => {
                for &m in &ctx.terms.minions {
                    if self.state.minions[m.index()].present() {
                        self.state.burn_blood(m, 1);
                    }
                }
            }
            RefEffect::MoveDistributedFromFirst => {
                if let [from, picks @ ..] = &ctx.terms.minions[..] {
                    let v = &self.state.minions[from.index()];
                    let to: Vec<MinionId> = picks
                        .iter()
                        .copied()
                        .filter(|t| self.state.minions[t.index()].present())
                        .collect();
                    if v.ready() {
                        if (v.blood as usize) >= to.len() {
                            for t in to {
                                self.state.burn_blood(*from, 1);
                                self.state.gain_blood(t, 1);
                            }
                        } else {
                            let mut slots = [None; 8];
                            debug_assert!(
                                to.len() <= slots.len(),
                                "more blood allotted than slots"
                            );
                            for (s, t) in slots.iter_mut().zip(to) {
                                *s = Some(t);
                            }
                            self.interrupts
                                .push(crate::draws::Interrupt::ShortfallPicks {
                                    seat: ctx.caller,
                                    from: *from,
                                    to: slots,
                                });
                        }
                    }
                }
            }
            RefEffect::BloodToChosenEach => {
                for &m in &ctx.terms.minions {
                    if self.state.minions[m.index()].ready() {
                        self.state.gain_blood(m, 1);
                    }
                }
            }
            RefEffect::CallerContestsChosenTitle => {
                let caller = self.action.as_ref().map(|a| a.acting);
                if let (Some(c), Some(&m)) = (caller, ctx.terms.minions.first()) {
                    let title = self.state.title_of(m);
                    if self.state.minions[c.index()].present()
                        && cards::TitleClass::Prince.matches(title)
                    {
                        self.gain_title(c, title, None);
                    }
                }
            }
            RefEffect::CallerHandSizeForGame(n) => {
                self.state.seats[ctx.caller.index()].timed.add(
                    TimedStat::HandSize,
                    Expiry::Never,
                    n as i8,
                );
            }
            // The pool was burned with the batch, the Edge read the same.
            RefEffect::BurnEdgeToUntitle(_) => {
                if self.state.seats[ctx.caller.index()].has_edge {
                    self.lose_edge(ctx.caller);
                    if let Some(&m) = ctx.terms.minions.first() {
                        if self.state.minions[m.index()].in_play {
                            self.lose_title(m);
                        }
                    }
                }
            }
            RefEffect::Expel => {
                for &m in &ctx.terms.minions {
                    let owner = self.state.minions[m.index()].owner;
                    self.state.minions[m.index()].timed.push((
                        crate::cards::Lasting::Expelled,
                        crate::state::Expiry::EndOfTurn,
                        owner,
                    ));
                }
            }
            // The equipment moves onto the chosen vampire, if both are
            // still there and it can hold it (rules-qa 51.3).
            RefEffect::ChosenVampireTakesChosenCard => {
                let (c, m) = (ctx.terms.cards[0], ctx.terms.minions[0]);
                let card = self.state.cards[c.index()].card;
                if self.state.cards[c.index()].present()
                    && self.state.minions[m.index()].present()
                    && self.state.cards[c.index()].host != Some(m)
                    && !self.state.pinned(c)
                    && self.state.can_hold(m, card, &[])
                {
                    let owner = self.state.minions[m.index()].owner;
                    self.state.set_host(c, m);
                    self.state.cards[c.index()].controller = owner;
                }
            }
            RefEffect::ChosenBurnsPoolCardBurned(_) => {
                if let Some(&c) = ctx.terms.cards.first() {
                    if self.state.cards[c.index()].present() {
                        self.burn_location_by(c, ctx.caller);
                    }
                }
            }
            RefEffect::ChosenShuffleFromAsh(n) => {
                for &s in &ctx.terms.seats {
                    if !self.state.seats[s.index()].ousted {
                        self.interrupts.push(crate::draws::Interrupt::AshurPicks {
                            seat: s,
                            left: n,
                            to_library: true,
                        });
                    }
                }
            }
            RefEffect::CallerTitle(t) => {
                let m = self.action.as_ref().expect("political action").acting;
                if self.state.minions[m.index()].present() && self.state.may_gain_title(m, t) {
                    self.state.minions[m.index()].granted_title = Some(t);
                }
            }
            RefEffect::RemoveChosen => {
                let m = ctx.terms.minions[0];
                if self.state.minions[m.index()].present() {
                    self.remove_from_game(m);
                }
            }
            RefEffect::PutOnChosen { .. } | RefEffect::PutOnCaller { .. } => {
                let a = self.action.as_ref().expect("political action");
                let acting = a.acting;
                let m = match effect {
                    RefEffect::PutOnCaller { .. } => {
                        Some(effect.caller_recipient(&self.state, a.acting))
                    }
                    _ => self.chosen_still_legal(ctx),
                };
                let (seat, play) = (a.seat, a.card.expect("a political action card"));
                // "And if this vampire is not <clan>, lock all <clan>": the
                // acting vampire's clan as it passes, its last one if gone.
                if let RefEffect::PutOnCaller {
                    locks_clan_unless_of: Some(clan),
                    ..
                } = effect
                {
                    if self.state.minions[acting.index()].clan() != Some(clan) {
                        self.lock_clan_vampires(clan);
                    }
                }
                // Read before the title it changes (docs/hazards.md).
                if let (
                    RefEffect::PutOnChosen {
                        loses_title: true, ..
                    },
                    Some(m),
                ) = (effect, m)
                {
                    self.lose_title(m);
                }
                if let Some(m) = m.filter(|m| self.state.minions[m.index()].present()) {
                    self.action
                        .as_mut()
                        .expect("political action")
                        .card_entered_play = true;
                    let placed = self.place_now(
                        crate::state::CardInPlay::entering(
                            play.card,
                            *play.copy,
                            seat,
                            Some(m),
                            play.mode,
                        ),
                        ModeLayers::Push,
                        false,
                    );
                    // Alastor: the equipment next; "finding equipment is
                    // optional" (LSJ 20050331-2).
                    if let RefEffect::PutOnChosen {
                        equipment,
                        unlocks_caller,
                        blood,
                        ..
                    } = effect
                    {
                        if let Some(id) = placed.filter(|_| blood > 0) {
                            self.caused(Cause::Effect(notes::Source::Card(id)), |e| {
                                e.state.gain_blood(m, blood)
                            });
                        }
                        if equipment {
                            self.interrupts
                                .push(crate::draws::Interrupt::SearchEquipFor {
                                    seat,
                                    minion: m,
                                    linked: None,
                                });
                        }
                        let acting = self.action.as_ref().expect("political action").acting;
                        if unlocks_caller && self.state.minions[acting.index()].present() {
                            self.effect_unlock(acting);
                        }
                    }
                    if let RefEffect::PutOnCaller {
                        unlocks_if: Some(clan),
                        may,
                        ..
                    } = effect
                    {
                        let v = &mut self.state.minions[m.index()];
                        if v.pending_discard_unlock
                            != Some(crate::state::PendingDiscardUnlock::Always)
                        {
                            v.pending_discard_unlock = Some(if may {
                                crate::state::PendingDiscardUnlock::MayIfClan(clan)
                            } else {
                                crate::state::PendingDiscardUnlock::IfClan(clan)
                            });
                        }
                    }
                }
            }
            // Locked, burned and pool lost at once; the chosen Anarchs
            // count though locked since (LSJ 20081203).
            RefEffect::LockChosenBurnAllocated => {
                for &m in &ctx.terms.minions {
                    if self.state.minions[m.index()].present() {
                        self.state.minions[m.index()].locked = true;
                    }
                }
                for &(c, n) in &ctx.terms.card_alloc {
                    if n > 0 && self.state.cards[c.index()].present() {
                        self.burn_card_in_play(c);
                    }
                }
            }
            RefEffect::PutInPlay | RefEffect::PutInPlayLockBelow(_) => {
                // "All vampires": torpor too (rules-qa 59.9).
                if let RefEffect::PutInPlayLockBelow(n) = effect {
                    for i in 0..self.state.minions.len() {
                        let m = MinionId(i as u32);
                        let v = &self.state.minions[i];
                        if v.present()
                            && v.is_vampire()
                            && self.state.capacity_of(m).is_some_and(|k| k < n)
                        {
                            self.state.minions[i].locked = true;
                        }
                    }
                }
                self.political_card_in_play(ctx);
            }
            // In torpor too (rules-qa 59.9), capacity as it passes.
            RefEffect::BurnBloodCapacityBelow { cap, n } => {
                for i in 0..self.state.minions.len() {
                    let m = MinionId(i as u32);
                    let v = &self.state.minions[i];
                    if v.present()
                        && v.is_vampire()
                        && cap.is_none_or(|cap| {
                            self.state
                                .capacity_by(m, ctx.caller)
                                .is_some_and(|c| c < cap)
                        })
                    {
                        self.state.burn_blood(m, n);
                    }
                }
            }
            RefEffect::ChosenLosesTitle => {
                if let Some(m) = self.chosen_still_legal(ctx) {
                    self.lose_title(m);
                }
            }
            // X read as it passes (rules-digest D13); its controller then.
            RefEffect::PoolOrBurnChosen { from } => {
                if let Some(m) = self.chosen_still_legal(ctx) {
                    let cap = self.state.capacity_by(m, ctx.caller).unwrap_or(from);
                    self.interrupts
                        .push(crate::draws::Interrupt::PoolOrMinionBurned {
                            seat: self.state.minions[m.index()].owner,
                            minion: m,
                            pool: from.saturating_sub(cap),
                        });
                }
            }
            // A copy each time chosen, stacking (LSJ 19970707).
            RefEffect::LastingOnChosen => {
                let a = self.action.as_ref().expect("political action");
                let (seat, play) = (a.seat, a.card.expect("a political action card"));
                if let Some(m) = self.chosen_still_legal(ctx) {
                    self.place_now(
                        crate::state::CardInPlay {
                            effect_only: true,
                            ..crate::state::CardInPlay::entering(
                                play.card,
                                crate::copies::CopyId::NONE,
                                seat,
                                Some(m),
                                play.mode,
                            )
                        },
                        ModeLayers::Push,
                        false,
                    );
                }
            }
            // Torpor too (rules-qa 59.9), the clan read as it passes.
            RefEffect::LockClanVampires => {
                if let Some(clan) = ctx.terms.clan {
                    self.lock_clan_vampires(clan);
                }
            }
            RefEffect::ClanBurnsBloodThenEmptyToTorpor { clan, n } => {
                let of_clan: Vec<MinionId> = (0..self.state.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.present() && v.is_vampire() && v.clan() == Some(clan)
                    })
                    .collect();
                for &m in &of_clan {
                    self.state.burn_blood(m, n);
                }
                let empty: Vec<MinionId> = of_clan
                    .into_iter()
                    .filter(|&m| {
                        let v = &self.state.minions[m.index()];
                        v.ready() && v.blood == 0
                    })
                    .collect();
                if !empty.is_empty() {
                    self.minions_to_torpor(&empty);
                }
            }
            // A holder's re-gain is no change (LSJ 19971002).
            RefEffect::ChosenGainsEdge => {
                if let Some(s) = ctx
                    .terms
                    .chosen
                    .filter(|s| !self.state.seats[s.index()].ousted)
                {
                    self.gain_edge(s);
                }
            }
            RefEffect::ChosenSeatsYield => {
                for &(item, s) in &ctx.terms.yields {
                    if self.state.contest_still_owned_by(item, s) {
                        self.yield_contest(item);
                    }
                }
            }
            // Both re-checked (rules-digest D1); the city read as it passes.
            RefEffect::ChosenPrinceLosesCityToChosen => {
                let (Some(sabbat), Some(prince)) =
                    (self.chosen_legal_at(ctx, 0), self.chosen_legal_at(ctx, 1))
                else {
                    return;
                };
                let crate::crypt::Title::Prince(city) = self.state.title_of(prince) else {
                    return;
                };
                self.lose_title(prince);
                let a = self.action.as_ref().expect("political action");
                let (seat, play) = (a.seat, a.card.expect("a political action card"));
                let title = crate::crypt::Title::Archbishop(city);
                if self.state.minions[sabbat.index()].present()
                    && self.state.may_gain_title(sabbat, title)
                {
                    self.action
                        .as_mut()
                        .expect("political action")
                        .card_entered_play = true;
                    self.place_now(
                        crate::state::CardInPlay {
                            title: crate::state::SparseOption(Some(title)),
                            ..crate::state::CardInPlay::entering(
                                play.card,
                                *play.copy,
                                seat,
                                Some(sabbat),
                                play.mode,
                            )
                        },
                        ModeLayers::Push,
                        false,
                    );
                }
            }
            RefEffect::ReverseTurnOrder => {
                let r = &mut self.state.turn_reversed.0;
                *r = 1 - *r;
            }
            // Lextalionis: every minion of theirs, torpid too; an infernal
            // one may still pay to unlock (LSJ 20050114).
            RefEffect::ChosenSeatLocksAllSkipUnlock => {
                if let Some(s) = ctx.terms.chosen {
                    let ms: Vec<MinionId> = self.state.minions_of(s).collect();
                    for m in ms {
                        let v = &mut self.state.minions[m.index()];
                        v.locked = true;
                        v.skip_unlock = true;
                    }
                }
            }
            // Each chosen Methuselah's own: it stays through the caller's
            // oust and goes with theirs.
            RefEffect::LastingAgainstEachChosenSeat => {
                let a = self.action.as_ref().expect("political action");
                let play = a.card.expect("a political action card");
                for &s in &ctx.terms.seats {
                    if self.state.seats[s.index()].ousted {
                        continue;
                    }
                    self.place_now(
                        crate::state::CardInPlay {
                            effect_only: true,
                            against: crate::ids::SeatSet::single(s),
                            ..crate::state::CardInPlay::entering(
                                play.card,
                                crate::copies::CopyId::NONE,
                                s,
                                None,
                                play.mode,
                            )
                        },
                        ModeLayers::Push,
                        false,
                    );
                }
            }
            // The picks change sect as the card enters play; a vampire
            // already of the sect by now is unchanged.
            RefEffect::PutInPlayClanMayJoinSect => {
                self.political_card_in_play(ctx);
                if let Some((_, sect)) = self.joined_sect() {
                    for &(_, m) in &ctx.terms.picks {
                        if self.state.minions[m.index()].present() {
                            self.become_sect(m, sect);
                        }
                    }
                }
            }
            // Highest slot first, the lower indices staying valid.
            RefEffect::EachBurnsOwnUncontrolledVampire => {
                let mut picks = ctx.terms.slot_picks.clone();
                picks.sort_by_key(|p| std::cmp::Reverse(p.1));
                for (s, i) in picks {
                    self.burn_uncontrolled(s, i as usize);
                }
            }
            // One stand-in per Methuselah, its counters theirs, capped
            // ("never more than two"; rules-digest D4).
            RefEffect::CounterAgainstEachChosenSeat { cap } => {
                let a = self.action.as_ref().expect("political action");
                let play = a.card.expect("a political action card");
                for &s in &ctx.terms.seats {
                    if self.state.seats[s.index()].ousted {
                        continue;
                    }
                    let held = (0..self.state.cards.len())
                        .map(|i| CardId(i as u32))
                        .find(|&c| {
                            let k = &self.state.cards[c.index()];
                            k.present()
                                && k.effect_only
                                && k.card == play.card
                                && k.against == crate::ids::SeatSet::single(s)
                        });
                    if let Some(c) = held {
                        let k = &mut self.state.cards[c.index()];
                        k.counters = (k.counters + 1).min(cap);
                        continue;
                    }
                    self.place_now(
                        crate::state::CardInPlay {
                            effect_only: true,
                            counters: 1,
                            against: crate::ids::SeatSet::single(s),
                            ..crate::state::CardInPlay::entering(
                                play.card,
                                crate::copies::CopyId::NONE,
                                s,
                                None,
                                play.mode,
                            )
                        },
                        ModeLayers::Push,
                        false,
                    );
                }
            }
            // Montecalme: gone by now, nothing (D1).
            RefEffect::BurnChosenCard => {
                let c = ctx.terms.cards[0];
                if self.state.cards[c.index()].present() {
                    self.burn_location_by(c, ctx.caller);
                }
            }
            RefEffect::ChosenTakesChosenCard => {
                let c = ctx.terms.cards[0];
                let to = ctx.terms.chosen.expect("chosen Methuselah");
                if self.state.cards[c.index()].present()
                    && !self.state.seats[to.index()].ousted
                    && self.state.card_controller(c) != to
                {
                    self.give_location(c, to);
                }
            }
            // Kept allies paid for as a batch (ousts with the referendum's),
            // then every other ally burned, in torpor too.
            RefEffect::BurnWeaponsUnlessKept | RefEffect::BurnLocationsUnlessKept => {
                let mut cost = vec![0i32; self.state.seats.len()];
                for s in self.state.clockwise_from(ctx.caller) {
                    cost[s.index()] = self.kept_cost(ctx, s);
                }
                self.burn_pool_batch(&cost);
                let all: Vec<CardId> = (0..self.state.seats.len())
                    .flat_map(|i| self.kept_candidates(effect, SeatId(i as u8)))
                    .filter(|c| !ctx.terms.kept_cards.iter().any(|(_, k)| k == c))
                    .collect();
                for c in all {
                    self.burn_location_by(c, ctx.caller);
                }
            }
            RefEffect::BurnAlliesUnlessKept => {
                let mut cost = vec![0i32; self.state.seats.len()];
                for s in self.state.clockwise_from(ctx.caller) {
                    cost[s.index()] = self.kept_cost(ctx, s);
                }
                self.burn_pool_batch(&cost);
                for i in 0..self.state.minions.len() {
                    let m = MinionId(i as u32);
                    let v = &self.state.minions[i];
                    if v.present() && v.is_ally() && !ctx.terms.picks.iter().any(|&(_, k)| k == m) {
                        self.burn_minion(m);
                    }
                }
            }
            RefEffect::BurnSourceVampire => {
                if let Some(crate::cards::AbilitySource::Vampire(v)) =
                    self.action.as_ref().and_then(|a| a.source)
                {
                    if self.state.minions[v.index()].present() {
                        self.burn_minion(v);
                    }
                }
            }
            RefEffect::StealSourceVampire => {
                if let Some(crate::cards::AbilitySource::Vampire(v)) =
                    self.action.as_ref().and_then(|a| a.source)
                {
                    if self.state.minions[v.index()].present() {
                        self.take_control(v, ctx.caller, crate::control::ControlTerm::ForGood);
                    }
                }
            }
            // Ready ones in play (locked too: rules-qa 50.5), capacity as it
            // passes; uncontrolled ones at their printed capacity.
            RefEffect::BloodToCapacityAtLeast { cap, n } => {
                for i in 0..self.state.minions.len() {
                    let m = MinionId(i as u32);
                    let v = &self.state.minions[i];
                    if v.ready()
                        && v.is_vampire()
                        && self
                            .state
                            .capacity_by(m, ctx.caller)
                            .is_some_and(|c| c >= cap)
                    {
                        self.state.gain_blood(m, n);
                    }
                }
                for s in 0..self.state.seats.len() {
                    let seat = SeatId(s as u8);
                    if self.state.seats[s].ousted {
                        continue;
                    }
                    for i in 0..self.state.seats[s].uncontrolled.len() {
                        let slot = &self.state.seats[s].uncontrolled[i];
                        let imbued = slot.banished.is_none()
                            && slot.card != crate::state::CREATED
                            && CRYPT[slot.card as usize].imbued;
                        if !imbued && self.state.slot_vampire(seat, i).0 >= cap {
                            self.state.add_uncontrolled_blood(seat, i, n);
                        }
                    }
                }
            }
            RefEffect::SourceAllyBecomesRedList => {
                let src = self
                    .action
                    .as_ref()
                    .and_then(|a| a.source)
                    .expect("granted action's source")
                    .card();
                if let Some(m) = self.state.cards[src.index()].body {
                    if self.state.minions[m.index()].present() {
                        self.state.minions[m.index()].made_red_list = true;
                    }
                }
            }
            RefEffect::StealSource => {
                let src = self
                    .action
                    .as_ref()
                    .and_then(|a| a.source)
                    .expect("granted action's source")
                    .card();
                if self.state.cards[src.index()].present() {
                    self.give_location(src, ctx.caller);
                }
            }
            RefEffect::BurnSource | RefEffect::BurnSourceCountersInFavor => {
                let src = self
                    .action
                    .as_ref()
                    .and_then(|a| a.source)
                    .expect("granted action's source")
                    .card();
                self.burn_card_in_play(src);
            }
            _ => {}
        }
        // Poison Pill: the losses only, never offset by a gain (ANK
        // 20180813, LSJ 20041025); any decrease counts (ANK 20180719-2).
        for &p in &ctx.poison {
            loss[ctx.caller.index()] += loss[p.index()];
        }
        self.burn_pool_batch(&loss);
    }

    /// The layers of the mode card `id` is in play with (a political action
    /// card: Archon, Raising the Portcullis; a card placed or become in
    /// combat).
    pub(crate) fn push_mode_layers(&mut self, id: crate::state::CardId) {
        let c = &self.state.cards[id.index()];
        let mode = &cards::lookup(c.card).expect("definition").modes[c.mode as usize];
        for e in mode.effects {
            if let cards::Effect::Layer(modifier) = e {
                self.state.layers.push(cards::Layer {
                    scope: cards::Scope::InPlay,
                    modifier: *modifier,
                    source: id,
                });
            }
        }
    }

    /// Simultaneous pool losses: every Methuselah at 0 is ousted at once.
    pub(crate) fn burn_pool_batch(&mut self, loss: &[i32]) {
        let mut ousted = Vec::new();
        let mut burned = Vec::new();
        for (i, &n) in loss.iter().enumerate() {
            let seat = &mut self.state.seats[i];
            if seat.ousted || n <= 0 {
                continue;
            }
            // Below 0 is kept until the oust: a Life Boon must make it good
            // (RTR 19970630).
            seat.lose_pool(n);
            burned.push(SeatId(i as u8));
            if seat.pool <= 0 {
                ousted.push(SeatId(i as u8));
            }
        }
        for s in burned {
            self.note_pool_burned(s);
        }
        if !ousted.is_empty() {
            self.oust_batch(&ousted);
        }
    }

    /// Move a vampire to `to`'s uncontrolled region (Banishment, Pit of
    /// Contemplation), keeping its blood and cards (rules-qa 25.1); one
    /// removed as it leaves play (Sonja Blue) removed instead.
    pub(crate) fn banish(&mut self, m: MinionId, to: SeatId) {
        if self.removed_on_leaving(m) {
            if self.state.minions[m.index()].ready() {
                self.by_left_ready(m);
            }
            self.remove_from_game(m);
            return;
        }
        self.about_to_leave_ready(&[m]);
        // It leaves the ready region (Slaughtering the Herd [DOM]): its
        // cards burned so (Righteous Aura, ANK 20180511-1) while still in
        // play, before the rest go out of play with it.
        let was_ready = self.state.minions[m.index()].ready();
        if was_ready {
            self.by_left_ready(m);
        }
        let copy = crate::copies::minion_copy(&self.state, m.index());
        self.state.users_last_controller(m);
        let v = &mut self.state.minions[m.index()];
        v.in_play = false;
        let card = v.crypt_card().unwrap_or(crate::state::CREATED);
        let blood = v.blood;
        v.clear_blood();
        // The cards on it go out of play until it returns, a created
        // vampire's own card too.
        let mut on = Vec::new();
        for (ci, c) in self.state.cards.iter_mut().enumerate() {
            if c.in_play && (c.host == Some(m) || c.body == Some(m)) {
                c.in_play = false;
                on.push(crate::state::CardId(ci as u32));
            }
        }
        self.state.seats[to.index()]
            .uncontrolled
            .push(UncontrolledSlot {
                card,
                copy: crate::copies::Untracked(copy),
                counters: blood,
                banished: Some(crate::state::Banished {
                    minion: m,
                    cards: on,
                }),
            });
        if was_ready {
            let controller = self.state.minions[m.index()].owner;
            self.printed_left_ready(m, controller);
        }
    }

    /// End a referendum without a tally (caller ousted, turn or game
    /// over): note it canceled before clearing so a narrator never reads
    /// it as failed.
    pub(crate) fn abort_referendum(&mut self) {
        if let Some(r) = self.referendum.as_mut() {
            r.canceled = true;
            self.checkpoint();
            self.referendum = None;
            self.checkpoint();
        }
    }

    /// The acting Methuselah was ousted during their action: on their turn
    /// the turn passes, else (Enkil Cog) the active one's phase goes on.
    pub(crate) fn acting_seat_ousted(&mut self) {
        self.abort_referendum();
        let seat = self.drop_action().expect("action").seat;
        self.release_action_scope();
        // Its combat, suspended for a blood hunt (Amaranth), with it.
        self.cut_combat();
        if self.state.living() <= 1 {
            self.flow = Flow::GameOver;
        } else if seat == self.state.active {
            self.next_turn();
        } else {
            self.flow = Flow::MinionPhase;
        }
    }

    /// A passed blood hunt burns its vampire; Genina goes to torpor
    /// instead.
    pub(crate) fn hunt_burn_now(&mut self, diablerist: MinionId) {
        let torpor = self.state.printed_mod(
            diablerist,
            cards::Stat::TorporInsteadOfBloodHuntBurn,
            crate::state::PrintedCtx::default(),
        ) > 0;
        if torpor {
            self.minions_to_torpor(&[diablerist]);
        } else {
            // No "would be burned" card against it (LSJ 20070417).
            self.burn_minion_now(diablerist);
        }
    }

    /// Part of the action (spec §3.7.8.1): the after-resolution window
    /// follows the blood hunt (rules-qa 5.8).
    pub(crate) fn end_blood_hunt(&mut self) {
        self.after_referendum(true);
    }

    /// The referendum concluded: on to the action's after-resolution window
    /// (`riders`: the failed-or-canceled riders apply, not if fizzled).
    fn after_referendum(&mut self, riders: bool) {
        // Rant!, Emissary: their grants end with the referendum.
        let grants = self
            .action
            .as_mut()
            .map(|a| std::mem::take(&mut a.referendum_grants))
            .unwrap_or_default();
        for id in grants {
            if self.state.cards[id.index()].in_play {
                self.burn_card_in_play(id);
            }
        }
        if self.state.living() <= 1 {
            self.place_action_card();
            self.drop_action();
            self.cut_combat();
            self.flow = Flow::GameOver;
            return;
        }
        self.political_passed_riders();
        if self.state.living() <= 1 {
            self.place_action_card();
            self.drop_action();
            self.flow = Flow::GameOver;
            return;
        }
        let seat = self.action.as_ref().expect("action").seat;
        if self.state.seats[seat.index()].ousted {
            self.acting_seat_ousted();
            return;
        }
        if self.resume_hunted_combat() {
            return;
        }
        let a = self.action.as_ref().expect("action");
        let blocked = a.outcome == Some(Outcome::Blocked);
        // A blocked leave-torpor whose blocker diablerised (its blood hunt)
        // opens the after-resolution window too, for what the diablerie
        // triggers (rules-qa 16.2).
        if riders && !(blocked && a.diablerist.is_none()) {
            self.own_referendum_failed_riders();
        }
        self.after_resolution();
    }

    /// Lutz: his controller's prey burns 1 pool after any political
    /// referendum passes, after all its effects, not for a controller they
    /// ousted (ANK 20220808); the prey read then.
    fn political_passed_riders(&mut self) {
        let a = self.action.as_ref().expect("action");
        if a.kind != crate::decision::ActionKind::Political || !a.referendum_passed {
            return;
        }
        let mut loss = vec![0i32; self.state.seats.len()];
        let mut burns = Vec::new();
        for m in 0..self.state.minions.len() {
            let v = &self.state.minions[m];
            if !v.present() {
                continue;
            }
            let s = v.owner;
            let seat = &self.state.seats[s.index()];
            if seat.ousted || seat.oust_pending {
                continue;
            }
            let hook = cards::Hook::PoliticalReferendumPassed;
            for r in self.printed_riders(MinionId(m as u32), hook, None) {
                for e in r.effects {
                    match *e {
                        cards::Effect::PreyBurnsPool(n) => {
                            loss[self.state.prey(s).index()] += n as i32;
                        }
                        cards::Effect::HostBurnBlood(n) => burns.push((MinionId(m as u32), n)),
                        other => unreachable!("not a referendum rider effect: {other:?}"),
                    }
                }
            }
        }
        // Treachery: the calling vampire's controller, after the effects
        // (LSJ 20090115-2).
        let a = self.action.as_ref().expect("action");
        let caller = self.state.minions[a.acting.index()].owner;
        let seat = &self.state.seats[caller.index()];
        if !seat.ousted && !seat.oust_pending {
            loss[caller.index()] += a.caller_pool_if_passed as i32;
        }
        if loss.iter().any(|&n| n > 0) {
            self.burn_pool_batch(&loss);
        }
        for (m, n) in burns {
            self.state.burn_blood(m, n);
        }
    }

    /// "If the referendum of a political action called by this vampire is
    /// canceled or fails" riders (Cedrick Calhoun; Veles' Hunt barring its
    /// copies), applied as the action resolves, before the after-resolution
    /// window.
    fn own_referendum_failed_riders(&mut self) {
        let a = self.action.as_ref().expect("action");
        if a.kind != crate::decision::ActionKind::Political {
            return;
        }
        let (m, seat) = (a.acting, a.seat);
        // "If this referendum fails or is canceled, no more Veles' Hunts can
        // be played this game": every Methuselah's copy.
        if let Some(p) = a.card.filter(|_| !a.referendum_passed) {
            let bars = cards::lookup(p.card).is_some_and(|d| {
                d.modes[p.mode as usize]
                    .requires
                    .contains(&cards::Requirement::NoMoreOnceReferendumFails)
            });
            if bars && !self.state.once_played.contains(&p.card) {
                self.state.once_played.push(p.card);
            }
        }
        // Guru: after the effects (LSJ 20090115-2), in torpor too (no "if
        // ready"); its "once per turn" is the rulebook's one political
        // action a minion a turn.
        if self.action.as_ref().expect("action").referendum_passed {
            let on = |x: &crate::state::CardInPlay| x.bearer() == Some(m);
            for (id, r) in self.fired_riders(
                cards::Hook::OwnReferendumPassedAfterEffects,
                &HookAt::on(&on),
            ) {
                for &e in r.effects {
                    match e {
                        cards::Effect::AddHostBlood(n) => {
                            let cause = crate::notes::Cause::Effect(crate::notes::Source::Card(id));
                            self.caused(cause, |e| e.state.gain_blood(m, n))
                        }
                        other => unreachable!("not a referendum rider: {other:?}"),
                    }
                }
            }
        }
        let a = self.action.as_ref().expect("action");
        // Theo Bell (advanced): failed or canceled, its caller to torpor.
        let torpor = !a.referendum_passed
            && a.source.zip(a.ability).is_some_and(|(src, ai)| {
                self.ability_mode(src, ai)
                    .effects
                    .contains(&cards::Effect::TorporIfReferendumFails)
            });
        if torpor && self.state.minions[m.index()].ready() {
            self.minions_to_torpor(&[m]);
            return;
        }
        // "After a referendum called by Juliet passes" (Juliet Parr).
        let hook = if a.referendum_passed {
            cards::Hook::OwnReferendumPassed
        } else {
            cards::Hook::OwnReferendumFailed
        };
        if !self.state.minions[m.index()].ready() {
            return;
        }
        let failed = a.referendum_failed;
        for r in self.printed_riders(m, hook, None) {
            if r.requires.contains(&cards::Requirement::ReferendumFailed) && !failed {
                continue;
            }
            for e in r.effects {
                match *e {
                    cards::Effect::GoToTorpor => self.minions_to_torpor(&[m]),
                    cards::Effect::StunHost => {
                        let v = &mut self.state.minions[m.index()];
                        v.locked = true;
                        v.skip_unlock = true;
                    }
                    cards::Effect::HandSizeUntilUnlock(n) => {
                        self.state.seats[seat.index()].timed.add(
                            TimedStat::HandSize,
                            Expiry::UnlockPhase,
                            n,
                        );
                    }
                    other => unreachable!("not a referendum rider effect: {other:?}"),
                }
            }
        }
    }

    /// Votes card `id` in play gives its Methuselah, cast at once on one
    /// side (Ventrue Headquarters).
    pub(crate) fn methuselah_votes(
        &mut self,
        id: crate::state::CardId,
        seat: SeatId,
        n: u8,
        favor: bool,
    ) {
        let ctx = self.referendum.as_mut().expect("referendum context");
        ctx.records.push(VoteRecord {
            source: Source::InPlay(id),
            seat,
            favor,
            n,
            canceled: false,
            ballots: 0,
        });
    }

    /// Igoli's Loyalty: the next Methuselah from `from` (it included if
    /// `inclusive`), clockwise, with a ready titled vampire, read now, is
    /// asked at `offer`; none, the auction ends.
    pub(crate) fn favor_auction_from(
        &mut self,
        from: SeatId,
        offer: u8,
        by: MinionId,
        inclusive: bool,
    ) {
        let st = &self.state;
        let order = st.clockwise_from(from);
        let skip = usize::from(!inclusive);
        let next = order
            .iter()
            .cycle()
            .skip(skip)
            .take(order.len())
            .copied()
            .find(|&s| {
                !st.seats[s.index()].ousted
                    && st.minions_of(s).any(|m| {
                        let v = &st.minions[m.index()];
                        v.ready() && v.is_vampire() && st.title_of(m) != crate::crypt::Title::None
                    })
            });
        if let Some(seat) = next {
            self.interrupts
                .insert(0, crate::draws::Interrupt::FavorAuction { seat, offer, by });
        }
    }

    /// `m` abstains: its casts canceled, kept from casting (Abstain).
    pub(crate) fn abstain_minion(ctx: &mut ReferendumCtx, m: MinionId) {
        for r in &mut ctx.records {
            if r.source == Source::Vampire(m) {
                r.canceled = true;
            }
        }
        ctx.abstaining.push(m);
    }

    /// `m`'s votes changed to `favor`'s side: a cast turned, an uncast one
    /// restricted to it (RTR 19991001, LSJ 20030828).
    pub(crate) fn change_votes(&mut self, ctx: &mut ReferendumCtx, m: MinionId, favor: bool) {
        ctx.sides_set.retain(|&(x, _)| x != m);
        if ctx
            .records
            .iter()
            .any(|r| r.source == Source::Vampire(m) && !r.canceled)
        {
            self.force_cast(ctx, m, favor);
        } else if !ctx.abstaining.contains(&m) {
            ctx.sides_set.push((m, favor));
        }
    }

    /// `m`'s votes and ballots cast on the side `favor`: a cast already made
    /// is turned, cast again on that side (its printed side votes; no toll
    /// again, ANK 20221019), the votes gained since it was cast kept.
    pub(crate) fn force_cast(&mut self, ctx: &mut ReferendumCtx, m: MinionId, favor: bool) {
        let old = ctx
            .records
            .iter()
            .position(|r| r.source == Source::Vampire(m) && !r.canceled);
        let extra = old.map_or(0, |i| {
            let r = ctx.records[i];
            let n = ctx.n_of(&self.state, &r).min(u8::MAX as u32) as u8;
            n.saturating_sub(ctx.votes_cast(&self.state, m, r.favor))
        });
        let previous = old.map(|i| ctx.records.remove(i));
        match self.vampire_cast(ctx, m, favor, previous.is_none()) {
            Some(mut record) => {
                record.n += extra;
                // Forced, a vampire with nothing to cast casts nothing.
                if record.n > 0 || record.ballots > 0 {
                    ctx.records.push(record);
                    ctx.rebase(&self.state, m, previous.is_some());
                }
            }
            // The new side unpayable: its cast stands as it was.
            None => ctx.records.extend(previous),
        }
    }

    /// Effects of a modifier / reaction resolved during the polling step.
    pub(crate) fn apply_vote_effect(&mut self, effect: cards::Effect, play: &cards::PlayCtx) {
        // Reveal before taking `self.referendum` so the reveal note's
        // checkpoint keeps the referendum open.
        if effect == cards::Effect::RevealCryptTopVoteIfOlder {
            self.reveal_top(play.seat, true);
        }
        let mut ctx = self.referendum.take().expect("referendum context");
        let mut unlock = None;
        // Johannes Castelein: the canceling Methuselah's toll.
        let mut canceled_call = None;
        match effect {
            cards::Effect::ClanCoalition(clan) => {
                let who = play.actor.expect("voting minion");
                let mut gave = Vec::new();
                for (i, v) in self.state.minions.iter().enumerate() {
                    let m = MinionId(i as u32);
                    if v.ready() && v.is_vampire() && v.clan() == Some(clan) {
                        gave.push(m);
                        match ctx
                            .records
                            .iter_mut()
                            .find(|r| r.source == Source::Vampire(m) && !r.canceled)
                        {
                            Some(r) => r.n += 1,
                            None => ctx.bonus.push((m, 1)),
                        }
                    }
                }
                ctx.coalition.push((who, clan, gave));
            }
            cards::Effect::AddVotes(_)
            | cards::Effect::AddVotesPerReadySect(_)
            | cards::Effect::AddVotesXLinear { .. }
            | cards::Effect::RevealCryptTopVoteIfOlder => {
                let n = match effect {
                    cards::Effect::RevealCryptTopVoteIfOlder => {
                        let than = play.actor.and_then(|m| self.state.capacity_of(m));
                        let crypt = &mut self.state.seats[play.seat.index()].crypt;
                        let (card, copy) = crypt.take_top().expect("CryptNotEmpty");
                        crypt.put_at(0, card, copy);
                        let c = &crate::crypt::CRYPT[card as usize];
                        u8::from(!c.imbued && than.is_some_and(|t| c.capacity > t))
                    }
                    cards::Effect::AddVotesXLinear { mul, plus } => mul * play.x + plus,
                    cards::Effect::AddVotesPerReadySect(sect) => {
                        self.state
                            .minions_of(play.seat)
                            .filter(|&m| {
                                self.state.minions[m.index()].ready()
                                    && self.state.sect_of(m) == Some(sect)
                            })
                            .count() as u8
                    }
                    cards::Effect::AddVotes(n) => n,
                    _ => unreachable!(),
                };
                let m = play.actor.expect("voting minion");
                if let cards::Effect::AddVotesPerReadySect(sect) = effect {
                    ctx.track(
                        &self.state,
                        Source::Vampire(m),
                        LiveCount::ReadySect(play.seat, sect),
                    );
                }
                // Votes gained after casting join the cast, on the same
                // side (all votes of a source agree).
                match ctx
                    .records
                    .iter_mut()
                    .find(|r| r.source == Source::Vampire(m) && !r.canceled)
                {
                    Some(r) => r.n += n,
                    None => ctx.bonus.push((m, n)),
                }
            }
            cards::Effect::PoisonPill => ctx.poison.push(play.seat),
            cards::Effect::PlayerVotes { n, favor } => ctx.records.push(VoteRecord {
                source: Source::Card(play.seat),
                seat: play.seat,
                favor,
                n,
                canceled: false,
                ballots: 0,
            }),
            cards::Effect::CastTargetVotes(favor) => {
                let m = play.target.minion();
                ctx.forcers.extend(play.actor);
                ctx.sides_set.retain(|&(x, _)| x != m);
                self.force_cast(&mut ctx, m, favor);
            }
            // A change compels no vampire that has not cast: it casts on that
            // side only, if it casts (RTR 19991001, LSJ 20030828); the last
            // change governs (advanced rules §3.7.6.3).
            cards::Effect::ChangeTargetVotes(favor) => {
                self.change_votes(&mut ctx, play.target.minion(), favor)
            }
            cards::Effect::TallyBloodAgainst(n) => ctx.blood_against += n,
            cards::Effect::TallyBloodBySide { gain, burn } => {
                ctx.side_blood.extend(play.actor.map(|m| (m, gain, burn)))
            }
            cards::Effect::DoubleActingVotes => ctx.doubled.extend(ctx.calling),
            cards::Effect::GrantVotesAll(g) => {
                for r in ctx.records.iter_mut().filter(|r| !r.canceled) {
                    if let Source::Vampire(m) = r.source {
                        if g.voters.reach(&self.state, m) {
                            r.n += g.n;
                        }
                    }
                }
                ctx.grants.push((None, g));
            }
            cards::Effect::GrantVotes(g) => {
                // Votes gained after casting join the cast.
                for r in ctx.records.iter_mut().filter(|r| !r.canceled) {
                    if let Source::Vampire(m) = r.source {
                        if self.state.minions[m.index()].owner == play.seat
                            && g.voters.reach(&self.state, m)
                        {
                            r.n += g.n;
                        }
                    }
                }
                ctx.grants.push((Some(play.seat), g));
            }
            cards::Effect::AddVotesAgainst(n) => {
                // Votes against only: they join a cast against, or force
                // the vampire's cast against (LSJ 20031119).
                // Its votes either way (`votes_of`), never counted in a
                // cast in favor (`votes_cast`; LSJ 20031115).
                let m = play.actor.expect("voting minion");
                ctx.against_only.push((m, n));
                ctx.bonus.push((m, n));
                match ctx
                    .records
                    .iter_mut()
                    .find(|r| r.source == Source::Vampire(m) && !r.canceled)
                {
                    Some(r) => {
                        debug_assert!(!r.favor);
                        r.n += n;
                    }
                    None => ctx.forced_against.push(m),
                }
            }
            cards::Effect::Abstain { lock, burn } => {
                let t = play.target.minion();
                Self::abstain_minion(&mut ctx, t);
                if lock {
                    self.state.minions[t.index()].locked = true;
                }
                self.state.burn_blood(t, burn);
            }
            cards::Effect::TallyPenaltyAgainst(n) => ctx.scorn += n,
            cards::Effect::TallyPenaltyFavorOthers(n) => ctx.favor_penalty.push(n),
            cards::Effect::LockVampiresAsTheyVote { spare_own } => {
                ctx.lock_casters.push((play.seat, spare_own))
            }
            cards::Effect::ActingBloodToActorIfReferendumFails { up_to, sect } => {
                let m = play.actor.expect("the reacting vampire");
                ctx.fail_moves.push((play.seat, m, up_to, sect));
            }
            cards::Effect::CallerBurnsPoolIfPasses(n) => {
                if let Some(a) = self.action.as_mut() {
                    a.caller_pool_if_passed += n;
                }
            }
            cards::Effect::LockTargetAtEndIfReferendumPasses => {
                if let Some(a) = self.action.as_mut() {
                    a.lock_if_passed.push(play.target.minion());
                }
            }
            cards::Effect::AbstainPicks | cards::Effect::CoercePicks => {
                let spec = cards::TargetSpec {
                    kind: cards::TargetKind::Minion,
                    filter: match cards::lookup(play.card)
                        .and_then(|d| d.modes[play.mode as usize].terms)
                    {
                        Some(cards::Terms::XMinionPicks { filter, .. }) => filter,
                        _ => &[],
                    },
                };
                // A pick no longer qualifying is spared (D13).
                for p in play.picks.iter().flatten().copied() {
                    if !self.minion_target_qualifies(play.seat, spec, play.actor, p) {
                        continue;
                    }
                    if effect == cards::Effect::AbstainPicks {
                        Self::abstain_minion(&mut ctx, p);
                    } else {
                        self.interrupts.push(crate::draws::Interrupt::CoercedSide {
                            seat: play.seat,
                            minion: p,
                        });
                    }
                }
            }
            cards::Effect::TallyBonusForOthers(n) => ctx.bribes.push((play.seat, n)),
            cards::Effect::FavorAuction { start } => {
                let by = play.actor.expect("the Ishtarri");
                let prey = self.state.prey(play.seat);
                self.favor_auction_from(prey, start, by, true);
            }
            cards::Effect::BloodForVotesRound {
                min,
                more,
                votes,
                extra,
            } => {
                self.interrupts
                    .push(crate::draws::Interrupt::BloodForVotes {
                        seat: play.seat,
                        min,
                        more,
                        votes,
                        extra,
                        passes: 0,
                    });
            }
            cards::Effect::ActorDamagedIfReferendumFails(n) => {
                ctx.fail_damage.extend(play.actor.map(|m| (m, n)));
            }
            cards::Effect::CallerBurnsPoolIfFails { base, per_vote } => {
                ctx.fail_pool.push((base, per_vote));
            }
            cards::Effect::TargetGainsVotes(n) => {
                let m = play.target.minion();
                match ctx
                    .records
                    .iter_mut()
                    .find(|r| r.source == Source::Vampire(m) && !r.canceled)
                {
                    Some(r) => r.n += n,
                    None => ctx.bonus.push((m, n)),
                }
            }
            cards::Effect::GrantForReferendum => self.grant_for_referendum(play),
            cards::Effect::PutInPlayIfNarrowPass(modifier) => {
                if let Some(m) = play.actor {
                    ctx.narrow_pass
                        .push((crate::combat::Held::from_play(play, m, 0), modifier));
                }
            }
            cards::Effect::PutOnCallingIfPasses(n) => {
                if let Some(c) = ctx.calling {
                    ctx.place_if_passes
                        .push(crate::combat::Held::from_play(play, c, n));
                }
            }
            cards::Effect::BarCorruptedVotes => ctx.corrupted_barred = true,
            cards::Effect::CorruptTarget => {
                let t = play.target.minion();
                self.state.minions[t.index()].add_corruption(play.seat, 1);
            }
            cards::Effect::BarNonCamarillaVotes => {
                ctx.only_sect = Some(Sect::Camarilla);
                let mode = &cards::lookup(play.card).expect("definition").modes[play.mode as usize];
                ctx.only_sect_caller = play.actor.filter(|&m| {
                    cards::plays_as_camarilla(&self.state, m, mode, (play.card, play.mode))
                });
            }
            cards::Effect::NextReferendumPassesIfPasses => ctx.rider_clauses.push(play.seat),
            cards::Effect::BarNonSectVotes(sect) => ctx.only_sect = Some(sect),
            cards::Effect::PoolForVotesRound { per, own } => {
                ctx.pressure = Some(Pressure {
                    player: play.seat,
                    per,
                    own,
                    turn: play.seat,
                    passes: 0,
                });
            }
            // Votes already cast lose it too, down to 0 (ANK 20251125).
            cards::Effect::NonCamarillaVotesMinus(_) | cards::Effect::NotPathVotesMinus(..) => {
                let (who, n) = match effect {
                    cards::Effect::NonCamarillaVotesMinus(n) => {
                        (cards::Penalized::NotSect(Sect::Camarilla), n)
                    }
                    cards::Effect::NotPathVotesMinus(path, n) => {
                        (cards::Penalized::NotPath(path), n)
                    }
                    _ => unreachable!(),
                };
                // Not on the vampire under Perfect Clarity, from a
                // reaction (owner, 2026-10-14: rules-qa 71.25).
                let spared = self.clarity_shielded(play.card, play.mode as usize, play.actor);
                ctx.penalties.push((who, n, spared));
                // Votes, not ballots (advanced rules §3.7.6.1).
                for r in ctx.records.iter_mut().filter(|r| !r.canceled) {
                    if let Source::Vampire(m) = r.source {
                        if who.reaches(&self.state, m) && spared != Some(m) {
                            r.n = r.n.saturating_sub(n);
                        }
                    }
                }
            }
            // "Have the referendum fail" (Yoruba Shrine): the polling is
            // over.
            cards::Effect::FailReferendum => {
                ctx.forced_fail = true;
                ctx.window = PollingWindow::new(Vec::new());
            }
            // Confusion of the Eye [OBF]: the acting vampire casts no votes
            // or ballots.
            cards::Effect::ActingAbstains => {
                if let Some(t) = self.action.as_ref().map(|a| a.acting) {
                    for r in &mut ctx.records {
                        if r.source == Source::Vampire(t) {
                            r.canceled = true;
                        }
                    }
                    ctx.abstaining.push(t);
                }
            }
            // "If the referendum requires a titled vampire, the referendum
            // fails": a title requirement on the calling card or granted
            // action (rules-qa 63.3).
            cards::Effect::FailIfTitleRequired => {
                let titled = self.action.as_ref().is_some_and(|a| {
                    let mode = match (a.card, a.source, a.ability) {
                        (Some(p), _, _) => {
                            cards::lookup(p.card).and_then(|d| d.modes.get(p.mode as usize))
                        }
                        (None, Some(src), Some(ab)) => Some(src.mode(&self.state, ab)),
                        _ => None,
                    };
                    mode.is_some_and(|m| {
                        m.requires.iter().any(|r| {
                            matches!(
                                r,
                                cards::Requirement::ActorTitleIn(_)
                                    | cards::Requirement::ActorClaimsTitleIn(_)
                            )
                        })
                    })
                });
                if titled {
                    ctx.forced_fail = true;
                    ctx.window = PollingWindow::new(Vec::new());
                }
            }
            cards::Effect::CancelReferendum {
                unlock_acting,
                forbid_repeat,
            } => {
                ctx.canceled = true;
                canceled_call = ctx.calling;
                let acting = self.action.as_ref().expect("political action").seat;
                self.hinder(play.seat, acting);
                let a = self.action.as_mut().expect("political action");
                // The political action card returns to its owner's hand
                // (before it is burned: LSJ 20050324) — not one removed
                // from the game whatever happens (Reinforcements: rules-qa
                // 51.6).
                // Bujo: no political action card played (LSJ 20100527).
                if let Some(card) = a.card.filter(|c| {
                    !cards::removed_once_played(c.card, c.mode)
                        && !crate::actions::names_ash_referendum(c)
                }) {
                    // Its owner's: the prey's card played from The Erciyes
                    // Fragments goes back to them (rules-qa 60.19).
                    let owner = card
                        .from
                        .filter(|&f| !crate::state::virtual_source(f))
                        .and_then(|f| self.state.cards[f.index()].stored_owner)
                        .unwrap_or(a.seat);
                    self.state.seats[owner.index()]
                        .hand
                        .put(card.card, *card.copy);
                    a.card_returned = true;
                }
                // The forbidden action is the card's from hand (by name),
                // or this copy's in play: another copy's referendum stays
                // available (LSJ 20020201).
                // Charming Lobby's action, whatever it called (LSJ 20030426).
                let id = match (a.lobby.or(a.card), a.source) {
                    (Some(card), _) => Some(ActionId::Card(card.card)),
                    (None, Some(src)) => a.ability.map(|ab| src.action_id(&self.state, ab)),
                    (None, None) => None,
                };
                if let (true, Some(id)) = (forbid_repeat, id) {
                    self.state.seats[a.seat.index()]
                        .forbidden_political
                        .push(id);
                }
                if unlock_acting && !a.no_unlock {
                    unlock = Some(a.acting);
                }
            }
            other => unreachable!("not a referendum effect: {other:?}"),
        }
        self.referendum = Some(ctx);
        if let Some(m) = unlock {
            self.unlock_minion(m);
        }
        self.canceler_toll(play.seat, canceled_call);
    }

    /// `canceler` canceled the political action card or the referendum of
    /// `caller`: the pool its text makes them burn, an effect (rules-qa D3).
    pub(crate) fn canceler_toll(&mut self, canceler: SeatId, caller: Option<MinionId>) {
        let Some(m) = caller else {
            return;
        };
        let n = self
            .state
            .printed_mod(m, cards::Stat::CancelerBurnsPool, Default::default());
        if n > 0 {
            let mut loss = vec![0; self.state.seats.len()];
            loss[canceler.index()] = n;
            self.burn_pool_batch(&loss);
        }
    }
}

/// A card's printed pool cost (0 for a blood cost or none): what Peace
/// Treaty's keeper repays.
fn card_pool_cost(card: u16) -> i32 {
    match crate::library::LIBRARY[card as usize].pool_cost {
        crate::library::Cost::Fixed(n) => n as i32,
        _ => 0,
    }
}
