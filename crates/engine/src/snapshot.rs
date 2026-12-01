//! Optional serde serialization for Unlock-boundary [`TurnSnapshot`]s
//! (`feature = "snapshot"`). Default `crates/engine` remains zero-dependency.

use std::any::Any;
use std::collections::{HashMap, HashSet, VecDeque};
use std::hash::Hash;
use std::sync::{Mutex, OnceLock};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::cards::defs::DEFS;
use crate::cards::{Effect, Modifier, Printed, DISCIPLINE_KEYS};
use crate::copies::Untracked;
use crate::crypt::{Sect, Title};
use crate::game::{Event, Reveal};
use crate::ids::SeatId;
use crate::library::{Body, CardType, Label};
use crate::profile::{Profile, PROFILE};
use crate::rng::GameRng;
use crate::state::{DiscardUnlock, GameState, Release, SparseOption, SparseVec};

/// Unlock-boundary engine state captured right before `start_turn(next_seat)`
/// so `replay_decisions` can resync at Turn `T+1` past a localized rules change.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TurnSnapshot {
    /// Turn about to begin (`state.turn + 1`).
    pub turn: u32,
    /// Next decision number (`engine.log.len() as u64`).
    pub decision: u64,
    /// Active seat whose turn starts via `start_turn(next_seat)`.
    pub next_seat: SeatId,
    pub time_limit: u32,
    pub decisions: u64,
    pub state: GameState,
    pub rng: GameRng,
    pub history: VecDeque<Event>,
    pub reveals: VecDeque<(u32, Reveal)>,
    pub profiles: Vec<Profile>,
}

impl TurnSnapshot {
    /// Whether this snapshot's seat count, active seat, and RNG streams match
    /// a `seats`-player game (guards against truncated `#[serde(default)]` blobs).
    pub fn is_valid_for(&self, seats: usize) -> bool {
        if self.state.seats.len() != seats || self.next_seat.index() >= seats {
            return false;
        }
        match &self.rng {
            GameRng::Streams { library, crypt, .. } => {
                library.len() == seats && crypt.len() == seats
            }
            GameRng::Legacy(_) => true,
        }
    }
}

/// Deduplicated `&'static str` interner bounded by the finite VTES vocabulary.
pub(crate) fn intern_str(s: &str) -> &'static str {
    static STRINGS: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut set = STRINGS
        .get_or_init(|| Mutex::new(HashSet::new()))
        .lock()
        .expect("interner poisoned");
    if let Some(&existing) = set.get(s) {
        return existing;
    }
    let leaked: &'static str = Box::leak(s.to_owned().into_boxed_str());
    set.insert(leaked);
    leaked
}

