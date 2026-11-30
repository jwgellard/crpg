//! T166b acceptance suite (`tasks/T166.md`, tests AR1 to AR8): real-time
//! walking into reach — `approach_orders`, the real-time admission, the
//! approach step in `advance`, `approach`, and the commands that end it,
//! public API only.
//!
//! Oracles are independent of the host: a test-owned mirror `HistoryWorld`
//! loaded from the same JSON and driven with the same public sim calls
//! (routes computed by `crpg_ai::host_route` or by `crpg_nav` directly on the
//! same mesh), and hand-written expected lists. Every `advance` is mirrored,
//! so a host that routed, ordered, halted or ticked where the sim would not
//! fails on `authority_hash()`.
//!
//! The fixture is `tests/fixtures/three_combatants.json` as saved-game JSON,
//! edited in memory (no new fixture file): `ar` is `MV3rt` with every ability
//! at range 98,304 (A at (1,1), B at (3,1), C at (1,5); B is 2 m away and C 4
//! m, both out of reach), `arf` adds A and B on `F1` and C on `F2`, and `arr`
//! gives `JX` `repeats_in_real_time`.

use crpg_ai::{Decision, SideId, Sides};
use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_nav::{bake_box, NavMesh, NavRect};
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::facts_v3::EncounterGrants;
use crpg_net::movement_v4::{encode_intent, MoveBody, MoveIntent};
use crpg_net::protocol::{IntentBody, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};
use crpg_net::protocol_v3::{
    IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseReason, PauseRights,
};
use crpg_net::protocol_v4::{IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point};
use crpg_server::capture::CaptureEntry;
use crpg_server::checkpoint::load_checkpoint;
use crpg_server::host::{
    AdmissionResult, ApproachIntent, ControlGrant, DisclosureGrants, EntityDisclosure,
    EntityFactGrant, FactGrants, Host, HostConfig, HostError, IngestDisposition, LegalIntent,
    MoveAdmission, PeerHandle, ProtocolSelection, DEFAULT_HOST_GRANTS,
};
use crpg_sim::{
    history_hash, state_hash, validate_action, CombatAction, CombatError, EncounterMode,
    HistoryEvent, HistoryWorld, MoveRoute, NavRevision, RouteTag, StandingOrder,
};
use serde_json::{json, Value};

const FIXTURE: &str = include_str!("fixtures/three_combatants.json");

// ---------------------------------------------------------------------------
// Identities, geometry and fixtures.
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
/// The fixture's always-succeeding 3-damage ability.
fn jv() -> Ulid {
    Ulid::from_u128(603)
}
/// The fixture's always-critical 4 000 000 000-damage ability.
fn jw() -> Ulid {
    Ulid::from_u128(604)
}
/// The fixture's always-failing 0-damage ability.
fn jx() -> Ulid {
    Ulid::from_u128(605)
}
fn n(raw: u64) -> NetId {
    NetId::new(raw).expect("nonzero")
}
/// A raw wire point `[x, y, z]`.
fn pt(x: i32, y: i32, z: i32) -> Point {
    Point::new([x, y, z]).expect("within the wire bound")
}
/// A whole-metre floor point `[x, 0, z]`.
fn m(x: i32, z: i32) -> [Fx16_16; 3] {
    [Fx16_16::from_int(x), Fx16_16::ZERO, Fx16_16::from_int(z)]
}
/// A raw point, `[x, y, z]` in 1/65,536 m.
fn rp(x: i32, y: i32, z: i32) -> [Fx16_16; 3] {
    [
        Fx16_16::from_raw(x),
        Fx16_16::from_raw(y),
        Fx16_16::from_raw(z),
    ]
}

fn rect(x0: i32, z0: i32, x1: i32, z1: i32) -> NavRect {
    NavRect {
        min_x: Fx16_16::from_int(x0),
        min_z: Fx16_16::from_int(z0),
        max_x: Fx16_16::from_int(x1),
        max_z: Fx16_16::from_int(z1),
    }
}

/// `M10`: the 10 m square that holds `ar`'s three movers.
fn m10() -> NavMesh {
    bake_box(Fx16_16::ZERO, rect(0, 0, 10, 10), &[]).expect("bakes")
}

fn r(mesh: &NavMesh) -> NavRevision {
    NavRevision::of_bytes(&mesh.to_canonical_bytes())
}

/// `MoveRoute { R(mesh), tag, points }`.
fn route(mesh: &NavMesh, tag: u64, points: &[[Fx16_16; 3]]) -> MoveRoute {
    MoveRoute {
        revision: r(mesh),
        tag: RouteTag(tag),
        points: points.to_vec(),
    }
}

/// A's standoff point toward C: the 4 m path, less 98,304 − 64.
fn d() -> [Fx16_16; 3] {
    rp(65536, 0, 229440)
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

/// The movement edits of `MV3`/`MV3rt` (`host_v4_move.rs`, unchanged).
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

fn mv3_value() -> Value {
    movement_edits(tb3_value())
}

fn mv3rt_value() -> Value {
    movement_edits(rt3_value())
}

/// `ar`: `MV3rt` with every ability at range 98,304.
fn ar() -> Value {
    let mut value = mv3rt_value();
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    value
}

/// AR6's control fixture (contract erratum, user-approved 2026-11-30): `ar`
/// with the action pool at max 2, so both the walk's standing order and the
/// re-click have room. Used by AR6's control only.
fn ar_pool2() -> Value {
    range_and_pool(ar())
}

/// `arf`: `ar` with A and B on `F1` and C on `F2`.
fn arf() -> Value {
    let mut value = ar();
    value["world"]["combatants"][0][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][1][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][2][1]["faction"] = json!(f2().to_string());
    value
}

/// `arr`: `arf` with `JX` repeating in real time.
fn arr() -> Value {
    let mut value = arf();
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        if ability["ability"].as_str() == Some("000000000000000000000000JX") {
            ability["repeats_in_real_time"] = json!(true);
        }
    }
    value
}

