//! T196b contract tests: `Host::attach`, `is_attached`, `definition_digest`,
//! `Bootstrap` and `BootstrapError` (tasks/T196.md B1–B7).

#[path = "support/definition.rs"]
mod definition;

use crpg_game::{Digest, GameDefinition, SourcePath};
use crpg_server::host::{Bootstrap, BootstrapError, Host, HostError, HostSettings};
use crpg_sim::{
    EncounterMode, HandlerBinding, HandlerRefusal, HistoryError, HistoryWorld, NavRevision,
    Operation, OperationContext, OperationHandler, RegistryError, StoreSet, TargetRule, World,
};
use definition::{basic, def, mp, sp, u, with, Files, CFG, D, E, N};
use serde_json::{json, Value};

/// Everything "unchanged" covers in T196b (the Notation's list without
/// T196c's `seat_grants`, plus the closed flag).
#[derive(Debug, PartialEq, Eq)]
struct HostState {
    authority: [u8; 32],
    settings: HostSettings,
    nav: Option<NavRevision>,
    pages_bound: bool,
    attached: bool,
    digest: Option<Digest>,
    closed: bool,
}

fn state(host: &Host) -> HostState {
    HostState {
        authority: host.authority_hash(),
        settings: host.settings(),
        nav: host.nav_revision(),
        pages_bound: host.event_pages_bound(),
        attached: host.is_attached(),
        digest: host.definition_digest(),
        closed: host.is_closed(),
    }
}

/// Attaches `bootstrap`, expects `attach` to refuse, and proves the host is
/// unchanged.
fn refused_unchanged(
    host: &mut Host,
    definition: &GameDefinition,
    now_ms: u64,
    bootstrap: Bootstrap,
) -> BootstrapError {
    let before = state(host);
    let error = host
        .attach(definition, now_ms, bootstrap)
        .expect_err("attach refuses");
    assert_eq!(state(host), before, "a refused attach changes nothing");
    error
}

fn basic_definition() -> GameDefinition {
    def(&basic())
}

/// `BASIC` plus `actions/mygame.json` declaring `mygame.open` with no
/// handler.
fn open_declaration_files() -> Files {
    let mut files = basic();
    let document = json!({
        "schema": "crpg.actions/1",
        "namespace": "mygame",
        "actions": [],
        "checks": [],
        "operations": [
            {
                "action_id": "mygame.open",
                "target": "required",
                "parameters": []
            }
        ],
        "triggers": []
    });
    with(&mut files, "actions/mygame.json", document);
    files
}

/// `BASIC` with `D`'s bounds inverted (`min[0] > max[0]`).
fn inverted_bounds_definition() -> GameDefinition {
    let mut files = basic();
    let key: SourcePath = "areas/start/area.json".parse().expect("source path");
    let mut area: Value = serde_json::from_slice(&files[&key]).expect("area document is JSON");
    area["bounds"]["min"][0] = json!(65536);
    area["bounds"]["max"][0] = json!(0);
    with(&mut files, "areas/start/area.json", area);
    def(&files)
}

fn invalid_timer() -> Bootstrap {
    Bootstrap {
        settings: HostSettings {
            turn_timer_ms: Some(0),
            ..HostSettings::single_player()
        },
        handlers: Vec::new(),
    }
}

/// B1 (B-2, B-4): `attach` binds pages, nav, settings and digest.
#[test]
fn attach_binds_pages_nav_settings_and_digest() {
    let definition = basic_definition();
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert!(!host.is_attached());
    assert_eq!(host.definition_digest(), None);
    assert!(!host.event_pages_bound());
    assert_eq!(host.nav_revision(), None);

    assert_eq!(host.attach(&definition, 10, sp()), Ok(()));
    assert!(host.is_attached());
    assert!(host.event_pages_bound());

    let bounds = &definition.area_bounds()[&D];
    let mut twin = Host::new(7, CFG, 0).expect("new");
    twin.bind_area_bounds(bounds.min, bounds.max)
        .expect("the twin bakes the same bounds");
    assert!(twin.nav_revision().is_some());
    assert_eq!(host.nav_revision(), twin.nav_revision());

    assert_eq!(host.settings(), HostSettings::single_player());
    assert_eq!(host.definition_digest(), Some(definition.identity().digest));

    let mut multiplayer = Host::new(7, CFG, 0).expect("new");
    assert_eq!(multiplayer.attach(&definition, 10, mp()), Ok(()));
    assert_eq!(multiplayer.settings(), HostSettings::multiplayer());
    assert_eq!(
        multiplayer.definition_digest(),
        Some(definition.identity().digest)
    );
}

