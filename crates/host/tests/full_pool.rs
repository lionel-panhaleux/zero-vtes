//! Full-pool property sweep covering every library card (`LIBRARY`) and every
//! crypt card (`CRYPT`): copy conservation, no panics or empty requests,
//! `GameState::legal_view` non-leakage, and host event-reducer consistency
//! (`docs/engine.md` §3; `docs/protocol.md` §9).

use std::collections::{BTreeMap, HashMap, HashSet};

use zvtes::copies::{census, CopyId, Place};
use zvtes::crypt::CRYPT;
use zvtes::ids::SeatId;
use zvtes::library::LIBRARY;
use zvtes::state::{CardId, HIDDEN};
use zvtes_api::ids::{OptionKind, Phase};
use zvtes_api::spec::Views;
use zvtes_api::view::{TableView, Target};
use zvtes_api::{Command, DeckList, GameSpec, In, Message, Player, SeatSpec, Settings};
use zvtes_host::{Bots, Clock, Game};

mod reduce;

const GAMES: usize = 20;
const SEATS: usize = 5;
const DECISION_BUDGET: usize = 20_000;

struct NoBots;

impl Bots for NoBots {
    fn profiles(&self) -> Vec<String> {
        vec![]
    }
    fn make(
        &self,
        _: &str,
        _: u64,
    ) -> Option<(Box<dyn zvtes::agent::Agent>, zvtes_api::record::BotRecord)> {
        None
    }
}

struct Ticks(std::cell::Cell<u64>);