/// `value` with C dead and removed from the timeline (`host_ai.rs`'s edit).
fn killed_c(mut value: Value) -> Value {
    for combatant in value["world"]["combatants"]
        .as_array_mut()
        .expect("combatants")
    {
        if combatant[0]["index"].as_u64() == Some(2) {
            combatant[1]["health"] = json!(0);
            combatant[1]["dead"] = json!(true);
        }
    }
    value["world"]["timeline"]
        .as_array_mut()
        .expect("timeline")
        .retain(|entry| entry[1]["index"].as_u64() != Some(2));
    value
}

/// `AI3`: `MOVEMENT_EDITS(TB3)` with every ability at range 98,304 and pool
/// `JY` at max 2 (`host_ai.rs`, copied).
fn ai3_value() -> Value {
    range_and_pool(movement_edits(tb3_value()))
}

/// `AI3rt`: the same edits on the real-time JSON.
fn ai3rt_value() -> Value {
    range_and_pool(movement_edits(rt3_value()))
}

fn range_and_pool(mut value: Value) -> Value {
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    value["world"]["combat"]["definition"]["pool_max"] = json!(2);
    value["world"]["combat"]["definition"]["pools"][0]["max"] = json!(2);
    for combatant in value["world"]["combatants"]
        .as_array_mut()
        .expect("combatants")
    {
        combatant[1]["action_pool"]["max"] = json!(2);
        combatant[1]["action_pool"]["current"] = json!(2);
    }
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

fn disclosure(entity: EntityId) -> EntityDisclosure {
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

fn full_grants(entities: &[EntityId]) -> DisclosureGrants {
    DisclosureGrants {
        entities: entities.iter().copied().map(disclosure).collect(),
        abilities: vec![jv(), jw(), jx()],
        encounters: vec![Ulid::from_u128(601)],
        turn_round: true,
        encounter_end: true,
        turn_state: true,
    }
}

fn all_fact_flags(entity: EntityId) -> EntityFactGrant {
    EntityFactGrant {
        entity,
        pools: true,
        effects: true,
        stats: true,
        tags: true,
    }
}

fn facts() -> FactGrants {
    FactGrants {
        entities: vec![
            all_fact_flags(a()),
            all_fact_flags(b()),
            all_fact_flags(c()),
        ],
        encounter: EncounterGrants {
            mode: true,
            pending_mode: true,
            clock: true,
            timeline: true,
        },
        host: DEFAULT_HOST_GRANTS,
    }
}

fn r1() -> PauseRights {
    PauseRights {
        pause: true,
        unpause: true,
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

/// The AI's sides: A on `SideId(0)`, C on `SideId(1)` (`host_ai.rs`'s `split`).
fn split(entries: &[(EntityId, u32)]) -> Sides {
    Sides::new(
        entries
            .iter()
            .map(|(entity, side)| (*entity, SideId(*side)))
            .collect(),
    )
    .expect("sides")
}

fn use_ability(actor: EntityId, ability: Ulid, target: EntityId) -> CombatAction {
    CombatAction::UseAbility {
        actor,
        ability,
        target,
    }
}

// ---------------------------------------------------------------------------
// Rig: one host and its mirror authority.
// ---------------------------------------------------------------------------

struct Rig {
    host: Host,
    oracle: HistoryWorld,
    now: u64,
}

impl Rig {
    fn new(value: &Value) -> Self {
        let host = Host::from_history(history_of(value), config(), 0).expect("wraps");
        Self {
            host,
            oracle: history_of(value),
            now: 0,
        }
    }

    fn epoch(&self, peer: PeerHandle) -> [u8; 16] {
        self.host.epoch(peer).expect("bound")
    }

    fn mirror_ack(&mut self) {
        self.oracle
            .acknowledge(self.oracle.last_sequence())
            .expect("acknowledges its own range");
    }

    /// Binds `M10` on the host and its revision on the mirror.
    fn bind_nav(&mut self) {
        let mesh = m10();
        let cleared = self.host.bind_nav_mesh(mesh).expect("binds");
        assert_eq!(cleared.cleared, Vec::new());
        assert_eq!(cleared.revision, r(&m10()));
        self.oracle
            .bind_nav(r(&m10()))
            .expect("the mirror binds the revision");
        self.mirror_ack();
    }

    /// The mirror's `set_route` from its anchor's position to `points`.
    fn mirror_route(&mut self, actor: EntityId, points: &[[Fx16_16; 3]], tag: u64) {
        let route = route(&m10(), tag, points);
        self.oracle
            .set_route(actor, route)
            .expect("the mirror sets the route");
        self.mirror_ack();
    }

    /// The mirror's `set_route` from the actor's current position to
    /// `destination`, computed by `crpg_nav` directly.
    fn mirror_route_to(&mut self, actor: EntityId, destination: [Fx16_16; 3], tag: u64) {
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

    /// The mirror's `place`.
    fn mirror_place(&mut self, entity: EntityId, position: [Fx16_16; 3]) {
        self.oracle
            .place(entity, position)
            .expect("the mirror places");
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

    /// `P`: the v4 session under test, controlling `[A]`.
    fn bind_p(&mut self) -> PeerHandle {
        self.host
            .bind_v4_peer(
                control(&[a()]),
                full_grants(&[a(), b(), c()]),
                facts(),
                r1(),
                self.now,
            )
            .expect("binds")
    }

    /// `Q`: the same binding by `bind_v3_peer`.
    fn bind_q(&mut self) -> PeerHandle {
        self.host
            .bind_v3_peer(
                control(&[a()]),
                full_grants(&[a(), b(), c()]),
                facts(),
                r1(),
                self.now,
            )
            .expect("binds")
    }

    fn send(&mut self, peer: PeerHandle, bytes: &[u8]) -> AdmissionResult {
        assert_eq!(
            self.host.ingest(peer, bytes, self.now),
            Ok(IngestDisposition::Staged)
        );
        let summary = self.host.pump(self.now).expect("pump");
        assert_eq!(summary.results.len(), 1, "{summary:?}");
        summary.results[0].clone()
    }

    /// One lane-0 `DeclareAction` for `actor` (`n(actor)`) on `target`.
    fn declare(
        &mut self,
        peer: PeerHandle,
        seq: u64,
        actor: u64,
        ability: Ulid,
        target: u64,
    ) -> AdmissionResult {
        let bytes = codec_v4::encode_intent(&IntentFrameV4 {
            epoch: self.epoch(peer),
            lane: LANE_COMBAT,
            seq,
            observed_tick: self.host.server_tick(),
            actor: n(actor),
            body: IntentBodyV4::DeclareAction {
                ability,
                target: n(target),
            },
        })
        .expect("encodes");
        self.send(peer, &bytes)
    }

    /// The same declare through a v3 session's codec.
    fn declare_v3(
        &mut self,
        peer: PeerHandle,
        seq: u64,
        actor: u64,
        ability: Ulid,
        target: u64,
    ) -> AdmissionResult {
        let bytes = codec_v3::encode_intent(&IntentFrameV3 {
            epoch: self.epoch(peer),
            lane: LANE_COMBAT,
            seq,
            observed_tick: self.host.server_tick(),
            actor: n(actor),
            body: IntentBodyV3::DeclareAction {
                ability,
                target: n(target),
            },
        })
        .expect("encodes");
        self.send(peer, &bytes)
    }

    fn ingest_move(&mut self, peer: PeerHandle, bytes: &[u8], now: u64) -> MoveAdmission {
        self.now = now;
        self.host.ingest_move(peer, bytes, now).expect("open")
    }

    /// One `advance`; the caller mirrors the sim side itself.
    fn advance(&mut self, now: u64) -> crpg_server::host::AdvanceReport {
        self.now = now;
        self.host.advance(now).expect("advances")
    }

    /// One ticking `advance` whose mirror only ticks.
    fn advance_tick(&mut self, now: u64) {
        let report = self.advance(now);
        assert!(report.ticked, "{report:?}");
        assert_eq!(report.paused, None);
        self.mirror_tick();
        self.assert_authority();
    }

    fn entries(&self) -> Vec<CaptureEntry> {
        let mut all = Vec::new();
        let mut after = self.host.capture_acknowledged();
        loop {
            let page = self
                .host
                .read_capture_entries(after, 256)
                .expect("readable");
            if page.is_empty() {
                return all;
            }
            after = page.last().expect("non-empty").capture_seq();
            all.extend(page);
        }
    }
}

/// A refusal leaves all of this as it was.
#[derive(Debug, PartialEq, Eq)]
struct State {
    hash: [u8; 32],
    last_capture: u64,
    executions: u64,
    nav: Option<NavRevision>,
}

fn state_of(host: &Host) -> State {
    State {
        hash: host.authority_hash(),
        last_capture: host.last_capture(),
        executions: host.executions(),
        nav: host.nav_revision(),
    }
}

fn assert_unchanged(host: &mut Host, before: &State) {
    assert_eq!(host.authority_hash(), before.hash);
    assert_eq!(host.last_capture(), before.last_capture);
    assert_eq!(host.executions(), before.executions);
    assert_eq!(host.nav_revision(), before.nav);
}

fn lane1_move_to(
    host: &Host,
    peer: PeerHandle,
    seq: u64,
    actor: u64,
    to: (i32, i32, i32),
) -> Vec<u8> {
    encode_intent(&MoveIntent {
        epoch: host.epoch(peer).expect("bound"),
        seq,
        actor: n(actor),
        body: MoveBody::MoveTo {
            destination: pt(to.0, to.1, to.2),
        },
    })
    .expect("encodes")
}

fn lane1_halt(host: &Host, peer: PeerHandle, seq: u64, actor: u64) -> Vec<u8> {
    encode_intent(&MoveIntent {
        epoch: host.epoch(peer).expect("bound"),
        seq,
        actor: n(actor),
        body: MoveBody::Halt,
    })
    .expect("encodes")
}

/// AR2's approach on a fresh rig: `arf`, nav, P, and one far `JX`→C declare.
fn approach_rig(value: &Value) -> (Rig, PeerHandle) {
    let mut rig = Rig::new(value);
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );
    (rig, p)
}

// ---------------------------------------------------------------------------
// B-5 S1–S2 on the mirror, for AR4.
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct MirrorApproach {
    ability: Ulid,
    target: EntityId,
    ordered: bool,
}

/// B-5's S1 and S2, run literally on the oracle with the same AI and sim
/// calls the host uses.
fn mirror_step(
    oracle: &mut HistoryWorld,
    mesh: &NavMesh,
    entries: &mut std::collections::BTreeMap<EntityId, MirrorApproach>,
) {
    let actors: Vec<EntityId> = entries.keys().copied().collect();
    for actor in actors {
        let Some(entry) = entries.get(&actor).copied() else {
            continue;
        };
        let drop = {
            let world = oracle.world();
            let running = world.combat().is_some_and(|combat| {
                combat.mode == EncounterMode::RealTime
                    && combat
                        .clock
                        .is_some_and(|clock| clock.elapsed < crpg_sim::RT_CLOCK_MAX)
                    && crpg_sim::fight_is_live(world)
            });
            let parties = world
                .combatants()
                .get(actor)
                .is_some_and(|state| !state.dead())
                && world
                    .combatants()
                    .get(entry.target)
                    .is_some_and(|state| !state.dead());
            let kept = !entry.ordered
                || world
                    .combatants()
                    .get(actor)
                    .and_then(|state| state.order())
                    .is_some_and(|order| {
                        order.ability == entry.ability && order.target == entry.target
                    });
            !running || !parties || !kept
        };
        if drop {
            entries.remove(&actor);
            continue;
        }
        let action = use_ability(actor, entry.ability, entry.target);
        match validate_action(oracle.world(), &action) {
            Ok(()) => {
                let routed = oracle
                    .world()
                    .movers()
                    .get(actor)
                    .and_then(|mover| mover.route())
                    .is_some();
                if routed {
                    oracle.clear_route(actor).expect("the mirror clears");
                    oracle
                        .acknowledge(oracle.last_sequence())
                        .expect("acknowledges");
                }
                if !entry.ordered {
                    oracle.perform_action(&action).expect("the mirror orders");
                    oracle
                        .acknowledge(oracle.last_sequence())
                        .expect("acknowledges");
                    if let Some(stored) = entries.get_mut(&actor) {
                        stored.ordered = true;
                    }
                }
            }
            Err(CombatError::OutOfRange) => {
                let destination = crpg_ai::approach_destination(
                    oracle.world(),
                    actor,
                    entry.ability,
                    entry.target,
                    Some(mesh),
                );
                if let Some(destination) = destination {
                    let route = crpg_ai::host_route(mesh, oracle.world(), actor, destination)
                        .expect("the mirror routes");
                    oracle.set_route(actor, route).expect("the mirror routes");
                    oracle
                        .acknowledge(oracle.last_sequence())
                        .expect("acknowledges");
                }
            }
            Err(_) => {}
        }
    }
}

// ---------------------------------------------------------------------------
// AR1: the list.
// ---------------------------------------------------------------------------

#[test]
fn ar1_approach_orders_list_far_opponents() {
    // (a) `arf`: A on F1, C on F2; B is an ally. Three twins, ability-major.
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.replica_id(p, a()), Ok(Some(n(1))));
    assert_eq!(rig.host.replica_id(p, b()), Ok(Some(n(2))));
    assert_eq!(rig.host.replica_id(p, c()), Ok(Some(n(3))));
    assert_eq!(
        rig.host.approach_orders(p),
        Ok(vec![
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(3)),
        ])
    );
    assert_eq!(rig.host.legal_orders(p), Ok(vec![]));

    // (b) `ar`: no factions, so B and C are both opposed; six entries.
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(
        rig.host.approach_orders(p),
        Ok(vec![
            li(n(1), jv(), n(2)),
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(2)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(2)),
            li(n(1), jx(), n(3)),
        ])
    );

    // (c) no mesh: nothing.
    let mut rig = Rig::new(&arf());
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));

    // (d) A placed next to C: C is in reach, so only `legal_orders` lists it.
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let p = rig.bind_p();
    rig.host.place(a(), m(1, 4)).expect("places");
    rig.mirror_place(a(), m(1, 4));
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));
    assert_eq!(
        rig.host.legal_orders(p),
        Ok(vec![
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(3)),
        ])
    );
    rig.assert_authority();

    // (e) v3 and v2 peers get no twins.
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let q = rig.bind_q();
    assert_eq!(rig.host.approach_orders(q), Ok(vec![]));
    let v = rig
        .host
        .bind_peer(control(&[a()]), full_grants(&[a(), b(), c()]), rig.now)
        .expect("binds");
    assert_eq!(rig.host.approach_orders(v), Ok(vec![]));

    // (f) turn-based: nothing.
    let mut tb = mv3_value();
    for ability in tb["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    let mut rig = Rig::new(&tb);
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));

    // (g) an unbound handle, then a closed host.
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let p = rig.bind_p();
    let gone = rig
        .host
        .bind_peer(control(&[]), full_grants(&[a()]), rig.now)
        .expect("binds");
    rig.host.unbind_peer(gone);
    assert_eq!(rig.host.approach_orders(gone), Err(HostError::UnknownPeer));
    rig.host.shutdown();
    assert_eq!(rig.host.approach_orders(p), Err(HostError::Closed));

    // (h) `arf` with C dead: one side left, so the fight is over.
    let mut rig = Rig::new(&killed_c(arf()));
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));

    // (i) `ar` with C dead: A and B are still two sides, so the fight lives
    // and only the living are listed.
    let mut rig = Rig::new(&killed_c(ar()));
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(
        rig.host.approach_orders(p),
        Ok(vec![
            li(n(1), jv(), n(2)),
            li(n(1), jw(), n(2)),
            li(n(1), jx(), n(2)),
        ])
    );
}

