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
                let skip_files = ["crypt.rs", "library.rs", "twda.rs", "decks.rs"];
                let skip_dirs = ["cards/defs/", "cards/vampires/"];
                if rel.ends_with(".rs")
                    && !skip_files.contains(&rel.as_str())
                    && !skip_dirs.iter().any(|d| rel.starts_with(d))
                {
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
/// prints lives in its definition (AGENTS.md, docs/engine.md §4). An entry
/// no longer found fails as stale.
const CARD_NAMES_ALLOWED: &[(&str, &str, &str)] = &[
    (
        "actions/ctx.rs",
        "Mithraeum, London, The",
        "the Mithraic Mysteries membership test",
    ),
    (
        "actions/ctx.rs",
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
/// done now or goes on `BOARD.md` through `/intake` (AGENTS.md,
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

/// Sorted `(filename, source)` pairs for every `.rs` file in `dir`.
fn rs_files(dir: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            out.push((name, std::fs::read_to_string(&path).unwrap()));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// "During X, … can …" is once per X (rules-digest D7, rules-qa 79.1): a
/// definition whose quoted text grants a "during" ability has an ability of
/// its own `limited`, or says how it is once in `DURING_ONCE_ELSEWHERE`. It
/// reads the `pub static` definitions (the macro families carry no quoted
/// text); it cannot tell which ability the text's sentence is, nor read what
/// an effect grants (a rider's once-ness is its exception's reason and its
/// test's, add-cards §4).
#[test]
fn during_abilities_are_once() {
    use zvtes::cards::{defs::DEFS, vampires::VAMPIRES};
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/");
    // (const, name, adv, group) of each definition granting a "during"
    // ability.
    let mut granting = Vec::new();
    for dir in ["defs", "vampires"] {
        for (_file, src) in rs_files(&format!("{root}{dir}")) {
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

/// Every `Limit::PerPhaseEach` / `Limit::PerPhaseEachTarget` must sit on an
/// ability where the engine actually enforces it (never on a card play mode,
/// `PerPhaseEachTarget` on a minion target only, and scoped to a phase), and
/// every phase-gated `Window::AnyImpulse` ability must be `limited` so a
/// multi-ability card cannot hide an unlimited "during" ability behind another
/// limited one (rules-digest D7, rules-qa 6.6).
#[test]
fn per_phase_limits_are_enforced() {
    use zvtes::cards::{
        defs::DEFS,
        vampires::{MERGED, VAMPIRES},
        Effect, Limit, Requirement, TargetKind, Window,
    };

    let has_phase_gate = |r: &[Requirement]| {
        r.iter().any(|req| {
            matches!(
                req,
                Requirement::OwnMinionPhase
                    | Requirement::OthersMinionPhase
                    | Requirement::InMasterPhase
            )
        })
    };

    let mut bad = Vec::new();
    for def in DEFS {
        for (mi, m) in def.modes.iter().enumerate() {
            if matches!(
                m.limit,
                Some(Limit::PerPhaseEach | Limit::PerPhaseEachTarget)
            ) {
                bad.push(format!(
                    "{} mode #{mi}: {:?} is ignored on card-play modes",
                    def.name,
                    m.limit.unwrap()
                ));
            }
        }
    }

    let sources = DEFS
        .iter()
        .map(|d| (d.name, d.abilities))
        .chain(VAMPIRES.iter().map(|v| (v.name, v.abilities)))
        .chain(MERGED.iter().map(|v| (v.name, v.abilities)));

    for (name, abilities) in sources {
        for (ai, ab) in abilities.iter().enumerate() {
            let phase_scoped = (!ab.windows.is_empty() && ab.windows.iter().all(|w| w.is_phase()))
                || has_phase_gate(ab.requires);
            let early_return = ab.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::DeclareAction(_) | Effect::TakeAnyAction | Effect::ActorTakesAnyAction
                )
            });
            match ab.limit {
                Some(Limit::PerPhaseEach) => {
                    if !phase_scoped {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEach without a phase window or phase requirement"
                        ));
                    }
                    if ab.effects.contains(&Effect::SpendMasterPhaseAction) {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEach combined with SpendMasterPhaseAction"
                        ));
                    }
                    if early_return {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEach on action-declaring ability bypasses spend_use"
                        ));
                    }
                }
                Some(Limit::PerPhaseEachTarget) => {
                    if !phase_scoped {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEachTarget without a phase window or phase requirement"
                        ));
                    }
                    if !ab.target.is_some_and(|t| t.kind == TargetKind::Minion) {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEachTarget requires TargetKind::Minion"
                        ));
                    }
                    if early_return {
                        bad.push(format!(
                            "{name} ability #{ai}: PerPhaseEachTarget on action-declaring ability bypasses phase_uses_on"
                        ));
                    }
                }
                _ => {}
            }
            if ab.windows.contains(&Window::AnyImpulse)
                && has_phase_gate(ab.requires)
                && !limited(ab)
            {
                bad.push(format!(
                    "{name} ability #{ai}: phase-gated AnyImpulse ability has no limit or self-lock/burn cost"
                ));
            }
        }
    }

    assert!(
        bad.is_empty(),
        "per-phase limit lint violations:\n{}",
        bad.join("\n")
    );
}

// Rulebook glossary "Steal (a card)": "You cannot steal a card from
// yourself" (owner, spec §6.3): every steal of a card in play targets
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

fn fold_initial(name: &str) -> char {
    let ch = name
        .chars()
        .find(|c| c.is_alphanumeric())
        .expect("non-empty card name");
    match ch {
        'À'..='Å' | 'à'..='å' | 'Æ' | 'æ' => 'A',
        'Ç' | 'ç' | 'Ć' | 'ć' | 'Č' | 'č' => 'C',
        'Đ' | 'đ' => 'D',
        'È'..='Ë' | 'è'..='ë' => 'E',
        'Ì'..='Ï' | 'ì'..='ï' => 'I',
        'Ł' | 'ł' => 'L',
        'Ñ' | 'ñ' => 'N',
        'Ò'..='Ö' | 'ò'..='ö' | 'Ø' | 'ø' | 'Œ' | 'œ' => 'O',
        'Ś' | 'ś' | 'Š' | 'š' => 'S',
        'Ù'..='Ü' | 'ù'..='ü' => 'U',
        'Ý' | 'ý' | 'ÿ' => 'Y',
        'Ź' | 'ź' | 'Ż' | 'ż' | 'Ž' | 'ž' => 'Z',
        other => other.to_ascii_uppercase(),
    }
}

fn unescape_quoted(s: &str) -> Option<String> {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.push(chars.next()?);
        } else if c == '"' {
            return Some(out);
        } else {
            out.push(c);
        }
    }
    None
}

