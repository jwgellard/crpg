//! T181: the rules view of a record (ADR-0039 A1.8).

use std::fs;
use std::path::Path;

fn source(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(name);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{} reads: {error}", path.display()))
}

/// S1 (T181a): the action plan builds through the one view function.
#[test]
fn the_plan_builds_through_the_view() {
    let plan = source("combat/plan.rs");
    assert!(
        plan.contains("entity_view("),
        "plan.rs must call entity_view"
    );
    assert!(
        !plan.contains("base_block("),
        "plan.rs must not build a base block"
    );
    assert!(
        !plan.contains("combatant_tags("),
        "plan.rs must not build tags"
    );
    assert!(
        !plan.contains("view_modifiers("),
        "plan.rs must not build modifiers"
    );
    let view = source("combat/view.rs");
    assert!(
        !view.contains("fn view_modifiers"),
        "view_modifiers is removed"
    );
    let start = source("combat/start.rs");
    assert!(
        start.contains("int_stats(ruleset)"),
        "start.rs must call int_stats"
    );
}