// ---------------------------------------------------------------------------
// AR2: admission.
// ---------------------------------------------------------------------------

#[test]
fn ar2_a_far_declare_is_an_approach() {
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert!(!result.cached);
    assert_eq!(rig.host.executions(), 1);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );
    // Nothing was ordered or moved.
    rig.assert_authority();

    let entries = rig.entries();
    match entries.last().expect("the command record") {
        CaptureEntry::Command(record) => {
            assert_eq!(record.seq, 1);
            assert!(record.events.is_empty(), "{record:?}");
            assert_eq!(record.outcome, None);
            assert_eq!(record.history_start, record.history_end);
        }
        other => panic!("expected a command record, got {other:?}"),
    }

    // Control: the ally is refused as today.
    let mut ally = Rig::new(&arf());
    ally.bind_nav();
    let q = ally.bind_p();
    let before = state_of(&ally.host);
    let result = ally.declare(q, 1, 1, jx(), 2);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(ally.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut ally.host, &before);
    assert_eq!(ally.host.approach(a()), None);

    // Control: no mesh, refused as today.
    let mut bare = Rig::new(&arf());
    let q = bare.bind_p();
    let before = state_of(&bare.host);
    let result = bare.declare(q, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(bare.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut bare.host, &before);
    assert_eq!(bare.host.approach(a()), None);

    // Control: a v3 peer, refused as today.
    let mut v3 = Rig::new(&arf());
    v3.bind_nav();
    let q = v3.bind_q();
    let before = state_of(&v3.host);
    let result = v3.declare_v3(q, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(v3.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut v3.host, &before);
    assert_eq!(v3.host.approach(a()), None);
}

// ---------------------------------------------------------------------------
// AR3: walk, then strike.
// ---------------------------------------------------------------------------

#[test]
fn ar3_the_hero_walks_into_reach_and_strikes() {
    let (mut rig, _p) = approach_rig(&arf());

    // 50: out of reach, so the step routes the actor to the standoff point.
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();

    // 100 and 150: the route already ends in reach, so only the tick runs.
    rig.advance_tick(100);
    rig.advance_tick(150);

    // 200: in reach, so the step halts the walk and gives the order; the
    // tick resolves it.
    let report = rig.advance(200);
    assert!(report.ticked, "{report:?}");
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // 250: the one-shot order has ended, so the entry is dropped.
    rig.advance_tick(250);
    assert_eq!(rig.host.approach(a()), None);
}

// ---------------------------------------------------------------------------
// AR4: a repeating order follows the target.
// ---------------------------------------------------------------------------

#[test]
fn ar4_a_repeating_order_follows_the_target() {
    let (mut rig, _p) = approach_rig(&arr());

    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();
    rig.advance_tick(100);
    rig.advance_tick(150);
    let report = rig.advance(200);
    assert!(report.ticked, "{report:?}");
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // C steps away; the hero follows and the order keeps resolving.
    assert_eq!(rig.host.move_to(c(), m(1, 9)), Ok(None));
    rig.mirror_route_to(c(), m(1, 9), 0);
    rig.assert_authority();
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: true,
        },
    );
    let mut now = 200;
    for _ in 0..16 {
        now += 50;
        let report = rig.advance(now);
        assert!(report.ticked, "{report:?}");
        let mesh = m10();
        mirror_step(&mut rig.oracle, &mesh, &mut entries);
        rig.mirror_tick();
        rig.assert_authority();
        assert_eq!(
            rig.host.approach(a()),
            Some(ApproachIntent {
                ability: jx(),
                target: c()
            })
        );
    }

    let mut resolved = 0;
    for entry in rig.entries() {
        if let CaptureEntry::Host(record) = entry {
            for envelope in &record.events {
                if let HistoryEvent::ActionResolved { actor, target, .. } = envelope.payload {
                    if actor == a() && target == c() {
                        resolved += 1;
                    }
                }
            }
        }
    }
    assert!(resolved >= 2, "{resolved}");
}

