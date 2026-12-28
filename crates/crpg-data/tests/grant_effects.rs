#![forbid(unsafe_code)]
//! T171a2e: effect grants at grant sites (`misplaced_effect`), the two
//! example rulesets and unchanged existing findings (crpg-data only).
use crpg_data::{
    campaign_document_path, load_campaign, read_document, validate, validate_runnable,
    write_document, Diagnostic, DiagnosticCode, LoadedCampaign, Severity,
};
use serde_json::{json, Value};
use std::path::PathBuf;

#[path = "support/s1_fixture.rs"]
mod s1_fixture;
use s1_fixture::*;

/// Example (i)'s ruleset with its `creation`, then `change`.
fn ri_creation(change: impl FnOnce(&mut Value)) -> Value {
    ruleset_i(|v| {
        v["creation"] = full_creation();
        change(v);
    })
}

/// S1 with (i) and its effect `U60`.
fn clean_campaign() -> LoadedCampaign {
    campaign_i(ri_creation(|_| {}))
}

/// Only the `misplaced_effect` findings.
fn misplaced(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    validate(campaign)
        .into_iter()
        .filter(|finding| finding.code == DiagnosticCode::MisplacedEffect)
        .collect()
}

fn assert_misplaced(campaign: &LoadedCampaign, pointer: &str, message: String, fix: &str) {
    let findings = validate(campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    let finding = &findings[0];
    assert_eq!(finding.code, DiagnosticCode::MisplacedEffect);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.file, Some(path("rulesets/srd-lite.json")));
    assert_eq!(finding.pointer, pointer);
    assert_eq!(finding.message, message);
    assert_eq!(finding.suggested_fix.as_deref(), Some(fix));
}

fn m3_message(effect: &str) -> String {
    format!(
        "grant of ruleset {} names effect {effect}, whose lifetime is rounds; a grant needs permanent or until_rest",
        u("16")
    )
}

const M3_FIX: &str = "set the effect's lifetime to permanent or until_rest, or name another effect";

/// E1 (B-21): effect grants at the three grant sites.
#[test]
fn grant_effect_lifetimes() {
    let clean = clean_campaign();
    assert_eq!(misplaced(&clean), Vec::<Diagnostic>::new());
    assert_eq!(validate(&clean), Vec::<Diagnostic>::new());

    // Option `tough` grants `U42` (`while_equipped`): one M2.
    let campaign = campaign_i(ri_creation(|v| {
        v["options"][5]["grants"][0]["value"] = json!(u("42"));
    }));
    assert_misplaced(
        &campaign,
        "/options/5/grants/0/value",
        format!(
            "grant of ruleset {} names effect {}, whose lifetime while_equipped only an item's equip effects may use",
            u("16"),
            u("42")
        ),
        "name an effect with another lifetime",
    );

    // Option `tough` grants `U1B` (rounds): one M3.
    let campaign = campaign_i(ri_creation(|v| {
        v["options"][5]["grants"][0]["value"] = json!(u("1B"));
    }));
    assert_misplaced(
        &campaign,
        "/options/5/grants/0/value",
        m3_message(&u("1B")),
        M3_FIX,
    );

    // Option `tough` grants `U40` (`until_rest`): none.
    let campaign = campaign_i(ri_creation(|v| {
        v["options"][5]["grants"][0]["value"] = json!(u("40"));
    }));
    assert_eq!(validate(&campaign), Vec::<Diagnostic>::new());

    // A fighter level grant of `U1B`: one M3 at the appended grant.
    let campaign = campaign_i(ri_creation(|v| {
        v["progressions"][1]["levels"][0]["grants"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "effect", "value": u("1B")}));
    }));
    assert_misplaced(
        &campaign,
        "/progressions/1/levels/0/grants/2/value",
        m3_message(&u("1B")),
        M3_FIX,
    );

    // A creation grant step's `U1B`: one M3 at the appended grant.
    let campaign = campaign_i(ri_creation(|v| {
        v["creation"]["steps"][2]["value"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type": "effect", "value": u("1B")}));
    }));
    assert_misplaced(
        &campaign,
        "/creation/steps/2/value/2/value",
        m3_message(&u("1B")),
        M3_FIX,
    );

    // An unresolved effect gives the dangling finding only.
    let campaign = campaign_i(ri_creation(|v| {
        v["options"][5]["grants"][0]["value"] = json!(u("99"));
    }));
    let findings = validate(&campaign);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].code, DiagnosticCode::DanglingReference);
    assert_eq!(findings[0].pointer, "/options/5/grants/0/value");
    assert_eq!(
        findings[0].message,
        format!("dangling ruleset grant effect reference to {}", u("99"))
    );
    assert!(misplaced(&campaign).is_empty());
}

fn stable_read(value: &Value) -> Vec<u8> {
    let doc = read_value(value).expect("reads");
    let first = write_document(&doc).unwrap();
    let reread = read_document(&first).unwrap();
    let second = write_document(&reread).unwrap();
    assert_eq!(
        first, second,
        "write(read(write(read(x)))) == write(read(x))"
    );
    first
}

