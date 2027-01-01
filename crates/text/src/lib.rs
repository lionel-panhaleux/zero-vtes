//! The contract in English: events and options rendered from their
//! data alone, with the names a client knows — card names by KRCG id
//! (`Cards`), seats and minions from the views and events it was sent
//! (`Names`). What the host sends with the `text` setting is this.

mod effect;
mod event;
mod option;
mod prompt;

use std::collections::HashMap;

use zvtes_api::event::EventKind;
use zvtes_api::event::ZoneRef;
use zvtes_api::ids::{CopyId, KrcgId, MinionKind, Seat, Zone};
use zvtes_api::view::{ActionView, Card, ReferendumView, TableView};

pub use effect::{label, part, parts};
pub use event::{event, marker, strike, strike_declared};
pub use option::option;
pub use prompt::prompt;

/// Card names by KRCG id: the client's card database.
pub trait Cards {
    fn name(&self, id: KrcgId) -> Option<&str>;
    /// A vampire whose printed name others share, by KRCG's suffix (a
    /// decklist's name: "Helena (ADV)", "Theo Bell (G2)"); else its name.
    fn full_name(&self, id: KrcgId) -> Option<&str> {
        self.name(id)
    }
    /// A clan, Discipline or circle by its snake_case id, as printed
    /// ("gangrel_antitribu": "Gangrel antitribu"); `None`: title case.
    fn value(&self, id: &str) -> Option<&str> {
        let _ = id;
        None
    }
}

/// What a client knows of the table's names: seats, and every minion by
/// its copy as views and events showed it (a copy is never reused).
pub struct Names<'a> {
    cards: &'a dyn Cards,
    seats: Vec<String>,
    /// Each seat's prey, as the last view and oust events showed.
    prey: Vec<Seat>,
    minions: HashMap<CopyId, String>,
    /// Cards on the table by copy, as the table names them: a card on a
    /// minion with it ("Luciano's Feral Hound"), an uncontrolled vampire.
    table: HashMap<CopyId, String>,
    /// The minion each card on one is on.
    hosts: HashMap<CopyId, CopyId>,
    /// Each card on the table's own name (without the minion it is on).
    own: HashMap<CopyId, String>,
    /// The action under way, as the last view showed.
    action: Option<ActionView>,
    /// The referendum under way, as the last view showed.
    referendum: Option<ReferendumView>,
}

