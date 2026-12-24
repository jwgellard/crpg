#![forbid(unsafe_code)]
//! T211a: duplicate faction relations are refused by `validate`.
mod support;

use crpg_core::Ulid;
use crpg_data::{
    load_campaign, validate, Diagnostic, DiagnosticCode, Document, Faction, FactionRelation,
    LoadedCampaign, Severity, SourcePath,
};
use serde_json::json;

fn id(n: u128) -> Ulid {
    Ulid::from_u128(n)
}

fn path(text: &str) -> SourcePath {
    text.parse().unwrap()
}

fn valid_loaded() -> LoadedCampaign {
    load_campaign(&support::fixture_files(), &"0.1.0".parse().unwrap()).unwrap()
}

fn rels(items: &[(Ulid, i32)]) -> Vec<FactionRelation> {
    items
        .iter()
        .map(|(target, disposition)| FactionRelation {
            faction: *target,
            disposition: *disposition,
        })
        .collect()
}

fn fac(campaign: &mut LoadedCampaign, file: &str, n: u128, relations: Vec<FactionRelation>) {
    let slug = file
        .rsplit('/')
        .next()
        .and_then(|name| name.strip_suffix(".json"))
        .unwrap()
        .to_owned();
    campaign.documents.insert(
        path(file),
        Document::Faction(Faction {
            id: id(n),
            slug,
            name: "fixture.creature".into(),
            note: None,
            relations,
        }),
    );
}

fn duplicate_diagnostic(
    file: &str,
    index: usize,
    target: Ulid,
    faction: Ulid,
    first: usize,
) -> Diagnostic {
    Diagnostic {
        file: Some(path(file)),
        pointer: format!("/relations/{index}/faction"),
        severity: Severity::Error,
        code: DiagnosticCode::DuplicateRelation,
        message: format!(
            "duplicate relation to faction {target} for faction {faction} (first at /relations/{first})"
        ),
        suggested_fix: Some(
            "remove the later relation or keep only one relation to each other faction".into(),
        ),
    }
}

/// D1 (B-1).
#[test]
fn duplicate_relation_refused_at_later_entry() {
    let a = id(9401);
    let b = id(9402);
    let c = id(9403);
    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(b, 1), (c, 0), (b, -2)]),
    );
    fac(&mut campaign, "factions/b.json", 9402, Vec::new());
    fac(&mut campaign, "factions/c.json", 9403, Vec::new());
    assert_eq!(
        validate(&campaign),
        vec![Diagnostic {
            file: Some(path("factions/a.json")),
            pointer: "/relations/2/faction".into(),
            severity: Severity::Error,
            code: DiagnosticCode::DuplicateRelation,
            message: format!(
                "duplicate relation to faction {b} for faction {a} (first at /relations/0)"
            ),
            suggested_fix: Some(
                "remove the later relation or keep only one relation to each other faction".into()
            ),
        }]
    );
}

/// D2 (B-1).
#[test]
fn every_later_duplicate_names_the_first() {
    let a = id(9401);
    let b = id(9402);
    let c = id(9403);

    // (a) Two later entries duplicate the first, both naming index 0.
    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(b, 0), (b, 1), (c, 0), (b, -1)]),
    );
    fac(&mut campaign, "factions/b.json", 9402, Vec::new());
    fac(&mut campaign, "factions/c.json", 9403, Vec::new());
    let diagnostics = validate(&campaign);
    assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
    assert_eq!(
        diagnostics
            .iter()
            .map(|d| (d.pointer.as_str(), d.code))
            .collect::<Vec<_>>(),
        vec![
            ("/relations/1/faction", DiagnosticCode::DuplicateRelation),
            ("/relations/3/faction", DiagnosticCode::DuplicateRelation),
        ]
    );
    for diagnostic in &diagnostics {
        assert!(
            diagnostic.message.ends_with("(first at /relations/0)"),
            "{}",
            diagnostic.message
        );
        assert_eq!(diagnostic.file, Some(path("factions/a.json")));
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(
            diagnostic.suggested_fix.as_deref(),
            Some("remove the later relation or keep only one relation to each other faction")
        );
    }
    assert_eq!(
        diagnostics[0].message,
        format!("duplicate relation to faction {b} for faction {a} (first at /relations/0)")
    );
    assert_eq!(
        diagnostics[1].message,
        format!("duplicate relation to faction {b} for faction {a} (first at /relations/0)")
    );

    // (b) Equal dispositions, first not at index 0.
    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(c, 0), (b, 0), (b, 0)]),
    );
    fac(&mut campaign, "factions/b.json", 9402, Vec::new());
    fac(&mut campaign, "factions/c.json", 9403, Vec::new());
    assert_eq!(
        validate(&campaign),
        vec![Diagnostic {
            file: Some(path("factions/a.json")),
            pointer: "/relations/2/faction".into(),
            severity: Severity::Error,
            code: DiagnosticCode::DuplicateRelation,
            message: format!(
                "duplicate relation to faction {b} for faction {a} (first at /relations/1)"
            ),
            suggested_fix: Some(
                "remove the later relation or keep only one relation to each other faction".into()
            ),
        }]
    );
}

