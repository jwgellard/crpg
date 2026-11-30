//! T166e acceptance suite (`tasks/T166.md`, tests AT1 to AT5): walking into
//! reach in turn-based play — `approach_intents`, the turn-based admission
//! (one `DeclareMove`, then the strike as a host action), and the retry cache,
//! public API only.
//!
//! Oracles are independent of the host: a test-owned mirror `HistoryWorld`
//! loaded from the same JSON (each case gets its own copy, so a host and its
//! mirror never share state) and driven with the same public sim calls, and
//! hand-written expected lists. Every `DeclareMove` is mirrored through
//! `perform_move` with the route the host itself plans (tag `RouteTag(seq)`),
//! and every followed strike through `perform_action`; after each the
//! authority hashes are compared.
//!
//! The fixture is `tests/fixtures/three_combatants.json` as saved-game JSON,
//! edited in memory (no new fixture file). `at` is `MV3` with every ability at
//! range 98,304 and both pools at max 2 (A at (1,1), B at (3,1), C at (1,5);
//! B is 2 m away and C 4 m, both out of reach), `atf` adds A and B on `F1` and
//! C on `F2`, `at1` keeps the ranges at pool max 1, and `ats` gives A a 1 m
//! mover step. `atfr` is `atf`'s sides in real time with pool max 2 and a
//! one-tick round, so a switch to turn-based play lands with an open
//! real-time approach entry.

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_nav::{bake_box, NavMesh, NavRect};
use crpg_net::codec_v3;
use crpg_net::codec_v4;
use crpg_net::facts_v3::EncounterGrants;
use crpg_net::protocol::{IntentBody, NetId, ReceiptStatus, RejectionCode, LANE_COMBAT};
use crpg_net::protocol_transfer::{TransferId, TransferUp};
use crpg_net::protocol_v3::{
    DeltaOp as DeltaOpV3, IntentBody as IntentBodyV3, IntentFrame as IntentFrameV3, PauseRights,
    ReceiptStatus as ReceiptV3,
};
use crpg_net::protocol_v4::{
    DeltaOp, IntentBody as IntentBodyV4, IntentFrame as IntentFrameV4, Point,
};
use crpg_net::transfer_v3;
use crpg_server::capture::CaptureEntry;
use crpg_server::host::{
    AdmissionResult, ApproachIntent, ControlGrant, DeliveryEntry, DisclosureGrants,
    EntityDisclosure, EntityFactGrant, FactGrants, Host, HostConfig, HostError, IngestDisposition,
    LegalIntent, PeerHandle, ProtocolSelection, TransferDisposition, DEFAULT_HOST_GRANTS,
};
use crpg_sim::{
    history_hash, CombatAction, CombatError, EncounterMode, HistoryEvent, HistoryWorld, MoveRoute,
    NavRevision, RouteTag,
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

/// `M10`: the 10 m square that holds the fixture's three movers.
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

/// `ar`: `MV3rt` with every ability at range 98,304 (the real-time control).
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

/// The range-and-pool edits shared by every `AT` fixture (`host_ai.rs`).
fn range_and_pool(mut value: Value, pool_max: u32) -> Value {
    for ability in value["world"]["combat"]["definition"]["abilities"]
        .as_array_mut()
        .expect("abilities")
    {
        ability["range"] = json!(98304);
    }
    value["world"]["combat"]["definition"]["pool_max"] = json!(pool_max);
    value["world"]["combat"]["definition"]["pools"][0]["max"] = json!(pool_max);
    for combatant in value["world"]["combatants"]
        .as_array_mut()
        .expect("combatants")
    {
        combatant[1]["action_pool"]["max"] = json!(pool_max);
        combatant[1]["action_pool"]["current"] = json!(pool_max);
    }
    value
}

/// `AT`: `MV3` with every ability at range 98,304 and both pools at max 2.
fn at() -> Value {
    range_and_pool(mv3_value(), 2)
}

/// `ATF`: `AT` with A and B on `F1` and C on `F2`.
fn atf() -> Value {
    let mut value = at();
    value["world"]["combatants"][0][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][1][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][2][1]["faction"] = json!(f2().to_string());
    value
}

/// `AT1`: `MV3` with every ability at range 98,304 and both pools at max 1.
fn at1() -> Value {
    range_and_pool(mv3_value(), 1)
}

/// `ATS`: `AT` with A's mover step at 1 m.
fn ats() -> Value {
    let mut value = at();
    value["world"]["movers"][0][1]["step"] = json!(65536);
    value
}

/// `ATFR`: the real-time twin of `ATF` with both pools at max 2 and a
/// one-tick round, so a pending switch to turn-based play applies on the
/// first `advance` and a real-time approach entry is still open when the
/// first turn-based declaration arrives.
fn atfr() -> Value {
    let mut value = range_and_pool(mv3rt_value(), 2);
    value["world"]["combat"]["clock"] = json!({"round_ticks": 1, "elapsed": 0});
    value["world"]["combatants"][0][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][1][1]["faction"] = json!(f1().to_string());
    value["world"]["combatants"][2][1]["faction"] = json!(f2().to_string());
    value
}

/// `AI3`: `MOVEMENT_EDITS(TB3)` with every ability at range 98,304 and pool
/// `JY` at max 2 (`host_ai.rs`, copied; `at()` is the same fixture and reads
/// this helper).
#[allow(dead_code)]
fn ai3_value() -> Value {
    range_and_pool(movement_edits(tb3_value()), 2)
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

fn end_turn(actor: NetId) -> LegalIntent {
    LegalIntent {
        actor,
        body: IntentBody::EndTurn,
    }
}

fn use_ability(actor: EntityId, ability: Ulid, target: EntityId) -> CombatAction {
    CombatAction::UseAbility {
        actor,
        ability,
        target,
    }
}

fn receipt(epoch: [u8; 16], seq: u64, processed_tick: u64, status: ReceiptV3) -> DeltaOpV3 {
    DeltaOpV3::Receipt {
        epoch,
        lane: LANE_COMBAT,
        seq,
        processed_tick,
        status,
    }
}

fn moved(entity: u64, points: &[(i32, i32, i32)]) -> DeltaOp {
    DeltaOp::Moved {
        entity: n(entity),
        points: points.iter().map(|(x, y, z)| pt(*x, *y, *z)).collect(),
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

    /// The mirror's `perform_move` on the given points, tagged `tag`.
    fn mirror_move(&mut self, actor: EntityId, points: &[[Fx16_16; 3]], tag: u64) {
        let route = route(&m10(), tag, points);
        self.oracle
            .perform_move(actor, &route)
            .expect("the mirror moves");
        self.mirror_ack();
    }

    /// The mirror's `set_route` on the given points, tagged `tag` (a host
    /// `move_to` route, which journals nothing).
    fn mirror_route(&mut self, actor: EntityId, points: &[[Fx16_16; 3]], tag: u64) {
        let route = route(&m10(), tag, points);
        self.oracle
            .set_route(actor, route)
            .expect("the mirror sets the route");
        self.mirror_ack();
    }

    /// The mirror's tick.
    fn mirror_tick(&mut self) {
        self.oracle.tick().expect("the mirror ticks");
        self.mirror_ack();
    }

    fn mirror_perform(&mut self, action: &CombatAction) {
        self.oracle
            .perform_action(action)
            .expect("the mirror performs");
        self.mirror_ack();
    }

    fn mirror_place(&mut self, entity: EntityId, position: [Fx16_16; 3]) {
        self.oracle
            .place(entity, position)
            .expect("the mirror places");
        self.mirror_ack();
    }

    fn assert_authority(&self) {
        assert_eq!(self.host.authority_hash(), history_hash(&self.oracle));
    }

    /// `P`: the v4 session under test, controlling `[A]`; its bind page is
    /// drained and its snapshot published, so later pages are not throttled.
    fn bind_p(&mut self) -> PeerHandle {
        self.bind_p_with(full_grants(&[a(), b(), c()]))
    }

    /// `bind_p` under `grants` (a narrower grant list, or one flag withheld).
    fn bind_p_with(&mut self, grants: DisclosureGrants) -> PeerHandle {
        let peer = self
            .host
            .bind_v4_peer(control(&[a()]), grants, facts(), r1(), self.now)
            .expect("binds");
        self.drain(peer);
        let transfer = self
            .host
            .transfer_state(peer)
            .expect("bound")
            .expect("a snapshot session")
            .in_flight
            .expect("the bind staged a transfer");
        let bytes = transfer_v3::encode_up(&TransferUp::Published {
            epoch: self.epoch(peer),
            transfer: TransferId::new(transfer).expect("a staged transfer is nonzero"),
        })
        .expect("encodes");
        assert_eq!(
            self.host.ingest_transfer(peer, &bytes, self.now),
            Ok(TransferDisposition::Published)
        );
        peer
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
        let bytes = v4_intent(
            &self.host,
            peer,
            seq,
            actor,
            IntentBodyV4::DeclareAction {
                ability,
                target: n(target),
            },
        );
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

    /// Takes and acknowledges every delivery entry `peer` holds.
    fn drain(&mut self, peer: PeerHandle) -> Vec<DeliveryEntry> {
        let entries = self.host.take_delivery_entries(peer).expect("bound");
        if let Some(last) = entries.last() {
            self.host
                .acknowledge_delivery(peer, last.ordinal)
                .expect("acks");
        }
        entries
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

fn v4_intent(host: &Host, peer: PeerHandle, seq: u64, actor: u64, body: IntentBodyV4) -> Vec<u8> {
    codec_v4::encode_intent(&IntentFrameV4 {
        epoch: host.epoch(peer).expect("bound"),
        lane: LANE_COMBAT,
        seq,
        observed_tick: host.server_tick(),
        actor: n(actor),
        body,
    })
    .expect("encodes")
}

/// Every delta op a drained v4 entry carries.
fn ops_of(entries: &[DeliveryEntry]) -> Vec<DeltaOp> {
    entries
        .iter()
        .flat_map(|entry| {
            codec_v4::decode_delta(&entry.bytes)
                .expect("a v4 delta")
                .ops
        })
        .collect()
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

/// AT2's approach on a fresh rig: `atf`, nav, P, and one far `JX`→C declare.
fn approach_rig(value: &Value) -> (Rig, PeerHandle) {
    let mut rig = Rig::new(value);
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    (rig, p)
}

// ---------------------------------------------------------------------------
// AT1: the list.
// ---------------------------------------------------------------------------

#[test]
fn at1_approach_intents_list_the_heads_far_opponents() {
    // (a) `at`: no factions, so B and C are both opposed; six entries,
    // ability-major, while `legal_intents` stays the turn-head list.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.replica_id(p, a()), Ok(Some(n(1))));
    assert_eq!(rig.host.replica_id(p, b()), Ok(Some(n(2))));
    assert_eq!(rig.host.replica_id(p, c()), Ok(Some(n(3))));
    assert_eq!(
        rig.host.approach_intents(p),
        Ok(vec![
            li(n(1), jv(), n(2)),
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(2)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(2)),
            li(n(1), jx(), n(3)),
        ])
    );
    assert_eq!(rig.host.legal_intents(p), Ok(vec![end_turn(n(1))]));

    // (b) `at1`: the turn cannot walk and still pay, so nothing.
    let mut rig = Rig::new(&at1());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));

    // (c) `atf`: B is an ally, so only C is a walk-up target.
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(
        rig.host.approach_intents(p),
        Ok(vec![
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(3)),
        ])
    );

    // (d) a peer controlling only B: the head is A, so nothing.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let q = rig
        .host
        .bind_v4_peer(
            control(&[b()]),
            full_grants(&[a(), b(), c()]),
            facts(),
            r1(),
            rig.now,
        )
        .expect("binds");
    assert_eq!(rig.host.approach_intents(q), Ok(vec![]));

    // (e) `ar` (real time): nothing.
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));

    // (f) no navmesh: nothing.
    let mut rig = Rig::new(&at());
    let p = rig.bind_p();
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));

    // (g) a v3 peer: nothing.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let q = rig.bind_q();
    assert_eq!(rig.host.approach_intents(q), Ok(vec![]));

    // (h) an unbound handle, then a closed host.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let p = rig.bind_p();
    let gone = rig
        .host
        .bind_peer(control(&[]), full_grants(&[a()]), rig.now)
        .expect("binds");
    rig.host.unbind_peer(gone);
    assert_eq!(rig.host.approach_intents(gone), Err(HostError::UnknownPeer));
    rig.host.shutdown();
    assert_eq!(rig.host.approach_intents(p), Err(HostError::Closed));
}

