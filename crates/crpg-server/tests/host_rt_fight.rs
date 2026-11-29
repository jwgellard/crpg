//! T165a contract tests: the host's fight mode (`HostSettings.fight_mode`),
//! the `engaged` latch in `advance`, `drive_ai`'s wait for a triggered fight,
//! `Host::ai_due` and `Host::legal_orders` (RF1–RF7 of `tasks/T165.md`).
//!
//! The identities, geometry, fixture edits, `config`, `sides` and `Rig` are
//! copied from `host_engage.rs`; `strike()`, `smite()`, `whiff()`, `n`,
//! `full`, `full_grants`, `control` and `li` from `host_legal.rs`. Every case
//! runs beside a mirror `HistoryWorld` driven with the same public sim calls,
//! so a host that engaged or acted where the sim would not fails on
//! `authority_hash()`.

use crpg_ai::{Decision, SideId, Sides};
use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_nav::{bake_box, NavMesh, NavRect};
use crpg_net::protocol::{IntentBody, NetId};
use crpg_net::protocol_v3::{PauseReason, PauseRights};
use crpg_server::host::{
    AdvanceReport, AiReport, AiStep, ControlGrant, DisclosureGrants, EntityDisclosure, FactGrants,
    Host, HostConfig, HostError, HostSettings, LegalIntent, PeerHandle, ProtocolSelection,
    MVP_AI_BUDGET,
};
use crpg_sim::{
    history_hash, CombatAction, EncounterMode, HistoryWorld, MoveRoute, NavRevision, RouteTag,
    RT_CLOCK_MAX,
};
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("fixtures/three_combatants.json");

// ---------------------------------------------------------------------------
// Identities and geometry (host_engage.rs, copied).
// ---------------------------------------------------------------------------

fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({"index": index, "generation": 1})).expect("valid entity id")
}
fn a() -> EntityId {
    eid(0)
}
fn b() -> EntityId {
    eid(1)
}
fn c() -> EntityId {
    eid(2)
}
/// `T157a`'s first faction.
fn f1() -> Ulid {
    Ulid::from_u128(131)
}
/// `T157a`'s second faction.
fn f2() -> Ulid {
    Ulid::from_u128(132)
}
/// A whole-metre floor point `[x, 0, z]`.
fn m(x: i32, z: i32) -> [Fx16_16; 3] {
    [Fx16_16::from_int(x), Fx16_16::ZERO, Fx16_16::from_int(z)]
}

fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> NavRect {
    NavRect {
        min_x: Fx16_16::from_int(x0),
        min_z: Fx16_16::from_int(z0),
        max_x: Fx16_16::from_int(x1),
        max_z: Fx16_16::from_int(z1),
    }
}

/// `M10`: the 10 m square that holds `MV3rt`'s three movers.
fn m10() -> NavMesh {
    bake_box(Fx16_16::ZERO, rect(0, 0, 10, 10), &[]).expect("bakes")
}

fn r(mesh: &NavMesh) -> NavRevision {
    NavRevision::of_bytes(&mesh.to_canonical_bytes())
}

fn tb3_value() -> Value {
    serde_json::from_str(FIXTURE).expect("fixture parses")
}

fn tb3c_value() -> Value {
    let mut value = tb3_value();
    value["version"] = json!(2);
    value["world"]["combat"]["clock"] = json!({"round_ticks": 4, "elapsed": 0});
    value
}

fn rt3_value() -> Value {
    let mut value = tb3c_value();
    value["world"]["combat"]["mode"] = json!("real_time");
    value["world"]["combat"]["active"] = Value::Null;
    for entry in value["world"]["timeline"].as_array_mut().expect("timeline") {
        entry[0] = json!(0);
    }
    value
}

/// The movement edits of `MV3`/`MV3rt` (`host_lane1.rs`, unchanged).
fn movement_edits(mut value: Value) -> Value {
    value["world"]["movers"] = json!([
        [{"index": 0, "generation": 1},
         {"position": [65536, 0, 65536], "speed": 65536, "step": 655360}],
        [{"index": 1, "generation": 1},
         {"position": [196608, 0, 65536], "speed": 65536, "step": 655360}],
        [{"index": 2, "generation": 1},
         {"position": [65536, 0, 327680], "speed": 65536, "step": 655360}]
    ]);
    value["world"]["transforms"] = json!([
        [{"index": 0, "generation": 1},
         {"position": [1.0, 0.0, 1.0], "velocity": [0.0, 0.0, 0.0]}],
        [{"index": 1, "generation": 1},
         {"position": [3.0, 0.0, 1.0], "velocity": [0.0, 0.0, 0.0]}],
        [{"index": 2, "generation": 1},
         {"position": [1.0, 0.0, 5.0], "velocity": [0.0, 0.0, 0.0]}]
    ]);
    value["world"]["combat"]["definition"]["movement"] = json!({
        "measure": "euclidean",
        "pool": "000000000000000000000000JY",
        "step_cost": 1
    });
    value
}

