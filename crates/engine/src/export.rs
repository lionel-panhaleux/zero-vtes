//! Canonical card AST export (`data/defs.json`) and its JSON Schema
//! (`data/defs.schema.json`), gated behind `feature = "export"`.

use std::borrow::Cow;
use std::fmt::Write;

use schemars::{schema_for, JsonSchema, Schema, SchemaGenerator};
use serde::{Serialize, Serializer};

use crate::cards::{self, vampires, CardDef, VampireDef};
use crate::crypt::{CryptCard, Sect, Title, CRYPT};
use crate::library::{Body, CardType, Cost, Label, LibraryCard, Mode, LIBRARY};

/// Export format version bumped on breaking structural changes.
pub const SCHEMA_VERSION: u32 = 1;

/// Complete canonical card AST export of the engine's library, crypt, and
/// synthetic minion definitions.
#[derive(Serialize, JsonSchema)]
pub struct DefsExport {
    pub schema_version: u32,
    pub library: Vec<LibraryEntry>,
    pub crypt: Vec<CryptEntry>,
    pub synthetic: SyntheticDefs,
}

#[derive(Serialize, JsonSchema)]
pub struct LibraryEntry {
    /// Index into `LIBRARY`.
    pub index: u16,
    pub card: &'static LibraryCard,
    pub def: &'static CardDef,
}

#[derive(Serialize, JsonSchema)]
pub struct CryptEntry {
    /// Index into `CRYPT`.
    pub index: u16,
    pub card: &'static CryptCard,
    pub def: Option<&'static VampireDef>,
    pub merged_def: Option<&'static VampireDef>,
}

#[derive(Serialize, JsonSchema)]
pub struct SyntheticDefs {
    pub great_beast: &'static VampireDef,
    pub recruited_slave: &'static VampireDef,
    pub represented_rush: &'static VampireDef,
}

/// Build the full AST export in canonical `LIBRARY` / `CRYPT` order.
pub fn export_defs() -> DefsExport {
    let library = LIBRARY
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let index = u16::try_from(i).expect("LIBRARY fits u16");
            let def = cards::lookup(index)
                .unwrap_or_else(|| panic!("missing CardDef for LIBRARY[{index}] ({})", card.name));
            LibraryEntry { index, card, def }
        })
        .collect();
    let crypt = CRYPT
        .iter()
        .enumerate()
        .map(|(i, card)| {
            let index = u16::try_from(i).expect("CRYPT fits u16");
            CryptEntry {
                index,
                card,
                def: cards::vampire(index),
                merged_def: (!card.adv).then(|| cards::merged_def(index)).flatten(),
            }
        })
        .collect();
    DefsExport {
        schema_version: SCHEMA_VERSION,
        library,
        crypt,
        synthetic: SyntheticDefs {
            great_beast: &vampires::GREAT_BEAST,
            recruited_slave: &vampires::RECRUITED_SLAVE,
            represented_rush: &vampires::REPRESENTED_RUSH,
        },
    }
}

/// Canonical one-card-per-line JSON export (deterministic, compact git diffs).
pub fn defs_json() -> String {
    let data = export_defs();
    let mut out = String::with_capacity(4 * 1024 * 1024);
    out.push_str("{\n");
    writeln!(out, "  \"schema_version\": {},", data.schema_version).unwrap();
    out.push_str("  \"library\": [\n");
    for (i, entry) in data.library.iter().enumerate() {
        out.push_str("    ");
        out.push_str(&serde_json::to_string(entry).expect("serialize LibraryEntry"));
        if i + 1 < data.library.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ],\n");
    out.push_str("  \"crypt\": [\n");
    for (i, entry) in data.crypt.iter().enumerate() {
        out.push_str("    ");
        out.push_str(&serde_json::to_string(entry).expect("serialize CryptEntry"));
        if i + 1 < data.crypt.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ],\n");
    out.push_str("  \"synthetic\": {\n");
    writeln!(
        out,
        "    \"great_beast\": {},",
        serde_json::to_string(data.synthetic.great_beast).expect("serialize great_beast")
    )
    .unwrap();
    writeln!(
        out,
        "    \"recruited_slave\": {},",
        serde_json::to_string(data.synthetic.recruited_slave).expect("serialize recruited_slave")
    )
    .unwrap();
    writeln!(
        out,
        "    \"represented_rush\": {}",
        serde_json::to_string(data.synthetic.represented_rush).expect("serialize represented_rush")
    )
    .unwrap();
    out.push_str("  }\n");
    out.push_str("}\n");
    out
}

/// Pretty JSON Schema (draft 2020-12) for [`DefsExport`].
pub fn schema_json() -> String {
    let schema = schema_for!(DefsExport);
    let mut s = serde_json::to_string_pretty(&schema).expect("serialize DefsExport schema");
    s.push('\n');
    s
}