impl Clock for Ticks {
    fn now(&self) -> u64 {
        self.0.set(self.0.get() + 1);
        self.0.get()
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn cmd(command: Command) -> In {
    In { id: None, command }
}

fn named(d: &zvtes_api::Decision) -> Option<u32> {
    (d.options.first()?.key.kind == OptionKind::NameCard).then(|| LIBRARY[0].id)
}

fn dealt_copies(e: &zvtes::game::Engine) -> HashMap<CopyId, (u16, usize)> {
    census(e)
        .into_iter()
        .map(|(copy, card, place)| {
            let seat = match place {
                Place::Zone(s, _) | Place::Uncontrolled(s) => s as usize,
                Place::Card { id, .. } => e.state.cards[id as usize].owner.index(),
                Place::Minion { id, .. } | Place::MinionStored(id) => {
                    e.state.minions[id as usize].owner_seat().index()
                }
                Place::InFlight(s) | Place::Banished { seat: s, .. } | Place::Training(s) => {
                    s as usize
                }
            };
            (copy, (card, seat))
        })
        .collect()
}

fn check_copies_conserved(
    e: &zvtes::game::Engine,
    dealt: &HashMap<CopyId, (u16, usize)>,
    last: &mut HashMap<CopyId, Place>,
    over: bool,
    game_idx: usize,
) {
    let mut seen = HashMap::new();
    for (copy, card, place) in census(e) {
        assert!(
            copy != CopyId::NONE,
            "game {game_idx}: card {card} at {place:?} has CopyId::NONE (decision {})",
            e.log.len()
        );
        if let Some(before) = seen.insert(copy, place) {
            panic!(
                "game {game_idx}: copy {copy:?} duplicated at {before:?} and {place:?} (decision {})",
                e.log.len()
            );
        }
        if let Some(&(orig, _)) = dealt.get(&copy) {
            assert_eq!(
                card,
                orig,
                "game {game_idx}: copy {copy:?} mutated card {orig} -> {card} at {place:?} (decision {})",
                e.log.len()
            );
        }
    }
    let ousted_had = |place: Option<&Place>| {
        let seat = match place {
            Some(
                Place::Zone(s, _)
                | Place::Uncontrolled(s)
                | Place::InFlight(s)
                | Place::Banished { seat: s, .. }
                | Place::Training(s),
            ) => *s as usize,
            Some(Place::Minion { id, .. } | Place::MinionStored(id)) => {
                e.state.minions[*id as usize].owner.index()
            }
            Some(Place::Card { id, .. }) => e.state.card_controller(CardId(*id)).index(),
            None => return false,
        };
        e.state.seats[seat].ousted
    };
    let left_with_ousted = |copy: &CopyId| {
        e.state
            .minions
            .iter()
            .any(|m| *m.copy == *copy && e.state.seats[m.owner.index()].ousted)
    };
    for (copy, &(card, seat)) in dealt {
        assert!(
            over || seen.contains_key(copy)
                || e.state.seats[seat].ousted
                || ousted_had(last.get(copy))
                || left_with_ousted(copy),
            "game {game_idx}: copy {copy:?} (card {card} of seat {seat}, last at {:?}) lost (decision {})",
            last.get(copy),
            e.log.len()
        );
    }
    for (copy, place) in last.drain() {
        seen.entry(copy).or_insert(place);
    }
    *last = seen;
}

fn check_legal_view_non_leakage(e: &zvtes::game::Engine, game_idx: usize) {
    let st = &e.state;
    for viewer_idx in 0..st.seats.len() {
        let viewer = SeatId(viewer_idx as u8);
        let v = st.legal_view(viewer);
        for (c, _) in &v.foreign {
            let visible = v.seats[viewer_idx].hand.copies().contains(&c.0)
                || v.seats.iter().any(|s| s.face_up.0.contains(&c.0));
            assert!(
                visible,
                "game {game_idx}: legal_view({viewer_idx}) leaked foreign copy {c:?}"
            );
        }
        for (si, seat) in v.seats.iter().enumerate() {
            let s = SeatId(si as u8);
            if s != viewer {
                assert!(
                    seat.library.iter().all(|&c| c == HIDDEN)
                        && seat.library.copies().iter().all(|&c| c == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked seat {si} library"
                );
                assert!(
                    seat.crypt.iter().all(|&c| c == HIDDEN)
                        && seat.crypt.copies().iter().all(|&c| c == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked seat {si} crypt"
                );
                assert!(
                    seat.research.iter().all(|&c| c == HIDDEN)
                        && seat.research.copies().iter().all(|&c| c == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked seat {si} research"
                );
                for slot in &seat.uncontrolled {
                    if slot.banished.is_none() {
                        assert!(
                            slot.card == HIDDEN && *slot.copy == CopyId::NONE,
                            "game {game_idx}: legal_view({viewer_idx}) leaked seat {si} uncontrolled slot"
                        );
                    }
                }
            } else {
                let lib_keep = usize::from(st.library_top_seen_by(s, viewer));
                let lib_hidden = seat.library.copies().len().saturating_sub(lib_keep);
                assert!(
                    seat.library.copies()[..lib_hidden]
                        .iter()
                        .all(|&c| c == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked own library copy ids"
                );
                let crypt_keep = usize::from(st.crypt_top_seen_by(s, viewer));
                let crypt_hidden = seat.crypt.copies().len().saturating_sub(crypt_keep);
                assert!(
                    seat.crypt.copies()[..crypt_hidden]
                        .iter()
                        .all(|&c| c == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked own crypt copy ids"
                );
            }
            if !st.hand_visible_to(s, viewer) {
                for (&card, &copy) in seat.hand.iter().zip(seat.hand.copies().iter()) {
                    if !st.seats[si].face_up.0.contains(&copy) {
                        assert!(
                            card == HIDDEN && copy == CopyId::NONE,
                            "game {game_idx}: legal_view({viewer_idx}) leaked seat {si} hand"
                        );
                    }
                }
            }
        }
        for (ci, c) in v.cards.iter().enumerate() {
            let id = CardId(ci as u32);
            if !st.stored_seen_by(id, viewer) {
                assert!(
                    c.stored.iter().all(|&x| x == HIDDEN)
                        && c.stored.copies().iter().all(|&x| x == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked card {ci} stored pile"
                );
            }
            if !st.chosen_seen_by(id, viewer) {
                assert!(
                    c.chosen.is_empty(),
                    "game {game_idx}: legal_view({viewer_idx}) leaked card {ci} hidden chosen"
                );
            }
        }
        for (mi, m) in v.minions.iter().enumerate() {
            if m.owner != viewer {
                assert!(
                    m.stored.0.iter().all(|&x| x == HIDDEN)
                        && m.stored.0.copies().iter().all(|&x| x == CopyId::NONE),
                    "game {game_idx}: legal_view({viewer_idx}) leaked minion {mi} stored pile"
                );
            }
        }
    }
}

fn check_options_non_leakage(d: &zvtes_api::Decision, game_idx: usize) {
    use zvtes_api::option::User;
    assert!(
        !d.options.is_empty(),
        "game {game_idx}: empty decision options in {:?}",
        d.window
    );
    for o in &d.options {
        let k = &o.key;
        let copies = [
            k.actor,
            k.minion,
            k.card.as_ref().and_then(|c| c.copy),
            k.card.as_ref().and_then(|c| c.from),
            match k.target {
                Some(Target::Card { copy }) => Some(copy),
                _ => None,
            },
            match o.user {
                Some(User::Minion { copy }) => Some(copy),
                _ => None,
            },
        ];
        assert!(
            copies
                .into_iter()
                .chain(o.effects.iter().map(|e| e.copy))
                .all(|c| c != Some(u32::MAX)),
            "game {game_idx}: unseen copy u32::MAX leaked in option {o:?}"
        );
        if let Some(r) = k.slot {
            let back = d
                .view
                .seats
                .iter()
                .find(|s| s.seat == r.seat)
                .and_then(|s| s.uncontrolled.get(r.slot as usize))
                .is_none_or(|u| u.card.id.is_none());
            assert!(
                !back || (k.card.is_none() && k.target.is_none()),
                "game {game_idx}: face-down slot leaked in option {o:?}"
            );
        }
    }
}

/// Partition every library card and crypt card across `GAMES * SEATS` decks so
/// every single card in `LIBRARY` and `CRYPT` is dealt into a 5-player game.
fn build_full_pool_decks() -> Vec<Vec<DeckList>> {
    let total_seats = GAMES * SEATS;
    let mut flat: Vec<DeckList> = (0..total_seats).map(|_| DeckList::new()).collect();
    let mut seen_lib = HashSet::new();
    let mut seen_crypt = HashSet::new();
    for (i, c) in LIBRARY.iter().enumerate() {
        seen_lib.insert(c.id);
        *flat[i % total_seats].entry(c.id.to_string()).or_default() += 1;
    }
    for (i, c) in CRYPT.iter().enumerate() {
        seen_crypt.insert(c.id);
        *flat[i % total_seats].entry(c.id.to_string()).or_default() += 1;
    }
    assert_eq!(seen_lib.len(), LIBRARY.len(), "every LIBRARY card dealt");
    assert_eq!(seen_crypt.len(), CRYPT.len(), "every CRYPT card dealt");
    flat.chunks(SEATS).map(|c| c.to_vec()).collect()
}

fn check_view(
    table: &mut Option<reduce::Table>,
    v: &TableView,
    over: bool,
    unordered: &mut BTreeMap<&'static str, usize>,
    game_idx: usize,
    at: &str,
) {
    let mut open = Default::default();
    if let Some(mut t) = table.take() {
        if over {
            t.v.phase = Phase::Over;
            t.v.transfers = None;
        }
        let missed = reduce::check(&mut t.v, v, unordered);
        assert!(
            missed.is_empty(),
            "game {game_idx} {at}: host event reducer diverged:\n{}",
            missed
                .into_iter()
                .map(|(p, ex)| format!("  {p}: {ex}"))
                .collect::<Vec<_>>()
                .join("\n")
        );
        open = t.open;
    }
    *table = Some(reduce::Table::new(v.clone(), &open));
}

#[test]
fn full_pool_property_sweep() {
    let games = build_full_pool_decks();
    let styles = ["random", "aggro_bleed", "wall"];
    let mut unordered: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut total_decisions = 0usize;

    for (game_idx, decks) in games.into_iter().enumerate() {
        let seed = 90_000 + game_idx as u64;
        let human_seat = game_idx % SEATS;
        let settings = Settings {
            prompt_mode: zvtes_api::PromptMode::Smart,
            views: Views::Steps,
            text: false,
            stops: Default::default(),
        };
        let spec = GameSpec {
            seed: Some(zvtes_api::format_seed(u128::from(seed))),
            time_limit: Some(15),
            spectator_delay: None,
            client: Some("full-pool".into()),
            bot_pool: None,
            seats: decks
                .into_iter()
                .enumerate()
                .map(|(i, deck)| SeatSpec {
                    name: format!("seat-{i}"),
                    deck,
                    player: if i == human_seat {
                        Player::Human {
                            settings: settings.clone(),
                        }
                    } else {
                        Player::Bot {
                            profile: styles[(game_idx + i) % styles.len()].into(),
                        }
                    },
                })
                .collect(),
        };
        let mut g = Game::new(
            format!("fp{game_idx}"),
            spec,
            &NoBots,
            Box::new(Ticks(Default::default())),
        )
        .unwrap();
        let human = g.human();
        let dealt = dealt_copies(g.engine());
        let mut last_places: HashMap<CopyId, Place> = HashMap::new();
        let mut table: Option<reduce::Table> = None;
        let mut rng = Rng(seed * 13 + 7);

        let mut outs = g.handle(
            human,
            cmd(Command::Join {
                token: None,
                after: None,
            }),
        );
        for o in &outs {
            match &o.message {
                Message::Joined(j) => {
                    table = Some(reduce::Table::new(j.view.clone(), &Default::default()));
                }
                Message::Events { events, .. } => {
                    if let Some(t) = &mut table {
                        for ev in events {
                            t.apply(&ev.kind);
                        }
                    }
                }
                Message::Decision(d) => {
                    check_view(&mut table, &d.view, false, &mut unordered, game_idx, "join");
                }
                Message::Over(o) => {
                    check_view(
                        &mut table,
                        &o.view,
                        true,
                        &mut unordered,
                        game_idx,
                        "join-over",
                    );
                }
                _ => {}
            }
        }
        check_copies_conserved(g.engine(), &dealt, &mut last_places, g.is_over(), game_idx);
        check_legal_view_non_leakage(g.engine(), game_idx);

        let mut steps = 0usize;
        while !g.is_over() {
            steps += 1;
            assert!(
                steps < DECISION_BUDGET,
                "game {game_idx}: exceeded decision budget"
            );
            let d = outs
                .iter()
                .rev()
                .find_map(|o| match &o.message {
                    Message::Decision(d) => Some(d.clone()),
                    _ => None,
                })
                .expect("a decision until game over");
            check_options_non_leakage(&d, game_idx);
            total_decisions += 1;

            let active: Vec<_> = d
                .options
                .iter()
                .filter(|o| matches!(o.key.kind, OptionKind::Play | OptionKind::UseAbility))
                .collect();
            let chosen = if !active.is_empty() && rng.below(2) == 0 {
                active[rng.below(active.len())]
            } else {
                &d.options[rng.below(d.options.len())]
            };
            outs = g.handle(
                human,
                cmd(Command::Answer {
                    decision: d.decision,
                    option: chosen.index,
                    card: named(&d),
                }),
            );
            for o in &outs {
                match &o.message {
                    Message::Events { events, .. } => {
                        if let Some(t) = &mut table {
                            for ev in events {
                                t.apply(&ev.kind);
                            }
                        }
                    }
                    Message::Decision(next_d) => {
                        check_view(
                            &mut table,
                            &next_d.view,
                            false,
                            &mut unordered,
                            game_idx,
                            "decision",
                        );
                    }
                    Message::Over(over) => {
                        check_view(
                            &mut table,
                            &over.view,
                            true,
                            &mut unordered,
                            game_idx,
                            "game-over",
                        );
                    }
                    _ => {}
                }
            }
            check_copies_conserved(g.engine(), &dealt, &mut last_places, g.is_over(), game_idx);
            check_legal_view_non_leakage(g.engine(), game_idx);
        }
    }
    assert!(
        total_decisions > 0,
        "full-pool sweep should execute decisions across all {GAMES} games"
    );
}
