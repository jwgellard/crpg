//! T166f: the walk session's options read appends the player's walk-up
//! strikes (`approach_intents`) after `read_options`' reply (F-1 to F-4,
//! Reading 12) on `campaigns/demo/adventure`. Every case drives a manual clock
//! and `call` rendezvous, never wall time.

use std::path::PathBuf;
use std::rc::Rc;

use crpg_core::Fx16_16;
use crpg_net::protocol::IntentBody;
use crpg_sim::seg_len;

use super::rt_tests::{call, settle, ManualClock};
use crate::core::client::{SessionView, ViewEvent, ViewMoveReceipt, ViewReceipt};
use crate::core::{BridgeCode, BridgeCore};

/// `<CARGO_MANIFEST_DIR>/../../campaigns/demo/adventure` as text.
fn adventure() -> String {
    adventure_root()
        .to_str()
        .expect("adventure path")
        .to_string()
}

fn adventure_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("campaigns")
        .join("demo")
        .join("adventure")
}

/// What a run has collected: every event with the time of its settle, every
/// lane-0 receipt and every move receipt.
#[derive(Default)]
struct Seen {
    events: Vec<(u64, ViewEvent)>,
    receipts: Vec<ViewReceipt>,
    moves: Vec<ViewMoveReceipt>,
}

impl Seen {
    fn collect(&mut self, t: u64, views: &[Rc<SessionView>]) {
        for view in views {
            self.events
                .extend(view.events().iter().cloned().map(|event| (t, event)));
            self.receipts.extend_from_slice(view.receipts());
            self.moves.extend_from_slice(view.move_receipts());
        }
    }

    fn applied_receipt(&self) -> bool {
        self.receipts
            .iter()
            .any(|receipt| receipt.applied && receipt.code == 0)
    }

    fn moved(&self, who: i64) -> Vec<(u64, Vec<i64>)> {
        self.events
            .iter()
            .filter_map(|(t, event)| match event {
                ViewEvent::Moved { entity, points } if *entity == who => Some((*t, points.clone())),
                _ => None,
            })
            .collect()
    }
}

/// One session on a manual clock; `t` is the time of the last settle.
struct Session {
    core: BridgeCore,
    clock: ManualClock,
    t: u64,
}

impl Session {
    /// "Opened walk": the adventure through `open_v4_walk_with`, then `settle(0)`.
    fn opened_walk() -> Self {
        Self::opened(|core, clock| core.open_v4_walk_with(&adventure(), "", "", 1, clock))
    }

    fn opened(open: impl FnOnce(&mut BridgeCore, ManualClock) -> BridgeCode) -> Self {
        let mut core = BridgeCore::new();
        let clock = ManualClock::new();
        assert_eq!(open(&mut core, clock.clone()), BridgeCode::Ok);
        let (code, _) = settle(&mut core, &clock, 0);
        assert_eq!(code, BridgeCode::Ok, "settle(0)");
        Self { core, clock, t: 0 }
    }

    /// "Start the fight": opened walk, `request_mode(0)`, run until
    /// `active() == 3`, at most to 1000.
    fn started_fight() -> (Self, Seen) {
        let mut session = Self::opened_walk();
        assert_eq!(session.core.request_mode(0), BridgeCode::Ok);
        let mut seen = Seen::default();
        session.run_until(1000, &mut seen, "active() == 3", |core, _| {
            core.view().active() == 3
        });
        (session, seen)
    }

    /// One settle at `t + 50`, asserted clean; the views it produced.
    fn step(&mut self) -> Vec<Rc<SessionView>> {
        self.t += 50;
        let (code, views) = settle(&mut self.core, &self.clock, self.t);
        assert_eq!(code, BridgeCode::Ok, "settle({})", self.t);
        views
    }

    /// "Run until P, at most to L".
    fn run_until(
        &mut self,
        limit: u64,
        seen: &mut Seen,
        what: &str,
        predicate: impl Fn(&BridgeCore, &Seen) -> bool,
    ) {
        loop {
            let views = self.step();
            seen.collect(self.t, &views);
            if predicate(&self.core, seen) {
                return;
            }
            assert!(self.t < limit, "never reached: {what} (t = {})", self.t);
        }
    }

    /// Submits, at the view's revision, the option whose target is `target`.
    fn submit_target(&mut self, target: i64) {
        let view = self.core.view();
        let index = view
            .option_targets()
            .iter()
            .position(|entry| *entry == target)
            .unwrap_or_else(|| panic!("no option targets {target}: {:?}", view.option_labels()));
        assert_eq!(
            self.core
                .submit_option(view.revision(), i64::try_from(index).expect("index")),
            BridgeCode::Ok
        );
    }
}

/// `seg_len` of rows `i` and `j` of the view's positions.
fn dist(view: &SessionView, i: usize, j: usize) -> u64 {
    let at = |row: usize| {
        let p = &view.positions()[3 * row..3 * row + 3];
        [
            Fx16_16::from_raw(i32::try_from(p[0]).expect("x")),
            Fx16_16::from_raw(i32::try_from(p[1]).expect("y")),
            Fx16_16::from_raw(i32::try_from(p[2]).expect("z")),
        ]
    };
    seg_len(at(i), at(j))
}