fn expected_defs_shard(name: &str, primary: zvtes::library::CardType) -> &'static str {
    use zvtes::library::CardType as T;
    let am = fold_initial(name) <= 'M';
    match primary {
        T::Master => {
            if am {
                "master_am.rs"
            } else {
                "master_nz.rs"
            }
        }
        T::Action => {
            if am {
                "action_am.rs"
            } else {
                "action_nz.rs"
            }
        }
        T::ActionModifier => {
            if am {
                "action_modifier_am.rs"
            } else {
                "action_modifier_nz.rs"
            }
        }
        T::Combat => {
            if am {
                "combat_am.rs"
            } else {
                "combat_nz.rs"
            }
        }
        T::Reaction => "reaction.rs",
        T::PoliticalAction => "political_action.rs",
        T::Ally => "ally.rs",
        T::Equipment => "equipment.rs",
        T::Retainer => "retainer.rs",
        T::Event => "event.rs",
        T::Power => "power.rs",
        T::Conviction => "conviction.rs",
    }
}

/// Every library card definition sits in the `cards/defs/` shard matching its
/// primary `CardType` (`library::LIBRARY` `types[0]`, split A–M / N–Z above
/// 250 cards), never in `mod.rs` (docs/engine.md §3).
#[test]
fn defs_shards_match_primary_card_type() {
    use std::collections::HashMap;
    use zvtes::cards::defs::DEFS;

    let by_name: HashMap<&str, zvtes::library::CardType> =
        LIBRARY.iter().map(|c| (c.name, c.types[0])).collect();
    let card_macros = [
        "political!(",
        "hunting_ground!(",
        "stealth_location!(",
        "vote_location!(",
        "discipline_master!(",
        "influence_location!(",
        "any_stealth_location!(",
        "fee_stake!(",
        "crusade!(",
    ];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/defs");
    let mut bad = Vec::new();
    let mut seen = 0usize;

    for (file, src) in rs_files(dir) {
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let name = if line.starts_with("pub static ") && line.contains(": CardDef = ") {
                lines[i..]
                    .iter()
                    .take_while(|l| **l != "};")
                    .find_map(|l| l.trim().strip_prefix("name: \""))
                    .and_then(unescape_quoted)
            } else if card_macros.iter().any(|m| line.starts_with(m)) {
                let mut joined = String::new();
                for l in &lines[i..] {
                    joined.push_str(l);
                    joined.push(' ');
                    if l.trim_end().ends_with(");") {
                        break;
                    }
                }
                joined
                    .split_once('"')
                    .and_then(|(_, rest)| unescape_quoted(rest))
            } else {
                None
            };
            let Some(name) = name else { continue };
            seen += 1;
            let Some(&primary) = by_name.get(name.as_str()) else {
                bad.push(format!("{file}:{}: unknown library card {name:?}", i + 1));
                continue;
            };
            let want = expected_defs_shard(&name, primary);
            if file != want {
                bad.push(format!(
                    "{file}:{}: {name:?} ({primary:?}) belongs in {want}",
                    i + 1
                ));
            }
        }
    }
    assert!(bad.is_empty(), "misplaced defs:\n{}", bad.join("\n"));
    assert_eq!(
        seen,
        DEFS.len(),
        "parsed {seen} card defs across cards/defs/, expected {}",
        DEFS.len()
    );
}

fn expected_vampires_shard(name: &str) -> &'static str {
    match fold_initial(name) {
        'A'..='C' => "a_c.rs",
        'D'..='H' => "d_h.rs",
        'I'..='L' => "i_l.rs",
        'M'..='R' => "m_r.rs",
        'S'..='Z' => "s_z.rs",
        other => panic!("unexpected vampire initial {other:?} in {name:?}"),
    }
}

/// Every crypt vampire definition sits in the `cards/vampires/` alphabetical
/// shard matching its folded first letter (`a_c`..`s_z`); only synthetic
/// non-crypt templates live in `mod.rs` (docs/engine.md §3).
#[test]
fn vampires_shards_match_alphabetical_range() {
    use zvtes::cards::vampires::{MERGED, VAMPIRES};

    let synthetic = ["GREAT_BEAST", "REPRESENTED_RUSH", "RECRUITED_SLAVE"];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/vampires");
    let mut bad = Vec::new();
    let mut sharded = 0usize;

    for (file, src) in rs_files(dir) {
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            let Some(rest) = line.strip_prefix("pub static ") else {
                continue;
            };
            if !rest.contains(": VampireDef = ") {
                continue;
            }
            let ident = rest.split(':').next().unwrap().trim();
            if synthetic.contains(&ident) {
                if file != "mod.rs" {
                    bad.push(format!(
                        "{file}:{}: synthetic template {ident} belongs in mod.rs",
                        i + 1
                    ));
                }
                continue;
            }
            sharded += 1;
            let name = lines[i..]
                .iter()
                .take_while(|l| **l != "};")
                .find_map(|l| l.trim().strip_prefix("name: \""))
                .and_then(unescape_quoted)
                .unwrap_or_else(|| panic!("{file}:{}: no name in {ident}", i + 1));
            let want = expected_vampires_shard(&name);
            if file != want {
                bad.push(format!(
                    "{file}:{}: {ident} ({name:?}) belongs in {want}",
                    i + 1
                ));
            }
        }
    }
    assert!(
        bad.is_empty(),
        "misplaced vampire defs:\n{}",
        bad.join("\n")
    );
    assert_eq!(
        sharded,
        VAMPIRES.len() + MERGED.len(),
        "parsed {sharded} vampire defs across cards/vampires/, expected {}",
        VAMPIRES.len() + MERGED.len()
    );
}

