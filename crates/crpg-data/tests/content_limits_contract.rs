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
fn limits_are_pinned() {
    assert_eq!(
        CAMPAIGN_LIMITS,
        CampaignLimits {
            file_bytes: 16_777_216,
            entries: 65_536,
            depth: 128,
            total_bytes: 268_435_456,
        }
    );
    assert_eq!(ContentLimit::FileBytes.word(), "file_bytes");
    assert_eq!(ContentLimit::Entries.word(), "entries");
    assert_eq!(ContentLimit::Depth.word(), "depth");
    assert_eq!(ContentLimit::TotalBytes.word(), "total_bytes");
}

#[test]
fn oversize_document_is_refused_before_parse() {
    let mut files = support::fixture_files();
    files.insert(path("locale/en.json"), vec![b'{'; 16_777_217]);
    let (limit, max, at, _) = expect_limit(load_campaign(&files, &engine()));
    assert_eq!(limit, ContentLimit::FileBytes);
    assert_eq!(max, 16_777_216);
    assert_eq!(at, "locale/en.json");
}

#[test]
fn document_at_cap_loads() {
    let mut files = support::fixture_files();
    let original = files[&path("locale/en.json")].clone();
    let close = original
        .iter()
        .rposition(|&byte| byte == b'}')
        .expect("closing brace");
    let padding = 16_777_216 - original.len();
    let mut padded = Vec::with_capacity(16_777_216);
    padded.extend_from_slice(&original[..close]);
    padded.resize(padded.len() + padding, b' ');
    padded.extend_from_slice(&original[close..]);
    assert_eq!(padded.len(), 16_777_216);
    files.insert(path("locale/en.json"), padded);
    load_campaign(&files, &engine()).expect("a document at its cap loads");
}

#[test]
fn deep_path_is_refused() {
    let creature = support::fixture_files()[&path("creatures/creature.json")].clone();
    let deep = format!("{}x.json", "d/".repeat(129));
    let mut files = support::fixture_files();
    files.insert(path(&deep), creature.clone());
    let (limit, max, at, _) = expect_limit(load_campaign(&files, &engine()));
    assert_eq!(limit, ContentLimit::Depth);
    assert_eq!(max, 128);
    assert_eq!(at, deep);

    let at_limit = format!("{}x.json", "d/".repeat(128));
    let mut files = support::fixture_files();
    files.insert(path(&at_limit), creature);
    match load_campaign(&files, &engine()) {
        Err(DataError::Layout {
            path: Some(path), ..
        }) => assert_eq!(path.as_str(), at_limit),
        other => panic!("expected Layout at {at_limit}, got {other:?}"),
    }
}

#[test]
fn too_many_entries() {
    let mut files = support::fixture_files();
    for index in 0..65_527 {
        files.insert(path(&format!("zz/{index:05}.json")), Vec::new());
    }
    let (limit, max, at, _) = expect_limit(load_campaign(&files, &engine()));
    assert_eq!(limit, ContentLimit::Entries);
    assert_eq!(max, 65_536);
    assert_eq!(at, "zz/65526.json");

    let mut files = support::fixture_files();
    for index in 0..65_526 {
        files.insert(path(&format!("zz/{index:05}.json")), Vec::new());
    }
    assert_eq!(files.len(), 65_536);
    match load_campaign(&files, &engine()) {
        Err(DataError::Malformed {
            path: Some(path), ..
        }) => assert_eq!(path.as_str(), "zz/00000.json"),
        other => panic!("expected Malformed at zz/00000.json, got {other:?}"),
    }
}

#[test]
fn set_at_every_small_limit_loads() {
    let files = support::fixture_files();
    let longest = files.values().map(Vec::len).max().unwrap();
    let first_longest = files
        .iter()
        .find(|(_, bytes)| bytes.len() == longest)
        .unwrap()
        .0
        .clone();
    let sum: u64 = files.values().map(|bytes| bytes.len() as u64).sum();
    let at_max = CampaignLimits {
        file_bytes: longest as u64,
        entries: files.len(),
        depth: 2,
        total_bytes: sum,
    };
    load_campaign_with_limits(&files, &engine(), &at_max).expect("at every limit loads");

    let lowered = CampaignLimits {
        entries: 9,
        ..at_max
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&files, &engine(), &lowered));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Entries, 9, "worlds/world.json")
    );

    let lowered = CampaignLimits { depth: 1, ..at_max };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&files, &engine(), &lowered));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Depth, 1, "areas/start/area.json")
    );

    let lowered = CampaignLimits {
        file_bytes: longest as u64 - 1,
        ..at_max
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&files, &engine(), &lowered));
    assert_eq!(
        (limit, max, at.as_str()),
        (
            ContentLimit::FileBytes,
            longest as u64 - 1,
            first_longest.as_str()
        )
    );

    let lowered = CampaignLimits {
        total_bytes: sum - 1,
        ..at_max
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&files, &engine(), &lowered));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::TotalBytes, sum - 1, "worlds/world.json")
    );
}