// ---------------------------------------------------------------------------
// AR5: what ends an approach.
// ---------------------------------------------------------------------------

#[test]
fn ar5a_a_lane1_move_to_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    let bytes = lane1_move_to(&rig.host, p, 1, 1, (196608, 0, 196608));
    assert_eq!(
        rig.ingest_move(p, &bytes, 10),
        MoveAdmission::Admitted { seq: 1 }
    );
    let report = rig.advance(20);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route_to(a(), m(3, 3), 1);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
    // A never turns back: eight more ticking advances match the one route.
    let mut now = 20;
    for _ in 0..8 {
        now += 50;
        rig.advance_tick(now);
    }
}

#[test]
fn ar5b_a_lane1_halt_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    let bytes = lane1_halt(&rig.host, p, 1, 1);
    assert_eq!(
        rig.ingest_move(p, &bytes, 10),
        MoveAdmission::Admitted { seq: 1 }
    );
    let report = rig.advance(20);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5c_an_in_reach_order_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.place(a(), m(3, 2)).expect("places");
    rig.mirror_place(a(), m(3, 2));
    let result = rig.declare(p, 2, 1, jx(), 2);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jx(), b()));
    rig.assert_authority();
    assert_eq!(
        rig.oracle
            .world()
            .combatants()
            .get(a())
            .and_then(|s| s.order()),
        Some(StandingOrder {
            ability: jx(),
            target: b(),
            repeat: false,
        })
    );
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5d_a_new_approach_replaces_it() {
    let (mut rig, p) = approach_rig(&arf());
    let result = rig.declare(p, 2, 1, jv(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jv(),
            target: c()
        })
    );
    rig.assert_authority();
}