/// "Put this card on … / in play" enters play immediately via `place_now`;
/// `place_held` (effect-only stand-in after the card reached the ash heap) is
/// only for deferred placement (after combat, on a strike hit, on action or
/// referendum success, on block/no-block) and never called from
/// `plays/effects.rs` (docs/engine.md §2–3; rules-qa 21.1, 47.1).
#[test]
fn immediate_placement_uses_place_now() {
    use zvtes::cards::{defs::DEFS, Effect};
    use zvtes::library::LIBRARY;

    let mut bad_calls = Vec::new();
    for (file, src) in engine_sources() {
        if file != "plays/effects.rs" {
            continue;
        }
        let code = src.split("#[cfg(test)]").next().unwrap_or(&src);
        for (n, line) in code.lines().enumerate() {
            let line = line.split("//").next().unwrap_or("");
            if line.contains("place_held") {
                bad_calls.push(format!("{file}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(
        bad_calls.is_empty(),
        "place_held called during immediate card resolution in plays/effects.rs:\n{}",
        bad_calls.join("\n")
    );

    let is_deferred_place = |e: &Effect| {
        matches!(
            e,
            Effect::PutOnOpponentOnHit { .. }
                | Effect::PutOnOpponentAfterCombat { .. }
                | Effect::PutOnActorAfterCombat
                | Effect::PutOnActorIfBleedSuccessful
                | Effect::PutOnActorIfHuntSuccessful
                | Effect::PutOnRecruitedIfSuccessful { .. }
                | Effect::PutOnEquippedIfSuccessful
                | Effect::PutOnCallingIfPasses(_)
                | Effect::PutOnActorIfNoBlock
                | Effect::PutOnActingIfBlocks
                | Effect::PutInPlayIfNarrowPass(_)
                | Effect::PutOnActorIfOpposingNotReadyAfterCombat
                | Effect::PutOnOpponentAtRoundEndIfMore
                | Effect::PutOnSelfAsStrikeResolves
        )
    };
    let deferred_triggers = [
        "strike:",
        "as a hand strike",
        "after combat",
        "at the end of",
        "is successful",
        "referendum passes",
        "if this vampire blocks",
        "does not block",
    ];
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/defs");
    let mut doc_by_name = std::collections::HashMap::new();
    for (_, src) in rs_files(dir) {
        let lines: Vec<&str> = src.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if !(line.starts_with("pub static ") && line.contains(": CardDef = ")) {
                continue;
            }
            let mut j = i;
            let mut comments = Vec::new();
            while j > 0 && lines[j - 1].trim_start().starts_with("//") {
                j -= 1;
                comments.push(lines[j].trim_start().trim_start_matches('/').trim());
            }
            comments.reverse();
            let name = lines[i..]
                .iter()
                .take_while(|l| **l != "};")
                .find_map(|l| l.trim().strip_prefix("name: \""))
                .and_then(unescape_quoted);
            if let Some(name) = name {
                doc_by_name.insert(name, comments.join(" ").to_ascii_lowercase());
            }
        }
    }

    let mut bad_defs = Vec::new();
    let mut checked = 0usize;
    for d in DEFS.iter() {
        let uses_deferred = d
            .modes
            .iter()
            .any(|m| m.effects.iter().any(is_deferred_place));
        if !uses_deferred {
            continue;
        }
        checked += 1;
        let text = doc_by_name.get(d.name).map(String::as_str).unwrap_or("");
        let has_trigger = deferred_triggers.iter().any(|t| text.contains(t));
        let is_lib = LIBRARY.iter().any(|c| c.name == d.name);
        if !is_lib || !has_trigger {
            bad_defs.push(format!(
                "{}: uses deferred place_held effect without deferred trigger in printed text",
                d.name
            ));
        }
    }
    assert!(
        checked > 20,
        "expected >20 deferred placement cards, got {checked}"
    );
    assert!(
        bad_defs.is_empty(),
        "immediate \"Put this card on/in play\" card using place_held instead of place_now:\n{}",
        bad_defs.join("\n")
    );
}

/// Extract `(name, quoted_printed_text)` for every `pub static` definition in
/// `dir` (`defs` or `vampires`).
fn quoted_texts(dir: &str, ty: &str) -> std::collections::HashMap<String, String> {
    let mut out = std::collections::HashMap::new();
    for (_, src) in rs_files(dir) {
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
            let is_def = line.starts_with("pub static ") && line.contains(ty);
            let text = std::mem::take(&mut doc);
            if !is_def {
                continue;
            }
            let quoted = text.split('"').nth(1).unwrap_or("").to_string();
            let name = lines[i..]
                .iter()
                .take_while(|l| **l != "};")
                .find_map(|l| l.trim().strip_prefix("name: \""))
                .and_then(unescape_quoted);
            if let Some(name) = name {
                out.entry(name).or_insert(quoted);
            }
        }
    }
    out
}

/// Every master printing `Trifle.` sets `CardDef::trifle = true`, and every
/// `CardDef::trifle = true` prints `Trifle.`.
#[test]
fn trifles_match_printed_text() {
    use zvtes::cards::defs::DEFS;
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/defs");
    let texts = quoted_texts(dir, ": CardDef = ");
    let mut bad = Vec::new();
    for d in DEFS.iter() {
        let Some(quoted) = texts.get(d.name) else {
            continue;
        };
        let low = quoted.to_ascii_lowercase();
        // Standalone "Trifle." trait (not "a trifle." or "another trifle.").
        let prints_trifle = low.starts_with("trifle.")
            || low.contains(". trifle.")
            || low.contains(": trifle.")
            || low.contains("unique trifle.");
        if prints_trifle != d.trifle {
            bad.push(format!(
                "{}: prints_trifle={prints_trifle}, def.trifle={}",
                d.name, d.trifle
            ));
        }
    }
    assert!(bad.is_empty(), "trifle mismatches:\n{}", bad.join("\n"));
}

/// Every library card printing "Usable by a locked …" (not "Only usable by a
/// locked" or "Not usable by a locked") allows both unlocked and locked actors
/// via `Requirement::MayBeLocked` or `Actor::AnyReadyVampire` (never
/// `LockedActor`, which excludes unlocked minions).
#[test]
fn usable_by_locked_allows_locked_actor() {
    use zvtes::cards::{defs::DEFS, Actor, Requirement};
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/defs");
    let texts = quoted_texts(dir, ": CardDef = ");
    let mut bad = Vec::new();
    for d in DEFS.iter() {
        let Some(quoted) = texts.get(d.name) else {
            continue;
        };
        let low = quoted.to_ascii_lowercase();
        let has_phrase = low.contains("usable by a locked")
            && !low.contains("not usable by a locked")
            && !low.contains("only usable by a locked");
        if !has_phrase {
            continue;
        }
        let allows = d.modes.iter().chain(d.abilities).any(|m| {
            m.actor == Actor::AnyReadyVampire || m.requires.contains(&Requirement::MayBeLocked)
        });
        if !allows {
            bad.push(d.name.to_string());
        }
    }
    assert!(
        bad.is_empty(),
        "\"usable by a locked\" cards missing MayBeLocked / AnyReadyVampire:\n{}",
        bad.join("\n")
    );
}

/// Extract `(name, adv, group) -> quoted_printed_text` for every `pub static`
/// `VampireDef` in `src/cards/vampires`.
fn quoted_vampire_texts(
    dir: &str,
) -> std::collections::HashMap<(String, bool, Option<u8>), String> {
    let mut out = std::collections::HashMap::new();
    for (_, src) in rs_files(dir) {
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
            let is_def = line.starts_with("pub static ") && line.contains(": VampireDef = ");
            let text = std::mem::take(&mut doc);
            if !is_def {
                continue;
            }
            let quoted = text.split('"').nth(1).unwrap_or("").to_string();
            let body: Vec<&str> = lines[i..]
                .iter()
                .take_while(|l| **l != "};")
                .copied()
                .collect();
            let name = body
                .iter()
                .find_map(|l| l.trim().strip_prefix("name: \""))
                .and_then(unescape_quoted);
            let adv = body.iter().any(|l| l.trim().starts_with("adv: true"));
            let group = body.iter().find_map(|l| {
                l.trim()
                    .strip_prefix("group: Some(")
                    .and_then(|s| s.split(')').next())
                    .and_then(|n| n.parse::<u8>().ok())
            });
            if let Some(name) = name {
                out.entry((name, adv, group)).or_insert(quoted);
            }
        }
    }
    out
}

/// Every crypt vampire with a `Hook::EntersPlay` rider whose printed text says
/// "during/in your influence phase" gates the rider on
/// `Requirement::InOwnInfluencePhase`.
#[test]
fn enters_play_in_influence_phase_is_gated() {
    use zvtes::cards::{vampires::VAMPIRES, Hook, Requirement};
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/vampires");
    let texts = quoted_vampire_texts(dir);
    let mut bad = Vec::new();
    for v in VAMPIRES.iter() {
        let Some(quoted) = texts.get(&(v.name.to_string(), v.adv, v.group)) else {
            continue;
        };
        let low = quoted
            .split("[MERGED]")
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        let says_influence =
            low.contains("during your influence phase") || low.contains("in your influence phase");
        if !says_influence {
            continue;
        }
        for r in v.riders {
            if r.hook == Hook::EntersPlay && !r.requires.contains(&Requirement::InOwnInfluencePhase)
            {
                bad.push(v.name.to_string());
            }
        }
    }
    assert!(
        bad.is_empty(),
        "EntersPlay riders missing InOwnInfluencePhase:\n{}",
        bad.join("\n")
    );
}

/// Retainers and equipment printing "The vampire with this …" / "This vampire
/// gets …" (without "bearer" or "minion") use `Bearer::Vampire`, not
/// `Bearer::Any` (D16).
#[test]
fn vampire_only_bearer_modifiers_check_vampire() {
    use zvtes::cards::{defs::DEFS, Bearer, Effect, Modifier};
    use zvtes::library::{CardType, LIBRARY};
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/cards/defs");
    let texts = quoted_texts(dir, ": CardDef = ");
    let mut bad = Vec::new();
    for d in DEFS.iter() {
        let is_att = LIBRARY.iter().find(|c| c.name == d.name).is_some_and(|c| {
            c.types.contains(&CardType::Retainer) || c.types.contains(&CardType::Equipment)
        });
        if !is_att {
            continue;
        }
        let Some(quoted) = texts.get(d.name) else {
            continue;
        };
        let low = quoted.to_ascii_lowercase();
        let says_vamp = low.contains("the vampire with this")
            || low.contains("this vampire gets")
            || low.contains("attached vampire gets");
        let says_minion = low.contains("bearer")
            || low.contains("this minion")
            || low.contains("attached minion")
            || low.contains("the minion with this");
        if !says_vamp || says_minion {
            continue;
        }
        let has_any = d.modes.iter().chain(d.abilities).any(|m| {
            m.effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::Layer(Modifier::Bearer {
                        who: Bearer::Any,
                        ..
                    })
                )
            })
        });
        if has_any {
            bad.push(d.name.to_string());
        }
    }
    assert!(
        bad.is_empty(),
        "vampire-only retainers/equipment using Bearer::Any:\n{}",
        bad.join("\n")
    );
}