fn mv3rt_value() -> Value {
    movement_edits(rt3_value())
}

/// `ENGAGE_RT` without its factions and rule: A and B alone are still opposed.
fn rt_value() -> Value {
    mv3rt_value()
}

/// `ENGAGE_RT` without the rule: A and B on `F1`, C on `F2`.
fn faction_rt_value() -> Value {
    let mut value = rt_value();
    value["world"]["combatants"][0][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][1][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][2][1]["faction"] = json!(f2().to_string());
    value
}

/// The contract's `ENGAGE_RT`: factions as `faction_rt_value`, plus one 2 m
/// `proximity` rule in the full-shape definition.
fn engage_rt_value() -> Value {
    let mut value = faction_rt_value();
    value["world"]["combat"]["definition"]["engage"] =
        json!([{"type": "proximity", "value": {"distance": 131072}}]);
    value
}

/// The authority from `value`, its four start envelopes acknowledged.
fn history_of(value: &Value) -> HistoryWorld {
    let mut history: HistoryWorld =
        serde_json::from_value(value.clone()).expect("fixture loads through validated serde");
    history
        .acknowledge(history.last_sequence())
        .expect("acknowledges its own range");
    history
}

fn config() -> HostConfig {
    HostConfig {
        protocol: ProtocolSelection::V2,
        incarnation: 1,
    }
}

/// The contract's `sides`: A and B on `SideId(0)`, C on `SideId(1)`.
fn sides() -> Sides {
    Sides::new(vec![(a(), SideId(0)), (b(), SideId(0)), (c(), SideId(1))])
        .expect("distinct entities")
}

/// Real-time fight mode with multiplayer's other settings.
fn rt() -> HostSettings {
    HostSettings {
        fight_mode: EncounterMode::RealTime,
        ..HostSettings::multiplayer()
    }
}

// ---------------------------------------------------------------------------
// `host_legal.rs` helpers (copied).
// ---------------------------------------------------------------------------