#[test]
fn ar5e_a_dead_target_ends_it() {
    let (mut rig, _p) = approach_rig(&ar());
    rig.host.place(c(), m(3, 2)).expect("places");
    rig.mirror_place(c(), m(3, 2));
    assert_eq!(rig.host.host_action(&use_ability(b(), jw(), c())), Ok(None));
    rig.mirror_perform(&use_ability(b(), jw(), c()));
    rig.assert_authority();
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: false,
        },
    );
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    let mesh = m10();
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
    // C died in that tick; the fight stays live (A and B are their own sides).
    assert!(rig
        .oracle
        .world()
        .combatants()
        .get(c())
        .is_some_and(|s| s.dead()));
    assert!(crpg_sim::fight_is_live(rig.oracle.world()));
    let report = rig.advance(100);
    assert!(report.ticked, "{report:?}");
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5f_a_dead_actor_ends_it() {
    let (mut rig, _p) = approach_rig(&ar());
    rig.host.place(a(), m(3, 2)).expect("places");
    rig.mirror_place(a(), m(3, 2));
    assert_eq!(rig.host.host_action(&use_ability(b(), jw(), a())), Ok(None));
    rig.mirror_perform(&use_ability(b(), jw(), a()));
    rig.assert_authority();
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: false,
        },
    );
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    let mesh = m10();
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
    let report = rig.advance(100);
    assert!(report.ticked, "{report:?}");
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5g_turning_turn_based_ends_it() {
    let (mut rig, _p) = approach_rig(&arf());
    assert_eq!(rig.host.request_mode(EncounterMode::TurnBased), Ok(()));
    assert_eq!(rig.oracle.request_mode(EncounterMode::TurnBased), Ok(()));
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: false,
        },
    );
    let mesh = m10();
    let mut now = 0;
    for _ in 0..4 {
        now += 50;
        let report = rig.advance(now);
        assert!(report.ticked, "{report:?}");
        mirror_step(&mut rig.oracle, &mesh, &mut entries);
        rig.mirror_tick();
        rig.assert_authority();
    }
    assert_eq!(
        rig.oracle.world().combat().expect("combat").mode,
        EncounterMode::TurnBased
    );
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );
    let report = rig.advance(250);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5h_losing_control_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.set_control(p, control(&[])).expect("sets");
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5i_unbinding_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.unbind_peer(p);
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