/// Every library card or vampire mode/ability with
/// `Effect::EnterCombatWithTarget` and a minion target filter must require
/// `Requirement::ActorReady` (torpid minions cannot enter combat, spec
/// §3.7.5), and any `TargetIsHost` rush must also forbid self/controlled
/// targets via `Requirement::NotControlled`.
#[test]
fn enter_combat_targets_require_ready() {
    use zvtes::cards::{
        defs::DEFS,
        vampires::{MERGED, VAMPIRES},
        Effect, ModeDef, Requirement, TargetKind,
    };
    let mut bad = Vec::new();
    let mut check = |name: &str, m: &ModeDef| {
        if !m.effects.contains(&Effect::EnterCombatWithTarget) {
            return;
        }
        let Some(spec) = m.target else {
            return;
        };
        if spec.kind != TargetKind::Minion {
            return;
        }
        let has_ready = spec.filter.contains(&Requirement::ActorReady)
            || spec.filter.iter().any(|r| {
                matches!(
                    r,
                    Requirement::AnyOf(branches)
                        if branches.iter().all(|b| b.contains(&Requirement::ActorReady))
                )
            });
        if !has_ready {
            bad.push(format!(
                "{name}: missing ActorReady on EnterCombatWithTarget"
            ));
        }
        if spec.filter.contains(&Requirement::TargetIsHost)
            && !spec.filter.contains(&Requirement::NotControlled)
        {
            bad.push(format!(
                "{name}: TargetIsHost EnterCombatWithTarget missing NotControlled"
            ));
        }
    };
    for d in DEFS.iter() {
        for m in d.modes.iter().chain(d.abilities) {
            check(d.name, m);
        }
    }
    for v in VAMPIRES.iter().chain(MERGED.iter()) {
        for m in v.abilities {
            check(v.name, m);
        }
    }
    assert!(
        bad.is_empty(),
        "EnterCombatWithTarget filter gaps:\n{}",
        bad.join("\n")
    );
}

/// Core hand-written Rust files governed by `docs/engine.md` §5:
/// `crates/engine/src` (excluding card definitions and generated tables) and
/// `crates/host/src`.
fn comment_lint_sources() -> Vec<(bool, String, String)> {
    let engine = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
    let host = concat!(env!("CARGO_MANIFEST_DIR"), "/../host/src");
    let skip_files = ["crypt.rs", "library.rs", "twda.rs", "decks.rs"];
    let skip_dirs = ["cards/defs/", "cards/vampires/"];
    let skip_host_files = ["passes_told.rs", "targets_told.rs", "terms_told.rs"];
    let mut out = Vec::new();
    for (is_host, prefix, root) in [(false, "engine/", engine), (true, "host/", host)] {
        let mut dirs = vec![std::path::PathBuf::from(root)];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                    continue;
                }
                let rel_local = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                if !rel_local.ends_with(".rs") {
                    continue;
                }
                if is_host && skip_host_files.contains(&rel_local.as_str()) {
                    continue;
                }
                if !is_host
                    && (skip_files.contains(&rel_local.as_str())
                        || skip_dirs.iter().any(|d| rel_local.starts_with(d)))
                {
                    continue;
                }
                out.push((
                    is_host,
                    format!("{prefix}{rel_local}"),
                    std::fs::read_to_string(&path).unwrap(),
                ));
            }
        }
    }
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Production portion of a Rust file before a top-level inline
/// `#[cfg(test)] mod <name> {` block (external `#[cfg(test)] mod foo;`
/// declarations do not truncate subsequent production items).
fn production_slice(src: &str) -> &str {
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    let mut offset = 0usize;
    for i in 0..lines.len() {
        let is_inline_test_mod = lines[i].trim() == "#[cfg(test)]"
            && lines.get(i + 1).is_some_and(|next| {
                let t = next.trim();
                let is_mod = t.starts_with("mod ")
                    || t.starts_with("pub mod ")
                    || (t.starts_with("pub(") && t.contains(" mod "));
                is_mod && t.ends_with('{')
            });
        if is_inline_test_mod {
            return &src[..offset];
        }
        offset += lines[i].len();
    }
    src
}