fn strike() -> Ulid {
    Ulid::from_u128(603)
}
fn smite() -> Ulid {
    Ulid::from_u128(604)
}
fn whiff() -> Ulid {
    Ulid::from_u128(605)
}
fn encounter() -> Ulid {
    Ulid::from_u128(601)
}
fn n(raw: u64) -> NetId {
    NetId::new(raw).expect("nonzero")
}
fn full(entity: EntityId) -> EntityDisclosure {
    EntityDisclosure {
        entity,
        present: true,
        health: true,
        spawn: true,
        despawn: true,
        died: true,
        action_actor: true,
        action_target: true,
        action_outcome: true,
        action_damage: true,
        turn_start: true,
    }
}
fn full_grants() -> DisclosureGrants {
    DisclosureGrants {
        entities: vec![full(a()), full(b()), full(c())],
        abilities: vec![strike(), smite(), whiff()],
        encounters: vec![encounter()],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}
fn control(actors: &[EntityId]) -> ControlGrant {
    ControlGrant {
        actors: actors.to_vec(),
    }
}
fn li(actor: NetId, ability: Ulid, target: NetId) -> LegalIntent {
    LegalIntent {
        actor,
        body: IntentBody::DeclareAction { ability, target },
    }
}
fn end(actor: NetId) -> LegalIntent {
    LegalIntent {
        actor,
        body: IntentBody::EndTurn,
    }
}
/// The turn-based head's full option list (a=1,b=2,c=3).
fn expected_full() -> Vec<LegalIntent> {
    vec![
        li(n(1), strike(), n(2)),
        li(n(1), strike(), n(3)),
        li(n(1), smite(), n(2)),
        li(n(1), smite(), n(3)),
        li(n(1), whiff(), n(2)),
        li(n(1), whiff(), n(3)),
        end(n(1)),
    ]
}

// ---------------------------------------------------------------------------
// Rig: one host and its mirror authority (`host_lane1.rs`, copied).
// ---------------------------------------------------------------------------

struct Rig {
    host: Host,
    oracle: HistoryWorld,
}

impl Rig {
    fn new(value: &Value) -> Self {
        let host = Host::from_history(history_of(value), config(), 0).expect("wraps");
        Self {
            host,
            oracle: history_of(value),
        }
    }

    fn mirror_ack(&mut self) {
        self.oracle
            .acknowledge(self.oracle.last_sequence())
            .expect("acknowledges its own range");
    }

    /// Binds `M10` on the host and its revision on the mirror.
    fn bind_nav(&mut self) {
        let mesh = m10();
        let binding = self.host.bind_nav_mesh(mesh).expect("binds");
        assert_eq!(binding.cleared, Vec::new());
        assert_eq!(binding.revision, r(&m10()));
        self.oracle
            .bind_nav(r(&m10()))
            .expect("the mirror binds the revision");
        self.mirror_ack();
    }

    /// The mirror's `set_route` for `actor`, computed by `crpg_nav` directly
    /// (the host's `plan_route` is the same two calls), tagged `tag`;
    /// acknowledged.
    fn mirror_route(&mut self, actor: EntityId, destination: [Fx16_16; 3], tag: u64) {
        let mesh = m10();
        let goal = mesh.nearest_on_mesh(destination);
        let from = self
            .oracle
            .world()
            .movers()
            .get(actor)
            .expect("a mover")
            .position();
        let path = mesh
            .find_path(from, goal)
            .expect("the mirror finds the path");
        self.oracle
            .set_route(
                actor,
                MoveRoute {
                    revision: r(&mesh),
                    tag: RouteTag(tag),
                    points: path.into_points(),
                },
            )
            .expect("the mirror sets the route");
        self.mirror_ack();
    }

    fn mirror_perform(&mut self, action: &CombatAction) {
        self.oracle
            .perform_action(action)
            .expect("the mirror performs");
        self.mirror_ack();
    }

    fn mirror_tick(&mut self) {
        self.oracle.tick().expect("the mirror ticks");
        self.mirror_ack();
    }

    fn assert_authority(&self) {
        assert_eq!(self.host.authority_hash(), history_hash(&self.oracle));
    }

    /// One `advance`, its tick mirrored when it ticked.
    fn advance(&mut self, now: u64) -> AdvanceReport {
        let report = self.host.advance(now).expect("advances");
        if report.ticked {
            self.mirror_tick();
        }
        report
    }

    fn assert_ticked(&mut self, now: u64) {
        let report = self.advance(now);
        assert!(report.ticked, "{report:?}");
        assert_eq!(report.paused, None);
        self.assert_authority();
    }
}

/// A host from `value` with the full grants bound to every combatant.
fn bound(value: &Value) -> (Host, PeerHandle) {
    let mut host = Host::from_history(history_of(value), config(), 0).expect("wraps");
    let peer = host
        .bind_peer(control(&[a(), b(), c()]), full_grants(), 0)
        .expect("binds");
    (host, peer)
}

// ---------------------------------------------------------------------------
// RF1.
// ---------------------------------------------------------------------------

/// RF1: with the default `TurnBased` fight mode, `advance` requests the
/// turn-based switch exactly as T157d did, and never latches `engaged`.
#[test]
fn rf1_turn_based_fight_mode_requests_as_before() {
    let mut rig = Rig::new(&engage_rt_value());
    rig.bind_nav();
    assert_eq!(rig.host.settings(), HostSettings::multiplayer());
    rig.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    rig.mirror_route(a(), m(1, 3), 0);

    // Tick 1: A at (1, 2), 3 m from C. No rule holds, nothing latched.
    rig.assert_ticked(50);
    assert!(!rig.host.engaged());
    let combat = rig.oracle.world().combat().expect("an encounter");
    assert_eq!(combat.mode, EncounterMode::RealTime);
    assert_eq!(combat.pending_mode, None);

    // Tick 2: A at (1, 3), exactly 2 m from C. The host requested in this
    // same advance, so the authorities differ until the mirror asks too.
    let report = rig.advance(100);
    assert!(report.ticked, "{report:?}");
    assert_ne!(rig.host.authority_hash(), history_hash(&rig.oracle));
    rig.oracle
        .request_mode(EncounterMode::TurnBased)
        .expect("the mirror requests");
    rig.mirror_ack();
    rig.assert_authority();
    assert_eq!(
        rig.oracle
            .world()
            .combat()
            .expect("an encounter")
            .pending_mode,
        Some(EncounterMode::TurnBased)
    );
    assert!(!rig.host.engaged());
}

// ---------------------------------------------------------------------------
// RF2.
// ---------------------------------------------------------------------------

/// RF2: with `fight_mode: RealTime`, `advance` makes no request and latches
/// `engaged` instead; the latch survives later ticks, and changing the setting
/// back to turn-based requests on the next engagement.
#[test]
fn rf2_real_time_fight_mode_stays_real_time() {
    let mut rig = Rig::new(&engage_rt_value());
    rig.bind_nav();
    assert_eq!(rig.host.set_settings(rt(), 0), Ok(()));
    rig.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    rig.mirror_route(a(), m(1, 3), 0);

    // Tick 1: no rule holds yet.
    rig.assert_ticked(50);
    assert!(!rig.host.engaged());

    // Tick 2: the meeting. No request, so the mirror needs no call.
    rig.assert_ticked(100);
    assert!(rig.host.engaged());
    let combat = rig.oracle.world().combat().expect("an encounter");
    assert_eq!(combat.mode, EncounterMode::RealTime);
    assert_eq!(combat.pending_mode, None);

    // Ticks 3 to 12: still real time, no pending switch, the latch stays.
    for k in 3..=12u64 {
        rig.assert_ticked(50 * k);
        let combat = rig.oracle.world().combat().expect("an encounter");
        assert_eq!(combat.mode, EncounterMode::RealTime);
        assert_eq!(combat.pending_mode, None);
        assert!(rig.host.engaged());
    }

    // Control: the setting is read at every advance. Turn-based from 650 on
    // requests at the next tick, and the latch is not cleared.
    assert_eq!(
        rig.host.set_settings(
            HostSettings {
                fight_mode: EncounterMode::TurnBased,
                ..rt()
            },
            650,
        ),
        Ok(())
    );
    let report = rig.advance(700);
    assert!(report.ticked, "{report:?}");
    assert_ne!(rig.host.authority_hash(), history_hash(&rig.oracle));
    rig.oracle
        .request_mode(EncounterMode::TurnBased)
        .expect("the mirror requests");
    rig.mirror_ack();
    rig.assert_authority();
    assert_eq!(
        rig.oracle
            .world()
            .combat()
            .expect("an encounter")
            .pending_mode,
        Some(EncounterMode::TurnBased)
    );
    assert!(rig.host.engaged());
}

// ---------------------------------------------------------------------------
// RF3.
// ---------------------------------------------------------------------------

/// RF3: neither a paused `advance` nor the bare `tick()` starts the fight;
/// only a successful tick inside `advance` does.
#[test]
fn rf3_tick_and_pause_never_start_the_fight() {
    // (a) Paused before the meeting advance.
    let mut paused = Rig::new(&engage_rt_value());
    paused.bind_nav();
    assert_eq!(paused.host.set_settings(rt(), 0), Ok(()));
    paused.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    paused.mirror_route(a(), m(1, 3), 0);
    paused.assert_ticked(50);
    assert_eq!(paused.host.pause(60), Ok(()));
    let report = paused.advance(100);
    assert!(!report.ticked, "{report:?}");
    assert_eq!(report.paused, Some(PauseReason::Operator));
    assert!(!paused.host.engaged());
    paused.assert_authority();

    // (b) The meeting tick driven by `host.tick()` instead of `advance`:
    // no latch, although A is now 2 m from C.
    let mut bare = Rig::new(&engage_rt_value());
    bare.bind_nav();
    assert_eq!(bare.host.set_settings(rt(), 0), Ok(()));
    bare.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    bare.mirror_route(a(), m(1, 3), 0);
    bare.assert_ticked(50);
    bare.host.tick().expect("the operator's tick");
    bare.mirror_tick();
    bare.assert_authority();
    assert!(!bare.host.engaged());
    // The next `advance` tick sees the same meeting and latches.
    bare.assert_ticked(150);
    assert!(bare.host.engaged());
}

// ---------------------------------------------------------------------------
// RF4.
// ---------------------------------------------------------------------------

/// RF4: `drive_ai` waits for a triggered real-time fight to start, then
/// decides for the goblin; an encounter without a trigger is unchanged.
#[test]
fn rf4_drive_ai_waits_for_the_fight() {
    let mut rig = Rig::new(&engage_rt_value());
    rig.bind_nav();
    assert_eq!(rig.host.set_settings(rt(), 0), Ok(()));

    // Before any tick: no fight, no step.
    assert!(!rig.host.ai_due(&[c()]));
    assert_eq!(
        rig.host.drive_ai(&sides(), &[c()], MVP_AI_BUDGET),
        Ok(AiReport {
            steps: Vec::new(),
            capped: false,
        })
    );
    rig.assert_authority();

    // Tick 1: still 3 m apart, so still nothing.
    rig.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    rig.mirror_route(a(), m(1, 3), 0);
    rig.assert_ticked(50);
    assert!(!rig.host.ai_due(&[c()]));
    assert_eq!(
        rig.host.drive_ai(&sides(), &[c()], MVP_AI_BUDGET),
        Ok(AiReport {
            steps: Vec::new(),
            capped: false,
        })
    );
    rig.assert_authority();

    // Tick 2: the fight starts in place. The goblin strikes A (2 m, against
    // B's √20 m; the abilities have no range and Strike is the least ULID).
    rig.assert_ticked(100);
    assert!(rig.host.engaged());
    assert!(rig.host.ai_due(&[c()]));
    let strike_a = CombatAction::UseAbility {
        actor: c(),
        ability: strike(),
        target: a(),
    };
    assert_eq!(
        rig.host.drive_ai(&sides(), &[c()], MVP_AI_BUDGET),
        Ok(AiReport {
            steps: vec![AiStep::Applied {
                actor: c(),
                decision: Decision::Act(strike_a),
            }],
            capped: false,
        })
    );
    rig.mirror_perform(&strike_a);
    rig.assert_authority();

    // Control: no engagement trigger, default settings, no tick. The AI acts
    // at once, with the same decision.
    let mut control = Rig::new(&faction_rt_value());
    control.bind_nav();
    assert_eq!(control.host.settings(), HostSettings::multiplayer());
    assert!(control.host.ai_due(&[c()]));
    assert_eq!(
        control.host.drive_ai(&sides(), &[c()], MVP_AI_BUDGET),
        Ok(AiReport {
            steps: vec![AiStep::Applied {
                actor: c(),
                decision: Decision::Act(strike_a),
            }],
            capped: false,
        })
    );
    control.mirror_perform(&strike_a);
    control.assert_authority();
}

// ---------------------------------------------------------------------------
// RF5.
// ---------------------------------------------------------------------------

/// RF5: `ai_due` is "due", not "due with no order": it follows the mode, the
/// timeline keys, the fight's liveness and the caller's `actors`.
#[test]
fn rf5_ai_due_follows_mode_timeline_and_fight() {
    // (a) Turn-based: the active head only, and only when it is an actor.
    let mut tb = Host::from_history(history_of(&tb3_value()), config(), 0).expect("wraps");
    assert!(tb.ai_due(&[a()]));
    assert!(!tb.ai_due(&[b(), c()]));
    assert!(!tb.ai_due(&[]));
    tb.shutdown();
    assert!(!tb.ai_due(&[a()]));

    // (b) Real time, A holds a standing order but is still due (key 0).
    let mut rig = Rig::new(&faction_rt_value());
    rig.bind_nav();
    let order = CombatAction::UseAbility {
        actor: a(),
        ability: whiff(),
        target: c(),
    };
    rig.host.host_action(&order).expect("an RT standing order");
    rig.mirror_perform(&order);
    rig.assert_authority();
    assert_eq!(rig.host.awaiting_orders(), vec![b(), c()]);
    assert!(rig.host.ai_due(&[a()]));

    // (c) Tick 1 executes the order and re-keys A to 1 + 4 = 5.
    rig.assert_ticked(10);
    assert!(!rig.host.ai_due(&[a()]));
    assert!(rig.host.ai_due(&[b()]));
    assert!(rig.host.ai_due(&[a(), b(), a()]));
    for k in 2..=4u64 {
        rig.assert_ticked(10 * k);
        assert!(!rig.host.ai_due(&[a()]));
    }
    rig.assert_ticked(50);
    assert!(rig.host.ai_due(&[a()]));

    // (d) The kill ends the fight (two combatants live, one side stands), so
    // nothing is due even though A and B are live.
    let mut dead = Rig::new(&faction_rt_value());
    dead.bind_nav();
    let kill = CombatAction::UseAbility {
        actor: a(),
        ability: smite(),
        target: c(),
    };
    dead.host.host_action(&kill).expect("an RT standing order");
    dead.mirror_perform(&kill);
    dead.assert_ticked(10);
    assert!(dead
        .oracle
        .world()
        .combatants()
        .get(c())
        .expect("a combatant")
        .dead());
    assert!(!dead.host.ai_due(&[a(), b()]));
}

// ---------------------------------------------------------------------------
// RF6.
// ---------------------------------------------------------------------------

/// RF6(a): every real-time order for A, B and C, in control order and sim
/// order (a=1, b=2, c=3).
fn expected_orders_full() -> Vec<LegalIntent> {
    vec![
        li(n(1), strike(), n(2)),
        li(n(1), strike(), n(3)),
        li(n(1), smite(), n(2)),
        li(n(1), smite(), n(3)),
        li(n(1), whiff(), n(2)),
        li(n(1), whiff(), n(3)),
        li(n(2), strike(), n(1)),
        li(n(2), strike(), n(3)),
        li(n(2), smite(), n(1)),
        li(n(2), smite(), n(3)),
        li(n(2), whiff(), n(1)),
        li(n(2), whiff(), n(3)),
        li(n(3), strike(), n(1)),
        li(n(3), strike(), n(2)),
        li(n(3), smite(), n(1)),
        li(n(3), smite(), n(2)),
        li(n(3), whiff(), n(1)),
        li(n(3), whiff(), n(2)),
    ]
}

/// RF6: `legal_orders` lists real-time orders for every eligible controlled
/// combatant, and nothing outside a live real-time fight.
#[test]
fn rf6_legal_orders() {
    // (a) The full list, and `legal_intents` unchanged in real time.
    let (host, p) = bound(&rt3_value());
    assert_eq!(host.legal_orders(p), Ok(expected_orders_full()));
    assert_eq!(host.legal_intents(p), Ok(Vec::new()));

    // (b) Only B is controlled: B's six entries.
    let mut host = Host::from_history(history_of(&rt3_value()), config(), 0).expect("wraps");
    let p = host
        .bind_peer(control(&[b()]), full_grants(), 0)
        .expect("binds");
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(2), strike(), n(1)),
            li(n(2), strike(), n(3)),
            li(n(2), smite(), n(1)),
            li(n(2), smite(), n(3)),
            li(n(2), whiff(), n(1)),
            li(n(2), whiff(), n(3)),
        ])
    );

    // (c) B present but not admissible as an actor: A's six then C's six.
    let mut grants = full_grants();
    grants.entities[1].action_actor = false;
    let mut host = Host::from_history(history_of(&rt3_value()), config(), 0).expect("wraps");
    let p = host
        .bind_peer(control(&[a(), b(), c()]), grants, 0)
        .expect("binds");
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(1), strike(), n(2)),
            li(n(1), strike(), n(3)),
            li(n(1), smite(), n(2)),
            li(n(1), smite(), n(3)),
            li(n(1), whiff(), n(2)),
            li(n(1), whiff(), n(3)),
            li(n(3), strike(), n(1)),
            li(n(3), strike(), n(2)),
            li(n(3), smite(), n(1)),
            li(n(3), smite(), n(2)),
            li(n(3), whiff(), n(1)),
            li(n(3), whiff(), n(2)),
        ])
    );

    // (d) A turn-based host lists no real-time orders; `legal_intents` is
    // the head's list as before. A turn-based encounter that does carry a
    // clock must still list nothing.
    let (host, p) = bound(&tb3_value());
    assert_eq!(host.legal_orders(p), Ok(Vec::new()));
    assert_eq!(host.legal_intents(p), Ok(expected_full()));
    let (host, p) = bound(&tb3c_value());
    assert_eq!(host.legal_orders(p), Ok(Vec::new()));
    assert_eq!(host.legal_intents(p), Ok(expected_full()));

    // (e) After the kill: C is dead and A's pool is spent, so only B's three
    // remain; the round start at tick 4 refreshes the pools.
    let (mut host, p) = bound(&rt3_value());
    let kill = CombatAction::UseAbility {
        actor: a(),
        ability: smite(),
        target: c(),
    };
    host.host_action(&kill).expect("an RT standing order");
    host.tick().expect("the tick executes it");
    assert_eq!(host.awaiting_orders(), vec![b()]);
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(2), strike(), n(1)),
            li(n(2), smite(), n(1)),
            li(n(2), whiff(), n(1)),
        ])
    );
    for _ in 0..3 {
        host.tick().expect("ticks on");
    }
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(1), strike(), n(2)),
            li(n(1), smite(), n(2)),
            li(n(1), whiff(), n(2)),
            li(n(2), strike(), n(1)),
            li(n(2), smite(), n(1)),
            li(n(2), whiff(), n(1)),
        ])
    );

    // (f) The same kill with factions ends the fight: nothing is listed.
    let (mut host, p) = bound(&faction_rt_value());
    let kill = CombatAction::UseAbility {
        actor: a(),
        ability: smite(),
        target: c(),
    };
    host.host_action(&kill).expect("an RT standing order");
    host.tick().expect("the tick executes it");
    assert_eq!(host.legal_orders(p), Ok(Vec::new()));

    // (g) An unbound peer is `UnknownPeer`; a closed host is `Closed`.
    let (mut host, p) = bound(&rt3_value());
    let q = host
        .bind_peer(control(&[a()]), full_grants(), 0)
        .expect("a second peer");
    host.unbind_peer(q);
    assert_eq!(host.legal_orders(q), Err(HostError::UnknownPeer));
    host.shutdown();
    assert_eq!(host.legal_orders(p), Err(HostError::Closed));
    assert_eq!(host.legal_orders(q), Err(HostError::Closed));
}