/// AT1's grant gate (E-1): the head must be granted `present` and
/// `action_actor`, and its grant is the session's own, so a session whose
/// grant withholds either flag is offered nothing.
#[test]
fn at1_a_head_grant_without_present_or_action_actor_lists_nothing() {
    // (i) the head's grant withholds `present`.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let mut grants = full_grants(&[a(), b(), c()]);
    grants.entities[0].present = false;
    let p = rig.bind_p_with(grants);
    assert_eq!(rig.host.replica_id(p, a()), Ok(None));
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));

    // (ii) the head's grant withholds `action_actor`.
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let mut grants = full_grants(&[a(), b(), c()]);
    grants.entities[0].action_actor = false;
    let p = rig.bind_p_with(grants);
    assert_eq!(rig.host.replica_id(p, a()), Ok(Some(n(1))));
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));
}

/// AT1's `legal_body` filter (E-1): a target whose grant withholds
/// `action_target` is skipped, and the later targets are still listed.
#[test]
fn at1_a_withheld_target_grant_skips_only_that_target() {
    let mut rig = Rig::new(&at());
    rig.bind_nav();
    let mut grants = full_grants(&[a(), b(), c()]);
    grants.entities[1].action_target = false;
    let p = rig.bind_p_with(grants);
    // B still has a replica id; only its action-target grant is withheld.
    assert_eq!(rig.host.replica_id(p, b()), Ok(Some(n(2))));
    assert_eq!(
        rig.host.approach_intents(p),
        Ok(vec![
            li(n(1), jv(), n(3)),
            li(n(1), jw(), n(3)),
            li(n(1), jx(), n(3)),
        ])
    );
}