fn has_discipline_tag(text: &str) -> Option<&str> {
    const TAGS: &[&str] = &[
        "abo", "ani", "aus", "cel", "chi", "dai", "def", "dem", "dom", "fli", "for", "inn", "jud",
        "mal", "mar", "mel", "myt", "nec", "obe", "obf", "obl", "obt", "pot", "pre", "pro", "qui",
        "red", "san", "ser", "spi", "str", "tem", "tha", "thn", "val", "ven", "vic", "vis", "viz",
    ];
    let bytes = text.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'[' {
            continue;
        }
        let Some(rel_end) = text[i + 1..].find(']') else {
            break;
        };
        let inner = &text[i + 1..i + 1 + rel_end];
        if inner == "FLIGHT" {
            return Some(&text[i..=i + 1 + rel_end]);
        }
        if inner.len() == 3 {
            let all_lower = inner.bytes().all(|c| c.is_ascii_lowercase());
            let all_upper = inner.bytes().all(|c| c.is_ascii_uppercase());
            if (all_lower || all_upper) && TAGS.contains(&inner.to_ascii_lowercase().as_str()) {
                return Some(&text[i..=i + 1 + rel_end]);
            }
        }
    }
    None
}

fn trailing_comment(line: &str) -> Option<&str> {
    let bytes = line.as_bytes();
    let mut in_str = false;
    let mut in_char = false;
    let mut esc = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if !in_str && !in_char && b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return Some(&line[i..]);
        }
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if in_char {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'\'' {
                in_char = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'\''
            && (bytes.get(i + 1) == Some(&b'\\') || bytes.get(i + 2) == Some(&b'\''))
        {
            in_char = true;
        }
        i += 1;
    }
    None
}

/// Core Rust comment parsimony (`docs/engine.md` §5): at most 3-line `//` or
/// `///` blocks (4-line `//!` headers), no `[DIS]` card tags, no multi-word
/// VTES card names outside explicit rules-term collisions, and comment-ratio
/// ceilings on `crates/engine/src` (non-def) and `crates/host/src`.
#[test]
fn core_comments_are_parsimonious() {
    use std::collections::HashMap;

    assert_eq!(
        production_slice("#[cfg(test)]\nmod foo;\npub fn x() {}\n"),
        "#[cfg(test)]\nmod foo;\npub fn x() {}\n"
    );
    assert_eq!(
        production_slice("pub fn x() {}\n#[cfg(test)]\nmod tests {\n}\n"),
        "pub fn x() {}\n"
    );

    const ALLOWED_MULTI_WORD_NAMES: &[&str] = &[
        "Red List",
        "Blood Hunt",
        "Blood Bond",
        "Anarch Convert",
        "Life Boon",
        "Mithraic Cultist",
        "Mithraeum, London, The",
    ];
    let allowed: HashSet<&str> = ALLOWED_MULTI_WORD_NAMES.iter().copied().collect();

    let mut card_names: HashSet<String> = HashSet::new();
    for name in LIBRARY
        .iter()
        .map(|c| c.name)
        .chain(CRYPT.iter().map(|c| c.name))
    {
        if name.contains(' ') && name.len() >= 6 && !allowed.contains(name) {
            card_names.insert(name.to_string());
        }
        if let Some(base) = name.strip_suffix(", The") {
            let the_name = format!("The {base}");
            if the_name.len() >= 6 && !allowed.contains(the_name.as_str()) {
                card_names.insert(the_name);
            }
        }
    }
    let mut by_first: HashMap<String, Vec<(usize, String)>> = HashMap::new();
    for name in card_names {
        if let Some(start) = name.find(|c: char| c.is_ascii_alphanumeric() || c == '_') {
            let first: String = name[start..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            by_first.entry(first).or_default().push((start, name));
        }
    }

    let mut violations = Vec::new();
    let mut eng_cmt = 0usize;
    let mut eng_tot = 0usize;
    let mut host_cmt = 0usize;
    let mut host_tot = 0usize;

    for (is_host, file, src) in comment_lint_sources() {
        let prod = production_slice(&src);
        let lines: Vec<&str> = prod.lines().collect();
        if is_host {
            host_tot += lines.len();
        } else {
            eng_tot += lines.len();
        }

        let mut blocks: Vec<(&str, usize, Vec<&str>)> = Vec::new();
        let mut cur_kind: Option<&str> = None;
        let mut cur_start = 0usize;
        let mut cur_lines: Vec<&str> = Vec::new();

        for (idx, line) in lines.iter().enumerate() {
            let trimmed = line.trim_start();
            let kind = if trimmed.starts_with("//!") {
                Some("//!")
            } else if trimmed.starts_with("///") {
                Some("///")
            } else if trimmed.starts_with("//") {
                Some("//")
            } else {
                None
            };
            match kind {
                Some(k) => {
                    if is_host {
                        host_cmt += 1;
                    } else {
                        eng_cmt += 1;
                    }
                    if cur_kind != Some(k) {
                        if !cur_lines.is_empty() {
                            blocks.push((
                                cur_kind.unwrap(),
                                cur_start,
                                std::mem::take(&mut cur_lines),
                            ));
                        }
                        cur_kind = Some(k);
                        cur_start = idx + 1;
                    }
                    cur_lines.push(trimmed);
                }
                None => {
                    if !cur_lines.is_empty() {
                        blocks.push((cur_kind.unwrap(), cur_start, std::mem::take(&mut cur_lines)));
                        cur_kind = None;
                    }
                    if let Some(inline) = trailing_comment(line) {
                        blocks.push(("//", idx + 1, vec![inline]));
                    }
                }
            }
        }
        if !cur_lines.is_empty() {
            blocks.push((cur_kind.unwrap(), cur_start, cur_lines));
        }

        for (kind, start, blines) in blocks {
            let max_lines = if kind == "//!" { 4 } else { 3 };
            if blines.len() > max_lines {
                violations.push(format!(
                    "{file}:{start}: {kind} block has {} lines (max {max_lines})",
                    blines.len()
                ));
            }
            let joined = blines
                .iter()
                .map(|l| l[kind.len()..].trim())
                .collect::<Vec<_>>()
                .join(" ");
            if let Some(tag) = has_discipline_tag(&joined) {
                violations.push(format!(
                    "{file}:{start}: discipline-tag card citation {tag} in core comment"
                ));
            }
            let bytes = joined.as_bytes();
            let mut i = 0usize;
            while i < bytes.len() {
                if bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' {
                    let w_start = i;
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    {
                        i += 1;
                    }
                    let word = &joined[w_start..i];
                    if let Some(cands) = by_first.get(word) {
                        for (prefix_len, name) in cands {
                            let Some(match_start) = w_start.checked_sub(*prefix_len) else {
                                continue;
                            };
                            let left_ok = match_start == 0
                                || !(bytes[match_start - 1].is_ascii_alphanumeric()
                                    || bytes[match_start - 1] == b'_');
                            if left_ok && bytes[match_start..].starts_with(name.as_bytes()) {
                                let end = match_start + name.len();
                                let right_ok = end == bytes.len()
                                    || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
                                if right_ok {
                                    violations.push(format!(
                                        "{file}:{start}: card name {name:?} in core comment"
                                    ));
                                }
                            }
                        }
                    }
                } else {
                    i += 1;
                }
            }
        }
    }

    assert!(
        violations.is_empty(),
        "core Rust comment parsimony violations (docs/engine.md §5):\n{}",
        violations.join("\n")
    );
    assert!(
        eng_cmt * 100 <= eng_tot * 11,
        "crates/engine/src non-def comment ratio {:.2}% ({eng_cmt}/{eng_tot}) exceeds 11% cap",
        100.0 * eng_cmt as f64 / eng_tot.max(1) as f64
    );
    assert!(
        host_cmt * 100 <= host_tot * 8,
        "crates/host/src comment ratio {:.2}% ({host_cmt}/{host_tot}) exceeds 8% cap",
        100.0 * host_cmt as f64 / host_tot.max(1) as f64
    );
}

