//! The checked-in contract files are current (`cargo test -p zvtes-api
//! --features schema`): `schema.json` and `openapi.json` what the types
//! generate (regenerate with the `schema` example), protocol §2's client
//! the runnable script, the page's version the crate's.
#![cfg(feature = "schema")]

#[test]
fn the_checked_in_schema_is_current() {
    let file = include_str!("../schema.json");
    assert!(
        file.trim_end() == zvtes_api::schema::json(),
        "crates/api/schema.json is stale: cargo run -p zvtes-api --features schema \
         --example schema > crates/api/schema.json"
    );
}

#[test]
fn the_checked_in_openapi_is_current() {
    let file = include_str!("../openapi.json");
    assert!(
        file.trim_end() == zvtes_api::openapi::json(),
        "crates/api/openapi.json is stale: cargo run -p zvtes-api --features schema \
         --example schema openapi > crates/api/openapi.json"
    );
}

/// protocol §2's minimal client is the runnable `scripts/minimal_client.py`.
#[test]
fn the_minimal_client_is_the_runnable_one() {
    let doc = include_str!("../../../docs/protocol.md");
    let at = doc.find("### A minimal client").expect("§2's client");
    let start = doc[at..].find("```python\n").expect("its code") + at + "```python\n".len();
    let end = doc[start..].find("\n```").expect("its end") + start;
    let script = include_str!("../../../scripts/minimal_client.py");
    assert!(
        doc[start..end] == *script.trim_end(),
        "docs/protocol.md §2's client differs from scripts/minimal_client.py"
    );
}

/// docs/protocol.md's "Version **X**" is `PROTOCOL_VERSION`.
#[test]
fn the_pages_version_is_the_protocols() {
    let doc = include_str!("../../../docs/protocol.md");
    let at = doc.find("Version **").expect("the page's version") + "Version **".len();
    let end = doc[at..].find("**").expect("its end") + at;
    assert_eq!(
        &doc[at..end],
        zvtes_api::PROTOCOL_VERSION,
        "docs/protocol.md's version line"
    );
}

#[test]
fn openapi_enums_and_unions_are_normalized_for_scalar() {
    let oa: serde_json::Value =
        serde_json::from_str(&zvtes_api::openapi::json()).expect("valid openapi json");
    let schemas = oa["components"]["schemas"]
        .as_object()
        .expect("components.schemas");

    for (name, schema) in schemas {
        if let Some(branches) = schema.get("oneOf").and_then(|v| v.as_array()) {
            let all_string_enums = !branches.is_empty()
                && branches.iter().all(|b| {
                    b.get("type").and_then(|v| v.as_str()) == Some("string")
                        && b.get("properties").is_none()
                });
            assert!(
                !all_string_enums,
                "openapi schema {name} still has fragmented string-enum oneOf"
            );
        }
    }

    for name in [
        "OptionKind",
        "Window",
        "Purpose",
        "EffectKind",
        "ActionKind",
    ] {
        let s = &schemas[name];
        assert_eq!(s["type"], "string", "{name} should be a flat string enum");
        assert!(
            s["enum"].as_array().is_some_and(|a| !a.is_empty()),
            "{name} should list enum values"
        );
        assert!(
            s["x-enum-descriptions"]
                .as_object()
                .is_some_and(|m| !m.is_empty()),
            "{name} should carry x-enum-descriptions"
        );
    }

    for (name, tag) in [("Event", "kind"), ("In", "type"), ("Out", "type")] {
        let s = &schemas[name];
        assert_eq!(
            s["discriminator"]["propertyName"], tag,
            "{name} should declare discriminator.{tag}"
        );
        for branch in s["oneOf"].as_array().expect("oneOf") {
            let expected = branch["properties"][tag]["const"]
                .as_str()
                .expect("tag const");
            assert_eq!(
                branch["title"].as_str(),
                Some(expected),
                "{name} variant should carry title={expected}"
            );
        }
    }
}
