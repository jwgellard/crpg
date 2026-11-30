//! T165b: `open_v4_walk_rt`, the any-mode AI hook, the merged orders read and
//! the `option_actors` column (K-1..K-5) on `campaigns/demo/adventure`. Every
//! case drives a manual clock and `call` rendezvous, never wall time.

use std::path::PathBuf;
use std::rc::Rc;

use crpg_core::Fx16_16;
use crpg_net::protocol_v3::PauseRights;
use crpg_sim::{seg_len, EncounterMode};

use super::rt_tests::{basic_root, call, settle, walk_root, ManualClock};
use super::AI_STEP_DELAY_MS;
use crate::core::client::{SessionView, ViewEvent, ViewMoveReceipt, ViewReceipt};
use crate::core::{BridgeCode, BridgeCore};

/// The AI's per-step delay.
const D: u64 = AI_STEP_DELAY_MS;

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

/// The `combat_basic` root as text.
fn basic() -> String {
    basic_root().to_str().expect("fixture path").to_string()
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

    /// "Opened walk": the adventure through `open_v4_walk_with`, then
    /// `settle(0)`.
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

    /// `host.executions()`, read on the loop thread.
    fn executions(&self) -> u64 {
        call(&self.core, |l| l.hosting().host().executions())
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

/// `host.engaged()`, read on the loop thread.
fn engaged(core: &BridgeCore) -> bool {
    call(core, |l| l.hosting().host().engaged())
}

/// The host's `fight_mode`, read on the loop thread.
fn fight_mode(core: &BridgeCore) -> EncounterMode {
    call(core, |l| l.hosting().host().settings().fight_mode)
}

/// The host world's time mode. `Host` exposes no mode getter, so this reads
/// the checkpoint text, whose world writes `"mode"` only when real time.
fn host_world_is_real_time(core: &BridgeCore) -> bool {
    let text = call(core, |l| {
        let bytes = l
            .hosting()
            .host()
            .save_checkpoint()
            .expect("a quiescent host saves");
        String::from_utf8(bytes).expect("the checkpoint is UTF-8 JSON")
    });
    text.contains("\"mode\":\"real_time\"")
}

/// The adventure campaign as the bridge loads it.
fn loaded_adventure() -> crpg_data::LoadedCampaign {
    let files = crate::core::authority::collect_campaign(
        &crate::core::authority::RealFs,
        &adventure_root(),
    )
    .expect("collect the adventure campaign");
    let engine = env!("CARGO_PKG_VERSION").parse().expect("engine version");
    crpg_data::load_campaign(&files, &engine).expect("load the adventure campaign")
}

// ---------------------------------------------------------------------------
// WR1 the walk-rt open (K-1).
// ---------------------------------------------------------------------------

#[test]
fn walk_rt_open() {
    let session = Session::opened_walk_rt();
    let view = session.core.view();
    assert_eq!(session.core.controlled(), vec![1, 2]);
    assert_eq!(view.active(), 0);
    assert_eq!(view.names(), &["Hero", "Hero", "Goblin"]);
    assert_eq!(view.movement(), &[6, 6, -1]);
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    assert_eq!(fight_mode(&session.core), EncounterMode::RealTime);
    assert!(!engaged(&session.core));

    // Control: the walk open leaves the host's default fight mode alone.
    let walk = Session::opened_walk();
    assert_eq!(fight_mode(&walk.core), EncounterMode::TurnBased);
}

// ---------------------------------------------------------------------------
// WR1b the walk-rt open's pause rights (K-1).
// ---------------------------------------------------------------------------

#[test]
fn wr1b_walk_rt_open_keeps_the_walk_pause_rights() {
    let session = Session::opened_walk_rt();
    let (player, _) = session.core.v4_peers().expect("a v4 session");
    assert_eq!(
        call(&session.core, move |l| l
            .hosting()
            .host()
            .pause_rights(player)),
        Ok(PauseRights {
            pause: true,
            unpause: true
        })
    );
}

// ---------------------------------------------------------------------------
// WR1c the public walk-rt open (K-1).
// ---------------------------------------------------------------------------

#[test]
fn wr1c_public_walk_rt_open_keeps_real_time() {
    // The public wrapper opens through `open_v4_walk_rt_with`, so the host
    // fights in real time. The public walk open leaves it turn-based.
    let mut core = BridgeCore::new();
    assert_eq!(
        core.open_v4_walk_rt(&adventure(), "", "", 1),
        BridgeCode::Ok
    );
    assert_eq!(fight_mode(&core), EncounterMode::RealTime);
    core.close();

    let mut walk = BridgeCore::new();
    assert_eq!(walk.open_v4_walk(&adventure(), "", "", 1), BridgeCode::Ok);
    assert_eq!(fight_mode(&walk), EncounterMode::TurnBased);
    walk.close();
}

// ---------------------------------------------------------------------------
// WR2 the walk-rt open's precedence (K-1).
// ---------------------------------------------------------------------------

#[test]
fn walk_rt_open_precedence() {
    let clock = ManualClock::new();
    let mut core = BridgeCore::new();
    assert_eq!(
        core.open_v4_walk_rt_with(&adventure(), "", "", -1, clock.clone()),
        BridgeCode::BadArgument
    );
    assert_eq!(core.last_error(), "BAD_ARGUMENT: bad argument");
    assert!(core.runner().is_none());
    assert_eq!(
        core.open_v4_walk_rt_with(&adventure(), "nope", "", 1, clock.clone()),
        BridgeCode::BadArgument
    );
    assert!(core.runner().is_none());
    assert_eq!(
        core.open_v4_walk_rt_with(&adventure(), "", "Nobody", 1, clock.clone()),
        BridgeCode::UnknownSide
    );
    assert!(core.runner().is_none());

    let rt_code = core.open_v4_walk_rt_with(&basic(), "", "", 1, clock.clone());
    assert_eq!(rt_code, BridgeCode::StartFailed);
    let rt_error = core.last_error().to_string();
    assert!(core.runner().is_none());
    let mut second = BridgeCore::new();
    assert_eq!(
        second.open_v4_walk_with(&basic(), "", "", 1, clock.clone()),
        rt_code
    );
    assert_eq!(second.last_error(), rt_error);
    assert!(second.runner().is_none());

    let mut session = Session::opened_walk_rt();
    assert_eq!(
        session
            .core
            .open_v4_walk_rt_with(&adventure(), "", "", 1, session.clock.clone()),
        BridgeCode::AlreadyOpen
    );
    assert_eq!(
        session.core.last_error(),
        "ALREADY_OPEN: session already open"
    );
    assert_eq!(
        session
            .core
            .open_v4_walk_with(&adventure(), "", "", 1, session.clock.clone()),
        BridgeCode::AlreadyOpen
    );
    let (code, _) = settle(&mut session.core, &session.clock, 50);
    assert_eq!(code, BridgeCode::Ok);
    session.core.close();
    assert_eq!(
        session
            .core
            .open_v4_walk_rt_with(&adventure(), "", "", 1, session.clock.clone()),
        BridgeCode::Ok
    );
}

// ---------------------------------------------------------------------------
// WR3 the goblin waits until a hero comes near (S-3, D81d (a)).
// ---------------------------------------------------------------------------

#[test]
fn the_goblin_waits_until_a_hero_comes_near() {
    let mut session = Session::opened_walk_rt();
    let mut seen = Seen::default();
    while session.t < 3000 {
        let views = session.step();
        seen.collect(session.t, &views);
        let view = session.core.view();
        assert_eq!(view.active(), 0, "t = {}", session.t);
        assert_eq!(
            &view.positions()[6..9],
            &[786432, 0, 393216],
            "t = {}",
            session.t
        );
        assert!(!engaged(&session.core), "t = {}", session.t);
    }
    assert!(seen.all_active_zero());
    assert!(
        !seen.events.iter().any(|(_, event)| matches!(
            event,
            ViewEvent::ActionResolved { .. }
                | ViewEvent::Moved { .. }
                | ViewEvent::TurnStarted { .. }
        )),
        "{:?}",
        seen.events
    );
    assert_eq!(session.executions(), 0);

    assert_eq!(session.core.move_to(1, 196608, 0, 196608), BridgeCode::Ok);
    let mut walked = Seen::default();
    session.run_until(6000, &mut walked, "the hero arrives", |core, _| {
        let view = core.view();
        view.positions()[0..3] == [196608, 0, 196608] && view.moving()[0] == 0
    });
    assert!(walked.move_receipt(1, "accepted", Some(0)));
    let view = session.core.view();
    assert_eq!(view.active(), 0);
    assert_eq!(&view.positions()[6..9], &[786432, 0, 393216]);
    assert!(!engaged(&session.core));
}

// ---------------------------------------------------------------------------
// WR4 the goblin fights in real time (K-1, K-2, D81d (a), D81e (a)).
// ---------------------------------------------------------------------------

#[test]
fn the_goblin_fights_in_real_time() {
    let mut session = Session::opened_walk_rt();
    assert_eq!(session.core.move_to(1, 589824, 0, 393216), BridgeCode::Ok);
    let mut seen = Seen::default();
    session.run_until(10_000, &mut seen, "the fight starts", |core, _| {
        engaged(core)
    });
    let t_e = session.t;
    session.run_until(10_000, &mut seen, "the goblin moves", |core, _| {
        core.view().positions()[6..9] != [786432, 0, 393216]
    });
    let t_m = session.t;
    assert!(t_m >= t_e + D, "t_e = {t_e}, t_m = {t_m}");

    session.run_until(30_000, &mut seen, "the goblin strikes", |_, seen| {
        seen.events
            .iter()
            .any(|(_, event)| matches!(event, ViewEvent::ActionResolved { actor: 3, .. }))
    });
    assert!(seen.all_active_zero());
    assert!(
        !seen
            .events
            .iter()
            .any(|(_, event)| matches!(event, ViewEvent::TurnStarted { .. })),
        "{:?}",
        seen.events
    );
    assert!(host_world_is_real_time(&session.core));

    // Control: the same walk on the walk open becomes a turn-based fight.
    let mut control = Session::opened_walk();
    assert_eq!(control.core.move_to(1, 589824, 0, 393216), BridgeCode::Ok);
    let mut walk = Seen::default();
    control.run_until(10_000, &mut walk, "active() == 3", |core, _| {
        core.view().active() == 3
    });
    let view = control.core.view();
    assert!(dist(&view, 0, 2) <= 4 * 65536, "{}", dist(&view, 0, 2));
}

// ---------------------------------------------------------------------------
// WR5 a hero strikes and the party wins in real time (K-3, K-4, D81e (a)).
// ---------------------------------------------------------------------------

#[test]
fn a_hero_strikes_and_the_party_wins_in_real_time() {
    let mut session = Session::opened_walk_rt();
    assert_eq!(session.core.move_to(1, 589824, 0, 393216), BridgeCode::Ok);
    let mut seen = Seen::default();
    session.run_until(30_000, &mut seen, "hero 1's strike", |core, _| {
        let view = core.view();
        dist(&view, 0, 2) <= 98304
            && view
                .option_actors()
                .iter()
                .zip(view.option_targets())
                .any(|(actor, target)| *actor == 1 && *target == 3)
    });
    let view = session.core.view();
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    assert_eq!(view.option_targets().len(), view.option_labels().len());
    let hero_2 = view
        .option_actors()
        .iter()
        .zip(view.option_targets())
        .enumerate()
        .filter(|(_, (actor, target))| **actor == 2 && **target == 3)
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    assert_eq!(
        hero_2.len(),
        1,
        "{:?} / {:?}",
        view.option_actors(),
        view.option_targets()
    );
    let index_2 = hero_2[0];
    assert!(
        view.option_actors()
            .iter()
            .enumerate()
            .all(|(index, actor)| *actor != 1 || index_2 > index),
        "hero 2 at {index_2}: {:?} / {:?}",
        view.option_actors(),
        view.option_targets()
    );
    let index = view
        .option_actors()
        .iter()
        .zip(view.option_targets())
        .position(|(actor, target)| *actor == 1 && *target == 3)
        .expect("the option above");
    assert_eq!(
        session
            .core
            .submit_option(view.revision(), i64::try_from(index).expect("index")),
        BridgeCode::Ok
    );
    let mut applied = Seen::default();
    let limit = session.t + 10_000;
    session.run_until(
        limit,
        &mut applied,
        "hero 1's resolved strike",
        |_, seen| {
            seen.applied_receipt()
                && seen.events.iter().any(|(_, event)| {
                    matches!(
                        event,
                        ViewEvent::ActionResolved {
                            actor: 1,
                            target: 3,
                            ..
                        }
                    )
                })
        },
    );

    let mut played = Seen::default();
    session.run_until(120_000, &mut played, "the fight ends", |core, _| {
        core.view().ended()
    });
    let view = session.core.view();
    assert_eq!(view.dead(), &[0, 0, 1]);
    assert!(seen.all_active_zero());
    assert!(applied.all_active_zero());
    assert!(played.all_active_zero());
    let limit = session.t + 1_000;
    session.run_until(limit, &mut played, "the options clear", |core, _| {
        core.view().option_labels().is_empty()
    });
    assert!(session.core.view().option_actors().is_empty());

    // The survivor walks on.
    let (hx, hz) = (view.positions()[0], view.positions()[2]);
    assert_eq!(session.core.move_to(1, hx + 65536, 0, hz), BridgeCode::Ok);
    let start = session.t;
    let mut walked = Seen::default();
    session.run_until(start + 3000, &mut walked, "hero 1 walks", |core, seen| {
        let view = core.view();
        seen.move_receipt(1, "accepted", None)
            && view.positions()[0..3] == [hx + 65536, 0, hz]
            && view.moving()[0] == 0
    });
}

// ---------------------------------------------------------------------------
// WR6 orders only in walk-rt sessions (K-3, K-4, K-6).
// ---------------------------------------------------------------------------

#[test]
fn orders_only_in_walk_rt_sessions() {
    // (a) A real-time open keeps the peer NPC and reads no orders, so every
    // view stays option-free even though the walk Strike has no range.
    let mut rt = Session::opened(|core, clock| {
        core.open_v4_rt_with(walk_root().to_str().expect("walk path"), "", "", 1, clock)
    });
    let opened = rt.core.view();
    assert!(
        opened.option_labels().is_empty(),
        "{:?}",
        opened.option_labels()
    );
    assert!(
        opened.option_actors().is_empty(),
        "{:?}",
        opened.option_actors()
    );
    for _ in 0..20 {
        let views = rt.step();
        for view in &views {
            assert!(
                view.option_labels().is_empty(),
                "{:?}",
                view.option_labels()
            );
            assert!(
                view.option_actors().is_empty(),
                "{:?}",
                view.option_actors()
            );
        }
    }
    assert!(
        rt.core.view().option_labels().is_empty(),
        "{:?}",
        rt.core.view().option_labels()
    );

    // (b) The walk-rt session's turn-based mode still names the acting hero.
    let (mut fight, mut seen) = Session::started_fight();
    fight.run_until(3000, &mut seen, "hero 1's options", |core, _| {
        let view = core.view();
        view.active() == 1 && !view.option_labels().is_empty()
    });
    let view = fight.core.view();
    assert!(!view.option_labels().is_empty());
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    assert!(
        view.option_actors().iter().all(|actor| *actor == 1),
        "{:?}",
        view.option_actors()
    );

    // (c) A v2 view fills the column from its options' actors, and the
    // default view's column is empty.
    let mut v2 = BridgeCore::new();
    assert_eq!(v2.open(&basic(), "", "", 1), BridgeCode::Ok);
    assert_eq!(v2.poll(0), BridgeCode::Ok);
    let view = v2.view();
    assert!(!view.net_ids().is_empty(), "the v2 view has rows");
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    let mut t = 0;
    while v2.view().option_labels().is_empty() {
        t += 50;
        assert!(t <= 5000, "the v2 session offers no options");
        assert_eq!(v2.poll(t), BridgeCode::Ok);
    }
    let view = v2.view();
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    assert!(
        view.option_actors()
            .iter()
            .all(|actor| *actor == view.active()),
        "{:?} against active {}",
        view.option_actors(),
        view.active()
    );
    v2.close();

    assert!(BridgeCore::new().view().option_actors().is_empty());
}

// ---------------------------------------------------------------------------
// WR6c the merged read keeps the turn intents (K-3).
// ---------------------------------------------------------------------------

#[test]
fn wr6c_orders_keep_the_turn_intents() {
    // In turn-based mode `legal_orders` is empty (S-5), so the merged read's
    // reply is exactly `read_options`': the acting hero's legal intents.
    let mut session = Session::opened_walk_rt();
    assert_eq!(session.core.request_mode(0), BridgeCode::Ok);
    let mut seen = Seen::default();
    session.run_until(3000, &mut seen, "hero 1's turn intents", |core, _| {
        let view = core.view();
        view.active() == 1 && !view.option_labels().is_empty()
    });
    let view = session.core.view();
    assert!(!view.option_labels().is_empty());
    assert_eq!(view.option_actors().len(), view.option_labels().len());
    assert_eq!(view.option_targets().len(), view.option_labels().len());
    assert!(
        view.option_actors().iter().all(|actor| *actor == 1),
        "{:?} against active {}",
        view.option_actors(),
        view.active()
    );
}

// ---------------------------------------------------------------------------
// WR6d two orders arrive in host order (K-3, S-5).
// ---------------------------------------------------------------------------

/// `host.legal_orders(player)` followed by `host.approach_orders(player)`, as
/// `(actors, targets)`, read on the loop thread.
fn host_order_columns(core: &BridgeCore) -> (Vec<i64>, Vec<i64>) {
    let (player, _) = core.v4_peers().expect("a v4 session");
    call(core, move |l| {
        let host = l.hosting().host();
        let mut orders = host.legal_orders(player).expect("legal orders");
        orders.extend(host.approach_orders(player).expect("approach orders"));
        orders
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
    })
}

#[test]
fn wr6d_orders_keep_the_host_order() {
    // Both heroes converge on the point 3 m from the goblin's spawn; once it
    // closes in, each offers its strike on the goblin, so two orders for the
    // goblin are offered at once.
    let mut session = Session::opened_walk_rt();
    assert_eq!(session.core.move_to(1, 589824, 0, 393216), BridgeCode::Ok);
    assert_eq!(session.core.move_to(2, 589824, 0, 393216), BridgeCode::Ok);
    let mut seen = Seen::default();
    session.run_until(30_000, &mut seen, "two orders on the goblin", |core, _| {
        let view = core.view();
        let on_goblin = view
            .option_targets()
            .iter()
            .filter(|target| **target == 3)
            .count();
        dist(&view, 0, 2) <= 98304
            && dist(&view, 1, 2) <= 98304
            && on_goblin >= 2
            && view
                .option_actors()
                .iter()
                .zip(view.option_targets())
                .any(|(actor, target)| *actor == 1 && *target == 3)
            && view
                .option_actors()
                .iter()
                .zip(view.option_targets())
                .any(|(actor, target)| *actor == 2 && *target == 3)
    });
    let view = session.core.view();
    assert_eq!(view.option_labels().len(), view.option_actors().len());
    assert_eq!(view.option_targets().len(), view.option_actors().len());
    // The host's order: the control set in ascending replica order (S-5), so
    // hero 1's orders come before hero 2's.
    let (actors, targets) = host_order_columns(&session.core);
    assert_eq!(view.option_actors(), actors.as_slice());
    assert_eq!(view.option_targets(), targets.as_slice());
}

// ---------------------------------------------------------------------------
// WR7 the demo data (K-5, D81e (a)).
// ---------------------------------------------------------------------------

#[test]
fn demo_data_strike_repeats_every_second() {
    let loaded = loaded_adventure();
    let mut forms = Vec::new();
    for document in loaded.documents.values() {
        if let crpg_data::Document::Ability(ability) = document {
            if ability.slug == "strike" {
                forms.push((
                    ability.repeats_in_real_time,
                    ability.recovery_ticks,
                    ability.range.map(|range| range.to_raw()),
                ));
            }
        }
    }
    assert_eq!(forms, vec![(Some(true), Some(20), Some(98304))]);
}