/// D3 (B-2).
#[test]
fn self_relation_is_one_relation() {
    let a = id(9401);
    let mut campaign = valid_loaded();
    fac(&mut campaign, "factions/a.json", 9401, rels(&[(a, 0)]));
    assert_eq!(validate(&campaign), vec![]);

    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(a, 0), (a, 1)]),
    );
    assert_eq!(
        validate(&campaign),
        vec![duplicate_diagnostic("factions/a.json", 1, a, a, 0)]
    );
}

/// D4 (B-2).
#[test]
fn distinct_directions_and_factions_are_not_duplicates() {
    let a = id(9401);
    let b = id(9402);
    let mut campaign = valid_loaded();
    fac(&mut campaign, "factions/a.json", 9401, rels(&[(b, 0)]));
    fac(&mut campaign, "factions/b.json", 9402, rels(&[(a, 0)]));
    fac(
        &mut campaign,
        "factions/c.json",
        9403,
        rels(&[(a, 0), (b, 0)]),
    );
    fac(&mut campaign, "factions/d.json", 9404, rels(&[(b, 0)]));
    assert_eq!(validate(&campaign), vec![]);
}

/// D5 (B-1, B-2).
#[test]
fn each_faction_is_reported_at_its_own_path() {
    let a = id(9401);
    let b = id(9402);
    let c = id(9403);
    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(b, 0), (b, 1)]),
    );
    fac(&mut campaign, "factions/b.json", 9402, Vec::new());
    fac(
        &mut campaign,
        "factions/c.json",
        9403,
        rels(&[(b, 0), (b, 1)]),
    );
    assert_eq!(
        validate(&campaign),
        vec![
            duplicate_diagnostic("factions/a.json", 1, b, a, 0),
            duplicate_diagnostic("factions/c.json", 1, b, c, 0),
        ]
    );
}

/// D6 (B-2).
#[test]
fn duplicate_detection_is_independent_of_target_resolution() {
    let gone = id(9499);
    let pairs = |diagnostics: Vec<Diagnostic>| -> Vec<(String, DiagnosticCode)> {
        diagnostics
            .into_iter()
            .map(|d| (d.pointer, d.code))
            .collect()
    };

    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(gone, 0), (gone, 1)]),
    );
    assert_eq!(
        pairs(validate(&campaign)),
        vec![
            (
                "/relations/0/faction".into(),
                DiagnosticCode::DanglingReference
            ),
            (
                "/relations/1/faction".into(),
                DiagnosticCode::DanglingReference
            ),
            (
                "/relations/1/faction".into(),
                DiagnosticCode::DuplicateRelation
            ),
        ]
    );

    let mut campaign = valid_loaded();
    fac(
        &mut campaign,
        "factions/a.json",
        9401,
        rels(&[(id(4), 0), (id(4), 1)]),
    );
    assert_eq!(
        pairs(validate(&campaign)),
        vec![
            (
                "/relations/0/faction".into(),
                DiagnosticCode::WrongReferenceKind
            ),
            (
                "/relations/1/faction".into(),
                DiagnosticCode::DuplicateRelation
            ),
            (
                "/relations/1/faction".into(),
                DiagnosticCode::WrongReferenceKind
            ),
        ]
    );
}

/// D7 (B-3).
#[test]
fn duplicate_relation_wire_spelling_and_place() {
    assert_eq!(
        DiagnosticCode::DuplicateRelation.as_str(),
        "duplicate_relation"
    );
    assert_eq!(
        DiagnosticCode::DuplicateRelation.to_string(),
        "duplicate_relation"
    );
    assert_eq!(
        serde_json::to_value(DiagnosticCode::DuplicateRelation).unwrap(),
        json!("duplicate_relation")
    );
    assert_eq!(
        serde_json::from_value::<DiagnosticCode>(json!("duplicate_relation")).unwrap(),
        DiagnosticCode::DuplicateRelation
    );
    assert!(DiagnosticCode::DuplicateNamespace < DiagnosticCode::DuplicateRelation);
}
