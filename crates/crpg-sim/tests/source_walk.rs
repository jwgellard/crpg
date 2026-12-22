//! T175: the shared module-walk source helper, exercised on synthetic trees
//! plus one real-tree guard check.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[path = "support/source_walk.rs"]
#[allow(dead_code)]
mod source_walk;

use source_walk::{banned_hits, module_files, TestFiles};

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
                "live_sides",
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
                "view_modifiers",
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