#[test]
fn ar5j_a_restore_has_none() {
    let (rig, _p) = approach_rig(&arf());
    let saved = rig.host.save_checkpoint().expect("saves");
    let loaded = load_checkpoint(&saved, 2, 0).expect("the save loads");
    assert_eq!(loaded.approach(a()), None);
}

// ---------------------------------------------------------------------------
// AR6: a new approach replaces the order; a re-click keeps the chase.
// ---------------------------------------------------------------------------

#[test]
fn ar6_a_new_approach_replaces_the_order() {
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    // An in-reach order on B first.
    rig.host.place(a(), m(3, 2)).expect("places");
    rig.mirror_place(a(), m(3, 2));
    let result = rig.declare(p, 1, 1, jx(), 2);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jx(), b()));
    rig.assert_authority();
    assert!(rig
        .oracle
        .world()
        .combatants()
        .get(a())
        .and_then(|s| s.order())
        .is_some());

    // A far declare replaces the order with the approach.
    rig.host.place(a(), m(1, 1)).expect("places");
    rig.mirror_place(a(), m(1, 1));
    let result = rig.declare(p, 2, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&CombatAction::Stop { actor: a() });
    rig.assert_authority();
    assert_eq!(
        rig.oracle
            .world()
            .combatants()
            .get(a())
            .and_then(|s| s.order()),
        None
    );
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // Control: AR3's re-click in reach marks the entry ordered, not removed.
    let (mut rig, p) = approach_rig(&ar_pool2());
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();
    rig.advance_tick(100);
    rig.advance_tick(150);
    let report = rig.advance(200);
    assert!(report.ticked, "{report:?}");
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.mirror_tick();
    rig.assert_authority();
    let result = rig.declare(p, 2, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.assert_authority();
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // The re-click marks the entry ordered: once its order is cleared (a
    // trusted `Stop`, not a lane-0 command), the next step drops it instead
    // of ordering again.
    assert_eq!(
        rig.host.host_action(&CombatAction::Stop { actor: a() }),
        Ok(None)
    );
    rig.mirror_perform(&CombatAction::Stop { actor: a() });
    rig.assert_authority();
    let report = rig.advance(250);
    assert!(report.ticked, "{report:?}");
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

// ---------------------------------------------------------------------------
// AR7: pause.
// ---------------------------------------------------------------------------

#[test]
fn ar7_paused() {
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.pause(10), Ok(()));
    rig.now = 20;
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // Paused: the step still routes, but nothing ticks.
    let report = rig.advance(50);
    assert!(!report.ticked, "{report:?}");
    assert_eq!(report.paused, Some(PauseReason::Operator));
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.assert_authority();

    assert_eq!(rig.host.unpause(60), Ok(()));
    rig.advance_tick(100);
}