// ---------------------------------------------------------------------------
// RF7.
// ---------------------------------------------------------------------------

/// RF7: `fight_mode` is an ordinary setting, defaulting to `TurnBased`, and
/// changing it moves no authority.
#[test]
fn rf7_fight_mode_setting() {
    assert_eq!(
        HostSettings::single_player().fight_mode,
        EncounterMode::TurnBased
    );
    assert_eq!(
        HostSettings::multiplayer().fight_mode,
        EncounterMode::TurnBased
    );
    assert_eq!(HostSettings::default().fight_mode, EncounterMode::TurnBased);

    let mut host = Host::from_history(history_of(&tb3_value()), config(), 0).expect("wraps");
    let hash = host.authority_hash();
    assert_eq!(host.set_settings(rt(), 10), Ok(()));
    assert_eq!(host.settings(), rt());
    assert_eq!(host.authority_hash(), hash);
}

// ---------------------------------------------------------------------------
// Fix round A: the eight survivor tests.
// ---------------------------------------------------------------------------

/// `rt3_value` with a chosen real-time clock value (the fixture's clock).
fn rt3_elapsed_value(elapsed: u64) -> Value {
    let mut value = rt3_value();
    value["world"]["combat"]["clock"]["elapsed"] = json!(elapsed);
    value
}

