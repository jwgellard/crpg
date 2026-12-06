//! T168d G3: a v4 AI session runs the pages too (D-2). The expected values
//! are the contract's; `basic` is the control.

use std::path::{Path, PathBuf};
use std::str::FromStr;

use crpg_core::Ulid;

use super::rt_tests::{basic_root, call, settle, ManualClock};
use crate::core::{BridgeCode, BridgeCore};

/// `Q2`, the `any` quest, and `S2` its only state.
const Q2: &str = "0000000000000000000000Q100";
const S2: &str = "0000000000000000000000Q101";

fn pages_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("combat_pages")
}

fn text(path: &Path) -> String {
    path.to_str().expect("a UTF-8 path").to_string()
}

/// Whether pages are bound and what `Q2` reads, on the loop thread.
fn bound_and_q2(core: &BridgeCore) -> (bool, Option<Ulid>) {
    call(core, |l| {
        let host = l.hosting().host();
        (
            host.event_pages_bound(),
            host.quest_state(Ulid::from_str(Q2).expect("a valid id")),
        )
    })
}

/// The loop of the ai tests' `play`: `settle(600 k)` for `k = 0 ..= 400`,
/// option 0 whenever a new revision has options.
fn play(core: &mut BridgeCore, clock: &ManualClock) {
    let mut chosen = -1i64;
    for k in 0..=400u64 {
        let (code, _views) = settle(core, clock, 600 * k);
        assert_eq!(code, BridgeCode::Ok);
        let view = core.view();
        if view.revision() != chosen && !view.option_labels().is_empty() {
            assert_eq!(core.submit_option(view.revision(), 0), BridgeCode::Ok);
            chosen = view.revision();
        }
    }
}

/// G3 (D-2): the v4 host is bound, and the any-death page runs.
#[test]
fn a_v4_ai_session_runs_pages() {
    let s2 = Ulid::from_str(S2).expect("a valid id");

    let mut core = BridgeCore::new();
    let clock = ManualClock::new();
    assert_eq!(
        core.open_v4_ai_with(&text(&pages_root()), "", "", 1, clock.clone()),
        BridgeCode::Ok
    );
    assert_eq!(bound_and_q2(&core), (true, None));
    play(&mut core, &clock);
    assert!(core.view().ended());
    assert_eq!(bound_and_q2(&core), (true, Some(s2)));

    // Control: the same fight on `combat_basic` ends with the quest unread.
    let mut control = BridgeCore::new();
    let control_clock = ManualClock::new();
    assert_eq!(
        control.open_v4_ai_with(&text(&basic_root()), "", "", 1, control_clock.clone()),
        BridgeCode::Ok
    );
    assert_eq!(bound_and_q2(&control), (true, None));
    play(&mut control, &control_clock);
    assert!(control.view().ended());
    assert_eq!(bound_and_q2(&control), (true, None));
}
