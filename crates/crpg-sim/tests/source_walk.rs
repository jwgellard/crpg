//! T175: the shared module-walk source helper, exercised on synthetic trees
//! plus one real-tree guard check.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[path = "support/source_walk.rs"]
#[allow(dead_code)]
mod source_walk;

use source_walk::{banned_hits, module_files, SourceFile, TestFiles};

/// `CARGO_TARGET_TMPDIR/crpg-sim/source_walk/<case>`, emptied first.
fn scratch(case: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("crpg-sim")
        .join("source_walk")
        .join(case);
    match fs::remove_dir_all(&dir) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => panic!("cannot clear {}: {error}", dir.display()),
    }
    fs::create_dir_all(&dir).expect("create scratch dir");
    dir
}

fn write(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create parent dir");
    }
    fs::write(&path, text).expect("write scratch file");
}

fn paths(files: &[source_walk::SourceFile]) -> Vec<&str> {
    files.iter().map(|file| file.path.as_str()).collect()
}

#[test]
fn module_files_finds_file_and_children_sorted() {
    let root = scratch("module_files_finds_file_and_children_sorted");
    write(&root, "m.rs", "m root");
    write(&root, "m/a.rs", "m child a");
    write(&root, "m/z/b.rs", "m grandchild b");
    write(&root, "m/notes.txt", "not rust");
    write(&root, "m2/c.rs", "sibling directory");
    write(&root, "m_x.rs", "sibling file");
    let files = module_files(&root, "m", TestFiles::Include);
    assert_eq!(paths(&files), ["m.rs", "m/a.rs", "m/z/b.rs"]);
    assert_eq!(files[0].text, "m root");
    assert_eq!(files[1].text, "m child a");
    assert_eq!(files[2].text, "m grandchild b");
}

#[test]
fn module_files_accepts_the_mod_rs_form() {
    let root = scratch("module_files_accepts_the_mod_rs_form");
    write(&root, "n/mod.rs", "n root");
    write(&root, "n/x.rs", "n child");
    let files = module_files(&root, "n", TestFiles::Include);
    assert_eq!(paths(&files), ["n/mod.rs", "n/x.rs"]);
    assert_eq!(files[0].text, "n root");
    assert_eq!(files[1].text, "n child");
}

#[test]
fn tests_files_are_dropped_only_when_asked() {
    let root = scratch("tests_files_are_dropped_only_when_asked");
    write(&root, "p.rs", "");
    write(&root, "p/tests.rs", "");
    write(&root, "p/tests/t.rs", "");
    write(&root, "p/q/tests.rs", "");
    write(&root, "p/q/tests/u.rs", "");
    write(&root, "p/q/r/tests/v.rs", "");
    write(&root, "p/testsuite.rs", "");
    let included = module_files(&root, "p", TestFiles::Include);
    assert_eq!(
        paths(&included),
        [
            "p.rs",
            "p/q/r/tests/v.rs",
            "p/q/tests.rs",
            "p/q/tests/u.rs",
            "p/tests.rs",
            "p/tests/t.rs",
            "p/testsuite.rs",
        ]
    );
    let excluded = module_files(&root, "p", TestFiles::Exclude);
    assert_eq!(paths(&excluded), ["p.rs", "p/testsuite.rs"]);
}

#[test]
#[should_panic(expected = "no source for module")]
fn a_missing_module_panics() {
    let root = scratch("a_missing_module_panics");
    let _ = module_files(&root, "absent", TestFiles::Include);
}

#[test]
fn banned_hits_names_the_child_file() {
    let root = scratch("banned_hits_names_the_child_file");
    write(&root, "combat.rs", "fn a() {}");
    write(&root, "combat/child.rs", "// strike might");
    write(&root, "combat/z.rs", "// might");
    let files = module_files(&root, "combat", TestFiles::Include);
    let hits = banned_hits(&files, &["strike", "might"]);
    assert_eq!(
        hits,
        [
            ("combat/child.rs", "strike"),
            ("combat/child.rs", "might"),
            ("combat/z.rs", "might"),
        ]
    );
}