/// S-2: a paused `advance` sets nothing even when the meeting has already
/// happened and `engagement_due` holds. The fight state is reached with bare
/// `host.tick()` calls, so only the paused call could latch.
#[test]
fn rf3b_paused_advance_at_the_meeting_sets_nothing() {
    let mut rig = Rig::new(&engage_rt_value());
    rig.bind_nav();
    assert_eq!(rig.host.set_settings(rt(), 0), Ok(()));
    rig.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    rig.mirror_route(a(), m(1, 3), 0);

    // Tick 1: A at (1, 2), 3 m from C. No rule holds.
    rig.assert_ticked(50);
    assert!(!rig.host.engaged());

    // The bare tick brings A to (1, 3), exactly 2 m from C, so
    // `engagement_due` holds without going through `advance`.
    rig.host.tick().expect("the operator's tick");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(
        rig.oracle
            .world()
            .movers()
            .get(a())
            .expect("a mover")
            .position(),
        m(1, 3)
    );
    assert!(!rig.host.engaged());

    // Pause after the meeting. The paused `advance` ticks nothing and so
    // latches nothing.
    assert_eq!(rig.host.pause(60), Ok(()));
    let report = rig.advance(100);
    assert!(!report.ticked, "{report:?}");
    assert_eq!(report.paused, Some(PauseReason::Operator));
    assert!(!rig.host.engaged(), "a paused advance latched the fight");
    rig.assert_authority();

    // Control: the same state, unpaused, latches on its next tick, which
    // proves `engagement_due` already held at the paused call.
    assert_eq!(rig.host.unpause(110), Ok(()));
    rig.assert_ticked(150);
    assert!(rig.host.engaged());
}

