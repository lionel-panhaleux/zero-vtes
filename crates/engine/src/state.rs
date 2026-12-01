use crate::cards::{
    self, AbilitySource, AshPick, Holding, Layer, Modifier, Requirement, Scope, Stat,
};
use crate::copies::{CopyCounter, CopyId, Pile, Untracked};
use crate::crypt::{CryptCard, Sect, Title, CRYPT};
use crate::decision::ActionKind;
use crate::ids::{MinionId, SeatId};
use crate::library::{Body, CardType, Label, LIBRARY};

pub const START_POOL: i32 = 30;
pub const UNCONTROLLED_START: usize = 4;
pub const HAND_SIZE: usize = 7;

/// CRYPT index of the vampire with this printed name (test helper).
pub fn find_card(name: &str) -> u16 {
    CRYPT
        .iter()
        .position(|c| c.name == name)
        .unwrap_or_else(|| panic!("no V5 crypt card named {name:?}")) as u16
}

/// LIBRARY index of the library card with this printed name (test helper).
pub fn find_library(name: &str) -> u16 {
    LIBRARY
        .iter()
        .position(|c| c.name == name)
        .unwrap_or_else(|| panic!("no V5 library card named {name:?}")) as u16
}

/// The `turn_uses` key of a once-each-turn printed cost reduction
/// (Nergal), spent by the first blood-costing card he pays for.
pub fn once_cost_off_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX)
}

/// The `turn_uses` key of a once-each-turn redraw (Blackhorse Tanner).
pub fn once_redraw_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 2)
}

/// The `turn_uses` key of a once-each-turn printed unlock (Baba Yaga).
pub fn once_unlock_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 3)
}

/// The `turn_uses` key of a seat-wide once-each-turn cost reduction
/// (Baldesar Rossellini), apart from Nergal's.
pub fn once_seat_cost_off_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 5)
}

/// The `turn_uses` key of a once-each-turn printed hand size (Sascha
/// Vykos).
pub fn once_hand_size_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 4)
}

/// The combat's `abilities_used` key of a once-each-combat corruption on
/// damage (Elie Sansaricq).
pub fn once_corrupt_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 7)
}

/// The `turn_uses` key of Lucas Halton's once-each-turn blood burned
/// instead of locking for a block.
pub fn once_block_burn_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 6)
}

/// The `turn_uses` key of Lucubratio's once-each-turn discard instead of
/// locking for a block.
pub fn once_block_discard_key(m: MinionId) -> (crate::cards::AbilitySource, u8) {
    (crate::cards::AbilitySource::Vampire(m), u8::MAX - 8)
}

/// The cards of `cards` that `keep` keeps, one of each (copies are alike),
/// in card order.
pub fn distinct(cards: &[u16], keep: impl Fn(u16) -> bool) -> Vec<u16> {
    let mut out: Vec<u16> = cards.iter().copied().filter(|&c| keep(c)).collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Whether `i` is the first copy of its card among `cards` (copies in
/// hand are alike: one choice for them all, owner 2026-10-04).
pub fn first_copy(cards: &[u16], i: usize) -> bool {
    !cards[..i].contains(&cards[i])
}

/// Contest identity of a title (rulebook "Contested Titles" / "Vampiric
/// Sects"): one city's prince, baron and archbishop contest each other; a
/// clan's justicar and Inner Circle member do not; primogen is not unique.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TitleKey {
    City(&'static str),
    Justicar(&'static str),
    InnerCircle(&'static str),
    /// A unique title a card names (Saulot's Guiding Wisdom).
    Named(&'static str),
}

pub fn title_key(t: Title) -> Option<TitleKey> {
    match t {
        Title::Prince(c) | Title::Baron(c) | Title::Archbishop(c) => Some(TitleKey::City(c)),
        Title::Justicar(k) => Some(TitleKey::Justicar(k)),
        Title::InnerCircle(k) => Some(TitleKey::InnerCircle(k)),
        // The regent is unique; bishops, cardinals, prisci are not.
        Title::Regent => Some(TitleKey::Named("Regent")),
        // Nor is the Laibon magaji (rulebook "Laibon").
        Title::Bishop | Title::Cardinal | Title::Priscus | Title::Magaji | Title::Votes(_) => None,
        Title::Independent { name, .. }
        | Title::Laibon { name, .. }
        | Title::Camarilla { name, .. } => Some(TitleKey::Named(name)),
        Title::None | Title::Primogen => None,
    }
}

pub fn title_votes(t: Title) -> u8 {
    match t {
        Title::None => 0,
        Title::Primogen => 1,
        Title::Prince(_) | Title::Baron(_) | Title::Archbishop(_) => 2,
        Title::Justicar(_) => 3,
        Title::InnerCircle(_) => 4,
        Title::Bishop => 1,
        Title::Cardinal => 3,
        Title::Regent => 4,
        Title::Magaji => 2,
        // A priscus votes in the prisci block (its ballot), not with votes.
        Title::Priscus => 0,
        Title::Independent { votes, .. }
        | Title::Laibon { votes, .. }
        | Title::Camarilla { votes, .. }
        | Title::Votes(votes) => votes,
    }
}

/// What pays to play a card requiring a basic Discipline its vampire
/// lacks (`GameState::grant_payers`): a card in play (Infernal Familiar,
/// Amulet of Temporal Perception) or a vampire's text (Phagian).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GrantPayer {
    Card(CardId),
    Printed(MinionId),
}

/// What a vampire's printed modifier reads besides the state
/// (`GameState::printed_mod`): the action and the opposing minion.
#[derive(Clone, Copy, Debug, Default)]
pub struct PrintedCtx {
    pub kind: Option<ActionKind>,
    /// The action is one a card makes a hunt (`ActionCtx::card_hunt`).
    pub card_hunt: bool,
    pub directed: Option<bool>,
    pub opponent: Option<MinionId>,
    /// The card (and mode) the minion plays or puts in play (a printed
    /// cost reduction).
    pub card: Option<(u16, u8)>,
    /// The Methuselah the action is directed at ("+1 bleed against a
    /// Methuselah controlling …", Osvaldo Kühnemann).
    pub target: Option<SeatId>,
    /// Every Methuselah the action is directed at, `target` among them
    /// (Vaticination, Taunt the Caged Beast's second target: Kestrelle
    /// Hayes, PIB 20150526).
    pub targets: crate::ids::SeatSet,
    /// Not the acting minion: an "Action Modifier/Reaction" card is played
    /// as a reaction (PIB 20150924-2).
    pub reacting: bool,
    /// The combat round its strength is read in, 0 out of combat ("on any
    /// round of combat after the first", Don Michael Antonio Giovanni).
    pub round: u8,
    /// The action is granted by the modified vampire's own text (Black
    /// Annis: "other … actions").
    pub own_printed: bool,
    /// The action equips with a weapon card from hand (Adhiambo).
    pub equip_weapon: bool,
    /// An equip action (`ActionCtx::is_equip_action`: Roderick Phillips
    /// March).
    pub equip_action: bool,
    /// An employ action (`ActionCtx::is_employ_action`: Rosa Hernández).
    pub employ_action: bool,
    /// An action card recruiting the ally it finds (The Summoning [PRE]).
    pub recruit_action: bool,
    /// The action enters combat with a minion (Adhiambo).
    pub enters_combat: bool,
    /// The action's card puts a vampire in play (João Bilé).
    pub puts_vampire_in_play: bool,
    /// The library card of the card in play the action targets (Bulscu).
    pub target_card: Option<u16>,
    /// The card in play the action burns (`actions::burned_card`): Hiram
    /// "Hide" DeVries's location.
    pub burned_card: Option<CardId>,
    /// The vampire calling the referendum votes are read in (Maldavis).
    pub calling: Option<MinionId>,
    /// The title that referendum gives a vampire, passing (Jezebelle).
    pub referendum_title: Option<crate::crypt::Title>,
    /// The minions the action targets (Delizbieta of the Dark Eyes).
    pub target_minions: [Option<MinionId>; 2],
    /// The Methuselah whose master phase the card is played in (Matthew).
    pub master_phase_of: Option<SeatId>,
    /// The action's library card and the mode played (Shasa Abu Badr);
    /// none for a granted action.
    pub action_card: Option<(u16, u8)>,
    /// The ability declaring the action, a granted one (Allonzo Montoya's
    /// "actions that require").
    pub action_ability: Option<(cards::AbilitySource, u8)>,
    /// The labels of the ally or retainer entering play (Carmine
    /// Giovanni's wraiths): its card's, or what it represents.
    pub entrant: crate::StaticSlice<Label>,
}

impl PrintedCtx {
    /// Is the action a hunt (`crate::actions::is_hunt`)?
    pub fn is_hunt(&self) -> bool {
        self.kind
            .is_some_and(|k| crate::actions::is_hunt(k, self.card_hunt))
    }
}

/// What a minion's printed text takes off a card's cost
/// (`GameState::printed_cost_off`): pool, blood, "blood or pool".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct CostOff {
    pub pool: u8,
    pub blood: u8,
    pub either: u8,
    /// Blood added instead ("cards that require Sanguinus cost Tom an
    /// additional blood"): a negative `Stat::BloodCostOff`.
    pub blood_extra: u8,
}

impl CostOff {
    /// Take the reductions off a `(pool, blood)` cost, the surcharges on.
    pub fn apply(self, pool: &mut i32, blood: &mut u8) {
        *pool = (*pool - self.pool as i32).max(0);
        *blood = blood.saturating_sub(self.blood) + self.blood_extra;
        crate::plays::reduce(pool, blood, self.either);
    }
}

/// What a minion is. An ally is a library card in play (`id`, its
/// `CardInPlay::body` points back) with its entering version's type line
/// (`body`; rulebook "Ally cards", advanced rules 5.5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum MinionKind {
    Vampire(u16),
    /// An imbued (CRYPT index): a mortal ally from the crypt, its blood its
    /// life (rulebook "Appendix: Imbued Rules" 1).
    Imbued(u16),
    /// Call the Great Beast become a vampire: 9-capacity, clanless,
    /// Independent, infernal, 4 strength, 3 bleed (`beast_disciplines`).
    GreatBeast {
        card: u16,
        id: CardId,
    },
    /// Unleash Hell's Fury attempting to block: "considered a 9-capacity
    /// infernal vampire with +2 intercept during that attempt", 0 blood.
    Fury {
        card: u16,
        id: CardId,
    },
    Ally {
        card: u16,
        id: CardId,
        body: Body,
    },
    /// A library card in play as a vampire (Childe of the Revolution, Web of
    /// Knives Recruit): only what `born` describes, the card's own name,
    /// type and text inert (advanced rules 1.4, 5.1.3).
    Created {
        card: u16,
        id: CardId,
        /// Its clan; none, a clanless one's copy (Dual Form on the Great
        /// Beast).
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
        clan: Option<crate::StaticStr>,
        sect: Sect,
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_ref"))]
        born: crate::StaticRef<Born>,
    },
    /// "A nameless, textless ghoul ally" (Absimiliard's Army, `source`): no
    /// card in play, no contest (LSJ 20040623); removed as it leaves.
    Token {
        card: u16,
        body: Body,
        source: CardId,
    },
    /// An imbued (CRYPT index) raised as an ally (Pressing Flesh, LSJ
    /// 20100211): its card and text, no longer an imbued (no creed,
    /// virtue or conviction), 1 strength and 1 bleed.
    CryptAlly(u16),
    /// A minion card in play representing an ally (`of`), its own text
    /// inert: `card` a CRYPT index if `crypt`, else a LIBRARY one (Spell of
    /// Life's mummies, Khazar's Diary's wraiths).
    Represented {
        card: u16,
        crypt: bool,
        body: Body,
        #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_ref"))]
        of: crate::StaticRef<Represent>,
    },
}

/// What a represented minion is, as the card putting it in play prints it
/// (`MinionKind::Represented`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Represent {
    pub subtype: crate::library::Label,
    /// Its life; `None`, its card's capacity (Spell of Life).
    pub life: Option<u8>,
    pub strength: u8,
    pub bleed: u8,
    /// Stealth on each of its actions (Khazar's Diary's wraith).
    pub stealth: u8,
    /// Unique, its card's name in play and contested (LSJ 20070928-2).
    pub named: bool,
    /// It can enter combat with a minion as a Ⓓ action.
    pub rush: bool,
}

#[cfg(feature = "snapshot")]
impl Default for Represent {
    fn default() -> Self {
        Represent {
            subtype: Label::Mortal,
            life: None,
            strength: 0,
            bleed: 0,
            stealth: 0,
            named: false,
            rush: false,
        }
    }
}

/// What a created vampire is beyond its clan and sect, as its card prints
/// it: "a 3-capacity (non-unique) Independent Assamite with Celerity [cel],
/// Obfuscate [obf], Potence [pot], Quietus [qui] and 3 blood who is Blood
/// cursed" (Web of Knives Recruit).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub struct Born {
    pub capacity: u8,
    #[cfg_attr(
        feature = "snapshot",
        serde(deserialize_with = "crate::snapshot::static_str_slice::deserialize")
    )]
    pub disciplines: crate::StaticSlice<crate::StaticStr>,
    pub blood_cursed: bool,
    /// A unique vampire, contested as one (Abomination).
    pub unique: bool,
}

#[cfg(feature = "snapshot")]
impl Default for Born {
    fn default() -> Self {
        NEWBORN
    }
}

/// `unique` hashed only when set: the fuzz goldens' hashes kept.
impl std::hash::Hash for Born {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.capacity.hash(h);
        self.disciplines.hash(h);
        self.blood_cursed.hash(h);
        if self.unique {
            self.unique.hash(h);
        }
    }
}

/// A 1-capacity vampire with no Discipline (Childe of the Revolution,
/// Waters of Duat, The Embrace).
pub const NEWBORN: Born = Born {
    capacity: 1,
    disciplines: &[],
    blood_cursed: false,
    unique: false,
};

/// The distinct master Discipline cards of a pile (Legion).
pub fn master_disciplines(pile: &[u16]) -> Vec<u16> {
    distinct(pile, |c| {
        let l = &LIBRARY[c as usize];
        l.types.contains(&CardType::Master) && l.labels.contains(&Label::Discipline)
    })
}

/// Raw Recruit's Gargoyles: Fortitude, Potence, Visceratika and flight, by
/// capacity (index capacity - 1).
pub static RECRUITED_GARGOYLES: [Born; 11] = {
    let mut out = [NEWBORN; 11];
    let mut i = 0;
    while i < 11 {
        out[i] = Born {
            capacity: i as u8 + 1,
            disciplines: &["for", "pot", "vis", "FLIGHT"],
            blood_cursed: false,
            unique: false,
        };
        i += 1;
    }
    out
};

/// Legion's fledglings: a 1-capacity vampire with 1 level of a
/// Discipline, by `cards::DISCIPLINE_KEYS` index.
pub static FLEDGLINGS: [Born; 34] = {
    let mut out = [NEWBORN; 34];
    let mut i = 0;
    while i < 34 {
        out[i] = Born {
            capacity: 1,
            disciplines: std::slice::from_ref(&FLEDGLING_KEYS[i]),
            blood_cursed: false,
            unique: false,
        };
        i += 1;
    }
    out
};

/// `cards::DISCIPLINE_KEYS` as a static, for `FLEDGLINGS` to borrow from.
static FLEDGLING_KEYS: [&str; 34] = crate::cards::DISCIPLINE_KEYS;

/// The fledgling with 1 level of Discipline `tag`; none known, none.
pub fn fledgling(tag: &str) -> &'static Born {
    crate::cards::DISCIPLINE_KEYS
        .iter()
        .position(|k| k.eq_ignore_ascii_case(tag))
        .map_or(&NEWBORN, |i| &FLEDGLINGS[i])
}

impl MinionKind {
    /// The ally's LIBRARY index; `None` for a vampire.
    pub fn ally_card(self) -> Option<u16> {
        match self {
            MinionKind::Ally { card, .. } => Some(card),
            // Textless: no card to read.
            MinionKind::Vampire(_)
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }
}

/// Fiendish Tongue's unlock (`Minion::discard_unlock`): the clan, the
/// blood, and the card and copy granting it (its cause, no part of the
/// game's identity).
pub type DiscardUnlock = (crate::StaticStr, u8, Untracked<Option<(u16, CopyId)>>);

/// Unlock scheduled for the next discard phase
/// (`Minion::pending_discard_unlock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(bound(deserialize = "")))]
pub enum PendingDiscardUnlock {
    /// Unlocks automatically (Feral Hound [ani]).
    Always,
    /// Unlocks automatically if still of this clan (Crusade: Istanbul).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    IfClan(crate::StaticStr),
    /// Controller may unlock it if still of this clan (Crusade: Rome).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::static_str"))]
    MayIfClan(crate::StaticStr),
}

/// When a temporary control ends (`TempControl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum TempUntil {
    /// End of its controller's turn; `skip` extra ends outlasted (Ayelea: 1).
    EndOfTurn(u8),
    /// Its controller's next unlock phase (Malkavian Dementia).
    Unlock,
    /// Its giver's next unlock phase (Parmenides; LSJ 20010622).
    GiversUnlock,
    /// End of the minion phase it was taken in (Miguel Cordovera).
    MinionPhaseEnd,
    /// End of the next action, any minion's (`2` when taken during an action,
    /// `1` after; Spirit Marionette [OBE], rules-qa 124.218), else end of turn.
    ActionEnd(u8),
}

/// Temporary control held over a minion (`Minion::temp`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct TempControl {
    pub from: SeatId,
    pub until: TempUntil,
}

/// A minion in play: a vampire or an ally.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct Minion {
    /// `GameState::entry_clock` as it last entered play, 0 out of play
    /// (Chameleon); a merge or a control change is no entry.
    pub entered_at: u32,
    pub owner: SeatId,
    /// Its card's copy, for a vampire or a token (others:
    /// `GameState::minion_copy`).
    pub copy: Untracked<CopyId>,
    pub kind: MinionKind,
    /// A vampire's blood; an ally's life (advanced rules 5.5.1: an ally
    /// has life, not blood, and never pays a blood cost).
    pub blood: u8,
    /// The blood (life) it lost since the current action was declared,
    /// whatever took it (Momentary Delay).
    pub blood_lost_action: Sparse,
    pub locked: bool,
    pub in_torpor: bool,
    /// An imbued with no life, in the incapacitated region: controlled,
    /// not ready (rulebook "Appendix: Imbued Rules" 5).
    pub incapacitated: bool,
    /// A conviction played on this imbued this unlock phase (one each,
    /// rulebook "Appendix: Imbued Rules" 2).
    pub conviction_played: bool,
    pub in_play: bool,
    /// Face down and out of play, blood kept (rulebook "Contested Cards").
    pub contested: bool,
    /// Contested yet in play and usable: a crypt card in a two-player game
    /// (`Format::TwoPlayer`), its upkeep due in each unlock phase.
    pub contested_in_play: bool,
    /// Out of play with its cards and counters, remembering its effects
    /// (Descent into Darkness). `in_play` stays true: a site reading
    /// `in_play` must also exclude this, or read `present()`.
    pub out_of_play: bool,
    /// The title it claims is under contest.
    pub title_contested: bool,
    /// A disease counter (Vampiric Disease): one at most.
    pub disease: bool,
    /// Pox counters (Smallpox Griet).
    pub pox: u8,
    /// The printed title is gone for the game: yielded, stolen or replaced
    /// (rulebook "Vampiric Sects": one title per vampire).
    pub title_lost: bool,
    /// A title gained with no card for it (Valerius's steal; a title card
    /// represents its own, `GameState::claimed_title`).
    pub granted_title: Option<Title>,
    /// The NRA special cap on bleeds (rules-qa 1.4).
    pub bled_this_turn: bool,
    /// It announced an action this turn (Loner).
    pub attempted_this_turn: bool,
    /// An action of its succeeded this turn, a fizzle too (Loner; LSJ
    /// 20070411).
    pub succeeded_this_turn: bool,
    /// Bleeds it may take this turn past the cap (Taking the Skin: Minion).
    pub extra_bleeds: u8,
    /// Performed a political action whose referendum passed this turn
    /// (Antonio Delgado: "he can unlock during the discard phase").
    pub referendum_passed_turn: bool,
    /// One political action per minion per turn (rulebook "Political
    /// Action"; NRA on resolution, rules-qa 1.4).
    pub political_this_turn: bool,
    /// Announced a recruit ally action this turn (Marlena: "only 1 …
    /// each turn").
    pub recruited_ally_this_turn: bool,
    /// Gained blood from a hunting ground this turn ("a vampire can gain
    /// blood from only one hunting ground each turn").
    pub hunting_ground_fed: bool,
    /// "Does not unlock as normal during their next unlock phase" (Stolen
    /// Police Cruiser): cleared by that unlock phase.
    pub skip_unlock: bool,
    /// Goes to torpor as its combat ends (Undead Persistence).
    pub torpor_after_combat: bool,
    /// Actions it performed this turn that reached resolution (NRA,
    /// rules-qa 1.4).
    pub acted: Vec<ActionId>,
    /// Action cards it may perform again this turn, one entry a repeat
    /// (Nocturn [OBT]).
    pub repeats: Vec<u16>,
    /// The minions its two-action ability has had one action at, and the
    /// turn (Quincy, The Trapper).
    pub progress: Vec<(MinionId, u32)>,
    /// Cannot act this turn: recruited (rulebook "Recruit Ally"; one put
    /// in play otherwise can, advanced rules 5.5.4) or barred by a card
    /// (Mirror's Visage).
    pub recruited: bool,
    /// Successful recruit ally actions this turn (Spectral Servitor
    /// unlocks its recruiter on the first).
    pub recruits_this_turn: u8,
    /// Its "once each combat" play as a vampire made this combat (Ghouled).
    pub as_vampire_spent: bool,
    /// The turn its "once each turn" play as a vampire was made (Ananasi
    /// Vampirephile).
    pub as_vampire_turn: SparseOption<u32>,
    /// Card names played under `Limit::BetweenUnlockPhases`.
    pub played_since_unlock: Vec<u16>,
    /// "This ally cannot gain life (instead, any life it would gain goes
    /// to the blood bank)" (Aggressive Corpse, Rotting Behemoth).
    pub no_life_gain: bool,
    /// Unlock scheduled for the next discard phase (Feral Hound [ani],
    /// Crusade: Istanbul, Crusade: Rome): cleared by that phase.
    pub pending_discard_unlock: Option<PendingDiscardUnlock>,
    /// Became Black Hand in play (Mateusz Kazimirski).
    pub gained_black_hand: bool,
    /// Bonuses lasting until an expiry, the seat whose phase ends them
    /// (Dive into Madness [dem], Gear Up).
    pub timed: Vec<(crate::cards::Lasting, Expiry, SeatId)>,
    /// Stealth its next action this turn gets, taken as it is declared
    /// (Tangle Atropos' Hand [TEM]).
    pub next_action_stealth: u8,
    /// The circle New Blood chose as he entered play (`Minion::circle`).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub chosen_circle: Option<crate::StaticStr>,
    /// Fiendish Tongue: the clan it must still be and the blood it can burn
    /// in the next discard phase to unlock, and its card and copy, the
    /// blood's cause (Crusade: Rome's at 0, none).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::opt_discard_unlock")
    )]
    pub discard_unlock: Option<DiscardUnlock>,
    /// Corruption counters, by the Methuselah whose they are; a banished
    /// vampire keeps them (owner, 2026-09-26: rules-qa 25.1).
    pub corruption: Vec<(SeatId, u8)>,
    /// Graft counters (Dr. Morrow): any of them count once (LSJ 20070306).
    pub grafts: u8,
    /// Committed diablerie: ignores Blood Weakens and The Slow Withering
    /// until a Gehenna event is played.
    pub diablerie_shield: bool,
    /// Its successful bleeds: (turn, the Methuselah bled, the bleed
    /// amount) (Public Enemy, Retribution: "since your last turn").
    pub bleeds: Vec<(u32, SeatId, u8)>,
    /// Made Red List by a card (Public Enemy), for good.
    pub made_red_list: bool,
    /// Its printed Red List lifted (Priority Shift), for good.
    pub red_list_lifted: Sparse,
    /// Its diableries: (turn, the victim's clan as it was diablerized)
    /// (Carlton Van Wyk, Community Justice).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_u32_opt_str")
    )]
    pub diableries: SparseVec<(u32, Option<crate::StaticStr>)>,
    /// The non-Red List vampires it burned: (turn, their controller then)
    /// (Rubicon; LSJ 20090923: in combat, the opposing minion).
    pub burned_vampires: Unhashed<Vec<(u32, SeatId)>>,
    /// The game turn of its last successful hunt
    /// (`Engine::successful_hunt_riders`; Songs of the Distant Vitae,
    /// rules-qa 89.26).
    pub hunted_turn: Option<u32>,
    /// The `GameState::action_serial` of its last successful hunt (Blanche
    /// Hill: this hunt's, not an earlier one's that turn).
    pub hunted_action: Unhashed<u32>,
    /// The game turn it last played a card requiring a Discipline (Veil
    /// of Darkness: "his or her first card that turn").
    pub discipline_card_turn: Option<u32>,
    /// Has diablerized an older vampire (Smudge the Ignored).
    pub diablerized_older: bool,
    /// Took a hunt action this turn (Thirst: "who did not hunt during that
    /// minion phase").
    pub hunted: bool,
    /// It cannot act, block or play cards while this vampire is not ready
    /// (Legion's fledgling).
    pub tethered_to: Option<MinionId>,
    /// The clan a created vampire is enslaved to (Raw Recruit's Gargoyle);
    /// a crypt vampire's is `CryptCard::slave`.
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub slave_of: Option<crate::StaticStr>,
    /// No longer a slave (Virstania, The Great Mother).
    pub freed_slave: bool,
    /// Held under temporary control (`TempControl`: Puppet Master [DOM],
    /// Ayelea, Malkavian Dementia, Parmenides, Miguel Cordovera, Spirit
    /// Marionette [OBE]).
    pub temp: Option<TempControl>,
    /// The minion's owner, when its control changed for good
    /// (`take_for_good`: Graverobbing, Entrancement): its ash heap is the
    /// owner's.
    pub origin: Option<SeatId>,
    /// A sect a card made it (Twilight Camp: "make that vampire Anarch").
    pub sect_override: Option<Sect>,
    /// Levels gained for good, a name each (Cloak of Blood).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::vec_static_str"))]
    pub gained_levels: Vec<crate::StaticStr>,
    /// Clot counters: torpor or burned each unlock phase (Blade Clot).
    pub clots: u8,
    /// The Methuselah whose Blade Clot moved the last clot here: an
    /// "older" rescuer read as they read capacities (Orun's).
    pub clots_by: Option<SeatId>,
    /// "Considered the same clan and sect as" a vampire, while the card
    /// stays on it (Derange): over the underlying clan and sect (LSJ
    /// 20100811), set as played, moving with the card (LSJ 20070707).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::opt_str_sect_card")
    )]
    pub deranged: Option<(crate::StaticStr, Sect, CardId)>,
    /// The sect overrides on it in arrival order, the latest applying
    /// (`GameState::considered_sect`: Derange, Writ of Acceptance; LSJ
    /// 20100811, rules-qa 111.54).
    pub considered: SparseVec<(Sect, CardId)>,
    /// The clan overrides on it in arrival order once a clan-only one
    /// joins (Clan Impersonation beside Derange), the latest applying
    /// (LSJ 20021209, adv. §5.9.2; `Engine::clan_override`).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_str_card")
    )]
    pub clan_overrides: SparseVec<(crate::StaticStr, CardId)>,
    /// Taint counters (Barbaro Lucchese): at 2, burned and it becomes
    /// infernal.
    pub taint: u8,
    /// The clan it changed to (Barbaro Lucchese), for good; Derange still
    /// overrides it while on it (advanced rules §5.9).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub clan_change: Option<crate::StaticStr>,
    /// Pact counters on it (Diabolic Lure).
    pub pact: u8,
    /// Capacity lost for the rest of the game (Dual Form [PRO], Violet
    /// Tremain; never below 1, RTR 19990712).
    pub capacity_less: u8,
    /// A copy of a vampire (Dual Form [PRO]): its capacity and Discipline
    /// levels (`cards::DISCIPLINE_KEYS`), read from the original as the
    /// action resolved (ANK 20170226).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_copy_of"))]
    pub copy_of: Option<(u8, [u8; crate::cards::DISCIPLINE_KEYS.len()])>,
    /// The vampire this copy was made of (Dual Form): if either leaves the
    /// ready region, the others are burned (LSJ 20050117).
    pub dual_of: Option<MinionId>,
    /// Made infernal by a card (Diabolic Lure's pact counters).
    pub made_infernal: bool,
    /// Made sterile for good (Muricia): 1 once made.
    pub made_sterile: Sparse,
    /// Merged (rulebook "Advanced"): the base card under the advanced one,
    /// its text still applying (`cards::vampire_of`).
    pub merged: Option<u16>,
    /// The base card's copy, when merged.
    pub merged_copy: Untracked<CopyId>,
    /// The Great Beast's three Disciplines, superior.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::arr3_opt_static_str")
    )]
    pub beast_disciplines: [Option<crate::StaticStr>; 3],
    /// The Sabbat path it follows when not the one printed on it (Black
    /// Chantry, 2025-06-12: one path at a time): one followed in an
    /// influence phase (`Choice::FollowPath`).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub path_override: Option<crate::StaticStr>,
    /// "Must hunt this turn" (Childe of the Revolution): as a vampire with
    /// no blood, until it hunts or the turn ends.
    pub must_hunt: bool,
    /// Hostage counters (Carver's Meat Packing and Storage).
    pub hostage: u8,
    /// Torture counters (The Path of Lilith).
    pub torture: u8,
    /// Nightmare counters (Week of Nightmares).
    pub nightmare: u8,
    /// The location chosen as it entered play (Grotesque,
    /// `Effect::BindLocationOnEntry`).
    pub bound_location: SparseOption<CardId>,
    /// Oath counters on this vampire, by the vampire that put them (The
    /// Oath).
    pub oaths: SparseVec<(MinionId, u8)>,
    /// 1: does not unlock as normal while it remains in torpor (Rowan Ring,
    /// Wooden Stake; LSJ 19980831), cleared as it leaves torpor.
    pub no_unlock_in_torpor: Sparse,
    /// The requirements met once each game and the card each was spent on
    /// (Vidal Jarbeaux: `Stat::MeetsRequirementsOncePerGame`).
    pub met_once: SparseVec<(cards::MetKey, u16)>,
    /// `GameState::turn` as it last entered play, stamped with `entered_at`
    /// (Toy Chest Test's "put into play since your last turn").
    pub entered_turn: Unhashed<u32>,
    /// Its card was contested since it last entered play, a two-player
    /// contest included (Toy Chest Test).
    pub was_contested: Unhashed<bool>,
    /// Cards moved onto it face down from its controller's hand, played by
    /// it only (Hukros: `Effect::StorePickedOnHost`).
    pub stored: SparsePile,
    /// The pool its controller burned for its scarce penalty as it last
    /// left the uncontrolled region (The Path of Tears).
    pub scarce_paid: Sparse,
    /// Transfusion counters on it, by the Methuselah that put them
    /// (Transfusion [THN]).
    pub transfusion: SparseVec<(SeatId, u8)>,
    /// A recruit or employ action of its succeeded this turn (Szechenyi
    /// Jolán).
    pub hired_this_turn: Unhashed<bool>,
    /// Counters printed text puts on it, by kind (Aziz's status, Byzar's
    /// burn, Gwen Brand's founder, Nahir's research, Makarios's seduction).
    pub counters: SparseVec<(cards::MinionCounter, u8)>,
    /// The clan its derangement counters make it, as last settled against
    /// its live capacity (Theron; `GameState::settle_counter_clans`).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_static_str")
    )]
    pub counter_clan: SparseOption<&'static str>,
    /// The equipment cards its successful equip actions equipped this turn
    /// (Yusuf).
    pub equipped_this_turn: Unhashed<Vec<u16>>,
    /// An equip action of its succeeded this turn, one equipping nothing too
    /// (Idalia).
    pub equip_action_this_turn: Unhashed<bool>,
}

#[cfg(feature = "snapshot")]
impl Default for Minion {
    fn default() -> Self {
        Minion::new(SeatId(0), MinionKind::Vampire(0), 0)
    }
}

/// Identity of an action for the no-repeat-action rule (spec §3.5.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum ActionId {
    /// An action card played from hand: same printed name.
    Card(u16),
    /// An action granted by a card in play: the same copy's same ability
    /// (Open War: LSJ 20100909).
    InPlay(CardId, u8),
    /// A vampire's printed action, by vampire and ability index: never a
    /// card's or a rulebook action (spec §3.8.1).
    Printed(MinionId, u8),
    /// A rulebook action and its target, recorded only where a card bars
    /// repeating it (Change of Target); otherwise repeatable (LSJ 20060522).
    Rulebook(ActionKind, Option<MinionId>),
}

impl ActionId {
    pub fn same(self, other: ActionId) -> bool {
        match (self, other) {
            (ActionId::Card(a), ActionId::Card(b)) => {
                LIBRARY[a as usize].name == LIBRARY[b as usize].name
            }
            (ActionId::InPlay(a, i), ActionId::InPlay(b, j)) => a == b && i == j,
            (ActionId::Printed(m, a), ActionId::Printed(n, b)) => m == n && a == b,
            (ActionId::Rulebook(k, a), ActionId::Rulebook(l, b)) => k == l && a == b,
            _ => false,
        }
    }
}

impl Minion {
    /// The Methuselah it returns to when temporary control ends, if any.
    pub fn temp_from(&self) -> Option<SeatId> {
        self.temp.map(|t| t.from)
    }

    /// The Methuselah whose ash heap it goes to: its owner, whoever
    /// controls it now (`origin`, `temp`).
    pub fn owner_seat(&self) -> SeatId {
        self.origin.or(self.temp_from()).unwrap_or(self.owner)
    }

    /// Controlled by `s` for good: its owner kept (`origin`, its ash heap
    /// the owner's), a temporary control over.
    pub fn take_for_good(&mut self, s: SeatId) {
        let origin = self.owner_seat();
        self.origin = (origin != s).then_some(origin);
        self.temp = None;
        self.owner = s;
    }

    /// Expelled this turn (`Lasting::Expelled`).
    pub fn is_expelled(&self) -> bool {
        self.timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::Expelled)
    }

    /// Treated as a mortal ally for the action under way (The Grandest Trick).
    pub fn is_as_mortal_ally(&self) -> bool {
        self.timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::AsMortalAlly)
    }

    /// May it bleed this turn: under the once-a-turn cap, or with a bleed
    /// past it (rules-qa 1.4; Taking the Skin: Minion)?
    pub fn may_bleed(&self) -> bool {
        !self.bled_this_turn || self.extra_bleeds > 0
    }

    /// A bleed reached resolution: the cap, or a bleed past it, spent.
    pub fn mark_bled(&mut self) {
        if self.bled_this_turn {
            self.extra_bleeds = self.extra_bleeds.saturating_sub(1);
        }
        self.bled_this_turn = true;
    }

    /// The oath counters `giver` put on this minion.
    pub fn oaths_from(&self, giver: MinionId) -> u8 {
        self.oaths
            .0
            .iter()
            .find(|&&(g, _)| g == giver)
            .map_or(0, |&(_, n)| n)
    }

    /// One more oath counter from `giver`.
    pub fn add_oath(&mut self, giver: MinionId) {
        match self.oaths.0.iter_mut().find(|(g, _)| *g == giver) {
            Some((_, n)) => *n = n.saturating_add(1),
            None => self.oaths.0.push((giver, 1)),
        }
    }

    /// `seat`'s corruption counters on this minion.
    pub fn corruption_of(&self, seat: SeatId) -> u8 {
        self.corruption
            .iter()
            .find(|(s, _)| *s == seat)
            .map_or(0, |&(_, n)| n)
    }

    pub fn add_corruption(&mut self, seat: SeatId, n: u8) {
        match self.corruption.iter_mut().find(|(s, _)| *s == seat) {
            Some((_, k)) => *k += n,
            None => self.corruption.push((seat, n)),
        }
    }

    /// Burn up to n of `seat`'s corruption counters.
    fn burn_corruption(&mut self, seat: SeatId, n: u8) {
        if let Some((_, k)) = self.corruption.iter_mut().find(|(s, _)| *s == seat) {
            *k = k.saturating_sub(n);
        }
        self.corruption.retain(|&(_, k)| k > 0);
    }

    /// A minion entering play: ready, unlocked and uncontested, with no
    /// history.
    pub fn new(owner: SeatId, kind: MinionKind, blood: u8) -> Minion {
        Minion {
            owner,
            copy: Untracked(CopyId::NONE),
            kind,
            blood,
            blood_lost_action: Sparse(0),
            locked: false,
            in_torpor: false,
            incapacitated: false,
            conviction_played: false,
            in_play: true,
            contested: false,
            contested_in_play: false,
            out_of_play: false,
            title_contested: false,
            disease: false,
            pox: 0,
            title_lost: false,
            granted_title: None,
            bled_this_turn: false,
            attempted_this_turn: false,
            succeeded_this_turn: false,
            extra_bleeds: 0,
            referendum_passed_turn: false,
            political_this_turn: false,
            recruited_ally_this_turn: false,
            hunting_ground_fed: false,
            skip_unlock: false,
            torpor_after_combat: false,
            acted: Vec::new(),
            repeats: Vec::new(),
            progress: Vec::new(),
            recruited: false,
            recruits_this_turn: 0,
            as_vampire_spent: false,
            as_vampire_turn: SparseOption(None),
            played_since_unlock: Vec::new(),
            pending_discard_unlock: None,
            gained_black_hand: false,
            timed: Vec::new(),
            next_action_stealth: 0,
            chosen_circle: None,
            discard_unlock: None,
            corruption: Vec::new(),
            grafts: 0,
            diablerie_shield: false,
            diableries: SparseVec::default(),
            burned_vampires: Unhashed(Vec::new()),
            hunted_turn: None,
            hunted_action: Unhashed(0),
            discipline_card_turn: None,
            diablerized_older: false,
            bleeds: Vec::new(),
            made_red_list: false,
            red_list_lifted: Sparse(0),
            hunted: false,
            gained_levels: Vec::new(),
            clots: 0,
            clots_by: None,
            tethered_to: None,
            slave_of: None,
            freed_slave: false,
            temp: None,
            origin: None,
            capacity_less: 0,
            copy_of: None,
            dual_of: None,
            pact: 0,
            made_infernal: false,
            made_sterile: Sparse(0),
            taint: 0,
            clan_change: None,
            deranged: None,
            considered: SparseVec::default(),
            clan_overrides: SparseVec::default(),
            sect_override: None,
            merged: None,
            merged_copy: Untracked(CopyId::NONE),
            beast_disciplines: [None; 3],
            path_override: None,
            no_life_gain: false,
            must_hunt: false,
            hostage: 0,
            torture: 0,
            nightmare: 0,
            bound_location: SparseOption(None),
            oaths: SparseVec(Vec::new()),
            no_unlock_in_torpor: Sparse(0),
            met_once: SparseVec(Vec::new()),
            entered_at: 0,
            entered_turn: Unhashed(0),
            was_contested: Unhashed(false),
            stored: SparsePile::default(),
            scarce_paid: Sparse(0),
            transfusion: SparseVec::default(),
            hired_this_turn: Unhashed(false),
            counters: SparseVec::default(),
            counter_clan: SparseOption(None),
            equipped_this_turn: Unhashed(Vec::new()),
            equip_action_this_turn: Unhashed(false),
        }
    }

    /// The counters of kind `k` on it (`Minion::counters`).
    pub fn counter(&self, k: cards::MinionCounter) -> u8 {
        self.counters
            .0
            .iter()
            .find(|&&(c, _)| c == k)
            .map_or(0, |&(_, n)| n)
    }

    /// `n` more counters of kind `k` on it.
    pub fn add_counter(&mut self, k: cards::MinionCounter, n: u8) {
        if n == 0 {
            return;
        }
        match self.counters.0.iter_mut().find(|(c, _)| *c == k) {
            Some((_, m)) => *m = m.saturating_add(n),
            None => self.counters.0.push((k, n)),
        }
    }

    /// Remove up to `n` counters of kind `k` from it.
    pub fn sub_counter(&mut self, k: cards::MinionCounter, n: u8) {
        if let Some((_, m)) = self.counters.0.iter_mut().find(|(c, _)| *c == k) {
            *m = m.saturating_sub(n);
        }
        self.counters.0.retain(|&(_, m)| m > 0);
    }

    /// The vampire's crypt card; `None` for an ally (no clan, sect,
    /// Disciplines, capacity or title).
    pub fn vampire(&self) -> Option<&'static CryptCard> {
        match self.kind {
            MinionKind::Vampire(c) => Some(&CRYPT[c as usize]),
            MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Ally { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// The CRYPT index of a vampire, an imbued or a raised one (printed text
    /// lookup); `None` for a library ally, a created vampire or a card
    /// representing an ally (its text inert).
    pub fn crypt_card(&self) -> Option<u16> {
        match self.kind {
            MinionKind::Vampire(c) | MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(c),
            MinionKind::Ally { .. }
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// An ally: a library card's, a token, an imbued ("considered a mortal
    /// ally", rulebook "Appendix: Imbued Rules" 1), one raised as an ally, a
    /// minion card representing one or a vampire treated as a mortal ally
    /// (The Grandest Trick).
    pub fn is_ally(&self) -> bool {
        matches!(
            self.kind,
            MinionKind::Ally { .. }
                | MinionKind::Token { .. }
                | MinionKind::Imbued(_)
                | MinionKind::CryptAlly(_)
                | MinionKind::Represented { .. }
        ) || self.is_as_mortal_ally()
    }

    /// An imbued (rulebook "Appendix: Imbued Rules").
    pub fn is_imbued(&self) -> bool {
        matches!(self.kind, MinionKind::Imbued(_))
    }

    /// Its blood back to the bank as it leaves play: no loss (rules-qa
    /// 95.1).
    pub fn clear_blood(&mut self) {
        self.blood = 0;
    }

    /// Its blood (life) set to `b`, never less (a recovery, a capacity
    /// filled): no gain noted (`GameState::set_blood` notes one).
    pub fn raise_blood(&mut self, b: u8) {
        debug_assert!(
            b >= self.blood,
            "raise_blood lowering {} to {b}",
            self.blood
        );
        self.blood = b;
    }

    /// A vampire: from the crypt or created from a library card.
    pub fn is_vampire(&self) -> bool {
        !self.is_ally()
    }

    /// The ally's card in play; `None` for a vampire.
    pub fn ally_id(&self) -> Option<CardId> {
        match self.kind {
            MinionKind::Ally { id, .. } => Some(id),
            MinionKind::Vampire(_)
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. }
            | MinionKind::Created { .. }
            | MinionKind::Token { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// Printed name: the contest identity of a vampire or unique ally (a
    /// created vampire's is for display only, advanced rules 5.1.3).
    pub fn name(&self) -> &'static str {
        match self.kind {
            MinionKind::Vampire(c) | MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => {
                CRYPT[c as usize].name
            }
            MinionKind::Ally { card, .. }
            | MinionKind::Created { card, .. }
            | MinionKind::GreatBeast { card, .. }
            | MinionKind::Fury { card, .. } => LIBRARY[card as usize].name,
            // "Nameless": the name on its card is ignored (LSJ 20040623).
            MinionKind::Token { .. } => "",
            MinionKind::Represented {
                card, crypt, of, ..
            } => match (of.named, crypt) {
                (false, _) => "",
                (true, true) => CRYPT[card as usize].name,
                (true, false) => LIBRARY[card as usize].name,
            },
        }
    }

    /// A Blood Brother's circle: printed, or chosen (New Blood); `None`, a
    /// circle of one (LSJ 20020609).
    pub fn circle(&self) -> Option<&'static str> {
        match self.kind {
            MinionKind::Vampire(c) => CRYPT[c as usize].circle.or(self.chosen_circle),
            _ => None,
        }
    }

    /// The clan an effect made it, if any (Clan Impersonation, Derange,
    /// Revelation of the Sire): a printed title of another clan stays
    /// (Nergal's).
    pub fn overridden_clan(&self) -> Option<&'static str> {
        if self.is_ally() {
            return None;
        }
        self.clan_overrides
            .0
            .last()
            .map(|o| o.0)
            .or(self.deranged.map(|d| d.0))
            .or(self.clan_change)
    }

    /// A vampire's clan; `None` for an ally.
    pub fn clan(&self) -> Option<&'static str> {
        if let Some(&(clan, _)) = self.clan_overrides.0.last().filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        if let Some((clan, ..)) = self.deranged.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        // Theron's counters, under a card's clan (rules-qa Batch 127).
        if let Some(clan) = self.counter_clan.0.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        if let Some(clan) = self.clan_change.filter(|_| !self.is_ally()) {
            return Some(clan);
        }
        match self.kind {
            MinionKind::Vampire(c) => Some(CRYPT[c as usize].clan),
            MinionKind::Created { clan, .. } => clan,
            // Clanless; an imbued's creed is `GameState::creed`, a card's
            // clan requirement matched by it (`clan_or_creed`).
            MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Ally { .. }
            | MinionKind::Token { .. }
            | MinionKind::Represented { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// The path the vampire follows, its benefits aside (`GameState::follows`
    /// adds the sect): the one printed on it unless another replaced it.
    pub fn path(&self) -> Option<&'static str> {
        match self.kind {
            MinionKind::Vampire(c) => self.path_override.or(CRYPT[c as usize].path),
            _ if self.is_vampire() => self.path_override,
            _ => None,
        }
    }

    /// A vampire's actual sect, under any override (Derange, Writ of
    /// Acceptance): the one a sect change changes (LSJ 20100811, ANK
    /// 20190619; rules-qa 111.32); `None` for an ally.
    pub fn actual_sect(&self) -> Option<Sect> {
        if self.sect_override.is_some() && !self.is_ally() {
            return self.sect_override;
        }
        match self.kind {
            // Merged, a sect its [MERGED] text prints (ANK 20180524).
            MinionKind::Vampire(c) => self
                .merged
                .and(CRYPT[c as usize].merged_sect)
                .or(CRYPT[c as usize].sect),
            MinionKind::Created { sect, .. } => Some(sect),
            MinionKind::GreatBeast { .. } => Some(Sect::Independent),
            MinionKind::Ally { .. }
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Token { .. }
            | MinionKind::Represented { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// A vampire's own sect, before any global effect (`GameState::sect_of`
    /// reads the Falls): Derange's, else its actual sect; `None` for an
    /// ally.
    pub fn underlying_sect(&self) -> Option<Sect> {
        if let Some((_, sect, _)) = self.deranged.filter(|_| !self.is_ally()) {
            return Some(sect);
        }
        self.actual_sect()
    }

    /// A minion's printed Disciplines (lower case inferior, upper case
    /// superior): a crypt vampire's, a created vampire's born ones, an
    /// ally's printed flight (`Label::Flight`); none for other allies.
    pub fn printed_disciplines(&self) -> &'static [&'static str] {
        match self.kind {
            MinionKind::Created { born, .. } => born.disciplines,
            // An ally's printed flight (Herald of Topheth).
            MinionKind::Ally { card, .. }
                if LIBRARY[card as usize]
                    .labels
                    .contains(&crate::library::Label::Flight) =>
            {
                &["FLIGHT"]
            }
            // An imbued's virtues.
            MinionKind::Imbued(c) => CRYPT[c as usize].disciplines,
            _ => self.vampire().map_or(&[], |v| v.disciplines),
        }
    }

    /// A vampire's printed title. Merged: the advanced card's ([MERGED]
    /// first), else the base card's (rulebook "Advanced": precedence).
    pub fn printed_title(&self) -> Title {
        let printed = self.vampire().map_or(Title::None, |v| v.title);
        match (self.merged, self.vampire()) {
            (Some(base), Some(v)) => v.merged_title.unwrap_or(if printed == Title::None {
                CRYPT[base as usize].title
            } else {
                printed
            }),
            _ => printed,
        }
    }

    /// A vampire's capacity before cards in play (`GameState::capacity_of`);
    /// `None` for an ally (life uncapped, advanced rules 5.5.2).
    pub fn printed_capacity(&self) -> Option<u8> {
        if let Some((cap, _)) = self.copy_of {
            return Some(cap.saturating_sub(self.capacity_less).max(1));
        }
        let printed = match self.kind {
            MinionKind::Vampire(c) => Some(CRYPT[c as usize].capacity),
            MinionKind::Created { born, .. } => Some(born.capacity),
            MinionKind::GreatBeast { .. } | MinionKind::Fury { .. } => Some(9),
            MinionKind::Ally { .. }
            | MinionKind::Token { .. }
            | MinionKind::Imbued(_)
            | MinionKind::CryptAlly(_)
            | MinionKind::Represented { .. } => None,
        };
        // Only a reduction floors at 1 (Dual Form); a 0-capacity created
        // vampire stays 0 (The Becoming).
        printed.map(|c| {
            if self.capacity_less == 0 {
                c
            } else {
                c.saturating_sub(self.capacity_less).max(1)
            }
        })
    }

    /// In play and not contested.
    pub fn present(&self) -> bool {
        self.in_play && !self.contested && !self.out_of_play
    }

    /// Ready: present, not in torpor nor incapacitated (locked or not).
    pub fn ready(&self) -> bool {
        self.present() && !self.in_torpor && !self.incapacitated
    }
}

/// A library card in play (a master on a vampire, a location, …).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct CardInPlay {
    pub card: u16,
    /// On this slot of this seat's uncontrolled region (an index, kept as
    /// slots before it leave: `GameState::take_slot`), its host once the
    /// vampire enters play (Cadet; Brainwash, on the prey's). Two copies of
    /// one vampire are two slots.
    pub on_slot: Option<(SeatId, u8)>,
    /// Its copy (`copies`): the card that entered play.
    pub copy: Untracked<CopyId>,
    /// The Methuselah who played it: where it goes when it leaves play.
    pub owner: SeatId,
    /// The Methuselah controlling it — its player until a control change
    /// (The Coven); for a minion card on a minion see `card_controller`.
    pub controller: SeatId,
    /// Stolen while attached to another's minion (Shepherd's Innocence;
    /// owner, rules-qa 131.3): 1 overrides host-derived control.
    pub controller_override: Sparse,
    /// Minion the card is on, if any.
    pub host: Option<MinionId>,
    /// An ally: the minion this card is (not a card on that minion — its
    /// controller is the minion's).
    pub body: Option<MinionId>,
    /// The mode (version) it entered play with (the level used to employ or
    /// recruit it decides, RTR 19941109).
    pub mode: u8,
    /// The minion that played it, when its text names it ("this acting
    /// vampire", Slaughtering the Herd [DOM]).
    pub by: Option<MinionId>,
    pub in_play: bool,
    /// Contested: out of play, its layers suspended (rulebook "Contested
    /// Cards"; spec §1.13.3).
    pub contested: bool,
    /// Out of play with the minion it is on (Descent into Darkness, a
    /// contest: `Engine::cards_out_with`).
    pub out_of_play: bool,
    pub locked: bool,
    /// "Does not unlock as normal on your next unlock phase" (House of
    /// Sorrow): 1 until its controller's next unlock phase clears it.
    pub skip_unlock: Sparse,
    pub counters: u8,
    /// Library cards stored on it, top last (Black Market Cache, Shilmulo
    /// Tarot): burned with the card (LSJ 20021128).
    pub stored: Pile,
    /// The lasting effect of a card in the ash heap (Touch of Oblivion,
    /// Sculpt the Flesh [PRO]): burning it moves no card (owner, 2026-09-26:
    /// rules-qa 21.1).
    pub effect_only: bool,
    /// The Methuselahs its action was directed at (Spying Mission [OBF],
    /// Shadow Cast [OBL]); kept when one is ousted.
    pub against: crate::ids::SeatSet,
    /// The game turn it entered play ("during your next minion phase",
    /// Puppet Master [DOM]).
    pub entered: u32,
    /// `GameState::action_serial` as it entered play: "during any action
    /// after this one" (Under My Skin); or as a take from another minion
    /// equipped it (Journal of Hrorsh: no counter for its equip, LSJ
    /// 20100207-2).
    pub entered_action: u32,
    /// Removed from the game whenever it would burn: played from The
    /// Erciyes Fragments.
    pub removed_when_burned: bool,
    /// The owner of the card stored on it, if not its controller's (The
    /// Erciyes Fragments: the prey's card).
    pub stored_owner: Option<SeatId>,
    /// A vampire held on it, face up and out of play, with its owner (Raw
    /// Recruit).
    pub held_vampire: Option<(u16, Untracked<CopyId>, SeatId)>,
    /// A number the card wrote as it was played, fixed (Leadership
    /// Vacuum's X; an equipment's X: Living Wood Staff; advanced rules
    /// §2.5.3).
    pub fixed_x: u8,
    /// The Discipline it was played for (Sanguine Instruction:
    /// `Modifier::ChosenDisciplineLevel`).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub discipline: Option<crate::StaticStr>,
    /// The sect its host had and the sect it wrote (Field Training, The Red
    /// Question): the change ends with the card, unless another replaced
    /// it since (owner, 2026-10-28: rules-qa 104.3).
    pub sect_change: Option<(Option<crate::crypt::Sect>, crate::crypt::Sect)>,
    /// The vampires it chose, kept through their leaving play and coming
    /// back (advanced rules 6.4.3; The Rack, Toreador Grand Ball).
    pub chosen: Vec<MinionId>,
    /// The circle chosen for it (Achilles' Heel).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::opt_static_str"))]
    pub chosen_circle: Option<crate::StaticStr>,
    /// In the uncontrolled region with training counters (Web of Knives
    /// Recruit), out of play.
    pub training: bool,
    /// The turn its once-each-turn effect was spent (Harvest Rites), 0 if
    /// never.
    pub spent_turn: u32,
    /// Its own "do not replace until" waiting in this Methuselah's held
    /// replacements (Black Hand Ritual ends it).
    pub hold: Option<(SeatId, Release)>,
    /// The card in play it is on (Magazine on a gun): burned when that one
    /// leaves play, its host following that card's.
    pub on_card: Option<CardId>,
    /// The crypt card it chose in its player's uncontrolled region (Gather).
    pub chosen_crypt: Option<u16>,
    /// That card's copy, the slot told apart from another of the name (Tomb
    /// of Rameses III; `GameState::chosen_slot`).
    pub chosen_copy: Untracked<CopyId>,
    /// Pathos counters, apart from a retainer's life (Ambrosius, The
    /// Ferryman; Grasp the Ghostly; `Engine::wane_pathos`).
    pub pathos: Sparse,
    /// The Methuselah whose unlock phase burns them, if not the card's
    /// controller: Grasp the Ghostly's player (rules-qa 25.5, D11).
    pub pathos_seat: SparseOption<SeatId>,
    /// The library card named as it was played (Victim of Habit).
    pub named: SparseOption<u16>,
    /// Pool its controller burned by its effect (First Tradition: The
    /// Masquerade).
    pub tally: Sparse,
    /// Become a retainer of this subtype on another minion (Shell Break):
    /// a retainer and of that subtype for every card reading one.
    pub became: SparseOption<crate::library::Label>,
    /// The card in play this card chose as it resolved (Bauble's
    /// equipment).
    pub chosen_card: SparseOption<CardId>,
    /// Starting life a retainer gained above its version's (Tainted Spring
    /// [ANI], Muricia's Call [ani][spi]; rules-qa 74.12).
    pub extra_life: Sparse,
    /// The clan chosen as it entered play (Trophy: Clan Respect).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_static_str")
    )]
    pub chosen_clan: SparseOption<&'static str>,
    /// The clan its host had and the clan it wrote (Revelation of the
    /// Sire): the change ends with the card, unless another replaced it
    /// since (as `sect_change`, rules-qa 104.3).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_opt_str_str")
    )]
    pub clan_change: SparseOption<(Option<&'static str>, &'static str)>,
    /// The title it represents, computed as it entered play (Anarch
    /// Secession: baron of its vampire's city), over `cards::card_title`.
    pub title: SparseOption<Title>,
    /// Vandal counters, apart from its own (Dominique G2; LSJ 20011126: a
    /// counter's type is game state): burned at its cost
    /// (`Engine::settle_bound_burns`).
    pub vandal: Sparse,
    /// The card it contests as if the same card, whatever its uniqueness
    /// (Political Seizure; LSJ 20010613).
    pub contests_as: SparseOption<CardId>,
    /// The seat whose card took its last counter, its no-counters burn then
    /// that card's (Guardian Ghoul; LSJ 20001121).
    pub emptied_by: SparseOption<SeatId>,
}

impl CardInPlay {
    /// Test fixture: a card with no copy entering play (`entering`).
    #[cfg(feature = "fixtures")]
    pub fn new(card: u16, owner: SeatId, host: Option<MinionId>, mode: u8) -> Self {
        Self::entering(card, CopyId::NONE, owner, host, mode)
    }

    /// A library card (`copy`) entering play under `owner`'s control, on
    /// `host` if any, in the version of `mode`.
    pub fn entering(
        card: u16,
        copy: CopyId,
        owner: SeatId,
        host: Option<MinionId>,
        mode: u8,
    ) -> Self {
        CardInPlay {
            card,
            on_slot: None,
            copy: Untracked(copy),
            owner,
            controller: owner,
            controller_override: Sparse(0),
            host,
            body: None,
            mode,
            by: None,
            in_play: true,
            out_of_play: false,
            contested: false,
            locked: false,
            skip_unlock: Sparse(0),
            counters: 0,
            stored: Pile::new(),
            effect_only: false,
            against: Default::default(),
            entered: 0,
            entered_action: 0,
            removed_when_burned: false,
            stored_owner: None,
            held_vampire: None,
            fixed_x: 0,
            spent_turn: 0,
            hold: None,
            on_card: None,
            chosen_crypt: None,
            chosen_copy: Untracked(CopyId::NONE),
            pathos: Sparse(0),
            pathos_seat: SparseOption(None),
            discipline: None,
            sect_change: None,
            chosen: Vec::new(),
            chosen_circle: None,
            training: false,
            named: SparseOption(None),
            tally: Sparse(0),
            became: SparseOption(None),
            chosen_card: SparseOption(None),
            extra_life: Sparse(0),
            chosen_clan: SparseOption(None),
            clan_change: SparseOption(None),
            title: SparseOption(None),
            vandal: Sparse(0),
            contests_as: SparseOption(None),
            emptied_by: SparseOption(None),
        }
    }

    /// The title it represents: its own computed one (Anarch Secession),
    /// else its card's.
    pub fn represented_title(&self) -> Option<Title> {
        self.title.0.or_else(|| cards::card_title(self.card))
    }

    /// In play and controlled: not contested.
    pub fn present(&self) -> bool {
        self.in_play && !self.contested && !self.out_of_play
    }

    /// The minion whose card text this is, for its `Actor::Host`
    /// abilities: the minion it is on, or the ally it is.
    pub fn bearer(&self) -> Option<MinionId> {
        self.host.or(self.body)
    }
}

#[cfg(feature = "snapshot")]
impl Default for CardInPlay {
    fn default() -> Self {
        CardInPlay::entering(0, CopyId::NONE, SeatId(0), None, 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
pub struct CardId(pub u32);

/// The virtual-hand source of a combat card played from the ash heap as if
/// from hand (Spiritual Guidance): no card in play.
pub const ASH_PLAY: CardId = CardId(u32::MAX);

/// The virtual-hand source of a conviction played from the ash heap in its
/// player's unlock phase (rulebook "Appendix: Imbued Rules" 2): not removed
/// when burned.
pub const ASH_UNLOCK: CardId = CardId(u32::MAX - 1);

/// The virtual-hand source of an action card played from the ash heap as
/// if from hand, as the next action (Hay Ride: `Seat::next_from_ash`).
pub const ASH_NEXT_ACTION: CardId = CardId(u32::MAX - 18);

/// The virtual-hand source of an aim card played from its player's
/// library as if from hand (Mikael Birkholm: `Side::library_aim`).
pub const LIBRARY_PLAY: CardId = CardId(u32::MAX - 19);

/// The virtual-hand source of a card a minion's text plays from its
/// player's ash heap (Karsh: Blood Hunt; `Stat::PlaysFromOwnAsh`).
pub const ASH_GRANTED: CardId = CardId(u32::MAX - 20);

/// The `Minion::considered` entry of Tegyrius's allegiance counters: no
/// card (`GameState::considered_sect` reads the counters).
pub const ALLEGIANCE: CardId = CardId(u32::MAX - 40);

/// A crypt card that is a vampire, not an imbued (rulebook "Appendix:
/// Imbued Rules", card rulings: a card naming a vampire seen).
pub fn vampire_card(c: u16) -> bool {
    !CRYPT[c as usize].imbued
}

/// The minion cards of a seat's ash heap, each once, `(card, crypt)`: its
/// vampire and imbued crypt cards, its ally cards (never a retainer nor a
/// created vampire's library card, LSJ 20020115).
pub fn ash_minions(s: &Seat) -> Vec<(u16, bool)> {
    let crypt = distinct(&s.ash_crypt, |_| true)
        .into_iter()
        .map(|c| (c, true));
    let allies = distinct(&s.ash, |c| {
        LIBRARY[c as usize]
            .types
            .contains(&crate::library::CardType::Ally)
    })
    .into_iter()
    .map(|c| (c, false));
    crypt.chain(allies).collect()
}

/// The virtual-hand source of a card played from `seat`'s ash heap by
/// another Methuselah (Vestgeir): no card in play.
pub fn ash_of(seat: SeatId) -> CardId {
    CardId(u32::MAX - 2 - u32::from(seat.0))
}

/// The seat whose ash heap `from` is, played from by another Methuselah
/// (`ash_of`).
pub fn others_ash(from: CardId) -> Option<SeatId> {
    let k = (u32::MAX - 2).checked_sub(from.0)?;
    (k < 16).then_some(SeatId(k as u8))
}

/// The virtual-hand source of a combat card played from `seat`'s ash heap
/// by the opposing minion's player, the card staying `seat`'s (Reality
/// Mirror): not removed when burned.
pub fn mirror_of(seat: SeatId) -> CardId {
    CardId(u32::MAX - 21 - u32::from(seat.0))
}

/// The seat whose ash heap `from` is, mirrored (`mirror_of`).
pub fn mirrored_ash(from: CardId) -> Option<SeatId> {
    let k = (u32::MAX - 21).checked_sub(from.0)?;
    (k < 16).then_some(SeatId(k as u8))
}

/// A virtual-hand source in an ash heap, no card in play.
pub fn from_ash(from: CardId) -> bool {
    from == ASH_PLAY
        || from == ASH_UNLOCK
        || from == ASH_NEXT_ACTION
        || from == ASH_GRANTED
        || others_ash(from).is_some()
        || mirrored_ash(from).is_some()
}

/// A combat card's source for a play from an ash heap at once (Spiritual
/// Guidance, Reality Mirror: `Engine::ash_play_due`).
pub fn ash_play_source(from: CardId) -> bool {
    from == ASH_PLAY || mirrored_ash(from).is_some()
}

/// The virtual-hand source of the cards stored on minion `m` (Hukros:
/// `Minion::stored`).
pub fn minion_store(m: MinionId) -> CardId {
    CardId(u32::MAX - 64 - m.0)
}

/// The minion whose stored cards `from` is (`minion_store`).
pub fn minion_store_of(from: CardId) -> Option<MinionId> {
    let k = (u32::MAX - 64).checked_sub(from.0)?;
    (k < 1 << 20).then_some(MinionId(k))
}

/// A virtual-hand source with no card in play: an ash heap, the library or
/// a minion's stored cards.
pub fn virtual_source(from: CardId) -> bool {
    from_ash(from) || from == LIBRARY_PLAY || minion_store_of(from).is_some()
}

impl CardId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// `UncontrolledSlot::card` of a created vampire moved there: it has no
/// crypt card (its identity is its arena entry, `banished`).
pub const CREATED: u16 = u16::MAX;

/// A card whose identity the viewer does not know (`GameState::legal_view`):
/// neither a LIBRARY nor a CRYPT index, nor `CREATED`.
pub const HIDDEN: u16 = u16::MAX - 1;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct UncontrolledSlot {
    pub card: u16,
    pub copy: Untracked<CopyId>,
    pub counters: u8,
    /// A banished vampire: the arena entry it left, its cards face down on
    /// it (rules-qa 5.7).
    pub banished: Option<Banished>,
}

/// A banished vampire's arena entry and the cards on it as it left.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Banished {
    pub minion: MinionId,
    pub cards: Vec<CardId>,
}

/// An out-of-turn master card played since the seat's last master phase
/// (rulebook "Out-of-turn"; rules-qa 3.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct OutOfTurn {
    pub trifle: bool,
}

/// When cards held back by a delayed replacement are replaced
/// (`Until::release`, Blood Weakens, The Meddling of Semsith).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Release {
    /// "Do not replace until your next unlock phase" (Old Friends).
    NextUnlockPhase,
    /// "Do not replace until your next discard phase" (Mirror Walk).
    NextDiscardPhase,
    /// Replaced at the end of the current action (Consign to Oblivion
    /// [OBL]).
    EndOfAction,
    /// "Do not replace until after combat" (Lam Into): as the combat ends.
    AfterCombat,
    /// Replaced at the end of the action or as the hand empties (Blood
    /// Weakens).
    Weakens,
    /// "Until a Methuselah is ousted" (Absimiliard's Army).
    MethuselahOusted,
    /// "Until a vampire commits diablerie" (Blood Weakens).
    Diablerie,
    /// "Until a titled vampire goes to torpor" (The New Inquisition).
    TitledToTorpor,
    /// "Until a vampire successfully hunts" (Restricted Vitae).
    SuccessfulHunt,
    /// "Until a vampire moves from torpor to the ready region" (Torpid
    /// Blood).
    LeavesTorpor,
    /// "Until a vampire becomes a liaison" (Rise of the Nephtali).
    Liaison,
    /// Discarded to Nightmares upon Nightmares: replaced as the
    /// Methuselah's master phase begins.
    MasterPhase,
    /// Not replaced during a minion phase (The Meddling of Semsith):
    /// replaced as it ends.
    MinionPhaseEnd,
    /// Played during its turn with a Hagar Stone unlocked: replaced as no
    /// such vampire is left unlocked, or as the turn ends.
    WhileUnlocked,
    /// Played in another card's as-played window (a wake, a cancel):
    /// replaced as the stack's last as-played window closes (rules-qa
    /// 110.1).
    AsPlayedWindow,
    /// "Until your prey is ousted" (The Rising): the predator's only.
    PreyOusted,
    /// "Until the discard phase of that turn", whoever's turn (Minor Curse
    /// [MAL]): every seat's, as the discard phase begins.
    TurnDiscardPhase,
    /// "Do not replace until after the current turn" (Sonar): every seat's,
    /// as the turn ends.
    EndOfTurn,
    /// "Do not replace until your influence phase" (Lupine Assault): as
    /// its player's influence phase begins.
    InfluencePhase,
}

impl Release {
    pub(crate) const COUNT: usize = Release::InfluencePhase as usize + 1;
    const ALL: [Release; Release::COUNT] = [
        Release::NextUnlockPhase,
        Release::NextDiscardPhase,
        Release::EndOfAction,
        Release::AfterCombat,
        Release::Weakens,
        Release::MethuselahOusted,
        Release::Diablerie,
        Release::TitledToTorpor,
        Release::SuccessfulHunt,
        Release::LeavesTorpor,
        Release::Liaison,
        Release::MasterPhase,
        Release::MinionPhaseEnd,
        Release::WhileUnlocked,
        Release::AsPlayedWindow,
        Release::PreyOusted,
        Release::TurnDiscardPhase,
        Release::EndOfTurn,
        Release::InfluencePhase,
    ];
}

/// Cards played but not replaced yet, by the moment their replacement is
/// drawn (spec §1.9.2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Held(
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::held_arr"))]
    [u8; Release::COUNT],
);

/// The counters' bytes in order, as a struct of `u8` fields hashed: the
/// fuzz goldens' state hashes.
impl std::hash::Hash for Held {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        for (i, &n) in self.0.iter().enumerate() {
            // A release added after the goldens hashes only while it holds.
            if i <= Release::AsPlayedWindow as usize || n > 0 {
                h.write_u8(n);
            }
        }
    }
}

/// A list hashed only when not empty (as `Sparse`:
/// `Seat::research_holds`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseVec<T>(pub Vec<T>);

impl<T> Default for SparseVec<T> {
    fn default() -> Self {
        SparseVec(Vec::new())
    }
}

impl<T: std::hash::Hash> std::hash::Hash for SparseVec<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if !self.0.is_empty() {
            self.0.hash(h);
        }
    }
}

/// A count hashed only when not 0: state added after the fuzz goldens
/// leaves their hashes alone while unused (`Seat::shattered`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Sparse(pub u8);

impl std::hash::Hash for Sparse {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if self.0 > 0 {
            h.write_u8(self.0);
        }
    }
}

/// A pile hashed only when not empty (as `Sparse`: `Minion::stored`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparsePile(pub Pile);

impl std::hash::Hash for SparsePile {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if !self.0.is_empty() {
            self.0.hash(h);
        }
    }
}

/// A value compared but never hashed: history the fuzz goldens predate,
/// which only a card's condition reads (`Minion::entered_turn`,
/// `Minion::was_contested`: Toy Chest Test).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Unhashed<T>(pub T);

impl<T> std::hash::Hash for Unhashed<T> {
    fn hash<H: std::hash::Hasher>(&self, _: &mut H) {}
}

/// An option hashed only when set (as `Sparse`: `Seat::next_from_ash`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct SparseOption<T>(pub Option<T>);

impl<T> Default for SparseOption<T> {
    fn default() -> Self {
        SparseOption(None)
    }
}

impl<T: std::hash::Hash> std::hash::Hash for SparseOption<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        if let Some(t) = &self.0 {
            t.hash(h);
        }
    }
}

impl std::ops::Index<Release> for Held {
    type Output = u8;
    fn index(&self, r: Release) -> &u8 {
        &self.0[r as usize]
    }
}

impl std::ops::IndexMut<Release> for Held {
    fn index_mut(&mut self, r: Release) -> &mut u8 {
        &mut self.0[r as usize]
    }
}

impl Held {
    /// The moment holding more than it did in `before`.
    pub fn rose_from(self, before: Held) -> Option<Release> {
        Release::ALL.into_iter().find(|&r| self[r] > before[r])
    }

    pub fn total(self) -> usize {
        self.0.iter().map(|&n| n as usize).sum()
    }
}

/// A seat's number that a timed modifier raises or lowers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum TimedStat {
    /// Hand size, over or under the rulebook's 7 (Dreams of the Sphinx,
    /// Fotini Katsikaris, Rage of Apedemak).
    HandSize,
    /// Stealth of every vampire's hunt actions (Sunset Strip, Hollywood:
    /// this Methuselah's locks of it).
    HuntStealth,
    /// Cards drawn besides each replacement, then discarded down to hand
    /// size (Infernal Pursuit [CEL]).
    ExtraDraws,
    /// Stealth of every action of the seat's minions (Psychic Veil [OBF]).
    MinionActionStealth,
    /// Stealth of every action of the seat's vampires (Psychic Veil [obf]).
    VampireActionStealth,
}

/// What a minion in `GameState::unlock_marks` is marked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum UnlockMark {
    /// Attempting to bleed, it moves 1 blood to the vampire (Donatello
    /// Giovanni).
    BleedToll,
    /// The vampire's printed bonus to block it (Christopher Houghton).
    Blocks,
}

/// When a timed modifier ends (`Timed::expire`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
pub enum Expiry {
    /// The end of their turn (the end of their discard phase).
    EndOfTurn,
    /// As their next discard phase begins.
    DiscardPhase,
    /// Their next unlock phase.
    UnlockPhase,
    /// As their next master phase begins.
    MasterPhase,
    /// The end of the combat under way.
    Combat,
    /// The end of the combat round under way (Patagia's flight).
    Round,
    /// The end of the action under way, its combats included (Alvusia's
    /// strength).
    Action,
    /// The rest of the game.
    Never,
}

/// A seat's timed modifiers: the amount added to each stat until each
/// expiry.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub struct Timed(
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::timed_arr"))]
    [[i8; Expiry::Never as usize + 1]; TimedStat::VampireActionStealth as usize + 1],
);

/// The stats before `MinionActionStealth`: hashed as the table was, the
/// later ones only when set (the fuzz goldens' hashes kept).
const TIMED_HASHED: usize = TimedStat::ExtraDraws as usize + 1;

impl std::hash::Hash for Timed {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0[..TIMED_HASHED].hash(h);
        let later = &self.0[TIMED_HASHED..];
        if later.iter().flatten().any(|&n| n != 0) {
            later.hash(h);
        }
    }
}

impl Timed {
    pub fn add(&mut self, stat: TimedStat, until: Expiry, n: i8) {
        self.0[stat as usize][until as usize] += n;
    }

    /// What `stat` gets until `until`.
    pub fn of(&self, stat: TimedStat, until: Expiry) -> i8 {
        self.0[stat as usize][until as usize]
    }

    /// What `stat` gets, every expiry together.
    pub fn total(&self, stat: TimedStat) -> i32 {
        self.0[stat as usize].iter().map(|&n| n as i32).sum()
    }

    /// The modifiers lasting until `until` end.
    pub fn expire(&mut self, until: Expiry) {
        for row in &mut self.0 {
            row[until as usize] = 0;
        }
    }
}

/// The Sabbat paths (Black Chantry, "New Sabbat rules, terms and errata",
/// 2025-06-12), as the crypt names them.
pub const SABBAT_PATHS: [&str; 4] = [
    "Caine",
    "Cathari",
    "Death and the Soul",
    "Power and the Inner Voice",
];

/// A withdrawal from the game (rulebook "Withdrawing from the Game"):
/// announced in an unlock phase, broken by the Methuselah's pool or a
/// vampire's blood lost or spent, or one of their minions entering combat,
/// before their next unlock phase, which it ends with them out of the game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Withdrawal {
    #[default]
    None,
    Announced,
    Broken,
}

impl Withdrawal {
    /// A condition failed: a gain later does not repair it (ANK 20180813).
    pub fn r#break(&mut self) {
        if *self == Withdrawal::Announced {
            *self = Withdrawal::Broken;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct Seat {
    pub pool: i32,
    pub withdrawal: Withdrawal,
    /// Out of the game by a withdrawal (`ousted` too: out of the game).
    pub withdrew: bool,
    /// This turn began with an exhausted library and less than a full hand:
    /// a withdrawal may be announced (rulebook "Withdrawing from the Game").
    pub began_short: bool,
    /// The withdrawal under way was forced (Brinksmanship): failed, the
    /// Methuselah is ousted.
    pub withdrawal_forced: bool,
    pub ousted: bool,
    /// Victory points in half-point units (tournament rules 3.7: 0.5 VP for
    /// surviving at the time limit).
    pub half_vps: u32,
    pub has_edge: bool,
    /// Web of Knives Recruits whose training counter burned this unlock
    /// phase ("no more than two … each unlock phase").
    pub training_burned: u8,
    /// Remaining crypt cards (CRYPT indices), top at the end.
    pub crypt: Pile,
    pub uncontrolled: Vec<UncontrolledSlot>,
    /// Library (LIBRARY indices), top at the end; hand; ash heap.
    pub library: Pile,
    pub hand: Pile,
    pub ash: Pile,
    /// Cards of this Methuselah removed from the game (Rotting Behemoth;
    /// public, spec §1.10).
    pub removed: Pile,
    /// Burned vampires (CRYPT indices): the ash heap's crypt cards.
    pub ash_crypt: Pile,
    /// The copies of `ash_crypt` burned from play while controlled, with
    /// the turn and their controller then (`Seat::burn_vampire`; Blessed
    /// Resilience, ANK 20210813; Ghost-Eater's "since your last turn", LSJ
    /// 20020429; Daemonic Possession's, LSJ 20081014).
    pub burned_from_play: Untracked<Vec<(CopyId, u32, SeatId)>>,
    /// The copies of `burned_from_play` an influence phase of this seat
    /// passed since they burned (Qufur am-Heru's "next" one spent).
    pub ash_return_spent: Untracked<Vec<CopyId>>,
    /// Hand cards drawn from the prey's library, face up, seen by all
    /// (Agaitas; `GameState::foreign` holds their owner).
    pub face_up: Untracked<Vec<CopyId>>,
    /// The cards played with `Requirement::NotPlayedByYouLastTurn`, with
    /// the turn (Hanging Fermata).
    pub played_at: SparseVec<(u16, u32)>,
    /// Its discards down may go to the library top (Pandora's Whisper
    /// [MYT]): set as it draws, the discards recorded in `top_discards`.
    pub discards_may_top: Sparse,
    /// The copies so discarded, offered by `Interrupt::AshToLibraryTop`.
    pub top_discards: SparseVec<CopyId>,
    /// No card of this name burns during this turn's influence phase
    /// (Hanging Fermata).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_opt_str_u32")
    )]
    pub spared_at_influence: SparseOption<(&'static str, u32)>,
    /// The copies of `ash`'s allies burned from play as themselves
    /// (`Seat::to_ash` clears; Pressing Flesh, LSJ 20100325-2).
    pub burned_allies: Untracked<Vec<CopyId>>,
    /// The copies of `ash`'s allies and retainers burned from play as
    /// themselves, with the turn and their controller then (`Seat::to_ash`
    /// clears; Compel the Spirit, RTR 19980928).
    pub burned_minion_cards: Untracked<Vec<(CopyId, u32, SeatId)>>,
    /// The research area: library cards face down, seen by their owner
    /// (Development).
    pub research: Pile,
    /// A shattered counter: the pool this Methuselah burns each unlock
    /// phase, 0 with none (Shatter the Gate; LSJ 20100206-2: it outlasts
    /// its giver).
    pub shattered: Sparse,
    /// Link counters on this Methuselah, each naming the vampire that
    /// recruited the Hexaped giving it: +1 bleed and +1 stealth to that
    /// vampire bleeding them, each (Hexaped; outlasts its giver, D33).
    pub links: SparseVec<MinionId>,
    /// Hay Ride: the minion that may play this action card from the ash
    /// heap as if from hand, as this Methuselah's next action (LSJ
    /// 20081126); cleared as they declare one.
    pub next_from_ash: SparseOption<(MinionId, u16)>,
    /// Vampires removed from the game (CRYPT indices).
    pub removed_crypt: Pile,
    /// Master phase actions left in the current master phase (Anson's
    /// second one aside: `GameState::mpa_left`).
    pub mpa: u8,
    /// Anson's second master phase action was spent this master phase.
    pub second_mpa_spent: bool,
    /// "+n … until …": hand size, hunt stealth, extra draws.
    pub timed: Timed,
    /// Spiritual Guidance resolved: their next decision may play a combat
    /// card from the ash heap (`ASH_PLAY` in the virtual hand).
    pub ash_combat_play: bool,
    /// Reality Mirror resolved: their next decision may play a combat card
    /// from this Methuselah's ash heap (`mirror_of` in the virtual hand).
    pub mirror_play: SparseOption<SeatId>,
    /// Transfers added at the start of their next influence phase (The
    /// Capuchin burned).
    pub transfers_next: u8,
    /// Plays with an open hand for the combat under way (Aura Reading
    /// [aus], played by the opposing minion).
    pub combat_open_hand: bool,
    /// One additional master phase action from trifles per master phase.
    pub trifle_used: bool,
    /// Día de los Muertos this turn: the first referendum a Sabbat vampire
    /// of theirs calls passes automatically.
    pub auto_pass_pending: bool,
    /// Cryptic Rider: the next referendum a vampire of theirs calls this
    /// turn passes automatically.
    pub auto_pass_next: bool,
    /// Malkavian Rider Clause: the next referendum a vampire of theirs calls
    /// passes automatically, whenever it comes.
    pub auto_pass_lasting: bool,
    /// A Sabbat vampire of theirs called a referendum this turn.
    pub sabbat_referendum_called: bool,
    /// A burn-option card discarded this unlock phase (rulebook, advanced:
    /// one each unlock phase).
    pub burn_option_used: bool,
    /// Out-of-turn master card played since the last master phase.
    pub out_of_turn: Option<OutOfTurn>,
    /// Master phase actions added at the start of the next master phase
    /// (Wash canceling an out-of-turn master).
    pub mpa_next: u8,
    /// Veil the Legions [OBF]: the next actions of this Methuselah's
    /// minions this turn that get +1 stealth.
    pub veil_left: u8,
    /// One of its minions announced an action this turn, whatever became
    /// of it (NSA Trio).
    pub acted_this_turn: bool,
    /// Discard phase actions left in the current discard phase.
    pub dpa: u8,
    /// Of `dpa`, those granted by Powerbase: Los Angeles and not used yet.
    pub granted_dpa: u8,
    /// A master card was played in the current master phase (Nonu Dis).
    pub master_played: bool,
    pub turns_taken: u32,
    /// About to be ousted, waiting on a Life Boon (`Engine::ousting`).
    pub oust_pending: bool,
    /// The game turn of this Methuselah's current (or last) turn, and of
    /// the one before it: "since your last turn" (Carlton Van Wyk).
    pub this_turn: u32,
    pub previous_turn: u32,
    /// The half victory points received, by game turn (Lextalionis).
    pub vps_received: SparseVec<(u32, u32)>,
    /// The game turn of this Methuselah's last bleed action blocked or
    /// failed (Donatien).
    pub failed_bleed_turn: SparseOption<u32>,
    /// `GameState::entry_clock` as this Methuselah's last minion phase
    /// ended (Chameleon).
    pub minion_phase_end: u32,
    /// No transfers in this Methuselah's next influence phase (Leandro).
    pub no_transfers_next: bool,
    /// `GameState::entry_clock` as this Methuselah's last influence phase
    /// ended (Legendary Vampire).
    pub influence_end: u32,
    /// Cards played but not replaced yet, counted against the hand size
    /// (rulebook "Drawing Cards"; spec §6.8.1).
    pub held: Held,
    /// The extra draws waiting with `held` cards, by when they come due
    /// (PIB 20110718).
    pub held_draws: Vec<(Release, crate::draws::DrawSource, u32)>,
    /// The next card's number in `held_draws` and `Interrupt::MayDrawExtra`:
    /// the draws of one card go or stay together.
    pub draw_group: u32,
    /// Of `held`, the cards whose replacement may instead take the card
    /// back from the ash heap, with when they come due (Steely Tenacity;
    /// `Interrupt::RetakeFromAsh`).
    pub retakes: Vec<(Release, u16, crate::copies::CopyId)>,
    /// Of `retakes`, the minion that played a card retaken only while it
    /// is ready (Roll; `cards::Retake::IfMinionReady`).
    pub retake_by: SparseVec<(crate::copies::CopyId, crate::ids::MinionId)>,
    /// Of `held`, the replacements that may come from the research area
    /// instead, by when they come due (Development; rules-qa 73.1).
    pub research_holds: SparseVec<Release>,
    /// The hand cards an action card being resolved may take, those in hand
    /// before its replacement was drawn (Gift of Proteus, PIB 20150428),
    /// by copy: a copy drawn later is not one of them; one taken, one fewer.
    pub earmarked: Vec<crate::copies::CopyId>,
    /// "Do not replace as long as this card is in play" (The Uncoiling):
    /// replaced as it leaves play, even burned (LSJ 20080805).
    pub held_in_play: Vec<CardId>,
    /// The hand size last settled (`Engine::settle_hand_rises`), `None`
    /// before the first read: a memory of a live read, not hashed.
    pub settled_hand_size: crate::copies::Untracked<Option<usize>>,
    /// An event card was put in play this discard phase (rulebook: no more
    /// than one per phase).
    pub event_played: bool,
    /// It put a Gehenna card in play this discard phase (Afifa, The
    /// Herald).
    pub gehenna_put: bool,
    /// Burned a vampire of capacity 6 or more to Recalled to the Founder:
    /// ignores it until the end of the game.
    pub recalled_ignored: bool,
    /// Cards whose mandatory discard-phase effect resolved this phase (The
    /// Uncoiling); one played during the phase is due too (rules-qa 40.5,
    /// 57.5).
    pub discard_resolved: Vec<CardId>,
    /// The cards it discarded so far in its own discard phase, open for
    /// that phase only (Rachel Brandywine).
    pub phase_discards: Option<Vec<u16>>,
    /// Cards whose mandatory master-phase effect resolved this phase
    /// (Brujah Debate); one played during the phase is due too (rules-qa
    /// 33.1).
    pub master_resolved: Vec<CardId>,
    /// Vampires whose printed master-phase effect resolved this phase (Rico
    /// Loco).
    pub master_resolved_minions: SparseVec<MinionId>,
    /// Political actions the seat's minions cannot perform again this
    /// turn (Delaying Tactics; LSJ 20020201).
    pub forbidden_political: Vec<ActionId>,
    /// Lost pool since the engine last settled it (Conniver;
    /// `Engine::settle_pool_losses`).
    pub lost_pool: bool,
}

/// The draws of the first `n` cards of `due`.
pub fn keep_cards(due: &mut Vec<(crate::draws::DrawSource, u32)>, n: usize) {
    let mut cards = Vec::new();
    due.retain(|&(_, g)| {
        if !cards.contains(&g) {
            cards.push(g);
        }
        cards.iter().position(|&c| c == g).is_some_and(|i| i < n)
    });
}

/// The distinct cards of `pile` whose copy is `marked`, those `keep` takes.
fn marked_cards(pile: &Pile, marked: &[CopyId], keep: impl Fn(u16) -> bool) -> Vec<u16> {
    let mut out: Vec<u16> = pile
        .pairs()
        .filter(|&(c, copy)| marked.contains(&copy) && keep(c))
        .map(|(c, _)| c)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

impl Seat {
    /// A card whose replacement may take it back from the ash heap at
    /// `at`, played by `by` (`Seat::retakes`, `Seat::retake_by`).
    pub(crate) fn push_retake(
        &mut self,
        at: Release,
        card: u16,
        copy: crate::copies::CopyId,
        retake: crate::cards::Retake,
        by: Option<crate::ids::MinionId>,
    ) {
        self.retakes.push((at, card, copy));
        if let (crate::cards::Retake::IfMinionReady, Some(m)) = (retake, by) {
            self.retake_by.0.retain(|&(c, _)| c != copy);
            self.retake_by.0.push((copy, m));
        }
    }

    /// A vampire card to the ash heap: `from_play`, the turn it burned from
    /// play while controlled and its controller then (ANK 20210813: not
    /// uncontrolled, not contested).
    pub fn burn_vampire(&mut self, card: u16, copy: CopyId, from_play: Option<(u32, SeatId)>) {
        self.ash_crypt.put(card, copy);
        self.unmark_burned(copy);
        if let Some((turn, controller)) = from_play {
            self.burned_from_play.0.push((copy, turn, controller));
        }
    }

    /// The copies of `burned` burned after turn `since`, by a controller
    /// `by` accepts.
    pub fn burned_since(
        burned: &[(CopyId, u32, SeatId)],
        since: u32,
        by: impl Fn(SeatId) -> bool,
    ) -> Vec<CopyId> {
        burned
            .iter()
            .filter(|&&(_, t, c)| t > since && by(c))
            .map(|&(c, _, _)| c)
            .collect()
    }

    /// `copy` no longer a vampire burned from play (it left the ash heap).
    pub fn unmark_burned(&mut self, copy: CopyId) {
        self.burned_from_play.0.retain(|&(c, _, _)| c != copy);
        self.ash_return_spent.0.retain(|&c| c != copy);
    }

    /// Whether `copy` in the ash heap was burned from play.
    pub fn was_burned_from_play(&self, copy: CopyId) -> bool {
        self.burned_from_play.0.iter().any(|&(c, _, _)| c == copy)
    }

    /// The copies in `ash_crypt` burned from play.
    fn burned_copies(&self) -> Vec<CopyId> {
        self.burned_from_play.0.iter().map(|&(c, _, _)| c).collect()
    }

    /// A library card to the ash heap, no longer a minion card burned from
    /// play (a burn marks it after: `burned_allies`, `burned_minion_cards`).
    pub fn to_ash(&mut self, card: u16, copy: CopyId) {
        self.ash.put(card, copy);
        self.burned_allies.0.retain(|&c| c != copy);
        self.burned_minion_cards.0.retain(|&(c, _, _)| c != copy);
    }

    /// `to_ash` for each card, in order.
    pub fn to_ash_all(&mut self, cards: impl IntoIterator<Item = (u16, CopyId)>) {
        for (card, copy) in cards {
            self.to_ash(card, copy);
        }
    }

    /// The extra draws due at `at`, by card; those of the cards past `n`
    /// lapse.
    pub fn take_held_draws(
        &mut self,
        at: Release,
        n: usize,
    ) -> Vec<(crate::draws::DrawSource, u32)> {
        let mut due = Vec::new();
        self.held_draws.retain(|&(r, d, g)| {
            if r == at {
                due.push((d, g));
            }
            r != at
        });
        keep_cards(&mut due, n);
        due
    }

    /// Lose or spend `n` pool (a negative `n` gains), the one way pool goes
    /// down (`tests/lint.rs`): it breaks a withdrawal and flags
    /// `lost_pool` (Conniver).
    pub fn lose_pool(&mut self, n: i32) {
        self.pool -= n;
        if n > 0 {
            self.lost_pool = true;
            self.withdrawal.r#break();
        }
    }

    /// Pool set to `v`: a decrease is a loss (`lose_pool`).
    pub fn set_pool(&mut self, v: i32) {
        self.lose_pool(self.pool - v);
    }
}

/// Vampires put in play by Chain of Command: they must bleed; once one
/// bleeds successfully, or all that can have bled, they all go to the
/// bottom of their crypt — one burned meanwhile stays in the ash heap (LSJ
/// 20040616).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "snapshot",
    derive(Default, serde::Serialize, serde::Deserialize)
)]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct Command {
    pub seat: SeatId,
    pub members: Vec<MinionId>,
    /// One bled successfully.
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default, bound(deserialize = "")))]
pub struct GameState {
    /// Bleed bonuses for the rest of the turn to every vampire of a clan,
    /// one arriving later too (Annabelle Triabell G3; LSJ 20030811).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::vec_str_i8"))]
    pub clan_bleed_this_turn: Vec<(crate::StaticStr, i8)>,
    /// Bleed bonuses for the rest of the turn, or until a bleed action is
    /// blocked, to every minion of a seat, one arriving later too (Dream
    /// World [PRE]).
    pub seat_bleed_this_turn: SparseVec<(SeatId, i8)>,
    /// Seats whose minions cannot bleed until the end of the turn
    /// (Enticement).
    pub no_bleed_this_turn: SparseVec<SeatId>,
    /// Each seat's half victory points as the current action was declared
    /// (Edge of the World's "gained a victory point during this action").
    pub action_vps: Vec<u32>,
    /// The game's end bonuses paid (Gambit Accepted), once.
    pub end_bonus_paid: bool,
    /// Dual Form pairs leaving the ready region now: their partners burn,
    /// not they again (LSJ 20050117). A recursion guard, empty between
    /// decisions.
    pub linked_leaving: Vec<MinionId>,
    pub seats: Vec<Seat>,
    /// The next copy number (`copies`): the dealt cards took the first.
    pub copy_counter: Untracked<CopyCounter>,
    /// The stats the crypt texts in play so far may print, widened as each
    /// enters (`add_minion`, a crypt ally; `cards::widen`): `printers` skips
    /// the others without a scan. `None` (a bare fixture) gates nothing.
    // Recomputed from live minions in `Engine::from_snapshot`: raw `Stat`
    // bit positions shift across engine versions (`docs/hazards.md`).
    #[cfg_attr(feature = "snapshot", serde(skip))]
    pub printable: Untracked<Option<cards::StatSet>>,
    /// Arena: minions are never removed, only marked out of play.
    pub minions: Vec<Minion>,
    /// Arena of library cards in play.
    pub cards: Vec<CardInPlay>,
    /// Abilities (card in play, ability index) used this phase ("during
    /// X": once per phase per copy, rules-qa 6.6); cleared at each phase.
    pub phase_uses: Vec<(AbilitySource, u8)>,
    /// Phase uses keyed by target minion (`Limit::PerPhaseEachTarget`:
    /// Children of Osiris).
    pub phase_uses_on: SparseVec<(AbilitySource, MinionId)>,
    /// Abilities used this turn ("once each turn", `Limit::PerTurn`);
    /// cleared as each Methuselah's turn begins.
    pub turn_uses: Vec<(AbilitySource, u8)>,
    /// Abilities used this game ("once each game", `Limit::PerGame`).
    pub game_uses: Vec<(AbilitySource, u8)>,
    /// Actions declared in the game so far: the current one's number.
    pub action_serial: u32,
    /// Library cards taken from another's ash heap (The Erciyes Fragments):
    /// zones do not track owners, so the fuzz conservation check reads it.
    pub taken_across: u32,
    /// A superior Veil the Legions was played this turn, by anyone ("only
    /// one … at superior each turn"; owner, 2026-09-26: rules-qa 23.6).
    pub veil_superior: bool,
    /// Actions announced in the current minion phase (Channel 10); one
    /// canceled as its card was played never was (LSJ 20100505).
    pub phase_actions: u8,
    /// The active Methuselah's minion phase is under way, whatever the flow
    /// handles meanwhile (The Meddling of Semsith).
    pub in_minion_phase: bool,
    /// The active Methuselah's influence phase is under way, whatever the
    /// flow handles meanwhile (Hermana Hambrienta's and Sonja Blue's entry
    /// "in your influence phase").
    pub in_influence_phase: Unhashed<bool>,
    /// The active Methuselah's master phase is under way, whatever the flow
    /// (Matthew: a cost is announced while a choice applies, the flow out):
    /// 1 while it is.
    pub in_master_phase: Sparse,
    /// The active Methuselah gained pool in this master phase: 1 until the
    /// engine settles it, then 2 (The Realm of the Black Sun;
    /// `Engine::settle_master_pool_gain`).
    pub master_pool_gain: Unhashed<u8>,
    /// The end of the active Methuselah's influence phase offered its
    /// moves (Tomb of Rameses III; `Engine::offer_influence_end_moves`).
    pub influence_end_asked: Unhashed<bool>,
    /// Ticks with each minion entering play and each minion phase ending,
    /// ordering the two (Chameleon).
    pub entry_clock: u32,
    /// A non-mandatory action was performed this turn (Khabar: Glory).
    pub optional_action: bool,
    /// Cards played this game that "can be played only once in a game"
    /// (Week of Nightmares), by LIBRARY index.
    pub once_played: Vec<u16>,
    /// The Methuselahs whose ready titled vampire left the ready region,
    /// with its votes then (Leadership Vacuum's play and X), this turn.
    pub titled_left: Vec<(SeatId, u8)>,
    /// Cards each Methuselah played that one can play only once in a game
    /// (Retribution).
    pub once_played_by: Vec<(SeatId, u16)>,
    /// Clans whose blood cursed vampires may commit diablerie for the rest
    /// of the game (Tajdid; D33).
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_static_str")
    )]
    pub curse_lifted: SparseVec<crate::StaticStr>,
    /// Cards played this turn that "can be played only once each turn"
    /// (Ashur Tablets), by LIBRARY index; cleared as each turn begins.
    pub turn_played: Vec<u16>,
    /// The cards that cannot be played again this turn (Dark Influences:
    /// "That card cannot be played again this turn"), by LIBRARY index.
    pub barred_this_turn: Vec<u16>,
    /// A minion's card it cannot play again this turn (Determine: "that
    /// monster cannot play the same action card again this turn").
    pub barred_for_minion: Vec<(MinionId, u16)>,
    /// Cards each minion played this turn under `Limit::PerTurn` (Forced
    /// March).
    pub turn_plays: Vec<(MinionId, u16)>,
    /// The minions whose action succeeded or fizzled this turn (Mustajib).
    pub turn_successes: Vec<MinionId>,
    /// The active Methuselah's unlock phase is under way (its convictions
    /// played from the ash heap, `Engine::virtual_hand`).
    pub unlock_phase: bool,
    /// Gestalt [SAN]: (the reacting vampire, a chosen Blood Brother whose
    /// Disciplines it plays cards with), until the action ends.
    pub lent_disciplines: Vec<(MinionId, MinionId)>,
    /// "+X capacity during this action" (Coagulated Entity): the acting
    /// vampire's, until the action ends.
    pub action_capacity: Option<(MinionId, u8)>,
    /// The blood gains since the last look (`GameState::set_blood`,
    /// `Engine::note_blood_gains`).
    pub gains_pending: Vec<(MinionId, u8)>,
    /// Blood gains still usable (Slake the Thirst), with the window of the
    /// first real decision after each: kept while decisions stay in it.
    pub blood_gains: Vec<(MinionId, u8, Option<crate::decision::WindowLabel>)>,
    /// Blood taken since the last look: (the vampire gaining it, the one it
    /// was stolen from or lost it to its Taste of Vitae).
    pub taken_pending: SparseVec<(MinionId, MinionId)>,
    /// The minions equipped from hand outside an action this phase, with
    /// the card (Pier 13, Angel of Berlin: Synner-G, Vulture; PIB
    /// 20150105-2).
    pub equipped_off_action: SparseVec<(MinionId, u16)>,
    /// Those takings still usable, kept as `blood_gains` are (The Oath).
    pub blood_taken: SparseVec<(MinionId, MinionId, Option<crate::decision::WindowLabel>)>,
    /// Continuous effects (DESIGN §4.5 scope layers).
    #[cfg_attr(feature = "snapshot", serde(with = "crate::snapshot::layers"))]
    pub layers: Vec<Layer>,
    pub active: SeatId,
    /// Game turn counter, 1-based once the first turn starts.
    pub turn: u32,
    /// The turn of the last combat between an acting vampire and the
    /// vampire that blocked it (NSA Trio: "the first … each turn").
    pub vampire_block_combat_turn: Option<u32>,
    /// The minions in the combat under way, if any (the acting side
    /// first): "while the employer is in combat" (Raptor [ANI]).
    pub combatants: Option<[MinionId; 2]>,
    /// The ally using a card stored on it, and that card, while the use is
    /// announced (Shadow Court Satyr: its grant outlasts the card leaving
    /// the store for the play).
    pub stored_use: SparseOption<(MinionId, u16)>,
    /// A control change waiting on its controller's answer
    /// (`crate::control`).
    pub control_change: Option<crate::control::ControlChange>,
    /// Control changes behind it (minion, taker, term), each asked in turn
    /// once the one before settles (rules-qa 111.5).
    pub control_queue: Vec<(MinionId, SeatId, crate::control::ControlTerm)>,
    /// A passed blood hunt's burn waiting on the other Methuselahs
    /// (`crate::control`).
    pub hunt_burn: Option<crate::control::HuntBurn>,
    /// Vampires whose torpor waits on the other Methuselahs (Minor Boon;
    /// `crate::control`).
    pub torpor_wait: SparseOption<crate::control::TorporWait>,
    /// The active Methuselah's cards unlocked as their turn began, among
    /// those a rider reads it of (Club Zombie;
    /// `Requirement::CardUnlockedAtTurnStart`).
    pub unlocked_at_turn_start: SparseVec<CardId>,
    /// The active Methuselah's vampires unlocked as their turn began, among
    /// those whose text reads it (Dr. Jest;
    /// `Requirement::HostUnlockedAtTurnStart`).
    pub vampires_unlocked_at_turn_start: SparseVec<MinionId>,
    /// The blocker of the combat under way its block began, recorded only
    /// while it bears a card reading it (Haven Affinity).
    pub block_combatant: SparseOption<MinionId>,
    /// Allies whose burn in combat waits on the Methuselahs (Left for
    /// Dead; `crate::control`).
    pub combat_burn_wait: SparseOption<crate::control::CombatBurnWait>,
    /// A vampire's burn waiting on its controller (Abandoning the Flesh;
    /// `crate::control`).
    pub burn_wait: SparseOption<crate::control::BurnWait>,
    /// Cards in play contesting nothing and contested by nothing (Horrid
    /// Reality's weapon).
    pub uncontesting: SparseVec<CardId>,
    /// Minions contesting nothing (Illusions of the Kindred's vampire,
    /// "considered different for all purposes", LSJ 20100213).
    pub illusions: SparseVec<MinionId>,
    /// (acting vampire, clan): no vampire of the clan may block it the rest
    /// of the turn (Clan Loyalty), cleared as the turn ends.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_minion_str")
    )]
    pub clan_block_bans: SparseVec<(MinionId, crate::StaticStr)>,
    /// (minion, clan): it cannot block a vampire of the clan the rest of
    /// the turn (Destructive Secrets), cleared as the turn ends.
    #[cfg_attr(
        feature = "snapshot",
        serde(with = "crate::snapshot::sparse_vec_minion_str")
    )]
    pub blocker_clan_bans: SparseVec<(MinionId, crate::StaticStr)>,
    /// Charming Lobby passed: the next referendum a vampire calls passes
    /// automatically, whenever it comes.
    pub auto_pass_any: Sparse,
    /// Chain of Command's vampires, per play (`Effect::CommandUncontrolled`).
    pub commands: Vec<Command>,
    /// Minions that must bleed their taker's prey before any other action of
    /// that Methuselah's, unless they must hunt (Spirit Marionette [OBE];
    /// LSJ 20011216-2): cleared as they act, change control or the turn
    /// ends.
    pub forced_bleeds: SparseVec<(MinionId, SeatId)>,
    /// A forced bleed that must be cardless, with its +bleed and +stealth on
    /// that bleed by that minion only (The Portrait; LSJ 20020221, LSJ
    /// 20030922): taken as the minion declares any action, or with
    /// `forced_bleeds`.
    pub cardless_bleeds: SparseVec<(MinionId, i8, u8)>,
    /// Combatants that cannot use equipment this combat (Drawing Out the
    /// Beast, a block's rider): the Disciplines their equipment gives are
    /// not theirs meanwhile (RTR 20010711).
    pub equipment_barred: Vec<MinionId>,
    /// Combatants whose retainers lose their text this combat (Olid Loa):
    /// cleared with the combat.
    pub retainers_silenced: SparseVec<MinionId>,
    /// Minions unlocked since the last settle, any way (Anima Gathering's
    /// "burn this card if this minion unlocks"): drained by
    /// `Engine::settle_bound_burns`.
    pub unlocked_now: SparseVec<MinionId>,
    /// Cards in play marked by a card for a turn: (the marking card, the
    /// marked one, the turn) (Zoning Board).
    pub marked_cards: SparseVec<(CardId, CardId, u32)>,
    /// Each card with a control toll and who controlled it when last seen,
    /// none while contested (`Engine::settle_control_tolls`).
    pub control_tolls: SparseVec<(CardId, Option<SeatId>)>,
    /// Vampires that hunted successfully while a vampire was ready and
    /// unlocked: (that vampire, the hunter, the turn) (The Ankou).
    pub hunt_marks: SparseVec<(MinionId, MinionId, u32)>,
    /// Hands looked at, (viewer, seat), until the current action ends
    /// (SchreckNET: "look at any Methuselah's hand").
    pub peeks: Vec<(SeatId, SeatId)>,
    /// Hands looked at, (viewer, seat), until the turn ends (Pulse of the
    /// Canaille: "for the remainder of this turn").
    pub turn_peeks: SparseVec<(SeatId, SeatId)>,
    /// This turn, while `.0` acts, `.1` cannot block or play reaction cards
    /// (Blind Spot).
    pub blind_spots: Vec<(MinionId, MinionId)>,
    /// Final Loosening [aus] played this action: the acting vampire and the
    /// reacting one.
    pub gain_split: Option<(MinionId, MinionId)>,
    /// The equipment an action card just put on (Anonymous Freight), read as
    /// the action ends.
    pub equipped_named: Option<(u16, u8)>,
    /// The capacity of the latest vampire diablerized, as it was (Blade Clot).
    pub victim_capacity: u8,
    /// The latest diablerist's capacity as its diablerie began, before its
    /// Discipline card (Subdued by the Blood; LSJ 20090415).
    pub diablerist_capacity: Unhashed<u8>,
    /// The blood on the latest vampire diablerized before it was taken
    /// (Ritual of the Bitter Rose; LSJ 20020411).
    pub victim_blood: Unhashed<u8>,
    /// The votes each vampire cast in the latest referendum, and the turn of
    /// it, the one before while one is being resolved (Tribunal Judgment).
    pub cast_votes: (u32, Vec<(MinionId, u8)>),
    pub cast_votes_before: (u32, Vec<(MinionId, u8)>),
    /// Seats that used a discard phase action, its replacement drawn once
    /// the phase's rotation is back (Count Jocalo's look).
    pub discard_actions_used: Vec<SeatId>,
    /// Minions a vampire's ability marked until its controller's next
    /// unlock phase: (what for, the chosen minion, the vampire).
    pub unlock_marks: Vec<(UnlockMark, MinionId, MinionId)>,
    /// Red List minions marked this turn: (the marking Methuselah, the
    /// minion).
    pub red_list_marks: Vec<(SeatId, MinionId)>,
    /// Vampires chosen this turn by a vampire's ability: (the Methuselah
    /// using it, the chooser, the chosen) (Lucinde, Alastor G7).
    pub chosen_this_turn: Vec<(SeatId, MinionId, MinionId)>,
    /// The Methuselahs who burned corruption counters during the action
    /// under way, whoever's (Rise of the Fallen, rules-qa 77.28).
    pub corruption_burned: Vec<SeatId>,
    /// Cards in a hand not their owner's, by copy, with the owner (a card
    /// taken from a stolen Storage Annex): out of the hand, routed back to
    /// the owner (`settle_foreign_cards`; LSJ 20001031, PIB 20121220; owner,
    /// 2026-10-25: keyed by copy, rules-qa 96.2).
    pub foreign: Vec<(crate::copies::Untracked<CopyId>, SeatId)>,
    /// `foreign` cards drawn face up (Agaitas) that left the hand since:
    /// back in a hand, their owner's.
    pub left_face_up: Untracked<Vec<CopyId>>,
    /// Minions woken in an action card's as-played window, before its
    /// action is declared: woken for it once declared, dropped if it is not
    /// (LSJ 20021011, rules-qa 2.4, 96.4).
    pub pre_woken: Vec<MinionId>,
    /// The minion performing the action under way (Midget: "while Midget is
    /// acting").
    pub acting: Option<MinionId>,
    /// The rules the game is played under, set as it is dealt.
    pub format: Format,
    /// The pool the next oust pays its predator instead of 6, used up by
    /// it (Political Flux).
    pub next_oust_pool: SparseOption<u8>,
    /// Last Stand fired: the current turn ends once no action is under
    /// way, this Methuselah taking the next turn (`Engine::settle_turn_cut`).
    pub turn_cut: SparseOption<SeatId>,
    /// Turns go to the right (Reversal of Fortunes, toggled by each copy;
    /// the prey still to the left).
    pub turn_reversed: Sparse,
    /// A card copy that has no effect on a minion (Resilient Mind's burn as
    /// it was played: its effects on the minion skipped, strikes too).
    pub immune_to: SparseVec<(crate::copies::CopyId, MinionId)>,
    /// Blocked actions handed off to another minion (Massassi's Honor).
    pub handed_off: SparseVec<HandOff>,
    /// Retainers put in play for a while: (card, the Methuselah whose
    /// minion phases count, those left to end before it burns) (Summon
    /// Spirit Beast; `Engine::summoned_phase_end`).
    pub summoned: SparseVec<(CardId, SeatId, u8)>,
}

/// A blocked action another minion must attempt after it (Massassi's
/// Honor): the same kind, target, action card or granting ability; `begun`
/// once that minion declares it, the card burned as it ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "snapshot", serde(default))]
pub struct HandOff {
    pub card: CardId,
    pub minion: MinionId,
    pub kind: crate::decision::ActionKind,
    pub torpor_target: Option<MinionId>,
    pub target: crate::cards::Target,
    pub action_card: Option<u16>,
    pub ability: Option<(crate::cards::AbilitySource, u8)>,
    pub begun: bool,
}

#[cfg(feature = "snapshot")]
impl Default for HandOff {
    fn default() -> Self {
        HandOff {
            card: CardId(0),
            minion: MinionId(0),
            kind: ActionKind::Bleed,
            torpor_target: None,
            target: crate::cards::Target::None,
            action_card: None,
            ability: None,
            begun: false,
        }
    }
}

/// The rules a game is played under.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "snapshot", derive(serde::Serialize, serde::Deserialize))]
pub enum Format {
    /// The rulebook's, for 3 to 6 Methuselahs.
    #[default]
    Standard,
    /// VEKN's two-player variant ("Two-player variant for Vampire: The
    /// Eternal Struggle", vekn.net, 2025): a contested crypt card stays in
    /// play, its upkeep 1 pool in each unlock phase; two contested copies'
    /// title is not contested; 3 transfers in the first player's first
    /// influence phase, then 4.
    TwoPlayer,
}

impl GameState {
    /// The game win (tournament rules 3.7; rules-qa 6.9): 2+ VP and strictly
    /// more than every other, ousted or not; `None` on a draw.
    pub fn game_win(&self) -> Option<SeatId> {
        let best = self.seats.iter().map(|s| s.half_vps).max()?;
        if best < 4 {
            return None;
        }
        let mut leaders = self
            .seats
            .iter()
            .enumerate()
            .filter(|(_, s)| s.half_vps == best);
        let (i, _) = leaders.next()?;
        leaders.next().is_none().then_some(SeatId(i as u8))
    }

    pub fn living(&self) -> usize {
        self.seats.iter().filter(|s| !s.ousted).count()
    }

    /// Living seats clockwise starting at `from` (inclusive).
    pub fn clockwise_from(&self, from: SeatId) -> Vec<SeatId> {
        let n = self.seats.len();
        (0..n)
            .map(|k| SeatId(((from.index() + k) % n) as u8))
            .filter(|s| !self.seats[s.index()].ousted)
            .collect()
    }

    /// Next unousted seat clockwise. Returns `s` itself if it is the sole
    /// survivor.
    pub fn prey(&self, s: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + 1) % n;
        while self.seats[i].ousted && i != s.index() {
            i = (i + 1) % n;
        }
        SeatId(i as u8)
    }

    /// `s`'s prey with `seated` counted as in the game, ousted or not.
    pub fn prey_counting(&self, s: SeatId, seated: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + 1) % n;
        while self.seats[i].ousted && i != seated.index() && i != s.index() {
            i = (i + 1) % n;
        }
        SeatId(i as u8)
    }

    /// The Methuselah whose turn follows `s`'s: its prey, its predator
    /// once the turn order is reversed (Reversal of Fortunes).
    pub fn next_in_turn(&self, s: SeatId) -> SeatId {
        if self.turn_reversed.0 > 0 {
            self.predator(s)
        } else {
            self.prey(s)
        }
    }

    pub fn predator(&self, s: SeatId) -> SeatId {
        self.predator_keeping(s, s)
    }

    /// `s`'s predator, `keep` counted in the game though ousted.
    pub fn predator_keeping(&self, s: SeatId, keep: SeatId) -> SeatId {
        let n = self.seats.len();
        let mut i = (s.index() + n - 1) % n;
        while self.seats[i].ousted && i != s.index() && i != keep.index() {
            i = (i + n - 1) % n;
        }
        SeatId(i as u8)
    }

    /// Present (in play, uncontested) minions of a seat, arena order.
    pub fn minions_of(&self, s: SeatId) -> impl Iterator<Item = MinionId> + '_ {
        self.minions
            .iter()
            .enumerate()
            .filter(move |(_, m)| m.owner == s && m.present())
            .map(|(i, _)| MinionId(i as u32))
    }

    /// Ready and unlocked: eligible to act normally or to attempt a block.
    pub fn ready_unlocked(&self, s: SeatId) -> Vec<MinionId> {
        self.minions_of(s)
            .filter(|m| {
                let m = &self.minions[m.index()];
                !m.locked && !m.in_torpor && !m.incapacitated
            })
            .collect()
    }

    /// The conviction cards on imbued `m` (rulebook "Appendix: Imbued
    /// Rules" 2).
    pub fn convictions(&self, m: MinionId) -> Vec<CardId> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.present()
                    && c.host == Some(m)
                    && LIBRARY[c.card as usize]
                        .types
                        .contains(&CardType::Conviction)
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    /// A mortal: an imbued, an ally whose type line says so (rulebook
    /// "Appendix: Imbued Rules" 4), or a vampire treated as a mortal ally
    /// (The Grandest Trick).
    pub fn is_mortal(&self, m: MinionId) -> bool {
        if let Some(only) = self.only_subtype(m) {
            return only == Label::Mortal;
        }
        let v = &self.minions[m.index()];
        v.is_imbued()
            || v.is_as_mortal_ally()
            || v.kind
                .ally_card()
                .is_some_and(|c| LIBRARY[c as usize].labels.contains(&Label::Mortal))
    }

    /// An ally whose type line has one of `labels`, an imbued Mortal
    /// (rulebook "Appendix: Imbued Rules" 1).
    pub fn ally_of(&self, m: MinionId, labels: &[Label]) -> bool {
        let v = &self.minions[m.index()];
        if v.is_imbued() || v.is_as_mortal_ally() {
            return labels.contains(&Label::Mortal);
        }
        // Its subtypes as cards on it change them (Ghouled: "a ghoul and not
        // a mortal"; Pressing Flesh).
        (v.kind.ally_card().is_some() || matches!(v.kind, MinionKind::Represented { .. }))
            && labels.iter().any(|&l| self.has_subtype(m, l))
    }

    /// A monster: a vampire, or an ally neither mortal nor animal (rulebook
    /// "Appendix: Imbued Rules" 4).
    pub fn is_monster(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            || (!self.is_mortal(m)
                && !v
                    .kind
                    .ally_card()
                    .is_some_and(|c| LIBRARY[c as usize].labels.contains(&Label::Animal)))
    }

    /// An ally's cost: its card's pool or blood, an imbued's or a raised
    /// imbued's starting life (ANK 20220528); a represented crypt card's
    /// capacity (a crypt card's cost, rules-qa 71.9, 121.131), a
    /// represented library card's as an ally card's.
    pub fn ally_cost(&self, m: MinionId) -> u8 {
        use crate::library::Cost;
        let library = |card: u16| {
            let c = &crate::library::LIBRARY[card as usize];
            match (c.pool_cost, c.blood_cost) {
                // A card become an ally costs nothing (Set's Curse, LSJ
                // 20080804).
                _ if !c.types.contains(&crate::library::CardType::Ally) => 0,
                (Cost::Fixed(n), _) | (_, Cost::Fixed(n)) => n,
                _ => 0,
            }
        };
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c)
            | MinionKind::CryptAlly(c)
            | MinionKind::Represented {
                card: c,
                crypt: true,
                ..
            } => CRYPT[c as usize].capacity,
            MinionKind::Represented { card, .. } | MinionKind::Ally { card, .. } => library(card),
            _ => u8::MAX,
        }
    }

    /// An ally's type line, of the version that entered play (`None` for
    /// a vampire).
    pub fn ally_body(&self, m: MinionId) -> Option<Body> {
        match self.minions[m.index()].kind {
            MinionKind::Ally { body, .. }
            | MinionKind::Token { body, .. }
            | MinionKind::Represented { body, .. } => Some(body),
            // Its cost its starting life; 1 strength, 1 bleed (rulebook
            // "Appendix: Imbued Rules" 1).
            MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(Body {
                life: CRYPT[c as usize].capacity,
                strength: 1,
                bleed: 1,
            }),
            MinionKind::Vampire(_)
            | MinionKind::Created { .. }
            | MinionKind::GreatBeast { .. }
            | MinionKind::Fury { .. } => None,
        }
    }

    /// The Discipline each Discipline master card on `m` gives; nothing out
    /// of play (advanced rules 5.1.1).
    fn discipline_grants(&self, m: MinionId) -> impl Iterator<Item = &'static str> + '_ {
        // On an ally (Bima), no level (LSJ 19980303).
        let vampire = self.minions[m.index()].is_vampire();
        self.layers.iter().filter_map(move |l| {
            self.layer_discipline(l)
                .filter(|_| vampire && self.cards[l.source.index()].host == Some(m))
        })
    }

    /// The Discipline a layer of a Discipline master card gives, if active.
    fn layer_discipline(&self, l: &Layer) -> Option<&'static str> {
        match l.modifier {
            Modifier::DisciplineLevel(d) if self.layer_active(l) => Some(d),
            Modifier::ChosenDisciplineLevel if self.layer_active(l) => {
                self.cards[l.source.index()].discipline
            }
            _ => None,
        }
    }

    /// The Discipline card `id` in play gives its host, if it is a
    /// Discipline master card (Absorb the Mind [MYT]).
    pub fn card_discipline(&self, id: CardId) -> Option<&'static str> {
        self.layers
            .iter()
            .filter(|l| l.source == id)
            .find_map(|l| self.layer_discipline(l))
    }

    /// `m` is of one of these sects (an opposing Camarilla vampire: The
    /// Black Beast, Céleste Lamontagne).
    pub fn sect_in(&self, m: MinionId, sects: &[Sect]) -> bool {
        self.sect_of(m).is_some_and(|s| sects.contains(&s))
    }

    /// The damage cards in play add to `m`'s strikes with melee weapon
    /// `weapon` (Blessing of the Name's chosen, Blood Tempering on it).
    pub fn melee_damage_bonus(&self, m: MinionId, weapon: Option<CardId>) -> u8 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ChosenStat {
                    stat: Stat::MeleeDamage,
                    n,
                } if self.cards[l.source.index()].chosen.contains(&m) => n.max(0) as u8,
                Modifier::WeaponDamage(n)
                    if weapon.is_some() && self.cards[l.source.index()].on_card == weapon =>
                {
                    n
                }
                _ => 0,
            })
            .sum()
    }

    /// Prevention effect `e` of `source`'s ability, with what the cards on
    /// that equipment add (Blood Tempering).
    pub fn tempered_prevention(&self, source: AbilitySource, e: cards::Effect) -> cards::Effect {
        use cards::Effect as E;
        let AbilitySource::Card(id) = source else {
            return e;
        };
        let more: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::EquipmentPreventsMore(n)
                    if self.cards[l.source.index()].on_card == Some(id) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        match e {
            _ if more == 0 => e,
            E::Prevent(n) => E::Prevent(n + more),
            E::PreventNonGun(n) => E::PreventNonGun(n + more),
            E::PreventNonAggravated(n) => E::PreventNonAggravated(n + more),
            E::PreventAggravated(n) => E::PreventAggravated(n + more),
            E::PreventGunStrikeAllowance(n) => E::PreventGunStrikeAllowance(n + more),
            _ => e,
        }
    }

    /// The blood or life each press `m` uses costs it more (Decompose [THN]).
    pub fn press_tax(&self, m: MinionId) -> u8 {
        self.hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostPressCost(n) => n,
                _ => 0,
            })
            .sum()
    }

    /// `m` is sterile: printed, made so (Muricia), or by a card it bears
    /// (Barrenness, Thin-Blooded Seer).
    pub fn is_sterile(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .crypt_card()
            .is_some_and(|c| CRYPT[c as usize].sterile)
            || self.minions[m.index()].made_sterile.0 > 0
            || self.bears(m, Modifier::HostSterile)
    }

    /// A vampire's capacity, read live: printed, +1 per Discipline master
    /// card on it, at least 1 (advanced rules 5.1.1); `None` for an ally.
    pub fn capacity_of(&self, m: MinionId) -> Option<u8> {
        self.capacity_parts(m).map(|(cap, _)| cap)
    }

    /// `capacity_of`, and what its minimum of 1 added to it: what another's
    /// added capacity fills first (Orun's, ANK 20180719-1).
    fn capacity_parts(&self, m: MinionId) -> Option<(u8, u8)> {
        let printed = self.minions[m.index()].printed_capacity()?;
        let raised: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostCapacity(n) => n,
                Modifier::BearerCapacity { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum();
        // Jacob, The Glitch, Tariq, The Silent: their own text, while in
        // play (controlled); a loss as a card's (the minimum of 1).
        let own = if self.prints_capacity(m) {
            self.printed_mod(m, Stat::Capacity, PrintedCtx::default())
        } else {
            0
        };
        let lowered: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::HostCapacityDown(n) => n,
                _ => 0,
            })
            .sum::<u8>()
            + (-own).max(0) as u8;
        let own = own.max(0) as u8;
        // Seterpenre: his own text, while in play.
        let cards_add =
            !(cards::vampire_of(&self.minions[m.index()]).is_some_and(|d| {
                d.printed
                    .iter()
                    .any(|p| p.stat == Stat::DisciplineCardsAddNoCapacity)
            }) && self.printed_mod(m, Stat::DisciplineCardsAddNoCapacity, PrintedCtx::default())
                > 0);
        let grants = if cards_add {
            self.discipline_grants(m).count() as u8
        } else {
            0
        };
        let sum = printed + grants + raised + own;
        let lift = (lowered + 1).saturating_sub(sum);
        let cap = sum.saturating_sub(lowered).max(1)
            + self
                .action_capacity
                .filter(|&(v, _)| v == m)
                .map_or(0, |(_, n)| n);
        // Wormwood ceils the capacity as other effects changed it (LSJ
        // 20051205); not Karen's (a Gehenna event).
        let cap = match self.capacity_ceiling() {
            Some(x) if !self.gehenna_immune(m) => cap.min(x),
            _ => cap,
        };
        Some((cap, lift))
    }

    /// Whether `m`'s own text changes its capacity (Jacob, The Glitch).
    fn prints_capacity(&self, m: MinionId) -> bool {
        cards::vampire_of(&self.minions[m.index()])
            .is_some_and(|d| d.printed.iter().any(|p| p.stat == Stat::Capacity))
    }

    /// The capacity every vampire is ceiled to (Wormwood's counters, at
    /// least 1), if any.
    pub fn capacity_ceiling(&self) -> Option<u8> {
        self.in_play_layers()
            .filter(|l| l.modifier == Modifier::CapacityCapByCounters)
            .map(|l| self.cards[l.source.index()].counters.max(1))
            .min()
    }

    /// Torpid Blood's +1: on leaving torpor (`rescuer` none) and on rescuing
    /// an older vampire.
    pub fn torpid_surcharge(&self, rescuer: Option<MinionId>, target: MinionId) -> u8 {
        let Some(card) = self.global(Modifier::TorpidBlood) else {
            return 0;
        };
        // Not on Karen's own action, nor on her rescue of another (a
        // Gehenna event does not affect her); "older" as its player reads.
        match rescuer {
            None => u8::from(!self.gehenna_immune(target)),
            Some(r) => u8::from(
                self.younger_by(r, target, self.cards[card.index()].owner)
                    && !self.gehenna_immune(r),
            ),
        }
    }

    /// The blood `m`'s leave torpor action costs: 2, Torpid Blood's +1, its
    /// printed discount off (Zhara).
    pub fn leave_torpor_cost(&self, m: MinionId) -> u8 {
        let off = self.printed_mod(m, Stat::LeaveTorporDiscount, PrintedCtx::default());
        (2 + self.torpid_surcharge(None, m)).saturating_sub(off.max(0) as u8)
    }

    /// Any Methuselah's ready imbued in play (Blood Cult Awareness Network).
    pub fn ready_imbued_in_play(&self) -> bool {
        self.minions.iter().any(|v| v.ready() && v.is_imbued())
    }

    /// Blood Cult Awareness Network in play with a ready imbued: its card.
    pub fn vampire_making_taxed(&self) -> Option<CardId> {
        self.global(Modifier::VampireMakingTaxed)
            .filter(|_| self.ready_imbued_in_play())
    }

    /// Is a card in play giving this modifier (an event's global effect)?
    pub fn global(&self, modifier: Modifier) -> Option<CardId> {
        self.in_play_layers()
            .find(|l| l.modifier == modifier)
            .map(|l| l.source)
    }

    /// The card in play burning allies in combat with an acting vampire
    /// (FBI Special Affairs Division), with its damage and burn threshold.
    pub fn ally_burned_in_combat(&self) -> Option<(CardId, u8, u8)> {
        self.in_play_layers().find_map(|l| match l.modifier {
            Modifier::AllyBurnedInCombat { damage, burn_at } => Some((l.source, damage, burn_at)),
            _ => None,
        })
    }

    /// `m`'s level in Discipline `d` (lower case): its own, or a lender's
    /// for the action (Gestalt [SAN]).
    pub fn discipline_level(&self, m: MinionId, d: &str) -> u8 {
        let own = self.own_discipline_level(m, d);
        self.lent_disciplines
            .iter()
            .filter(|&&(b, _)| b == m)
            .map(|&(_, l)| self.own_discipline_level(l, d))
            .fold(own, u8::max)
    }

    /// `m`'s printed level in Discipline `d`, what a diablerie can take.
    pub fn printed_discipline_level(&self, m: MinionId, d: &str) -> u8 {
        self.own_printed_level(m, d)
    }

    /// `m`'s own level in Discipline `d` (lower case): 0 none, 1 inferior,
    /// 2 superior.
    fn own_discipline_level(&self, m: MinionId, d: &str) -> u8 {
        // The Grandest Trick: no Discipline while a mortal ally.
        if self.minions[m.index()].is_as_mortal_ally() {
            return 0;
        }
        // Treaty of Laibach: the clan's level of another Discipline, lower
        // too (LSJ 20080205); a vampire has one clan, so no loop.
        let mirrored = self.in_play_layers().find_map(|l| match l.modifier {
            Modifier::ClanDisciplineAs {
                clan,
                discipline,
                from,
            } if discipline.eq_ignore_ascii_case(d)
                && self.minions[m.index()].is_vampire()
                && self.clan_or_creed(m) == Some(clan) =>
            {
                Some(from)
            }
            _ => None,
        });
        if let Some(from) = mirrored {
            return self.own_discipline_level(m, from);
        }
        let copied = self.minions[m.index()].copy_of.map(|(_, levels)| {
            cards::DISCIPLINE_KEYS
                .iter()
                .position(|k| k.eq_ignore_ascii_case(d))
                .map_or(0, |i| levels[i])
        });
        let printed = copied.unwrap_or_else(|| self.own_printed_level(m, d));
        let gained = self.minions[m.index()]
            .gained_levels
            .iter()
            .filter(|g| g.eq_ignore_ascii_case(d))
            .count() as u8;
        let printed = (printed + gained).min(2);
        if printed == 2 {
            return 2;
        }
        self.granted_level(m, d, printed)
    }

    /// `m`'s printed level in Discipline `d`.
    fn own_printed_level(&self, m: MinionId, d: &str) -> u8 {
        self.minions[m.index()]
            .printed_disciplines()
            .iter()
            .find(|p| p.eq_ignore_ascii_case(d))
            .map_or(0, |p| {
                if p.chars().all(|c| c.is_ascii_uppercase()) {
                    2
                } else {
                    1
                }
            })
    }

    /// `m`'s level in Discipline `d` from its `printed` level and what
    /// grants it.
    fn granted_level(&self, m: MinionId, d: &str, printed: u8) -> u8 {
        let level = self.granted_level_without_upgrade(m, d, printed);
        // Codex of the Damned: any level read first, without itself; its
        // superior goes with the equipment under a bar (rules-qa 76.16).
        let barred = self.equipment_unusable(m);
        let upgraded =
            level == 1 && self.minions[m.index()].is_vampire() && self.layers.iter().any(|l| {
                matches!(l.modifier, Modifier::BearerSuperiorIfHas(g) if g.eq_ignore_ascii_case(d))
                    && self.layer_active(l)
                    && self.cards[l.source.index()].host == Some(m)
                    && (!barred
                        || LIBRARY[self.cards[l.source.index()].card as usize]
                            .labels
                            .contains(&crate::library::Label::Location))
            });
        if upgraded {
            2
        } else {
            level
        }
    }

    fn granted_level_without_upgrade(&self, m: MinionId, d: &str, printed: u8) -> u8 {
        // The Great Beast's three, superior.
        if self.minions[m.index()]
            .beast_disciplines
            .iter()
            .flatten()
            .any(|g| g.eq_ignore_ascii_case(d))
        {
            return 2;
        }
        if self.minions[m.index()].timed.iter().any(
            |&(l, ..)| matches!(l, crate::cards::Lasting::Superior(g) if g.eq_ignore_ascii_case(d)),
        ) {
            return 2;
        }
        let barred = self.equipment_unusable(m);
        // A locquipment in play is a location, no equipment bar reaching it
        // (advanced rules §1.3.1; rules-qa 94.4).
        let location = |l: &Layer| {
            LIBRARY[self.cards[l.source.index()].card as usize]
                .labels
                .contains(&crate::library::Label::Location)
        };
        // Khazar's Diary: every vampire of the clan, anyone's (D11).
        let clan = self.minions[m.index()].clan();
        if clan.is_some() && self.layers.iter().any(|l| {
            matches!(l.modifier, Modifier::ClanSuperiorAtCounters { clan: c, discipline, counters }
                    if discipline.eq_ignore_ascii_case(d)
                        && clan == Some(c)
                        && self.layer_active(l)
                        && self.cards[l.source.index()].counters >= counters)
        }) {
            return 2;
        }
        // The Sargon Fragment: superior, on a vampire.
        if self.minions[m.index()].is_vampire()
            && self.layers.iter().any(|l| {
                let g = match l.modifier {
                    Modifier::BearerSuperiorDiscipline(g) => Some(g),
                    // Trophy: Discipline: the one chosen as it entered play.
                    Modifier::BearerChosenSuperiorDiscipline => {
                        self.cards[l.source.index()].discipline
                    }
                    _ => None,
                };
                g.is_some_and(|g| g.eq_ignore_ascii_case(d))
                    && (!barred || location(l))
                    && self.layer_active(l)
                    && self.cards[l.source.index()].host == Some(m)
            })
        {
            return 2;
        }
        // Ian Forestal: a master: Discipline card on him (Spontaneous Power
        // too; not Blooding by the Code), read live.
        if self.printed_in_play(Stat::MasterDisciplineSuperior)
            && self.printed_mod(m, Stat::MasterDisciplineSuperior, PrintedCtx::default()) > 0
            && (0..self.cards.len()).any(|i| {
                let c = &self.cards[i];
                c.present()
                    && c.host == Some(m)
                    && self.card_in_play_matches(
                        CardId(i as u32),
                        cards::CardFilter::Labeled(CardType::Master, Label::Discipline),
                    )
                    && self
                        .card_discipline(CardId(i as u32))
                        .is_some_and(|g| g.eq_ignore_ascii_case(d))
            })
        {
            return 2;
        }
        let granted = self
            .discipline_grants(m)
            .filter(|g| g.eq_ignore_ascii_case(d))
            .count() as u8;
        // A card's level on its bearer ("this vampire gets +1 level": Ritual
        // Goblet, Field Training, Blood Buff): no capacity with it, and
        // nothing on an ally.
        let borne = self
            .layers
            .iter()
            .filter(|l| {
                let g = match l.modifier {
                    Modifier::BearerDisciplineLevel(g) => Some(g),
                    Modifier::BearerClanDisciplineLevel { clan, discipline } => self.cards
                        [l.source.index()]
                    .host
                    .filter(|&h| self.minions[h.index()].clan() == Some(clan))
                    .map(|_| discipline),
                    // Field Training: the Discipline chosen as played.
                    Modifier::BearerChosenDisciplineLevel => {
                        self.cards[l.source.index()].discipline
                    }
                    Modifier::BearerClanChosenDisciplineLevel(clan) => self.cards[l.source.index()]
                        .host
                        .filter(|&h| self.minions[h.index()].clan() == Some(clan))
                        .and(self.cards[l.source.index()].discipline),
                    _ => None,
                };
                g.is_some_and(|g| {
                    // Barred with the equipment only when its card is one
                    // (not Field Training's, Blood Buff's: rules-qa 105.2).
                    let equipment = || {
                        LIBRARY[self.cards[l.source.index()].card as usize]
                            .types
                            .contains(&CardType::Equipment)
                    };
                    !(barred && equipment())
                        && self.layer_active(l)
                        && g.eq_ignore_ascii_case(d)
                        && self.cards[l.source.index()].host == Some(m)
                        && self.minions[m.index()].is_vampire()
                })
            })
            .count() as u8;
        // Gwen Brand: superior while her founder counters hold, read live.
        let superior = cards::vampire_of(&self.minions[m.index()])
            .and_then(|v| v.superior_while)
            .is_some_and(|w| {
                w.disciplines.iter().any(|g| g.eq_ignore_ascii_case(d))
                    && w.requires
                        .iter()
                        .all(|&r| self.printed_holds(r, m, m, PrintedCtx::default()))
            });
        if superior {
            return 2;
        }
        let levels = cards::vampire_of(&self.minions[m.index()]).map_or(0, |v| {
            v.levels
                .iter()
                .filter(|g| g.eq_ignore_ascii_case(d))
                .count()
        }) as u8;
        // Seal of Veddartha: a level a counter, in order.
        let counted = self
            .layers
            .iter()
            .map(|l| match l.modifier {
                Modifier::BearerCounterLevels(order)
                    if !barred
                        && self.layer_active(l)
                        && self.cards[l.source.index()].host == Some(m)
                        && self.minions[m.index()].is_vampire() =>
                {
                    let n = self.cards[l.source.index()].counters as usize;
                    order
                        .iter()
                        .take(n)
                        .filter(|g| g.eq_ignore_ascii_case(d))
                        .count() as u8
                }
                _ => 0,
            })
            .sum::<u8>();
        // Vial of Elder Vitae: a vampire's, until its controller's unlock.
        let lasting = if self.minions[m.index()].is_vampire() {
            self.minions[m.index()]
                .timed
                .iter()
                .filter(|&&(l, ..)| {
                    matches!(l, crate::cards::Lasting::DisciplineLevel(g) if g.eq_ignore_ascii_case(d))
                })
                .count() as u8
        } else {
            0
        };
        let granted = granted + borne + levels + counted + lasting;
        (printed + granted).min(2)
    }

    /// Does `m` have Discipline `tag`? Lower case at any level, upper case
    /// superior only.
    pub fn has_discipline(&self, m: MinionId, tag: &str) -> bool {
        let level = self.discipline_level(m, tag);
        if tag.chars().all(|c| c.is_ascii_uppercase()) {
            level == 2
        } else {
            level >= 1
        }
    }

    /// The capacity and clan of `seat`'s uncontrolled vampire `i`; cards on
    /// a banished one give nothing (advanced rules 5.1.1).
    pub fn slot_vampire(&self, seat: SeatId, i: usize) -> (u8, &'static str) {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => {
                let v = &self.minions[b.minion.index()];
                // A 1-capacity vampire there (LSJ 20090625: The Becoming).
                (
                    v.printed_capacity().unwrap_or(1).max(1),
                    v.clan().unwrap_or(""),
                )
            }
            None => {
                let c = &CRYPT[slot.card as usize];
                (c.capacity, c.clan)
            }
        }
    }

    /// The printed sect of `seat`'s uncontrolled vampire `i`; none for an
    /// imbued.
    pub fn slot_sect(&self, seat: SeatId, i: usize) -> Option<Sect> {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => self.minions[b.minion.index()].underlying_sect(),
            None => CRYPT[slot.card as usize].sect,
        }
    }

    /// The printed title of `seat`'s uncontrolled vampire `i`.
    pub fn slot_title(&self, seat: SeatId, i: usize) -> Title {
        let slot = &self.seats[seat.index()].uncontrolled[i];
        match slot.banished {
            Some(ref b) => self.minions[b.minion.index()].printed_title(),
            None => CRYPT[slot.card as usize].title,
        }
    }

    /// Add `n` blood to `seat`'s uncontrolled vampire `i`, over capacity too
    /// (owner, 2026-09-26: rules-qa 28.3).
    pub fn add_uncontrolled_blood(&mut self, seat: SeatId, i: usize, n: u8) {
        let slot = &mut self.seats[seat.index()].uncontrolled[i];
        slot.counters = slot.counters.saturating_add(n);
    }

    /// The vampires in play, any Methuselah's, torpid ones too, of `clan`
    /// and younger than `than` as `by` reads it (Condemn the Sins of the
    /// Father).
    pub fn younger_of_clan(&self, clan: &str, than: MinionId, by: SeatId) -> Vec<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &self.minions[m.index()];
                v.present()
                    && v.is_vampire()
                    && v.clan() == Some(clan)
                    && self.younger_by(m, than, by)
            })
            .collect()
    }

    /// No frenzy card is played on `m`: a borne or printed immunity
    /// (Tranquility Shield); a combat's own is read on the combat. An
    /// equipment's is lost while `m` cannot use equipment (LSJ 20030607;
    /// rules-qa 76.16).
    pub fn frenzy_immune(&self, m: MinionId) -> bool {
        let barred = self.equipment_unusable(m);
        self.borne(m).any(|l| match l.modifier {
            Modifier::BearerFrenzyImmune { capacity_at_least } => {
                let lib = &LIBRARY[self.cards[l.source.index()].card as usize];
                let equipment = lib.types.contains(&CardType::Equipment)
                    && !lib.labels.contains(&crate::library::Label::Location);
                !(barred && equipment) && self.capacity_of(m).unwrap_or(0) >= capacity_at_least
            }
            _ => false,
        }) || self.printed_mod(m, Stat::FrenzyImmune, PrintedCtx::default()) > 0
    }

    /// `a` younger than `b`: both vampires, `a` of lower capacity.
    pub fn younger_than(&self, a: MinionId, b: MinionId) -> bool {
        matches!((self.capacity_of(a), self.capacity_of(b)), (Some(x), Some(y)) if x < y)
    }

    /// `m`'s capacity as a card of Methuselah `by` reads it: its
    /// `CapacityToOthers` layers count for another Methuselah's (Orun; LSJ
    /// 20051204, 20051110; ANK 20221208).
    pub fn capacity_by(&self, m: MinionId, by: SeatId) -> Option<u8> {
        let (cap, lift) = self.capacity_parts(m)?;
        if self.minions[m.index()].owner == by {
            return Some(cap);
        }
        let more: u8 = self
            .hosted(m)
            .map(|l| match l.modifier {
                Modifier::CapacityToOthers(n, sect) if self.sect_of(m) == Some(sect) => n,
                _ => 0,
            })
            .sum();
        // Added before the minimum of 1 (ANK 20180719-1), over Wormwood's
        // ceiling (LSJ 20051205).
        Some(cap + more - lift.min(more))
    }

    /// A vampire's capacity, an imbued's or an ally's cost as a card of
    /// `by` reads it (Exile, Scourge of Alecto: "capacity or cost").
    pub fn capacity_or_cost_by(&self, m: MinionId, by: SeatId) -> Option<u8> {
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c) | MinionKind::CryptAlly(c) => Some(CRYPT[c as usize].capacity),
            MinionKind::Ally { .. } | MinionKind::Represented { .. } => Some(self.ally_cost(m)),
            _ => self.capacity_by(m, by),
        }
    }

    /// Seat `s`'s cards in play whose own hold until `at` was replaced
    /// (`None`) or now waits until `to`.
    pub fn move_card_holds(&mut self, s: SeatId, at: Release, to: Option<Release>) {
        for c in self.cards.iter_mut().filter(|c| c.hold == Some((s, at))) {
            c.hold = to.map(|t| (s, t));
        }
    }

    /// `younger_than` as a card of Methuselah `by` reads it (`capacity_by`).
    pub fn younger_by(&self, a: MinionId, b: MinionId, by: SeatId) -> bool {
        matches!((self.capacity_by(a, by), self.capacity_by(b, by)), (Some(x), Some(y)) if x < y)
    }

    /// "Allies and younger vampires" (Stolen Police Cruiser, Perfect
    /// Paragon): an ally, or a vampire of capacity below `than`, as `by`
    /// reads it (Orun's).
    pub fn ally_or_younger(&self, m: MinionId, than: u8, by: SeatId) -> bool {
        self.capacity_by(m, by).is_none_or(|c| c < than)
    }

    /// "Cannot gain blood; any blood gained goes to the bank" (Punish),
    /// "cannot gain life": every gain lost, moved blood included, as
    /// `set_blood` refuses it.
    pub fn cannot_gain_blood(&self, m: MinionId) -> bool {
        self.minions[m.index()].no_life_gain
            || self.bears(m, Modifier::HostCannotGainBlood)
            || self.acting == Some(m)
                && self.layers.iter().any(|l| {
                    l.scope == Scope::Action && l.modifier == Modifier::ActingCannotGainBlood
                })
    }

    /// Blood `m` may hold of `blood` gained: capped at capacity, unlimited
    /// for an ally.
    pub fn cap_blood(&self, m: MinionId, blood: u8) -> u8 {
        match self.capacity_of(m) {
            Some(c) => blood.min(c),
            None => blood,
        }
    }

    /// Blood or life gained "not to exceed starting life" (Seraphina),
    /// never below what it already has.
    pub fn cap_starting(&self, m: MinionId, blood: u8) -> u8 {
        let v = &self.minions[m.index()];
        let start = match v.kind {
            MinionKind::Ally { body, .. } => body.life,
            _ => self.capacity_of(m).unwrap_or(0),
        };
        blood.min(start.max(v.blood))
    }

    /// Add `n` blood (life) to `m`, capped (`cap_blood`); the rest goes to
    /// the blood bank.
    pub fn gain_blood(&mut self, m: MinionId, n: u8) {
        let b = self.cap_blood(m, self.minions[m.index()].blood.saturating_add(n));
        self.set_blood(m, b);
    }

    /// Set `m`'s blood (life) to `b`, noting what it gained (Slake the
    /// Thirst's "after this Blood Brother gains blood") or lost.
    pub fn set_blood(&mut self, m: MinionId, b: u8) {
        let old = self.minions[m.index()].blood;
        if b < old {
            self.lose_blood(m, old - b);
            return;
        }
        if b > old && self.cannot_gain_blood(m) {
            return;
        }
        // Final Loosening [aus]: instead, each gains 1 (rules-qa 107.20).
        let split = self.gain_split.filter(|s| s.0 == m && b > old);
        let b = if split.is_some() { old + 1 } else { b };
        self.minions[m.index()].blood = b;
        if b > old {
            self.gains_pending.push((m, b - old));
        }
        if let Some((_, reacting)) = split {
            self.gain_split = None;
            if self.minions[reacting.index()].present() {
                self.gain_blood(reacting, 1);
            }
        }
    }

    /// `m` loses or spends `n` blood (an ally or an imbued life), the one way
    /// blood goes down (`tests/lint.rs`): a vampire's breaks its
    /// controller's withdrawal (an ally has life, not blood: advanced rules
    /// 5.5.1).
    pub fn lose_blood(&mut self, m: MinionId, n: u8) {
        let v = &mut self.minions[m.index()];
        v.blood -= n;
        v.blood_lost_action.0 = v.blood_lost_action.0.saturating_add(n);
        if n > 0 && v.is_vampire() {
            let owner = v.owner;
            self.seats[owner.index()].withdrawal.r#break();
        }
    }

    /// Burn up to `n` blood (life) from `m`.
    pub fn burn_blood(&mut self, m: MinionId, n: u8) {
        self.lose_blood(m, n.min(self.minions[m.index()].blood));
    }

    /// `m` burns up to `n` blood (an ally life); true when an ally in play
    /// is left with none, for the caller to burn (owner, rules-qa 73.5).
    #[must_use]
    pub fn burn_blood_or_life(&mut self, m: MinionId, n: u8) -> bool {
        self.burn_blood(m, n);
        let v = &self.minions[m.index()];
        v.is_ally() && v.blood == 0 && v.in_play
    }

    /// "Burn all torture counters when this card leaves play" (The Path of
    /// Lilith): none left once no such card is in play.
    pub fn release_torture(&mut self) {
        if !self.minions.iter().any(|m| m.torture > 0) {
            return;
        }
        let held = self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.riders
                        .iter()
                        .any(|r| r.hook == cards::Hook::OwnNonCamarillaSendsToTorpor)
                })
        });
        if !held {
            for m in &mut self.minions {
                m.torture = 0;
            }
        }
    }

    /// "After this card leaves play, burn all the hostage counters"
    /// (Carver's Meat Packing and Storage): none while no copy is present.
    pub fn release_hostages(&mut self) {
        if !self.minions.iter().any(|m| m.hostage > 0) {
            return;
        }
        let held = self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.riders.iter().any(|r| {
                        r.effects
                            .iter()
                            .any(|e| matches!(e, cards::Effect::HostageOnTorpor(_)))
                    })
                })
        });
        if !held {
            for m in &mut self.minions {
                m.hostage = 0;
            }
        }
    }

    /// `n` damage successfully inflicted on `m`: a counter per point on each
    /// card on it counting them (Masochism), at most its capacity.
    pub fn damage_counters(&mut self, m: MinionId, n: u8) {
        if n == 0 {
            return;
        }
        let ids: Vec<CardId> = self
            .in_play_layers()
            .filter(|l| {
                l.modifier == Modifier::CountersPerDamageTaken
                    && self.cards[l.source.index()].host == Some(m)
            })
            .map(|l| l.source)
            .collect();
        for id in ids {
            self.cards[id.index()].counters = self.cards[id.index()].counters.saturating_add(n);
        }
        self.trim_damage_counters();
    }

    /// "Remove rush counters in excess of the vampire's capacity", read
    /// live (LSJ 20000208).
    pub fn trim_damage_counters(&mut self) {
        let capped: Vec<(CardId, u8)> = self
            .in_play_layers()
            .filter(|l| l.modifier == Modifier::CountersPerDamageTaken)
            .filter_map(|l| {
                let host = self.cards[l.source.index()].host?;
                Some((l.source, self.capacity_of(host)?))
            })
            .collect();
        for (id, cap) in capped {
            let k = &mut self.cards[id.index()].counters;
            *k = (*k).min(cap);
        }
    }

    /// Blood above capacity drains off every vampire in play; out of play,
    /// a vampire keeps it (advanced rules 5.1.1's uncontrolled vampire;
    /// rules-qa 108.1).
    pub fn drain_all_excess(&mut self) {
        self.trim_damage_counters();
        for i in 0..self.minions.len() {
            let m = MinionId(i as u32);
            let v = &self.minions[i];
            // Only cards on it raise its capacity: at or below the printed
            // one, nothing to read — unless Wormwood ceils it, its own text
            // lowers it (Tariq) or a card on it does (Rastacourere,
            // Barrenness: the excess drains by the rules, ANK 20180719-1).
            let read = self.capacity_ceiling().is_some_and(|x| v.blood > x)
                && !self.gehenna_immune(m)
                || self.prints_capacity(m)
                || self
                    .hosted(m)
                    .any(|l| matches!(l.modifier, Modifier::HostCapacityDown(_)));
            if !v.present() || v.printed_capacity().is_none_or(|p| v.blood <= p) && !read {
                continue;
            }
            if let Some(c) = self.capacity_of(m) {
                self.burn_blood(m, self.minions[i].blood.saturating_sub(c));
            }
        }
    }

    /// Bleed amount before modifiers (rulebook "Bleed": all vampires bleed
    /// for 1 by default; an ally for its printed bleed).
    pub fn base_bleed(&self, m: MinionId) -> u8 {
        if matches!(self.minions[m.index()].kind, MinionKind::GreatBeast { .. }) {
            return 3;
        }
        let life = self.minions[m.index()].blood;
        let extra: u8 = self
            .borne(m)
            .map(|l| match l.modifier {
                Modifier::BleedPerLifeAbove(n) => life.saturating_sub(n),
                _ => 0,
            })
            .sum();
        self.ally_body(m).map_or(1, |b| b.bleed) + extra
    }

    /// Can `m`'s hunt be successful: no disease counter (59.4), nothing
    /// barring its blood gain (LSJ 20090411); at capacity it is (89.1).
    pub fn hunt_gains(&self, m: MinionId) -> bool {
        !self.minions[m.index()].disease && !self.cannot_gain_blood(m)
    }

    /// `m`'s hunt gets n blood from the bank: whether it successfully hunts
    /// (`hunt_gains`), its once-each-turn bonus then spent
    /// (`spend_once_hunt`).
    pub fn hunt_blood(&mut self, m: MinionId, n: u8) -> bool {
        if !self.hunt_gains(m) {
            return false;
        }
        self.gain_blood(m, n);
        self.spend_once_hunt(m);
        true
    }

    /// A successful hunt spends `m`'s once-each-turn hunt bonus (Harvest
    /// Rites, at capacity too: owner, rules-qa 89.1).
    pub fn spend_once_hunt(&mut self, m: MinionId) {
        let spent: Vec<CardId> = self
            .borne(m)
            .filter(|l| matches!(l.modifier, Modifier::BearerHuntOncePerTurn(_)))
            .map(|l| l.source)
            .collect();
        for c in spent {
            self.cards[c.index()].spent_turn = self.turn;
        }
    }

    /// Infernal for the unlock phase (rulebook "Infernal"): a vampire printed
    /// or made so (Diabolic Lure), or an ally whose card is (Herald of
    /// Topheth).
    pub fn unlocks_as_infernal(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.made_infernal
            || v.vampire().is_some_and(|c| c.infernal) && !merged_loses(v).infernal
            || v.is_vampire() && self.bears(m, Modifier::BearerInfernal)
            || v.kind.ally_card().is_some_and(|c| {
                crate::library::LIBRARY[c as usize]
                    .labels
                    .contains(&crate::library::Label::Infernal)
            })
    }

    /// `m`'s prisci ballots: a priscus's, and printed ones ("Gratiano gets
    /// +1 ballot", his even without the title: LSJ 20040519).
    pub fn ballots(&self, m: MinionId) -> u8 {
        let priscus = u8::from(self.title_of(m) == Title::Priscus);
        priscus
            + self
                .printed_mod(m, cards::Stat::Ballots, PrintedCtx::default())
                .max(0) as u8
    }

    /// The Disciplines `m` has at inferior (Camarilla Vitae Slave's choice).
    /// The Disciplines another ready vampire of `m`'s controller has at
    /// superior, read live (Nickolai).
    pub fn others_superior_disciplines(&self, m: MinionId) -> Vec<&'static str> {
        let owner = self.minions[m.index()].owner;
        disciplines()
            .into_iter()
            .filter(|d| {
                self.minions_of(owner).any(|o| {
                    let v = &self.minions[o.index()];
                    o != m && v.ready() && v.is_vampire() && self.discipline_level(o, d) == 2
                })
            })
            .collect()
    }

    pub fn inferior_disciplines(&self, m: MinionId) -> Vec<&'static str> {
        disciplines()
            .into_iter()
            .filter(|d| self.discipline_level(m, d) == 1)
            .collect()
    }

    /// No combat under way: no combatants, and no equipment bar left
    /// (`equipment_barred` lives with its combat).
    pub(crate) fn leave_combat(&mut self) {
        self.combatants = None;
        self.block_combatant = SparseOption(None);
        self.equipment_barred.clear();
        self.retainers_silenced.0.clear();
        // Every combat end, a Psyche! or Coordinate Attacks combat next
        // included: a round's or a combat's bonus is not carried into it.
        for m in &mut self.minions {
            m.timed
                .retain(|&(_, until, _)| !matches!(until, Expiry::Round | Expiry::Combat));
        }
    }

    /// `m` cannot perform political actions (Bela's printed bar).
    pub fn cannot_act_politically(&self, m: MinionId) -> bool {
        self.printed_mod(m, Stat::NoPoliticalActions, PrintedCtx::default()) > 0
            || self.in_play_layers().any(|l| {
                matches!(l.modifier, Modifier::TitleStat {
                    stat: Stat::NoPoliticalActions, titled, ..
                } if titled.reaches(self.title_of(m)))
            })
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::NoBleedOrPolitical)
    }

    /// `m` cannot commit diablerie: an ally (one playing cards as a
    /// vampire too: RTR 19970630, LSJ 20080717), Blood Cursed, or barred by
    /// a card on it (Alastor).
    pub fn cannot_diablerize(&self, m: MinionId) -> bool {
        self.minions[m.index()].is_ally()
            || self.blood_cursed(m)
                && !self.minions[m.index()]
                    .clan()
                    .is_some_and(|c| self.curse_lifted.0.contains(&c))
            || self.bears(m, Modifier::HostCannotDiablerize)
            || self.printed_mod(m, Stat::CannotDiablerize, PrintedCtx::default()) > 0
    }

    /// "Blood cursed" (rulebook "Traits"): it cannot commit diablerie — nor
    /// be compelled to (advanced rules §3.7.8.4).
    pub fn blood_cursed(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        match v.kind {
            MinionKind::Created { born, .. } => born.blood_cursed,
            _ => v.vampire().is_some_and(|c| c.blood_cursed),
        }
    }

    /// Is `m` an infernal vampire (its card's trait)?
    pub fn is_infernal(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        matches!(
            v.kind,
            MinionKind::GreatBeast { .. } | MinionKind::Fury { .. }
        ) || v.vampire().is_some_and(|c| c.infernal) && !merged_loses(v).infernal
            || v.made_infernal
            || v.is_vampire() && self.bears(m, Modifier::BearerInfernal)
    }

    /// Unlock a locked `m`; a disease counter burns 1 blood, else itself
    /// (Vampiric Disease; any unlock, ANK 20221210-2; an unlocked minion or
    /// one entering play is not unlocked, ANK 20170227, LSJ 20060213).
    /// Engine code calls `Engine::unlock_minion`, which tells the
    /// disease's blood with its cause.
    pub fn unlock(&mut self, m: MinionId) {
        let v = &mut self.minions[m.index()];
        if !v.locked {
            return;
        }
        v.locked = false;
        self.unlocked_now.0.push(m);
        let v = &mut self.minions[m.index()];
        if v.disease {
            if v.blood > 0 {
                self.lose_blood(m, 1);
            } else {
                v.disease = false;
            }
        }
    }

    /// `m` may follow a Sabbat path: a Sabbat vampire in play following
    /// none, a blood to burn (Black Chantry 2025-06-12; rules-qa 97.1).
    pub fn may_follow_path(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.present()
            && v.is_vampire()
            && !self.follows_a_path(m)
            && v.blood > 0
            && self.sect_of(m) == Some(crate::crypt::Sect::Sabbat)
    }

    /// `m` follows a path: printed, chosen, or a Path card it bears ("a
    /// vampire can have only one path", The Path of Tears; RTR 20250612).
    pub fn follows_a_path(&self, m: MinionId) -> bool {
        self.minions[m.index()].path().is_some() || self.bears(m, Modifier::PathCard)
    }

    /// `s` may announce a withdrawal: the turn began with the library
    /// exhausted and less than a full hand, none announced (rulebook
    /// "Withdrawing from the Game").
    pub fn may_announce_withdrawal(&self, s: SeatId) -> bool {
        let seat = &self.seats[s.index()];
        seat.began_short && seat.library.is_empty() && seat.withdrawal == Withdrawal::None
    }

    /// The "current bleed" of `m` outside a bleed action, against its prey,
    /// no action modifier (Justicar Retribution, RTR 19980623).
    pub fn current_bleed(&self, m: MinionId) -> u8 {
        let prey = self.prey(self.minions[m.index()].owner);
        let ctx = PrintedCtx {
            kind: Some(ActionKind::Bleed),
            directed: Some(true),
            target: Some(prey),
            ..PrintedCtx::default()
        };
        (self.base_bleed(m) as i32
            + self.lasting_bleed(m)
            + self.bleed_against_mod(m, prey)
            + self.bearer_mod(m, Stat::Bleed, ActionKind::Bleed)
            + self.printed_mod(m, Stat::Bleed, ctx))
        .max(0) as u8
    }

    /// The allies of `seat`'s ash heap burned from play as themselves, one
    /// entry per card (Pressing Flesh; LSJ 20100325-2).
    pub fn ash_burned_allies(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        marked_cards(&s.ash, &s.burned_allies.0, |c| {
            LIBRARY[c as usize].types.contains(&CardType::Ally)
        })
    }

    /// The allies and retainers of `seat`'s ash heap burned from play since
    /// its last turn ended, one entry per card (Compel the Spirit; LSJ
    /// 20020429).
    pub fn ash_minion_cards_burned_since_last_turn(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        let since = Seat::burned_since(&s.burned_minion_cards.0, s.previous_turn, |_| true);
        marked_cards(&s.ash, &since, |_| true)
    }

    /// The cards of `heap`'s ash heap that `pick` names for `user`: its
    /// library cards, then its crypt cards (`Terms::AnyAshPick`).
    pub fn ash_picks(&self, user: SeatId, heap: SeatId, pick: AshPick) -> (Vec<u16>, Vec<u16>) {
        let s = &self.seats[heap.index()];
        let others = matches!(pick, AshPick::OthersNonLocationEquipment { .. });
        if s.ousted || others && heap == user {
            return (Vec::new(), Vec::new());
        }
        let since = self.seats[user.index()].previous_turn;
        let recent = |burned: &[(CopyId, u32, SeatId)]| Seat::burned_since(burned, since, |_| true);
        // "Controlled by another Methuselah" when burned, in any ash heap,
        // its own included (LSJ 20081014, LSJ 20010717, ANK 20220922).
        let by_others =
            |burned: &[(CopyId, u32, SeatId)]| Seat::burned_since(burned, since, |c| c != user);
        let minion = |c: u16| {
            let t = LIBRARY[c as usize].types;
            t.contains(&CardType::Ally) || t.contains(&CardType::Retainer)
        };
        let mut library: Vec<u16> = match pick {
            AshPick::Mortal => s
                .ash
                .iter()
                .copied()
                .filter(|&c| minion(c) && LIBRARY[c as usize].labels.contains(&Label::Mortal))
                .collect(),
            AshPick::BurnedSinceYourLastTurn => {
                marked_cards(&s.ash, &recent(&s.burned_minion_cards.0), |_| true)
            }
            AshPick::NonUniqueEquipment => s
                .ash
                .iter()
                .copied()
                .filter(|&c| cards::CardFilter::NonUniqueEquipment.matches(c))
                .collect(),
            AshPick::MinionOrRetainer => s.ash.iter().copied().filter(|&c| minion(c)).collect(),
            AshPick::BurnedSinceYourLastTurnOf(of) => {
                marked_cards(&s.ash, &recent(&s.burned_minion_cards.0), |c| {
                    LIBRARY[c as usize].types.contains(&of)
                })
            }
            AshPick::Vampire => Vec::new(),
            AshPick::OthersMinionBurnedSinceYourLastTurn => {
                marked_cards(&s.ash, &by_others(&s.burned_minion_cards.0), |c| {
                    LIBRARY[c as usize].types.contains(&CardType::Ally)
                })
            }
            AshPick::OthersNonLocationEquipment { unique } => s
                .ash
                .iter()
                .copied()
                .filter(|&c| {
                    let lib = &LIBRARY[c as usize];
                    lib.types.contains(&CardType::Equipment)
                        && !lib.labels.contains(&Label::Location)
                        && (unique || !lib.labels.contains(&Label::Unique))
                })
                .collect(),
        };
        library.sort_unstable();
        library.dedup();
        let crypt = match pick {
            AshPick::Mortal => {
                let mut v: Vec<u16> = s
                    .ash_crypt
                    .iter()
                    .copied()
                    .filter(|&c| CRYPT[c as usize].imbued)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::BurnedSinceYourLastTurn => {
                marked_cards(&s.ash_crypt, &recent(&s.burned_from_play.0), |_| true)
            }
            AshPick::MinionOrRetainer => {
                let mut v: Vec<u16> = s.ash_crypt.iter().copied().collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::Vampire => {
                let mut v: Vec<u16> = s
                    .ash_crypt
                    .iter()
                    .copied()
                    .filter(|&c| !CRYPT[c as usize].imbued)
                    .collect();
                v.sort_unstable();
                v.dedup();
                v
            }
            AshPick::OthersMinionBurnedSinceYourLastTurn => {
                marked_cards(&s.ash_crypt, &by_others(&s.burned_from_play.0), |_| true)
            }
            AshPick::NonUniqueEquipment
            | AshPick::BurnedSinceYourLastTurnOf(_)
            | AshPick::OthersNonLocationEquipment { .. } => Vec::new(),
        };
        (library, crypt)
    }

    /// `seat`'s minions a copy of `rival`'s contests, vampires only with
    /// `vampire_only`, and its library cards so contested (Clio's Kiss).
    pub fn contested_with(&self, seat: SeatId, rival: SeatId, vampire_only: bool) -> bool {
        self.contested_vampires_with(seat, rival, vampire_only)
            .next()
            .is_some()
            || !vampire_only
                && (0..self.cards.len()).any(|i| {
                    let id = CardId(i as u32);
                    let c = &self.cards[i];
                    c.in_play
                        && c.body.is_none()
                        && self.card_controller(id) == seat
                        && self
                            .library_rivals(id)
                            .iter()
                            .any(|&r| self.card_controller(r) == rival)
                })
    }

    /// `seat`'s minions (vampires with `vampire_only`) a copy of `rival`'s
    /// contests.
    pub fn contested_vampires_with(
        &self,
        seat: SeatId,
        rival: SeatId,
        vampire_only: bool,
    ) -> impl Iterator<Item = MinionId> + '_ {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(move |&m| {
                let v = &self.minions[m.index()];
                v.owner == seat
                    && v.in_play
                    && (!vampire_only || v.is_vampire())
                    && self
                        .card_rivals(m)
                        .iter()
                        .any(|&r| self.minions[r.index()].owner == rival)
            })
    }

    /// The imbued of `seat`'s ash heap burned from play, one entry per
    /// card (Pressing Flesh; LSJ 20100211).
    pub fn ash_burned_imbued(&self, seat: SeatId) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        marked_cards(&s.ash_crypt, &s.burned_copies(), |c| {
            CRYPT[c as usize].imbued
        })
    }

    /// One counter of kind `k` on `m`: Tegyrius's allegiance enters the
    /// considered sects in arrival order (rules-qa 111.54), Theron's
    /// derangement is settled against the capacity at once.
    pub fn add_minion_counter(&mut self, m: MinionId, k: cards::MinionCounter) {
        let writs: Vec<(Sect, CardId)> = self
            .borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::BearerConsideredSect(s) => Some((s, l.source)),
                _ => None,
            })
            .collect();
        let v = &mut self.minions[m.index()];
        v.add_counter(k, 1);
        let entry = (Sect::Camarilla, ALLEGIANCE);
        if k == cards::MinionCounter::Allegiance && !v.considered.0.contains(&entry) {
            // The Writs arrived before it, listed first (`Engine::consider`).
            for w in writs {
                if !v.considered.0.contains(&w) {
                    v.considered.0.push(w);
                }
            }
            v.considered.0.push(entry);
        }
        self.settle_counter_clans();
    }

    /// Theron: "If the number of derangement counters equals or exceeds the
    /// vampire's capacity, that vampire is considered to be Malkavian
    /// antitribu": the capacity read live at each settle (LSJ 20060209, PIB
    /// 20110918); cached on the minion, as capacity reads the clan.
    pub fn settle_counter_clans(&mut self) {
        for i in 0..self.minions.len() {
            let m = MinionId(i as u32);
            let n = self.minions[i].counter(cards::MinionCounter::Derangement);
            if n == 0 || !self.minions[i].in_play {
                continue;
            }
            let deranged = self.capacity_of(m).is_some_and(|cap| n >= cap);
            self.minions[i].counter_clan =
                SparseOption(deranged.then_some(cards::vampires::DERANGED_CLAN));
        }
    }

    /// The vampires of `s`'s ash heap that may move to its uncontrolled
    /// region in this influence phase: burned from play since its last
    /// influence phase ended, this turn's before it included, printing
    /// `Stat::ReturnsFromAshNextInfluence` (Qufur am-Heru: "your next
    /// influence phase", once).
    pub fn ash_returns(&self, s: SeatId) -> Vec<u16> {
        let seat = &self.seats[s.index()];
        marked_cards(&seat.ash_crypt, &self.ash_return_copies(s), |_| true)
    }

    /// `ash_returns`' copies.
    pub(crate) fn ash_return_copies(&self, s: SeatId) -> Vec<CopyId> {
        let seat = &self.seats[s.index()];
        seat.ash_crypt
            .pairs()
            .filter(|&(c, copy)| {
                seat.was_burned_from_play(copy)
                    && !seat.ash_return_spent.0.contains(&copy)
                    && cards::vampire(c).is_some_and(|d| {
                        d.printed
                            .iter()
                            .any(|p| p.stat == Stat::ReturnsFromAshNextInfluence)
                    })
            })
            .map(|(_, copy)| copy)
            .collect()
    }

    /// A card with the Contract label on `m` (Husamettin).
    pub fn bears_contract(&self, m: MinionId) -> bool {
        self.cards.iter().any(|c| {
            c.in_play
                && c.host == Some(m)
                && LIBRARY[c.card as usize].labels.contains(&Label::Contract)
        })
    }

    /// "Cannot perform directed actions": printed (The Guardian) or from a
    /// card on it (Shadowed Eyes).
    pub fn no_directed_actions(&self, m: MinionId) -> bool {
        self.printed_mod(m, Stat::NoDirectedActions, PrintedCtx::default()) > 0
            || self.bears(m, Modifier::HostNoDirectedActions)
    }

    /// The one subtype a card on `m` leaves it (Pressing Flesh's zombie), or
    /// a represented minion's own.
    fn only_subtype(&self, m: MinionId) -> Option<Label> {
        if let MinionKind::Represented { of, .. } = self.minions[m.index()].kind {
            return Some(of.subtype);
        }
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::BearerSubtypeOnly(label) => Some(label),
            _ => None,
        })
    }

    /// The crypt cards of `seat`'s ash heap burned from play, with every
    /// Discipline of `superior` printed at superior, none `seat` has a copy of
    /// in play (`controls_copy`); `yours_since_last_turn`: burned under
    /// `seat`'s control since its last turn (Augustus Giovanni).
    pub fn ash_burned_vampires(
        &self,
        seat: SeatId,
        superior: &[&str],
        yours_since_last_turn: bool,
    ) -> Vec<u16> {
        let s = &self.seats[seat.index()];
        let burned = if yours_since_last_turn {
            Seat::burned_since(&s.burned_from_play.0, s.previous_turn, |c| c == seat)
        } else {
            s.burned_copies()
        };
        marked_cards(&s.ash_crypt, &burned, |c| {
            superior
                .iter()
                .all(|d| CRYPT[c as usize].disciplines.contains(d))
                && !self.controls_copy(seat, c)
        })
    }

    /// `m` plays the strikes requiring Blood Sorcery not usable in the first
    /// round in it: printed (Al-Ashrad) or for this round (Shotgun Ritual).
    pub fn sorcery_first_round(&self, m: MinionId) -> bool {
        self.printed_mod(
            m,
            crate::cards::Stat::FirstRoundSorceryStrikes,
            Default::default(),
        ) > 0
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::FirstRoundSorceryStrikes)
    }

    /// `m`'s lasting stealth and strength bonuses (`Minion::timed`), a
    /// represented minion's printed stealth with them.
    pub fn lasting(&self, m: MinionId) -> (i32, i32) {
        // A represented minion's stealth on its actions (Khazar's Diary).
        let carried = match self.minions[m.index()].kind {
            MinionKind::Represented { of, .. } => of.stealth as i32,
            _ => 0,
        };
        self.minions[m.index()]
            .timed
            .iter()
            .fold((carried, 0), |(st, sg), &(l, ..)| match l {
                crate::cards::Lasting::Stealth(n) => (st + n as i32, sg),
                crate::cards::Lasting::Strength(n) => (st, sg + n as i32),
                crate::cards::Lasting::Superior(_)
                | crate::cards::Lasting::AggravatedHands
                | crate::cards::Lasting::Bleed(_)
                | crate::cards::Lasting::UnlockAtEndOfTurn
                | crate::cards::Lasting::MayUnlockAfterMinionPhase
                | crate::cards::Lasting::PlaysAsVampire(_)
                | crate::cards::Lasting::Hobbled(_)
                | crate::cards::Lasting::MayUnlockForBloodAfterSuccess { .. } => (st, sg),
                crate::cards::Lasting::Votes(_)
                | crate::cards::Lasting::DisciplineBloodOff(_)
                | crate::cards::Lasting::Sidelined
                | crate::cards::Lasting::PlaysDisciplineAs { .. }
                | crate::cards::Lasting::CannotBlock
                | crate::cards::Lasting::DisciplineLevel(_)
                | crate::cards::Lasting::CastsNoVotes
                | crate::cards::Lasting::FirstRoundSorceryStrikes
                | crate::cards::Lasting::NoBleedOrPolitical
                | crate::cards::Lasting::ImmuneNonAggravated
                | crate::cards::Lasting::AsMortalAlly
                | crate::cards::Lasting::Expelled => (st, sg),
                crate::cards::Lasting::StrengthWhileLifeAtLeast { life, n } => {
                    if self.minions[m.index()].blood >= life {
                        (st, sg + n as i32)
                    } else {
                        (st, sg)
                    }
                }
            })
    }

    /// The bleed `m`'s lasting bonuses add (`Minion::timed`), and the
    /// turn's bonuses to its clan (Annabelle Triabell) or its Methuselah's
    /// minions (Dream World [PRE]).
    pub fn lasting_bleed(&self, m: MinionId) -> i32 {
        let clan = self.minions[m.index()].clan();
        self.minions[m.index()]
            .timed
            .iter()
            .map(|&(l, ..)| match l {
                crate::cards::Lasting::Bleed(n) => n as i32,
                _ => 0,
            })
            .sum::<i32>()
            + self
                .clan_bleed_this_turn
                .iter()
                .filter(|&&(c, _)| clan == Some(c) && self.minions[m.index()].is_vampire())
                .map(|&(_, n)| n as i32)
                .sum::<i32>()
            + self
                .seat_bleed_this_turn
                .0
                .iter()
                .filter(|&&(s, _)| s == self.minions[m.index()].owner)
                .map(|&(_, n)| n as i32)
                .sum::<i32>()
    }

    /// `m` unlocks at the end of the turn (`Lasting::UnlockAtEndOfTurn`).
    pub fn unlock_at_end_of_turn(&mut self, m: MinionId) {
        let seat = self.active;
        let timed = &mut self.minions[m.index()].timed;
        let entry = (
            crate::cards::Lasting::UnlockAtEndOfTurn,
            Expiry::EndOfTurn,
            seat,
        );
        if !timed.contains(&entry) {
            timed.push(entry);
        }
    }

    /// Strength before modifiers (rulebook "Hand Strike": vampires have a
    /// default strength of 1; an ally has its printed strength).
    pub fn base_strength(&self, m: MinionId) -> u8 {
        // Erosion: a strength of n, the modifiers on top (LSJ 19971211-2).
        if let Some(n) = self.borne(m).find_map(|l| match l.modifier {
            Modifier::HostBaseStrength(n) => Some(n),
            _ => None,
        }) {
            return n;
        }
        if matches!(self.minions[m.index()].kind, MinionKind::GreatBeast { .. }) {
            return 4;
        }
        let life = if self.bears(m, Modifier::StrengthPerLife) {
            self.minions[m.index()].blood
        } else {
            0
        };
        self.ally_body(m).map_or(1, |b| b.strength) + life
    }

    /// The most damage one effect inflicts on `m` (Remnant of the Endless
    /// Storm), if capped.
    pub fn damage_cap(&self, m: MinionId) -> Option<u8> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::DamageCapPerEffect(n) => Some(n),
                _ => None,
            })
            .min()
    }

    /// Can the seat's hand pay the discards `terms` name as an ability is
    /// used (Velya's card requiring Auspex)?
    pub fn discard_terms_met(&self, seat: SeatId, terms: Option<cards::Terms>) -> bool {
        let hand = &self.seats[seat.index()].hand;
        match terms {
            Some(cards::Terms::Discard { n, of }) => self.hand_picks(seat, of).len() >= n as usize,
            Some(cards::Terms::DiscardAny { of }) => !self.hand_picks(seat, of).is_empty(),
            Some(cards::Terms::DiscardSameName(n)) => hand
                .iter()
                .any(|&c| hand.iter().filter(|&&d| d == c).count() >= n as usize),
            _ => true,
        }
    }

    /// Hand indices of the seat's cards `of` matches.
    pub fn hand_picks(&self, seat: SeatId, of: cards::CardFilter) -> Vec<u8> {
        self.seats[seat.index()]
            .hand
            .iter()
            .enumerate()
            .filter(|(_, &c)| of.matches(c))
            .map(|(i, _)| i as u8)
            .collect()
    }

    /// The Methuselah controlling a card in play: a master card stays its
    /// controller's; a minion card or a trophy on a minion is its host's
    /// controller's (owner, 2026-09-06; spec §1.12.1; rulebook "Trophy").
    pub fn card_controller(&self, id: CardId) -> SeatId {
        let c = &self.cards[id.index()];
        if let Some(m) = c.body {
            return self.minions[m.index()].owner;
        }
        let master = LIBRARY[c.card as usize].types.contains(&CardType::Master);
        // "You still control this card" (Puppet Master [DOM]).
        let still_yours = cards::lookup(c.card).is_some_and(|d| {
            d.modes
                .get(c.mode as usize)
                .is_some_and(|m| m.effects.contains(&cards::Effect::StillYours))
        });
        // Shackles of Enkidu: its user's controller's (RTR 19960708), its
        // last one's once the user is gone (RTR 19960112,
        // `users_last_controller`).
        let follows = cards::lookup(c.card).is_some_and(|d| {
            d.modes
                .get(c.mode as usize)
                .is_some_and(|m| m.effects.contains(&cards::Effect::ControllerFollowsUser))
        });
        if follows {
            return match c.by.filter(|b| self.minions[b.index()].in_play) {
                Some(b) => self.minions[b.index()].owner,
                None => c.controller,
            };
        }
        // A trophy on a vampire is its controller's (rulebook "Trophy").
        match c.host {
            Some(h)
                if (!master || cards::is_trophy(c.card))
                    && !still_yours
                    && c.controller_override.0 == 0 =>
            {
                self.minions[h.index()].owner
            }
            _ => c.controller,
        }
    }

    /// A copy of this unique card is in play under `seat`, contested or not:
    /// no self-contest (rulebook "Contested Cards"; spec §1.13.1; rules-qa
    /// 7.1).
    pub fn controls_unique_copy(&self, seat: SeatId, card: u16) -> bool {
        (LIBRARY[card as usize].labels.contains(&Label::Unique)
            || cards::makes_unique_vampire(card))
            && self.cards.iter().enumerate().any(|(i, c)| {
                c.in_play
                    && self.card_controller(CardId(i as u32)) == seat
                    && LIBRARY[c.card as usize].name == LIBRARY[card as usize].name
            })
    }

    /// Another Methuselah's vampire or unique ally `m` is a copy of one
    /// `seat` holds (`controls_copy`, `controls_unique_copy`; rules-qa
    /// 58.19, 121.33, 7.1).
    pub fn controls_vampire_copy(&self, seat: SeatId, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.owner != seat
            && (v.crypt_card().is_some_and(|c| self.controls_copy(seat, c))
                || v.kind
                    .ally_card()
                    .is_some_and(|c| self.controls_unique_copy(seat, c)))
    }

    /// The vampires in play whose text prints a modifier to `stat`.
    fn printers(
        &self,
        stat: Stat,
    ) -> impl Iterator<Item = (MinionId, &Minion, &'static cards::VampireDef)> {
        let none = self
            .printable
            .is_some_and(|set| !cards::holds_stat(&set, stat));
        let scanned = if none { 0 } else { self.minions.len() };
        self.minions[..scanned]
            .iter()
            .enumerate()
            .filter_map(move |(i, v)| {
                (v.present() && v.crypt_card().is_some())
                    .then(|| cards::printing(v, stat))
                    .flatten()
                    .map(|def| (MinionId(i as u32), v, def))
            })
    }

    /// A vampire in play prints a modifier to `stat`, or a card gives its
    /// bearer one (`Modifier::BearerPrints`): what a caller asking
    /// `printed_mod` of many minions or cards checks first.
    pub fn printed_in_play(&self, stat: Stat) -> bool {
        self.printers(stat).next().is_some() || self.borne_prints(stat).next().is_some()
    }

    /// The text cards in play give their bearers for `stat`
    /// (`Modifier::BearerPrints`): (bearer, text), the bearer's own only
    /// (`PrintedTo::Itself`). Its card present: `layer_active` reads printed
    /// text, so reading it here would loop.
    fn borne_prints(
        &self,
        stat: Stat,
    ) -> impl Iterator<Item = (MinionId, &'static cards::Printed)> + '_ {
        let layers = if cards::borne_printable(stat) {
            &self.layers[..]
        } else {
            &[]
        };
        layers.iter().flat_map(move |l| {
            let (text, bearer) = match l.modifier {
                Modifier::BearerPrints(t)
                    if l.scope == Scope::InPlay && self.cards[l.source.index()].present() =>
                {
                    (t, self.cards[l.source.index()].bearer())
                }
                _ => (&[][..], None),
            };
            text.iter()
                .filter(move |p| p.stat == stat && p.to == cards::PrintedTo::Itself)
                .filter_map(move |p| bearer.map(|b| (b, p)))
        })
    }

    /// Printed modifiers to `m`'s `stat` from the vampires in play, its own
    /// and others', read live: in torpor too (LSJ 20011022).
    pub fn printed_mod(&self, m: MinionId, stat: Stat, ctx: PrintedCtx) -> i32 {
        self.printed_mod_of(m, stat, ctx, false)
    }

    /// `printed_mod`'s part counted per something (`Per` other than
    /// `One`): what a per-count vote source reads again (`LiveCount`).
    pub fn printed_per_count(&self, m: MinionId, stat: Stat, ctx: PrintedCtx) -> i32 {
        self.printed_mod_of(m, stat, ctx, true)
    }

    fn printed_mod_of(&self, m: MinionId, stat: Stat, ctx: PrintedCtx, per_count: bool) -> i32 {
        use crate::cards::PrintedTo;
        let owner = self.minions[m.index()].owner;
        let mut total = 0;
        for (source, v, def) in self.printers(stat) {
            for p in def
                .printed
                .iter()
                .filter(|p| p.stat == stat && (!per_count || p.per != crate::cards::Per::One))
            {
                let applies = match p.to {
                    PrintedTo::Itself => source == m,
                    PrintedTo::Opponent => ctx.opponent == Some(source),
                    PrintedTo::OthersControlled => source != m && v.owner == owner,
                    PrintedTo::Others => source != m,
                };
                if applies
                    && p.requires
                        .iter()
                        .all(|&r| self.printed_holds(r, source, m, ctx))
                {
                    total += p.n as i32 * self.printed_count(p.per, source, ctx);
                }
            }
        }
        for (bearer, p) in self.borne_prints(stat) {
            if bearer == m
                && (!per_count || p.per != crate::cards::Per::One)
                && p.requires.iter().all(|&r| self.printed_holds(r, m, m, ctx))
            {
                total += p.n as i32 * self.printed_count(p.per, m, ctx);
            }
        }
        total
    }

    /// An imbued's creed, printed as its clan (rules-qa 87.8): what a card
    /// requiring a creed reads (Unity: Visionary; rules-qa 102.2).
    pub fn creed(&self, m: MinionId) -> Option<&'static str> {
        match self.minions[m.index()].kind {
            MinionKind::Imbued(c) => Some(CRYPT[c as usize].clan),
            _ => None,
        }
    }

    /// A vampire's clan or an imbued's creed: what a clan or creed
    /// requirement matches.
    pub fn clan_or_creed(&self, m: MinionId) -> Option<&'static str> {
        self.minions[m.index()].clan().or_else(|| self.creed(m))
    }

    /// Does `m` (or with `by_methuselah` its Methuselah) meet a clan
    /// requirement to play a card: its clan or a printed "as if" (Abraham
    /// Mellon, Lady Scarlett). Plays only (LSJ 20050119; LSJ 20101013).
    pub fn meets_clan(&self, m: MinionId, clans: &[&str], by_methuselah: bool) -> bool {
        let v = &self.minions[m.index()];
        self.clan_or_creed(m).is_some_and(|c| clans.contains(&c))
            || v.present()
                && cards::vampire_of(v)
                    .and_then(|d| d.plays_as)
                    .is_some_and(|p| {
                        p.clans.iter().any(|c| clans.contains(c))
                            && (p.methuselah || !by_methuselah)
                    })
            || v.present()
                && self.printed_mod(m, Stat::PlaysAsAnySectAndClan, PrintedCtx::default()) > 0
    }

    /// Does `m` recruit ally `card` as if it met its requirements, clan,
    /// sect and title (Winterlich, Petaniqua; `cards::plays_as_sect_or_title`):
    /// played or recruited by another card too (Piper, The Summoning: LSJ
    /// 20100413), never for its burn option (LSJ 20050225).
    pub fn recruits_as_if(&self, m: MinionId, card: u16) -> bool {
        let v = &self.minions[m.index()];
        let lib = &LIBRARY[card as usize];
        v.present()
            && cards::vampire_of(v)
                .and_then(|d| d.recruits_as_if)
                .is_some_and(|l| lib.types.contains(&CardType::Ally) && lib.labels.contains(&l))
    }

    /// Is `m` itself of the clan `card` requires (its effects in play; not
    /// one playing as the clan, ANK 20220816-2).
    pub fn of_card_clan(&self, m: MinionId, card: u16) -> bool {
        let clans = LIBRARY[card as usize].clans;
        clans.is_empty() || self.clan_or_creed(m).is_some_and(|c| clans.contains(&c))
    }

    /// What `m`'s printed text takes off the cost of `card` in `mode` that
    /// it plays or puts in play, by another's card too (rules-qa 36.5, ANK
    /// 20210913).
    pub fn printed_cost_off(&self, m: MinionId, card: u16, mode: u8) -> CostOff {
        self.printed_cost_off_x(m, card, mode, 0)
    }

    /// The blood or pool a card played on `target` by another than it
    /// costs less (Guillermo Arsuaga: "a haven played on … Guillermo").
    pub fn played_on_cost_off(
        &self,
        target: cards::Target,
        actor: Option<MinionId>,
        card: u16,
        mode: u8,
    ) -> u8 {
        let cards::Target::Minion(t) = target else {
            return 0;
        };
        if actor == Some(t) {
            return 0;
        }
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        self.printed_mod(t, Stat::CostOffPlayedOn, ctx).max(0) as u8
    }

    /// The type card `card` is played as in `mode` by `m` (rules-digest
    /// D18): a single type its own; an action modifier by the acting minion
    /// out of combat, a combat card in combat windows, else a reaction.
    pub fn played_as(&self, m: Option<MinionId>, card: u16, mode: u8) -> Option<CardType> {
        let lib = &LIBRARY[card as usize];
        if lib.types.len() == 1 {
            return lib.types.first().copied();
        }
        let combat = cards::lookup(card)
            .and_then(|d| d.modes.get(mode as usize))
            .is_some_and(|md| md.windows.iter().all(|w| w.is_combat()));
        if combat && lib.types.contains(&CardType::Combat) {
            Some(CardType::Combat)
        } else if lib.types.contains(&CardType::ActionModifier) && m.is_some() && self.acting == m {
            Some(CardType::ActionModifier)
        } else if lib.types.contains(&CardType::Reaction) {
            Some(CardType::Reaction)
        } else {
            lib.types
                .iter()
                .copied()
                .find(|&t| t != CardType::Combat || combat)
        }
    }

    /// As `printed_cost_off`, an X cost chosen at `x` (The Ankara Citadel
    /// halves it once chosen; owner, 2026-10-14: rules-qa 70.17).
    pub fn printed_cost_off_x(&self, m: MinionId, card: u16, mode: u8, x: u8) -> CostOff {
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        let n = |stat| self.printed_mod(m, stat, ctx).max(0) as u8;
        // The Ankara Citadel: halved (rounded down) unless played as an
        // action modifier (owner, 2026-10-14: rules-qa 70.17).
        let lib = &LIBRARY[card as usize];
        let as_modifier = lib.types.contains(&CardType::ActionModifier)
            && (lib.types.len() == 1
                || self.acting == Some(m)
                    && !cards::lookup(card)
                        .and_then(|d| d.modes.get(mode as usize))
                        .is_some_and(|md| md.windows.iter().all(|w| w.is_combat())));
        let base = match lib.blood_cost {
            crate::library::Cost::Fixed(c) => c,
            crate::library::Cost::X => x,
            crate::library::Cost::None => 0,
        };
        // Thin-Blooded Seer: doubled first (`card_surcharge`), then halved
        // (PIB 20150917).
        let base = if self.bears(m, Modifier::DoublesBloodCosts) {
            2 * base
        } else {
            base
        };
        let half = if !as_modifier && self.hosts(m, Modifier::HalvesBloodCosts) {
            base - base / 2
        } else {
            0
        };
        // "This card costs Followers of Set 1 fewer blood" (Mental Maze).
        let clan_off = cards::lookup(card)
            .and_then(|d| d.cheaper_for)
            .filter(|(clan, _)| self.minions[m.index()].clan() == Some(*clan))
            .map_or(0, |(_, n)| n);
        // "Combat cards cost this vampire 1 fewer blood" (Eye of
        // Hazimel): on a vampire, its equipment usable.
        let as_combat = lib.types.contains(&CardType::Combat)
            && (lib.types.len() == 1
                || cards::lookup(card)
                    .and_then(|d| d.modes.get(mode as usize))
                    .is_some_and(|md| md.windows.iter().all(|w| w.is_combat())));
        let equip_off: u8 =
            if as_combat && self.minions[m.index()].is_vampire() && !self.equipment_unusable(m) {
                self.borne(m)
                    .map(|l| match l.modifier {
                        Modifier::BearerCombatCostOff(k) => k,
                        _ => 0,
                    })
                    .sum()
            } else {
                0
            };
        // The Path of Bone: the played mode requiring Necromancy, on a
        // Giovanni (rules-qa 38.4).
        let tags = lib.modes.get(mode as usize).map_or(&[][..], |md| md.tags);
        let clan = self.minions[m.index()].clan();
        let path_off: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::HostDisciplineBloodOff { discipline, n, who }
                    if self.cards[l.source.index()].host == Some(m)
                        && who.is(self, m)
                        && tags.iter().any(|t| t.eq_ignore_ascii_case(discipline)) =>
                {
                    n
                }
                Modifier::ClanDisciplineBloodOff {
                    clan: c,
                    discipline,
                    n,
                    slave,
                } if clan == Some(c)
                    && tags.iter().any(|t| t.eq_ignore_ascii_case(discipline))
                    && (!slave || self.slave_clan(m).is_some()) =>
                {
                    n
                }
                _ => 0,
            })
            .sum();
        // High Orun: the played mode requiring any Discipline.
        let any_discipline = lib
            .modes
            .get(cards::library_mode(card, mode as usize))
            .is_some_and(|md| md.tags.iter().any(|t| cards::is_discipline(t)));
        let lasting_off: u8 = if any_discipline {
            self.minions[m.index()]
                .timed
                .iter()
                .map(|&(l, ..)| match l {
                    crate::cards::Lasting::DisciplineBloodOff(n) => n,
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        CostOff {
            pool: n(Stat::PoolCostOff),
            blood: n(Stat::BloodCostOff) + half + clan_off + equip_off + path_off + lasting_off,
            either: n(Stat::CostOff),
            blood_extra: (-self.printed_mod(m, Stat::BloodCostOff, ctx)).max(0) as u8,
        }
    }

    /// `seat` gains n pool, the one way pool goes up (`Seat::lose_pool`
    /// down): in their own turn with The Rising in play, without the Edge
    /// or a victory point, it goes to the bank instead (ANK 20181105).
    pub fn gain_pool(&mut self, seat: SeatId, n: i32) {
        if n <= 0 || seat == self.active && self.pool_gain_withheld(seat) {
            return;
        }
        self.seats[seat.index()].pool += n;
        if seat == self.active && self.in_master_phase.0 > 0 && self.master_pool_gain.0 == 0 {
            self.master_pool_gain = Unhashed(1);
        }
    }

    /// Would `seat` lose a pool gain in its own turn (The Rising)?
    fn pool_gain_withheld(&self, seat: SeatId) -> bool {
        let s = &self.seats[seat.index()];
        !s.has_edge
            && s.half_vps < 2
            && self
                .in_play_layers()
                .any(|l| l.modifier == Modifier::PoolGainNeedsEdgeOrVp)
    }

    /// The vampire in play, present, another Methuselah's than `seat`, the
    /// crypt card `c` would contest (Betrayer).
    pub fn copy_controlled_by_other(&self, c: u16, seat: SeatId) -> Option<MinionId> {
        let name = crate::crypt::CRYPT[c as usize].name;
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .find(|&m| {
                let v = &self.minions[m.index()];
                v.present()
                    && v.owner != seat
                    && v.crypt_card()
                        .is_some_and(|k| crate::crypt::CRYPT[k as usize].name == name)
            })
    }

    /// A vampire of crypt card `c`'s name is in play, anyone's: `c` would
    /// contest it (Gather, Thicker than Blood; rules-qa 111.18).
    pub fn name_in_play(&self, c: u16) -> bool {
        let name = crate::crypt::CRYPT[c as usize].name;
        self.minions.iter().any(|v| {
            v.in_play
                && v.crypt_card()
                    .is_some_and(|k| crate::crypt::CRYPT[k as usize].name == name)
        })
    }

    /// The vampire of this name in play and of this sect, torpor counting
    /// (Crusade: Aragon's Lucita; unique, so one at most).
    pub fn in_play_named_of_sect(&self, name: &str, sect: crate::crypt::Sect) -> Option<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .find(|&m| {
                let v = &self.minions[m.index()];
                v.present() && v.is_vampire() && v.name() == name && self.sect_of(m) == Some(sect)
            })
    }

    /// Is a vampire (not a created one, rules-qa 41.5) of this name ready,
    /// `of` this Methuselah's or any's? A named mummy's name is in play
    /// "for anything that cares" (Spell of Life; LSJ 20070928-2).
    pub fn ready_named(&self, name: &str, of: Option<SeatId>) -> bool {
        self.minions.iter().any(|o| {
            o.ready()
                && (o.is_vampire()
                    || matches!(o.kind, MinionKind::Represented { of: r, .. } if r.named))
                && o.name() == name
                && of.is_none_or(|s| o.owner == s)
        })
    }

    /// A printed-modifier predicate, read on the vampire whose text it is
    /// (`source`), the modified minion (`actor`) and the opposing minion.
    fn printed_holds(
        &self,
        r: Requirement,
        source: MinionId,
        actor: MinionId,
        ctx: PrintedCtx,
    ) -> bool {
        use crate::cards::Requirement as R;
        let src = &self.minions[source.index()];
        let me = &self.minions[actor.index()];
        let opp = ctx.opponent.map(|o| &self.minions[o.index()]);
        match r {
            R::ThisVampireReady => src.ready(),
            R::InOwnMasterPhase => ctx.master_phase_of == Some(src.owner),
            R::SourceSectIn(sects) => self.sect_of(source).is_some_and(|s| sects.contains(&s)),
            R::TargetSeatHasEdge => ctx.target.is_some_and(|t| self.seats[t.index()].has_edge),
            R::SourceHoldsNone(h) => self.holds_count(source, h) == 0,
            R::OtherReadyTitled(classes) => self.minions.iter().enumerate().any(|(i, v)| {
                i != source.index()
                    && v.ready()
                    && classes
                        .iter()
                        .any(|c| c.matches(self.title_of(MinionId(i as u32))))
            }),
            R::ActorGraftedAlly => me.is_ally() && me.grafts > 0,
            // "While Annabelle is locked" (in torpor too, LSJ 20011022).
            R::HostLocked => src.locked,
            R::HostUnlocked => !src.locked,
            R::SourceActing => self.acting == Some(source),
            R::ActorClaimsTitleIn(classes) => {
                let t = self.claimed_title(actor);
                classes.iter().any(|c| c.matches(t))
            }
            // A reaction card, or one with two types played as a reaction
            // (Scout Youngwood; PIB 20150924-2).
            R::PlayedAsReaction => ctx.card.is_some_and(|(c, _)| {
                let types = crate::library::LIBRARY[c as usize].types;
                types.contains(&crate::library::CardType::Reaction)
                    && (!types.contains(&crate::library::CardType::ActionModifier) || ctx.reacting)
            }),
            R::PlayedAsCombat => ctx.card.is_some_and(|(c, mode)| played_as_combat(c, mode)),
            R::PlayedNotAsCombat => ctx.card.is_some_and(|(c, mode)| !played_as_combat(c, mode)),
            // Lucubratio: a card of his controller's hand to discard.
            R::HandHas(f, n) => self.hand_picks(src.owner, f).len() >= n as usize,
            R::PlayedInStrikeMode => ctx
                .card
                .is_some_and(|(c, mode)| crate::plays::is_strike_mode(c, mode)),
            R::DiablerizedOlder => src.diablerized_older,
            R::ActionDirected => ctx.directed == Some(true),
            R::ActionUndirected => ctx.directed == Some(false),
            R::IsBleed => ctx.kind == Some(ActionKind::Bleed),
            R::NotBleed => ctx.kind.is_some_and(|k| k != ActionKind::Bleed),
            R::IsHunt => ctx.is_hunt(),
            R::RulebookHunt => ctx.kind == Some(ActionKind::Hunt),
            R::IsDiablerie => ctx.kind == Some(ActionKind::Diablerie),
            R::IsEmploy => ctx.employ_action || ctx.kind == Some(ActionKind::Employ),
            R::IsRecruitOrEmploy => {
                ctx.employ_action
                    || ctx.recruit_action
                    || matches!(ctx.kind, Some(ActionKind::Recruit | ActionKind::Employ))
            }
            R::IsEquipWeaponFromHand => ctx.equip_weapon,
            R::IsEquipAction => ctx.equip_action,
            R::ActionEntersCombat => ctx.enters_combat,
            R::ActionNotEnteringCombat => ctx.kind.is_some() && !ctx.enters_combat,
            R::ActionPutsVampireInPlay => ctx.puts_vampire_in_play,
            R::PlayedPutsVampireInPlay => ctx.card.is_some_and(|(c, mode)| {
                cards::lookup(c)
                    .and_then(|d| d.modes.get(mode as usize))
                    .is_some_and(|m| cards::puts_vampire_in_play(m.effects))
            }),
            R::OpponentAlly => opp.is_some_and(|o| o.is_ally()),
            R::OpponentNonMortalAlly => ctx
                .opponent
                .is_some_and(|o| self.minions[o.index()].is_ally() && !self.is_mortal(o)),
            R::OpponentInfernal => ctx.opponent.is_some_and(|o| self.is_infernal(o)),
            R::PreyControlsReadyTitled(classes) => {
                let prey = self.prey(src.owner);
                self.minions_of(prey).any(|m| {
                    self.minions[m.index()].ready()
                        && classes.iter().any(|c| c.matches(self.title_of(m)))
                })
            }
            R::DirectedAtCard(filters) => {
                ctx.directed == Some(true)
                    && ctx
                        .target_card
                        .is_some_and(|c| filters.iter().any(|f| f.matches(c)))
            }
            R::SourceCalledReferendum => ctx.calling == Some(source),
            R::OtherCalledReferendum => ctx.calling.is_some_and(|c| c != source),
            R::ReferendumGrantsTitle(classes) => ctx
                .referendum_title
                .is_some_and(|t| classes.iter().any(|c| c.matches(t))),
            R::OpponentMarkedForBlocks => ctx
                .opponent
                .is_some_and(|o| self.unlock_marks.contains(&(UnlockMark::Blocks, o, source))),
            R::NoEdge => !self.seats[src.owner.index()].has_edge,
            // "While you have the Edge" (Anxo Vilela).
            R::HasEdge => self.seats[src.owner.index()].has_edge,
            R::TargetSeatControlsClan(clans) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    self.minions[m.index()]
                        .clan()
                        .is_some_and(|c| clans.contains(&c))
                })
            }),
            // Queen Anne, Cornelius Ottavio: read as the bleed is.
            R::TargetSeatControlsReadyClan { clans, not } => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.clan().is_some_and(|c| clans.contains(&c))
                }) != not
            }),
            R::TargetSeatControlsYoungerReadyClan(clan) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.clan() == Some(clan) && self.younger_than(m, source)
                })
            }),
            R::TargetSeatControlsReadyAlly => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.is_ally()
                })
            }),
            R::TargetSeatControlsReadyMinion => ctx
                .target
                .is_some_and(|s| self.minions_of(s).any(|m| self.minions[m.index()].ready())),
            R::TargetSeatNoReadyCapacityAbove(n) => ctx.target.is_some_and(|s| {
                !self.minions_of(s).any(|m| {
                    self.minions[m.index()].ready() && self.capacity_of(m).is_some_and(|c| c > n)
                })
            }),
            R::SourceInTorpor => src.in_play && src.in_torpor,
            R::ActorOfSourcesPredator => {
                self.minions[actor.index()].owner == self.predator(src.owner)
            }
            R::ActorOfSourcesPreyOrPredator => {
                let o = self.minions[actor.index()].owner;
                o != src.owner && (o == self.predator(src.owner) || o == self.prey(src.owner))
            }
            R::ActorCapacityAtMost(n) => {
                me.is_vampire() && self.capacity_of(actor).is_some_and(|c| c <= n)
            }
            R::OpponentTitleIn(classes) => ctx
                .opponent
                .is_some_and(|o| classes.iter().any(|c| c.matches(self.title_of(o)))),
            R::OpponentTitleNotIn(classes) => ctx
                .opponent
                .is_some_and(|o| !classes.iter().any(|c| c.matches(self.title_of(o)))),
            R::ActorHasDiscipline(d) => self.has_discipline(actor, d),
            R::TargetIsSourceController => ctx.target == Some(src.owner),
            R::TargetSeatControlsReadySect { sect, not } => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    let v = &self.minions[m.index()];
                    v.ready() && v.is_vampire() && (self.sect_of(m) == Some(sect)) != not
                })
            }),
            R::TargetSeatControlsTitledOutside(sects) => ctx.target.is_some_and(|s| {
                self.minions_of(s).any(|m| {
                    self.minions[m.index()].is_vampire()
                        && self.title_of(m) != crate::crypt::Title::None
                        && !self.sect_of(m).is_some_and(|x| sects.contains(&x))
                })
            }),
            R::ControllersPreyHasMorePool => {
                self.seats[self.prey(src.owner).index()].pool > self.seats[src.owner.index()].pool
            }
            R::HostInCombat => self.combatants.is_some_and(|p| p.contains(&source)),
            // Any of the Methuselahs it is directed at (PIB 20150526).
            R::TargetSeatControlsReadyTitled(classes) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    self.minions_of(s).any(|m| {
                        self.minions[m.index()].ready()
                            && classes.iter().any(|c| c.matches(self.title_of(m)))
                    })
                }),
            // Any of the Methuselahs it is directed at (PIB 20150526).
            R::TargetSeatControlsNoReadySect(sect) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    !self.minions_of(s).any(|m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.sect_of(m) == Some(sect)
                    })
                }),
            R::SourceTitleIn(classes) => {
                let t = self.title_of(source);
                classes.iter().any(|c| c.matches(t))
            }
            R::ActorSectIn(sects) => self.sect_of(actor).is_some_and(|s| sects.contains(&s)),
            R::OpponentSectIn(sects) => ctx.opponent.is_some_and(|o| self.sect_in(o, sects)),
            // "Whose controller controls any Gehenna cards" (Céleste
            // Lamontagne): an event or a card in play of theirs labeled so.
            R::OpponentControllerHasGehenna => opp.is_some_and(|o| {
                self.cards.iter().enumerate().any(|(i, c)| {
                    c.present()
                        && self.card_controller(CardId(i as u32)) == o.owner
                        && LIBRARY[c.card as usize].labels.contains(&Label::Gehenna)
                })
            }),
            R::NotFirstRound => ctx.round > 1,
            R::GehennaInPlay(n) => self.gehenna_in_play() >= n as usize,
            R::NamedInPlay(name) => self.named_in_play(name),
            R::NoneNamedInPlay(name) => !self.named_in_play(name),
            R::SourceBloodOdd => src.blood % 2 == 1,
            R::ActorYoungerThanSource => me.is_vampire() && self.younger_than(actor, source),
            R::PreyControlsNoReadySect(sect) => {
                let prey = self.prey(src.owner);
                !self.minions_of(prey).any(|v| {
                    let x = &self.minions[v.index()];
                    x.ready() && x.is_vampire() && self.sect_of(v) == Some(sect)
                })
            }
            // Any of the Methuselahs it is directed at (PIB 20150526).
            R::TargetSeatControlsNoReadyTitled(classes) => (0..self.seats.len())
                .map(|i| SeatId(i as u8))
                .filter(|&s| ctx.targets.contains(s) || ctx.target == Some(s))
                .any(|s| {
                    !self.minions_of(s).any(|m| {
                        self.minions[m.index()].ready()
                            && classes.iter().any(|c| c.matches(self.title_of(m)))
                    })
                }),
            R::OpponentNotInfernal => ctx.opponent.is_some_and(|o| !self.is_infernal(o)),
            R::OpponentNotSubtype(l) => ctx.opponent.is_some_and(|o| !self.ally_of(o, &[l])),
            R::SourceFounderCountersAtLeast(n) => src.counter(cards::MinionCounter::Founder) >= n,
            R::NoGehennaInPlay => self.gehenna_in_play() == 0,
            R::FirstRound => ctx.round == 1,
            R::OtherNonHuntAction => ctx.kind.is_some() && !ctx.is_hunt() && !ctx.own_printed,
            R::ReadyNamed(name) => self.ready_named(name, None),
            R::OwnReadyNamed(name) => self.ready_named(name, Some(src.owner)),
            R::IsPolitical => ctx.kind == Some(ActionKind::Political),
            R::OpponentClan(c) => opp.and_then(|o| o.clan()) == Some(c),
            R::OpponentNotClan(c) => opp.is_some_and(|o| o.clan() != Some(c)),
            R::OpponentVampire => opp.is_some_and(|o| o.is_vampire()),
            R::OpponentCapacityAtMost(n) => ctx
                .opponent
                .and_then(|o| self.capacity_of(o))
                .is_some_and(|c| c <= n),
            R::OpponentCapacityAtLeast(n) => ctx
                .opponent
                .and_then(|o| self.capacity_of(o))
                .is_some_and(|c| c >= n),
            R::ActionRequiresDiscipline(d) => crate::actions::action_requires_discipline(
                self,
                ctx.action_card,
                ctx.action_ability,
                d,
            ),
            R::ActionCardRequiresDiscipline(d) => ctx.action_card.is_some_and(|(c, mode)| {
                crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| cards::discipline_key(t) == d)
            }),
            R::OpponentNamed(n) => opp.is_some_and(|o| o.name() == n),
            R::ActorOfOtherMethuselah => me.owner != src.owner,
            R::DirectedAtYourMinion => {
                ctx.directed == Some(true)
                    && ctx
                        .target_minions
                        .iter()
                        .flatten()
                        .any(|&m| self.minions[m.index()].owner == src.owner)
            }
            // An action at a card is directed at its controller (rules-qa
            // 17.2).
            R::DirectedAtYourCard(filters) => {
                ctx.targets.contains(src.owner)
                    && ctx
                        .target_card
                        .is_some_and(|c| filters.iter().any(|f| f.matches(c)))
            }
            R::DirectedAtThisVampire => {
                ctx.directed == Some(true) && ctx.target_minions.contains(&Some(source))
            }
            R::DirectedAtYourOtherMinion => {
                ctx.directed == Some(true)
                    && ctx
                        .target_minions
                        .iter()
                        .flatten()
                        .any(|&m| m != source && self.minions[m.index()].owner == src.owner)
            }
            R::DirectedAtYourClan(clan) => {
                ctx.directed == Some(true)
                    && ctx.target_minions.iter().flatten().any(|&m| {
                        let v = &self.minions[m.index()];
                        v.owner == src.owner && v.clan() == Some(clan)
                    })
            }
            R::OpponentRedList => ctx.opponent.is_some_and(|o| self.is_red_list(o)),
            R::CallerTitleIn(classes) => ctx
                .calling
                .is_some_and(|c| classes.iter().any(|k| k.matches(self.title_of(c)))),
            // "In combat with a werewolf" (Mark Decker): an ally of the
            // subtype.
            R::OpponentSubtype(l) => opp
                .and_then(|o| o.kind.ally_card())
                .is_some_and(|card| LIBRARY[card as usize].labels.contains(&l)),
            R::ActorSubtype(l) => me
                .kind
                .ally_card()
                .is_some_and(|card| LIBRARY[card as usize].labels.contains(&l)),
            // Younger and older compare vampires: an ally has no capacity.
            R::OpponentYounger => ctx.opponent.is_some_and(|o| self.younger_than(o, actor)),
            R::OpponentAllyOrYounger => {
                opp.is_some_and(|o| o.is_ally())
                    || ctx.opponent.is_some_and(|o| self.younger_than(o, actor))
            }
            R::OpponentOlder => ctx.opponent.is_some_and(|o| self.younger_than(actor, o)),
            // The modified minion carries the corruption counters of the
            // printed vampire's Methuselah (Faruq Abd al-Qadir).
            R::ActorCorruptedBySource => me.corruption_of(src.owner) > 0,
            R::ActorCorrupted => me.corruption.iter().any(|&(_, n)| n > 0),
            R::OpponentCorruptedBySource => opp.is_some_and(|o| o.corruption_of(src.owner) > 0),
            R::OpponentSeduced => {
                opp.is_some_and(|o| o.counter(cards::MinionCounter::Seduction) > 0)
            }
            R::OpponentTitled => ctx
                .opponent
                .is_some_and(|o| self.title_of(o) != Title::None),
            R::ActorClan(c) => me.clan() == Some(c),
            R::ActorVampire => me.is_vampire(),
            R::ActorTitleIn(classes) => classes.iter().any(|c| c.matches(self.title_of(actor))),
            R::ActorUntitled => self.title_of(actor) == crate::crypt::Title::None,
            R::PoolAtMost(n) => self.seats[src.owner.index()].pool <= n as i32,
            R::ControlsLocation | R::ControlsNoLocation => {
                (self.locations_controlled(src.owner) > 0) == (r == R::ControlsLocation)
            }
            R::BurnsLocationYouControl => ctx
                .burned_card
                .is_some_and(|c| self.controls_location(src.owner, c)),
            R::TargetSeatControlsLocation => {
                ctx.target.is_some_and(|s| self.locations_controlled(s) > 0)
            }
            // The card played, in the mode played ("requiring" = played
            // using, rules-qa 38.4).
            R::PlayedCard(f) => ctx.card.is_some_and(|(c, _)| f.matches(c)),
            R::EntrantLabeled(l) => ctx.entrant.contains(&l),
            R::PlayedRequiresDiscipline(d) => ctx.card.is_some_and(|(c, mode)| {
                crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| cards::discipline_key(t) == d)
            }),
            // "Combat cards that do not require Fortitude" (Rosemarie): none
            // of these in the mode played (rules-qa 38.4).
            R::PlayedRequiresNone(ds) => ctx.card.is_some_and(|(c, mode)| {
                !crate::plays::played_disciplines(c, mode)
                    .iter()
                    .any(|t| ds.contains(&cards::discipline_key(t)))
            }),
            R::AnyOf(alternatives) => alternatives.iter().any(|reqs| {
                reqs.iter()
                    .all(|&q| self.printed_holds(q, source, actor, ctx))
            }),
            // Unique: a crypt card — not a created vampire (Childe of the
            // Revolution, Waters of Duat; rules-qa 41.5).
            R::NoReadyNamed(name) => !self.ready_named(name, None),
            R::ControlsNoReadyOlderOfClan(clan) => !self.minions_of(src.owner).any(|o| {
                let w = &self.minions[o.index()];
                matches!(w.kind, MinionKind::Vampire(_))
                    && w.ready()
                    && w.clan() == Some(clan)
                    && self.younger_than(source, o)
            }),
            R::ControlsOfClan(clan, n) => {
                self.minions_of(src.owner)
                    .filter(|&o| {
                        let w = &self.minions[o.index()];
                        w.is_vampire() && w.clan() == Some(clan)
                    })
                    .count()
                    >= n as usize
            }
            R::ControlsNoReadyTitled(classes) => !self.minions_of(src.owner).any(|o| {
                self.minions[o.index()].ready()
                    && classes.iter().any(|c| c.matches(self.title_of(o)))
            }),
            R::ControlsReadyTitledOther(classes) => self.minions_of(src.owner).any(|o| {
                o != source
                    && self.minions[o.index()].ready()
                    && classes.iter().any(|c| c.matches(self.title_of(o)))
            }),
            R::PredatorMoreReadyMinions => {
                let ready = |s: SeatId| {
                    self.minions_of(s)
                        .filter(|&o| self.minions[o.index()].ready())
                        .count()
                };
                let predator = self.predator(src.owner);
                predator != src.owner && ready(predator) > ready(src.owner)
            }
            R::PreyPoolAtMost(n) => {
                let prey = self.prey(src.owner);
                prey != src.owner && self.seats[prey.index()].pool <= n as i32
            }
            R::PreyControlsVampireNotOfSect(sect) => {
                let prey = self.prey(src.owner);
                prey != src.owner
                    && self.minions_of(prey).any(|v| {
                        self.minions[v.index()].is_vampire() && self.sect_of(v) != Some(sect)
                    })
            }
            R::ControlsVampireNamed(name) => self
                .minions
                .iter()
                .any(|v| v.owner == src.owner && v.present() && v.name() == name),
            _ => unreachable!("{r:?} is not a printed-modifier predicate"),
        }
    }

    fn printed_count(&self, per: cards::Per, source: MinionId, ctx: PrintedCtx) -> i32 {
        match per {
            cards::Per::One => 1,
            cards::Per::GehennaInPlay => self.gehenna_in_play() as i32,
            cards::Per::Diableries => self.minions[source.index()].diableries.0.len() as i32,
            cards::Per::Counters(k) => self.minions[source.index()].counter(k) as i32,
            cards::Per::VampiresInTargetAsh => ctx.target.map_or(0, |t| {
                self.seats[t.index()]
                    .ash_crypt
                    .iter()
                    .filter(|&&c| !CRYPT[c as usize].imbued)
                    .count() as i32
            }),
            cards::Per::TargetReadyVampiresCapacityAbove(n) => ctx.target.map_or(0, |t| {
                self.minions_of(t)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.capacity_of(m).is_some_and(|c| c > n)
                    })
                    .count() as i32
            }),
            cards::Per::Held(h) => self.holds_count(source, h) as i32,
            cards::Per::LocationsControlled => {
                self.locations_controlled(self.minions[source.index()].owner) as i32
            }
            cards::Per::UniqueEquipmentOn => self
                .cards
                .iter()
                .filter(|c| {
                    let l = &LIBRARY[c.card as usize];
                    c.present()
                        && c.host == Some(source)
                        && l.types.contains(&CardType::Equipment)
                        && l.labels.contains(&Label::Unique)
                })
                .count() as i32,
            // In torpor too: controlled.
            cards::Per::TitledOfTarget => ctx.target.map_or(0, |t| {
                self.minions_of(t)
                    .filter(|&m| {
                        self.minions[m.index()].is_vampire()
                            && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }),
            cards::Per::OtherOwnTitled(class) => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        m != source
                            && self.minions[m.index()].is_vampire()
                            && class.matches(self.title_of(m))
                    })
                    .count() as i32
            }
            // Created vampires are not unique (rules-digest D5).
            cards::Per::OwnReadyUniqueInfernal => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.vampire().is_some_and(|c| c.unique) && self.is_infernal(m)
                    })
                    .count() as i32
            }
            cards::Per::OwnReadyTitled => {
                let owner = self.minions[source.index()].owner;
                self.minions_of(owner)
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.ready() && v.is_vampire() && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }
            // Contested ones are out of play.
            cards::Per::UniqueHuntingGroundsInPlay => self
                .cards
                .iter()
                .filter(|c| {
                    let l = &LIBRARY[c.card as usize];
                    c.present()
                        && !c.effect_only
                        && l.labels.contains(&Label::HuntingGround)
                        && l.labels.contains(&Label::Unique)
                })
                .count() as i32,
            cards::Per::ReadyTitledOfOthers => {
                let owner = self.minions[source.index()].owner;
                (0..self.minions.len())
                    .map(|i| MinionId(i as u32))
                    .filter(|&m| {
                        let v = &self.minions[m.index()];
                        v.owner != owner
                            && v.ready()
                            && v.is_vampire()
                            && self.title_of(m) != crate::crypt::Title::None
                    })
                    .count() as i32
            }
        }
    }

    /// Master phase actions `s` has left: `Seat::mpa`, and Anson's second
    /// one while unspent, read live (rules-qa 62.5); Rumors of Gehenna's
    /// chosen gets the same second one, not a third ("instead of one").
    pub fn mpa_left(&self, s: SeatId) -> u8 {
        let seat = &self.seats[s.index()];
        let rumors = self.in_play_layers().any(|l| {
            l.modifier == Modifier::TwoMasterPhaseActionsForChosen
                && self.cards[l.source.index()].against.contains(s)
        });
        let two = !seat.second_mpa_spent
            && (rumors
                || self.minions_of(s).any(|m| {
                    self.printed_mod(m, Stat::TwoMasterPhaseActions, PrintedCtx::default()) > 0
                }));
        seat.mpa + u8::from(two)
    }

    /// Stamp the minions that entered play since the last settle, and
    /// clear those out of play (`Minion::entered_at`).
    pub fn settle_entries(&mut self) {
        for i in 0..self.minions.len() {
            let v = &self.minions[i];
            if !v.in_play {
                self.minions[i].entered_at = 0;
                self.minions[i].was_contested = Unhashed(false);
            } else if v.entered_at == 0 {
                self.entry_clock += 1;
                self.minions[i].entered_at = self.entry_clock;
                self.minions[i].entered_turn = Unhashed(self.turn);
            }
        }
    }

    /// The pool a discard phase action to discard a card costs, over its
    /// action, by the card asking it: 1 for each Camarilla Threat in play,
    /// anyone's.
    pub fn discard_tolls(&self) -> Vec<(CardId, u8)> {
        self.in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::DiscardActionCostsPool(n) if n > 0 => Some((l.source, n)),
                _ => None,
            })
            .collect()
    }

    /// `s` is the Methuselah a Meddling of Semsith in play chose: no
    /// replacement during any minion phase.
    pub fn meddled(&self, s: SeatId) -> bool {
        self.in_play_layers().any(|l| {
            l.modifier == Modifier::NoReplaceInMinionPhaseForChosen
                && self.cards[l.source.index()].against.contains(s)
        })
    }

    /// The most pool `s` burns to a bleed (Protected Resources), if capped.
    pub fn bleed_burn_cap(&self, s: SeatId) -> Option<u8> {
        // An action's cap, whoever is bled (Contingency Planning).
        let action = self.layers.iter().filter(|l| l.scope == Scope::Action);
        self.controlled_layers(s)
            .chain(action)
            .filter_map(|l| match l.modifier {
                Modifier::BleedBurnCap(n) => Some(n),
                _ => None,
            })
            .min()
    }

    /// Spend a master phase action of `s`: the ordinary ones first, Anson's
    /// second one last (lost if he leaves the ready region first).
    pub fn spend_mpa(&mut self, s: SeatId) {
        let seat = &mut self.seats[s.index()];
        if seat.mpa > 0 {
            seat.mpa -= 1;
        } else {
            seat.second_mpa_spent = true;
        }
    }

    /// Discard phase actions printed on the seat's vampires (Sreelekha) and
    /// given by its cards (`ControllerDiscardPhaseActions`), read as the
    /// phase begins.
    pub fn printed_discard_actions(&self, s: SeatId) -> i32 {
        let cards: i32 = self
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::ControllerDiscardPhaseActions(n)
                    if self.card_controller(l.source) == s =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum();
        self.minions_of(s)
            .map(|m| self.printed_mod(m, Stat::DiscardPhaseActions, PrintedCtx::default()))
            .sum::<i32>()
            + cards
    }

    /// The card of `s` the pool of an infernal unlock goes onto (Ruins of
    /// Charizel).
    pub fn collects_infernal_unlock_pool(&self, s: SeatId) -> Option<CardId> {
        self.in_play_layers()
            .find(|l| {
                l.modifier == Modifier::CollectsInfernalUnlockPool
                    && self.card_controller(l.source) == s
                    && self.cards[l.source.index()].present()
            })
            .map(|l| l.source)
    }

    /// `s`'s ready vampires of `clan`.
    pub fn ready_of_clan(
        &self,
        s: SeatId,
        clan: Option<&'static str>,
    ) -> impl Iterator<Item = &Minion> {
        self.minions
            .iter()
            .filter(move |v| v.owner == s && v.ready() && v.is_vampire() && v.clan() == clan)
    }

    /// The votes `m` cast in the latest referendum, if since the active
    /// Methuselah's last turn (LSJ 20020429).
    pub fn cast_votes_lately(&self, m: MinionId) -> u8 {
        let live = self.seats.iter().filter(|s| !s.ousted).count() as u32;
        let (turn, votes) = &self.cast_votes;
        if self.turn.saturating_sub(*turn) >= live {
            return 0;
        }
        votes.iter().find(|v| v.0 == m).map_or(0, |v| v.1)
    }

    /// The blood `m` burns to attempt an action, a card's toll (Enrage),
    /// a directed one's (Kuta) or a bleed's too (Greater Curse).
    pub fn card_action_toll(&self, m: MinionId, directed: bool, bleed: bool) -> u8 {
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostActionToll(n) => n,
                Modifier::HostDirectedToll(n) if directed => n,
                Modifier::HostBleedToll(n) | Modifier::HostBleedTollBloodOnly(n) if bleed => n,
                _ => 0,
            })
            .sum()
    }

    /// No transfer moves blood to or from `seat`'s uncontrolled slot `i`:
    /// a card on it, or on its vampire banished there, bars them (Brainwash;
    /// LSJ 20010211).
    pub fn slot_transfers_barred(&self, seat: SeatId, i: usize) -> bool {
        let banished = self.seats[seat.index()].uncontrolled[i]
            .banished
            .as_ref()
            .map_or(&[][..], |b| &b.cards[..]);
        self.layers.iter().any(|l| {
            l.modifier == Modifier::NoTransfersOnSlot && {
                let c = &self.cards[l.source.index()];
                c.in_play && c.on_slot == Some((seat, i as u8)) || banished.contains(&l.source)
            }
        })
    }

    /// `seat`'s uncontrolled slot `i` has blood to give, by `transfers`.
    pub fn slot_gives_blood(&self, seat: SeatId, i: usize, transfers: bool) -> bool {
        self.seats[seat.index()].uncontrolled[i].counters > 0
            && !(transfers && self.slot_transfers_barred(seat, i))
    }

    /// Take `seat`'s uncontrolled slot `i` out of the region, with the cards
    /// on it, unhosted now; those on later slots follow their index down.
    /// Every removal goes through it: a slot taken otherwise leaves its
    /// cards on the next one.
    pub fn take_slot(&mut self, seat: SeatId, i: usize) -> (UncontrolledSlot, Vec<CardId>) {
        let slot = self.seats[seat.index()].uncontrolled.remove(i);
        let mut on = Vec::new();
        for (k, c) in self.cards.iter_mut().enumerate() {
            match c.on_slot {
                Some((r, j)) if c.in_play && r == seat && j as usize == i => {
                    c.on_slot = None;
                    on.push(CardId(k as u32));
                }
                Some((r, j)) if c.in_play && r == seat && j as usize > i => {
                    c.on_slot = Some((r, j - 1));
                }
                _ => {}
            }
        }
        (slot, on)
    }

    /// A vampire of `s`'s present and unlocked, holding replacements (Hagar
    /// Stone).
    pub fn has_unlocked_holder(&self, s: SeatId) -> bool {
        self.minions.iter().enumerate().any(|(i, v)| {
            v.owner == s
                && v.present()
                && !v.locked
                && self.printed_mod(
                    MinionId(i as u32),
                    Stat::HoldsReplacementsWhileUnlocked,
                    PrintedCtx::default(),
                ) > 0
        })
    }

    /// Hand size (rulebook "Drawing Cards"): seven, timed bonuses, printed
    /// ones and the layers of the seat's uncontested cards in play (spec
    /// §1.13.3: a contested location gives none).
    pub fn hand_size(&self, s: SeatId) -> usize {
        // Printed (André): one pass, not `printed_mod` per minion, as it is
        // read on every request; only ever `PrintedTo::Itself`.
        let printed: i32 = self
            .minions
            .iter()
            .enumerate()
            .filter(|(_, v)| v.owner == s && v.present())
            .filter_map(|(i, v)| cards::vampire_of(v).map(|d| (MinionId(i as u32), d)))
            .flat_map(|(m, d)| {
                d.printed
                    .iter()
                    .filter(|p| p.stat == Stat::HandSize)
                    .map(move |p| (m, p))
            })
            .filter(|(m, p)| {
                p.requires
                    .iter()
                    .all(|&r| self.printed_holds(r, *m, *m, PrintedCtx::default()))
            })
            .map(|(m, p)| p.n as i32 * self.printed_count(p.per, m, PrintedCtx::default()))
            .sum();
        // Tomaine: printed on the predator's vampires, the prey the target.
        let prey_ctx = PrintedCtx {
            target: Some(s),
            ..PrintedCtx::default()
        };
        let as_prey: i32 = (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&m| {
                let v = &self.minions[m.index()];
                v.owner != s
                    && v.present()
                    && cards::vampire_of(v)
                        .is_some_and(|d| d.printed.iter().any(|p| p.stat == Stat::PreyHandSize))
                    && self.prey(v.owner) == s
            })
            .map(|m| self.printed_mod(m, Stat::PreyHandSize, prey_ctx))
            .sum();
        // Servius Marius Pustula: printed on any vampire, each Methuselah
        // the target.
        let each: i32 = self
            .printers(Stat::EachMethuselahHandSize)
            .map(|(m, _, _)| self.printed_mod(m, Stat::EachMethuselahHandSize, prey_ctx))
            .sum();
        let seat = &self.seats[s.index()];
        let mut size =
            HAND_SIZE as i32 + seat.timed.total(TimedStat::HandSize) + printed + as_prey + each;
        // "While the employer is in combat, the opposing minion's
        // controller gets -1 hand size" (Raptor [ANI]).
        if let Some(pair) = self.combatants {
            for (i, &m) in pair.iter().enumerate() {
                if self.minions[pair[1 - i].index()].owner == s {
                    size -= self.combat_hand_penalty(m) as i32;
                }
                // Nar-Sheptha.
                if self.minions[m.index()].owner == s {
                    let n: u8 = sum_n!(self.hosted(m), Modifier::HandSizeInCombat);
                    size += n as i32;
                }
            }
        }
        for l in self.in_play_layers() {
            if let Modifier::HandSizeForChosen(n) = l.modifier {
                if self.cards[l.source.index()].against.contains(s) {
                    size += n as i32;
                }
            }
        }
        for l in self.controlled_layers(s) {
            match l.modifier {
                Modifier::HandSize(n) => size += n as i32,
                Modifier::HandSizeWhileBearer { n, who } => {
                    let ready = self.cards[l.source.index()]
                        .bearer()
                        .is_some_and(|m| self.minions[m.index()].ready() && who.is(self, m));
                    if ready {
                        size += n as i32;
                    }
                }
                Modifier::HandSizePerCounter => {
                    size += self.cards[l.source.index()].counters as i32
                }
                Modifier::HandSizePerCounterWhileBearerReady => {
                    let c = &self.cards[l.source.index()];
                    if c.bearer().is_some_and(|m| self.minions[m.index()].ready()) {
                        size += c.counters as i32
                    }
                }
                _ => {}
            }
        }
        // The Bitter and Sweet Story: every Methuselah, per whole VP.
        let vps = (seat.half_vps / 2) as i32;
        for l in self.in_play_layers() {
            if let Modifier::HandSizePerVp(n) = l.modifier {
                size += n as i32 * vps;
            }
        }
        size.max(0) as usize
    }

    /// Transfers seat `s` gets from cards in play (Information Highway).
    pub fn transfer_bonus(&self, s: SeatId) -> u8 {
        let printed: i32 = self
            .minions_of(s)
            .map(|m| self.printed_mod(m, Stat::Transfers, PrintedCtx::default()))
            .sum();
        let layers: u8 = sum_n!(self.controlled_layers(s), Modifier::Transfers);
        layers + printed.max(0) as u8
    }

    /// Blood `m`'s hunt gets from a base of `base` (the rulebook's 1, a
    /// card hunt's own), its bonuses and minuses added, at least 0.
    pub fn hunt_amount(&self, m: MinionId, base: u8) -> u8 {
        (base as i16 + self.hunt_bonus(m) as i16).clamp(0, u8::MAX as i16) as u8
    }

    /// Blood a hunt gains above the rulebook's 1 ("Sabbat vampires you
    /// control get +1 hunt", The Hungry Coyote; Foul Blood's -1).
    pub fn hunt_bonus(&self, m: MinionId) -> i8 {
        let owner = self.minions[m.index()].owner;
        // This action's (Hospital Food): only one action at a time.
        let action: i8 = self
            .layers
            .iter()
            .filter(|l| l.scope == Scope::Action)
            .map(|l| match l.modifier {
                Modifier::ActionHunt(n) => n,
                _ => 0,
            })
            .sum();
        action
            + (self
                .in_play_layers()
                .map(|l| match l.modifier {
                    Modifier::OwnSectHunt(sect, n)
                        if self.card_controller(l.source) == owner
                            && self.sect_of(m) == Some(sect) =>
                    {
                        n
                    }
                    Modifier::SectHuntPerHeld { sect, held } if self.sect_of(m) == Some(sect) => {
                        self.holds_count(m, held) + 1
                    }
                    Modifier::BearerHunt(n) if self.cards[l.source.index()].bearer() == Some(m) => {
                        n
                    }
                    // "This Nagaraja gets +1 hunt" (Ritual Scalpel): its
                    // current bearer's trait (rules-qa 9.1).
                    Modifier::Bearer {
                        stat: Stat::Hunt,
                        n,
                        who,
                        ..
                    } if self.cards[l.source.index()].bearer() == Some(m) && who.is(self, m) => {
                        n.max(0) as u8
                    }
                    Modifier::BearerHuntOncePerTurn(n)
                        if self.cards[l.source.index()].bearer() == Some(m)
                            && self.cards[l.source.index()].spent_turn != self.turn =>
                    {
                        n
                    }
                    _ => 0,
                })
                .sum::<u8>()
            // Printed "+1 hunt" (Ariadne).
            + self.printed_mod(m, Stat::Hunt, PrintedCtx::default()).max(0) as u8)
                as i8
    }

    /// Cards over hand size, discarded down at once (rulebook "Drawing
    /// Cards"; spec §6.8.1).
    pub fn hand_excess(&self, s: SeatId) -> usize {
        self.hand_load(s).saturating_sub(self.hand_size(s))
    }

    /// The cards counted against the hand size: the hand and the cards not
    /// replaced yet (spec §6.8.1).
    pub fn hand_load(&self, s: SeatId) -> usize {
        let seat = &self.seats[s.index()];
        seat.hand.len() + seat.held.total() + seat.held_in_play.len()
    }

    /// A rider's card and host predicates hold (a hostless card has no
    /// host predicate to fail).
    pub fn rider_holds(&self, r: &cards::Rider, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        !self.text_suppressed(id)
            && r.requires.iter().all(|&req| {
                self.rider_card_holds(req, id).unwrap_or_else(|| {
                    c.bearer()
                        .is_none_or(|h| cards::holds_for_host(req, self, h))
                })
            })
    }

    /// A rider's card predicate, read on its card `id` (`None`: not one).
    pub fn rider_card_holds(&self, req: Requirement, id: CardId) -> Option<bool> {
        let c = &self.cards[id.index()];
        Some(match req {
            Requirement::CountersAtLeast(n) => c.counters >= n,
            Requirement::CountersAtLeastHostBlood => c
                .host
                .is_some_and(|h| c.counters >= self.minions[h.index()].blood),
            Requirement::CopiesInPlayAtLeast(n) => self.copies_in_play(c.card).len() >= n as usize,
            Requirement::CountersAtMost(n) => c.counters <= n,
            Requirement::SuperiorVersion => c.mode > 0,
            Requirement::BasicVersion => c.mode == 0,
            Requirement::CardMode(n) => c.mode == n,
            Requirement::OneCopyPerTurn => true,
            // Journal of Hrorsh: not for the action that brought it in.
            Requirement::EnteredBeforeThisAction => c.entered_action != self.action_serial,
            Requirement::ActiveIsAgainst => c.against.contains(self.active),
            Requirement::OwnCopiesOutnumberOwnBlackHand => {
                let s = self.card_controller(id);
                let copies = self
                    .minions_of(s)
                    .filter(|&m| self.minions[m.index()].kind.ally_card() == Some(c.card))
                    .count();
                let black_hand = self
                    .minions_of(s)
                    .filter(|&m| self.minions[m.index()].is_vampire() && self.is_black_hand(m))
                    .count();
                copies > black_hand
            }
            Requirement::CardUnlockedAtTurnStart => self.unlocked_at_turn_start.0.contains(&id),
            Requirement::HasEdge => self.seats[self.card_controller(id).index()].has_edge,
            Requirement::EnteredBeforeThisTurn => c.entered < self.turn,
            // Dr. Marisa Fletcher, CDC: X read as the block is made.
            Requirement::ActingCapacityBelowCounters => self
                .acting
                .and_then(|m| self.capacity_by(m, self.card_controller(id)))
                .is_some_and(|cap| cap < c.counters),
            Requirement::NoMasterCardPlayed => {
                !self.seats[self.card_controller(id).index()].master_played
            }
            Requirement::ActiveControlsNonSect(sect) => self
                .minions_of(self.active)
                .any(|m| self.minions[m.index()].is_vampire() && self.sect_of(m) != Some(sect)),
            _ => return None,
        })
    }

    /// The riders on `hook` of every card in the arena, in play or not: the
    /// caller reads each card as it gets to it.
    pub fn card_riders(&self, hook: cards::Hook) -> Vec<(CardId, &'static cards::Rider)> {
        self.cards
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((CardId(i as u32), cards::lookup(c.card)?)))
            .flat_map(|(id, d)| {
                d.riders
                    .iter()
                    .filter(move |r| r.hook == hook)
                    .map(move |r| (id, r))
            })
            .collect()
    }

    /// Does minion `m` have a card in play of this kind on it?
    pub fn holds_a(&self, m: MinionId, h: Holding) -> bool {
        // A weapon turned face down is out of play (Kerrie, Dagger).
        self.cards
            .iter()
            .any(|c| c.in_play && !c.out_of_play && c.host == Some(m) && holding_matches(c.card, h))
    }

    /// How many unlocked cards of kind `h` minion `m` holds.
    pub fn holds_unlocked(&self, m: MinionId, h: Holding) -> u8 {
        self.cards
            .iter()
            .filter(|c| {
                c.in_play
                    && !c.out_of_play
                    && c.host == Some(m)
                    && !c.locked
                    && holding_matches(c.card, h)
            })
            .count() as u8
    }

    /// How many cards of kind `h` minion `m` holds.
    pub fn holds_count(&self, m: MinionId, h: Holding) -> u8 {
        self.cards
            .iter()
            .filter(|c| {
                c.in_play && !c.out_of_play && c.host == Some(m) && holding_matches(c.card, h)
            })
            .count() as u8
    }

    /// Contract `card` (in play or not) has chosen `m`: its chosen
    /// vampires, every Black Hand vampire (Shakar: the Hunt), or every
    /// vampire of a clan and sects (Haqim's Law: Judgment), read live.
    pub fn chosen_for_contract(&self, card: CardId, m: MinionId) -> bool {
        let c = &self.cards[card.index()];
        let v = &self.minions[m.index()];
        c.chosen.contains(&m)
            || cards::lookup(c.card).is_some_and(|d| {
                d.modes.iter().flat_map(|md| md.effects).any(|e| match *e {
                    cards::Effect::BlackHandChosenForContract => self.is_black_hand(m),
                    cards::Effect::ClanSectChosenForContract { clan, sects } => {
                        v.is_vampire()
                            && v.clan() == Some(clan)
                            && self.sect_of(m).is_some_and(|s| sects.contains(&s))
                    }
                    _ => false,
                })
            })
    }

    /// The Disciplines (or Flight) a card must require for `m` to use a
    /// maneuver or press from it, while hobbled (Target Leg).
    pub fn hobbled(&self, m: MinionId) -> Option<&'static [&'static str]> {
        self.minions[m.index()]
            .timed
            .iter()
            .find_map(|&(l, ..)| match l {
                cards::Lasting::Hobbled(tags) => Some(tags),
                _ => None,
            })
    }

    /// "A vampire can have only one" `card` (Wall of Filth, Pillars Fall,
    /// a delayed "put this card on …"): one of its name on minion `m`.
    pub fn holds_its_name(&self, m: MinionId, card: u16) -> bool {
        self.holds_a(
            m,
            Holding::Named(crate::library::LIBRARY[card as usize].name),
        )
    }

    /// Could `m` take equipment (or a retainer) `card` as well, no "only one X"
    /// limit reached by what it has or the cards `with` it in the same action,
    /// nor a superior Discipline the card bars (rules-qa 81.1)? A minion with
    /// no equipment still takes a locquipment, a location in play (The Beast,
    /// Leatherface of Detroit, through Vast Wealth: LSJ 20050315).
    pub fn can_hold(&self, m: MinionId, card: u16, with: &[u16]) -> bool {
        if (self.no_equipment(m) && cards::is_equipment_in_play(card))
            || (self.no_retainers(m) && LIBRARY[card as usize].types.contains(&CardType::Retainer))
            || self.ranged_barred(m, card)
        {
            return false;
        }
        let Some(def) = cards::lookup(card) else {
            return true;
        };
        // "Cannot be put on a vampire with superior X" stands for a move
        // too (rules-qa 81.1: kept where its other requirements are
        // ignored).
        let superior_barred = def
            .modes
            .iter()
            .filter_map(|mode| mode.target)
            .flat_map(|t| t.filter.iter())
            .any(|r| matches!(*r, Requirement::TargetNotSuperior(d) if self.discipline_level(m, d) >= 2));
        !superior_barred
            && def
                .modes
                .iter()
                .flat_map(|mode| mode.requires.iter())
                .all(|r| match *r {
                    Requirement::ActorWithout(h) => {
                        !self.holds_a(m, h) && !with.iter().any(|&w| holding_matches(w, h))
                    }
                    _ => true,
                })
    }

    /// `m` was equipped from hand outside an action this phase with a card
    /// of label `l` (`equipped_off_action`).
    pub fn equipped_off_action_with(&self, m: MinionId, l: crate::library::Label) -> bool {
        self.equipped_off_action
            .0
            .iter()
            .any(|&(x, c)| x == m && LIBRARY[c as usize].labels.contains(&l))
    }

    /// The unique card `id` arriving under `to` while `to` controls another
    /// copy of it: that contest with oneself burns it instead (rulebook
    /// "Contested Cards").
    pub fn contests_itself(&self, id: CardId, to: SeatId) -> bool {
        let card = self.cards[id.index()].card;
        LIBRARY[card as usize]
            .labels
            .contains(&crate::library::Label::Unique)
            && self.cards.iter().enumerate().any(|(j, o)| {
                j != id.index()
                    && o.present()
                    && LIBRARY[o.card as usize].name == LIBRARY[card as usize].name
                    && self.card_controller(CardId(j as u32)) == to
            })
    }

    /// Uncontested equipment on `m` (a locquipment in play is a location
    /// only, spec §1.3.1).
    pub fn equipment_on(&self, m: MinionId) -> Vec<CardId> {
        self.cards
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.present()
                    && c.host == Some(m)
                    && !cards::became(c.card, c.mode)
                    && (cards::CardFilter::EquipmentWithout(&[]).matches(c.card)
                        || cards::becomes_weapon(c.card))
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    /// How card `c` in play reduces its controller's costs, if it does.
    pub fn cost_source_of(&self, c: CardId) -> Option<cards::CostSource> {
        self.in_play_layers()
            .filter(|l| l.source == c)
            .find_map(|l| match l.modifier {
                Modifier::CostSource(k) => Some(k),
                _ => None,
            })
            .or_else(|| {
                (cards::is_investment(self.cards[c.index()].card)
                    && self.seat_printed(self.card_controller(c), Stat::InvestmentsPayEquip) > 0)
                    .then_some(cards::CostSource::Investment)
            })
    }

    /// What a master card targeting `m` costs `payer` more: its Secure
    /// Havens, whoever plays it (TOM 19951208-1), and Walker Grimes's pool
    /// to his own controller only (LSJ 20081124-1).
    pub fn master_surcharge_on(&self, m: MinionId, payer: SeatId) -> i32 {
        let own = if self.minions[m.index()].owner == payer {
            self.printed_mod(m, Stat::MasterTargetingCostsYou, PrintedCtx::default())
        } else {
            0
        };
        self.havens_on(m) as i32 + own.max(0)
    }

    /// The pool an effect unlocking `m`, or letting it block as if
    /// unlocked, costs its user more out of `m`'s controller's turn (Burden
    /// the Mind; copies add up).
    pub fn unlock_toll_on(&self, m: MinionId) -> i32 {
        if self.active == self.minions[m.index()].owner {
            return 0;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostUnlockToll(n) => i32::from(n),
                _ => 0,
            })
            .sum()
    }

    /// Secure Havens on `m`.
    pub fn havens_on(&self, m: MinionId) -> u8 {
        self.borne(m)
            .filter(|l| l.modifier == Modifier::Haven)
            .count() as u8
    }

    /// British Museum: what `m`'s equip with `card` costs less.
    pub fn equip_discount(&self, m: MinionId, card: u16) -> u8 {
        self.seat_equip_discount(self.minions[m.index()].owner, card)
    }

    /// `equip_discount` of the cards Methuselah `owner` controls.
    pub fn seat_equip_discount(&self, owner: SeatId, card: u16) -> u8 {
        // Therbold Realty: an equipment that is a location (LSJ 20080107).
        let location = if LIBRARY[card as usize].labels.contains(&Label::Location) {
            self.location_discount(owner)
        } else {
            0
        };
        if !cards::plain_equipment(card) {
            return location;
        }
        let plain: u8 = sum_n!(self.controlled_layers(owner), Modifier::PlainEquipDiscount);
        location + plain
    }

    /// The blood or pool locations cost `s` less (Therbold Realty).
    pub fn location_discount(&self, s: SeatId) -> u8 {
        sum_n!(self.controlled_layers(s), Modifier::LocationDiscount)
    }

    /// The cost of card `c` in play, pool or blood, less its controller's
    /// standing location reduction now (Therbold Realty; LSJ 20091124); 0
    /// with no fixed cost (rules-qa 126.7).
    pub fn location_cost(&self, c: CardId) -> u8 {
        let lib = &LIBRARY[self.cards[c.index()].card as usize];
        let off = self.location_discount(self.card_controller(c));
        match (lib.pool_cost, lib.blood_cost) {
            (crate::library::Cost::Fixed(p), _) => p.saturating_sub(off),
            (_, crate::library::Cost::Fixed(b)) => b.saturating_sub(off),
            _ => 0,
        }
    }

    /// A Mithraic Mysteries member: a Mithraic Cultist on it.
    pub fn mithraic_member(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::MithraicMember)
    }

    /// /Mithras/, or a Mithraic Mysteries member.
    pub fn is_mithraic(&self, m: MinionId) -> bool {
        self.minions[m.index()].name() == "Mithras" || self.mithraic_member(m)
    }

    /// Votes the host's cards give it (Mithraic Cultist: "+1 vote while you
    /// control /Mithras/").
    pub fn host_votes(&self, m: MinionId) -> i32 {
        let owner = self.minions[m.index()].owner;
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostVotesWhileControlling { name, n }
                    if self
                        .minions_of(owner)
                        .any(|o| self.minions[o.index()].name() == name) =>
                {
                    n as i32
                }
                Modifier::HostVotesPerOwnBlackHand => self
                    .minions_of(owner)
                    .filter(|&o| self.minions[o.index()].ready() && self.is_black_hand(o))
                    .count() as i32,
                // Ephor: "this Ventrue gets +1 vote"; Bloodbath: unless
                // titled, read live (LSJ 19970224).
                Modifier::Bearer {
                    stat: Stat::Votes,
                    n,
                    who,
                    ..
                } if who.is(self, m) => n as i32,
                _ => 0,
            })
            .sum::<i32>()
            + self
                .borne(m)
                .filter(|l| {
                    matches!(l.modifier, Modifier::HostVotePerThree(s) if self.sect_of(m) == Some(s))
                })
                .count() as i32
                / 3
    }

    /// Charisma on `m`, Erichtho's text: its recruit ally action with
    /// `card` costs this much less.
    pub fn recruit_discount(&self, m: MinionId, card: u16, mode: u8) -> u8 {
        let ctx = PrintedCtx {
            card: Some((card, mode)),
            ..PrintedCtx::default()
        };
        let printed = self.printed_mod(m, Stat::ActionRecruitCostOff, ctx).max(0) as u8;
        let charisma: u8 = sum_n!(self.borne(m), Modifier::HostRecruitDiscount);
        charisma + printed
    }

    /// Optional maneuvers each combat for `m` from clan-wide layers
    /// (Brujah Debate).
    pub fn clan_combat_maneuvers(&self, m: MinionId) -> u8 {
        let clan = self.minions[m.index()].clan();
        self.in_play_layers()
            .filter(|l| matches!(l.modifier, Modifier::ClanCombatManeuver(c) if clan == Some(c)))
            .count() as u8
    }

    /// `m`'s clan and sect override once the card `gone` no longer sets it:
    /// the latest other Feral Spirit on it, else none (Derange's, set as
    /// played, is not kept under another).
    pub(crate) fn override_without(
        &self,
        m: MinionId,
        gone: CardId,
    ) -> Option<(&'static str, Sect, CardId)> {
        (0..self.cards.len()).rev().find_map(|o| {
            let x = &self.cards[o];
            if o == gone.index() || !x.in_play || x.host != Some(m) {
                return None;
            }
            let mode = cards::lookup(x.card)?.modes.get(x.mode as usize)?;
            mode.effects.iter().find_map(|e| match *e {
                cards::Effect::TargetClanAndSect { clan, sect } => {
                    Some((clan, sect, CardId(o as u32)))
                }
                _ => None,
            })
        })
    }

    /// The normal damage points `m` mends for each blood: 1, or its cards'
    /// best rate (Regenerative Blood).
    pub fn heal_per_blood(&self, m: MinionId) -> u8 {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostHealsPerBlood { n, who } if who.is(self, m) => Some(n),
                _ => None,
            })
            .fold(1, u8::max)
    }

    /// The votes `m`'s cards give it in referendums it calls, while it
    /// meets their trait (Fee Stake: Boston's clans, Ancestor Spirit's
    /// Laibon; rules-qa 9.1).
    pub fn calling_votes(&self, m: MinionId) -> i32 {
        self.borne(m)
            .filter(|l| {
                matches!(l.modifier, Modifier::HostVoteWhenCalling(bs)
                    if bs.iter().any(|b| b.is(self, m)))
            })
            .count() as i32
    }

    /// The votes `m`'s cards give it in a referendum `caller` called, while
    /// both are of the card's clan and `m` untitled (Skaald).
    pub fn caller_clan_votes(&self, m: MinionId, caller: Option<MinionId>) -> i32 {
        let clan = self.minions[m.index()].clan();
        let caller_clan = caller.and_then(|c| self.minions[c.index()].clan());
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::HostVotesWhenCallerOfClan { clan: c, n }
                    if clan == Some(c)
                        && caller_clan == Some(c)
                        && self.title_of(m) == crate::crypt::Title::None =>
                {
                    i32::from(n)
                }
                // Emergency Powers: a political action's referendum.
                Modifier::HostVotesPerGehennaInPolitics if caller.is_some() => {
                    self.gehenna_in_play() as i32
                }
                // Aura of Invincibility: in referendums it calls.
                Modifier::HostVotesPerCounterWhenCalling if caller == Some(m) => {
                    i32::from(self.cards[l.source.index()].counters)
                }
                // Paragon: in referendums called by younger vampires.
                Modifier::HostVotesWhenCallerYounger(n)
                    if caller.is_some_and(|c| {
                        self.minions[c.index()].is_vampire() && self.younger_than(c, m)
                    }) =>
                {
                    i32::from(n)
                }
                _ => 0,
            })
            .sum()
    }

    /// The layers reading who a bleed is against (Tier of Souls [ANI],
    /// Aranthebes, The Immortal) and Hexaped's link counters (`link_bonus`),
    /// for `m` bleeding `target`.
    pub fn bleed_against_mod(&self, m: MinionId, target: SeatId) -> i32 {
        self.in_play_layers()
            .map(|l| {
                let c = &self.cards[l.source.index()];
                let controller = self.card_controller(l.source);
                match l.modifier {
                    Modifier::HostBleedAgainstPrey(n)
                        if c.bearer() == Some(m) && target == self.prey(controller) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstRemembered(n)
                        if c.bearer() == Some(m) && c.against.contains(target) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstController(n)
                        if c.bearer() == Some(m) && target == controller =>
                    {
                        n as i32
                    }
                    Modifier::VampiresBleedAgainstHostController { n, who }
                        if self.minions[m.index()].is_vampire()
                            && who.is(self, m)
                            && c.host
                                .is_some_and(|h| self.minions[h.index()].owner == target) =>
                    {
                        n as i32
                    }
                    Modifier::HostBleedAgainstSeatWithReadySect { sect, n, who }
                        if c.bearer() == Some(m)
                            && who.is(self, m)
                            && self.minions_of(target).any(|t| {
                                let v = &self.minions[t.index()];
                                v.ready() && v.is_vampire() && self.sect_of(t) == Some(sect)
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::BearerBleedAgainstByController(n)
                        if c.bearer() == Some(m)
                            && c.by.is_some_and(|b| {
                                let v = &self.minions[b.index()];
                                v.in_play && v.owner == target
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::OwnBleedWhilePreyTorpor(n)
                        if self.minions[m.index()].owner == controller
                            && self.minions[m.index()].is_vampire()
                            && self.minions_of(self.prey(controller)).any(|t| {
                                self.minions[t.index()].is_vampire()
                                    && self.minions[t.index()].in_torpor
                            }) =>
                    {
                        n as i32
                    }
                    Modifier::CircleBleedWhileHostTorpid
                        if c.host.is_some_and(|h| {
                            self.minions[h.index()].in_torpor
                                && self.minions[h.index()].owner == target
                        }) && c.chosen_circle.is_some()
                            && self.minions[m.index()].clan() == Some("Blood Brother")
                            && self.minions[m.index()].circle() == c.chosen_circle =>
                    {
                        1
                    }
                    Modifier::ClanBleedPerPreyTorpor { clan, min }
                        if self.minions[m.index()].owner == controller
                            && target == self.prey(controller)
                            && self.minions[m.index()].clan() == Some(clan)
                            && self.capacity_of(m).is_some_and(|cap| cap >= min) =>
                    {
                        self.minions_of(target)
                            .filter(|&t| {
                                self.minions[t.index()].is_vampire()
                                    && self.minions[t.index()].in_torpor
                            })
                            .count() as i32
                    }
                    // Unholy Penance [PRE]: "the striking vampire", against
                    // the attached minion's controller.
                    Modifier::ByBleedAgainstHostController(n)
                        if c.by == Some(m)
                            && self.minions[m.index()].is_vampire()
                            && c.host
                                .is_some_and(|h| self.minions[h.index()].owner == target) =>
                    {
                        n as i32
                    }
                    Modifier::YoungBleedAgainstController { max, n }
                        if !c.locked
                            && target == controller
                            && self.minions[m.index()].is_vampire()
                            // Orun's for this card of another Methuselah's
                            // (LSJ 20051110).
                            && self.capacity_by(m, controller).is_some_and(|cap| cap <= max) =>
                    {
                        n as i32
                    }
                    _ => 0,
                }
            })
            .sum::<i32>()
            + self.link_bonus(m, target)
    }

    /// Hexaped: the link counters on `target` naming `m`, +1 bleed and +1
    /// stealth each as `m` bleeds `target`.
    pub fn link_bonus(&self, m: MinionId, target: SeatId) -> i32 {
        self.seats[target.index()]
            .links
            .0
            .iter()
            .filter(|&&x| x == m)
            .count() as i32
    }

    /// The stealth the cards on `m` give it bleeding `target`, the
    /// controller of the minion that played each, read live (Darksight).
    pub fn bleed_stealth_against(&self, m: MinionId, target: SeatId) -> i32 {
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::BearerStealthBleedingPlayer(n)
                    if self.cards[l.source.index()].by.is_some_and(|b| {
                        let v = &self.minions[b.index()];
                        v.in_play && v.owner == target
                    }) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// What the cards in play on `m` add to `stat` during its action of
    /// `kind` (`Modifier::Bearer`).
    pub fn bearer_mod(&self, m: MinionId, stat: Stat, kind: ActionKind) -> i32 {
        self.bearer_mod_in(m, stat, kind, false)
    }

    /// As `bearer_mod`, during an action a card may make a hunt (Unlicensed
    /// Taxicab "during hunt … actions"; rules-qa 72.4).
    pub fn bearer_mod_in(&self, m: MinionId, stat: Stat, kind: ActionKind, card_hunt: bool) -> i32 {
        self.bearer_mods(m, stat, kind, card_hunt)
            .map(|(_, n)| n)
            .sum()
    }

    /// The extra blood other Methuselahs' actions targeting `m` cost `seat`
    /// through the cards on it (Chanjelin Ward), or printed on it (Étienne
    /// Fauberge).
    pub fn targeted_surcharge(&self, m: MinionId, seat: SeatId) -> u8 {
        let printed = if self.minions[m.index()].owner != seat {
            self.printed_mod(m, Stat::DirectedCostsBlood, PrintedCtx::default())
                .max(0) as u8
        } else {
            0
        };
        printed
            + self
                .borne(m)
                .map(|l| match l.modifier {
                    Modifier::TargetedCostsBlood(n) if self.card_controller(l.source) != seat => n,
                    _ => 0,
                })
                .sum::<u8>()
    }

    /// The extra blood or life other Methuselahs' monsters' actions
    /// targeting `m` cost `seat`, and the card asking it (Lock).
    pub fn targeted_monster_surcharge(&self, m: MinionId, seat: SeatId) -> Option<(u8, CardId)> {
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::TargetedCostsMonsters(n) if self.card_controller(l.source) != seat => {
                Some((n, l.source))
            }
            _ => None,
        })
    }

    /// What `m` burns as it attempts an action or a block, the card asking
    /// it, and whether only a monster burns (Lock; Art's Traumatic Essence
    /// any minion).
    pub fn attempt_burn(&self, m: MinionId) -> Vec<(u8, CardId, bool)> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostBurnsToAttempt(n) => Some((n, l.source, true)),
                Modifier::HostBurnsOnAttempt(n) => Some((n, l.source, false)),
                _ => None,
            })
            .collect()
    }

    /// Can `actor` perform an action directed at `m` (Shadow Cloak [OBL],
    /// Secure Haven, Veneficti)?
    pub fn may_direct_at(&self, actor: MinionId, m: MinionId) -> bool {
        // Secure Haven: "cannot be the target of other Methuselahs'
        // actions" (the caller reads only another Methuselah's minions).
        if self.havens_on(m) > 0
            && self.minions[actor.index()].owner != self.minions[m.index()].owner
        {
            return false;
        }
        // Chanjelin Ward: an ally pays no blood (73.5), and a payment not
        // had is not offered (D3).
        if self.minions[actor.index()].is_ally()
            && self.targeted_surcharge(m, self.minions[actor.index()].owner) > 0
        {
            return false;
        }
        self.borne(m).all(|l| match l.modifier {
            Modifier::NotDirectedAt => false,
            Modifier::DirectedOnlyBy(ds) => ds.iter().any(|d| self.has_discipline(actor, d)),
            Modifier::UntargetableByOthersWhileReady => {
                !self.minions[m.index()].ready()
                    || self.minions[actor.index()].owner == self.minions[m.index()].owner
            }
            // Veneficti: "cannot be the target of a directed action
            // performed by an ally or a vampire with capacity 6 or less".
            Modifier::NotDirectedByAllyOrCapacityAtMost(n) => {
                !self.minions[actor.index()].is_ally()
                    && self
                        .capacity_by(actor, self.card_controller(l.source))
                        .is_none_or(|c| c > n)
            }
            _ => true,
        })
    }

    /// Cards on `m` whose counter burns instead of its unlocking as normal
    /// (Touch of Oblivion).
    pub fn counter_instead_of_unlock(&self, m: MinionId) -> Vec<CardId> {
        self.borne(m)
            .filter(|l| l.modifier == Modifier::CounterInsteadOfUnlock)
            .map(|l| l.source)
            .collect()
    }

    /// The discount on `rescuer`'s rescue of `target` (Adelino Da Silva, Doc
    /// Martina) and the blood gained on success (Saulot's Healing Touch).
    pub fn rescue_discount(&self, rescuer: MinionId, target: MinionId) -> (u8, u8) {
        let clan = self.minions[target.index()].clan();
        let printed = self
            .printed_mod(
                rescuer,
                Stat::RescueDiscount,
                PrintedCtx {
                    opponent: Some(target),
                    ..PrintedCtx::default()
                },
            )
            .max(0) as u8;
        self.borne(rescuer)
            .fold((printed, 0), |(d, g), l| match l.modifier {
                Modifier::RescueDiscount { not_clan, n, gain }
                    if not_clan.is_none() || clan != not_clan =>
                {
                    (d + n, g + gain)
                }
                _ => (d, g),
            })
    }

    /// As `bearer_mod`, with no equipment increasing it, reductions still
    /// applying (Camera Phone grants its own +1 with the action).
    pub fn bearer_mod_without_equipment_increase(
        &self,
        m: MinionId,
        stat: Stat,
        kind: ActionKind,
    ) -> i32 {
        self.bearer_mods(m, stat, kind, false)
            .map(|(card, n)| {
                let equipment = cards::is_equipment_in_play(card);
                if equipment {
                    n.min(0)
                } else {
                    n
                }
            })
            .sum()
    }

    /// Does a clan-wide layer from `source` reach `m`?
    fn clan_stat_reaches(
        &self,
        source: CardId,
        m: MinionId,
        clan: &str,
        own: bool,
        titled: crate::cards::Titled,
    ) -> bool {
        self.minions[m.index()].clan() == Some(clan)
            && (!own || self.minions[m.index()].owner == self.card_controller(source))
            && titled.reaches(self.title_of(m))
    }

    /// Votes the clan-wide layers give `m` (New Carthage: "titled Brujah get
    /// +1 vote, Ventrue get -1 vote"), outside a political action's
    /// referendum (`clan_votes_in`).
    pub fn clan_votes(&self, m: MinionId) -> i32 {
        self.clan_votes_in(m, false)
    }

    /// `clan_votes` in a referendum, `political` a political action's.
    pub fn clan_votes_in(&self, m: MinionId, political: bool) -> i32 {
        // "Gets n votes": the copies not adding (LSJ 20010819).
        let set = self
            .in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::ClanVotesSet { clan, n, titled }
                    if self.minions[m.index()].clan() == Some(clan)
                        && titled.reaches(self.title_of(m)) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .max()
            .unwrap_or(0);
        set + self
            .in_play_layers()
            .map(|l| match l.modifier {
                // Netted with its other votes (LSJ 20020507), in a political
                // action's referendum only (LSJ 20040518).
                Modifier::TitleStat {
                    titled,
                    stat: Stat::Votes,
                    n,
                    during,
                } if (during.is_empty()
                    || political && during.contains(&crate::decision::ActionKind::Political))
                    && self.minions[m.index()].is_vampire()
                    && titled.reaches(self.title_of(m)) =>
                {
                    n as i32
                }
                // "During political actions" (Ventrue Directorate
                // Assembly): a political action's referendum only.
                Modifier::ClanStat {
                    clan,
                    stat: Stat::Votes,
                    n,
                    own,
                    titled,
                    during,
                } if (during.is_empty()
                    || political && during.contains(&crate::decision::ActionKind::Political))
                    && self.clan_stat_reaches(l.source, m, clan, own, titled) =>
                {
                    n as i32
                }
                Modifier::ClanVotesUnlockedOrActing { clan, n } => {
                    let up =
                        |x: MinionId| !self.minions[x.index()].locked || self.acting == Some(x);
                    let host = self.cards[l.source.index()].host;
                    // "While this Daughter of Cacophony …": her clan read
                    // live (rules-qa 9.1).
                    let on = host.is_some_and(|h| {
                        let v = &self.minions[h.index()];
                        v.present() && up(h) && v.clan() == Some(clan)
                    });
                    if on && self.minions[m.index()].clan() == Some(clan) && up(m) {
                        n as i32
                    } else {
                        0
                    }
                }
                _ => 0,
            })
            .sum::<i32>()
    }

    /// No effect may begin a new combat with `m` (Left for Dead: "as he is
    /// not ready", LSJ 20020509; Heaven's Gate).
    pub fn barred_from_new_combat(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::HostBarredFromNewCombat) || self.sidelined(m)
    }

    /// `m` cannot enter or be in combat, nor block, this turn (Heaven's
    /// Gate).
    pub fn sidelined(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .timed
            .iter()
            .any(|&(l, ..)| l == crate::cards::Lasting::Sidelined)
    }

    /// `m` blocked and is in the combat its block began, bearing Haven
    /// Affinity's modifier: its combat cards at superior.
    pub fn blocker_plays_superior_combat(&self, m: MinionId) -> bool {
        self.block_combatant.0 == Some(m)
            && self.combatants.is_some()
            && self.bears(m, Modifier::BlockerPlaysSuperiorCombat)
    }

    /// `m` plays cards requiring Discipline tag `t` (either level) as
    /// though superior, by a card on it naming that Discipline (Infernal
    /// Pact).
    pub fn plays_chosen_as_superior(&self, m: MinionId, t: &str) -> bool {
        self.borne(m).any(|l| {
            l.modifier == Modifier::BearerPlaysChosenAsSuperior
                && self.cards[l.source.index()]
                    .discipline
                    .is_some_and(|d| d.eq_ignore_ascii_case(t))
        })
    }

    /// `m` plays `via` through Inceptor and `card`'s mode `mi` (the card it
    /// brings in) requires only Disciplines `via` prints: met too (LSJ
    /// 20080205-2, as Ananasi's Raven Spy).
    pub fn stored_name_brings(&self, m: MinionId, via: u16, card: u16, mi: usize) -> bool {
        let tags = LIBRARY[card as usize].modes[cards::library_mode(card, mi)].tags;
        self.plays_stored_name(m, via)
            && !tags.is_empty()
            && tags.iter().all(|t| {
                LIBRARY[via as usize]
                    .modes
                    .iter()
                    .any(|md| md.tags.iter().any(|v| v.eq_ignore_ascii_case(t)))
            })
    }

    /// An action of `to` is under way, by its acting minion: a control
    /// change to `to` now is its steal (Sound of a Breaking Oath).
    pub fn stealing_action(&self, to: SeatId) -> Option<MinionId> {
        self.acting.filter(|&a| self.minions[a.index()].owner == to)
    }

    /// `m` bears a card letting it play copies of `card` as if it had the
    /// Discipline (`Modifier::BearerPlaysStoredNamesAsIf`: Inceptor).
    pub fn plays_stored_name(&self, m: MinionId, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.borne(m).any(|l| {
            l.modifier == Modifier::BearerPlaysStoredNamesAsIf
                && self.cards[l.source.index()]
                    .stored
                    .iter()
                    .any(|&c| LIBRARY[c as usize].name == name)
        })
    }

    /// `m` plays cards requiring Discipline tag `t` as if it had that level
    /// (Shared Strength), not having it for any other reader.
    pub fn lasting_plays_as(&self, m: MinionId, t: &str) -> bool {
        self.minions[m.index()].timed.iter().any(|&(l, ..)| {
            matches!(l, crate::cards::Lasting::PlaysDisciplineAs { discipline, superior }
                if discipline.eq_ignore_ascii_case(t)
                    && (superior || t.chars().all(|c| c.is_ascii_lowercase())))
        })
    }

    pub fn basic_plays_superior_combat(&self, d: &str) -> bool {
        self.in_play_layers().any(|l| {
            matches!(l.modifier, Modifier::BasicPlaysSuperiorCombat(g) if g.eq_ignore_ascii_case(d))
        })
    }

    /// Stealth `m` gets on an action requiring Discipline `req` (Tremere
    /// Convocation: Tremere vampires, Blood Sorcery; Marijava Ghoul: its
    /// bearer, Presence).
    pub fn discipline_action_stealth(&self, m: MinionId, req: impl Fn(&str) -> bool) -> i32 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ClanStealthOnActionsRequiring {
                    clan,
                    discipline,
                    n,
                } if self.minions[m.index()].is_vampire()
                    && self.minions[m.index()].clan() == Some(clan)
                    && req(discipline) =>
                {
                    n as i32
                }
                Modifier::BearerStealthOnActionsRequiring {
                    disciplines,
                    n,
                    who,
                } if self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m)
                    && disciplines.iter().any(|d| req(d)) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// The counters card `id` can still take: its printed cap less those on
    /// it (Inveraray, Scotland), else no limit.
    pub fn counter_room(&self, id: CardId) -> u8 {
        let c = &self.cards[id.index()];
        cards::lookup(c.card)
            .and_then(|d| {
                d.modes
                    .iter()
                    .flat_map(|m| m.effects)
                    .find_map(|e| match e {
                        cards::Effect::CountersCap(n) => Some(n.saturating_sub(c.counters)),
                        _ => None,
                    })
            })
            .unwrap_or(u8::MAX)
    }

    /// Watchtower: The Wolves Feed on Black Hand `m`.
    pub fn black_hand_stealth(&self, m: MinionId) -> i32 {
        if !self.is_black_hand(m) {
            return 0;
        }
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::BlackHandStealth(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    /// An Anarch Manifesto on Anarch `m`: its stealth on an action that
    /// requires an Anarch.
    pub fn anarch_action_stealth(&self, m: MinionId) -> i32 {
        if self.sect_of(m) != Some(crate::crypt::Sect::Anarch) {
            return 0;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::StealthOnAnarchActions(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    /// Strength `m` gets in combat with `foe` from the cards `foe` bears
    /// (An Anarch Manifesto) and its own against `foe`'s sect (The Black
    /// Beast).
    pub fn strength_against(&self, m: MinionId, foe: MinionId) -> i32 {
        let v = &self.minions[m.index()];
        // The Black Beast: against a vampire of the sect, read live.
        let vs_sect: i32 = if self.minions[foe.index()].is_vampire() {
            self.borne(m)
                .map(|l| match l.modifier {
                    Modifier::BearerStrengthVsSect { sect, n } if self.sect_in(foe, &[sect]) => {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        // Vendetta: a vampire of the clan against its bearer.
        let vs_bearer: i32 = if v.is_vampire() {
            self.borne(foe)
                .map(|l| match l.modifier {
                    Modifier::ClanStrengthVsBearer { clan, n } if v.clan() == Some(clan) => {
                        n as i32
                    }
                    _ => 0,
                })
                .sum()
        } else {
            0
        };
        // Mark of Damnation: any minion against its bearer.
        let vs_marked: i32 = self
            .borne(foe)
            .map(|l| match l.modifier {
                Modifier::BearersOpponents { strength, .. } => strength as i32,
                _ => 0,
            })
            .sum();
        let vs_sect = vs_sect + vs_bearer + vs_marked;
        if !v.is_vampire()
            || self.title_of(m) == crate::crypt::Title::None
            || self.sect_of(m) == Some(crate::crypt::Sect::Anarch)
        {
            return vs_sect;
        }
        vs_sect
            + self
                .borne(foe)
                .map(|l| match l.modifier {
                    Modifier::TitledNonAnarchStrengthVsBearer(n) => n as i32,
                    _ => 0,
                })
                .sum::<i32>()
    }

    /// What the cards in play on `m` add to `stat` whatever the action, or
    /// with none: an ally's own combat traits (Muddled Vampire Hunter's first
    /// strike, Wendell Delburton's melee damage).
    pub fn bearer_always(&self, m: MinionId, stat: Stat) -> i32 {
        self.in_play_layers()
            .filter_map(|l| match l.modifier {
                Modifier::Bearer {
                    stat: s,
                    n,
                    during: &[],
                    who,
                } if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m) =>
                {
                    Some(n as i32)
                }
                _ => None,
            })
            .sum()
    }

    /// The bearer modifiers of the cards in play on minion `m` for `stat`
    /// during its action of `kind`, with the card each comes from.
    pub(crate) fn bearer_mods(
        &self,
        m: MinionId,
        stat: Stat,
        kind: ActionKind,
        card_hunt: bool,
    ) -> impl Iterator<Item = (u16, i32)> + '_ {
        let during_reads = move |during: &[ActionKind]| {
            during.is_empty()
                || during.contains(&kind)
                || crate::actions::is_hunt(kind, card_hunt) && during.contains(&ActionKind::Hunt)
        };
        self.in_play_layers().filter_map(move |l| match l.modifier {
            Modifier::Bearer {
                stat: s,
                n,
                during,
                who,
            } if s == stat
                && self.cards[l.source.index()].bearer() == Some(m)
                && during_reads(during)
                && who.is(self, m)
                && !(cards::is_equipment_in_play(self.cards[l.source.index()].card)
                    && self.bears(m, Modifier::BearerCannotUseEquipment)) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::SectHuntPerHeld { sect, held }
                if stat == Stat::Stealth
                    && crate::actions::is_hunt(kind, card_hunt)
                    && self.sect_of(m) == Some(sect) =>
            {
                Some((
                    self.cards[l.source.index()].card,
                    self.holds_count(m, held) as i32,
                ))
            }
            // A card hunt is a hunt (Decompose; rules-digest D17).
            Modifier::BearerOnNonHunt { stat: s, n }
                if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && !crate::actions::is_hunt(kind, card_hunt) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::ChosenStat { stat: s, n }
                if s == stat && self.cards[l.source.index()].chosen.contains(&m) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::BearerPerCounter { stat: s, who }
                if s == stat
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && who.is(self, m) =>
            {
                let c = &self.cards[l.source.index()];
                Some((c.card, c.counters as i32))
            }
            Modifier::SubtypeStat { label, stat: s, n }
                if s == stat && self.has_subtype(m, label) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::OwnMinionsStat {
                stat: s,
                n,
                vampires,
                during,
            } if s == stat
                && self.minions[m.index()].owner == self.card_controller(l.source)
                && (!vampires || self.minions[m.index()].is_vampire())
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::SectStat {
                sect,
                stat: s,
                n,
                during,
            } if s == stat
                && self.minions[m.index()].is_vampire()
                && self.sect_of(m) == Some(sect)
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            Modifier::EveryMinionStat { stat: s, n, during }
                if s == stat && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            // Every minion of the clan (Week of Nightmares: "Ravnos get
            // +1 bleed and +1 strength").
            Modifier::ClanStat {
                clan,
                stat: s,
                n,
                own,
                titled,
                during,
            } if s == stat
                && self.clan_stat_reaches(l.source, m, clan, own, titled)
                && during_reads(during) =>
            {
                Some((self.cards[l.source.index()].card, n as i32))
            }
            _ => None,
        })
    }

    /// Damage the retainers on minion `m` inflict on its opponent each
    /// round during normal strike resolution (`Modifier::RetainerDamage` /
    /// `Modifier::RetainerDamageWhen`).
    pub fn retainer_damage(&self, m: MinionId) -> u8 {
        self.hosted(m)
            .map(|l| match l.modifier {
                cards::Modifier::RetainerDamage(n) => n,
                cards::Modifier::RetainerDamageWhen { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    /// "While Ashur-uballit is ready, zombies (allies and retainers) you
    /// recruit or employ get +1 starting life": the seat's vampires' bonus.
    pub fn zombie_life_bonus(&self, seat: SeatId) -> u8 {
        self.minions_of(seat)
            .map(|m| self.printed_mod(m, Stat::ZombieStartingLife, PrintedCtx::default()))
            .sum::<i32>()
            .max(0) as u8
    }

    /// Life an ally or retainer labeled `entrant` gets as it enters play,
    /// from every vampire in play (Carmine Giovanni: "Wraiths come into
    /// play with 1 additional life", in torpor too, LSJ 20011022).
    pub fn entrant_life_bonus(&self, entrant: &'static [Label]) -> u8 {
        let ctx = PrintedCtx {
            entrant,
            ..PrintedCtx::default()
        };
        self.printers(Stat::EntrantLife)
            .map(|(m, _, _)| self.printed_mod(m, Stat::EntrantLife, ctx))
            .sum::<i32>()
            .max(0) as u8
    }

    /// "This vampire cannot recruit allies or employ retainers" on `m`
    /// (Depravity).
    pub fn cannot_recruit_or_employ(&self, m: MinionId) -> bool {
        self.borne(m)
            .any(|l| matches!(l.modifier, Modifier::HostCannotRecruitOrEmploy))
    }

    /// The `RetainerDamageClose` damage of `l` for its employer `m`
    /// against `opposing`, its condition read live.
    pub fn retainer_damage_close(&self, l: &Layer, m: MinionId, opposing: MinionId) -> u8 {
        match l.modifier {
            Modifier::RetainerDamageClose { n, when }
                if when.who.is(self, m) && (!when.vs_acting || self.acting == Some(opposing)) =>
            {
                n
            }
            _ => 0,
        }
    }

    /// Optional presses `m` gets each combat against `opponent`: printed,
    /// its own (Serhat Gunde) or its opponent's (Andy), from the cards on it
    /// (Dread Mastiff [ANI]) and from those choosing it (Bloodlust).
    pub fn combat_presses_of(&self, m: MinionId, opponent: MinionId) -> u8 {
        let ctx = PrintedCtx {
            opponent: Some(opponent),
            ..PrintedCtx::default()
        };
        let printed = self.printed_mod(m, Stat::CombatPress, ctx).max(0) as u8;
        let hosted: u8 = sum_n!(self.borne(m), Modifier::HostCombatPress);
        // Bloodlust: each chosen minion.
        let chosen: u8 = self
            .in_play_layers()
            .map(|l| match l.modifier {
                Modifier::ChosenStat {
                    stat: Stat::CombatPress,
                    n,
                } if self.cards[l.source.index()].chosen.contains(&m) => n.max(0) as u8,
                _ => 0,
            })
            .sum();
        let sect = self.sect_of(opponent);
        let vs = self
            .borne(m)
            .filter(|l| matches!(l.modifier, Modifier::HostCombatPressVsSect(s) if Some(s) == sect))
            .count() as u8;
        printed + hosted + vs + chosen
    }

    /// Optional presses to continue `m` gets each combat against
    /// `opponent` (Mark of Damnation on it).
    pub fn continue_presses_vs(&self, opponent: MinionId) -> u8 {
        self.borne(opponent)
            .map(|l| match l.modifier {
                Modifier::BearersOpponents {
                    continue_presses, ..
                } => continue_presses,
                _ => 0,
            })
            .sum()
    }

    /// The mandatory presses `m`'s cards give it each combat, only usable to
    /// continue in the first round (Talbot's Chainsaw).
    pub fn first_round_presses_of(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::HostFirstRoundMandatoryPress)
    }

    /// What `viewer` legally knows of the state (DESIGN §5): a copy, every
    /// card identity they may not see replaced by [`HIDDEN`] in place.
    /// Hidden:
    ///
    /// - every **library** and **crypt** (order unknown; the viewer's own
    ///   keep their contents, sorted, but a crypt's or library's top they
    ///   see on top: `crypt_top_seen_by`, `library_top_seen_by`);
    /// - another seat's **hand**, unless `hand_visible_to`;
    /// - another seat's **research area** (Research);
    /// - another seat's face-down **uncontrolled** vampires (rulebook
    ///   "Setup"), a banished one's slot excepted;
    /// - **cards stored face down** on a card in play (Shilmulo Tarot) or a
    ///   minion (Hukros), except to its controller.
    ///
    /// A card named from hand (`PlayCtx::named`, `ActionCtx::exchange`) is
    /// announced but never shown (advanced rules §1.14.2).
    pub fn legal_view(&self, viewer: SeatId) -> GameState {
        let mut v = self.clone();
        // The foreign cards' copies of another's hand would tell them, but
        // for the cards face up (Agaitas).
        v.foreign.retain(|(c, _)| {
            v.seats[viewer.index()].hand.copies().contains(&c.0)
                || v.seats.iter().any(|s| s.face_up.0.contains(&c.0))
        });
        // Hidden cards keep no copy either: a copy would tell which card
        // it is, or where it went.
        let hide = |cards: &mut Pile| {
            for i in 0..cards.len() {
                cards.set_card(i, HIDDEN);
            }
            cards.set_copies(CopyId::NONE);
        };
        for (i, seat) in v.seats.iter_mut().enumerate() {
            let s = SeatId(i as u8);
            if s == viewer {
                // Grendel's crypt top: kept on top, with its copy.
                let top = self
                    .crypt_top_seen_by(s, viewer)
                    .then(|| seat.crypt.take_top())
                    .flatten();
                // Tusk's library top: likewise.
                let library_top = self
                    .library_top_seen_by(s, viewer)
                    .then(|| seat.library.take_top())
                    .flatten();
                seat.library.sort_by_key(|c| c);
                seat.crypt.sort_by_key(|c| c);
                seat.library.set_copies(CopyId::NONE);
                seat.crypt.set_copies(CopyId::NONE);
                if let Some((card, copy)) = top {
                    seat.crypt.put(card, copy);
                }
                if let Some((card, copy)) = library_top {
                    seat.library.put(card, copy);
                }
            } else {
                hide(&mut seat.library);
                hide(&mut seat.crypt);
            }
            if !self.hand_visible_to(s, viewer) {
                // Agaitas's cards face up, seen by all.
                let cards = seat.hand.take_all();
                for (card, copy) in cards {
                    if seat.face_up.0.contains(&copy) {
                        seat.hand.put(card, copy);
                    } else {
                        seat.hand.put(HIDDEN, CopyId::NONE);
                    }
                }
            }
            if s != viewer {
                hide(&mut seat.research);
            }
            if s != viewer {
                for slot in &mut seat.uncontrolled {
                    if slot.banished.is_none() {
                        slot.card = HIDDEN;
                        slot.copy = Untracked(CopyId::NONE);
                    }
                }
            }
        }
        for (i, c) in v.cards.iter_mut().enumerate() {
            if !self.stored_seen_by(CardId(i as u32), viewer) {
                hide(&mut c.stored);
            }
            if !self.chosen_seen_by(CardId(i as u32), viewer) {
                c.chosen.clear();
            }
        }
        // Hukros's cards: "you may look at the card at any time".
        for m in &mut v.minions {
            if m.owner != viewer {
                hide(&mut m.stored.0);
            }
        }
        v
    }

    /// Public spectator view: hides every seat's private zones (libraries,
    /// crypts, research areas, face-down uncontrolled vampires, private hands,
    /// face-down stored cards, and hidden chosen minions).
    pub fn public_view(&self) -> GameState {
        let mut v = self.clone();
        let n_seats = self.seats.len();
        let open_hands: Vec<bool> = (0..n_seats)
            .map(|i| {
                let s = SeatId(i as u8);
                (0..n_seats).all(|other| self.hand_visible_to(s, SeatId(other as u8)))
            })
            .collect();
        v.foreign.retain(|(c, _)| {
            v.seats.iter().enumerate().any(|(i, s)| {
                s.face_up.0.contains(&c.0) || (open_hands[i] && s.hand.copies().contains(&c.0))
            })
        });
        let hide = |cards: &mut Pile| {
            for i in 0..cards.len() {
                cards.set_card(i, HIDDEN);
            }
            cards.set_copies(CopyId::NONE);
        };
        for (i, seat) in v.seats.iter_mut().enumerate() {
            hide(&mut seat.library);
            hide(&mut seat.crypt);
            hide(&mut seat.research);
            if !open_hands[i] {
                let cards = seat.hand.take_all();
                for (card, copy) in cards {
                    if seat.face_up.0.contains(&copy) {
                        seat.hand.put(card, copy);
                    } else {
                        seat.hand.put(HIDDEN, CopyId::NONE);
                    }
                }
            }
            for slot in &mut seat.uncontrolled {
                if slot.banished.is_none() {
                    slot.card = HIDDEN;
                    slot.copy = Untracked(CopyId::NONE);
                }
            }
        }
        for (i, c) in v.cards.iter_mut().enumerate() {
            let cid = CardId(i as u32);
            if !self.stored_face_up(cid) {
                hide(&mut c.stored);
            }
            if self
                .layers
                .iter()
                .any(|l| l.source == cid && l.modifier == Modifier::ChosenHidden)
            {
                c.chosen.clear();
            }
        }
        for m in &mut v.minions {
            hide(&mut m.stored.0);
        }
        v
    }

    /// Whether cards stored on `c` are face up (public to every seat and
    /// spectator).
    pub fn stored_face_up(&self, c: CardId) -> bool {
        !cards::lookup(self.cards[c.index()].card).is_some_and(|d| {
            d.modes.iter().chain(d.abilities).any(|m| {
                m.effects.iter().any(|e| {
                    matches!(
                        e,
                        cards::Effect::StoreTopCards(_) | cards::Effect::StoreFromOwnHand
                    )
                })
            })
        })
    }

    /// Whether `viewer` sees the minion `c` chose: its controller only for
    /// a card hiding it (Betrayer).
    pub fn chosen_seen_by(&self, c: CardId, viewer: SeatId) -> bool {
        self.card_controller(c) == viewer
            || !self
                .layers
                .iter()
                .any(|l| l.source == c && l.modifier == Modifier::ChosenHidden)
    }

    /// Whether `viewer` sees the top card of `seat`'s crypt: their own,
    /// while a vampire of theirs prints it (Grendel, "while ready").
    pub fn crypt_top_seen_by(&self, seat: SeatId, viewer: SeatId) -> bool {
        seat == viewer
            && self.printed_in_play(Stat::SeesOwnCryptTop)
            && self
                .minions_of(viewer)
                .any(|m| self.printed_mod(m, Stat::SeesOwnCryptTop, PrintedCtx::default()) > 0)
    }

    /// Whether `viewer` sees the top card of `seat`'s library: their own,
    /// while a vampire of theirs prints it (Tusk, "while ready").
    pub fn library_top_seen_by(&self, seat: SeatId, viewer: SeatId) -> bool {
        seat == viewer
            && self.printed_in_play(Stat::SeesOwnLibraryTop)
            && self
                .minions_of(viewer)
                .any(|m| self.printed_mod(m, Stat::SeesOwnLibraryTop, PrintedCtx::default()) > 0)
    }

    /// Whether `viewer` sees the cards stored on `c`: stored face up, or
    /// face down (Shilmulo Tarot, Storage Annex) on a card they control.
    pub fn stored_seen_by(&self, c: CardId, viewer: SeatId) -> bool {
        self.stored_face_up(c) || self.card_controller(c) == viewer
    }

    /// Whether `viewer` sees `seat`'s hand: their own, or an open hand
    /// (Revelations [AUS], Owl Companion, Harold Tanner, SchreckNET).
    pub fn hand_visible_to(&self, seat: SeatId, viewer: SeatId) -> bool {
        viewer == seat
            || self.peeks.contains(&(viewer, seat))
            || self.turn_peeks.0.contains(&(viewer, seat))
            || self.seats[seat.index()].combat_open_hand
            || self.in_play_layers().any(|l| {
                l.modifier == Modifier::PreyOpenHand
                    && self.prey(self.card_controller(l.source)) == seat
            })
            || self.combatants.is_some_and(|pair| {
                (0..2).any(|i| {
                    self.minions[pair[1 - i].index()].owner == seat
                        && (self.hosts(pair[i], Modifier::OpponentOpenHandInCombat)
                            || self.printed_mod(
                                pair[i],
                                Stat::OpponentOpenHandInCombat,
                                PrintedCtx::default(),
                            ) > 0)
                })
            })
    }

    /// Hand size the retainers on combatant `m` take from its opponent's
    /// controller (`Modifier::OpponentHandSizeInCombat`).
    pub fn combat_hand_penalty(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::OpponentHandSizeInCombat)
    }

    /// The combatants in combat order, acting first: `acting`'s opponent
    /// first while `acting` alone has Nar-Sheptha (ANK 20211022).
    pub fn combat_order(&self, acting: MinionId, opposing: MinionId) -> [MinionId; 2] {
        let gives = |m: MinionId| {
            self.hosted(m)
                .any(|l| l.modifier == Modifier::OpponentActsInCombat)
        };
        if gives(acting) && !gives(opposing) {
            [opposing, acting]
        } else {
            [acting, opposing]
        }
    }

    /// `m` cannot have or use equipment or retainers (Bone Shambler's own
    /// text): it takes none, by any means.
    pub fn no_equipment_or_retainers(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::NoEquipmentOrRetainers)
            || self.printed_mod(m, Stat::NoEquipmentOrRetainers, PrintedCtx::default()) > 0
    }

    /// `m` cannot have or use retainers: Bone Shambler, Angelo.
    pub fn no_retainers(&self, m: MinionId) -> bool {
        self.no_equipment_or_retainers(m)
            || self.bears(m, Modifier::NoRetainersHeld)
            || self.printed_mod(m, Stat::NoRetainers, PrintedCtx::default()) > 0
    }

    /// `m` cannot have or use equipment: Bone Shambler, Gravebound Drone.
    pub fn no_equipment(&self, m: MinionId) -> bool {
        self.no_equipment_or_retainers(m)
            || self.bears(m, Modifier::NoEquipmentHeld)
            || self.printed_mod(m, Stat::NoEquipment, PrintedCtx::default()) > 0
    }

    /// `seat`'s master card `card` cannot target `m`, another's (Mimir).
    pub fn shielded_from_master(&self, m: MinionId, seat: SeatId, card: u16) -> bool {
        crate::library::LIBRARY[card as usize]
            .types
            .contains(&crate::library::CardType::Master)
            && self.minions[m.index()].owner != seat
            && self.printed_mod(
                m,
                crate::cards::Stat::NoOthersMasterTargeting,
                PrintedCtx::default(),
            ) > 0
    }

    /// What lets vampire `m` pay to play a card requiring basic `tag` it
    /// lacks, each with its blood: its Infernal Familiars (no blood), an
    /// unspent Amulet of Temporal Perception (LSJ 19980303: it does not have
    /// the Discipline), a vampire of its controller lending it (Phagian: the
    /// card's cost increased, `PlayCtx::grant_surcharge`), its own text (Ian
    /// Forestal: any basic Discipline, no blood). Its player chooses which
    /// pays (owner, rules-qa 122.85).
    pub fn grant_payers(&self, m: MinionId, tag: &str) -> Vec<(GrantPayer, u8)> {
        let v = &self.minions[m.index()];
        if !v.is_vampire() || self.has_discipline(m, tag) {
            return Vec::new();
        }
        let basic = tag.len() == 3 && tag.chars().all(|c| c.is_ascii_lowercase());
        let barred = self.equipment_unusable(m);
        let borne = self.borne(m).filter_map(|l| match l.modifier {
            Modifier::BearerPlaysMissingAsBasic if basic => Some((GrantPayer::Card(l.source), 0)),
            Modifier::BearerPaysToPlayAsBasic { discipline, blood }
                if !barred
                    && discipline == tag
                    && self.cards[l.source.index()].spent_turn != self.turn =>
            {
                Some((GrantPayer::Card(l.source), blood))
            }
            _ => None,
        });
        // In torpor too (no "while ready"); a contested one lends nothing.
        let lenders = self.minions_of(v.owner).filter_map(|o| {
            let w = &self.minions[o.index()];
            cards::vampire_of(w)
                .and_then(|d| d.lends_basic)
                .filter(|l| basic && w.present() && l.discipline == tag)
                .map(|l| (GrantPayer::Printed(o), l.surcharge))
        });
        // Ian Forestal: his own, any basic Discipline, nothing paid.
        let own = (basic
            && self.printed_in_play(Stat::PlaysMissingAsBasic)
            && self.printed_mod(m, Stat::PlaysMissingAsBasic, PrintedCtx::default()) > 0)
            .then_some((GrantPayer::Printed(m), 0));
        borne.chain(lenders).chain(own).collect()
    }

    /// Cards requiring these Disciplines cannot target `m` (Draeven
    /// Softfoot).
    pub fn shuns_discipline(&self, m: MinionId, tags: &[&str]) -> bool {
        self.borne(m).any(|l| {
            matches!(l.modifier, Modifier::ShunsDiscipline(ds)
                if tags.iter().any(|t| ds.contains(&t.to_ascii_lowercase().as_str())))
        })
    }

    /// `m` cannot have card `card`: it requires a Discipline or clan a card
    /// on `m` shuns (Martinelli's Ring).
    pub fn shuns_held(&self, m: MinionId, card: u16) -> bool {
        let c = &LIBRARY[card as usize];
        self.borne(m).any(|l| match l.modifier {
            Modifier::BearerShunsRequiring { disciplines, clans } => {
                c.disciplines
                    .iter()
                    .any(|t| disciplines.contains(&t.to_ascii_lowercase().as_str()))
                    || c.clans.iter().any(|k| clans.contains(k))
            }
            _ => false,
        })
    }

    /// Card `card` cannot target `m`: Draeven Softfoot's shun of the
    /// Disciplines it prints, Martinelli's Ring's (`shuns_held`), Johann
    /// Matheson's by name.
    pub fn shuns_card(&self, m: MinionId, card: u16) -> bool {
        self.shuns_discipline(m, LIBRARY[card as usize].disciplines)
            || self.shuns_held(m, card)
            || self.printed_in_play(Stat::UntargetableByCard)
                && self.printed_mod(
                    m,
                    Stat::UntargetableByCard,
                    PrintedCtx {
                        card: Some((card, 0)),
                        ..PrintedCtx::default()
                    },
                ) > 0
    }

    /// Does card copy `copy`'s effect `e` skip its target, a minion immune
    /// to that card (Resilient Mind; `immune_to`)?
    pub(crate) fn spares(
        &self,
        copy: crate::copies::CopyId,
        target: cards::Target,
        e: cards::Effect,
    ) -> bool {
        matches!(target, cards::Target::Minion(t)
            if e.acts_on_target() && self.immune_to.0.contains(&(copy, t)))
    }

    /// `m` cannot be the target of a directed action requiring one of the
    /// Disciplines of `tags` (a mode's tags, any level).
    pub fn immune_to_directed(&self, m: MinionId, tags: &[&str]) -> bool {
        self.borne(m).any(|l| {
            let ds = match l.modifier {
                Modifier::ImmuneToDirectedActions(ds) => ds,
                // Orb of Ulain: "this ally".
                Modifier::AllyImmuneToDirectedActions(ds) if self.minions[m.index()].is_ally() => {
                    ds
                }
                _ => return false,
            };
            tags.iter()
                .any(|t| ds.contains(&t.to_ascii_lowercase().as_str()))
        })
    }

    /// Card `id` goes on minion `m`; the counters of one that says so are
    /// removed if it changes minion (Seal of Veddartha: "if another minion
    /// gains control of it").
    pub fn set_host(&mut self, id: CardId, m: MinionId) {
        let c = &mut self.cards[id.index()];
        let clears = cards::lookup(c.card).is_some_and(|d| {
            d.modes.get(c.mode as usize).is_some_and(|md| {
                md.effects
                    .contains(&cards::Effect::CountersClearOnNewBearer)
            })
        });
        if clears && c.host.is_some_and(|h| h != m) {
            c.counters = 0;
        }
        c.host = Some(m);
    }

    /// `c` stolen by `to`: a master card comes under `to`'s controller
    /// (advanced rules §6.3.3; LSJ 19990709).
    pub fn take_card(&mut self, c: CardId, to: MinionId) {
        self.set_host(c, to);
        if LIBRARY[self.cards[c.index()].card as usize]
            .types
            .contains(&CardType::Master)
        {
            self.cards[c.index()].controller = self.minions[to.index()].owner;
        }
    }

    /// The only actions `m` may perform, if barred from the others
    /// (Ponticulus, Nosferatu Bestial).
    pub fn only_actions(&self, m: MinionId) -> Option<&'static [ActionKind]> {
        if self.printed_mod(m, cards::Stat::CannotAct, PrintedCtx::default()) > 0 {
            return Some(&[]);
        }
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::OnlyActions(kinds) => Some(kinds),
            _ => None,
        })
    }

    /// The "as a vampire" grants `m` plays cards with: the cards it bears (an
    /// ally's), then the action's while it acts (Mouthpiece [DOM]), its
    /// lasting ones, and one per Discipline master card on it (Bima).
    pub fn as_vampire_grants(&self, m: MinionId) -> impl Iterator<Item = cards::AsVampire> + '_ {
        let borne = self.borne(m).filter_map(|l| match l.modifier {
            Modifier::PlaysAsVampire(g) => Some(g),
            _ => None,
        });
        let acting = self
            .layers
            .iter()
            .filter(move |l| l.scope == cards::Scope::Action && self.acting == Some(m))
            .filter_map(|l| match l.modifier {
                Modifier::ActingPlaysAsVampire(g) => Some(g),
                _ => None,
            });
        let lasting = self.minions[m.index()]
            .timed
            .iter()
            .filter_map(|&(l, ..)| match l {
                cards::Lasting::PlaysAsVampire(g) => Some(g),
                _ => None,
            });
        // Bima: one grant per master Discipline card on it.
        let of_card = self
            .borne(m)
            .any(|l| l.modifier == Modifier::PlaysAsVampireOfCardOn)
            .then(|| {
                (0..self.cards.len()).filter_map(move |i| {
                    let id = CardId(i as u32);
                    let c = &self.cards[i];
                    if !c.present() || c.host != Some(m) {
                        return None;
                    }
                    let d = self
                        .layers
                        .iter()
                        .filter(|l| l.source == id)
                        .find_map(|l| match l.modifier {
                            Modifier::DisciplineLevel(d) if self.layer_active(l) => Some(d),
                            Modifier::ChosenDisciplineLevel if self.layer_active(l) => c.discipline,
                            _ => None,
                        })?;
                    let k = FLEDGLING_KEYS
                        .iter()
                        .position(|k| k.eq_ignore_ascii_case(d))?;
                    Some(cards::AsVampire {
                        disciplines: std::slice::from_ref(&FLEDGLING_KEYS[k]),
                        capacity: 1,
                        non_action: false,
                        non_ally: false,
                        sect: Sect::Independent,
                        strike_only: false,
                        once_per_combat: false,
                        combat_only: false,
                        once_per_turn: false,
                        one_of_combo: false,
                    })
                })
            })
            .into_iter()
            .flatten();
        borne.chain(acting).chain(lasting).chain(of_card)
    }

    /// Does `m`'s text play `card` from its player's ash heap (Karsh)?
    pub fn plays_from_own_ash(&self, m: MinionId, card: u16) -> bool {
        self.printed_mod(
            m,
            cards::Stat::PlaysFromOwnAsh,
            PrintedCtx {
                card: Some((card, 0)),
                ..Default::default()
            },
        ) > 0
    }

    /// Does `m` hold a Discipline card (The Becoming)?
    pub fn has_discipline_cards(&self, m: MinionId) -> bool {
        self.discipline_grants(m).next().is_some()
    }

    /// Is `g` one of `m`'s lasting grants (Leech)?
    pub fn lasting_grant(&self, m: MinionId, g: &cards::AsVampire) -> bool {
        self.minions[m.index()]
            .timed
            .iter()
            .any(|&(l, ..)| l == cards::Lasting::PlaysAsVampire(*g))
    }

    /// How many times `m` performed `card`'s action this turn (NRA).
    pub fn performed_this_turn(&self, m: MinionId, card: u16) -> u8 {
        self.minions[m.index()]
            .acted
            .iter()
            .filter(|a| a.same(ActionId::Card(card)))
            .count() as u8
    }

    /// The repeats of `card`'s action `m` was granted this turn (Nocturn
    /// [OBT]).
    pub fn repeats_of(&self, m: MinionId, card: u16) -> u8 {
        self.minions[m.index()]
            .repeats
            .iter()
            .filter(|&&c| ActionId::Card(c).same(ActionId::Card(card)))
            .count() as u8
    }

    /// `m` is an ally of the subtype its card prints (a changeling).
    pub fn has_subtype(&self, m: MinionId, label: Label) -> bool {
        if let Some(only) = self.only_subtype(m) {
            return label == only;
        }
        // "This ally is considered a ghoul and not a mortal" (Ghouled).
        for l in self.borne(m) {
            if let Modifier::BearerSubtypeInstead { is, not } = l.modifier {
                if label == is {
                    return true;
                }
                if label == not {
                    return false;
                }
            }
        }
        self.minions[m.index()]
            .kind
            .ally_card()
            .is_some_and(|card| LIBRARY[card as usize].labels.contains(&label))
    }

    /// Only allies of a subtype may block `m`'s undirected hunts (Ravager).
    pub fn only_subtype_blocks_undirected_hunts(&self, m: MinionId) -> Option<Label> {
        self.borne(m).find_map(|l| match l.modifier {
            Modifier::OnlySubtypeBlocksUndirectedHunts(label) => Some(label),
            _ => None,
        })
    }

    /// Allies cannot block `m` (Libertas on it; Stanislava's own text).
    pub fn allies_cannot_block(&self, m: MinionId) -> bool {
        // Sacré-Cœur Cathedral: "this vampire", nothing on an ally.
        self.minions[m.index()].is_vampire() && self.hosts(m, Modifier::AlliesCannotBlockBearer)
            || self.printed_mod(m, Stat::AlliesCannotBlock, PrintedCtx::default()) > 0
    }

    /// The card's text is lost: a retainer in combat with Stanislava or under
    /// Olid Loa, for that combat (rules-qa 49.3; still a retainer taking
    /// damage); a Discipline card that is a created vampire's body.
    pub fn text_suppressed(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        // A master: Discipline card standing for Legion's fledgling: its
        // text does not apply (LSJ 20071001-1).
        if c.body
            .is_some_and(|m| matches!(self.minions[m.index()].kind, MinionKind::Created { .. }))
            && LIBRARY[c.card as usize].labels.contains(&Label::Discipline)
        {
            return true;
        }
        // Midget: acting or in combat, any animal retainer loses its text.
        if self.card_in_play_matches(
            id,
            cards::CardFilter::Labeled(CardType::Retainer, Label::Animal),
        ) {
            let midget = |m: MinionId| {
                self.minions[m.index()].present()
                    && self.printed_mod(m, Stat::AnimalRetainersLoseText, PrintedCtx::default()) > 0
            };
            if self.acting.is_some_and(midget)
                || self
                    .combatants
                    .is_some_and(|p| p.iter().any(|&m| midget(m)))
            {
                return true;
            }
            // Trainer [ANI]: its bearer busy, retainers of other minions.
            let busy = |m: MinionId| {
                self.acting == Some(m) || self.combatants.is_some_and(|p| p.contains(&m))
            };
            // The layers themselves: `in_play_layers` reads text loss.
            if self.layers.iter().any(|l| {
                l.modifier == Modifier::OthersAnimalRetainersLoseTextAround
                    && self.cards[l.source.index()].present()
                    && self.cards[l.source.index()]
                        .host
                        .is_some_and(|b| busy(b) && c.host != Some(b))
            }) {
                return true;
            }
        }
        let Some(pair) = self.combatants else {
            return false;
        };
        let Some(host) = c.host else {
            return false;
        };
        let Some(i) = pair.iter().position(|&m| m == host) else {
            return false;
        };
        self.is_retainer(id)
            && (self.printed_mod(
                pair[1 - i],
                Stat::OpposingRetainersLoseText,
                PrintedCtx::default(),
            ) > 0
                || self.retainers_silenced.0.contains(&host))
    }

    /// The strike of `m` from `source` cannot be dodged: any (Aggressive
    /// Corpse's own text), a melee weapon's (Elihu).
    pub fn undodgeable(&self, m: MinionId, source: Option<CardId>) -> bool {
        self.bears(m, Modifier::UndodgeableStrikes)
            || source.is_some_and(|w| self.melee_weapon(w))
                && self.printed_mod(
                    m,
                    Stat::MeleeWeaponStrikesUndodgeable,
                    PrintedCtx::default(),
                ) > 0
    }

    /// `m` takes no damage from `by` out of combat: its printed bar or its
    /// immunity (Carolina Vález against an ally; ANK 20210228).
    pub fn spared_damage_by(&self, m: MinionId, by: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(by),
            ..Default::default()
        };
        self.printed_mod(m, Stat::NoDamageFromOpponent, ctx) > 0 || self.damage_immune(m, by)
    }

    /// Card `w` in play is a melee weapon: a weapon with a melee strike
    /// (Bundi's hand strike with it included).
    pub fn melee_weapon(&self, w: CardId) -> bool {
        cards::is_melee_weapon(self.cards[w.index()].card)
    }

    /// Made to hunt, `m` goes to torpor instead (Pulled Fangs), locked first
    /// if `Some(true)` (Antithesis, whose lock holds beside Pulled Fangs).
    pub fn hunts_to_torpor(&self, m: MinionId) -> Option<bool> {
        self.borne(m)
            .filter_map(|l| match l.modifier {
                Modifier::HostHuntsToTorpor { lock } => Some(lock),
                _ => None,
            })
            .max()
    }

    /// `m` does not hunt as normal (Week of Nightmares: its clan).
    pub fn cannot_hunt(&self, m: MinionId) -> bool {
        let clan = self.minions[m.index()].clan();
        self.hunts_to_torpor(m).is_some()
            || self.bears(m, Modifier::HostCannotHunt)
            || self.printed_mod(m, cards::Stat::CannotHunt, PrintedCtx::default()) > 0
            || self.in_play_layers().any(|l| match l.modifier {
                Modifier::ClanCannotHunt(c) => Some(c) == clan,
                // "Vampires cannot hunt unless they must hunt" (Restricted
                // Vitae).
                Modifier::OnlyMustHunt => !self.must_hunt(m) && !self.gehenna_immune(m),
                _ => false,
            })
    }

    /// The ready untitled vampires of `clan` and `sect`, any Methuselah's
    /// (Osebo Kholo).
    pub fn ready_untitled(
        &self,
        clan: &'static str,
        sect: Sect,
    ) -> impl Iterator<Item = MinionId> + '_ {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(move |&o| {
                let v = &self.minions[o.index()];
                v.ready()
                    && v.is_vampire()
                    && v.clan() == Some(clan)
                    && self.sect_of(o) == Some(sect)
                    && self.title_of(o) == Title::None
            })
    }

    /// Those of them older than `m`.
    /// `by`: who reads the capacities (the title card's player; Orun's).
    pub fn older_ready_untitled(
        &self,
        clan: &'static str,
        sect: Sect,
        m: MinionId,
        by: SeatId,
    ) -> impl Iterator<Item = MinionId> + '_ {
        self.ready_untitled(clan, sect)
            .filter(move |&o| o != m && self.younger_by(m, o, by))
    }

    /// `seat`'s n corruption counters on `m` burned by `by`, noted for the
    /// action under way (Rise of the Fallen).
    pub fn burn_corruption(&mut self, m: MinionId, seat: SeatId, n: u8, by: SeatId) {
        self.minions[m.index()].burn_corruption(seat, n);
        if n > 0 && !self.corruption_burned.contains(&by) {
            self.corruption_burned.push(by);
        }
    }

    /// `card` is a master Discipline card played as a trifle while a vampire
    /// in play prints it (Reiner Stoschka), read as it resolves.
    pub fn master_discipline_trifle(&self, card: u16) -> bool {
        let lib = &LIBRARY[card as usize];
        lib.types.contains(&CardType::Master)
            && lib.labels.contains(&Label::Discipline)
            && (0..self.minions.len()).any(|i| {
                let m = MinionId(i as u32);
                self.minions[i].present()
                    && self.printed_mod(m, Stat::MasterDisciplineTrifles, PrintedCtx::default()) > 0
            })
    }

    /// `m` prints `Stat::MeetsRequirementsOncePerGame` and is present: read
    /// on every play offer, its text checked first.
    pub fn meets_once_at_all(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.present()
            && cards::vampire_of(v).is_some_and(|d| {
                d.printed
                    .iter()
                    .any(|p| p.stat == Stat::MeetsRequirementsOncePerGame)
            })
            && self.printed_mod(m, Stat::MeetsRequirementsOncePerGame, PrintedCtx::default()) > 0
    }

    /// The first of `keys` `m` may still spend to meet a requirement of a
    /// card it plays, once each game (Vidal Jarbeaux).
    pub fn once_key(&self, m: MinionId, keys: &[cards::MetKey]) -> Option<cards::MetKey> {
        let v = &self.minions[m.index()];
        if keys.is_empty() || !self.meets_once_at_all(m) {
            return None;
        }
        keys.iter()
            .copied()
            .find(|k| !v.met_once.0.iter().any(|(s, _)| s == k))
    }

    /// Meets every sect and title requirement of the cards it plays or
    /// uses (Vlad Tepes; ANK 20201028, PIB 20150306).
    pub fn meets_sect_and_title_requirements(&self, m: MinionId) -> bool {
        self.printed_mod(
            m,
            crate::cards::Stat::MeetsSectAndTitleRequirements,
            PrintedCtx::default(),
        ) > 0
    }

    /// Is `m` immune to non-aggravated damage (Tye Cooper, Ex Nihilo)?
    pub fn immune_non_aggravated(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::BearerImmuneNonAggravated)
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|(l, ..)| *l == cards::Lasting::ImmuneNonAggravated)
            || self.minions[m.index()].kind.ally_card().is_some_and(|c| {
                cards::lookup(c).is_some_and(|d| {
                    d.modes
                        .iter()
                        .any(|md| md.effects.contains(&cards::Effect::ImmuneNonAggravated))
                })
            })
    }

    /// Can card `id` not be moved or stolen now: its bearer ready (Eye of
    /// Hazimel)?
    pub fn pinned(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        let has = |e| {
            cards::lookup(c.card).is_some_and(|d| d.modes.iter().any(|md| md.effects.contains(&e)))
        };
        c.host.is_some()
            && (has(cards::Effect::PinnedAlways)
                || c.host.is_some_and(|h| self.minions[h.index()].ready())
                    && has(cards::Effect::PinnedWhileBearerReady))
    }

    /// May `m` take an action in another Methuselah's minion phase: of the
    /// clan an in-play card names (Madness Network)?
    pub fn acts_out_of_turn(&self, m: MinionId) -> bool {
        let clan = self.minions[m.index()].clan();
        self.cards.iter().any(|c| {
            c.present()
                && cards::lookup(c.card).is_some_and(|d| {
                    d.abilities.iter().any(|ab| {
                        ab.effects.contains(&cards::Effect::ActorTakesAnyAction)
                            && ab
                                .requires
                                .iter()
                                .any(|r| matches!(r, Requirement::ActorClan(k) if Some(*k) == clan))
                    })
                })
        })
    }

    /// Is `m` a Seraph (its card's trait)?
    pub fn is_seraph(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        self.bears(m, Modifier::HostSeraph)
            || v.vampire().is_some_and(|c| c.seraph)
            // Merged, the base card's too (Yazid Tamari; ANK 20180524).
            || v.merged.is_some_and(|b| CRYPT[b as usize].seraph)
    }

    /// Is `m` Black Hand: printed, or become so (Mateusz Kazimirski)?
    pub fn is_black_hand(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.gained_black_hand
            || self.bears(m, Modifier::HostBlackHand)
            || v.vampire().is_some_and(|c| c.black_hand)
            || self.sect_of(m) == Some(crate::crypt::Sect::Sabbat)
                && self.bears(m, Modifier::HostBlackHandWhileSabbat)
    }

    /// Is `m` on the Red List: made so (Public Enemy), a card on it
    /// (Trumped-Up Charges), or printed (a crypt card, Ossian's own) and
    /// not lifted (Priority Shift)?
    pub fn is_red_list(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        let by_card = |own: bool| {
            self.borne(m).any(|l| {
                l.modifier == Modifier::HostRedList
                    && (self.cards[l.source.index()].body == Some(m)) == own
            })
        };
        v.made_red_list
            || by_card(false)
            || v.red_list_lifted.0 == 0
                && (v.vampire().is_some_and(|c| c.red_list) && !merged_loses(v).red_list
                    || by_card(true))
    }

    /// Did `hunter` hunt successfully this turn while `by` was ready and
    /// unlocked (The Ankou)?
    pub fn hunt_marked(&self, by: MinionId, hunter: MinionId) -> bool {
        self.hunt_marks
            .0
            .iter()
            .any(|&(b, h, turn)| (b, h, turn) == (by, hunter, self.turn))
    }

    /// Must `m` hunt: a vampire with no blood, or made to?
    pub fn must_hunt(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            && (v.blood == 0
                || v.must_hunt
                // XTC-Laced Blood: in its controller's minion phase, until
                // it has hunted this turn.
                || (!v.hunted && self.hosts(m, Modifier::HostMustHunt)))
    }

    /// A printed stat summed over `seat`'s minions, in torpor too (rules-digest
    /// D25): what "you get" from its vampires (Fiorenza Savona).
    pub fn seat_printed(&self, seat: SeatId, stat: Stat) -> i32 {
        self.minions_of(seat)
            .map(|m| self.printed_mod(m, stat, PrintedCtx::default()))
            .sum()
    }

    /// `m` cannot block (Pentex™ Subversion): a card on it, its own text, the
    /// acting minion's (Aisling Sturbridge, True Faith), or a Clan Loyalty's
    /// ban. `directed`: the action's own, the same for every Methuselah
    /// ("cannot block undirected actions": Allonzo Montoya; LSJ 20080809).
    pub fn cannot_block(&self, m: MinionId, acting: MinionId, directed: bool) -> bool {
        if self.blind_spots.contains(&(acting, m)) {
            return true;
        }
        // Destructive Secrets: the acting vampire's clan read live.
        let actor = &self.minions[acting.index()];
        if actor.is_vampire()
            && self
                .blocker_clan_bans
                .0
                .iter()
                .any(|&(b, c)| b == m && actor.clan() == Some(c))
        {
            return true;
        }
        // Clan Loyalty: the attempting vampire's clan read live.
        let v = &self.minions[m.index()];
        if v.is_vampire()
            && self
                .clan_block_bans
                .0
                .iter()
                .any(|&(a, c)| a == acting && v.clan() == Some(c))
        {
            return true;
        }
        let ctx = PrintedCtx {
            opponent: Some(acting),
            directed: Some(directed),
            ..PrintedCtx::default()
        };
        let against = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.hosts(m, Modifier::HostCannotBlock)
            || !directed && self.hosts(m, Modifier::HostCannotBlockUndirected)
            // King's Favor: its calling vampire, the Guruhi's actions.
            || self.in_play_layers().any(|l| {
                l.modifier == Modifier::ChosenCannotBlockChosen
                    && self.cards[l.source.index()].chosen[..] == [acting, m]
            })
            || self.sidelined(m)
            // Incriminating Videotape: its chosen one, the bearer read live.
            || self.borne(acting).any(|l| {
                l.modifier == Modifier::ChosenCannotBlockBearer
                    && self.cards[l.source.index()].chosen.first() == Some(&m)
            })
            // Trophy: Clan Respect: a vampire of the chosen clan, anyone's.
            || self.borne(acting).any(|l| {
                l.modifier == Modifier::ChosenClanCannotBlockBearer
                    && self.minions[m.index()].is_vampire()
                    && self.cards[l.source.index()].chosen_clan.0.is_some()
                    && self.minions[m.index()].clan() == self.cards[l.source.index()].chosen_clan.0
            })
            // Artistically Inept: a vampire of the clan, anyone's.
            || self.borne(acting).any(|l| {
                matches!(l.modifier, Modifier::ClanCannotBlockBearer(c)
                    if self.minions[m.index()].is_vampire()
                        && self.minions[m.index()].clan() == Some(c))
            })
            // True Faith: an infernal minion, read live.
            || self.is_infernal(m)
                && self.bears(acting, Modifier::InfernalCannotBlockOrStrikeBearer)
            // Shared Nightmare: this turn.
            || self.minions[m.index()]
                .timed
                .iter()
                .any(|&(l, ..)| l == crate::cards::Lasting::CannotBlock)
            // Infection [THN]: not the vampire that played it.
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockBy && self.cards[l.source.index()].by == Some(acting)
            })
            // Lesser Boon: not the actions of its player's minions.
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockCardController
                    && self.card_controller(l.source) == self.minions[acting.index()].owner
            })
            // Kuta: older as its player reads capacities (Orun's "cards
            // played by").
            || self.hosted(m).any(|l| {
                l.modifier == Modifier::HostCannotBlockOlder
                    && self.younger_by(m, acting, self.cards[l.source.index()].owner)
            })
            || self.printed_mod(m, cards::Stat::CannotBlock, ctx) > 0
            || self.printed_mod(acting, cards::Stat::CannotBeBlockedBy, against) > 0
    }

    /// `m`'s non-bleed actions cannot be blocked (Toreador Grand Ball), still
    /// after it bled (LSJ 19970814).
    pub fn unblockable(&self, m: MinionId, kind: ActionKind) -> bool {
        kind != ActionKind::Bleed
            && self.in_play_layers().any(|l| {
                l.modifier == Modifier::SecondChosenUnblockable
                    && self.cards[l.source.index()].chosen.get(1) == Some(&m)
                    && self.of_card_clan(m, self.cards[l.source.index()].card)
            })
    }

    /// The slot of the card in play `id`'s chosen vampire in its
    /// controller's uncontrolled region, if still there (Tomb of Rameses
    /// III).
    pub fn chosen_slot(&self, id: CardId) -> Option<usize> {
        let c = &self.cards[id.index()];
        let card = c.chosen_crypt?;
        self.seats[self.card_controller(id).index()]
            .uncontrolled
            .iter()
            .position(|u| u.card == card && *u.copy == *c.chosen_copy)
    }

    /// `m` cannot strike in a combat against `opponent`: infernal against a
    /// True Faith bearer, read live.
    pub fn cannot_strike_against(&self, m: MinionId, opponent: MinionId) -> bool {
        self.is_infernal(m) && self.bears(opponent, Modifier::InfernalCannotBlockOrStrikeBearer)
    }

    /// Damage `from` inflicts on `to` is aggravated: its printed text
    /// against that opponent (Petra), or, `in_combat`, a card it bears
    /// (True Faith on an infernal, ANK 20210620; Akhenaten on a Ministry).
    pub fn inflicts_aggravated_on(&self, from: MinionId, to: MinionId, in_combat: bool) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(to),
            ..PrintedCtx::default()
        };
        self.printed_mod(from, Stat::AggravatedDamage, ctx) > 0
            || in_combat
                && self.borne(from).any(|l| match l.modifier {
                    Modifier::BearerDamageAggravatedOnInfernal => self.is_infernal(to),
                    Modifier::BearerAggravatedVsClan(c) => {
                        self.minions[to.index()].clan() == Some(c)
                    }
                    _ => false,
                })
    }

    /// `m` cannot block vampires (Vagabond Mystic's own text).
    pub fn cannot_block_vampires(&self, m: MinionId) -> bool {
        self.bears(m, Modifier::CannotBlockVampires)
    }

    /// "Does not unlock as normal": its own text (Raphael Catarari), a card
    /// on `m` (Puppet Master [DOM]), or one that chose it to (Toreador Grand
    /// Ball's locked Toreador).
    pub fn does_not_unlock(&self, m: MinionId) -> bool {
        // Raphael Catarari: read as the phase unlocks (LSJ 20060911).
        if self.printed_mod(m, Stat::DoesNotUnlock, PrintedCtx::default()) > 0 {
            return true;
        }
        self.in_play_layers().any(|l| {
            let c = &self.cards[l.source.index()];
            match l.modifier {
                // An ally's own card too (Cry Wolf).
                Modifier::HostDoesNotUnlock => c.bearer() == Some(m),
                Modifier::CapacityBelowDoesNotUnlock(n) => {
                    self.minions[m.index()].is_vampire()
                        && self.capacity_of(m).is_some_and(|k| k < n)
                }
                Modifier::FirstChosenDoesNotUnlock => {
                    c.chosen.first() == Some(&m) && self.of_card_clan(m, c.card)
                }
                Modifier::ClanDoesNotUnlock(clan) => {
                    self.minions[m.index()].is_vampire()
                        && self.minions[m.index()].clan() == Some(clan)
                }
                _ => false,
            }
        })
    }

    /// Whether `m` cannot play `card` (Preternatural Strength: "they cannot
    /// play cards named Torn Signpost").
    pub fn bars_playing(&self, m: MinionId, card: u16) -> bool {
        let name = LIBRARY[card as usize].name;
        self.bears(m, Modifier::BearerCannotPlay(name))
    }

    /// `striker`'s only strikes against `m` are dodges and combat ends
    /// (Tanginé against a Salubri).
    pub fn strikes_only_dodge_or_ends(&self, striker: MinionId, m: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.printed_mod(striker, Stat::StrikesOnlyDodgeOrCombatEnds, ctx) > 0
    }

    /// `striker`, in combat with `m`, cannot strike: combat ends (Dog Pack,
    /// Faruq Abd al-Qadir).
    pub fn combat_ends_barred(&self, striker: MinionId, m: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(m),
            ..PrintedCtx::default()
        };
        self.printed_mod(striker, Stat::NoCombatEnds, ctx) > 0
            || self.hosts(m, Modifier::NoCombatEndsAgainstHost)
    }

    /// Vampires in torpor, any controller — rescue and diablerie targets.
    pub fn in_torpor(&self) -> Vec<MinionId> {
        self.minions
            .iter()
            .enumerate()
            .filter(|(_, m)| m.present() && m.in_torpor)
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    /// Events in play other than `but` (The Uncoiling's X).
    pub fn other_events(&self, but: CardId) -> usize {
        (0..self.cards.len())
            .filter(|&i| {
                let c = &self.cards[i];
                i != but.index()
                    && c.present()
                    && !c.effect_only
                    && LIBRARY[c.card as usize].types.contains(&CardType::Event)
            })
            .count()
    }

    /// `a` and `b` share a clan and a controller (Sires Command, Childer
    /// Inherit).
    pub fn same_clan_and_controller(&self, a: MinionId, b: MinionId) -> bool {
        let (x, y) = (&self.minions[a.index()], &self.minions[b.index()]);
        x.owner == y.owner && x.clan().is_some() && x.clan() == y.clan()
    }

    /// The clan `m` is enslaved to: a created vampire's (Raw Recruit), else
    /// its crypt card's.
    pub fn slave_clan(&self, m: MinionId) -> Option<&'static str> {
        let v = &self.minions[m.index()];
        if v.freed_slave {
            return None;
        }
        v.slave_of.or_else(|| v.vampire().and_then(|c| c.slave))
    }

    /// `m` may act, block and play cards by its tether: none, or its vampire
    /// ready (Legion).
    pub fn tether_holds(&self, m: MinionId) -> bool {
        self.minions[m.index()]
            .tethered_to
            .is_none_or(|t| self.minions[t.index()].ready())
    }

    /// The locations `s` controls, uncontested (a contested card is not
    /// present), locations on its minions included.
    pub fn locations_controlled(&self, s: SeatId) -> usize {
        (0..self.cards.len())
            .filter(|&i| self.controls_location(s, CardId(i as u32)))
            .count()
    }

    /// Is `id` a location `s` controls, uncontested?
    pub fn controls_location(&self, s: SeatId, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        c.present()
            && self.card_controller(id) == s
            && LIBRARY[c.card as usize].labels.contains(&Label::Location)
    }

    /// The locations `m`'s controller may bind to it: controlled, not bound
    /// to another present vampire of its name (Grotesque).
    pub fn bindable_locations(&self, m: MinionId) -> Vec<CardId> {
        let v = &self.minions[m.index()];
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&c| {
                self.controls_location(v.owner, c)
                    && !self.minions.iter().any(|o| {
                        o.present() && o.name() == v.name() && o.bound_location.0 == Some(c)
                    })
            })
            .collect()
    }

    /// Where in `seat`'s ash heap `card` is: its copy `copy` when tracked,
    /// else any copy of it (Steely Tenacity's retake).
    pub fn ash_index(&self, seat: SeatId, card: u16, copy: crate::copies::CopyId) -> Option<usize> {
        let ash = &self.seats[seat.index()].ash;
        let cards: Vec<u16> = ash.iter().copied().collect();
        (0..cards.len()).rev().find(|&k| {
            cards[k] == card && (copy == crate::copies::CopyId::NONE || ash.copy(k) == copy)
        })
    }

    /// The top card of `seat`'s library has type `t` (Weirding Stone).
    pub fn library_top_is(&self, seat: SeatId, t: CardType) -> bool {
        self.seats[seat.index()]
            .library
            .last()
            .is_some_and(|&c| crate::library::LIBRARY[c as usize].types.contains(&t))
    }

    /// Gehenna events in play (uncontested, not a lingering effect).
    pub fn gehenna_in_play(&self) -> usize {
        self.gehenna_cards().count()
    }

    /// A card named `name` is in play, any Methuselah's, uncontested (Radu
    /// Bistri: "the card named Purchase Pact").
    pub fn named_in_play(&self, name: &str) -> bool {
        self.cards
            .iter()
            .any(|c| c.present() && !c.effect_only && LIBRARY[c.card as usize].name == name)
    }

    /// Those of them other Methuselahs than `s` control (Becoming of
    /// Ennoia).
    pub fn gehenna_of_others(&self, s: SeatId) -> usize {
        self.gehenna_cards()
            .filter(|&id| self.card_controller(id) != s)
            .count()
    }

    fn gehenna_cards(&self) -> impl Iterator<Item = CardId> + '_ {
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.cards[id.index()];
                c.present()
                    && !c.effect_only
                    && LIBRARY[c.card as usize].labels.contains(&Label::Gehenna)
            })
    }

    /// "Gehenna events cannot be played" (The Fourth Cycle in play).
    pub fn gehenna_barred(&self) -> bool {
        self.global(Modifier::NoGehennaEvents).is_some()
    }

    /// "No more boons can be put in play" (Blood Trade in play): a boon
    /// entering play is not played (Consanguineous Boon still is, LSJ
    /// 20040531-2).
    pub fn boons_barred(&self) -> bool {
        self.global(Modifier::NoBoons).is_some()
    }

    /// Is `m` barred from blocking or entering combat with `other`
    /// (Reginald Moore and the Tremere; 2 oath counters from it, The Oath)?
    pub fn shuns(&self, m: MinionId, other: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(other),
            ..Default::default()
        };
        self.printed_mod(m, Stat::NoBlockOrRush, ctx) > 0
            || self.minions[m.index()].oaths_from(other) >= 2
    }

    /// No combat between `a` and `b`, either one with 2 oath counters from
    /// the other (The Oath): neither enters combat with the other, in any
    /// way ("Combat takes two": LSJ 20090210).
    pub fn sworn_apart(&self, a: MinionId, b: MinionId) -> bool {
        self.minions[a.index()].oaths_from(b) >= 2 || self.minions[b.index()].oaths_from(a) >= 2
    }

    /// May `m` take an action to enter combat with `other` (`shuns`,
    /// `sworn_apart`, `barred_from_new_combat`)?
    pub fn may_rush(&self, m: MinionId, other: MinionId) -> bool {
        !self.shuns(m, other)
            && !self.sworn_apart(m, other)
            && !self.barred_from_new_combat(m)
            && !self.barred_from_new_combat(other)
    }

    /// `taker` gained blood from `from`'s: a steal, or a Taste of Vitae on
    /// its loss (The Oath).
    pub fn note_taken(&mut self, taker: MinionId, from: MinionId, n: u8) {
        if n > 0 && self.minions[taker.index()].is_vampire() {
            self.taken_pending.0.push((taker, from));
        }
    }

    /// Could `m` take the rulebook action to become Anarch: a ready
    /// untitled vampire not Anarch already?
    pub fn may_become_anarch(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.is_vampire()
            && v.ready()
            && self.title_of(m) == crate::crypt::Title::None
            && self.sect_of(m) != Some(Sect::Anarch)
    }

    /// Become Anarch's blood: 2, 1 if its Methuselah controls another
    /// ready Anarch, 0 under Brunhilde (advanced rules "Become Anarch").
    pub fn become_anarch_cost(&self, m: MinionId) -> u8 {
        if self.printed_mod(m, Stat::BecomeAnarchFree, PrintedCtx::default()) > 0 {
            return 0;
        }
        let owner = self.minions[m.index()].owner;
        let other = self.minions_of(owner).any(|o| {
            o != m
                && self.minions[o.index()].ready()
                && self.minions[o.index()].is_vampire()
                && self.sect_of(o) == Some(Sect::Anarch)
        });
        if other {
            1
        } else {
            2
        }
    }

    /// Gehenna events do not affect `m` (Karen Suadela while a prince):
    /// chosen for them, it stays unaffected (LSJ 20081120-2).
    pub fn gehenna_immune(&self, m: MinionId) -> bool {
        self.minions[m.index()].is_vampire()
            && self.printed_mod(m, Stat::GehennaImmune, PrintedCtx::default()) > 0
    }

    /// The blood `m` just gained (`blood_gains`), 0 if none.
    pub fn blood_gained(&self, m: MinionId) -> u8 {
        self.blood_gains
            .iter()
            .filter(|&&(g, _, _)| g == m)
            .map(|&(_, n, _)| n)
            .sum()
    }

    /// The vampires of Dual Form `root`'s set still in play, `root` included.
    pub fn dual_set(&self, root: MinionId) -> Vec<MinionId> {
        (0..self.minions.len())
            .map(|i| MinionId(i as u32))
            .filter(|&o| {
                (o == root || self.minions[o.index()].dual_of == Some(root))
                    && self.minions[o.index()].present()
            })
            .collect()
    }

    /// Are `a` and `b` two Blood Brothers of the same circle? A vampire
    /// with no circle is in a circle of one (LSJ 20020609).
    pub fn same_circle(&self, a: MinionId, b: MinionId) -> bool {
        let (x, y) = (&self.minions[a.index()], &self.minions[b.index()]);
        a != b
            && x.clan() == Some("Blood Brother")
            && y.clan() == Some("Blood Brother")
            && x.circle().is_some()
            && x.circle() == y.circle()
    }

    /// As `same_circle`, for a card requiring Sanguinus `actor` plays and
    /// the effects it has (not from being in play): `other` printing "as if
    /// it were a member of any circle" (Angelo) is of `actor`'s (LSJ
    /// 20101013).
    pub fn same_circle_for_play(&self, actor: MinionId, other: MinionId) -> bool {
        self.same_circle(actor, other)
            || (actor != other
                && self.minions[actor.index()].clan() == Some("Blood Brother")
                && self.minions[other.index()].clan() == Some("Blood Brother")
                && self.printed_mod(other, Stat::AnyCircleForSanguinus, PrintedCtx::default()) > 0)
    }

    /// `m`'s sect: its own or the one it is considered (`considered_sect`),
    /// unless fallen (Fall of the Camarilla, Fall of the Sabbat: Independent,
    /// a recent change included; LSJ 20080510).
    pub fn sect_of(&self, m: MinionId) -> Option<Sect> {
        let s = self
            .considered_sect(m)
            .or_else(|| self.minions[m.index()].underlying_sect())?;
        // A Fall of a sect is a Gehenna event: Karen keeps hers, and her
        // title (LSJ 20100121).
        let fallen = matches!(s, Sect::Camarilla | Sect::Sabbat)
            && self.global(Modifier::SectFallen(s)).is_some()
            && !self.gehenna_immune(m);
        Some(if fallen { Sect::Independent } else { s })
    }

    /// The sect `m` is considered by the latest override still on it, a
    /// Writ of Acceptance arrived since the last one written the latest
    /// (LSJ 20100811, ANK 20190619); none on an ally (rules-digest D16).
    pub fn considered_sect(&self, m: MinionId) -> Option<Sect> {
        let v = &self.minions[m.index()];
        if v.is_ally() {
            return None;
        }
        let listed = |id: CardId| v.considered.0.iter().any(|&(_, c)| c == id);
        self.borne(m)
            .find_map(|l| match l.modifier {
                Modifier::BearerConsideredSect(s) if self.layer_active(l) && !listed(l.source) => {
                    Some(s)
                }
                _ => None,
            })
            .or_else(|| {
                v.considered.0.iter().rev().find_map(|&(s, id)| {
                    // Tegyrius's allegiance counters: on a Banu Haqim, read
                    // live (ANK 20180626-2: through a change of sect).
                    if id == ALLEGIANCE {
                        return (v.counter(cards::MinionCounter::Allegiance) > 0
                            && v.clan() == Some("Banu Haqim"))
                        .then_some(s);
                    }
                    let c = &self.cards[id.index()];
                    (c.present() && c.bearer() == Some(m)).then_some(s)
                })
            })
    }

    /// Blood vampires attempting to block `m` burn (Archon, per copy).
    pub fn blockers_of_burn(&self, m: MinionId) -> u8 {
        sum_n!(self.hosted(m), Modifier::BlockersOfHostBurn)
    }

    /// Blood or life allies and younger vampires burn to attempt to block
    /// `m` (Transcendent Laibon).
    pub fn small_blockers_of_burn(&self, m: MinionId, blocker: MinionId) -> u8 {
        self.hosted(m)
            .filter(|l| self.ally_or_younger_for(blocker, m, l.source))
            .map(|l| match l.modifier {
                Modifier::SmallBlockersOfHostBurn { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    /// Blood vampire `blocker` burns to attempt to block `m`: for its small
    /// capacity (Redcap Wilder), read by the card's owner (rules-qa 109.50);
    /// Dominion's.
    pub fn small_vampire_block_toll(&self, m: MinionId, blocker: MinionId) -> u8 {
        if !self.minions[blocker.index()].is_vampire() {
            return 0;
        }
        self.hosted(m)
            .map(|l| match l.modifier {
                Modifier::SmallVampireBlockersOfHostBurn { below, n }
                    if self
                        .capacity_by(blocker, self.cards[l.source.index()].owner)
                        .is_some_and(|c| c < below) =>
                {
                    n
                }
                Modifier::VampireBlockersOfHostToll { n, black_hand }
                    if !black_hand || self.is_black_hand(m) =>
                {
                    n
                }
                _ => 0,
            })
            .sum()
    }

    /// `m` an ally, or a vampire younger than `than` as the Methuselah who
    /// played `card` reads capacities (Orun's "cards played by", LSJ
    /// 20051110).
    fn ally_or_younger_for(&self, m: MinionId, than: MinionId, card: CardId) -> bool {
        self.minions[m.index()].is_ally()
            || self.younger_by(m, than, self.cards[card.index()].owner)
    }

    /// Blood or life allies and younger vampires burn to direct an action
    /// at `m` (Transcendent Laibon).
    pub fn small_targeters_cost(&self, m: MinionId, actor: MinionId) -> u8 {
        self.hosted(m)
            .filter(|l| self.ally_or_younger_for(actor, m, l.source))
            .map(|l| match l.modifier {
                Modifier::SmallTargetersCost { n, who } if who.is(self, m) => n,
                _ => 0,
            })
            .sum()
    }

    /// Can no blood hunt be called on `m` (Archon)?
    pub fn blood_hunt_barred(&self, m: MinionId) -> bool {
        self.hosts(m, Modifier::NoBloodHuntOnHost)
            || self.printed_mod(m, Stat::NoBloodHunt, PrintedCtx::default()) > 0
    }

    /// May `s` take the Hold `card` played in `mode`: no copy of it yet,
    /// and a card of the type it takes in their ash heap (D14, rules-qa
    /// 60.17)?
    pub fn may_take_hold(&self, s: SeatId, card: u16, mode: &crate::cards::ModeDef) -> bool {
        !self.controls_card_copy(s, card)
            && crate::cards::hold_of(mode).is_none_or(|of| {
                self.seats[s.index()]
                    .ash
                    .iter()
                    .any(|&c| crate::library::LIBRARY[c as usize].types.contains(&of))
            })
    }

    /// The stealth `m`'s directed actions get from cards in play (National
    /// Guard Support: every minion's; Persona Non Grata: its host's).
    pub fn directed_action_stealth(&self, m: MinionId) -> i32 {
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::DirectedActionStealth { n, host_only }
                    if !host_only || self.cards[l.source.index()].bearer() == Some(m) =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// The stealth `seat`'s cards in play give its minions' actions
    /// directed at `at`, when its prey is among them (Hidden Pathways).
    pub fn prey_directed_stealth(&self, seat: SeatId, at: crate::ids::SeatSet, bleed: bool) -> i32 {
        if !at.contains(self.prey(seat)) {
            return 0;
        }
        self.in_play_layers()
            .map(|l| match l.modifier {
                Modifier::StealthDirectedAtPrey { n, bleeds }
                    if (bleeds || !bleed) && self.card_controller(l.source) == seat =>
                {
                    n as i32
                }
                _ => 0,
            })
            .sum()
    }

    /// May `m` gain `title` (Persona Non Grata: no non-Anarch title; Lena
    /// Rowe: none)?
    pub fn may_gain_title(&self, m: MinionId, title: Title) -> bool {
        (matches!(title, Title::Baron(_)) || !self.bears(m, Modifier::HostNoNonAnarchTitle))
            && self.printed_mod(m, Stat::CannotGainTitle, PrintedCtx::default()) == 0
    }

    /// Is a copy of `card` in play, any Methuselah's (National Guard
    /// Support)?
    pub fn card_copy_in_play(&self, card: u16) -> bool {
        self.cards
            .iter()
            .any(|c| c.in_play && !c.effect_only && c.card == card)
    }

    /// Does `s` control a copy of this library card in play ("a Methuselah
    /// can have only one", Raising the Portcullis)?
    pub fn controls_card_copy(&self, s: SeatId, card: u16) -> bool {
        (0..self.cards.len()).any(|i| {
            let c = &self.cards[i];
            c.in_play
                && !c.effect_only
                && c.card == card
                && self.card_controller(CardId(i as u32)) == s
        })
    }

    /// Does `s` already have a copy of this vampire in play, in any state
    /// (rulebook: no voluntary self-contest)?
    pub fn controls_copy(&self, s: SeatId, card: u16) -> bool {
        // A non-unique vampire (Valkyrie): no self-contest; Jimmy Dunn is
        // never contested (RTR 20180303: a second one can come out).
        if !CRYPT[card as usize].unique || cards::prints(card, Stat::NeverContested) {
            return false;
        }
        let name = CRYPT[card as usize].name;
        self.minions
            .iter()
            .any(|m| m.owner == s && m.in_play && m.name() == name)
    }

    /// The cards in contest, by name, each group's copies with a rival
    /// left, arena order, titles and title cards apart (Praxis Solomon;
    /// LSJ 20011004, TRW 19950509).
    pub fn contested_groups(&self) -> Vec<Vec<crate::game::Contest>> {
        use crate::game::Contest;
        let mut groups: Vec<(bool, &str, Vec<Contest>)> = Vec::new();
        let mut add = |minion: bool, name: &'static str, item: Contest| match groups
            .iter_mut()
            .find(|g| g.0 == minion && g.1 == name)
        {
            Some(g) => g.2.push(item),
            None => groups.push((minion, name, vec![item])),
        };
        for (i, m) in self.minions.iter().enumerate() {
            let id = MinionId(i as u32);
            if (m.contested || m.contested_in_play)
                && m.in_play
                && !m.out_of_play
                && !self.card_rivals(id).is_empty()
            {
                add(true, m.name(), Contest::Card(id));
            }
        }
        for (i, c) in self.cards.iter().enumerate() {
            let id = CardId(i as u32);
            // A title card's contest is its title's (TRW 19950509: "Praxis:
            // Solomon cannot dictate the outcome of a contested title").
            if c.in_play
                && c.contested
                && crate::contests::contests_as_card(c)
                && c.represented_title().is_none()
                && !self.library_rivals(id).is_empty()
            {
                add(false, LIBRARY[c.card as usize].name, Contest::Library(id));
            }
        }
        groups.into_iter().map(|g| g.2).collect()
    }

    /// The Methuselah whose copy a contest is.
    pub fn contest_owner(&self, item: crate::game::Contest) -> SeatId {
        use crate::game::Contest;
        match item {
            Contest::Card(m) | Contest::Title(m) => self.minions[m.index()].owner,
            Contest::Library(c) => self.card_controller(c),
        }
    }

    /// `s` still holds `item`, still contested by a rival (Praxis Solomon's
    /// passage; rules-digest D1).
    pub fn contest_still_owned_by(&self, item: crate::game::Contest, s: SeatId) -> bool {
        self.contested_groups().iter().flatten().any(|&i| i == item)
            && self.contest_owner(item) == s
            && !self.seats[s.index()].ousted
    }

    /// Other seats' in-play copies of `m`'s vampire or unique ally, by name
    /// across minion types (advanced rules 5.1.3).
    pub fn card_rivals(&self, m: MinionId) -> Vec<MinionId> {
        let me = &self.minions[m.index()];
        // A created vampire is non-unique (advanced rules 5.1.3), and so is
        // one printing "Non-unique." (Valkyrie).
        if !self.is_unique_minion(m) || self.illusions.0.contains(&m) {
            return Vec::new();
        }
        self.minions
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                *i != m.index()
                    && !self.illusions.0.contains(&MinionId(*i as u32))
                    && o.owner != me.owner
                    && o.in_play
                    && !o.out_of_play
                    && !self.seats[o.owner.index()].ousted
                    && o.name() == me.name()
                    // A mummy contests no non-unique vampire (LSJ
                    // 20070928-2).
                    && self.is_unique_minion(MinionId(*i as u32))
            })
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    /// Other seats' in-play copies (contested included) of the unique
    /// library card `id`: its contest rivals.
    pub fn library_rivals(&self, id: CardId) -> Vec<CardId> {
        let me = &self.cards[id.index()];
        let name = LIBRARY[me.card as usize].name;
        let mine = self.card_controller(id);
        if self.uncontesting.0.contains(&id) {
            return Vec::new();
        }
        let rival = |i: usize, o: &CardInPlay| {
            i != id.index()
                && !self.uncontesting.0.contains(&CardId(i as u32))
                && o.in_play
                && !o.out_of_play
                && self.card_controller(CardId(i as u32)) != mine
        };
        // Political Seizure: its chosen card only; that card has every
        // seizure aimed at it as a rival, its own name's copies only if
        // unique.
        if let Some(x) = me.contests_as.0 {
            let o = &self.cards[x.index()];
            return if rival(x.index(), o) {
                vec![x]
            } else {
                Vec::new()
            };
        }
        let seized = self.cards.iter().any(|o| o.contests_as.0 == Some(id));
        let unique = LIBRARY[me.card as usize].labels.contains(&Label::Unique);
        self.cards
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                rival(*i, o)
                    && (o.contests_as.0 == Some(id)
                        || o.contests_as.0.is_none()
                            && (unique || !seized)
                            && LIBRARY[o.card as usize].name == name)
            })
            .map(|(i, _)| CardId(i as u32))
            .collect()
    }

    /// A layer applies: action-scoped, or sourced by a card in play that is not
    /// contested (a contested card's effects are suspended) nor a weapon its
    /// bearer cannot use (`weapon_unusable`).
    pub fn layer_active(&self, l: &Layer) -> bool {
        l.scope == Scope::Action
            || (self.cards[l.source.index()].present()
                && !self.text_suppressed(l.source)
                && !self.weapon_unusable(l.source))
    }

    /// The weapon `id`'s bearer cannot use it: no strike, ability or layer
    /// of it applies, its riders still fire (Howler, LSJ 20040608, PIB
    /// 20110928; Count Germaine's opponents; Erosion's melee weapons,
    /// rules-qa 124.252).
    pub fn weapon_unusable(&self, id: CardId) -> bool {
        let c = &self.cards[id.index()];
        let lib = &LIBRARY[c.card as usize];
        if !(cards::is_weapon(c.card) || lib.labels.contains(&Label::Gun)) {
            return false;
        }
        let Some(m) = c.bearer() else {
            return false;
        };
        // Not `bears`: it reads `in_play_layers`, whose `layer_active`
        // calls back here.
        let borne = |modifier| {
            self.layers.iter().any(|l| {
                l.modifier == modifier
                    && l.scope == Scope::InPlay
                    && self.cards[l.source.index()].present()
                    && self.cards[l.source.index()].bearer() == Some(m)
                    && !self.text_suppressed(l.source)
            })
        };
        let no_melee = || cards::is_melee_weapon(c.card) && borne(Modifier::HostNoMeleeWeapons);
        let no_ranged = || cards::is_ranged_weapon(c.card) && borne(Modifier::HostNoRangedWeapons);
        self.printed_mod(m, Stat::CannotUseWeapons, PrintedCtx::default()) > 0
            || self.combatants.is_some_and(|pair| {
                pair.contains(&m)
                    && pair.iter().any(|&o| {
                        o != m
                            && self.printed_mod(o, Stat::OpponentsNoWeapons, PrintedCtx::default())
                                > 0
                    })
            })
            || no_melee()
            || no_ranged()
    }

    /// The layers of the uncontested cards in play (`Scope::InPlay`).
    pub fn in_play_layers(&self) -> impl Iterator<Item = &Layer> + '_ {
        self.layers
            .iter()
            .filter(|l| l.scope == Scope::InPlay && self.layer_active(l))
    }

    /// The in-play layers of the cards `s` controls.
    pub fn controlled_layers(&self, s: SeatId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.card_controller(l.source) == s)
    }

    /// The pool `item`'s controller pays to keep contesting a card: 1, and
    /// each rival Methuselah's vampires' toll (Democritus, read as it is
    /// paid). A title's is `title_contest_cost`.
    pub fn card_contest_cost(&self, item: crate::game::Contest) -> u8 {
        use crate::game::Contest;
        let rivals: Vec<SeatId> = match item {
            Contest::Card(m) => self
                .card_rivals(m)
                .into_iter()
                .map(|r| self.minions[r.index()].owner)
                .collect(),
            Contest::Library(c) => self
                .library_rivals(c)
                .into_iter()
                .map(|r| self.card_controller(r))
                .collect(),
            Contest::Title(_) => Vec::new(),
        };
        let toll: i32 = self
            .printers(Stat::CardContestToll)
            .filter(|(_, v, _)| rivals.contains(&v.owner))
            .map(|(m, _, _)| self.printed_mod(m, Stat::CardContestToll, PrintedCtx::default()))
            .sum();
        (1 + toll.max(0)) as u8
    }

    /// The blood `m` pays to keep contesting its title: 1, more by its
    /// printed toll (Vasily, unless his Methuselah has the Edge).
    pub fn title_contest_cost(&self, m: MinionId) -> u8 {
        // Wilhelm Waldburg: his rivals' toll.
        let rivals: i32 = if self.printed_in_play(Stat::TitleRivalsContestToll) {
            self.title_rivals(m)
                .into_iter()
                .map(|r| self.printed_mod(r, Stat::TitleRivalsContestToll, PrintedCtx::default()))
                .sum()
        } else {
            0
        };
        (1 + self.printed_mod(m, Stat::TitleContestToll, PrintedCtx::default()) + rivals).max(0)
            as u8
    }

    /// `m` takes no damage from weapons, even unpreventable or out of combat
    /// (Mictlantecuhtli; LSJ 20010627): inflicted, never successfully, so
    /// an "inflicts" still counts it (owner, 2026-11-12).
    pub fn weapon_damage_immune(&self, m: MinionId, weapon: Option<u16>) -> bool {
        self.printed_mod(m, Stat::WeaponDamageImmune, PrintedCtx::default()) > 0
            // Werewolf Pack: a weapon printed "melee weapon" (rules-qa
            // 127.236).
            || weapon.is_some_and(cards::is_melee_weapon)
                && self.bears(m, Modifier::MeleeWeaponDamageImmune)
    }

    /// `m` is immune to the damage `from` inflicts (Carolina Vález, Helena):
    /// as `weapon_damage_immune`, inflicted but never successfully.
    pub fn damage_immune(&self, m: MinionId, from: MinionId) -> bool {
        let ctx = PrintedCtx {
            opponent: Some(from),
            ..PrintedCtx::default()
        };
        self.printed_mod(m, Stat::DamageImmuneFromOpponent, ctx) > 0
    }

    /// Damage `from` inflicts on `m` less: its strikes and its own non-strike
    /// damage (Pulled Fangs), not environmental (Nephandus; Saulot to 0);
    /// all of it on an immunity (`damage_immune`).
    pub fn damage_reduction(&self, m: MinionId, from: MinionId) -> u8 {
        if self.damage_immune(m, from) {
            return u8::MAX;
        }
        self.damage_reduced(m, from)
    }

    /// `damage_reduction` but an immunity: the damage reduced away, never
    /// inflicted (rules-qa 116.138).
    pub fn damage_reduced(&self, m: MinionId, from: MinionId) -> u8 {
        let ctx = PrintedCtx {
            opponent: Some(from),
            ..PrintedCtx::default()
        };
        if self.printed_mod(m, Stat::NoDamageFromOpponent, ctx) > 0
            || self.bears(from, Modifier::BearerInflictsNoCombatDamage)
        {
            return u8::MAX;
        }
        self.borne(m)
            .map(|l| match l.modifier {
                Modifier::OpposingDamageLess(n) | Modifier::DamageLessFromEach(n) => n,
                _ => 0,
            })
            .sum()
    }

    /// Damage each damaging effect against `m` inflicts less, whatever its
    /// source (Walks-With-Might; rules-qa 84.6).
    pub fn damage_less_each(&self, m: MinionId) -> u8 {
        sum_n!(self.borne(m), Modifier::DamageLessFromEach)
    }

    /// The in-play layers of the cards `m` bears (`CardInPlay::bearer`).
    pub fn borne(&self, m: MinionId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.cards[l.source.index()].bearer() == Some(m))
    }

    /// The card in play `id` matches `filter`, as printed or as the
    /// retainer it became (Shell Break).
    pub fn card_in_play_matches(&self, id: CardId, filter: cards::CardFilter) -> bool {
        use cards::CardFilter as F;
        let c = &self.cards[id.index()];
        filter.matches(c.card)
            || (matches!(
                filter,
                F::Labeled(CardType::Master, Label::Discipline) | F::HasLabel(Label::Discipline)
            ) && self.in_play_layers().any(|l| {
                l.source == id && matches!(l.modifier, Modifier::CountsAsMasterDiscipline)
            }))
            || c.became.0.is_some_and(|label| match filter {
                F::Type(t) => t == crate::library::CardType::Retainer,
                F::Labeled(t, l) => t == crate::library::CardType::Retainer && l == label,
                F::HasLabel(l) => l == label,
                F::AllyOrRetainer | F::MinionCard => true,
                _ => false,
            })
    }

    /// The card in play `id` is a retainer: printed, or made one (Shell
    /// Break). Its cards in hand, library or ash heap read the printed type.
    pub fn is_retainer(&self, id: CardId) -> bool {
        self.card_in_play_matches(id, cards::CardFilter::Type(CardType::Retainer))
    }

    /// The copies in play of `card`'s name, anyone's, uncontested.
    pub fn copies_in_play(&self, card: u16) -> Vec<CardId> {
        let name = LIBRARY[card as usize].name;
        (0..self.cards.len())
            .map(|i| CardId(i as u32))
            .filter(|&id| {
                let c = &self.cards[id.index()];
                c.present() && !c.effect_only && LIBRARY[c.card as usize].name == name
            })
            .collect()
    }

    /// Non-aggravated damage is not inflicted on the retainer `r` (Shell
    /// Break; LSJ 20010627, advanced rules §4.5.5).
    pub fn retainer_immune_non_aggravated(&self, r: CardId) -> bool {
        self.in_play_layers()
            .any(|l| l.source == r && l.modifier == cards::Modifier::RetainerImmuneNonAggravated)
    }

    /// `m` leaves play: the cards whose control follows it stay with its
    /// controller now (RTR 19960112), unlinked.
    pub fn users_last_controller(&mut self, m: MinionId) {
        let owner = self.minions[m.index()].owner;
        for c in &mut self.cards {
            let follows = c.by == Some(m)
                && cards::lookup(c.card).is_some_and(|d| {
                    d.modes.get(c.mode as usize).is_some_and(|md| {
                        md.effects.contains(&cards::Effect::ControllerFollowsUser)
                    })
                });
            if follows {
                c.controller = owner;
                c.by = None;
            }
        }
    }

    /// Retainer `r` takes no damage from its employer `by` (Charnas the Imp;
    /// RTR 19941109).
    pub fn immune_to_employer(&self, r: CardId, by: MinionId) -> bool {
        let c = &self.cards[r.index()];
        c.host == Some(by)
            && cards::lookup(c.card).is_some_and(|d| {
                d.modes[c.mode as usize]
                    .effects
                    .contains(&cards::Effect::ImmuneToHostDamage)
            })
    }

    /// `m` is unique: no created or "Non-unique." vampire, no ally card
    /// lacking the label.
    pub fn is_unique_minion(&self, m: MinionId) -> bool {
        let me = &self.minions[m.index()];
        if let MinionKind::Represented { of, .. } = me.kind {
            return of.named;
        }
        !(matches!(me.kind, MinionKind::Created { born, .. } if !born.unique)
            || me.vampire().is_some_and(|v| !v.unique)
            || me
                .kind
                .ally_card()
                .is_some_and(|c| !LIBRARY[c as usize].labels.contains(&Label::Unique)))
    }

    /// The blood `m` spent to play `card` in definition mode `mode` goes
    /// onto a card on it keeping such blood (Retain the Quick Blood: the
    /// played mode's Disciplines, either level, rules-digest D29): the one,
    /// or the one its controller picks among several, at each payment (the
    /// interrupt returned; rules-qa 121.127).
    pub fn keep_spent_blood(
        &mut self,
        m: MinionId,
        card: u16,
        mode: u8,
        n: u8,
    ) -> Option<crate::draws::Interrupt> {
        if n == 0 {
            return None;
        }
        match self.spent_blood_keepers(m, card, mode)[..] {
            [] => None,
            [id] => {
                self.cards[id.index()].counters += n;
                None
            }
            _ => Some(crate::draws::Interrupt::KeepSpentBlood {
                seat: self.minions[m.index()].owner,
                minion: m,
                card,
                mode,
                n,
            }),
        }
    }

    /// The cards on `m` keeping the blood it spends on `card` in mode
    /// `mode` (`keep_spent_blood`).
    pub fn spent_blood_keepers(&self, m: MinionId, card: u16, mode: u8) -> Vec<CardId> {
        let tags = crate::library::LIBRARY[card as usize].modes
            [cards::library_mode(card, mode as usize)]
        .tags;
        self.borne(m)
            .filter_map(|l| match l.modifier {
                cards::Modifier::SpentBloodToCard(ds)
                    if tags
                        .iter()
                        .any(|t| ds.iter().any(|d| t.eq_ignore_ascii_case(d))) =>
                {
                    Some(l.source)
                }
                _ => None,
            })
            .collect()
    }

    /// May `m` bleed this turn: its bleed cap, its player not barred
    /// (Enticement's "cannot bleed until the end of the turn"), no card on it
    /// barring it (`BearerCannotBleed`).
    pub fn may_bleed_now(&self, m: MinionId) -> bool {
        let v = &self.minions[m.index()];
        v.may_bleed()
            && !self.no_bleed_this_turn.0.contains(&v.owner)
            && !self.bears(m, Modifier::BearerCannotBleed)
            && !v
                .timed
                .iter()
                .any(|t| t.0 == crate::cards::Lasting::NoBleedOrPolitical)
    }

    /// `m` cannot bleed `t`, nor have a bleed redirected to them (Minor
    /// Boon; PIB 20130711).
    pub fn bleed_barred(&self, m: MinionId, t: SeatId) -> bool {
        self.borne(m).any(|l| {
            l.modifier == cards::Modifier::HostCannotBleed && self.card_controller(l.source) == t
        })
    }

    /// The in-play layers of the cards on `m` (`CardInPlay::host`).
    pub fn hosted(&self, m: MinionId) -> impl Iterator<Item = &Layer> + '_ {
        self.in_play_layers()
            .filter(move |l| self.cards[l.source.index()].host == Some(m))
    }

    /// The capacity from which vampires cannot attempt to block `m` (The
    /// Signet of King Saul), if any: the lowest such.
    pub fn big_cannot_block(&self, m: MinionId, blocker: MinionId) -> bool {
        self.borne(m).any(|l| match l.modifier {
            // Read by the card's player (Orun's; rules-qa 109.50).
            Modifier::BigVampiresCannotBlockBearer(n) => self
                .capacity_by(blocker, self.cards[l.source.index()].owner)
                .is_some_and(|c| c >= n),
            _ => false,
        })
    }

    /// Does a card `m` bears give `modifier`?
    pub fn bears(&self, m: MinionId, modifier: Modifier) -> bool {
        self.borne(m).any(|l| l.modifier == modifier)
    }

    /// `m` cannot use its equipment: a combat's bar (`equipment_barred`:
    /// Drawing Out the Beast) or a standing one (The Wildebeest).
    pub fn equipment_unusable(&self, m: MinionId) -> bool {
        self.equipment_barred.contains(&m) || self.bears(m, Modifier::BearerCannotUseEquipment)
    }

    /// The card on `m` it may burn to play a card as a prince, `m` still of
    /// the title the card names (Will of the Council: "this primogen", read
    /// live, rules-digest D31).
    pub fn prince_by_burn(&self, m: MinionId) -> Option<CardId> {
        let t = self.title_of(m);
        self.borne(m)
            .find(|l| {
                matches!(l.modifier,
                    Modifier::BurnToPlayAsPrince { bearer } if bearer.matches(t))
            })
            .map(|l| l.source)
    }

    /// May `card`'s bearer burn it to take a torpid prince's title, still
    /// of the title the card names (Will of the Council, D31)?
    pub fn may_take_princes_title(&self, card: CardId) -> bool {
        let c = &self.cards[card.index()];
        c.present()
            && c.host.is_some_and(|h| {
                self.minions[h.index()].present()
                    && self.layers.iter().any(|l| {
                        l.source == card
                            && self.layer_active(l)
                            && matches!(l.modifier, Modifier::MayTakeTorporedPrinceTitle { bearer }
                                if bearer.matches(self.title_of(h)))
                    })
            })
    }

    /// Can `m` not have or use the weapon `card` — a ranged weapon under
    /// Anachronism, its named exception aside?
    pub fn ranged_barred(&self, m: MinionId, card: u16) -> bool {
        cards::is_ranged_weapon(card)
            && self.hosted(m).any(|l| {
                matches!(l.modifier, Modifier::NoRangedWeaponsExcept(name)
                    if LIBRARY[card as usize].name != name)
            })
    }

    /// Does a card on `m` give `modifier`?
    pub fn hosts(&self, m: MinionId, modifier: Modifier) -> bool {
        self.hosted(m).any(|l| l.modifier == modifier)
    }

    /// The minion card `c` is or was: an ally, a created vampire, the
    /// Great Beast, a Fury (in play only while it blocks, its card's `body`
    /// never set).
    pub fn card_minion(&self, c: CardId) -> Option<MinionId> {
        self.minions
            .iter()
            .position(|m| {
                matches!(m.kind, MinionKind::Ally { id, .. }
                    | MinionKind::Created { id, .. }
                    | MinionKind::GreatBeast { id, .. }
                    | MinionKind::Fury { id, .. } if id == c)
            })
            .map(|i| MinionId(i as u32))
    }

    /// The minion in play card `c` is (`card_minion`).
    pub fn minion_of_card(&self, c: CardId) -> Option<MinionId> {
        self.card_minion(c)
            .filter(|m| self.minions[m.index()].in_play)
    }

    /// The title card on vampire `m` and its title: under a title contest
    /// too, not a card contest (rules-qa 19.1).
    pub fn title_card_on(&self, m: MinionId) -> Option<(CardId, Title)> {
        let title_contested = self.minions[m.index()].title_contested;
        self.cards.iter().enumerate().find_map(|(i, c)| {
            (c.in_play && c.host == Some(m) && (!c.contested || title_contested))
                .then(|| c.represented_title())
                .flatten()
                .map(|t| (CardId(i as u32), t))
        })
    }

    /// The title vampire `m` claims, contested or not: its title card's,
    /// a title gained without a card, or its printed one unless lost.
    pub fn claimed_title(&self, m: MinionId) -> Title {
        let v = &self.minions[m.index()];
        if v.is_ally() {
            return Title::None;
        }
        let printed = v.printed_title();
        if let Some((_, t)) = self.title_card_on(m) {
            return t;
        }
        match v.granted_title {
            Some(t) => t,
            None if !v.title_lost => printed,
            None => Title::None,
        }
    }

    /// Under two No Confidence: no vote, not titled, the title yielded if
    /// it would contest (LSJ 20080602).
    pub fn title_benefit_lost(&self, m: MinionId) -> bool {
        self.hosted(m)
            .filter(|l| l.modifier == Modifier::NoConfidence)
            .count()
            >= 2
    }

    /// Effective title (read live): the claimed title, none while contested,
    /// out of play or off-sect (rulebook "Vampiric Sects"). A justicar's
    /// clan is read only as the title is given; a justicar or Inner Circle
    /// title is idle while the vampire is of another clan by an effect
    /// (`Minion::overridden_clan`, a clan change included; rules-qa 126.3).
    pub fn title_of(&self, m: MinionId) -> Title {
        let v = &self.minions[m.index()];
        if v.title_contested || !v.present() {
            return Title::None;
        }
        if self.title_benefit_lost(m) {
            return Title::None;
        }
        let t = self.claimed_title(m);
        let Some(sect) = self.sect_of(m) else {
            return Title::None;
        };
        let fits = match t {
            Title::None => true,
            // A clan's title idle once an effect made it another clan (Clan
            // Impersonation; RTR 20201130, LSJ 20060904).
            Title::Justicar(c) | Title::InnerCircle(c) => {
                sect == Sect::Camarilla && v.overridden_clan().is_none_or(|o| o == c)
            }
            Title::Primogen | Title::Prince(_) | Title::Camarilla { .. } => sect == Sect::Camarilla,
            Title::Baron(_) => sect == Sect::Anarch,
            Title::Archbishop(_)
            | Title::Bishop
            | Title::Cardinal
            | Title::Priscus
            | Title::Regent => sect == Sect::Sabbat,
            Title::Magaji | Title::Laibon { .. } => sect == Sect::Laibon,
            Title::Independent { .. } => sect == Sect::Independent,
            // A personal title, kept through a sect change (LSJ 20010714).
            Title::Votes(_) => true,
        };
        if fits {
            t
        } else {
            Title::None
        }
    }

    /// Does `m` follow `path`, as a Sabbat vampire (Black Chantry,
    /// 2025-06-12)?
    pub fn follows(&self, m: MinionId, path: &str) -> bool {
        let v = &self.minions[m.index()];
        v.present() && self.sect_of(m) == Some(Sect::Sabbat) && v.path() == Some(path)
    }

    /// Votes vampire `m` can cast right now from its title (a ready,
    /// uncontested holder; rulebook "Gaining Votes").
    pub fn title_votes_of(&self, m: MinionId) -> u8 {
        if self.minions[m.index()].ready() {
            title_votes(self.title_of(m))
        } else {
            0
        }
    }

    /// Votes vampire `m` has outside a referendum: its title's, printed,
    /// borne, its clan's (Island of Yiaros) and its lasting ones.
    pub fn votes_held(&self, m: MinionId) -> u8 {
        let printed = self.printed_mod(m, Stat::Votes, PrintedCtx::default());
        (i32::from(self.title_votes_of(m))
            + printed
            + self.host_votes(m)
            + self.clan_votes(m)
            + self.lasting_votes(m))
        .clamp(0, 255) as u8
    }

    /// The votes `m` gained for good (`Lasting::Votes`: Political Struggle).
    pub fn lasting_votes(&self, m: MinionId) -> i32 {
        self.minions[m.index()]
            .timed
            .iter()
            .map(|&(l, ..)| match l {
                crate::cards::Lasting::Votes(n) => n as i32,
                _ => 0,
            })
            .sum()
    }

    /// Other present vampires (any seat) claiming a title that contests
    /// the one `m` claims.
    pub fn title_rivals(&self, m: MinionId) -> Vec<MinionId> {
        let Some(key) = title_key(self.claimed_title(m)) else {
            return Vec::new();
        };
        let me = &self.minions[m.index()];
        if self.illusions.0.contains(&m) {
            return Vec::new();
        }
        self.minions
            .iter()
            .enumerate()
            .filter(|(i, o)| {
                *i != m.index()
                    && o.present()
                    && !self.illusions.0.contains(&MinionId(*i as u32))
                    // Two-player: two contested copies' title is not
                    // contested (their card contest entered first).
                    && !(me.contested_in_play && o.contested_in_play && o.name() == me.name())
                    && !self.seats[o.owner.index()].ousted
                    && title_key(self.claimed_title(MinionId(*i as u32))) == Some(key)
            })
            .map(|(i, _)| MinionId(i as u32))
            .collect()
    }

    /// A card that left a hand not its owner's (`foreign`): to its owner's
    /// ash heap or library if it went to another's, its owner's card if it
    /// went into play. The entry stays while the card is in a hand, stored
    /// on a card or a minion, or in flight (a play under way, in no pile
    /// yet), and goes once it is found elsewhere.
    pub fn settle_foreign_cards(&mut self) {
        if self.foreign.is_empty() {
            return;
        }
        // A face-up card gone from the hand is face down wherever it lands;
        // back in a hand, its owner's (RTR 19970425, LSJ 20060921).
        for s in &mut self.seats {
            let hand = s.hand.copies().to_vec();
            let gone: Vec<CopyId> = s
                .face_up
                .0
                .iter()
                .copied()
                .filter(|c| !hand.contains(c))
                .collect();
            s.face_up.0.retain(|c| hand.contains(c));
            self.left_face_up.0.extend(gone);
        }
        let entries = std::mem::take(&mut self.foreign);
        for (copy, owner) in entries {
            let copy = copy.0;
            if self.left_face_up.0.contains(&copy) {
                let at = (0..self.seats.len()).find_map(|s| {
                    let i = self.seats[s]
                        .hand
                        .copies()
                        .iter()
                        .position(|&c| c == copy)?;
                    (s != owner.index()).then_some((s, i))
                });
                if let Some((s, i)) = at {
                    let (card, copy) = self.seats[s].hand.take(i);
                    self.seats[owner.index()].hand.put(card, copy);
                    self.left_face_up.0.retain(|&c| c != copy);
                    continue;
                }
            }
            let held = self.seats.iter().any(|s| s.hand.copies().contains(&copy))
                || self.cards.iter().any(|c| c.stored.copies().contains(&copy))
                || self
                    .minions
                    .iter()
                    .any(|m| m.stored.0.copies().contains(&copy));
            let mut found = false;
            for s in 0..self.seats.len() {
                let seat = &self.seats[s];
                if let Some(i) = seat.ash.copies().iter().position(|&c| c == copy) {
                    found = true;
                    if s != owner.index() {
                        let (card, copy) = self.seats[s].ash.take(i);
                        self.seats[owner.index()].to_ash(card, copy);
                    }
                } else if let Some(i) = seat.library.copies().iter().position(|&c| c == copy) {
                    found = true;
                    if s != owner.index() {
                        let (card, copy) = self.seats[s].library.take(i);
                        let at = i.min(self.seats[owner.index()].library.len());
                        self.seats[owner.index()].library.put_at(at, card, copy);
                    }
                } else if seat.removed.copies().contains(&copy) {
                    found = true;
                }
            }
            for c in &mut self.cards {
                if c.in_play && *c.copy == copy {
                    c.owner = owner;
                    found = true;
                }
            }
            if held || !found {
                self.foreign.push((crate::copies::Untracked(copy), owner));
            }
        }
    }

    /// FNV-1a over every field; used for replay equivalence.
    pub fn hash(&self) -> u64 {
        let mut h = Fnv(0xcbf2_9ce4_8422_2325);
        std::hash::Hash::hash(self, &mut h);
        h.0
    }
}

/// FNV-1a: a stable hash, the same across runs and builds.
struct Fnv(u64);

impl std::hash::Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

pub(crate) fn holding_matches(card: u16, h: Holding) -> bool {
    match h {
        Holding::Label(l) => LIBRARY[card as usize].labels.contains(&l),
        Holding::Named(n) => LIBRARY[card as usize].name == n,
        Holding::MeleeWeapon => cards::CardFilter::MeleeWeapon.matches(card),
        Holding::Gun => cards::is_gun(card),
    }
}

/// The circles printed in the crypt, in crypt order (New Blood's choices).
pub fn circles() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for c in CRYPT.iter().filter_map(|c| c.circle) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// The Disciplines some vampire prints at basic level (lowercase tokens),
/// in crypt order (Sanguine Instruction's choices): this keeps out Flight,
/// a Trait printed only at superior (rules-qa 120.1). An imbued's virtues
/// are none.
pub fn disciplines() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for d in CRYPT
        .iter()
        .filter(|c| !c.imbued)
        .flat_map(|c| c.disciplines.iter())
    {
        if d.chars().all(|c| c.is_ascii_lowercase()) && !out.contains(d) {
            out.push(d);
        }
    }
    out
}

/// A combat card, or one with two types played in a combat window (Swift
/// Cover's combat mode, not its action modifier).
fn played_as_combat(c: u16, mode: u8) -> bool {
    let types = crate::library::LIBRARY[c as usize].types;
    types.contains(&crate::library::CardType::Combat)
        && (types.len() == 1
            || cards::lookup(c)
                .and_then(|d| d.modes.get(mode as usize))
                .is_some_and(|m| m.windows.iter().all(|w| w.is_combat())))
}

/// The printed traits `v`'s merged definition drops (Valerius Maior).
fn merged_loses(v: &Minion) -> cards::MergedLoses {
    v.merged
        .and_then(|_| cards::vampire_of(v))
        .map(|d| d.merged_loses)
        .unwrap_or_default()
}