// ---------------------------------------------------------------------------
// AT2: one click walks and strikes.
// ---------------------------------------------------------------------------

#[test]
fn at2_one_click_walks_and_strikes() {
    let (mut rig, p) = approach_rig(&atf());
    assert_eq!(rig.host.executions(), 1);
    rig.mirror_move(a(), &[m(1, 1), d()], 1);
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.assert_authority();

    // The command record: one `Moved` to the standoff point, no outcome.
    let entries = rig.entries();
    assert_eq!(entries.len(), 2, "{entries:?}");
    match &entries[0] {
        CaptureEntry::Command(record) => {
            assert_eq!(record.seq, 1);
            assert_eq!(record.outcome, None);
            assert_eq!(record.events.len(), 1, "{record:?}");
            assert_eq!(
                record.events[0].payload,
                HistoryEvent::Moved {
                    entity: a(),
                    points: vec![m(1, 1), d()],
                }
            );
        }
        other => panic!("expected the command record, got {other:?}"),
    }
    // Then one host record, whose first event is A's strike on C.
    match &entries[1] {
        CaptureEntry::Host(record) => {
            assert!(
                matches!(
                    record.events.first().map(|envelope| &envelope.payload),
                    Some(HistoryEvent::ActionResolved { actor, target, .. })
                        if *actor == a() && *target == c()
                ),
                "{record:?}"
            );
        }
        other => panic!("expected the follow-through host record, got {other:?}"),
    }

    // P's delivery: the `Applied` receipt and the `Moved` notice.
    let epoch_p = rig.epoch(p);
    let ops = ops_of(&rig.drain(p));
    assert!(
        ops.contains(&DeltaOp::V3(receipt(epoch_p, 1, 0, ReceiptV3::Applied))),
        "{ops:?}"
    );
    assert!(
        ops.contains(&moved(1, &[(65536, 0, 65536), (65536, 0, 229440)])),
        "{ops:?}"
    );

    // The strike ended the turn, so B is the head and nothing is offered.
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));
}