/// Strip `//` line comments from Rust source without touching string literals.
fn strip_line_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.lines() {
        let code = match trailing_comment(line) {
            Some(c) => &line[..line.len() - c.len()],
            None => line,
        };
        out.push_str(code);
        out.push('\n');
    }
    out
}

/// Extract every `Window::<Variant>` identifier in `src`.
fn window_variants_in(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut i = 0usize;
    while let Some(rel) = src[i..].find("Window::") {
        let start = i + rel;
        let left_ok =
            start == 0 || !(bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        let name_start = start + "Window::".len();
        let mut end = name_start;
        while end < bytes.len() && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        if left_ok && end > name_start && bytes[name_start].is_ascii_uppercase() {
            out.push(src[name_start..end].to_string());
        }
        i = end.max(start + 1);
    }
    out
}

/// Extract the balanced slice inside `(open, close)` starting at `open_pos`.
fn balanced_block(src: &str, open_pos: usize, open: u8, close: u8) -> Option<&str> {
    let bytes = src.as_bytes();
    if bytes.get(open_pos) != Some(&open) {
        return None;
    }
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for i in open_pos..bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        if b == b'"' {
            in_str = true;
        } else if b == open {
            depth += 1;
        } else if b == close {
            depth -= 1;
            if depth == 0 {
                return Some(&src[open_pos + 1..i]);
            }
        }
    }
    None
}

/// Split top-level comma-separated arguments (respecting `()`, `[]`, `{}`).
fn split_top_level(src: &str, sep: u8) -> Vec<&str> {
    let bytes = src.as_bytes();
    let mut out = Vec::new();
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    let mut start = 0usize;
    for i in 0..bytes.len() {
        let b = bytes[i];
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
            continue;
        }
        match b {
            b'"' => in_str = true,
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            c if c == sep && depth == 0 => {
                out.push(src[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push(src[start..].trim());
    out
}

/// Extract the body `{ ... }` of the first function whose header has `sig`.
fn fn_body<'a>(src: &'a str, sig: &str) -> Option<&'a str> {
    let pos = src.find(sig)?;
    let open = src[pos..].find('{')? + pos;
    balanced_block(src, open, b'{', b'}')
}

/// Resolve a simple local binding (`w`, `&w`, `&[w]`, `w[0]`, `windows`) from
/// the nearest preceding `let <ident> = ...;` in `prefix`.
fn resolve_local_windows(prefix: &str, arg: &str) -> Vec<String> {
    let trimmed = arg
        .trim()
        .trim_start_matches('&')
        .trim()
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim();
    let ident = trimmed.split('[').next().unwrap_or("").trim();
    if ident.is_empty()
        || !ident
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Vec::new();
    }
    let needle = format!("let {ident}");
    let Some(pos) = prefix.rfind(&needle) else {
        return Vec::new();
    };
    let rest = &prefix[pos..];
    let Some(semi) = rest.find(';') else {
        return Vec::new();
    };
    window_variants_in(&rest[..semi])
}

/// Split top-level arms of `match <expr> { ... }` into `(pattern, body)`.
fn split_match_arms(body: &str) -> Vec<(&str, &str)> {
    let bytes = body.as_bytes();
    let mut arms = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let pat_start = i;
        let mut depth = 0usize;
        let mut in_str = false;
        let mut esc = false;
        let mut arrow = None;
        while i < bytes.len() {
            let b = bytes[i];
            if in_str {
                if esc {
                    esc = false;
                } else if b == b'\\' {
                    esc = true;
                } else if b == b'"' {
                    in_str = false;
                }
                i += 1;
                continue;
            }
            match b {
                b'"' => in_str = true,
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                b'=' if depth == 0 && bytes.get(i + 1) == Some(&b'>') => {
                    arrow = Some(i);
                    break;
                }
                _ => {}
            }
            i += 1;
        }
        let Some(arrow_pos) = arrow else { break };
        let pat = body[pat_start..arrow_pos].trim();
        i = arrow_pos + 2;
        while i < bytes.len() && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        let val_start = i;
        if bytes.get(i) == Some(&b'{') {
            let Some(inner) = balanced_block(body, i, b'{', b'}') else {
                break;
            };
            i = i + inner.len() + 2;
            arms.push((pat, inner));
        } else {
            let mut depth = 0usize;
            let mut in_str = false;
            let mut esc = false;
            while i < bytes.len() {
                let b = bytes[i];
                if in_str {
                    if esc {
                        esc = false;
                    } else if b == b'\\' {
                        esc = true;
                    } else if b == b'"' {
                        in_str = false;
                    }
                    i += 1;
                    continue;
                }
                match b {
                    b'"' => in_str = true,
                    b'(' | b'[' | b'{' => depth += 1,
                    b')' | b']' | b'}' => depth = depth.saturating_sub(1),
                    b',' if depth == 0 => break,
                    _ => {}
                }
                i += 1;
            }
            arms.push((pat, body[val_start..i].trim()));
        }
    }
    arms
}