#[test]
fn the_real_tree_keeps_the_guards_honest() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let included = module_files(&root, "history", TestFiles::Include);
    let tests_file = included
        .iter()
        .find(|file| file.path == "history/tests.rs")
        .expect("history/tests.rs is walked");
    assert!(tests_file.text.contains("serde_json::to_"));
    let excluded = module_files(&root, "history", TestFiles::Exclude);
    assert!(!excluded.iter().any(|file| file.path == "history/tests.rs"));
    assert!(included.len() > excluded.len());
    for name in ["combat", "world", "event", "lib"] {
        let files = module_files(&root, name, TestFiles::Include);
        assert!(!files.is_empty(), "walk for {name} is empty");
    }
}

#[test]
fn combat_module_walk_sees_every_child() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    assert!(
        !src.join("combat.rs").exists(),
        "src/combat.rs still exists"
    );
    let included = module_files(&src, "combat", TestFiles::Include);
    assert_eq!(
        paths(&included),
        [
            "combat/convert.rs",
            "combat/definition.rs",
            "combat/entry.rs",
            "combat/error.rs",
            "combat/mod.rs",
            "combat/plan.rs",
            "combat/resolve.rs",
            "combat/rounds.rs",
            "combat/rules_view.rs",
            "combat/start.rs",
            "combat/tests.rs",
            "combat/view.rs",
        ]
    );
    for file in &included {
        assert!(!file.text.is_empty(), "{} is empty", file.path);
    }
    let excluded = module_files(&src, "combat", TestFiles::Exclude);
    assert_eq!(
        paths(&excluded),
        [
            "combat/convert.rs",
            "combat/definition.rs",
            "combat/entry.rs",
            "combat/error.rs",
            "combat/mod.rs",
            "combat/plan.rs",
            "combat/resolve.rs",
            "combat/rounds.rs",
            "combat/rules_view.rs",
            "combat/start.rs",
            "combat/view.rs",
        ]
    );

    let declarations: &[(&str, &str, &[&str])] = &[
        ("combat/mod.rs", "struct", &["Combatant", "Folds"]),
        (
            "combat/definition.rs",
            "const",
            &[
                "MAX_COMBATANTS",
                "MAX_COMBAT_STATS",
                "MAX_LEGAL_ACTIONS",
                "COMBAT_ROLL_STREAM",
                "COMBAT_ROLL_TAG",
                "EFFECT_SOURCE_KIND",
                "COMBAT_BONUS_MOD_TYPE",
                "BONUS_SOURCE_KIND",
                "DERIVED_PRECONDITION",
                "RT_CLOCK_MAX",
            ],
        ),
        (
            "combat/definition.rs",
            "enum",
            &[
                "EncounterMode",
                "IntFormula",
                "Side",
                "AbilityDefense",
                "EffectAim",
                "EffectTarget",
                "EffectOp",
                "EngageRule",
                "EffectsOnExit",
                "CombatAction",
            ],
        ),
        (
            "combat/definition.rs",
            "struct",
            &[
                "EncounterClock",
                "StandingOrder",
                "DerivedStat",
                "InitiativeRule",
                "AttachedEffect",
                "EffectModifier",
                "EffectDefinition",
                "PoolTemplate",
                "AbilityDefinition",
                "CombatDefinition",
                "EffectDefinitionRepr",
                "CombatDefinitionRepr",
                "Lifecycle",
                "CombatState",
                "PlacementAndArea",
                "EncounterSpec",
                "ParticipantResult",
                "EncounterSummary",
                "ActionOutcome",
            ],
        ),
        (
            "combat/definition.rs",
            "fn",
            &[
                "is_turn_based",
                "is_false",
                "side_for",
                "side_of",
                "opposed",
                "fight_is_live",
                "opposition_stands",
                "engagement_due",
                "ability_is_legacy",
                "vectors_are_legacy",
                "definition_is_legacy",
                "policy_to_text",
                "policy_from_text",
                "is_suspend",
                "lifecycle_is_default",
            ],
        ),
        (
            "combat/error.rs",
            "enum",
            &["CombatError", "LegalActionsError"],
        ),
        (
            "combat/rounds.rs",
            "struct",
            &["TransitionFacts", "TickFacts"],
        ),
        ("combat/rounds.rs", "enum", &["TickEvent"]),
        (
            "combat/rounds.rs",
            "fn",
            &[
                "tb_round_start",
                "advance_tracked",
                "set_terminal",
                "alive_ids",
                "request_mode",
                "deliver_clock_advance",
                "rt_round_start",
                "switch_to_real_time",
                "switch_to_turn_based",
                "rt_running",
                "clock_stage",
                "execution_stage",
                "end_encounter",
            ],
        ),
        ("combat/start.rs", "struct", &["StartFacts", "MemberSeat"]),
        ("combat/start.rs", "enum", &["Source"]),
        (
            "combat/start.rs",
            "fn",
            &[
                "start_encounter",
                "start_encounter_in_mode",
                "start_encounter_tracked",
                "start_encounter_in_mode_tracked",
                "start_encounter_with_members",
                "start_encounter_with_members_tracked",
                "derived_failure",
                "check_entry",
                "check_ruleset",
                "check_stats_and_tags",
            ],
        ),
        ("combat/convert.rs", "struct", &["CreatureStats"]),
        (
            "combat/convert.rs",
            "fn",
            &[
                "map_outcome",
                "convert_refresh",
                "read_creature_stats",
                "map_policy",
                "convert_formula",
                "formula_expr",
                "int_definitions",
                "base_block",
                "query_int",
            ],
        ),
        (
            "combat/entry.rs",
            "fn",
            &[
                "enter_combatant",
                "exit_record",
                "join_encounter",
                "leave_encounter",
                "leave_encounter_tracked",
            ],
        ),
        (
            "combat/view.rs",
            "fn",
            &[
                "ability_entry",
                "effect_entry",
                "pool_balance",
                "spend_pool",
                "rebuild_modifier",
                "source_tags",
                "entity_view",
                "combatant_tags",
                "bonus_modifiers",
            ],
        ),
        ("combat/plan.rs", "struct", &["ActionPlan"]),
        ("combat/plan.rs", "enum", &["Admission"]),
        (
            "combat/plan.rs",
            "fn",
            &[
                "action_plan",
                "validate_action",
                "admit",
                "range_stage",
                "legal_actions",
            ],
        ),
        (
            "combat/resolve.rs",
            "fn",
            &[
                "perform_action",
                "perform_action_tracked",
                "resolve_use",
                "damage_for",
                "spend_costs",
                "attach_effect",
            ],
        ),
        (
            "combat/tests.rs",
            "mod",
            &[
                "support",
                "rt_refresh_tests",
                "surface_tests",
                "draw_tests",
                "join_leave_facts_tests",
            ],
        ),
    ];

    let declares = |text: &str, kind: &str, name: &str| -> bool {
        text.lines().any(|line| {
            let rest = line
                .strip_prefix("pub(crate) ")
                .or_else(|| line.strip_prefix("pub(super) "))
                .or_else(|| line.strip_prefix("pub "))
                .unwrap_or(line);
            let Some(after_kind) = rest.strip_prefix(kind).and_then(|s| s.strip_prefix(' ')) else {
                return false;
            };
            let Some(after_name) = after_kind.strip_prefix(name) else {
                return false;
            };
            after_name
                .chars()
                .next()
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
        })
    };

    for (file, kind, names) in declarations {
        for name in *names {
            for other in &included {
                let declared = declares(&other.text, kind, name);
                if other.path == *file {
                    assert!(declared, "{kind} {name} must be declared in {file}");
                } else {
                    assert!(
                        !declared,
                        "{kind} {name} is declared in {} as well as {file}",
                        other.path
                    );
                }
            }
        }
    }

    let impl_needles: &[(&str, &[&str])] = &[
        ("combat/mod.rs", &["impl Combatant {"]),
        (
            "combat/definition.rs",
            &[
                "impl EngageRule {",
                "impl Serialize for EffectDefinition {",
                "Deserialize<'de> for EffectDefinition {",
                "impl Serialize for CombatDefinition {",
                "Deserialize<'de> for CombatDefinition {",
            ],
        ),
        (
            "combat/error.rs",
            &[
                "Display for CombatError {",
                "Error for CombatError {}",
                "Display for LegalActionsError {",
                "Error for LegalActionsError {",
            ],
        ),
    ];

    for (file, needles) in impl_needles {
        for needle in *needles {
            for other in &included {
                let found = other.text.contains(needle);
                if other.path == *file {
                    assert!(found, "{needle:?} must appear in {file}");
                } else {
                    assert!(
                        !found,
                        "{needle:?} appears in {} as well as {file}",
                        other.path
                    );
                }
            }
        }
    }
}