// ---------------------------------------------------------------------------
// AT3: a short walk stops.
// ---------------------------------------------------------------------------

#[test]
fn at3_a_short_walk_stops() {
    let mut rig = Rig::new(&ats());
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_move(a(), &[m(1, 1), m(1, 2)], 1);
    rig.assert_authority();

    // No host record follows: the walk fell short, so nothing was ordered.
    let entries = rig.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(matches!(entries[0], CaptureEntry::Command(_)));
    // A still holds the turn, and the next step cannot afford another walk.
    assert_eq!(rig.host.awaiting_orders(), vec![a()]);
    assert_eq!(rig.host.legal_intents(p), Ok(vec![end_turn(n(1))]));
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));
}

// ---------------------------------------------------------------------------
// AT4: refusals stay today's.
// ---------------------------------------------------------------------------

#[test]
fn at4_refusals_stay_todays() {
    // (i) `at1`: the turn cannot walk and still pay.
    let mut rig = Rig::new(&at1());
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

    // (ii) `atf` against the ally B.
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let p = rig.bind_p();
    let before = state_of(&rig.host);
    let result = rig.declare(p, 1, 1, jx(), 2);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);

    // (iii) no navmesh.
    let mut rig = Rig::new(&atf());
    let p = rig.bind_p();
    let before = state_of(&rig.host);
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);

    // (iv) a v3 peer.
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let q = rig.bind_q();
    let before = state_of(&rig.host);
    let result = rig.declare_v3(q, 1, 1, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert_eq!(rig.host.last_combat_error(), Some(CombatError::OutOfRange));
    assert_unchanged(&mut rig.host, &before);

    // (v) a peer controlling B declares out of turn: today's `OutOfTurn`.
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let q = rig
        .host
        .bind_v4_peer(
            control(&[b()]),
            full_grants(&[a(), b(), c()]),
            facts(),
            r1(),
            rig.now,
        )
        .expect("binds");
    rig.drain(q);
    let before = state_of(&rig.host);
    let result = rig.declare(q, 1, 2, jx(), 3);
    assert_eq!(
        result.status,
        ReceiptStatus::Rejected(RejectionCode::IllegalAction)
    );
    assert!(matches!(
        rig.host.last_combat_error(),
        Some(CombatError::OutOfTurn { .. })
    ));
    assert_unchanged(&mut rig.host, &before);

    // (vi) control: in reach, the declare is today's plain strike.
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let p = rig.bind_p();
    rig.host.place(a(), m(1, 4)).expect("places");
    rig.mirror_place(a(), m(1, 4));
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.assert_authority();
    let entries = rig.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    match &entries[0] {
        CaptureEntry::Command(record) => {
            assert!(
                record
                    .events
                    .iter()
                    .all(|envelope| !matches!(envelope.payload, HistoryEvent::Moved { .. })),
                "{record:?}"
            );
        }
        other => panic!("expected the command record, got {other:?}"),
    }
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));
}