/// S-2: nothing clears `engaged`. A latched host whose fight stops being due
/// (one side wiped out, so `fight_is_live` fails) keeps the latch across a
/// later successful `advance`.
#[test]
fn rf2b_engaged_latch_is_never_cleared() {
    let mut rig = Rig::new(&engage_rt_value());
    rig.bind_nav();
    assert_eq!(rig.host.set_settings(rt(), 0), Ok(()));
    rig.host.move_to(a(), m(1, 3)).expect("a trusted walk");
    rig.mirror_route(a(), m(1, 3), 0);

    // Tick 1: no rule. Tick 2: the meeting latches the fight.
    rig.assert_ticked(50);
    assert!(!rig.host.engaged());
    rig.assert_ticked(100);
    assert!(rig.host.engaged());

    // A kills C: one side is left, so `engagement_due` is false from here on.
    let kill = CombatAction::UseAbility {
        actor: a(),
        ability: smite(),
        target: c(),
    };
    rig.host.host_action(&kill).expect("an RT standing order");
    rig.mirror_perform(&kill);

    // The next tick executes the standing order. By the time `advance` runs
    // its engagement check, C is dead, so `engagement_due` is false.
    rig.assert_ticked(150);
    assert!(rig
        .oracle
        .world()
        .combatants()
        .get(c())
        .expect("a combatant")
        .dead());
    assert!(
        rig.host.engaged(),
        "a tick with no engagement cleared the latch"
    );
}