fn is_ident_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Index of the `pub` or `pub(…)` visibility immediately before `use_at`,
/// or `use_at` itself when the `use` has no visibility prefix.
fn use_statement_start(bytes: &[u8], use_at: usize) -> usize {
    let mut end = use_at;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end >= 3 && &bytes[end - 3..end] == b"pub" && (end == 3 || !is_ident_byte(bytes[end - 4])) {
        return end - 3;
    }
    if end > 0 && bytes[end - 1] == b')' {
        let mut depth = 0i32;
        let mut cursor = end;
        while cursor > 0 {
            cursor -= 1;
            if bytes[cursor] == b')' {
                depth += 1;
            } else if bytes[cursor] == b'(' {
                depth -= 1;
                if depth == 0 {
                    if cursor >= 3
                        && &bytes[cursor - 3..cursor] == b"pub"
                        && (cursor == 3 || !is_ident_byte(bytes[cursor - 4]))
                    {
                        return cursor - 3;
                    }
                    break;
                }
            }
        }
    }
    use_at
}

/// Every `use` statement in `text`, from its leading visibility (if any) to
/// `;`, skipping comments and string literals.
fn use_statements(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut statements = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
            i += 2;
            let mut depth = 1u32;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && bytes.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] == b'"' {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                } else if bytes[i] == b'"' {
                    i += 1;
                    break;
                } else {
                    i += 1;
                }
            }
            continue;
        }
        if bytes[i] == b'u'
            && bytes.get(i..i + 3) == Some(b"use")
            && (i == 0 || !is_ident_byte(bytes[i - 1]))
            && (i + 3 == bytes.len() || !is_ident_byte(bytes[i + 3]))
        {
            let start = use_statement_start(bytes, i);
            let end = bytes[i..]
                .iter()
                .position(|&byte| byte == b';')
                .map_or(bytes.len(), |offset| i + offset + 1);
            statements.push(text[start..end].trim().to_string());
            i = end;
            continue;
        }
        i += 1;
    }
    statements
}