/// Deduplicated `&'static T` interner keyed by type and value.
pub(crate) fn intern_val<T: Eq + Hash + Sync + 'static>(v: T) -> &'static T {
    static VALS: OnceLock<Mutex<HashMap<std::any::TypeId, Box<dyn Any + Send>>>> = OnceLock::new();
    let mut map = VALS
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("interner poisoned");
    let set = map
        .entry(std::any::TypeId::of::<T>())
        .or_insert_with(|| Box::new(HashSet::<&'static T>::new()))
        .downcast_mut::<HashSet<&'static T>>()
        .expect("interner type");
    if let Some(&existing) = set.get(&v) {
        return existing;
    }
    let leaked: &'static T = Box::leak(Box::new(v));
    set.insert(leaked);
    leaked
}

/// Deduplicated `&'static [T]` interner keyed by type and elements.
pub(crate) fn intern_slice<T: Eq + Hash + Sync + 'static>(v: Vec<T>) -> &'static [T] {
    static SLICES: OnceLock<Mutex<HashMap<std::any::TypeId, Box<dyn Any + Send>>>> =
        OnceLock::new();
    let mut map = SLICES
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .expect("interner poisoned");
    let set = map
        .entry(std::any::TypeId::of::<T>())
        .or_insert_with(|| Box::new(HashSet::<&'static [T]>::new()))
        .downcast_mut::<HashSet<&'static [T]>>()
        .expect("interner type");
    if let Some(&existing) = set.get(v.as_slice()) {
        return existing;
    }
    let leaked: &'static [T] = Box::leak(v.into_boxed_slice());
    set.insert(leaked);
    leaked
}

pub(crate) mod static_str {
    use super::*;

    pub fn serialize<S: Serializer>(v: &&'static str, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(v)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static str, D::Error> {
        let owned = String::deserialize(d)?;
        Ok(intern_str(&owned))
    }
}

pub(crate) mod opt_static_str {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<&'static str>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<&'static str>, D::Error> {
        Ok(Option::<String>::deserialize(d)?.map(|x| intern_str(&x)))
    }
}

pub(crate) mod sparse_opt_static_str {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &SparseOption<&'static str>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseOption<&'static str>, D::Error> {
        Ok(SparseOption(
            Option::<String>::deserialize(d)?.map(|x| intern_str(&x)),
        ))
    }
}

pub(crate) mod vec_static_str {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Vec<&'static str>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<&'static str>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?
            .into_iter()
            .map(|x| intern_str(&x))
            .collect())
    }
}

pub(crate) mod sparse_vec_static_str {
    use super::*;

    pub fn serialize<S: Serializer>(v: &SparseVec<&'static str>, s: S) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseVec<&'static str>, D::Error> {
        Ok(SparseVec(
            Vec::<String>::deserialize(d)?
                .into_iter()
                .map(|x| intern_str(&x))
                .collect(),
        ))
    }
}

pub(crate) mod arr3_opt_static_str {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &[Option<&'static str>; 3],
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<[Option<&'static str>; 3], D::Error> {
        let raw = <[Option<String>; 3]>::deserialize(d)?;
        Ok(raw.map(|o| o.map(|x| intern_str(&x))))
    }
}

pub(crate) mod static_str_slice {
    use super::*;

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<&'static [&'static str], D::Error> {
        let items: Vec<&'static str> = Vec::<String>::deserialize(d)?
            .into_iter()
            .map(|x| intern_str(&x))
            .collect();
        Ok(intern_slice(items))
    }
}

pub(crate) mod static_slice {
    use super::*;

    pub fn deserialize<'de, T, D>(d: D) -> Result<&'static [T], D::Error>
    where
        T: Eq + Hash + Sync + Deserialize<'de> + 'static,
        D: Deserializer<'de>,
    {
        Ok(intern_slice(Vec::<T>::deserialize(d)?))
    }
}

pub(crate) mod static_ref {
    use super::*;

    pub fn serialize<T: Serialize, S: Serializer>(v: &&'static T, s: S) -> Result<S::Ok, S::Error> {
        (*v).serialize(s)
    }

    pub fn deserialize<'de, T, D>(d: D) -> Result<&'static T, D::Error>
    where
        T: Eq + Hash + Sync + Deserialize<'de> + 'static,
        D: Deserializer<'de>,
    {
        Ok(intern_val(T::deserialize(d)?))
    }
}

pub(crate) mod opt_discard_unlock {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<DiscardUnlock>, s: S) -> Result<S::Ok, S::Error> {
        v.as_ref()
            .map(|(clan, n, copy)| (*clan, *n, copy.0))
            .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<DiscardUnlock>, D::Error> {
        let raw = Option::<(String, u8, Option<(u16, crate::copies::CopyId)>)>::deserialize(d)?;
        Ok(raw.map(|(clan, n, copy)| (intern_str(&clan), n, Untracked(copy))))
    }
}

pub(crate) mod sparse_vec_u32_opt_str {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &SparseVec<(u32, Option<&'static str>)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseVec<(u32, Option<&'static str>)>, D::Error> {
        let raw = Vec::<(u32, Option<String>)>::deserialize(d)?;
        Ok(SparseVec(
            raw.into_iter()
                .map(|(t, c)| (t, c.map(|x| intern_str(&x))))
                .collect(),
        ))
    }
}

pub(crate) mod opt_str_sect_card {
    use super::*;
    use crate::state::CardId;

    pub fn serialize<S: Serializer>(
        v: &Option<(&'static str, Sect, CardId)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<(&'static str, Sect, CardId)>, D::Error> {
        let raw = Option::<(String, Sect, CardId)>::deserialize(d)?;
        Ok(raw.map(|(c, sect, card)| (intern_str(&c), sect, card)))
    }
}

pub(crate) mod sparse_vec_str_card {
    use super::*;
    use crate::state::CardId;

    pub fn serialize<S: Serializer>(
        v: &SparseVec<(&'static str, CardId)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseVec<(&'static str, CardId)>, D::Error> {
        let raw = Vec::<(String, CardId)>::deserialize(d)?;
        Ok(SparseVec(
            raw.into_iter()
                .map(|(c, id)| (intern_str(&c), id))
                .collect(),
        ))
    }
}

pub(crate) mod sparse_opt_opt_str_str {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &SparseOption<(Option<&'static str>, &'static str)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseOption<(Option<&'static str>, &'static str)>, D::Error> {
        let raw = Option::<(Option<String>, String)>::deserialize(d)?;
        Ok(SparseOption(
            raw.map(|(a, b)| (a.map(|x| intern_str(&x)), intern_str(&b))),
        ))
    }
}

pub(crate) mod sparse_opt_str_u32 {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &SparseOption<(&'static str, u32)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseOption<(&'static str, u32)>, D::Error> {
        let raw = Option::<(String, u32)>::deserialize(d)?;
        Ok(SparseOption(raw.map(|(a, b)| (intern_str(&a), b))))
    }
}

pub(crate) mod vec_str_i8 {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Vec<(&'static str, i8)>, s: S) -> Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Vec<(&'static str, i8)>, D::Error> {
        let raw = Vec::<(String, i8)>::deserialize(d)?;
        Ok(raw.into_iter().map(|(a, b)| (intern_str(&a), b)).collect())
    }
}

pub(crate) mod sparse_vec_minion_str {
    use super::*;
    use crate::ids::MinionId;

    pub fn serialize<S: Serializer>(
        v: &SparseVec<(MinionId, &'static str)>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.0.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<SparseVec<(MinionId, &'static str)>, D::Error> {
        let raw = Vec::<(MinionId, String)>::deserialize(d)?;
        Ok(SparseVec(
            raw.into_iter().map(|(m, c)| (m, intern_str(&c))).collect(),
        ))
    }
}

/// Deserializes `Modifier::BearerPrints(&'static [Printed])` by the defining
/// card's name in `cards::DEFS`, avoiding `Requirement` deserialization;
/// `layers` encodes it the same way in snapshots while `Modifier::serialize`
/// keeps the full `Printed` AST for `defs.json`.
pub(crate) mod bearer_prints {
    use super::*;

    pub(super) fn card_name(target: &'static [Printed]) -> Option<&'static str> {
        DEFS.iter().find_map(|def| {
            def.modes
                .iter()
                .flat_map(|m| m.effects.iter())
                .any(|e| matches!(e, Effect::Layer(Modifier::BearerPrints(p)) if *p == target))
                .then_some(def.name)
        })
    }

    fn slice_for(name: &str) -> Option<&'static [Printed]> {
        DEFS.iter().find(|def| def.name == name).and_then(|def| {
            def.modes
                .iter()
                .flat_map(|m| m.effects.iter())
                .find_map(|e| match e {
                    Effect::Layer(Modifier::BearerPrints(p)) => Some(*p),
                    _ => None,
                })
        })
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static [Printed], D::Error> {
        let name = String::deserialize(d)?;
        slice_for(&name)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown BearerPrints card {name:?}")))
    }
}

/// Serializes `GameState::layers` in snapshots, encoding `BearerPrints` by card
/// name to match `bearer_prints::deserialize`.
pub(crate) mod layers {
    use super::*;
    use crate::cards::{Layer, Scope};
    use crate::state::CardId;

    #[derive(Serialize)]
    struct BearerPrintsLayer<'a> {
        scope: Scope,
        modifier: BearerPrintsMod<'a>,
        source: CardId,
    }

    #[derive(Serialize)]
    enum BearerPrintsMod<'a> {
        BearerPrints(&'a str),
    }

    pub fn serialize<S: Serializer>(v: &Vec<Layer>, s: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut seq = s.serialize_seq(Some(v.len()))?;
        for l in v {
            let Layer {
                scope,
                modifier,
                source,
            } = *l;
            if let Modifier::BearerPrints(p) = modifier {
                let name = bearer_prints::card_name(p).ok_or_else(|| {
                    serde::ser::Error::custom("BearerPrints slice has no matching card definition")
                })?;
                seq.serialize_element(&BearerPrintsLayer {
                    scope,
                    modifier: BearerPrintsMod::BearerPrints(name),
                    source,
                })?;
            } else {
                seq.serialize_element(l)?;
            }
        }
        seq.end()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Layer>, D::Error> {
        Vec::<Layer>::deserialize(d)
    }
}

/// Variable-length encoding for `Held([u8; Release::COUNT])` so adding new
/// `Release` variants stays backward-compatible on deserialization.
pub(crate) mod held_arr {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[u8; Release::COUNT], s: S) -> Result<S::Ok, S::Error> {
        v[..].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; Release::COUNT], D::Error> {
        let raw = Vec::<u8>::deserialize(d)?;
        let mut out = [0u8; Release::COUNT];
        let n = raw.len().min(out.len());
        out[..n].copy_from_slice(&raw[..n]);
        Ok(out)
    }
}

/// Variable-length encoding for `Timed([[i8; E]; S])` so appending `TimedStat`
/// or `Expiry` variants stays backward-compatible.
pub(crate) mod timed_arr {
    use super::*;
    use crate::state::{Expiry, TimedStat};

    const STATS: usize = TimedStat::VampireActionStealth as usize + 1;
    const EXPIRIES: usize = Expiry::Never as usize + 1;

    pub fn serialize<S: Serializer>(v: &[[i8; EXPIRIES]; STATS], s: S) -> Result<S::Ok, S::Error> {
        let rows: Vec<&[i8]> = v.iter().map(|r| r.as_slice()).collect();
        rows.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<[[i8; EXPIRIES]; STATS], D::Error> {
        let raw = Vec::<Vec<i8>>::deserialize(d)?;
        let mut out = [[0i8; EXPIRIES]; STATS];
        for (dst, src) in out.iter_mut().zip(raw.iter()) {
            let n = src.len().min(EXPIRIES);
            dst[..n].copy_from_slice(&src[..n]);
        }
        Ok(out)
    }
}

/// Variable-length encoding for `Profile::counts` so appending `Count` variants
/// stays backward-compatible.
pub(crate) mod profile_counts {
    use super::*;

    pub fn serialize<S: Serializer>(v: &[u16; PROFILE.len()], s: S) -> Result<S::Ok, S::Error> {
        v[..].serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u16; PROFILE.len()], D::Error> {
        let raw = Vec::<u16>::deserialize(d)?;
        let mut out = [0u16; PROFILE.len()];
        let n = raw.len().min(out.len());
        out[..n].copy_from_slice(&raw[..n]);
        Ok(out)
    }
}

// Serde impls for generated types (`crypt.rs` / `library.rs`) kept here so the
// generated tables remain untouched.

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
enum SectWire {
    Camarilla,
    Anarch,
    Independent,
    Sabbat,
    Laibon,
}

impl Serialize for Sect {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Sect::Camarilla => SectWire::Camarilla,
            Sect::Anarch => SectWire::Anarch,
            Sect::Independent => SectWire::Independent,
            Sect::Sabbat => SectWire::Sabbat,
            Sect::Laibon => SectWire::Laibon,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Sect {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match SectWire::deserialize(d)? {
            SectWire::Camarilla => Sect::Camarilla,
            SectWire::Anarch => Sect::Anarch,
            SectWire::Independent => Sect::Independent,
            SectWire::Sabbat => Sect::Sabbat,
            SectWire::Laibon => Sect::Laibon,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
enum TitleWire {
    None,
    Primogen,
    Prince(String),
    Baron(String),
    Justicar(String),
    InnerCircle(String),
    Archbishop(String),
    Bishop,
    Cardinal,
    Priscus,
    Regent,
    Magaji,
    Votes(u8),
    Independent { name: String, votes: u8 },
    Camarilla { name: String, votes: u8 },
    Laibon { name: String, votes: u8 },
}

impl Serialize for Title {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match *self {
            Title::None => TitleWire::None,
            Title::Primogen => TitleWire::Primogen,
            Title::Prince(x) => TitleWire::Prince(x.into()),
            Title::Baron(x) => TitleWire::Baron(x.into()),
            Title::Justicar(x) => TitleWire::Justicar(x.into()),
            Title::InnerCircle(x) => TitleWire::InnerCircle(x.into()),
            Title::Archbishop(x) => TitleWire::Archbishop(x.into()),
            Title::Bishop => TitleWire::Bishop,
            Title::Cardinal => TitleWire::Cardinal,
            Title::Priscus => TitleWire::Priscus,
            Title::Regent => TitleWire::Regent,
            Title::Magaji => TitleWire::Magaji,
            Title::Votes(n) => TitleWire::Votes(n),
            Title::Independent { name, votes } => TitleWire::Independent {
                name: name.into(),
                votes,
            },
            Title::Camarilla { name, votes } => TitleWire::Camarilla {
                name: name.into(),
                votes,
            },
            Title::Laibon { name, votes } => TitleWire::Laibon {
                name: name.into(),
                votes,
            },
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Title {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match TitleWire::deserialize(d)? {
            TitleWire::None => Title::None,
            TitleWire::Primogen => Title::Primogen,
            TitleWire::Prince(x) => Title::Prince(intern_str(&x)),
            TitleWire::Baron(x) => Title::Baron(intern_str(&x)),
            TitleWire::Justicar(x) => Title::Justicar(intern_str(&x)),
            TitleWire::InnerCircle(x) => Title::InnerCircle(intern_str(&x)),
            TitleWire::Archbishop(x) => Title::Archbishop(intern_str(&x)),
            TitleWire::Bishop => Title::Bishop,
            TitleWire::Cardinal => Title::Cardinal,
            TitleWire::Priscus => Title::Priscus,
            TitleWire::Regent => Title::Regent,
            TitleWire::Magaji => Title::Magaji,
            TitleWire::Votes(n) => Title::Votes(n),
            TitleWire::Independent { name, votes } => Title::Independent {
                name: intern_str(&name),
                votes,
            },
            TitleWire::Camarilla { name, votes } => Title::Camarilla {
                name: intern_str(&name),
                votes,
            },
            TitleWire::Laibon { name, votes } => Title::Laibon {
                name: intern_str(&name),
                votes,
            },
        })
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
enum CardTypeWire {
    Master,
    Action,
    ActionModifier,
    Reaction,
    Combat,
    PoliticalAction,
    Ally,
    Equipment,
    Retainer,
    Event,
    Power,
    Conviction,
}

impl Serialize for CardType {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            CardType::Master => CardTypeWire::Master,
            CardType::Action => CardTypeWire::Action,
            CardType::ActionModifier => CardTypeWire::ActionModifier,
            CardType::Reaction => CardTypeWire::Reaction,
            CardType::Combat => CardTypeWire::Combat,
            CardType::PoliticalAction => CardTypeWire::PoliticalAction,
            CardType::Ally => CardTypeWire::Ally,
            CardType::Equipment => CardTypeWire::Equipment,
            CardType::Retainer => CardTypeWire::Retainer,
            CardType::Event => CardTypeWire::Event,
            CardType::Power => CardTypeWire::Power,
            CardType::Conviction => CardTypeWire::Conviction,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for CardType {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match CardTypeWire::deserialize(d)? {
            CardTypeWire::Master => CardType::Master,
            CardTypeWire::Action => CardType::Action,
            CardTypeWire::ActionModifier => CardType::ActionModifier,
            CardTypeWire::Reaction => CardType::Reaction,
            CardTypeWire::Combat => CardType::Combat,
            CardTypeWire::PoliticalAction => CardType::PoliticalAction,
            CardTypeWire::Ally => CardType::Ally,
            CardTypeWire::Equipment => CardType::Equipment,
            CardTypeWire::Retainer => CardType::Retainer,
            CardTypeWire::Event => CardType::Event,
            CardTypeWire::Power => CardType::Power,
            CardTypeWire::Conviction => CardType::Conviction,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
enum LabelWire {
    Unique,
    Location,
    HuntingGround,
    Weapon,
    Gun,
    Vehicle,
    Electronic,
    Archetype,
    Trifle,
    Contract,
    Gehenna,
    Title,
    OutOfTurn,
    Frenzy,
    Grapple,
    Aim,
    Discipline,
    Mortal,
    Animal,
    Ghoul,
    Zombie,
    Wraith,
    Werewolf,
    Mummy,
    Mage,
    Demon,
    Changeling,
    Infernal,
    Flight,
    MultiDiscipline,
    RequiresAnarch,
    MakesAnarch,
    OperationAntigen,
    Condemnation,
    Derivative,
    Haven,
    Watchtower,
    Ammo,
    Boon,
    Investment,
    Melee,
}

impl Serialize for Label {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Label::Unique => LabelWire::Unique,
            Label::Location => LabelWire::Location,
            Label::HuntingGround => LabelWire::HuntingGround,
            Label::Weapon => LabelWire::Weapon,
            Label::Gun => LabelWire::Gun,
            Label::Vehicle => LabelWire::Vehicle,
            Label::Electronic => LabelWire::Electronic,
            Label::Archetype => LabelWire::Archetype,
            Label::Trifle => LabelWire::Trifle,
            Label::Contract => LabelWire::Contract,
            Label::Gehenna => LabelWire::Gehenna,
            Label::Title => LabelWire::Title,
            Label::OutOfTurn => LabelWire::OutOfTurn,
            Label::Frenzy => LabelWire::Frenzy,
            Label::Grapple => LabelWire::Grapple,
            Label::Aim => LabelWire::Aim,
            Label::Discipline => LabelWire::Discipline,
            Label::Mortal => LabelWire::Mortal,
            Label::Animal => LabelWire::Animal,
            Label::Ghoul => LabelWire::Ghoul,
            Label::Zombie => LabelWire::Zombie,
            Label::Wraith => LabelWire::Wraith,
            Label::Werewolf => LabelWire::Werewolf,
            Label::Mummy => LabelWire::Mummy,
            Label::Mage => LabelWire::Mage,
            Label::Demon => LabelWire::Demon,
            Label::Changeling => LabelWire::Changeling,
            Label::Infernal => LabelWire::Infernal,
            Label::Flight => LabelWire::Flight,
            Label::MultiDiscipline => LabelWire::MultiDiscipline,
            Label::RequiresAnarch => LabelWire::RequiresAnarch,
            Label::MakesAnarch => LabelWire::MakesAnarch,
            Label::OperationAntigen => LabelWire::OperationAntigen,
            Label::Condemnation => LabelWire::Condemnation,
            Label::Derivative => LabelWire::Derivative,
            Label::Haven => LabelWire::Haven,
            Label::Watchtower => LabelWire::Watchtower,
            Label::Ammo => LabelWire::Ammo,
            Label::Boon => LabelWire::Boon,
            Label::Investment => LabelWire::Investment,
            Label::Melee => LabelWire::Melee,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Label {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match LabelWire::deserialize(d)? {
            LabelWire::Unique => Label::Unique,
            LabelWire::Location => Label::Location,
            LabelWire::HuntingGround => Label::HuntingGround,
            LabelWire::Weapon => Label::Weapon,
            LabelWire::Gun => Label::Gun,
            LabelWire::Vehicle => Label::Vehicle,
            LabelWire::Electronic => Label::Electronic,
            LabelWire::Archetype => Label::Archetype,
            LabelWire::Trifle => Label::Trifle,
            LabelWire::Contract => Label::Contract,
            LabelWire::Gehenna => Label::Gehenna,
            LabelWire::Title => Label::Title,
            LabelWire::OutOfTurn => Label::OutOfTurn,
            LabelWire::Frenzy => Label::Frenzy,
            LabelWire::Grapple => Label::Grapple,
            LabelWire::Aim => Label::Aim,
            LabelWire::Discipline => Label::Discipline,
            LabelWire::Mortal => Label::Mortal,
            LabelWire::Animal => Label::Animal,
            LabelWire::Ghoul => Label::Ghoul,
            LabelWire::Zombie => Label::Zombie,
            LabelWire::Wraith => Label::Wraith,
            LabelWire::Werewolf => Label::Werewolf,
            LabelWire::Mummy => Label::Mummy,
            LabelWire::Mage => Label::Mage,
            LabelWire::Demon => Label::Demon,
            LabelWire::Changeling => Label::Changeling,
            LabelWire::Infernal => Label::Infernal,
            LabelWire::Flight => Label::Flight,
            LabelWire::MultiDiscipline => Label::MultiDiscipline,
            LabelWire::RequiresAnarch => Label::RequiresAnarch,
            LabelWire::MakesAnarch => Label::MakesAnarch,
            LabelWire::OperationAntigen => Label::OperationAntigen,
            LabelWire::Condemnation => Label::Condemnation,
            LabelWire::Derivative => Label::Derivative,
            LabelWire::Haven => Label::Haven,
            LabelWire::Watchtower => Label::Watchtower,
            LabelWire::Ammo => Label::Ammo,
            LabelWire::Boon => Label::Boon,
            LabelWire::Investment => Label::Investment,
            LabelWire::Melee => Label::Melee,
        })
    }
}

#[derive(Serialize, Deserialize)]
#[cfg_attr(feature = "export", derive(schemars::JsonSchema))]
struct BodyWire {
    life: u8,
    strength: u8,
    bleed: u8,
}

impl Serialize for Body {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        BodyWire {
            life: self.life,
            strength: self.strength,
            bleed: self.bleed,
        }
        .serialize(s)
    }
}

impl<'de> Deserialize<'de> for Body {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let w = BodyWire::deserialize(d)?;
        Ok(Body {
            life: w.life,
            strength: w.strength,
            bleed: w.bleed,
        })
    }
}

#[cfg(feature = "export")]
macro_rules! impl_wire_schema {
    ($ty:ty, $wire:ty, $name:literal) => {
        impl schemars::JsonSchema for $ty {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed($name)
            }

            fn schema_id() -> std::borrow::Cow<'static, str> {
                std::borrow::Cow::Borrowed(concat!(module_path!(), "::", $name))
            }

            fn json_schema(g: &mut schemars::SchemaGenerator) -> schemars::Schema {
                <$wire as schemars::JsonSchema>::json_schema(g)
            }
        }
    };
}

#[cfg(feature = "export")]
impl_wire_schema!(Sect, SectWire, "Sect");
#[cfg(feature = "export")]
impl_wire_schema!(Title, TitleWire, "Title");
#[cfg(feature = "export")]
impl_wire_schema!(CardType, CardTypeWire, "CardType");
#[cfg(feature = "export")]
impl_wire_schema!(Label, LabelWire, "Label");
#[cfg(feature = "export")]
impl_wire_schema!(Body, BodyWire, "Body");

pub(crate) mod opt_copy_of {
    use super::*;

    pub fn serialize<S: Serializer>(
        v: &Option<(u8, [u8; DISCIPLINE_KEYS.len()])>,
        s: S,
    ) -> Result<S::Ok, S::Error> {
        v.as_ref().map(|(cap, lvls)| (*cap, &lvls[..])).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<(u8, [u8; DISCIPLINE_KEYS.len()])>, D::Error> {
        let raw = Option::<(u8, Vec<u8>)>::deserialize(d)?;
        Ok(raw.map(|(cap, lvls)| {
            let mut out = [0u8; DISCIPLINE_KEYS.len()];
            let n = lvls.len().min(out.len());
            out[..n].copy_from_slice(&lvls[..n]);
            (cap, out)
        }))
    }
}