// Serde + JsonSchema impls for generated static table types (`library.rs` /
// `crypt.rs`) kept here so generated tables stay untouched.

#[derive(Serialize, JsonSchema)]
enum CostWire {
    None,
    Fixed(u8),
    X,
}

impl Serialize for Cost {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match *self {
            Cost::None => CostWire::None,
            Cost::Fixed(n) => CostWire::Fixed(n),
            Cost::X => CostWire::X,
        }
        .serialize(s)
    }
}

impl JsonSchema for Cost {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Cost")
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Borrowed(concat!(module_path!(), "::Cost"))
    }

    fn json_schema(g: &mut SchemaGenerator) -> Schema {
        CostWire::json_schema(g)
    }
}

#[derive(Serialize, JsonSchema)]
struct ModeWire<'a> {
    tags: &'a [&'a str],
    windows: &'a [&'a str],
    flags: &'a [&'a str],
}

impl Serialize for Mode {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let Mode {
            tags,
            windows,
            flags,
        } = *self;
        ModeWire {
            tags,
            windows,
            flags,
        }
        .serialize(s)
    }
}

impl JsonSchema for Mode {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("Mode")
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Borrowed(concat!(module_path!(), "::Mode"))
    }

    fn json_schema(g: &mut SchemaGenerator) -> Schema {
        ModeWire::json_schema(g)
    }
}

#[derive(Serialize, JsonSchema)]
struct LibraryCardWire<'a> {
    id: u32,
    name: &'a str,
    types: &'a [CardType],
    disciplines: &'a [&'a str],
    clans: &'a [&'a str],
    blood_cost: Cost,
    pool_cost: Cost,
    conviction_cost: Cost,
    burn_option: bool,
    combo: bool,
    labels: &'a [Label],
    body: Option<Body>,
    modes: &'a [Mode],
    path: Option<&'a str>,
}

impl Serialize for LibraryCard {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let LibraryCard {
            id,
            name,
            types,
            disciplines,
            clans,
            blood_cost,
            pool_cost,
            conviction_cost,
            burn_option,
            combo,
            labels,
            body,
            modes,
            path,
        } = *self;
        LibraryCardWire {
            id,
            name,
            types,
            disciplines,
            clans,
            blood_cost,
            pool_cost,
            conviction_cost,
            burn_option,
            combo,
            labels,
            body,
            modes,
            path,
        }
        .serialize(s)
    }
}

impl JsonSchema for LibraryCard {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("LibraryCard")
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Borrowed(concat!(module_path!(), "::LibraryCard"))
    }

    fn json_schema(g: &mut SchemaGenerator) -> Schema {
        LibraryCardWire::json_schema(g)
    }
}

#[derive(Serialize, JsonSchema)]
struct CryptCardWire<'a> {
    id: u32,
    name: &'a str,
    capacity: u8,
    group: u8,
    clan: &'a str,
    disciplines: &'a [&'a str],
    sect: Option<Sect>,
    imbued: bool,
    title: Title,
    merged_title: Option<Title>,
    merged_sect: Option<Sect>,
    adv: bool,
    path: Option<&'a str>,
    infernal: bool,
    black_hand: bool,
    seraph: bool,
    unique: bool,
    blood_cursed: bool,
    scarce: bool,
    sterile: bool,
    red_list: bool,
    circle: Option<&'a str>,
    slave: Option<&'a str>,
}

impl Serialize for CryptCard {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let CryptCard {
            id,
            name,
            capacity,
            group,
            clan,
            disciplines,
            sect,
            imbued,
            title,
            merged_title,
            merged_sect,
            adv,
            path,
            infernal,
            black_hand,
            seraph,
            unique,
            blood_cursed,
            scarce,
            sterile,
            red_list,
            circle,
            slave,
        } = *self;
        CryptCardWire {
            id,
            name,
            capacity,
            group,
            clan,
            disciplines,
            sect,
            imbued,
            title,
            merged_title,
            merged_sect,
            adv,
            path,
            infernal,
            black_hand,
            seraph,
            unique,
            blood_cursed,
            scarce,
            sterile,
            red_list,
            circle,
            slave,
        }
        .serialize(s)
    }
}

impl JsonSchema for CryptCard {
    fn schema_name() -> Cow<'static, str> {
        Cow::Borrowed("CryptCard")
    }

    fn schema_id() -> Cow<'static, str> {
        Cow::Borrowed(concat!(module_path!(), "::CryptCard"))
    }

    fn json_schema(g: &mut SchemaGenerator) -> Schema {
        CryptCardWire::json_schema(g)
    }
}