/// Glob `use` statements a production file may not contain, as
/// `(path, statement)` pairs.
fn glob_import_violations(files: &[SourceFile]) -> Vec<(String, String)> {
    let mut violations = Vec::new();
    for file in files {
        for statement in use_statements(&file.text) {
            if !statement.contains('*') {
                continue;
            }
            let allowed = file.path == "combat/mod.rs"
                && (statement.starts_with("pub use self::")
                    || statement.starts_with("pub(crate) use self::"));
            if !allowed {
                violations.push((file.path.clone(), statement));
            }
        }
    }
    violations
}

#[test]
fn combat_production_imports_are_explicit() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = module_files(&src, "combat", TestFiles::Exclude);
    assert_eq!(
        paths(&files),
        [
            "combat/convert.rs",
            "combat/definition.rs",
            "combat/entry.rs",
            "combat/error.rs",
            "combat/mod.rs",
            "combat/plan.rs",
            "combat/resolve.rs",
            "combat/rounds.rs",
            "combat/rules_view.rs",
            "combat/start.rs",
            "combat/view.rs",
        ],
        "the production walk must hold the ten combat files"
    );
    let violations = glob_import_violations(&files);
    assert!(
        violations.is_empty(),
        "glob imports in combat production files: {violations:?}"
    );
    let synthetic = [SourceFile {
        path: "combat/synthetic.rs".to_string(),
        text: "use super::*;\n".to_string(),
    }];
    let hits = glob_import_violations(&synthetic);
    assert_eq!(hits.len(), 1, "a synthetic glob must be reported: {hits:?}");
    assert_eq!(hits[0].0, "combat/synthetic.rs");
    assert_eq!(hits[0].1, "use super::*;");
}

#[test]
fn history_production_imports_are_explicit() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let files = module_files(&src, "history", TestFiles::Exclude);
    assert_eq!(
        paths(&files),
        [
            "history.rs",
            "history/apply.rs",
            "history/de.rs",
            "history/event.rs",
            "history/journal.rs",
            "history/world.rs",
        ],
        "the production walk must hold the six history files"
    );
    let violations = glob_import_violations(&files);
    assert!(
        violations.is_empty(),
        "glob imports in history production files: {violations:?}"
    );
    let synthetic = [SourceFile {
        path: "history/synthetic.rs".to_string(),
        text: "use super::*;\n".to_string(),
    }];
    let hits = glob_import_violations(&synthetic);
    assert_eq!(hits.len(), 1, "a synthetic glob must be reported: {hits:?}");
    assert_eq!(hits[0].0, "history/synthetic.rs");
    assert_eq!(hits[0].1, "use super::*;");
}