/// B2 (B-2): the hosting's own overrides survive `attach`, and `attach`
/// records `now_ms` as the host's last accepted time.
#[test]
fn attach_keeps_hosting_overrides() {
    let definition = basic_definition();
    let settings = HostSettings {
        fight_mode: EncounterMode::RealTime,
        ..HostSettings::single_player()
    };
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert_eq!(
        host.attach(
            &definition,
            10,
            Bootstrap {
                settings,
                handlers: Vec::new(),
            },
        ),
        Ok(())
    );
    assert_eq!(host.settings(), settings);
    assert_eq!(host.pause(9), Err(HostError::TimeRegression));
}

/// B3 (B-1.2, B-3): a second `attach` is `AlreadyAttached` and changes
/// nothing; `AlreadyAttached` beats time regression and invalid settings on
/// an attached host, and `Closed` beats it on a closed attached host.
#[test]
fn attach_refuses_a_second_time() {
    let definition = basic_definition();
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert_eq!(host.attach(&definition, 10, sp()), Ok(()));
    let before = state(&host);
    assert_eq!(
        host.attach(&definition, 10, mp()),
        Err(BootstrapError::AlreadyAttached)
    );
    assert_eq!(state(&host), before);

    // `AlreadyAttached` precedes the time check.
    assert_eq!(
        refused_unchanged(&mut host, &definition, 5, sp()),
        BootstrapError::AlreadyAttached
    );

    // `AlreadyAttached` precedes the zero-timer check.
    assert_eq!(
        refused_unchanged(&mut host, &definition, 10, invalid_timer()),
        BootstrapError::AlreadyAttached
    );

    // `Closed` precedes `AlreadyAttached`.
    let mut closed = Host::new(7, CFG, 0).expect("new");
    assert_eq!(closed.attach(&definition, 10, sp()), Ok(()));
    assert!(closed.shutdown().is_empty());
    assert_eq!(
        refused_unchanged(&mut closed, &definition, 10, sp()),
        BootstrapError::Host(HostError::Closed)
    );
}

/// B4 (B-1, B-3): each refusal alone and each adjacent pair, the earlier
/// step winning, with the host unchanged every time.
#[test]
fn attach_refusals_in_order_change_nothing() {
    let basic_def = basic_definition();
    let open_def = def(&open_declaration_files());
    let inverted_def = inverted_bounds_definition();
    let signature_without_handler = || {
        BootstrapError::Registry(RegistryError::SignatureWithoutHandler {
            id: "mygame.open".to_owned(),
        })
    };

    // Row 1: closed.
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert!(host.shutdown().is_empty());
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 10, sp()),
        BootstrapError::Host(HostError::Closed)
    );

    // Row 2: time regression.
    let mut host = Host::new(7, CFG, 0).expect("new");
    host.pause(9).expect("pauses at 9");
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 5, sp()),
        BootstrapError::Host(HostError::TimeRegression)
    );

    // Row 3: invalid settings.
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 10, invalid_timer()),
        BootstrapError::Host(HostError::InvalidSettings)
    );

    // Row 4: registry refuses the declaration with no handler.
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert_eq!(
        refused_unchanged(&mut host, &open_def, 10, sp()),
        signature_without_handler()
    );

    // Row 5: the host's area has no authored bounds.
    let mut host = Host::from_history(HistoryWorld::new_in_area(7, u(99)), CFG, 0).expect("wraps");
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 10, sp()),
        BootstrapError::MissingBounds { area: u(99) }
    );

    // Row 6: the bounds do not bake.
    let mut host = Host::new(7, CFG, 0).expect("new");
    let error = refused_unchanged(&mut host, &inverted_def, 10, sp());
    assert!(
        matches!(error, BootstrapError::Host(HostError::NavBake(_))),
        "expected NavBake, got {error:?}"
    );

    // Pair (1, 2): closed beats time regression.
    let mut host = Host::new(7, CFG, 0).expect("new");
    host.pause(9).expect("pauses at 9");
    assert!(host.shutdown().is_empty());
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 5, sp()),
        BootstrapError::Host(HostError::Closed)
    );

    // Pair (2, 3): time regression beats invalid settings.
    let mut host = Host::new(7, CFG, 0).expect("new");
    host.pause(9).expect("pauses at 9");
    assert_eq!(
        refused_unchanged(&mut host, &basic_def, 5, invalid_timer()),
        BootstrapError::Host(HostError::TimeRegression)
    );

    // Pair (3, 4): invalid settings beats the registry.
    let mut host = Host::new(7, CFG, 0).expect("new");
    assert_eq!(
        refused_unchanged(&mut host, &open_def, 10, invalid_timer()),
        BootstrapError::Host(HostError::InvalidSettings)
    );

    // Pair (4, 5): the registry beats missing bounds.
    let mut host = Host::from_history(HistoryWorld::new_in_area(7, u(99)), CFG, 0).expect("wraps");
    assert_eq!(
        refused_unchanged(&mut host, &open_def, 10, sp()),
        signature_without_handler()
    );

    // Pair (5, 6): missing bounds beats the failed bake.
    let mut host = Host::from_history(HistoryWorld::new_in_area(7, u(99)), CFG, 0).expect("wraps");
    assert_eq!(
        refused_unchanged(&mut host, &inverted_def, 10, sp()),
        BootstrapError::MissingBounds { area: u(99) }
    );
}

