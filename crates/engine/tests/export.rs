//! Card AST export (`data/defs.json` + `data/defs.schema.json`) currency,
//! completeness, determinism, and JSON Schema validation.
#![cfg(feature = "export")]

use std::collections::HashSet;

use serde_json::Value;
use zvtes::cards::defs::DEFS;
use zvtes::cards::vampires::{MERGED, VAMPIRES};
use zvtes::crypt::CRYPT;
use zvtes::export::{defs_json, export_defs, schema_json, SCHEMA_VERSION};
use zvtes::library::LIBRARY;

#[test]
fn checked_in_defs_and_schema_are_current() {
    let defs_file = include_str!("../../../data/defs.json");
    assert!(
        defs_file == defs_json(),
        "data/defs.json is stale: cargo run -p zero-vtes-engine --features export --profile ci \
         --example export_defs -- --write"
    );
    let schema_file = include_str!("../../../data/defs.schema.json");
    assert!(
        schema_file == schema_json(),
        "data/defs.schema.json is stale: cargo run -p zero-vtes-engine --features export --profile ci \
         --example export_defs -- --write"
    );
}

#[test]
fn every_library_and_crypt_card_validates_against_schema() {
    let schema: Value =
        serde_json::from_str(include_str!("../../../data/defs.schema.json")).unwrap();
    let validator = jsonschema::validator_for(&schema).expect("defs.schema.json compiles");

    let raw = include_str!("../../../data/defs.json");
    let doc: Value = serde_json::from_str(raw).expect("defs.json is valid JSON");

    let from_struct = serde_json::to_value(export_defs()).expect("serialize DefsExport");
    assert_eq!(doc, from_struct);

    if let Some(err) = validator.iter_errors(&doc).next() {
        panic!(
            "data/defs.json failed schema validation: {err} at {}",
            err.instance_path
        );
    }

    assert_eq!(doc["schema_version"], Value::from(SCHEMA_VERSION));

    let lib = doc["library"].as_array().expect("library array");
    assert_eq!(lib.len(), LIBRARY.len());
    let mut lib_names = HashSet::with_capacity(lib.len());
    for (i, entry) in lib.iter().enumerate() {
        assert_eq!(entry["index"].as_u64(), Some(i as u64));
        assert_eq!(entry["card"]["id"].as_u64(), Some(LIBRARY[i].id as u64));
        assert_eq!(entry["card"]["name"].as_str(), Some(LIBRARY[i].name));
        assert_eq!(entry["def"]["name"].as_str(), Some(LIBRARY[i].name));
        lib_names.insert(LIBRARY[i].name);
    }
    for def in DEFS {
        assert!(
            lib_names.contains(def.name),
            "DEFS entry {:?} missing from exported library",
            def.name
        );
    }

    let crypt = doc["crypt"].as_array().expect("crypt array");
    assert_eq!(crypt.len(), CRYPT.len());
    let mut seen_vampires: HashSet<(&str, bool, Option<u8>)> = HashSet::new();
    let mut seen_merged: HashSet<(&str, Option<u8>)> = HashSet::new();
    for (i, entry) in crypt.iter().enumerate() {
        assert_eq!(entry["index"].as_u64(), Some(i as u64));
        assert_eq!(entry["card"]["id"].as_u64(), Some(CRYPT[i].id as u64));
        assert_eq!(entry["card"]["name"].as_str(), Some(CRYPT[i].name));
        if let Some(def) = entry["def"].as_object() {
            let name = def["name"].as_str().unwrap();
            let adv = def["adv"].as_bool().unwrap();
            let group = def["group"].as_u64().map(|g| g as u8);
            seen_vampires.insert((name, adv, group));
        }
        if CRYPT[i].adv {
            assert!(
                entry["merged_def"].is_null(),
                "adv crypt card {} should not carry merged_def",
                CRYPT[i].name
            );
        }
        if let Some(mdef) = entry["merged_def"].as_object() {
            let name = mdef["name"].as_str().unwrap();
            let group = mdef["group"].as_u64().map(|g| g as u8);
            seen_merged.insert((name, group));
        }
    }
    for v in VAMPIRES {
        assert!(
            seen_vampires.contains(&(v.name, v.adv, v.group)),
            "VAMPIRES entry ({:?}, adv={}, group={:?}) missing from export",
            v.name,
            v.adv,
            v.group
        );
    }
    for m in MERGED {
        assert!(
            seen_merged.contains(&(m.name, m.group)),
            "MERGED entry ({:?}, group={:?}) missing from export",
            m.name,
            m.group
        );
    }

    // `Modifier::BearerPrints` exports its full `Printed` AST array (not a card name).
    let bearer_prints_ok = lib.iter().any(|entry| {
        entry["def"]["modes"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|m| m["effects"].as_array().into_iter().flatten())
            .any(|e| {
                e.get("Layer")
                    .and_then(|m| m.get("BearerPrints"))
                    .and_then(|p| p.as_array())
                    .is_some_and(|arr| !arr.is_empty())
            })
    });
    assert!(
        bearer_prints_ok,
        "Modifier::BearerPrints should serialize as a non-empty Printed array in defs.json"
    );
}

#[test]
fn defs_json_and_schema_are_deterministic() {
    assert_eq!(defs_json(), defs_json());
    assert_eq!(schema_json(), schema_json());
}

#[test]
fn bearer_prints_layer_roundtrips_in_turn_snapshot() {
    use zvtes::cards::{Effect, Layer, Modifier, Scope};
    use zvtes::snapshot::TurnSnapshot;
    use zvtes::state::CardId;

    let bp = DEFS
        .iter()
        .flat_map(|d| d.modes.iter())
        .flat_map(|m| m.effects.iter())
        .find_map(|e| match *e {
            Effect::Layer(m @ Modifier::BearerPrints(_)) => Some(m),
            _ => None,
        })
        .expect("a card with Modifier::BearerPrints");

    let mut snap = TurnSnapshot::default();
    snap.state.layers.push(Layer {
        scope: Scope::InPlay,
        modifier: bp,
        source: CardId(0),
    });
    let json = serde_json::to_string(&snap).expect("serialize TurnSnapshot");
    let decoded: TurnSnapshot = serde_json::from_str(&json).expect("deserialize TurnSnapshot");
    assert_eq!(decoded.state.layers, snap.state.layers);
}
