//! T168d: event pages run in Play (F-1, D-1, D-2, D-4; G0-G2). Every expected
//! value is the contract's, never read back from a run.
//!
//! `pages` is the checked-in `combat_pages` fixture; `basic` is the
//! `combat_basic` root, every test's control.

use std::path::PathBuf;
use std::str::FromStr;

use crpg_data::{read_document, write_document, Document};
use crpg_script::{campaign_interpreter, PageVocabulary};
use crpg_server::host::Host;

use super::*;

/// `Q`, the `main` quest.
const Q: &str = "0000000000000000000000Q000";
/// `D`, its completed state.
const D: &str = "0000000000000000000000Q002";
/// `Q2`, the `any` quest.
const Q2: &str = "0000000000000000000000Q100";
/// `S2`, its only state.
const S2: &str = "0000000000000000000000Q101";

/// The page that cannot run: an `area_enter` entry (G2).
const BAD_PAGE: &str = r#"{"area":"0000000000000000000000000D","graphs":[{"edges":[],"entry":{"kind":"area_enter"},"id":"0000000000000000000000P900","locals":[],"name":"fixture.start","nodes":[{"body":{"kind":"wait","ticks":1},"id":"0000000000000000000000P901"}],"slug":"bad-page","start":"0000000000000000000000P901"}],"schema":"crpg.triggers/1"}"#;
/// The entry G2's control swaps in.
const GOOD_ENTRY: &str =
    r#"{"kind":"death","subject":{"kind":"placement","target":"0000000000000000000000000F"}}"#;
/// The text G2 expects, one space at the contract's line break.
const REFUSED: &str = "CAMPAIGN_INVALID: event pages refused: 0000000000000000000000P900 unsupported_trigger at /entry/kind";

fn ulid(text: &str) -> Ulid {
    Ulid::from_str(text).expect("a valid id text")
}

fn pages() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("combat_pages")
}

fn path_text(path: &Path) -> String {
    path.to_str().expect("a UTF-8 path").to_string()
}

fn host(core: &BridgeCore) -> &Host {
    live(core).expect("open").authority.host()
}

/// Opens `root` as G1 does: side "Goblin", then `poll(0)`.
fn open_pages_core(root: &Path) -> (BridgeCore, LocalLink) {
    let mut core = BridgeCore::new();
    let link = LocalLink::new(LINK_FRAMES);
    assert_eq!(
        core.open_on(&path_text(root), "", "Goblin", 1, &link),
        BridgeCode::Ok
    );
    assert_eq!(core.poll(0), BridgeCode::Ok);
    (core, link)
}

/// G0 (F-1): the fixture is `combat_basic` byte for byte plus the three new
/// files and the changed locale table, each file its own canonical bytes.
#[test]
fn the_pages_fixture_is_combat_basic_plus_pages() {
    let basic_files = collect_campaign(&RealFs, &fixture_root()).expect("basic collects");
    let pages_files = collect_campaign(&RealFs, &pages()).expect("pages collects");

    let added = [
        "areas/start/triggers.json",
        "quests/any.json",
        "quests/main.json",
    ];
    let mut expected_paths: Vec<&str> = basic_files.keys().map(|path| path.as_str()).collect();
    expected_paths.extend(added);
    expected_paths.sort_unstable();
    let actual_paths: Vec<&str> = pages_files.keys().map(|path| path.as_str()).collect();
    assert_eq!(actual_paths, expected_paths, "exactly three added files");
    // The walk skips dot files, so `.gitattributes` is compared on disk.
    assert_eq!(
        fs::read(pages().join(".gitattributes")).expect("pages .gitattributes"),
        fs::read(fixture_root().join(".gitattributes")).expect("basic .gitattributes"),
        ".gitattributes differs"
    );

    for (path, bytes) in &basic_files {
        if path.as_str() == "locale/en.json" {
            continue;
        }
        assert_eq!(
            pages_files.get(path),
            Some(bytes),
            "{} differs",
            path.as_str()
        );
    }

    for path in ["locale/en.json", added[0], added[1], added[2]] {
        let key = path.parse().expect("a source path");
        let bytes = pages_files.get(&key).expect("present");
        let document = read_document(bytes).expect("reads");
        assert_eq!(
            &write_document(&document).expect("writes"),
            bytes,
            "{path} is not its own canonical bytes"
        );
    }

    // The locale table: combat_basic's strings plus the seven new keys.
    let strings_of = |files: &BTreeMap<crpg_data::SourcePath, Vec<u8>>| {
        let key = "locale/en.json".parse().expect("a source path");
        match read_document(files.get(&key).expect("locale")).expect("reads") {
            Document::Locale(locale) => locale.strings,
            other => panic!("locale/en.json is {other:?}"),
        }
    };
    let basic_strings = strings_of(&basic_files);
    let pages_strings = strings_of(&pages_files);
    let new_keys = [
        "fixture.page-any",
        "fixture.page-goblin",
        "fixture.quest-any",
        "fixture.quest-any-seen",
        "fixture.quest-main",
        "fixture.quest-main-completed",
        "fixture.quest-main-started",
    ];
    assert_eq!(pages_strings.len(), basic_strings.len() + new_keys.len());
    for (key, text) in &basic_strings {
        assert_eq!(pages_strings.get(key), Some(text), "{key} changed");
    }
    for key in new_keys {
        let text = pages_strings.get(key).expect("new key present");
        assert!(!text.is_empty(), "{key} has text");
    }

    let engine = env!("CARGO_PKG_VERSION").parse().expect("engine version");
    let loaded = crpg_data::load_campaign(&pages_files, &engine).expect("loads");
    assert!(crpg_data::validate(&loaded).is_empty(), "validates clean");
    assert!(campaign_interpreter(&loaded, PageVocabulary::builtin()).is_ok());
}