/// S-4: `ai_due` is false exactly at `RT_CLOCK_MAX` (`elapsed < RT_CLOCK_MAX`)
/// and true one tick below it. `rt3` has no trigger, so no latch is needed.
#[test]
fn rf5b_ai_due_stops_at_the_clock_cap() {
    assert_eq!(RT_CLOCK_MAX, 2_147_483_647);

    // At the cap: the clock gate wins although A is live and key 0 is due.
    let at = Rig::new(&rt3_elapsed_value(RT_CLOCK_MAX));
    assert_eq!(
        at.oracle
            .world()
            .combat()
            .expect("an encounter")
            .clock
            .expect("a clock")
            .elapsed,
        RT_CLOCK_MAX
    );
    assert!(!at.host.ai_due(&[a()]));
    assert!(!at.host.ai_due(&[a(), b(), c()]));

    // One tick below the cap: the same actor is due, so the boundary is
    // exactly `<`.
    let below = Rig::new(&rt3_elapsed_value(RT_CLOCK_MAX - 1));
    assert!(below.host.ai_due(&[a()]));
    assert!(below.host.ai_due(&[c()]));
}

/// S-5: `legal_orders` is empty exactly at `RT_CLOCK_MAX` and lists the full
/// set one tick below it, so its cap is the same `<`.
#[test]
fn rf6b_legal_orders_stops_at_the_clock_cap() {
    let (host, p) = bound(&rt3_elapsed_value(RT_CLOCK_MAX));
    assert_eq!(host.legal_orders(p), Ok(Vec::new()));

    let (host, p) = bound(&rt3_elapsed_value(RT_CLOCK_MAX - 1));
    assert_eq!(host.legal_orders(p), Ok(expected_orders_full()));
}