// ---------------------------------------------------------------------------
// AR9: an earlier floor click does not end the approach.
// ---------------------------------------------------------------------------

#[test]
fn ar9_an_earlier_floor_click_does_not_end_the_approach() {
    // The floor click is admitted before the approach: its slot takes order
    // 0, then the far declare stores the entry with `moves_from` 1.
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    let bytes = lane1_move_to(&rig.host, p, 1, 1, (65536, 0, 196608));
    assert_eq!(
        rig.ingest_move(p, &bytes, 10),
        MoveAdmission::Admitted { seq: 1 }
    );
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // The window decides the earlier move (order 0 < the entry's 1), so the
    // approach stays and the step routes the walk over it.
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route_to(a(), m(1, 3), 1);
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );

    // Control: the same move submitted after the declare (order 0 >= the
    // entry's 0) ends the approach; nothing routes the walk.
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    let bytes = lane1_move_to(&rig.host, p, 1, 1, (65536, 0, 196608));
    assert_eq!(
        rig.ingest_move(p, &bytes, 10),
        MoveAdmission::Admitted { seq: 1 }
    );
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route_to(a(), m(1, 3), 1);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

// ---------------------------------------------------------------------------
// Mutant closures (T166b fix A).
// ---------------------------------------------------------------------------

/// B-1: a clocked turn-based encounter lists no twin.
#[test]
fn ar1_approach_orders_need_a_real_time_fight() {
    let mut value = movement_edits(tb3c_value());
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));
}

/// B-1: the clock cap excludes `elapsed == RT_CLOCK_MAX`.
#[test]
fn ar1_approach_orders_stop_at_the_clock_cap() {
    let mut value = ar();
    value["world"]["combat"]["clock"]["elapsed"] = json!(crpg_sim::RT_CLOCK_MAX);
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));
}

/// B-1: a present grant without `action_actor` lists no twin.
#[test]
fn ar1_approach_orders_need_the_action_actor_grant() {
    let mut rig = Rig::new(&arf());
    rig.bind_nav();
    let mut grants = full_grants(&[a(), b(), c()]);
    for entry in &mut grants.entities {
        if entry.entity == a() {
            entry.action_actor = false;
        }
    }
    let p = rig
        .host
        .bind_v4_peer(control(&[a()]), grants, facts(), r1(), rig.now)
        .expect("binds");
    assert_eq!(rig.host.replica_id(p, a()), Ok(Some(n(1))));
    assert_eq!(rig.host.replica_id(p, c()), Ok(Some(n(3))));
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));
}

/// B-1: more than `MAX_LEGAL_ACTIONS` twins is the bound's `Invariant`.
#[test]
fn ar1_approach_orders_respect_their_bound() {
    // `arf` has one opposed target (C), so 4,097 abilities give exactly
    // 4,097 candidates: `== MAX_LEGAL_ACTIONS` refuses the last one.
    let mut value = arf();
    let template = value["world"]["combat"]["definition"]["abilities"][0].clone();
    let mut abilities = vec![template.clone()];
    for index in 0_u64..4096 {
        let mut ability = template.clone();
        ability["ability"] = json!(Ulid::from_u128(0x0040_0000 + u128::from(index)).to_string());
        ability["outcome_table"]["id"] =
            json!(Ulid::from_u128(0x0050_0000 + u128::from(index)).to_string());
        abilities.push(ability);
    }
    value["world"]["combat"]["definition"]["abilities"] = Value::Array(abilities);
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(
        rig.host.approach_orders(p),
        Err(HostError::Invariant("approach options exceed their bound"))
    );
}

/// B-2: a target without a mover is neither listed nor declared.
#[test]
fn ar1_approach_orders_need_a_target_mover() {
    let mut value = arf();
    value["world"]["movers"]
        .as_array_mut()
        .expect("movers")
        .retain(|entry| entry[0]["index"].as_u64() != Some(2));
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.replica_id(p, c()), Ok(Some(n(3))));
    assert_eq!(rig.host.approach_orders(p), Ok(vec![]));

    let before = state_of(&rig.host);
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);
    assert_eq!(rig.host.approach(a()), None);
}

/// B-3: a far declare in a clocked turn-based encounter is refused.
#[test]
fn ar2_a_far_declare_needs_a_real_time_fight() {
    let mut value = movement_edits(tb3c_value());
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    let before = state_of(&rig.host);
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);
    assert_eq!(rig.host.approach(a()), None);
}

/// B-3: the admission window excludes `elapsed == RT_CLOCK_MAX`.
#[test]
fn ar2_a_far_declare_stops_at_the_clock_cap() {
    let mut value = ar();
    value["world"]["combat"]["clock"]["elapsed"] = json!(crpg_sim::RT_CLOCK_MAX);
    let mut rig = Rig::new(&value);
    rig.bind_nav();
    let p = rig.bind_p();
    let before = state_of(&rig.host);
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);
    assert_eq!(rig.host.approach(a()), None);
}

