#![forbid(unsafe_code)]
mod support;
use crpg_data::*;
use std::collections::BTreeMap;

type Files = BTreeMap<SourcePath, Vec<u8>>;

fn engine() -> semver::Version {
    "0.1.0".parse().unwrap()
}

fn path(s: &str) -> SourcePath {
    s.parse().unwrap()
}

fn expect_limit(result: Result<LoadedCampaign, DataError>) -> (ContentLimit, u64, String, String) {
    match result {
        Err(error @ DataError::Limit { .. }) => {
            let DataError::Limit { limit, max, path } = &error else {
                unreachable!();
            };
            (*limit, *max, path.as_str().to_owned(), error.to_string())
        }
        Err(other) => panic!("expected DataError::Limit, got {other:?}"),
        Ok(_) => panic!("expected DataError::Limit, got Ok"),
    }
}

#[test]
fn b1_limits_phase_runs_first_and_rest_is_unchanged() {
    // A set over a limit is refused before parsing: the bytes are not JSON.
    let bad: Files = BTreeMap::from([(path("bad.json"), vec![b'{'; 5])]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 1,
        depth: 0,
        total_bytes: 10,
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&bad, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::FileBytes, 4, "bad.json")
    );

    // A set within the limits runs today's loader body (layout, engine, index, locks).
    let files = support::fixture_files();
    let loaded =
        load_campaign_with_limits(&files, &engine(), &CAMPAIGN_LIMITS).expect("fixture loads");
    assert_eq!(serialize_campaign(&loaded).unwrap(), files);
    let wrong_engine: semver::Version = "9.0.0".parse().unwrap();
    match load_campaign_with_limits(&files, &wrong_engine, &CAMPAIGN_LIMITS) {
        Err(DataError::EngineIncompatible { .. }) => {}
        other => panic!("expected EngineIncompatible, got {other:?}"),
    }
}

#[test]
fn b2_failure_is_typed_limit_with_its_max_and_path() {
    let files: Files = BTreeMap::from([(path("a.json"), b"12345".to_vec())]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 10,
        depth: 10,
        total_bytes: 100,
    };
    let (limit, max, at, display) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::FileBytes, 4, "a.json")
    );
    assert_eq!(display, "content limit file_bytes of 4 exceeded at a.json");

    let files: Files = BTreeMap::from([
        (path("a.json"), b"{}".to_vec()),
        (path("b.json"), b"{}".to_vec()),
    ]);
    let limits = CampaignLimits {
        file_bytes: 100,
        entries: 1,
        depth: 10,
        total_bytes: 100,
    };
    let (limit, max, at, display) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Entries, 1, "b.json")
    );
    assert_eq!(display, "content limit entries of 1 exceeded at b.json");

    let files: Files = BTreeMap::from([(path("a/b.json"), b"{}".to_vec())]);
    let limits = CampaignLimits {
        file_bytes: 100,
        entries: 10,
        depth: 0,
        total_bytes: 100,
    };
    let (limit, max, at, display) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Depth, 0, "a/b.json")
    );
    assert_eq!(display, "content limit depth of 0 exceeded at a/b.json");

    let files: Files = BTreeMap::from([
        (path("a.json"), vec![b'x'; 3]),
        (path("b.json"), vec![b'y'; 3]),
    ]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 10,
        depth: 0,
        total_bytes: 5,
    };
    let (limit, max, at, display) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::TotalBytes, 5, "b.json")
    );
    assert_eq!(display, "content limit total_bytes of 5 exceeded at b.json");
}

#[test]
fn b3_load_campaign_uses_limits_and_validate_files_reports_content_limit() {
    let mut files = support::fixture_files();
    files.insert(path("locale/en.json"), vec![b'{'; 16_777_217]);
    let (limit, max, at, display) = expect_limit(load_campaign(&files, &engine()));
    assert_eq!(limit, ContentLimit::FileBytes);
    assert_eq!(max, 16_777_216);
    assert_eq!(at, "locale/en.json");
    assert_eq!(
        display,
        "content limit file_bytes of 16777216 exceeded at locale/en.json"
    );

    let diagnostics = validate_files(&files, &engine());
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, DiagnosticCode::ContentLimit);
    assert_eq!(DiagnosticCode::ContentLimit.as_str(), "content_limit");
    assert_eq!(
        diagnostic.file.as_ref().map(SourcePath::as_str),
        Some("locale/en.json")
    );
    assert_eq!(diagnostic.pointer, "");
    assert_eq!(diagnostic.severity, Severity::Error);
    assert_eq!(diagnostic.message, display);
    assert_eq!(diagnostic.suggested_fix, None);
}

#[test]
fn b4_a_set_at_every_limit_loads() {
    let files = support::fixture_files();
    let longest = files.values().map(Vec::len).max().unwrap();
    let sum: u64 = files.values().map(|bytes| bytes.len() as u64).sum();
    let limits = CampaignLimits {
        file_bytes: longest as u64,
        entries: files.len(),
        depth: 2,
        total_bytes: sum,
    };
    let loaded = load_campaign_with_limits(&files, &engine(), &limits).expect("equal is allowed");
    assert_eq!(loaded.documents.len(), 10);

    // Only exceeding fails: lowering any one of the four by one refuses the fixture.
    for lowered in [
        CampaignLimits {
            entries: 9,
            ..limits
        },
        CampaignLimits { depth: 1, ..limits },
        CampaignLimits {
            file_bytes: longest as u64 - 1,
            ..limits
        },
        CampaignLimits {
            total_bytes: sum - 1,
            ..limits
        },
    ] {
        assert!(matches!(
            load_campaign_with_limits(&files, &engine(), &lowered),
            Err(DataError::Limit { .. })
        ));
    }
}