/// S-5: a v3 session's `legal_orders` uses the v3 view's replica ids (as
/// `replica_id` reports them), not the v1/v2 map a v3 session does not have.
#[test]
fn rf6c_v3_session_lists_its_own_replica_ids() {
    let mut host = Host::from_history(history_of(&rt3_value()), config(), 0).expect("wraps");
    let p = host
        .bind_v3_peer(
            control(&[a(), b(), c()]),
            full_grants(),
            FactGrants::default(),
            PauseRights::default(),
            0,
        )
        .expect("binds");
    // The view minted ascending ids for A, B and C.
    assert_eq!(host.replica_id(p, a()), Ok(Some(n(1))));
    assert_eq!(host.replica_id(p, b()), Ok(Some(n(2))));
    assert_eq!(host.replica_id(p, c()), Ok(Some(n(3))));
    assert_eq!(host.legal_orders(p), Ok(expected_orders_full()));
    // The turn-head read stays empty in real time, as for a v1/v2 peer.
    assert_eq!(host.legal_intents(p), Ok(Vec::new()));
}

/// S-5: an actor is listed only when its grant is `present && action_actor`.
/// B is controlled, live and `action_actor`, but `present` is false, so only
/// A's and C's six orders appear.
#[test]
fn rf6d_present_grant_is_required() {
    let mut grants = full_grants();
    grants.entities[1].present = false;
    let mut host = Host::from_history(history_of(&rt3_value()), config(), 0).expect("wraps");
    let p = host
        .bind_peer(control(&[a(), b(), c()]), grants, 0)
        .expect("binds");
    // A not-present entity mints no replica id at bind.
    assert_eq!(host.replica_id(p, b()), Ok(None));
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(1), strike(), n(2)),
            li(n(1), smite(), n(2)),
            li(n(1), whiff(), n(2)),
            li(n(2), strike(), n(1)),
            li(n(2), smite(), n(1)),
            li(n(2), whiff(), n(1)),
        ])
    );
}

/// S-5: a controlled entity without a replica id is skipped, not allowed to
/// end the walk. A is first in the control set but has no grant, so B's and
/// C's orders must still appear.
#[test]
fn rf6e_actor_without_replica_id_does_not_end_the_list() {
    let mut grants = full_grants();
    grants.entities.remove(0);
    let mut host = Host::from_history(history_of(&rt3_value()), config(), 0).expect("wraps");
    let p = host
        .bind_peer(control(&[a(), b(), c()]), grants, 0)
        .expect("binds");
    assert_eq!(host.replica_id(p, a()), Ok(None));
    assert_eq!(host.replica_id(p, b()), Ok(Some(n(1))));
    assert_eq!(host.replica_id(p, c()), Ok(Some(n(2))));
    assert_eq!(
        host.legal_orders(p),
        Ok(vec![
            li(n(1), strike(), n(2)),
            li(n(1), smite(), n(2)),
            li(n(1), whiff(), n(2)),
            li(n(2), strike(), n(1)),
            li(n(2), smite(), n(1)),
            li(n(2), whiff(), n(1)),
        ])
    );
}