/// `seg_len` from row `row`'s view position to a raw path point.
fn dist_to(view: &SessionView, row: usize, point: &[i64]) -> u64 {
    let at = |p: &[i64]| {
        [
            Fx16_16::from_raw(i32::try_from(p[0]).expect("x")),
            Fx16_16::from_raw(i32::try_from(p[1]).expect("y")),
            Fx16_16::from_raw(i32::try_from(p[2]).expect("z")),
        ]
    };
    seg_len(at(&view.positions()[3 * row..3 * row + 3]), at(point))
}

fn is_turn_started(event: &ViewEvent, who: i64) -> bool {
    matches!(event, ViewEvent::TurnStarted { actor, .. } if *actor == who)
}

/// Runs to hero 1's turn with the walk-up strike offered.
fn hero_one_with_twins(session: &mut Session, seen: &mut Seen, limit: u64) {
    session.run_until(
        limit,
        seen,
        "hero 1's turn with the walk-up strike",
        |core, seen| {
            seen.events
                .iter()
                .any(|(_, event)| is_turn_started(event, 1))
                && !core.view().option_labels().is_empty()
        },
    );
}

// ---------------------------------------------------------------------------
// WT1 the hero's turn offers the walk-up strike (F-1, F-2, F-4).
// ---------------------------------------------------------------------------

#[test]
fn the_heroes_turn_offers_the_walk_up_strike() {
    let (mut session, mut seen) = Session::started_fight();
    hero_one_with_twins(&mut session, &mut seen, 3000);
    let view = session.core.view();
    assert_eq!(view.option_labels(), ["End turn", "Strike -> Goblin"]);
    assert_eq!(view.option_targets(), [0, 3]);
    assert_eq!(view.option_actors(), [1, 1]);

    // The host's own list: one entry, actor n(1) and target n(3).
    let (player, _) = session.core.v4_peers().expect("a v4 session");
    let intents = call(&session.core, move |l| {
        l.hosting()
            .host()
            .approach_intents(player)
            .expect("approach intents")
    });
    assert_eq!(intents.len(), 1, "{intents:?}");
    assert_eq!(intents[0].actor.get(), 1);
    assert!(
        matches!(
            intents[0].body,
            IntentBody::DeclareAction { target, .. } if target.get() == 3
        ),
        "{:?}",
        intents[0].body
    );
}

// ---------------------------------------------------------------------------
// WT2 one click walks and strikes (F-2, F-3, F-4).
// ---------------------------------------------------------------------------

#[test]
fn one_click_walks_and_strikes() {
    let (mut session, mut seen) = Session::started_fight();
    hero_one_with_twins(&mut session, &mut seen, 3000);
    // Index 1 is the walk-up strike (WT1's order), the target-3 option.
    assert_eq!(session.core.view().option_targets(), [0, 3]);
    session.submit_target(3);

    session.run_until(5000, &mut seen, "the walk, then the strike", |_, seen| {
        let moved = seen
            .events
            .iter()
            .position(|(_, event)| matches!(event, ViewEvent::Moved { entity: 1, .. }));
        let resolved = seen.events.iter().position(|(_, event)| {
            matches!(
                event,
                ViewEvent::ActionResolved {
                    actor: 1,
                    target: 3,
                    ..
                }
            )
        });
        seen.applied_receipt() && matches!((moved, resolved), (Some(m), Some(r)) if r > m)
    });

    let moved = seen.moved(1);
    assert_eq!(moved.len(), 1, "{moved:?}");
    let points = &moved[0].1;
    let view = session.core.view();
    let end = &points[points.len() - 3..];
    assert!(
        dist_to(&view, 2, end) <= 98304,
        "the walk ends {} from the goblin: {end:?}",
        dist_to(&view, 2, end)
    );
    assert_eq!(view.movement()[0], 4);
    // The strike follows the walk: hero 1 stands in reach of the goblin.
    assert!(dist(&view, 0, 2) <= 98304, "{}", dist(&view, 0, 2));
}

// ---------------------------------------------------------------------------
// WT3 walk-rt sessions offer turn twins too (F-1, F-4).
// ---------------------------------------------------------------------------

#[test]
fn walk_rt_sessions_offer_turn_twins_too() {
    let mut session =
        Session::opened(|core, clock| core.open_v4_walk_rt_with(&adventure(), "", "", 1, clock));
    assert_eq!(session.core.request_mode(0), BridgeCode::Ok);
    let mut seen = Seen::default();
    hero_one_with_twins(&mut session, &mut seen, 5000);
    assert_eq!(
        session.core.view().option_labels(),
        ["End turn", "Strike -> Goblin"]
    );
}

// ---------------------------------------------------------------------------
// WT4 other sessions read no twins (F-5).
// ---------------------------------------------------------------------------

#[test]
fn other_sessions_read_no_twins() {
    let mut session =
        Session::opened(|core, clock| core.open_v4_with(&adventure(), "", "", 1, clock));
    let mut seen = Seen::default();
    session.run_until(10_000, &mut seen, "hero 1's turn", |core, _| {
        core.view().active() == 1 && !core.view().option_labels().is_empty()
    });
    assert_eq!(session.core.view().option_labels(), ["End turn"]);
}
