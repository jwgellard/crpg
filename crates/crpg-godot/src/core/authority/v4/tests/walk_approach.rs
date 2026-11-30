//! T166c: the walk-rt options read appends the player's walk-up strikes
//! (`approach_orders`) after its orders (C-1, Reading 12) on
//! `campaigns/demo/adventure`. Every case drives a manual clock and `call`
//! rendezvous, never wall time.

use std::path::PathBuf;
use std::rc::Rc;

use crpg_core::Fx16_16;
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
/// lane-0 receipt, every move receipt and every view's `active()`.
#[derive(Default)]
struct Seen {
    events: Vec<(u64, ViewEvent)>,
    receipts: Vec<ViewReceipt>,
    moves: Vec<ViewMoveReceipt>,
    actives: Vec<i64>,
}

impl Seen {
    fn collect(&mut self, t: u64, views: &[Rc<SessionView>]) {
        for view in views {
            self.events
                .extend(view.events().iter().cloned().map(|event| (t, event)));
            self.receipts.extend_from_slice(view.receipts());
            self.moves.extend_from_slice(view.move_receipts());
            self.actives.push(view.active());
        }
    }

    fn all_active_zero(&self) -> bool {
        self.actives.iter().all(|active| *active == 0)
    }

    fn applied_receipt(&self) -> bool {
        self.receipts
            .iter()
            .any(|receipt| receipt.applied && receipt.code == 0)
    }

    fn move_receipt(&self, actor: i64, outcome: &str, code: Option<i64>) -> bool {
        self.moves.iter().any(|receipt| {
            receipt.actor == actor
                && receipt.outcome == outcome
                && code.is_none_or(|code| receipt.code == code)
        })
    }
}

/// One session on a manual clock; `t` is the time of the last settle.
struct Session {
    core: BridgeCore,
    clock: ManualClock,
    t: u64,
}

impl Session {
    /// "Opened walk-rt": the adventure through `open_v4_walk_rt_with`, then
    /// `settle(0)`.
    fn opened_walk_rt() -> Self {
        Self::opened(|core, clock| core.open_v4_walk_rt_with(&adventure(), "", "", 1, clock))
    }