/// AT4 in real time (E-3): an out-of-reach declare in a real-time encounter
/// is B-3's approach, never the turn-based move-then-strike class.
#[test]
fn at4_a_real_time_far_declare_is_not_the_turn_based_class() {
    let mut rig = Rig::new(&ar());
    rig.bind_nav();
    let p = rig.bind_p();
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(rig.host.executions(), 1);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c(),
        })
    );
    // Nothing moved or struck at admission: an approach is zero events.
    let entries = rig.entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    match &entries[0] {
        CaptureEntry::Command(record) => {
            assert_eq!(record.outcome, None);
            assert!(record.events.is_empty(), "{record:?}");
        }
        other => panic!("expected the command record, got {other:?}"),
    }
    // A real-time encounter has no head, so the turn-based list is empty too.
    assert_eq!(rig.host.approach_intents(p), Ok(vec![]));
    rig.assert_authority();
}

/// E-3's explicit entry removal: a real-time approach entry left at the
/// switch to turn-based play is removed by the first turn-based declaration.
#[test]
fn at4_a_turn_based_declare_removes_a_left_real_time_entry() {
    let mut rig = Rig::new(&atfr());
    rig.bind_nav();
    let p = rig.bind_p();
    // A real-time approach on C, still open.
    let result = rig.declare(p, 1, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c(),
        })
    );
    // Ask for turn-based play; the one-tick round applies it on the next
    // advance's tick, after that call's approach step.
    assert_eq!(rig.host.request_mode(EncounterMode::TurnBased), Ok(()));
    assert_eq!(rig.oracle.request_mode(EncounterMode::TurnBased), Ok(()));
    let report = rig.host.advance(50).expect("advances");
    assert!(report.ticked, "{report:?}");
    rig.now = 50;
    // That step walks A toward C (a zero-event `move_to`); the tick then
    // switches and stops it.
    rig.mirror_route(a(), &[m(1, 1), d()], 0);
    rig.mirror_tick();
    rig.assert_authority();
    assert_eq!(
        rig.oracle.world().combat().expect("combat").mode,
        EncounterMode::TurnBased
    );
    assert_eq!(
        rig.host.approach(a()),
        Some(ApproachIntent {
            ability: jx(),
            target: c(),
        })
    );

    // The turn-based declare walks and strikes, and removes the entry.
    let result = rig.declare(p, 2, 1, jx(), 3);
    assert_eq!(result.status, ReceiptStatus::Applied);
    rig.mirror_move(a(), &[m(1, 1), d()], 2);
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.assert_authority();
    let entries = rig.entries();
    assert_eq!(entries.len(), 4, "{entries:?}");
    match &entries[2] {
        CaptureEntry::Command(record) => {
            assert_eq!(record.seq, 2);
            assert_eq!(record.events.len(), 1, "{record:?}");
            assert_eq!(
                record.events[0].payload,
                HistoryEvent::Moved {
                    entity: a(),
                    points: vec![m(1, 1), d()],
                }
            );
        }
        other => panic!("expected the command record, got {other:?}"),
    }
    match &entries[3] {
        CaptureEntry::Host(record) => {
            assert!(
                matches!(
                    record.events.first().map(|envelope| &envelope.payload),
                    Some(HistoryEvent::ActionResolved { actor, target, .. })
                        if *actor == a() && *target == c()
                ),
                "{record:?}"
            );
        }
        other => panic!("expected the follow-through host record, got {other:?}"),
    }
    assert_eq!(rig.host.approach(a()), None);
}

// ---------------------------------------------------------------------------
// AT5: a retry hits the cache.
// ---------------------------------------------------------------------------

#[test]
fn at5_a_retry_hits_the_cache() {
    let mut rig = Rig::new(&atf());
    rig.bind_nav();
    let p = rig.bind_p();
    let bytes = v4_intent(
        &rig.host,
        p,
        1,
        1,
        IntentBodyV4::DeclareAction {
            ability: jx(),
            target: n(3),
        },
    );
    let result = rig.send(p, &bytes);
    assert_eq!(result.status, ReceiptStatus::Applied);
    assert!(!result.cached);
    rig.mirror_move(a(), &[m(1, 1), d()], 1);
    rig.mirror_perform(&use_ability(a(), jx(), c()));
    rig.assert_authority();
    assert_eq!(rig.host.executions(), 1);
    let hash = rig.host.authority_hash();

    let again = rig.send(p, &bytes);
    assert_eq!(again.status, ReceiptStatus::Applied);
    assert!(again.cached);
    assert_eq!(rig.host.executions(), 1);
    assert_eq!(rig.host.authority_hash(), hash);
}