/// B-4 (a): the same ability on another target ends it at once.
#[test]
fn ar5c_a_same_ability_other_target_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.place(a(), m(3, 2)).expect("places");
    rig.mirror_place(a(), m(3, 2));
    let result = rig.declare(p, 2, 1, jx(), 2);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jx(), b()));
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

/// B-4 (a): another ability on the same target ends it at once.
#[test]
fn ar5c_a_same_target_other_ability_ends_it() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.place(a(), m(1, 4)).expect("places");
    rig.mirror_place(a(), m(1, 4));
    let result = rig.declare(p, 2, 1, jw(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jw(), c()));
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

/// B-5: the lane-1 window decides first, so an in-reach mover is not
/// ordered by the step in the same `advance`.
#[test]
fn ar5k_a_lane1_move_in_reach_is_decided_before_the_step() {
    let (mut rig, p) = approach_rig(&arf());
    rig.host.place(a(), m(1, 4)).expect("places");
    rig.mirror_place(a(), m(1, 4));
    let bytes = lane1_move_to(&rig.host, p, 1, 1, (196608, 0, 196608));
    assert_eq!(
        rig.ingest_move(p, &bytes, 10),
        MoveAdmission::Admitted { seq: 1 }
    );
    let report = rig.advance(20);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route_to(a(), m(3, 3), 1);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

/// B-5 S1(i): an unordered entry in a clocked turn-based encounter is
/// dropped by the mode test alone.
#[test]
fn ar5g_an_unordered_entry_after_the_switch_ends_it() {
    let (mut rig, _p) = approach_rig(&arf());
    rig.host.place(c(), m(1, 9)).expect("places");
    rig.mirror_place(c(), m(1, 9));
    assert_eq!(rig.host.request_mode(EncounterMode::TurnBased), Ok(()));
    assert_eq!(rig.oracle.request_mode(EncounterMode::TurnBased), Ok(()));
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: false,
        },
    );
    let mesh = m10();
    let mut now = 0;
    for _ in 0..4 {
        now += 50;
        let report = rig.advance(now);
        assert!(report.ticked, "{report:?}");
        mirror_step(&mut rig.oracle, &mesh, &mut entries);
        rig.mirror_tick();
        rig.assert_authority();
        assert_eq!(
            rig.host.approach(a()),
            Some(ApproachIntent {
                ability: jx(),
                target: c()
            })
        );
    }
    assert_eq!(
        rig.oracle.world().combat().expect("combat").mode,
        EncounterMode::TurnBased
    );
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c()
        })
    );
    let report = rig.advance(250);
    assert!(report.ticked, "{report:?}");
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(rig.host.approach(a()), None);
}

/// B-5 S2: a still-routed mover that comes into reach is halted before the
/// order, so only the order moves it.
#[test]
fn ar5l_a_still_routed_mover_is_halted_in_reach() {
    let (mut rig, _p) = approach_rig(&arf());
    let report = rig.advance(50);
    assert!(report.ticked, "{report:?}");
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();
    // C steps into reach while A's route still has 1.5 m left.
    rig.host.place(c(), m(1, 3)).expect("places");
    rig.mirror_place(c(), m(1, 3));
    let mut entries = std::collections::BTreeMap::new();
    entries.insert(
        a(),
        MirrorApproach {
            ability: jx(),
            target: c(),
            ordered: false,
        },
    );
    let report = rig.advance(100);
    assert!(report.ticked, "{report:?}");
    let mesh = m10();
    mirror_step(&mut rig.oracle, &mesh, &mut entries);
    rig.mirror_tick();
    rig.assert_authority();
}

// ---------------------------------------------------------------------------
// AR8: parity with the AI.
// ---------------------------------------------------------------------------

#[test]
fn ar8_parity_with_the_ai() {
    let sides = split(&[(a(), 0), (c(), 1)]);
    for value in [ai3rt_value(), ai3_value()] {
        let mut oracle = history_of(&value);
        oracle
            .bind_nav(r(&m10()))
            .expect("the mirror binds the revision");
        oracle
            .acknowledge(oracle.last_sequence())
            .expect("acknowledges");
        let before = state_hash(oracle.world());
        assert_eq!(
            crpg_ai::decide(oracle.world(), a(), &sides, Some(&m10())),
            Ok(Decision::Move {
                target: c(),
                destination: d()
            })
        );
        assert_eq!(
            crpg_ai::approach_destination(oracle.world(), a(), jv(), c(), Some(&m10())),
            Some(d())
        );
        // Both reads are inert.
        assert_eq!(state_hash(oracle.world()), before);
        if oracle.world().combat().expect("combat").mode == EncounterMode::RealTime {
            let walk = crpg_ai::host_route(&m10(), oracle.world(), a(), d()).expect("routes");
            oracle.set_route(a(), walk).expect("sets");
            oracle
                .acknowledge(oracle.last_sequence())
                .expect("acknowledges");
            let routed = state_hash(oracle.world());
            assert_eq!(
                crpg_ai::decide(oracle.world(), a(), &sides, Some(&m10())),
                Ok(Decision::Hold)
            );
            assert_eq!(
                crpg_ai::approach_destination(oracle.world(), a(), jv(), c(), Some(&m10())),
                None
            );
            assert_eq!(state_hash(oracle.world()), routed);
        }
    }
}