    fn opened(open: impl FnOnce(&mut BridgeCore, ManualClock) -> BridgeCode) -> Self {
        let mut core = BridgeCore::new();
        let clock = ManualClock::new();
        assert_eq!(open(&mut core, clock.clone()), BridgeCode::Ok);
        let (code, _) = settle(&mut core, &clock, 0);
        assert_eq!(code, BridgeCode::Ok, "settle(0)");
        Self { core, clock, t: 0 }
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

    /// Settles for at least `ms` more milliseconds.
    fn run_for(&mut self, seen: &mut Seen, ms: u64) {
        let until = self.t + ms;
        while self.t < until {
            let views = self.step();
            seen.collect(self.t, &views);
        }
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

/// `(actors, targets)` of a host intent list, in replica ids.
fn columns(intents: Vec<crpg_server::host::LegalIntent>) -> (Vec<i64>, Vec<i64>) {
    intents
        .into_iter()
        .map(|order| {
            let actor = i64::try_from(order.actor.get()).expect("replica id");
            let target = match order.body {
                crpg_net::protocol::IntentBody::DeclareAction { target, .. } => {
                    i64::try_from(target.get()).expect("replica id")
                }
                _ => 0,
            };
            (actor, target)
        })
        .unzip()
}

/// `host.legal_orders(player)`'s `(actors, targets)`, read on the loop thread.
fn host_legal_columns(core: &BridgeCore) -> (Vec<i64>, Vec<i64>) {
    let (player, _) = core.v4_peers().expect("a v4 session");
    call(core, move |l| {
        columns(
            l.hosting()
                .host()
                .legal_orders(player)
                .expect("legal orders"),
        )
    })
}

/// `host.approach_orders(player)`'s `(actors, targets)`, read on the loop
/// thread.
fn host_approach_columns(core: &BridgeCore) -> (Vec<i64>, Vec<i64>) {
    let (player, _) = core.v4_peers().expect("a v4 session");
    call(core, move |l| {
        columns(
            l.hosting()
                .host()
                .approach_orders(player)
                .expect("approach orders"),
        )
    })
}

/// Hero 1's spawn `(3, 0, 5)`, in raw position units.
const HERO_1_SPAWN: [i64; 3] = [196608, 0, 327680];

// ---------------------------------------------------------------------------
// BW1 the far goblin is offered (C-1).
// ---------------------------------------------------------------------------

#[test]
fn the_far_goblin_is_offered() {
    let mut session = Session::opened_walk_rt();
    let mut seen = Seen::default();
    session.run_until(1000, &mut seen, "the walk-up twins", |core, _| {
        !core.view().option_labels().is_empty()
    });
    let view = session.core.view();
    assert_eq!(view.option_actors(), [1, 2]);
    assert_eq!(view.option_targets(), [3, 3]);
    assert_eq!(
        view.option_labels(),
        ["Strike -> Goblin", "Strike -> Goblin"]
    );
    assert_eq!(
        host_legal_columns(&session.core),
        (Vec::<i64>::new(), Vec::<i64>::new())
    );
    assert_eq!(
        host_approach_columns(&session.core),
        (vec![1, 2], vec![3, 3])
    );
}

// ---------------------------------------------------------------------------
// BW2 a click walks hero 1 in and it strikes (C-1).
// ---------------------------------------------------------------------------

#[test]
fn a_click_walks_hero_1_in_and_it_strikes() {
    let mut session = Session::opened_walk_rt();
    let mut seen = Seen::default();
    session.run_until(1000, &mut seen, "the walk-up twins", |core, _| {
        !core.view().option_labels().is_empty()
    });
    let view = session.core.view();
    assert_eq!(
        session.core.submit_option(view.revision(), 0),
        BridgeCode::Ok
    );
    session.run_until(1000, &mut seen, "an applied receipt", |_, seen| {
        seen.applied_receipt()
    });
    session.run_until(20_000, &mut seen, "hero 1's resolved strike", |_, seen| {
        seen.events.iter().any(|(_, event)| {
            matches!(
                event,
                ViewEvent::ActionResolved {
                    actor: 1,
                    target: 3,
                    ..
                }
            )
        })
    });
    let t1 = session.t;
    let view = session.core.view();
    assert!(
        dist(&view, 0, 2) <= 2 * 65536,
        "{} at t = {t1}",
        dist(&view, 0, 2)
    );
    assert_ne!(&view.positions()[0..3], &HERO_1_SPAWN, "t = {t1}");
    assert!(seen.all_active_zero());

    let strikes = |seen: &Seen| {
        seen.events
            .iter()
            .filter(|(_, event)| {
                matches!(
                    event,
                    ViewEvent::ActionResolved {
                        actor: 1,
                        target: 3,
                        ..
                    }
                )
            })
            .count()
    };
    let first = strikes(&seen);
    session.run_until(t1 + 3000, &mut seen, "a second strike", |_, seen| {
        strikes(seen) > first
    });
    assert!(seen.all_active_zero());
}

// ---------------------------------------------------------------------------
// BW3 a floor click ends the approach (C-1, D82c (a)).
// ---------------------------------------------------------------------------

#[test]
fn a_floor_click_ends_the_approach() {
    let mut session = Session::opened_walk_rt();
    let mut seen = Seen::default();
    session.run_until(1000, &mut seen, "the walk-up twins", |core, _| {
        !core.view().option_labels().is_empty()
    });
    let view = session.core.view();
    assert_eq!(
        session.core.submit_option(view.revision(), 0),
        BridgeCode::Ok
    );
    session.run_for(&mut seen, 600);
    assert_eq!(
        session
            .core
            .move_to(1, HERO_1_SPAWN[0], HERO_1_SPAWN[1], HERO_1_SPAWN[2]),
        BridgeCode::Ok
    );
    session.run_until(
        10_000,
        &mut seen,
        "hero 1 is back at its spawn",
        |core, seen| {
            let view = core.view();
            seen.move_receipt(1, "accepted", Some(0))
                && view.positions()[0..3] == HERO_1_SPAWN
                && view.moving()[0] == 0
        },
    );
    let start = session.t;
    while session.t < start + 3000 {
        let views = session.step();
        for view in &views {
            assert_eq!(view.positions()[0..3], HERO_1_SPAWN, "t = {}", session.t);
        }
    }
}

// ---------------------------------------------------------------------------
// BW4 other v4 sessions read no twins (C-2).
// ---------------------------------------------------------------------------
#[test]
fn other_v4_sessions_read_no_twins() {
    let mut session =
        Session::opened(|core, clock| core.open_v4_rt_with(&adventure(), "", "", 1, clock));
    assert!(
        session.core.view().option_labels().is_empty(),
        "{:?}",
        session.core.view().option_labels()
    );
    for _ in 0..20 {
        let views = session.step();
        for view in &views {
            assert!(
                view.option_labels().is_empty(),
                "{:?}",
                view.option_labels()
            );
        }
    }
    assert!(
        session.core.view().option_labels().is_empty(),
        "{:?}",
        session.core.view().option_labels()
    );
}