/// Every `Window` declared by a `CardDef` mode must have a `play_options`
/// dispatch site, and every `Window` declared by a `CardDef` or `VampireDef`
/// ability must have an `ability_options` dispatch site.
#[test]
fn every_declared_window_is_dispatched() {
    use std::collections::{BTreeMap, HashMap};
    use zvtes::cards::{
        defs::DEFS,
        vampires::{MERGED, VAMPIRES},
    };

    let mut mode_windows: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    let mut ability_windows: BTreeMap<String, Vec<&'static str>> = BTreeMap::new();
    for def in DEFS {
        for m in def.modes {
            for w in m.windows {
                mode_windows
                    .entry(format!("{w:?}"))
                    .or_default()
                    .push(def.name);
            }
        }
        for a in def.abilities {
            for w in a.windows {
                ability_windows
                    .entry(format!("{w:?}"))
                    .or_default()
                    .push(def.name);
            }
        }
    }
    for v in VAMPIRES.iter().chain(MERGED.iter()) {
        for a in v.abilities {
            for w in a.windows {
                ability_windows
                    .entry(format!("{w:?}"))
                    .or_default()
                    .push(v.name);
            }
        }
    }

    let sources: HashMap<String, String> = engine_sources()
        .into_iter()
        .filter(|(rel, _)| !rel.starts_with("env/"))
        .map(|(rel, src)| (rel, strip_line_comments(production_slice(&src))))
        .collect();

    let mut play_dispatched: HashSet<String> = HashSet::new();
    let mut ability_dispatched: HashSet<String> = HashSet::new();

    // 1. Direct `play_options*`, `ability_options`, `impulse_options` calls.
    let opts_src = sources.get("plays/options.rs").expect("plays/options.rs");
    let imp_body = fn_body(opts_src, "fn impulse_options(").expect("impulse_options");
    assert!(
        imp_body.contains("self.play_options(") && imp_body.contains("self.ability_options("),
        "impulse_options must dispatch both play_options and ability_options"
    );

    for src in sources.values() {
        for (needle, adds_play, adds_ability) in [
            (".play_options(", true, false),
            (".play_options_in(", true, false),
            (".play_options_by(", true, false),
            (".ability_options(", false, true),
            (".impulse_options(", true, true),
        ] {
            let mut pos = 0usize;
            while let Some(rel) = src[pos..].find(needle) {
                let call_pos = pos + rel;
                let paren_pos = call_pos + needle.len() - 1;
                let Some(args_str) = balanced_block(src, paren_pos, b'(', b')') else {
                    pos = paren_pos + 1;
                    continue;
                };
                let args = split_top_level(args_str, b',');
                if let Some(&win_arg) = args.get(1) {
                    let mut found = window_variants_in(win_arg);
                    if found.is_empty() {
                        found = resolve_local_windows(&src[..call_pos], win_arg);
                    }
                    for w in found {
                        if adds_play {
                            play_dispatched.insert(w.clone());
                        }
                        if adds_ability {
                            ability_dispatched.insert(w);
                        }
                    }
                }
                pos = paren_pos + 1;
            }
        }
    }

    // 2. `plays/options.rs`: `play_windows_for` passed to `play_options`.
    let play_win_body = fn_body(opts_src, "fn play_windows_for(").expect("play_windows_for");
    for w in window_variants_in(play_win_body) {
        play_dispatched.insert(w);
    }

    // 3. `actions/blocking.rs`: `action_windows` passed to `impulse_options`.
    let blocking = sources
        .get("actions/blocking.rs")
        .expect("actions/blocking.rs");
    let action_win_body = fn_body(blocking, "fn action_windows(").expect("action_windows");
    let action_req_body = fn_body(blocking, "fn action_request(").expect("action_request");
    assert!(
        action_req_body.contains("Self::action_windows(")
            && action_req_body.contains("self.impulse_options("),
        "action_request must pass action_windows to impulse_options"
    );
    for w in window_variants_in(action_win_body) {
        play_dispatched.insert(w.clone());
        ability_dispatched.insert(w);
    }

    // 4. `control.rs`: `Wait::windows` -> `wait_windows` -> `play_options`.
    let control = sources.get("control.rs").expect("control.rs");
    let wait_win_body = fn_body(control, "fn windows(self)").expect("Wait::windows");
    let wait_wins_body = fn_body(control, "fn wait_windows(").expect("wait_windows");
    let answer_body = fn_body(control, "fn answer_plays(").expect("answer_plays");
    assert!(
        wait_wins_body.contains("w.windows()")
            && answer_body.contains("self.wait_windows(")
            && answer_body.contains("self.play_options("),
        "answer_plays must pass Wait::windows to play_options"
    );
    for w in window_variants_in(wait_win_body) {
        play_dispatched.insert(w);
    }

    // 5. `combat/ctx.rs` + `combat/flow.rs`: per-`Step` `combat_request` arms.
    let cctx = sources.get("combat/ctx.rs").expect("combat/ctx.rs");
    let cwin_body = fn_body(cctx, "fn windows(&self) -> Vec<Window>").expect("CombatCtx::windows");
    let cwin_match_open = cwin_body.find('{').expect("match self.step {");
    let cwin_match = balanced_block(cwin_body, cwin_match_open, b'{', b'}').expect("step match");
    let cflow = sources.get("combat/flow.rs").expect("combat/flow.rs");
    let creq_body = fn_body(cflow, "fn combat_request(").expect("combat_request");
    let creq_match_pos = creq_body.find("match c.step").expect("match c.step");
    let creq_match_open = creq_body[creq_match_pos..].find('{').unwrap() + creq_match_pos;
    let creq_match = balanced_block(creq_body, creq_match_open, b'{', b'}').expect("c.step match");
    let creq_arms = split_match_arms(creq_match);
    let fallback_body = creq_arms
        .iter()
        .find(|(pat, _)| *pat == "_")
        .map(|(_, b)| *b)
        .expect("combat_request _ arm");

    for (pat, arm_body) in split_match_arms(cwin_match) {
        let step_wins = window_variants_in(arm_body);
        for part in pat.split('|') {
            let step_name = part
                .trim()
                .strip_prefix("Step::")
                .unwrap_or("")
                .split(['(', '{', ' '])
                .next()
                .unwrap_or("");
            if step_name.is_empty() {
                continue;
            }
            let needle = format!("Step::{step_name}");
            let mut bodies: Vec<&str> = creq_arms
                .iter()
                .filter(|(p, _)| p.contains(&needle))
                .map(|(_, b)| *b)
                .collect();
            let has_unguarded = creq_arms
                .iter()
                .any(|(p, _)| p.contains(&needle) && !p.contains(" if "));
            if !has_unguarded {
                bodies.push(fallback_body);
            }
            let has_impulse = bodies.iter().any(|b| b.contains("self.impulse_options("));
            let has_play = has_impulse || bodies.iter().any(|b| b.contains("self.play_options("));
            let has_ability =
                has_impulse || bodies.iter().any(|b| b.contains("self.ability_options("));
            for w in &step_wins {
                if has_play {
                    play_dispatched.insert(w.clone());
                }
                if has_ability {
                    ability_dispatched.insert(w.clone());
                }
            }
        }
    }

    let missing_modes: Vec<String> = mode_windows
        .iter()
        .filter(|(w, _)| !play_dispatched.contains(*w))
        .map(|(w, cards)| format!("mode Window::{w} (e.g. {})", cards[0]))
        .collect();
    let missing_abilities: Vec<String> = ability_windows
        .iter()
        .filter(|(w, _)| !ability_dispatched.contains(*w))
        .map(|(w, cards)| format!("ability Window::{w} (e.g. {})", cards[0]))
        .collect();
    assert!(
        missing_modes.is_empty() && missing_abilities.is_empty(),
        "declared windows without a matching dispatch site:\n{}\n{}",
        missing_modes.join("\n"),
        missing_abilities.join("\n")
    );
}