/// G1 (D-1, D-2, E4): the goblin dies and the quest completes, in the same
/// call that commits the death; the twin `combat_basic` open never moves one.
#[test]
fn the_goblin_dies_and_the_quest_completes_in_play() {
    let (mut p, _p_link) = open_pages_core(&pages());
    let (mut b, _b_link) = open_pages_core(&fixture_root());
    assert!(host(&p).event_pages_bound());
    assert!(host(&b).event_pages_bound());
    let (q, q2, done, seen) = (ulid(Q), ulid(Q2), ulid(D), ulid(S2));

    // The contract's K: the calls of `fixture_strike_discloses_every_event_field`.
    #[derive(Clone, Copy)]
    enum Call {
        Option,
        OptionAtOne,
        Poll(u64),
    }
    let k = [
        Call::OptionAtOne,
        Call::Poll(10),
        Call::Poll(1010),
        Call::Poll(2010),
        Call::Option,
        Call::Poll(3010),
        Call::Poll(4010),
        Call::Poll(5010),
        Call::Option,
        Call::Poll(6010),
        Call::Poll(7010),
        Call::Poll(8010),
    ];
    let run = |core: &mut BridgeCore, call: Call| {
        let code = match call {
            Call::OptionAtOne => core.submit_option(1, 0),
            Call::Option => core.submit_option(core.view().revision(), 0),
            Call::Poll(now) => core.poll(now),
        };
        assert_eq!(code, BridgeCode::Ok);
    };
    for (index, call) in k.into_iter().enumerate() {
        run(&mut p, call);
        run(&mut b, call);
        assert_eq!(
            p.view().events(),
            b.view().events(),
            "call {index}: the views differ"
        );
        let last = index + 1 == k.len();
        let expected = |state| if last { Some(state) } else { None };
        assert_eq!(host(&p).quest_state(q), expected(done), "call {index}: Q");
        assert_eq!(host(&p).quest_state(q2), expected(seen), "call {index}: Q2");
        assert_eq!(host(&b).quest_state(q), None, "call {index}: control Q");
        assert_eq!(host(&b).quest_state(q2), None, "call {index}: control Q2");
    }

    let events = b.view().events().to_vec();
    assert_eq!(events.len(), 3);
    assert!(matches!(events[0], ViewEvent::ActionResolved { .. }));
    assert_eq!(events[1], ViewEvent::Died { entity: 2 });
    assert_eq!(
        events[2],
        ViewEvent::EncounterEnded {
            encounter: "0000000000000000000000000N".to_string(),
            round: 2,
        }
    );
}

/// G2 (D-1, Errors): pages that cannot run refuse the open, and are judged
/// before the encounter.
#[test]
fn refused_pages_refuse_the_open() {
    let temp = TempCampaign::new("t168d-refused");
    let triggers = temp
        .path()
        .join("areas")
        .join("start")
        .join("triggers.json");
    fs::write(&triggers, BAD_PAGE).expect("write the bad page");

    let mut core = BridgeCore::new();
    assert_eq!(
        core.open(&temp.text(), "", "", 1),
        BridgeCode::CampaignInvalid
    );
    assert_eq!(core.last_error(), REFUSED);
    assert!(live(&core).is_none());

    // Judged before the encounter: an unknown encounter id changes nothing.
    let mut unknown = BridgeCore::new();
    assert_eq!(
        unknown.open(&temp.text(), "0000000000000000000000000Z", "", 1),
        BridgeCode::CampaignInvalid
    );
    assert_eq!(unknown.last_error(), REFUSED);
    assert!(live(&unknown).is_none());

    // Control: the same page with a death entry opens.
    let entry = r#"{"kind":"area_enter"}"#;
    assert!(BAD_PAGE.contains(entry));
    fs::write(&triggers, BAD_PAGE.replace(entry, GOOD_ENTRY)).expect("write the good page");
    let mut control = BridgeCore::new();
    assert_eq!(control.open(&temp.text(), "", "", 1), BridgeCode::Ok);
    assert!(live(&control).is_some());
}

/// D-4: a campaign without pages binds an interpreter with none and plays as
/// before; the twin open's host is bound and its quests are untouched.
#[test]
fn a_campaign_without_pages_binds_an_empty_interpreter() {
    let (core, _link) = open_pages_core(&fixture_root());
    assert!(host(&core).event_pages_bound());
    assert_eq!(host(&core).quest_state(ulid(Q)), None);
}
