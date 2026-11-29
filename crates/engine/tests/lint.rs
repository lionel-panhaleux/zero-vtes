//! Conventions of the engine's code, checked (docs/engine.md §3).

use std::collections::HashSet;

use zvtes::crypt::CRYPT;
use zvtes::library::LIBRARY;

/// Engine files read by the lints: the hand-written ones, without the
/// definitions (where card names belong) and the generated tables; the
/// env crate's too (`env/…`), agent code held to the same conventions.
fn engine_sources() -> Vec<(String, String)> {
    let engine = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let env = concat!(env!("CARGO_MANIFEST_DIR"), "/../env/src");
    let mut out = Vec::new();
    for (prefix, root) in [("", engine), ("env/", env)] {
        let mut dirs = vec![std::path::PathBuf::from(root)];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let rel = format!(
                    "{prefix}{}",
                    path.strip_prefix(root).unwrap().to_string_lossy()
                );
                let skip = [
                    "cards/defs.rs",
                    "cards/vampires.rs",
                    "crypt.rs",
                    "library.rs",
                    "twda.rs",
                    "decks.rs",
                ];
                if rel.ends_with(".rs") && !skip.contains(&rel.as_str()) {
                    out.push((rel, std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
    }
    out.sort();
    out
}

/// The string literals of a source, comments and `#[cfg(test)]` modules
/// left out.
fn literals(src: &str) -> Vec<(usize, String)> {
    let code = src.split("#[cfg(test)]").next().unwrap_or(src);
    let mut out = Vec::new();
    for (n, line) in code.lines().enumerate() {
        let line = line.split("//").next().unwrap_or("");
        let mut rest = line;
        while let Some(start) = rest.find('"') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('"') else { break };
            out.push((n + 1, after[..end].to_string()));
            rest = &after[end + 1..];
        }
    }
    out
}

/// Card names in engine code, each with its reason: everything else a card
/// prints lives in its definition (CLAUDE.md, docs/engine.md §4). An entry
/// no longer found fails as stale.
const CARD_NAMES_ALLOWED: &[(&str, &str, &str)] = &[
    (
        "actions.rs",
        "Mithraeum, London, The",
        "the Mithraic Mysteries membership test",
    ),
    (
        "actions.rs",
        "Mithraic Cultist",
        "the Mithraic Mysteries membership test",
    ),
    (
        "state.rs",
        "Mithras",
        "the Mithraic Mysteries membership test",
    ),
    (
        "state.rs",
        "Regent",
        "a title's name (the Regent is unique)",
    ),
    (
        "influence.rs",
        "Anarch Convert",
        "the rulebook's Anarch Convert, a crypt rule",
    ),
    (
        "ousting.rs",
        "Life Boon",
        "the oust bookkeeping it is named in",
    ),
];

#[test]
fn no_card_name_in_engine_code() {
    let names: HashSet<&str> = LIBRARY
        .iter()
        .map(|c| c.name)
        .chain(CRYPT.iter().map(|c| c.name))
        .collect();
    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut found = Vec::new();
    for (file, src) in engine_sources() {
        for (line, lit) in literals(&src) {
            if !names.contains(lit.as_str()) {
                continue;
            }
            seen.insert((file.clone(), lit.clone()));
            let allowed = CARD_NAMES_ALLOWED
                .iter()
                .any(|(f, n, _)| *f == file && *n == lit);
            if !allowed {
                found.push(format!("{file}:{line}: \"{lit}\""));
            }
        }
    }
    let stale: Vec<_> = CARD_NAMES_ALLOWED
        .iter()
        .filter(|(f, n, _)| !seen.contains(&(f.to_string(), n.to_string())))
        .map(|(f, n, _)| format!("{f}: \"{n}\""))
        .collect();
    assert!(
        found.is_empty(),
        "card names in engine code (move them to the card's definition, or \
         allow one with its reason in CARD_NAMES_ALLOWED):\n{}",
        found.join("\n")
    );
    assert!(stale.is_empty(), "stale entries:\n{}", stale.join("\n"));
}

/// Pool and blood go down through their primitives only (`Seat::lose_pool`,
/// `GameState::lose_blood` and the setters beside them), which break a
/// withdrawal (rulebook "Withdrawing from the Game"); pool goes up through
/// `GameState::gain_pool` only (The Rising); a blood gain may add in place.
#[test]
fn pool_and_blood_go_down_through_their_primitives() {
    let primitives = [
        "lose_pool",
        "gain_pool",
        "set_pool",
        "lose_blood",
        "set_blood",
        "clear_blood",
        "raise_blood",
    ];
    let writes = [".pool -=", ".pool +=", ".pool = ", ".blood -=", ".blood = "];
    let ends = [".pool =", ".blood ="];
    let mut found = Vec::new();
    for (file, src) in engine_sources() {
        let code = src.split("#[cfg(test)]").next().unwrap_or(&src);
        let mut within = "";
        for (n, line) in code.lines().enumerate() {
            let line = line.split("//").next().unwrap_or("");
            if let Some((_, name)) = line.split_once("fn ") {
                within = name.split(['(', '<']).next().unwrap_or("");
            }
            let raw = writes.iter().any(|w| line.contains(w))
                || ends.iter().any(|w| line.trim_end().ends_with(w))
                || line.contains("&mut ") && (line.contains(".blood;") || line.contains(".pool;"));
            if raw && !(file == "state.rs" && primitives.contains(&within)) {
                found.push(format!("{file}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "pool or blood written in place (use lose_pool / lose_blood or their setters):\n{}",
        found.join("\n")
    );
}

/// The Edge is lost only through `Engine::lose_edge`: Sennadurek reads
/// every loss (`Hook::MethuselahLosesEdge`).
#[test]
fn the_edge_is_lost_through_lose_edge() {
    let mut found = Vec::new();
    for (file, src) in engine_sources() {
        let code = src.split("#[cfg(test)]").next().unwrap_or(&src);
        let mut within = "";
        for (n, line) in code.lines().enumerate() {
            let line = line.split("//").next().unwrap_or("");
            if let Some((_, name)) = line.split_once("fn ") {
                within = name.split(['(', '<']).next().unwrap_or("");
            }
            let lost = line.contains("has_edge = false") || line.contains("has_edge, false");
            if lost && within != "lose_edge" {
                found.push(format!("{file}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "the Edge cleared in place (use Engine::lose_edge):\n{}",
        found.join("\n")
    );
}

/// No to-do markers in the repository's code: work found on the way is
/// done now or goes on `BOARD.md` through `/intake` (CLAUDE.md,
/// docs/principles.md). The markers are spelled in pieces so this file passes.
#[test]
fn no_todo_in_code() {
    let repo = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let mut dirs: Vec<std::path::PathBuf> = ["crates", "scripts", "train", "deploy"]
        .iter()
        .map(|d| std::path::Path::new(repo).join(d))
        .collect();
    let markers = [
        concat!("TO", "DO"),
        concat!("FIX", "ME"),
        concat!("X", "XX"),
    ];
    let mut found = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if path.is_dir() {
                if !["target", "node_modules", "build", "__pycache__"].contains(&name.as_str())
                    && !name.starts_with('.')
                {
                    dirs.push(path);
                }
                continue;
            }
            let code = [".rs", ".py", ".ts", ".mjs", ".sh"];
            if !code.iter().any(|ext| name.ends_with(ext)) {
                continue;
            }
            // The tables generated from KRCG's data carry its names verbatim
            // (a TWDA event's name ends in the third marker).
            let generated = ["crypt.rs", "library.rs", "twda.rs"];
            if path.parent().is_some_and(|p| p.ends_with("engine/src"))
                && generated.contains(&name.as_str())
            {
                continue;
            }
            let Ok(src) = std::fs::read_to_string(&path) else {
                continue;
            };
            for (n, line) in src.lines().enumerate() {
                let words = line.split(|c: char| !c.is_ascii_alphanumeric());
                if words.into_iter().any(|w| markers.contains(&w)) {
                    found.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "to-do markers in code:\n{}",
        found.join("\n")
    );
}

/// Definitions whose quoted text grants a "during" ability with no ability
/// of theirs `limited` (or none: the grant a rider of a played card), each
/// with how it is once all the same. An entry no longer flagged fails as
/// stale.
const DURING_ONCE_ELSEWHERE: &[(&str, &str)] = &[
    (
        "HUNT_CLUB",
        "\"may not cast votes or ballots during a referendum\" a bar on its bearer's votes, no ability",
    ),
    (
        "QUFUR_AM_HERU",
        "\"during your next influence phase\" one move out of the ash heap, no ability (GameState::ash_returns: one card, gone once moved)",
    ),
    (
        "EBONY_FOX_HUNT",
        "\"you may play this card during your turn\" a permission to play it, no ability: one play",
    ),
    (
        "WINGED_SECOND",
        "\"during normal strike resolution\" its strike in the normal pair of each round, no ability (Side::second)",
    ),
    (
        "INTERNAL_RECURSION",
        "a reaction card's strike granted for one combat, no ability (BlockRider::CombatEndsStrike)",
    ),
    (
        "STATIC_VIRTUE",
        "\"during your last influence phase\" its condition, no ability: a master card's one play",
    ),
    (
        "INFORMANT",
        "its unlock-phase look a rider, fired once in the phase (Effect::HandSeenByReadyClanControllers)",
    ),
    (
        "DESALLE",
        "a printed burn each attempting Sabbat vampire uses once an action (ActionCtx::printed_burned)",
    ),
    (
        "TERRIFISTO",
        "a single choice at his referendum's tally (Interrupt::DamageVoterForBlood)",
    ),
    (
        "MONOMANCY",
        "its combat's end offered once (`Side::end_option` taken), the first round only",
    ),
    (
        "EMERGENCY_PREPARATIONS",
        "a card played in the minion phase, gone to the ash heap",
    ),
    (
        "ANIMA_GATHERING",
        "its stay-locked choice asked once as its bearer would unlock in the unlock phase",
    ),
    ("GREY_THORNE", "an unlock phase rider, offered once a phase"),
    (
        "CRUSADE_ROME",
        "its unlock asked once, as its next discard phase begins (Interrupt::MayUnlock)",
    ),
    (
        "CONTINGENCY_PLANNING",
        "\"during your turn\" lets an out-of-turn master be played then: a card, spent",
    ),
    (
        "WHITE_NIGHTS_MASSACRE",
        "a discard phase rider that burns its card as it resolves",
    ),
    (
        "JOURNAL_OF_HRORSH",
        "\"except during an action\": its use removes its Salubri, the Journal burned",
    ),
    (
        "RACHEL_BRANDYWINE",
        "asked once as the discard phase ends, its list of discards taken",
    ),
    (
        "ALAN_SOVEREIGN_ADV",
        "unmerged, no [MERGED] text: ALAN_SOVEREIGN_MERGED's ability, offered once a phase",
    ),
    (
        "AL_ASHRAD",
        "a standing permission: every first-round strike requiring Blood Sorcery",
    ),
    ("BEAST_MELD", "a prevention allowance counted down"),
    (
        "BUSINESS_PRESSURE",
        "votes bought in the card's own resolution",
    ),
    (
        "CALL_THE_WILD_HUNT",
        "the card's own damage, X set as it is played",
    ),
    ("COAGULATED_ENTITY", "a prevention allowance counted down"),
    (
        "EYES_OF_THE_WILD",
        "its burn grant removed as it is used (rules-qa 79.1)",
    ),
    (
        "FIENDISH_TONGUE",
        "a one-shot discard-phase hook, taken as used",
    ),
    (
        "JOE_BOOT_HILL",
        "the maneuver his own action's combat grants, no ability",
    ),
    (
        "MARTHE_DIZIER",
        "her cards of the combat taken out as one is taken back",
    ),
    (
        "MATTHEW",
        "a printed reduction, spent once each turn (Baldesar's turn use)",
    ),
    ("MONOCLE_OF_CLARITY", "no engine effect (rules-qa 68.11)"),
    (
        "MUSTAFA",
        "each older Toreador once (a forced-yet requirement)",
    ),
    (
        "NEFERTITI_ADV",
        "the [MERGED] unlock, inert without the base card",
    ),
    ("ONE_WITH_THE_LAND", "a no-strike flag set once"),
    ("ORLANDO_ORIUNDUS", "passive vote doubling, no choice"),
    ("PAULO_DE_CASTILLE", "a one-shot as he enters play"),
    (
        "PRECOGNITION",
        "a per-round prevention granted by the block",
    ),
    ("SHOW_OF_FORCE", "its strength option taken once"),
    (
        "SHROUDSIGHT",
        "a one-shot move after resolution: `ActionCtx::ash_to_top` taken",
    ),
    (
        "SPECTRAL_SERVITOR",
        "one burn-unless-pool choice each unlock phase",
    ),
    ("TRAP", "automatic presses, no choice"),
    ("UNLEASH_HELLS_FURY", "a status for the action, no choice"),
    (
        "FATA_AMRIA",
        "its burn instead of unlocking asked once as its bearer would unlock in the unlock phase",
    ),
    (
        "PUTREFACTION",
        "its burn instead of unlocking asked once in its bearer's unlock phase (Fata Amria's)",
    ),
    (
        "GANGREL_CONSPIRACY",
        "\"during your turn\" lets an out-of-turn master be played then: a card, spent",
    ),
    (
        "HAVEN_AFFINITY",
        "a play permission (the superior level), no ability of its own",
    ),
    (
        "SHOTGUN_RITUAL",
        "a combat card's permission for its round (Lasting::FirstRoundSorceryStrikes), no ability",
    ),
    (
        "TWISTING_THE_KNIFE",
        "\"only one … may be played … during a strike phase\": its play's Limit::PerExchange, no ability",
    ),
];

/// Whether an ability is once in its span: a `Limit`, phase windows only
/// (once per phase by default, `Window::is_phase`), or a cost spending the
/// card or its host's unlock.
fn limited(ab: &zvtes::cards::ModeDef) -> bool {
    use zvtes::cards::Effect as E;
    ab.limit.is_some()
        || (!ab.windows.is_empty() && ab.windows.iter().all(|w| w.is_phase()))
        || ab
            .effects
            .iter()
            .any(|e| matches!(e, E::LockSelf | E::LockHost | E::BurnSelf | E::BurnSource))
}

/// "During X, … can …" is once per X (rules-digest D7, rules-qa 79.1): a
/// definition whose quoted text grants a "during" ability has an ability
/// of its own `limited`, or says how it is once in `DURING_ONCE_ELSEWHERE`.
/// It reads the `pub static` definitions (the macro families carry no
/// quoted text); it cannot tell which ability the text's sentence is, nor
/// read what an effect grants (a rider's once-ness is its exception's reason and its
/// test's, add-cards §4).
#[test]
fn during_abilities_are_once() {
    use zvtes::cards::{defs::DEFS, vampires::VAMPIRES};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/");
    // (const, name, adv, group) of each definition granting a "during"
    // ability.
    let mut granting = Vec::new();
    for file in ["defs.rs", "vampires.rs"] {
        let src = std::fs::read_to_string(format!("{root}{file}")).unwrap();
        let lines: Vec<&str> = src.lines().collect();
        let mut doc = String::new();
        for (i, line) in lines.iter().enumerate() {
            if let Some(d) = line.strip_prefix("///") {
                doc.push(' ');
                doc.push_str(d.trim());
                continue;
            }
            if line.starts_with("#[") {
                continue;
            }
            let def = line
                .strip_prefix("pub static ")
                .filter(|l| l.contains(": CardDef = ") || l.contains(": VampireDef = "));
            let text = std::mem::take(&mut doc);
            let Some(def) = def else { continue };
            let quoted = text.split('"').nth(1).unwrap_or("");
            let grants = quoted.split(['.', ':']).any(|s| {
                let s = s.to_lowercase();
                let words: Vec<&str> = s.split(|c: char| !c.is_alphanumeric()).collect();
                words.contains(&"during")
                    && (words.contains(&"can") || words.contains(&"may"))
                    && !s.contains("only usable during")
            });
            if !grants {
                continue;
            }
            let body: Vec<&str> = lines[i..]
                .iter()
                .take_while(|l| **l != "};")
                .copied()
                .collect();
            let field = |key: &str| {
                body.iter()
                    .find_map(|l| l.trim().strip_prefix(key))
                    .map(|v| v.trim_end_matches(',').to_string())
            };
            let name = field("name: ").map(|n| n.trim_matches('"').replace("\\\"", "\""));
            granting.push((
                def.split(':').next().unwrap().to_string(),
                name.expect("a name"),
                field("adv: ").as_deref() == Some("true"),
                field("group: Some(").map(|g| g.trim_end_matches(')').to_string()),
            ));
        }
    }
    let mut flagged = Vec::new();
    for (konst, name, adv, group) in &granting {
        let abilities = DEFS
            .iter()
            .find(|d| d.name == name)
            .map(|d| d.abilities)
            .or_else(|| {
                VAMPIRES
                    .iter()
                    .find(|v| {
                        v.name == name && v.adv == *adv && v.group.map(|g| g.to_string()) == *group
                    })
                    .map(|v| v.abilities)
            })
            .or_else(|| {
                zvtes::cards::vampires::MERGED
                    .iter()
                    .find(|v| v.name == name && v.adv == *adv && konst.ends_with("_MERGED"))
                    .map(|v| v.abilities)
            });
        let abilities =
            abilities.unwrap_or_else(|| panic!("{konst}: in neither DEFS, VAMPIRES nor MERGED"));
        if !abilities.iter().any(limited) {
            flagged.push(konst.clone());
        }
    }
    let unexplained: Vec<_> = flagged
        .iter()
        .filter(|n| !DURING_ONCE_ELSEWHERE.iter().any(|(e, _)| e == n))
        .collect();
    let stale: Vec<_> = DURING_ONCE_ELSEWHERE
        .iter()
        .filter(|(e, _)| !flagged.iter().any(|n| n == e))
        .map(|(e, _)| e)
        .collect();
    assert!(
        unexplained.is_empty(),
        "\"during\" abilities with no limit (rules-digest D7: once per span; \
         or say how it is once in DURING_ONCE_ELSEWHERE): {unexplained:?}"
    );
    assert!(stale.is_empty(), "stale entries: {stale:?}");
}

// Rulebook glossary "Steal (a card)": "You cannot steal a card from
// yourself" (owner, rules-qa 90.4): every steal of a card in play targets
// another Methuselah's (`NotControlled` in its target), whatever the text
// prints. Chameleon's "take control" may take one's own vampire, its ruling
// over the glossary (LSJ 20080803-2: "to make it Anarch").
// New Management's "take control" may take one's own location (LSJ
// 20080803-2), a legal no-op. Reindoctrination takes control "if another
// Methuselah controls" its Gargoyle, its own re-enslaved, not stolen.
#[test]
fn steals_never_target_ones_own_cards() {
    use zvtes::cards::{defs::DEFS, vampires::VAMPIRES, Effect, ModeDef, Requirement};
    let steals = |m: &ModeDef| {
        m.effects.iter().any(|e| {
            matches!(
                e,
                Effect::StealTargetCard
                    | Effect::StealTargetAlly
                    | Effect::StealTargetVampire
                    | Effect::StealLocation
                    | Effect::StealTargetTitle
            )
        })
    };
    let mut bad = Vec::new();
    let defs = DEFS
        .iter()
        .map(|d| (d.name, d.modes.iter().chain(d.abilities)));
    let vamps = VAMPIRES
        .iter()
        .map(|d| (d.name, [].iter().chain(d.abilities)));
    for (name, modes) in defs
        .map(|(n, m)| (n, m.collect::<Vec<_>>()))
        .chain(vamps.map(|(n, m)| (n, m.collect::<Vec<_>>())))
    {
        for (i, m) in modes.iter().enumerate() {
            if steals(m)
                && name != "Chameleon"
                && name != "New Management"
                && name != "Reindoctrination"
                && !m
                    .target
                    .is_some_and(|t| t.filter.contains(&Requirement::NotControlled))
            {
                bad.push(format!("{name} #{i}"));
            }
        }
    }
    assert!(bad.is_empty(), "steals without NotControlled: {bad:?}");
}