fn find_raw_library_mode_indexes(src: &str) -> Vec<(usize, String)> {
    let code = strip_line_comments(production_slice(src));
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = code[pos..].find(".modes") {
        let dot = pos + rel;
        let after_modes = dot + ".modes".len();
        if bytes
            .get(after_modes)
            .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
        {
            pos = after_modes;
            continue;
        }
        let ws = code[after_modes..]
            .find(|c: char| !c.is_whitespace())
            .map_or(code.len(), |i| after_modes + i);
        let arg = if bytes.get(ws) == Some(&b'[') {
            balanced_block(&code, ws, b'[', b']')
        } else if code[ws..].starts_with(".get(") {
            balanced_block(&code, ws + 4, b'(', b')')
        } else {
            None
        };
        let Some(arg) = arg else {
            pos = after_modes;
            continue;
        };

        let fn_start = [code[..dot].rfind("\nfn "), code[..dot].rfind(" fn ")]
            .into_iter()
            .flatten()
            .max()
            .unwrap_or(0);
        let scope = &code[fn_start..dot];

        let before = code[..dot].trim_end();
        let is_library_card = if before.ends_with(']') {
            let mut depth = 0usize;
            let mut open = None;
            for (i, b) in before.as_bytes().iter().enumerate().rev() {
                match b {
                    b']' => depth += 1,
                    b'[' => {
                        depth -= 1;
                        if depth == 0 {
                            open = Some(i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            open.is_some_and(|i| before[..i].trim_end().ends_with("LIBRARY"))
        } else {
            let ident_start = before
                .rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .map_or(0, |i| i + 1);
            let ident = &before[ident_start..];
            let let_pat = format!("let {ident} = ");
            let bound_by_let = scope.rsplit_once(&let_pat).map(|(_, tail)| {
                let rhs = tail.trim_start();
                rhs.starts_with("&LIBRARY[")
                    || rhs.starts_with("&crate::library::LIBRARY[")
                    || rhs.starts_with("&zvtes::library::LIBRARY[")
            });
            let bound_by_param = scope.contains(&format!("{ident}: &LibraryCard"))
                || scope.contains(&format!("{ident}: &crate::library::LibraryCard"))
                || scope.contains(&format!("{ident}: &zvtes::library::LibraryCard"));
            let bound_by_loop = scope.split("for ").skip(1).any(|tail| {
                tail.split_once(" in ").is_some_and(|(pat, iter)| {
                    let iter = iter.trim_start();
                    let is_lib_iter = iter.starts_with("LIBRARY.iter()")
                        || iter.starts_with("crate::library::LIBRARY.iter()")
                        || iter.starts_with("zvtes::library::LIBRARY.iter()");
                    is_lib_iter
                        && pat
                            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                            .any(|w| w == ident)
                })
            });
            !ident.is_empty() && bound_by_let.unwrap_or(bound_by_param || bound_by_loop)
        };

        if is_library_card {
            let trimmed = arg.trim();
            let is_ident = !trimmed.is_empty()
                && trimmed
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_');
            let mapped = trimmed.contains("library_mode(")
                || (is_ident && {
                    let via_let =
                        scope
                            .rsplit_once(&format!("let {trimmed} = "))
                            .is_some_and(|(_, tail)| {
                                tail.split(';')
                                    .next()
                                    .is_some_and(|rhs| rhs.contains("library_mode("))
                            });
                    let via_and_then = scope
                        .rsplit_once(&format!(".and_then(|{trimmed}|"))
                        .is_some_and(|(chain, _)| {
                            let recv = chain.trim_end();
                            let stmt = recv.rsplit_once(';').map_or(recv, |(_, e)| e);
                            let expr = stmt.rsplit_once('=').map_or(stmt, |(_, e)| e).trim();
                            expr.contains("library_mode(")
                                || (!expr.is_empty()
                                    && expr.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                                    && scope.rsplit_once(&format!("let {expr} = ")).is_some_and(
                                        |(_, tail)| {
                                            tail.split(';')
                                                .next()
                                                .is_some_and(|rhs| rhs.contains("library_mode("))
                                        },
                                    ))
                        });
                    via_let || via_and_then
                });
            if !mapped {
                let line = code[..dot].bytes().filter(|&b| b == b'\n').count() + 1;
                found.push((line, trimmed.to_string()));
            }
        }
        pos = after_modes;
    }
    found
}

/// Every `LibraryCard::modes` index in production code must map the play mode
/// through `cards::library_mode` so split-mode cards (`CardDef::lines`) read
/// their played printed line's Discipline tags (spec §1.12.2).
#[test]
fn library_modes_indexed_through_library_mode() {
    // Self-check: catches raw indexing across direct, `let`, loop, and `impl`
    // method forms while accepting `library_mode`-mapped indices.
    assert_eq!(
        find_raw_library_mode_indexes(
            "fn f(card: u16, mode: u8) { let lib = &LIBRARY[card as usize]; \
             let _ = lib.modes.get(mode as usize); }"
        )
        .len(),
        1
    );
    assert_eq!(
        find_raw_library_mode_indexes(
            "fn f(card: u16, mode: u8) { let _ = LIBRARY[card as usize].modes[mode as usize]; }"
        )
        .len(),
        1
    );
    assert_eq!(
        find_raw_library_mode_indexes(
            "fn helper(card: u16, m: usize) { let m = cards::library_mode(card, m); let _ = m; }\n\
             impl S {\n\
                 fn method(&self, card: u16, m: usize) { \
                     let def = &LIBRARY[card as usize]; let _ = def.modes.get(m); \
                 }\n\
             }"
        )
        .len(),
        1
    );
    assert_eq!(
        find_raw_library_mode_indexes(
            "fn f(mode: Option<usize>) { for (cid, card) in LIBRARY.iter().enumerate() { \
             let _ = cards::library_mode(cid as u16, 0); \
             let _ = mode.and_then(|m| card.modes.get(m)); } }"
        )
        .len(),
        1
    );
    assert!(find_raw_library_mode_indexes(
        "fn f(card: u16, mode: u8) { let lib = &LIBRARY[card as usize]; \
         let _ = lib.modes.get(cards::library_mode(card, mode as usize)); }"
    )
    .is_empty());
    assert!(find_raw_library_mode_indexes(
        "fn f(card: u16, mode: u8) { let printed = Some(cards::library_mode(card, mode as usize)); \
         let _ = printed.and_then(|m| LIBRARY[card as usize].modes.get(m)); }"
    )
    .is_empty());

    let roots = [
        ("", concat!(env!("CARGO_MANIFEST_DIR"), "/src")),
        ("env/", concat!(env!("CARGO_MANIFEST_DIR"), "/../env/src")),
        ("host/", concat!(env!("CARGO_MANIFEST_DIR"), "/../host/src")),
        (
            "policy/",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../policy/src"),
        ),
    ];
    let mut found = Vec::new();
    for (prefix, root) in roots {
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
                let skip_files = ["crypt.rs", "library.rs", "twda.rs", "decks.rs"];
                let skip_dirs = ["cards/defs/", "cards/vampires/"];
                if !rel.ends_with(".rs")
                    || skip_files.contains(&rel.as_str())
                    || skip_dirs.iter().any(|d| rel.starts_with(d))
                {
                    continue;
                }
                let src = std::fs::read_to_string(&path).unwrap();
                for (line, arg) in find_raw_library_mode_indexes(&src) {
                    found.push(format!(
                        "{rel}:{line}: raw LibraryCard::modes index `{arg}`"
                    ));
                }
            }
        }
    }
    found.sort();
    assert!(
        found.is_empty(),
        "raw LibraryCard::modes indexing (map play mode through cards::library_mode):\n{}",
        found.join("\n")
    );
}