#[test]
fn precedence() {
    let only: Files = BTreeMap::from([(path("a/b.json"), vec![b'x'; 5])]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 1,
        depth: 0,
        total_bytes: 4,
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&only, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Depth, 0, "a/b.json")
    );

    let limits = CampaignLimits { depth: 1, ..limits };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&only, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::FileBytes, 4, "a/b.json")
    );

    let two: Files = BTreeMap::from([
        (path("a.json"), vec![b'x'; 3]),
        (path("b.json"), vec![b'y'; 3]),
    ]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 2,
        depth: 0,
        total_bytes: 5,
    };
    let (limit, max, at, _) = expect_limit(load_campaign_with_limits(&two, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::TotalBytes, 5, "b.json")
    );

    let collision: Files = BTreeMap::from([
        (path("A.json"), b"{}".to_vec()),
        (path("a.json"), b"{}".to_vec()),
    ]);
    let limits = CampaignLimits {
        entries: 1,
        ..CAMPAIGN_LIMITS
    };
    let (limit, max, at, _) =
        expect_limit(load_campaign_with_limits(&collision, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Entries, 1, "a.json")
    );
}

#[test]
fn entries_checked_before_depth_file_bytes_and_total_bytes() {
    // The second path crosses entries, depth, file_bytes and total_bytes at
    // once; Reading 3's order names Entries.
    let files: Files = BTreeMap::from([
        (path("a.json"), b"{}".to_vec()),
        (path("b/c.json"), vec![b'x'; 5]),
    ]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 1,
        depth: 0,
        total_bytes: 4,
    };
    let (limit, max, at, _) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Entries, 1, "b/c.json")
    );
}

#[test]
fn depth_limit_runs_before_parse() {
    // a.json is malformed and sorts first; the required files let the set
    // pass the path phase, so only parse-before-limits would report Malformed.
    let files: Files = BTreeMap::from([
        (path("a.json"), b"{".to_vec()),
        (path("assets/assets.lock"), b"{}".to_vec()),
        (path("campaign.json"), b"{}".to_vec()),
        (path("campaign.lock"), b"{}".to_vec()),
        (path("z/y/x.json"), b"{}".to_vec()),
    ]);
    let limits = CampaignLimits {
        file_bytes: 8,
        entries: 5,
        depth: 1,
        total_bytes: 16,
    };
    let (limit, max, at, _) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::Depth, 1, "z/y/x.json")
    );
}

#[test]
fn file_bytes_limit_runs_before_parse() {
    let files: Files = BTreeMap::from([
        (path("a.json"), b"{".to_vec()),
        (path("assets/assets.lock"), b"{}".to_vec()),
        (path("campaign.json"), b"{}".to_vec()),
        (path("campaign.lock"), b"{}".to_vec()),
        (path("z.json"), vec![b'x'; 5]),
    ]);
    let limits = CampaignLimits {
        file_bytes: 4,
        entries: 5,
        depth: 2,
        total_bytes: 16,
    };
    let (limit, max, at, _) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::FileBytes, 4, "z.json")
    );
}

#[test]
fn total_bytes_limit_runs_before_parse() {
    let files: Files = BTreeMap::from([
        (path("a.json"), b"{".to_vec()),
        (path("assets/assets.lock"), b"{}".to_vec()),
        (path("campaign.json"), b"{}".to_vec()),
        (path("campaign.lock"), b"{}".to_vec()),
        (path("z.json"), vec![b'x'; 4]),
    ]);
    let limits = CampaignLimits {
        file_bytes: 8,
        entries: 5,
        depth: 2,
        total_bytes: 10,
    };
    let (limit, max, at, _) =
        expect_limit(load_campaign_with_limits(&files, &engine(), &limits));
    assert_eq!(
        (limit, max, at.as_str()),
        (ContentLimit::TotalBytes, 10, "z.json")
    );
}

#[test]
fn diagnostic() {
    let mut files = support::fixture_files();
    files.insert(path("locale/en.json"), vec![b'{'; 16_777_217]);
    let diagnostics = validate_files(&files, &engine());
    assert_eq!(
        diagnostics,
        vec![Diagnostic {
            file: Some(path("locale/en.json")),
            pointer: String::new(),
            severity: Severity::Error,
            code: DiagnosticCode::ContentLimit,
            message: "content limit file_bytes of 16777216 exceeded at locale/en.json".to_owned(),
            suggested_fix: None,
        }]
    );
}

#[test]
fn load_campaign_delegates() {
    let files = support::fixture_files();
    match (
        load_campaign(&files, &engine()),
        load_campaign_with_limits(&files, &engine(), &CAMPAIGN_LIMITS),
    ) {
        (Ok(left), Ok(right)) => assert_eq!(left, right),
        (Err(left), Err(right)) => {
            panic!("fixture unexpectedly failed: {left} and {right}")
        }
        _ => panic!("load_campaign and load_campaign_with_limits disagree on the fixture"),
    }

    let mut too_many = support::fixture_files();
    for index in 0..65_527 {
        too_many.insert(path(&format!("zz/{index:05}.json")), Vec::new());
    }
    let direct = load_campaign(&too_many, &engine()).unwrap_err();
    let explicit = load_campaign_with_limits(&too_many, &engine(), &CAMPAIGN_LIMITS).unwrap_err();
    assert_eq!(direct.to_string(), explicit.to_string());
}