fn refuse_precondition(_world: &World, _operation: &Operation) -> Result<(), HandlerRefusal> {
    Err(HandlerRefusal::Rule("mygame.refused"))
}

fn never_run(
    _context: &mut OperationContext<'_>,
    _operation: &Operation,
) -> Result<(), HandlerRefusal> {
    Ok(())
}

/// B5 (B-1.6, B-2): a declared operation with its handler attaches.
#[test]
fn a_declared_operation_with_its_handler_attaches() {
    let definition = def(&open_declaration_files());
    let mut host = Host::new(7, CFG, 0).expect("new");
    let bootstrap = Bootstrap {
        settings: HostSettings::single_player(),
        handlers: vec![HandlerBinding {
            id: "mygame.open".to_owned(),
            handler: OperationHandler {
                target: TargetRule::Required,
                changes: StoreSet::EMPTY,
                precondition: refuse_precondition,
                run: never_run,
            },
        }],
    };
    assert_eq!(host.attach(&definition, 10, bootstrap), Ok(()));
    assert!(host.is_attached());
    assert!(host.event_pages_bound());
    assert_eq!(host.definition_digest(), Some(definition.identity().digest));
}

/// B7 (Errors): every `BootstrapError` variant's `Display` text and its lack
/// of a source.
#[test]
fn bootstrap_error_display() {
    let saved = Digest::from_bytes([1; 32]);
    let definition = Digest::from_bytes([2; 32]);
    let cases = vec![
        (
            BootstrapError::Host(HostError::Closed),
            "Closed at host/admission",
        ),
        (
            BootstrapError::Host(HostError::TimeRegression),
            "TimeRegression at host/admission",
        ),
        (
            BootstrapError::AlreadyAttached,
            "AlreadyAttached at host/bootstrap",
        ),
        (
            BootstrapError::DigestMismatch { saved, definition },
            "DigestMismatch at host/bootstrap",
        ),
        (
            BootstrapError::Registry(RegistryError::SignatureWithoutHandler {
                id: "mygame.open".to_owned(),
            }),
            "SignatureWithoutHandler at operation_registry",
        ),
        (
            BootstrapError::Registry(RegistryError::TooManyOperations),
            "TooManyOperations at operation_registry",
        ),
        (BootstrapError::Pages(Vec::new()), "Pages at host/bootstrap"),
        (
            BootstrapError::MissingBounds { area: D },
            "MissingBounds at host/bootstrap",
        ),
        (
            BootstrapError::Opening {
                encounter: N,
                error: HistoryError::EventLimit,
            },
            "Opening at host/bootstrap",
        ),
        (
            BootstrapError::RecordRuleset { placement: E },
            "RecordRuleset at host/bootstrap",
        ),
        (
            BootstrapError::Record {
                placement: E,
                error: HistoryError::EventLimit,
            },
            "Record at host/bootstrap",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
        assert!(std::error::Error::source(&error).is_none());
    }
}