/// Example (ii): a classless percentile ruleset with action points, point-buy
/// and perks.
fn percentile() -> Value {
    json!({
        "schema": "crpg.ruleset/2", "id": u("50"), "slug": "percentile",
        "name": "fixture.percentile", "package": "percentile", "version": "0.1.0",
        "health_stat": "health", "attributes": ["stealth"],
        "stats": [{"kind": "int", "name": "stealth"}, {"kind": "int", "name": "healing_rate"},
                  {"kind": "int", "name": "fatigue"}, {"kind": "int", "name": "load"},
                  {"kind": "int", "name": "health"}, {"kind": "int", "name": "lockpick"},
                  {"kind": "int", "name": "wits"}, {"kind": "int", "name": "xp"},
                  {"kind": "int", "name": "oddity_xp"}],
        "pools": [{"id": u("51"), "max": 6, "refresh": {"type": "on_turn_start"}}],
        "abilities": [u("17")],
        "slots": [{"slot": "hand"}, {"slot": "body", "capacity": 3}],
        "item_totals": [{"stat": "load", "item_stat": "weight", "scope": "carried"}],
        "rests": [{"id": u("52"), "name": "fixture.rest.sleep", "seconds": 21600,
          "requires": {"type": "not", "value": {"type": "has_tag", "value": "enemies_near"}},
          "item_costs": [{"item": {"type": "tag", "value": "food"}, "amount": 1}],
          "recovers": [{"target": {"type": "stat", "value": "health"},
                        "amount": {"type": "stat", "value": "healing_rate"}},
                       {"target": {"type": "stat", "value": "fatigue"},
                        "amount": {"type": "fixed", "value": -2}},
                       {"target": {"type": "pool", "value": u("51")}}],
          "removes": [u("1B")]}],
        "options": [
         {"id": "nimble", "name": "fixture.opt.nimble", "tags": ["perk"],
          "requires": {"type": "stat", "value": {"stat": "stealth", "op": "at_least", "value": 40}},
          "grants": [{"type": "pool", "value": {"pool": u("51"), "amount": 1}}]},
         {"id": "tinkerer", "name": "fixture.opt.tinkerer", "tags": ["perk"],
          "grants": [{"type": "stat", "value": {"stat": "lockpick", "op": "add", "value": 10}}]}],
        "choices": [
         {"id": "skills", "name": "fixture.choice.skills",
          "kind": {"type": "points", "value": {
           "budget": {"type": "add", "value": {"left": {"type": "literal", "value": {"type": "int", "value": 20}},
             "right": {"type": "multiply", "value": {"left": {"type": "literal", "value": {"type": "int", "value": 2}}, "right": {"type": "stat", "value": "wits"}}}}},
           "stats": [{"stat": "stealth", "max": 40, "costs": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3]},
                     {"stat": "lockpick", "max": 40, "costs": [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 2, 3]}]}}},
         {"id": "perk", "name": "fixture.choice.perk",
          "kind": {"type": "options", "value": {"count": 1, "from": {"type": "tagged", "value": "perk"}}}}],
        "progressions": [
         {"id": "career", "name": "fixture.prog.career", "xp_stat": "xp",
          "levels": [{"threshold": 100, "grants": [{"type": "choice", "value": "skills"}, {"type": "choice", "value": "perk"}]},
                     {"threshold": 250, "grants": [{"type": "choice", "value": "skills"}, {"type": "choice", "value": "perk"}]}]},
         {"id": "oddities", "name": "fixture.prog.oddities", "xp_stat": "oddity_xp",
          "levels": [{"threshold": 10, "grants": [{"type": "stat", "value": {"stat": "wits", "op": "add", "value": 1}}]},
                     {"threshold": 30, "grants": [{"type": "stat", "value": {"stat": "wits", "op": "add", "value": 1}}]}]}],
        "creation": {"steps": [{"type": "choose", "value": "skills"}, {"type": "choose", "value": "perk"}]}
    })
}

/// E2 (B-22): the two rulesets read stably, and S1 with (i) validates clean.
#[test]
fn two_rulesets_read() {
    let _ = stable_read(&ri_creation(|_| {}));
    let _ = stable_read(&percentile());
    let clean = clean_campaign();
    assert_eq!(validate(&clean), Vec::<Diagnostic>::new());
}

fn repo(relative: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

/// E3: existing findings of S and the demo adventure equal T171a1's end state.
#[test]
fn existing_findings_unchanged() {
    let implicit = |encounter: &str| Diagnostic {
        file: Some(path("campaign.json")),
        pointer: "/players".into(),
        severity: Severity::Warning,
        code: DiagnosticCode::ImplicitSeatPlan,
        message: format!(
            "no players: one slot controls the side of encounter {encounter}'s first participant"
        ),
        suggested_fix: Some("set players to choose what each player controls".into()),
    };

    let srd = load_srd();
    assert_eq!(validate(&srd), Vec::<Diagnostic>::new());
    assert_eq!(validate_runnable(&srd), vec![implicit(&u("1C"))]);

    let root = repo("campaigns/demo/adventure");
    let mut files = read_tree(&root);
    files.retain(|name, _| campaign_document_path(name.as_str()).unwrap().is_some());
    let engine: semver::Version = "0.1.0".parse().unwrap();
    let demo = load_campaign(&files, &engine).unwrap();
    assert_eq!(validate(&demo), Vec::<Diagnostic>::new());
    assert_eq!(
        validate_runnable(&demo),
        vec![implicit("0000000000000000000000000N")],
    );
}