impl<'a> Names<'a> {
    pub fn new(cards: &'a dyn Cards) -> Names<'a> {
        Names {
            cards,
            seats: Vec::new(),
            prey: Vec::new(),
            minions: HashMap::new(),
            table: HashMap::new(),
            hosts: HashMap::new(),
            own: HashMap::new(),
            action: None,
            referendum: None,
        }
    }

    /// Learn the names a view shows.
    pub fn see(&mut self, v: &TableView) {
        self.seats = v.seats.iter().map(|s| s.name.clone()).collect();
        self.prey = v.seats.iter().map(|s| s.prey).collect();
        self.action = v.action.clone();
        self.referendum = v.referendum.clone();
        for s in &v.seats {
            for m in s.minions() {
                let name = match m.card.copy {
                    Some(c) => self.numbered(c, minion_name(m.kind, &m.name), m.card.numbered),
                    None => minion_name(m.kind, &m.name),
                };
                for c in &m.cards {
                    if let Some(copy) = c.card.copy {
                        // Two copies of one card on it: each by its number.
                        let twin = m
                            .cards
                            .iter()
                            .filter(|o| o.card.id.is_some() && o.card.id == c.card.id)
                            .count()
                            > 1;
                        let card = match c.card.nth {
                            Some(k) if twin => format!("{} ({k})", self.card(&c.card)),
                            _ => self.card(&c.card),
                        };
                        let owner = match m.kind {
                            MinionKind::Token => "ghoul token".to_string(),
                            _ => name.clone(),
                        };
                        self.table.insert(copy, format!("{owner}'s {card}"));
                        self.own.insert(copy, card.clone());
                        if let Some(h) = m.card.copy {
                            self.hosts.insert(copy, h);
                        }
                    }
                }
            }
            for c in &s.in_play {
                if let Some(copy) = c.card.copy {
                    // Two copies of one card on the table: each by its
                    // number among its Methuselah's, or by its Methuselah.
                    let alike = |cards: &[zvtes_api::view::InPlayView]| {
                        cards
                            .iter()
                            .filter(|o| o.card.id.is_some() && o.card.id == c.card.id)
                            .count()
                    };
                    let mine = alike(&s.in_play);
                    let all: usize = v.seats.iter().map(|o| alike(&o.in_play)).sum();
                    let card = match c.card.nth {
                        Some(k) if mine > 1 => format!("{} ({k})", self.card(&c.card)),
                        _ if all > 1 => format!("{}'s {}", s.name, self.card(&c.card)),
                        _ => self.card(&c.card),
                    };
                    self.own.insert(copy, card.clone());
                    self.table.insert(copy, card);
                }
            }
            for (i, u) in s.uncontrolled.iter().enumerate() {
                if let Some(copy) = u.card.copy {
                    // Two copies of one vampire there: each by its number;
                    // two vampires of one name, by their decklist names
                    // (Helena and Helena (ADV)).
                    let twin = s
                        .uncontrolled
                        .iter()
                        .filter(|o| o.card.id.is_some() && o.card.id == u.card.id)
                        .count()
                        > 1;
                    let namesake = s.uncontrolled.iter().any(|o| {
                        o.card.id.is_some_and(|id| Some(id) != u.card.id)
                            && self.card(&o.card) == self.card(&u.card)
                    });
                    let name = match (u.card.id, u.card.nth) {
                        (Some(_), Some(k)) if twin => format!("{} ({k})", self.card(&u.card)),
                        (Some(id), _) if namesake => self
                            .cards
                            .full_name(id)
                            .map_or_else(|| self.card(&u.card), str::to_string),
                        (Some(_), _) => self.card(&u.card),
                        (None, _) => format!("uncontrolled vampire #{}", i + 1),
                    };
                    self.table.insert(copy, name);
                }
            }
        }
    }

    /// Learn names, prey links, and action/referendum state from an event
    /// before a view arrives.
    pub fn hear(&mut self, e: &EventKind) {
        if let EventKind::ActionState { action } = e {
            self.action = Some((**action).clone());
            return;
        }
        if let EventKind::ActionEnds { .. } = e {
            self.action = None;
            return;
        }
        if let EventKind::ReferendumState { referendum } = e {
            self.referendum = Some((**referendum).clone());
            return;
        }
        if let EventKind::ReferendumEnds { .. } = e {
            self.referendum = None;
            return;
        }
        if let EventKind::Ousted { seat } | EventKind::Withdrew { seat } = e {
            if let Some(&next) = self.prey.get(*seat as usize) {
                for p in &mut self.prey {
                    if *p == *seat {
                        *p = next;
                    }
                }
            }
            return;
        }
        if let EventKind::EntersPlay {
            card,
            minion: Some(kind),
            ..
        }
        | EventKind::LeavesPlay {
            card,
            minion: Some(kind),
            ..
        }
        | EventKind::ActionStarts {
            acting: card,
            minion: kind,
            ..
        }
        | EventKind::ActingChanges {
            acting: card,
            minion: kind,
            ..
        } = e
        {
            if let Some(c) = card.copy {
                if !self.minions.contains_key(&c) {
                    let name = minion_name(*kind, &self.card(card));
                    self.numbered(c, name, card.numbered);
                }
            }
            return;
        }
        // A minion come into play by its move alone (an advanced vampire
        // merged: Helena (ADV)), named before a view shows it.
        if let EventKind::CardMoves {
            card,
            to:
                ZoneRef {
                    zone: Zone::Ready | Zone::Torpor | Zone::Incapacitated,
                    on: None,
                    ..
                },
            ..
        } = e
        {
            if let (Some(c), Some(_)) = (card.copy, card.id) {
                if !self.minions.contains_key(&c) {
                    let name = self.card(card);
                    self.numbered(c, name, card.numbered);
                }
            }
            return;
        }
        // A card on the table (before a view shows it): its name, and the
        // minion it is on.
        if let EventKind::EntersPlay {
            card,
            on,
            effect: false,
            ..
        }
        | EventKind::Moves {
            card,
            on,
            effect: false,
        } = e
        {
            let (Some(c), Some(_)) = (card.copy, card.id) else {
                return;
            };
            let name = self.card(card);
            self.own.insert(c, name.clone());
            match on {
                Some(h) => {
                    let owner = self.minion(*h);
                    self.table.insert(c, format!("{owner}'s {name}"));
                    self.hosts.insert(c, *h);
                }
                None => {
                    self.table.insert(c, name);
                    self.hosts.remove(&c);
                }
            }
        }
    }

    /// A minion's name as told, with its number when another minion of
    /// the game had its name first (`Card::numbered`), kept.
    fn numbered(&mut self, c: CopyId, base: String, n: Option<u8>) -> String {
        let name = match n {
            Some(k) => format!("{base} ({k})"),
            None => base,
        };
        self.minions.insert(c, name.clone());
        name
    }

    pub fn seat(&self, s: Seat) -> String {
        self.seats
            .get(s as usize)
            .cloned()
            .unwrap_or_else(|| format!("Seat {}", s + 1))
    }

    /// The action under way, as the last view showed.
    pub fn action(&self) -> Option<&ActionView> {
        self.action.as_ref()
    }

    /// The referendum under way, as the last view showed.
    pub fn referendum(&self) -> Option<&ReferendumView> {
        self.referendum.as_ref()
    }

    /// The minion a card is on, as the last view showed.
    pub fn host(&self, card: CopyId) -> Option<CopyId> {
        self.hosts.get(&card).copied()
    }

    pub fn prey(&self, s: Seat) -> Option<Seat> {
        self.prey.get(s as usize).copied()
    }

    /// A card on the table or a minion, by copy, as the table names it.
    pub fn copy(&self, c: CopyId) -> String {
        self.minions
            .get(&c)
            .or(self.table.get(&c))
            .cloned()
            .unwrap_or_else(|| "a card".into())
    }

    /// A minion as an option names it (a token without its article).
    pub fn minion_bare(&self, c: CopyId) -> String {
        let name = self.minion(c);
        match name.strip_prefix("a ghoul token") {
            Some("") => "ghoul token".into(),
            _ => name,
        }
    }

    /// Whether the table or the events showed this copy.
    pub fn knows(&self, c: CopyId) -> bool {
        self.minions.contains_key(&c) || self.table.contains_key(&c)
    }

    /// A card on the table by its own name (not the minion it is on).
    pub fn own(&self, c: CopyId) -> String {
        self.own.get(&c).cloned().unwrap_or_else(|| self.copy(c))
    }

    /// As `own`, only for a copy the table or the events showed.
    pub fn own_seen(&self, c: CopyId) -> Option<String> {
        (self.own.contains_key(&c) || self.knows(c)).then(|| self.own(c))
    }

    /// A card or minion by copy as an option names it.
    pub fn copy_bare(&self, c: CopyId) -> String {
        match self.minions.contains_key(&c) {
            true => self.minion_bare(c),
            false => self.copy(c),
        }
    }

    /// A clan, a Discipline, a circle by its snake_case id, as printed.
    pub fn value(&self, v: &str) -> String {
        if let Some(name) = self.cards.value(v) {
            return name.into();
        }
        v.split('_')
            .map(|w| {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_uppercase().chain(c).collect::<String>())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    /// A minion by copy; a card in play acting as one (Unleash Hell's
    /// Fury blocking) by its card's name.
    pub fn minion(&self, c: CopyId) -> String {
        self.minions
            .get(&c)
            .or(self.table.get(&c))
            .cloned()
            .unwrap_or_else(|| "a minion".into())
    }

    /// Whether a card is a minion's, one the views or events showed.
    pub fn is_minion(&self, c: &Card) -> bool {
        c.copy.is_some_and(|c| self.minions.contains_key(&c))
    }

    /// A card's name (a back: "a card").
    pub fn card(&self, c: &Card) -> String {
        self.card_id(c.id)
    }

    pub fn card_id(&self, id: Option<KrcgId>) -> String {
        id.and_then(|id| self.cards.name(id))
            .map_or_else(|| "a card".into(), str::to_string)
    }
}

/// A minion as the table names it: a token is nameless.
fn minion_name(kind: MinionKind, name: &str) -> String {
    match kind {
        MinionKind::Token => "a ghoul token".into(),
        _ => name.into(),
    }
}

#[cfg(test)]
mod tests {
    use zvtes_api::event::{ActionOutcome, ActionRef, EventKind, ReferendumOutcome};
    use zvtes_api::ids::{ActionKind, ActionStep, KrcgId, ReferendumStep};
    use zvtes_api::view::{ActionView, ReferendumView, Terms};

    use super::{Cards, Names};

    struct NoCards;
    impl Cards for NoCards {
        fn name(&self, _: KrcgId) -> Option<&str> {
            None
        }
    }

    #[test]
    fn hear_updates_and_clears_referendum_and_action_state() {
        let mut names = Names::new(&NoCards);
        let ref_view = ReferendumView {
            caller: 0,
            step: ReferendumStep::Terms,
            calling: None,
            card: None,
            votes_for: 0,
            votes_against: 0,
            ballots_for: 0,
            ballots_against: 0,
            terms: Terms {
                pending: vec![1, 2, 3],
                ..Default::default()
            },
            votes: Vec::new(),
        };
        names.hear(&EventKind::ReferendumState {
            referendum: Box::new(ref_view),
        });
        assert_eq!(names.referendum().unwrap().terms.pending, vec![1, 2, 3]);
        names.hear(&EventKind::ReferendumEnds {
            outcome: ReferendumOutcome::Passes,
            votes_for: 1,
            votes_against: 0,
            action: None,
            hunted: None,
        });
        assert!(names.referendum().is_none());

        let act_view = ActionView {
            seat: 0,
            acting: 1,
            kind: ActionKind::Bleed,
            step: ActionStep::Open,
            card: None,
            mode: None,
            x: None,
            source: None,
            target: None,
            bleed_target: Some(1),
            directed_seats: vec![1],
            bleed: Some(1),
            stealth: 0,
            blocker: None,
            intercept: None,
            joint_blocker: None,
            declined: Vec::new(),
            declining: false,
            bleed_breakdown: Vec::new(),
            stealth_breakdown: Vec::new(),
            intercept_breakdown: Vec::new(),
        };
        names.hear(&EventKind::ActionState {
            action: Box::new(act_view),
        });
        assert_eq!(names.action().unwrap().acting, 1);
        names.hear(&EventKind::ActionEnds {
            seat: 0,
            acting: 1,
            action: ActionRef {
                kind: ActionKind::Bleed,
                card: None,
                source: None,
                target: None,
                directed_seats: vec![1],
            },
            outcome: ActionOutcome::Succeeds,
            blocker: None,
        });
        assert!(names.action().is_none());
    }
}
