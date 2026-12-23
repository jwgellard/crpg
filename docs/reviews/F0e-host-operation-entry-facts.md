# T195-facts — F0e "host: one operation entry" fact pack

Base: `4de181caf443e782ff16cb20f81cbe0d8baceabb` (`mgr/session-130-batch`, commit date 2026-12-23 16:27:20 +0800; `git rev-parse HEAD`).
Date: 2026-12-23 (UTC).
Scope: ADR-0039 row F0e (`docs/adr/0039-crpg-range-and-scope.md:1806`), decisions A1.3 (`docs/adr/0039-crpg-range-and-scope.md:614`), A1.5 (`:655`), A1.9 (`:730`), tests AT1 (`:1931`), AT3 (`:1934`), AT20 (`:1956`), and the host code as it is on this base only. The sim side (F0b/T182) is not on this base; no sim code is described except the `crpg-sim` signatures the host calls.

## 1. File inventory (`wc -l` of every file under `crates/crpg-server/src/`, recursive, tests children included)

```text
   491 crates/crpg-server/src/capture.rs
   821 crates/crpg-server/src/checkpoint.rs
  1220 crates/crpg-server/src/host.rs
   477 crates/crpg-server/src/host/accept.rs
   829 crates/crpg-server/src/host/admission.rs
   495 crates/crpg-server/src/host/ai.rs
   315 crates/crpg-server/src/host/approach.rs
   513 crates/crpg-server/src/host/bindings.rs
   124 crates/crpg-server/src/host/delivery.rs
   273 crates/crpg-server/src/host/frames.rs
   162 crates/crpg-server/src/host/grants.rs
   543 crates/crpg-server/src/host/lane1.rs
   202 crates/crpg-server/src/host/movement.rs
   366 crates/crpg-server/src/host/ops.rs
   292 crates/crpg-server/src/host/pacing.rs
   118 crates/crpg-server/src/host/pages.rs
   271 crates/crpg-server/src/host/peer_view.rs
   140 crates/crpg-server/src/host/read.rs
   159 crates/crpg-server/src/host/receipts.rs
   518 crates/crpg-server/src/host/reconnect.rs
   102 crates/crpg-server/src/host/records.rs
   926 crates/crpg-server/src/host/replication.rs
   203 crates/crpg-server/src/host/resolve.rs
    53 crates/crpg-server/src/host/tests/g00_basics.rs
   228 crates/crpg-server/src/host/tests/g01_session_defence.rs
    60 crates/crpg-server/src/host/tests/g02_read_api.rs
   398 crates/crpg-server/src/host/tests/g03_host_records.rs
   286 crates/crpg-server/src/host/tests/g04_event_pages.rs
   631 crates/crpg-server/src/host/tests/g05_v3_outbox.rs
   215 crates/crpg-server/src/host/tests/g06_v3_survivors.rs
   481 crates/crpg-server/src/host/tests/g07_v3_codes_fencing.rs
   303 crates/crpg-server/src/host/tests/g08_v3_review_survivors.rs
    91 crates/crpg-server/src/host/tests/g09_throttle.rs
   536 crates/crpg-server/src/host/tests/g10_throttle_survivors.rs
   317 crates/crpg-server/src/host/tests/g11_move_gaps.rs
    95 crates/crpg-server/src/host/tests/g12_plan_v4_stage.rs
   328 crates/crpg-server/src/host/tests/g13_plan_v4_survivors.rs
   366 crates/crpg-server/src/host/tests/g14_samples_egress.rs
   278 crates/crpg-server/src/host/tests/g15_move_survivors.rs
   133 crates/crpg-server/src/host/tests/g16_grace_a.rs
   308 crates/crpg-server/src/host/tests/g17_grace_b.rs
   557 crates/crpg-server/src/host/tests/g18_move_round_survivors.rs
   204 crates/crpg-server/src/host/tests/g19_lane1_reset.rs
    71 crates/crpg-server/src/host/tests/mod.rs
   180 crates/crpg-server/src/host/transfer.rs
   522 crates/crpg-server/src/host_v3.rs
   355 crates/crpg-server/src/host_v4.rs
    51 crates/crpg-server/src/lib.rs
   953 crates/crpg-server/src/main.rs
   132 crates/crpg-server/src/nav.rs
  4105 crates/crpg-server/src/quic.rs
  1222 crates/crpg-server/src/run.rs
   242 crates/crpg-server/src/runner.rs
   301 crates/crpg-server/src/save.rs
 23562 total
```

## 2. Intents today

### 2.1 Host-side intent and frame types

`HostConfig` picks the host-wide wire for v1/v2 (`ProtocolSelection::V1 | V2`), while v3/v4 are per-session codecs selected by `bind_v3_peer`/`bind_v4_peer` (`crates/crpg-server/src/host.rs:120-126`, `crates/crpg-server/src/host.rs:149-155`; decode dispatch `crates/crpg-server/src/host/admission.rs:156-199`).

`Frame` — the one decoded intent form in the pipeline (`crates/crpg-server/src/host.rs:839-848`) verbatim:

```rust
/// One decoded intent in the pipeline's common form: a v1/v2/v3 verb maps
/// into the v4 vocabulary (T141d D-1, T037b B-2).
#[derive(Debug, Clone, Copy)]
struct Frame {
    epoch: [u8; 16],
    seq: u64,
    observed_tick: u64,
    actor: NetId,
    body: IntentBodyV4,
}
```

`Intent` — the host's resolved intent vocabulary (`crates/crpg-server/src/host.rs:875-888`) verbatim; all five variants:

```rust
/// What a resolved intent asks of the host (D-2).
#[derive(Debug, Clone, Copy)]
enum Intent {
    /// A sim action, validated by `validate_action`.
    Action(CombatAction),
    /// `Pause`: needs the `pause` right.
    Pause,
    /// `Unpause`: needs the `unpause` right.
    Unpause,
    /// `RequestMode`: needs the `pause` right.
    Mode(EncounterMode),
    /// `DeclareMove`: a turn-based move to the raw destination (C-1).
    Move([Fx16_16; 3]),
}
```

`Resolved` — the actor and resolved intent (`crates/crpg-server/src/host.rs:890-895`) verbatim:

```rust
/// An intent resolved against one session: the acting entity and the request.
#[derive(Debug, Clone, Copy)]
struct Resolved {
    actor: EntityId,
    intent: Intent,
}
```

`CombatAction` — the sim action wrapped by `Intent::Action`, and by accepted non-action evidence (`crates/crpg-sim/src/combat/definition.rs:921-943`) verbatim; all three variants:

```rust
/// One player/authoritative action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatAction {
    /// Use one listed ability from `actor` onto `target`.
    UseAbility {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
        /// The ability to use; must be one listed ability.
        ability: Ulid,
        /// The targeted combatant.
        target: EntityId,
    },
    /// Complete the active turn without spending, drawing, damage, or effect.
    EndTurn {
        /// The acting combatant; must hold the active turn.
        actor: EntityId,
    },
    /// Clear `actor`'s RT standing order (ADR-0029 T8). RT only.
    Stop {
        /// The combatant whose order is cleared.
        actor: EntityId,
    },
}
```

### 2.2 Wire intent types per protocol version

v1 `crpg_net::protocol::IntentFrame` (`crates/crpg-net/src/protocol.rs:239-258`) and `IntentBody` (`crates/crpg-net/src/protocol.rs:260-279`) verbatim; two variants:

```rust
/// One versioned, lane-tagged client command frame.
///
/// `observed_tick` is advisory only; host policy validates it against the
/// [`POLICY_OBSERVED_TICK_WINDOW`] window. No client-supplied costs, damage,
/// ownership, or RNG state travels here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntentFrame {
    /// Session generation this command belongs to.
    pub epoch: [u8; 16],
    /// Must equal [`LANE_COMBAT`] in v1.
    pub lane: u8,
    /// Per-lane command identity, `SEQ_FIRST..=SEQ_LAST`.
    pub seq: u64,
    /// Last authoritative tick this client acknowledges; advisory only.
    pub observed_tick: u64,
    /// Acting replica entity, resolved through the authenticated peer binding.
    pub actor: NetId,
    /// The closed combat verb.
    pub body: IntentBody,
}

/// Closed combat intent vocabulary.
///
/// No other variants exist in v1; unknown discriminants decode as
/// [`crate::codec::CodecError::UnknownMessage`]. Ability is the authored
/// combat ability identity in canonical 26-character uppercase ULID text,
/// distinct from IR action-id strings (E017 B4). Movement, positional and
/// multi-target abilities, dialogue, items, interaction, save/admin, and chat
/// are future verbs with no v1 tag; arbitrary tags are `UnknownMessage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentBody {
    /// Declare one single-target ability use (tag [`INTENT_TAG_DECLARE_ACTION`]).
    DeclareAction {
        /// Authored ability identity.
        ability: crpg_core::Ulid,
        /// Single target replica entity, matching the implemented sim shape.
        target: NetId,
    },
    /// End the actor's turn (tag [`INTENT_TAG_END_TURN`]).
    EndTurn,
}
```

v2 has no new intent type: `protocol_v2` re-exports the v1 `IntentBody`, `IntentFrame`, `ReceiptStatus` and `RejectionCode` unchanged (`crates/crpg-net/src/protocol_v2.rs:49-51`); its only protocol constant is `PROTOCOL_VERSION = 2` (`crates/crpg-net/src/protocol_v2.rs:34`).

v3 `crpg_net::protocol_v3::IntentBody` (`crates/crpg-net/src/protocol_v3.rs:703-727`) verbatim; six variants (wire tags 0..=5 at `crates/crpg-net/src/protocol_v3.rs:43-53`):

```rust
/// Closed v3 intent vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentBody {
    /// Declare one single-target ability use (tag 0): in turn-based mode the
    /// actor acts now, in real time it sets the standing order.
    DeclareAction {
        /// Authored ability identity.
        ability: Ulid,
        /// Single target replica entity.
        target: NetId,
    },
    /// End the actor's turn (tag 1).
    EndTurn,
    /// Stop the actor's standing order (tag 2).
    Stop,
    /// Ask the host to pause (tag 3).
    Pause,
    /// Ask the host to unpause (tag 4).
    Unpause,
    /// Ask the host to change the encounter mode (tag 5, then the mode byte).
    RequestMode {
        /// The requested mode.
        mode: EncounterMode,
    },
}
```

v3 `IntentFrame` (`crates/crpg-net/src/protocol_v3.rs:682-701`) is the v1 layout with the v3 body; its `lane` is still checked (`protocol_v3.rs:688-701`; codec `codec_v3.rs:241-290`).

v4 `crpg_net::protocol_v4::IntentFrame` (`crates/crpg-net/src/protocol_v4.rs:74-91`) and `IntentBody` (`crates/crpg-net/src/protocol_v4.rs:93-122`) verbatim; seven variants (wire tags 0..=5 plus `DeclareMove = 6` at `crates/crpg-net/src/protocol_v4.rs:29-30`):

```rust
/// One versioned, lane-tagged v4 client command frame.
///
/// The header is the v3 header. `actor` is nonzero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntentFrame {
    /// Session generation this command belongs to.
    pub epoch: [u8; 16],
    /// Must equal [`LANE_COMBAT`](crate::protocol::LANE_COMBAT).
    pub lane: u8,
    /// Per-lane command identity, `SEQ_FIRST..=SEQ_LAST`.
    pub seq: u64,
    /// Last authoritative tick this client acknowledges; advisory only.
    pub observed_tick: u64,
    /// Acting replica entity.
    pub actor: NetId,
    /// The closed verb.
    pub body: IntentBody,
}

/// Closed v4 intent vocabulary: the six v3 bodies plus `DeclareMove`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentBody {
    /// Declare one single-target ability use (tag 0).
    DeclareAction {
        /// Authored ability identity.
        ability: crpg_core::Ulid,
        /// Single target replica entity.
        target: NetId,
    },
    /// End the actor's turn (tag 1).
    EndTurn,
    /// Stop the actor's standing order (tag 2).
    Stop,
    /// Ask the host to pause (tag 3).
    Pause,
    /// Ask the host to unpause (tag 4).
    Unpause,
    /// Ask the host to change the encounter mode (tag 5, then the mode byte).
    RequestMode {
        /// The requested mode.
        mode: EncounterMode,
    },
    /// Move the header's actor to `destination` in turn-based mode (tag 6,
    /// then one point; ADR-0036 L6).
    DeclareMove {
        /// Where the actor is to move.
        destination: Point,
    },
}
```

v3-to-v4 body conversion is the exhaustive `From<protocol_v3::IntentBody> for protocol_v4::IntentBody` (`crates/crpg-net/src/protocol_v4.rs:124-136`). `Point` wraps raw fixed-point coordinates (`crates/crpg-net/src/protocol_v4.rs:43-63`).

v4 lane 1: `movement_v4::MoveIntent` (`crates/crpg-net/src/movement_v4.rs:86-98`) and `MoveBody` (`crates/crpg-net/src/movement_v4.rs:74-84`) verbatim; two variants:

```rust
/// A lane-1 intent verb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveBody {
    /// Walk the header's actor to `destination` (tag 0).
    MoveTo {
        /// Where to walk, within U3 by its type.
        destination: Point,
    },
    /// Stop the header's actor where it stands (tag 1).
    Halt,
}

/// One lane-1 intent. The lane is implied by the type (wire byte
/// [`LANE_MOVEMENT`]); there is no `observed_tick`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MoveIntent {
    /// Session generation this intent belongs to.
    pub epoch: [u8; 16],
    /// Per-lane intent identity, `SEQ_FIRST..=SEQ_LAST`.
    pub seq: u64,
    /// Acting replica entity.
    pub actor: NetId,
    /// The verb.
    pub body: MoveBody,
}
```

### 2.3 Every `match` on these intent types in the workspace (wildcard = can absorb a new variant silently)

Host `Intent` (5 variants; AT20 counts these arms):

| site | matched type | arms | wildcard? |
|---|---|---|---|
| `crates/crpg-server/src/host/admission.rs:488-493` | `Intent` | `Action(action)` + `_ => Stop` (2) | **yes** (`_`) |
| `crates/crpg-server/src/host/admission.rs:494-579` | `Intent` | `Action`, `Mode`, `Move`, `Pause`, `Unpause` (5) | no |

Host `CombatAction` reached from an accepted `Intent::Action` (same 3 sim variants; not an arrival type itself, listed for completeness):

| site | matched type | arms | wildcard? |
|---|---|---|---|
| `crates/crpg-server/src/host/records.rs:19-27` | `CombatAction` | `UseAbility`, `EndTurn | Stop` (2 patterns / 3 variants) | no |
| `crates/crpg-server/src/host/resolve.rs:186-201` | `CombatAction` | `UseAbility`, `EndTurn`, `Stop` (3) | no |

v1/v2 `protocol::IntentBody` (2 variants):

| site | context | arms | wildcard? |
|---|---|---|---|
| `crates/crpg-net/src/codec.rs:169-182` | `encode_intent` | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-net/src/codec_v2.rs:253-264` | `encode_intent` | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-godot/src/core/client.rs:706-724` | labels/targets | `EndTurn`, `DeclareAction` | no |
| `crates/crpg-godot/src/core/client_v4.rs:261-266` | v1 body to v4 body | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-godot/src/core/tests.rs:585-594` | test mirror | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-godot/src/core/authority/v4/tests/walk_approach.rs:151-156` | test columns | `DeclareAction` + `_ => 0` | **yes** (`_`) |
| `crates/crpg-godot/src/core/authority/v4/tests/walk_rt.rs:661-666` | test columns | `DeclareAction` + `_ => 0` | **yes** (`_`) |
| `crates/crpg-net/tests/transport.rs:429-437` | test driver | guarded `DeclareAction`, then `DeclareAction | EndTurn` | no |
| `crates/crpg-net/tests/support/driver.rs:502-530` | test driver | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-server/tests/host_legal.rs:171-176` | test encoder | `DeclareAction`, `EndTurn` | no |

v3/v4 `protocol_v4::IntentBody` as the host's common `Frame.body` (7 variants; v3 frames are converted in `admission.rs:173-180`):

| site | context | arms | wildcard? |
|---|---|---|---|
| `crates/crpg-net/src/codec_v3.rs:214-230` | v3 `encode_intent` (6-variant v3 body) | all 6 | no |
| `crates/crpg-net/src/codec_v4.rs:192-212` | v4 `encode_intent` (7-variant body) | all 7 | no |
| `crates/crpg-server/src/host/resolve.rs:26-41` | v1/v2-style `resolve_action` on `Frame.body` | `DeclareAction`, `EndTurn`, `_ => None` | **yes** (`_`; `_` is the single public `NotAuthorized`) |
| `crates/crpg-server/src/host/resolve.rs:71-97` | `resolve_v3` on `Frame.body` | `DeclareAction`, `EndTurn`, `Stop`, guarded `Pause`, guarded `Unpause`, `Pause | Unpause`, guarded `RequestMode`, `RequestMode`, `DeclareMove` (9 arms; 7 variants) | no (guarded, exhaustive) |
| `crates/crpg-server/src/host/resolve.rs:152-164` | `body_v3` (v4 body to v3 body) | all 7 (`DeclareMove => None`) | no |
| `crates/crpg-server/src/host/admission.rs:192-197` | `decode` v1/v2 -> v4 | `DeclareAction`, `EndTurn` | no |
| `crates/crpg-server/src/host/admission.rs:226-232` | `canonical` v1/v2 | `DeclareAction`, `EndTurn`, `_ => return raw.to_vec()` | **yes** (`_`) |
| `crates/crpg-testkit/tests/support/headless.rs:1051-1080` | mirror test harness | `EndTurn`, `DeclareAction`, `DeclareMove`, `_ => panic!("mirror")` | **yes** (`_`) |

v4 lane-1 `MoveBody` (2 variants):

| site | context | arms | wildcard? |
|---|---|---|---|
| `crates/crpg-net/src/movement_v4.rs:214-220` | `encode_intent` | `MoveTo`, `Halt` | no |
| `crates/crpg-server/src/host/lane1.rs:405-458` | `decide_move_outcome` | `MoveTo`, `Halt` | no |

Non-`match` `matches!`/`if let` sites that observe these types (not exhaustive, no AT20 arm count): `crates/crpg-server/src/host/admission.rs:594-606` (`if let Intent::Action`), `crates/crpg-server/src/host/admission.rs:596` (`matches!` on `CombatAction::UseAbility`), `crates/crpg-server/src/host/resolve.rs:170-177` (`let CombatAction::UseAbility` in `approachable`), `crates/crpg-godot/src/core/authority.rs:39` (`if let IntentBody::DeclareAction`), and `matches!` assertions at `crates/crpg-testkit/tests/desync.rs:600`, `crates/crpg-testkit/tests/support/headless.rs:824,951`, `crates/crpg-testkit/tests/headless_harness.rs:404,467,887,930,1042,1043,1081,1259,1357,1365,1439,1445`, `crates/crpg-godot/src/core/authority/tests.rs:539`, and `crates/crpg-godot/src/core/tests.rs:391,457,1261`.

## 3. Path of each intent (receive -> sim -> journal -> capture -> delivery)

### 3.1 Lane-0 ingress and the one admission pipeline

Entry (`crates/crpg-server/src/host/admission.rs:43-91`) verbatim signature:

```rust
pub fn ingest(
    &mut self,
    peer: PeerHandle,
    bytes: &[u8],
    now_ms: u64,
) -> Result<IngestDisposition, HostError>
```

`ingest` checks, in order, and returns (no decode, no sequence consumed): (1) `self.closed` -> `Err(HostError::Closed)` (`admission.rs:52-54`); (2) `check_time(now_ms)` -> `Err(HostError::TimeRegression)` (`:55`; `host.rs:1210-1216`); records `last_now_ms = now_ms` (`:56`); (3) session lookup -> `Ok(IngestDisposition::Refused { status: ReceiptStatus::Rejected(RejectionCode::Unauthenticated) })` (`:62-64`); (4) consumes both `intent_frames` and `intent_bytes` (`:67-71`) -> `Refused { Rejected(RateLimited) }` if either fails; (5) `bytes.len() > MAX_INTENT_FRAME_BYTES` -> `Refused { Rejected(FrameTooLarge) }` (`:72-74`); (6) per-peer/host ingress caps (`ingress_caps`, `:75-82`) -> `Refused { Rejected(QueueFull) }`; (7) increments ingress counters and pushes `StagedCommand { peer, bytes }` (`:83-90`) -> `Ok(IngestDisposition::Staged)`.

`pump` (`crates/crpg-server/src/host/admission.rs:93-137`) drains FIFO: closed -> empty `PumpSummary` (`:98-100`); `check_time(now_ms)` -> `TimeRegression` (`:101`); records time (`:102`); `sweep_graces(now_ms)` (`:103`); pops head, releases ingress, calls `admit` (`:104-106`). `Step::Removed` updates `admitted`/`applied`/`rejected`/`dropped_replies` and appends the `AdmissionResult` (`:107-117`); `Step::Blocked` decodes the head only for its seq, writes `AdmissionResult { seq, status: Rejected(QueueFull), cached: false, retained_in_ingress: true }`, sets `backpressured = 1`, restages the front and breaks (`:118-134`).

`Host::admit` (`crates/crpg-server/src/host/admission.rs:249-611`) checks in this order; the first failing step returns its refusal without executing the sim:

1. **Decode** (`admission.rs:262-272`; `decode` `:156-199`): v4 session -> `codec_v4::decode_intent`; v3 session -> `codec_v3::decode_intent` then `body.into()` to v4 (`:164-180`); otherwise host `ProtocolSelection::V1 => codec::decode_intent`, `V2 => codec_v2::decode_intent` (`:183-186`) mapped to `IntentBodyV4` (`:187-198`). Any codec error -> removed with `seq: None`, status `Rejected(map_codec(error))` (`:263-271`; `map_codec` `frames.rs:19-28`: `FrameTooLarge`, `UnsupportedVersion`, `WrongDirection`, `UnknownMessage`, `Malformed`, `LimitExceeded`).
2. **Session epoch** (`:273-288`): no session -> `Rejected(SessionExpired)` with `seq: Some(frame.seq)`; `frame.epoch != session.epoch` -> `Rejected(SessionExpired)`.
3. **Canonical / seq cache** (`:294-327`; `canonical` `:201-247`): `canonical` encodes in the session's wire (v4 via `codec_v4`, v3 via `body_v3` + `codec_v3`, v1/v2 via v1/v2), falling back to the raw bytes when the frame cannot be re-encoded (`:203-246`). If a cache entry has `entry.seq == frame.seq`: identical canonical -> `cache_hit` (`:296-299`); different -> `fence(peer)` then `Rejected(SeqConflict)` (`:300-305`). Then `next_new_seq > SEQ_LAST` -> `Rejected(SeqExhausted)` (`:307-313`); `frame.seq > next_new_seq` -> `Rejected(SeqGap)` (`:314-319`); `frame.seq < next_new_seq` -> `Rejected(StaleSeq)` (`:321-327`). Note cache-first order in the source (`:296` before exhaustion/gap/stale).
4. **Freshness** (`:328-335`): `observed_tick > server_tick` -> terminal `FutureTick`; `observed_tick < server_tick.saturating_sub(POLICY_OBSERVED_TICK_WINDOW)` (`POLICY_OBSERVED_TICK_WINDOW = 200`, `crates/crpg-net/src/protocol.rs:159-165`) -> terminal `StaleTick`.
5. **Mapping / control / disclosure / rights** (`:336-347`): if `session.v3` is `Some(v3_session)` (both v3 and v4 sessions carry `v3: Some`; v4 adds `v4: Some`, `host.rs:789-790`, `host.rs:814-819`): `resolve_v3(world, session, v3_session, &frame)`; else `resolve_action(session, &frame).ok_or(CodeV3::NotAuthorized)`. Errors become terminal `(CodeV3, None)`. See §3.2 for each resolver.
6. **Gameplay legality** (`:348-427`): for `Intent::Action(action)`, `validate_action(world, action)` (`:361`). On `Err(error)`: computes `window` (RT mode and clock elapsed `< crpg_sim::RT_CLOCK_MAX`, `:362-367`), `turn_based` (`:368-372`), `walk = if v4 && turn_based && self.nav.is_some() { self.turn_approach(action) } else { None }` (`:373-377`); if `walk` -> rewrites `resolved.intent = Intent::Move(destination)` and stores `turn_strike = Some(action)` (`:378-380`, `:391-396`); else if `v4 && window && self.nav.is_some() && approachable(world, action)` -> special approach branch (`:380-386`); else terminal `(refusal_code(v3, &error), Some(error))` (`:387`). For `Intent::Move(destination)` (`:401-426`): `validate_action(world, &CombatAction::EndTurn { actor })` Err -> terminal `(code(&error), Some(error))` (`:408-409`); `plan_route(self.nav.as_ref(), world, actor, destination, RouteTag(frame.seq))` Err -> terminal `(IllegalAction, None)` (`:410-417`); `validate_move(world, actor, &route)` `Err(MoveError::Combat(error))` -> terminal `(code(&error), Some(error))` (`:418-421`); other `Err` -> terminal `(IllegalAction, None)` (`:422`); `Ok(route)` -> `move_route = Some(route)` (`:423`).
7. **Reservation / execution / commit / publication** (`:428-608`): terminal -> `reject` (`:430-432`); `(None, resolved)` with `!self.accepted_room()?` -> `Step::Blocked` (`:434-435`; `accepted_room` `accept.rs:306-340`: `CounterExhausted` at `last_capture >= u64::MAX - 1`, capture record/byte room and journal/egress room checks); otherwise `before = self.history.last_sequence()` (`:437`) and the variant branch in §3.3. `Step::Blocked` leaves the head staged with no sequence, cache, budget, delivery or capture (`admission.rs:118-134`). `Step::Removed { result, dropped: false }` on refusal or accepted.

`reject` (`crates/crpg-server/src/host/admission.rs:617-661`): builds `ReceiptV3::Rejected(code)` (`:628-630`), `receipt_frame` in the session wire (`:631`; `:727-772`), `fits = self.room(session, &[receipt])` (`:632`). For a v3/v4 session it checks `receipt_gate(session, server_tick, receipt.bytes.len())` (`:636`), calls `close_throttle(peer)` when `Gate::Over` (`:637-639`), and keeps `Some(receipt)` only when `fits && gate == Gate::Open` (`:640`). For v1/v2 (and non-v3), `block && !session.resync_pending && !fits` -> `Step::Blocked` (`:641-642`), else `Some(receipt)` (`:644`). If `error` is `Some`, sets `last_combat_error` (`:646-648`), calls `commit_rejection` (`:650`; `:778-828`), returns `Step::Removed` with `trusted_status(status)`, `cached: false`, and `dropped` from `commit_rejection`. `commit_rejection` advances `next_new_seq = frame.seq + 1`, builds a `CacheEntry` (status, `processed_tick`, canonical, `bytes = canonical.len() + template` from `receipt_template_len`, `accept.rs:270-305`), checks `resync_pending`, spends the failure buckets via `try_consume_failure` for the receipt (`receipts.rs:53-57`), pushes the receipt frame and records throttle, and inserts in the retry cache with eviction (`receipts.rs:61-72`).

`cache_hit` (`crates/crpg-server/src/host/admission.rs:665-723`): reads the retained entry's status; if its stored receipt is not deliverable (`entry.receipt` generation matches and ordinal `> delivered`, `:673-675`) and not `resync_pending`, rebuilds `receipt_frame` and applies `receipt_gate` (`:678-685`); if `Gate::Open` and `room` holds, spends failure budgets for `Rejected` (`try_consume_failure`, `:690-695`), pushes the frame, records throttle and updates `entry.receipt` (`:696-707`), else `dropped = true` (`:709`). Returns `Step::Removed` with `cached: true` and the old status (`:713-722`); it never executes the sim and never advances `executions()` (`accept.rs:230` is only in `capture_accepted`).

### 3.2 Resolvers

`resolve_action(session, frame)` for v1/v2 (`crates/crpg-server/src/host/resolve.rs:15-46`) verbatim:

```rust
pub(super) fn resolve_action(session: &Session, frame: &Frame) -> Option<Resolved>
```

Order: reverse-map actor (`session.reverse.get(&frame.actor)?`, `:18`), grant lookup and `present && action_actor` (`:19-22`), `session.control.binary_search(&actor).is_err()` -> `None` (`:23-25`), then body match: `DeclareAction { ability, target }` also reverse-maps target and requires `present && action_target` (`:27-38`) -> `CombatAction::UseAbility`; `EndTurn` -> `CombatAction::EndTurn` (`:39`); `_ => None` (`:40`). `None` becomes `CodeV3::NotAuthorized` (`admission.rs:341`; `trusted_code` maps `NotAuthorized` to the v1 code, `receipts.rs:121`).

`resolve_v3(world, session, v3, frame)` for both v3 and v4 sessions (`crates/crpg-server/src/host/resolve.rs:48-99`) verbatim:

```rust
pub(super) fn resolve_v3(
    world: &World,
    session: &Session,
    v3: &V3Session,
    frame: &Frame,
) -> Result<Resolved, CodeV3>
```

Order: `area = world.area().unwrap_or(HOST_UNBOUND_AREA)` (`:59`); maps actor via `v3.view.entity(net)` filtered to `key.area == area` (`:60-66`), else `NotAuthorized`; grant lookup + `present && action_actor` + `control.binary_search(&actor).is_ok()`, else `NotAuthorized` (`:67-70`). Then body arms (`:71-97`):
- `DeclareAction { ability, target }` -> target must resolve in same area (`:73`) and `present && action_target` (`:74-77`), else `NotAuthorized`; yields `Intent::Action(CombatAction::UseAbility { actor, ability, target })` (`:78-82`).
- `EndTurn` -> `Intent::Action(CombatAction::EndTurn { actor })` (`:84`).
- `Stop` -> `Intent::Action(CombatAction::Stop { actor })` (`:85`).
- `Pause` with `v3.rights.pause` -> `Intent::Pause` (`:86`); `Unpause` with `v3.rights.unpause` -> `Intent::Unpause` (`:87`); either without its right -> `Err(CodeV3::NoPauseRight)` (`:88`).
- `RequestMode { mode }` with `v3.rights.pause` -> `Intent::Mode(sim_mode(mode))` (`:89`); without `pause` -> `Err(NotAuthorized)` (`:90`).
- `DeclareMove { destination }` -> `Intent::Move(destination.raw().map(Fx16_16::from_raw))` (`:94-96`).
`sim_mode` maps wire `EncounterMode::{TurnBased,RealTime}` to `crpg_sim::EncounterMode` (`host_v3.rs:247-253`).

Note `resolve_v3` does not check the `DeclareMove` rights beyond actor control/grant: `DeclareMove` uses the actor's control/action_actor checks (`resolve.rs:67-70`, `:94-96`), and mode/turn legality is checked later by `validate_action`/`plan_route`/`validate_move` (`admission.rs:401-427`).

### 3.3 Per-variant path (resolved form -> sim call -> evidence and refusals)

- **`Intent::Action(UseAbility { actor, ability, target })`** (from v1/v2 `DeclareAction` via `resolve_action:27-38`; from v3/v4 via `resolve_v3:72-83`): actor/target mapping and grants as above (`NotAuthorized`); legality `validate_action` (`admission.rs:361`) -> `Error` either becomes a v4 approach (`:373-388`, see below) or terminal `(refusal_code(v3, &error), Some(error))` (`:387`; `refusal_code`/`code` `receipts.rs:76-99`). Accepted path: if real-time approach (`approach = Some(*action)`, `:380-386`): if actor has a standing order (`combatants().get(actor).is_some_and(|state| state.order().is_some())`, `:449-454`), calls `self.history.perform_action(&CombatAction::Stop { actor })` (`:456`); `Err(HistoryError::Combat(error))` -> `reject` with `refusal_code(v3,&error)` (`:458-468`); other `Err` -> `Step::Blocked` (`:470`); then inserts `Approach { peer, ability, target, ordered: false, moves_from: self.next_move_order }` (`:473-482`) and calls `commit_accepted(peer, &frame, canonical, &action, None, before)` (`:483`) -> `Removed(Applied)`. Otherwise `Intent::Action(action)` executes `self.history.perform_action(&action)` (`:495`): `Ok(outcome)` -> `Some(outcome)` (type `Option<crpg_sim::ActionOutcome>`); `Err(HistoryError::Combat(error))` -> `reject` with `refusal_code(v3,&error)` and `Some(error)` (`:499-510`); other `Err` -> `Step::Blocked` (`:512`). `evidence` is the action (`:488-493`). Afterwards `turn_strike` (from turn-based approach) runs `validate_action(world, &strike)` then `self.host_action(&strike)` if valid (`:585-590`), and approach is removed unless this action is the entry's own ability+target, in which case `entry.ordered = true` (`:594-606`).
- **`Intent::Action(EndTurn { actor })`** (v1/v2 `resolve_action:39`; v3/v4 `resolve_v3:84`): same actor/target mapping rules; `validate_action` at `:361`; `history.perform_action(&action)` at `:495` returns `Ok(None)` for accepted `EndTurn` (capture `outcome` is `None`, `capture.rs:151-153`; `capture_outcome` accepts `(None, None)` at `records.rs:82-83`); commits via `commit_accepted(..., outcome, before)` (`:580`).
- **`Intent::Action(Stop { actor })`** (v3/v4 `resolve_v3:85`; v1/v2 cannot carry tag 2: v1 tags only 0/1 `protocol.rs:171-174` and decoder `_ => UnknownMessage` `codec.rs:212-219`, v2 uses the same body `protocol_v2.rs:49-51`): `validate_action` (`admission.rs:361`), `perform_action` (`:495`), `outcome` as sim returns (`Stop` is RT-only in sim, `crpg-sim/src/combat/definition.rs:938-942`), commit (`:580`). In v1/v2 the same bytes fail decode as `UnknownMessage` and never reach `Intent`.
- **`Intent::Pause`** (v3/v4 `resolve_v3:86`; requires `v3.rights.pause`, else `NoPauseRight` at `:88`; v1/v2 cannot decode tag 3):
  No sim call. `admission.rs:567-572`: `if self.paused.is_none() { self.set_paused(PauseReason::Player); }`; `set_paused` freezes the armed timer (`pacing.rs:157-168`). `evidence` for a non-`Action` intent is `CombatAction::Stop { actor: resolved.actor }` (`admission.rs:488-493`); `outcome` is `None` (`:567-572`); `commit_accepted` (`:580`) records the command/receipt. `HostSettings`/pause/freeze is host state only (`host.rs:994-997`, `pacing.rs:157-168`).
- **`Intent::Unpause`** (v3/v4 `resolve_v3:87`; requires `v3.rights.unpause`, else `NoPauseRight` at `:88`; v1/v2 cannot decode tag 4):
  No sim call. `admission.rs:573-578`: `if self.paused.take().is_some() { self.resume_timer(); }`; `resume_timer` unfreezes from `last_now_ms` (`pacing.rs:170-181`); evidence `Stop` (`:488-493`), outcome `None`, `commit_accepted` (`:580`).
- **`Intent::Mode(mode)`** (v3/v4 `resolve_v3:89-90`; requires `v3.rights.pause`, else `NotAuthorized`; v1/v2 cannot decode tag 5):
  `self.history.request_mode(mode)` (`admission.rs:516`; sim signature `crates/crpg-sim/src/history.rs:1105-1115`: `pub fn request_mode(&mut self, mode: EncounterMode) -> Result<(), HistoryError>`). `Ok(())` -> `None`; `Err(HistoryError::Combat(error))` -> `reject` with `refusal_code(v3,&error)` and `Some(error)` (`:518-528`); other `Err` -> `Step::Blocked` (`:530`). Evidence `Stop`, outcome `None`, `commit_accepted` (`:580`). Sim `request_mode` commits zero events (`history.rs:1100-1114`).
- **`Intent::Move(destination)`** (v4 direct `DeclareMove`: `resolve_v3:94-96`; or v4 turn-based approach rewrite `admission.rs:373-380`, `:391-396`; v3 sessions cannot decode `DeclareMove`: `body_v3` returns `None` `resolve.rs:162`, v3 codec tag set `codec_v3.rs:214-230`, `protocol_v3.rs:43-53`):
  Checks: `validate_action(EndTurn { actor })`, then `plan_route(nav, world, actor, destination, RouteTag(frame.seq))`, then `validate_move(world, actor, &route)` (`admission.rs:401-426`); refusals as listed in §3.1 step 6 (turn failure -> `code(&error)`; route failure -> `IllegalAction`; move `Combat` -> `code(&error)`; other move error -> `IllegalAction`). Execution `self.history.perform_move(resolved.actor, &route)` (`:537`; sim `history.rs:569-589`): `Ok(_)` -> `None`; `Err(HistoryError::Move(MoveError::Combat(error)))` -> `reject` with `code(&error)` (`:539-549`); `Err(HistoryError::Move(_))` -> `reject(IllegalAction)` (`:551-561`); other `Err` -> `Step::Blocked` (`:563`). Evidence `Stop`, outcome `None`, `commit_accepted` (`:580`). Direct `DeclareMove` has `turn_strike = None`; an approach-rewritten `Move` carries `turn_strike = Some(original action)` and after commit runs `host_action(strike)` if still legal and removes the approach (`:585-590`).

### 3.4 Accepted command tail and capture/delivery path

`commit_accepted` (`crates/crpg-server/src/host/accept.rs:28-78`) verbatim:

```rust
pub(super) fn commit_accepted(
    &mut self,
    peer: PeerHandle,
    frame: &impl IntentHeader,
    canonical: Vec<u8>,
    action: &CombatAction,
    outcome: Option<crpg_sim::ActionOutcome>,
    before: u64,
) -> Result<(), HostError>
```

Order: `after = history.last_sequence()` (`accept.rs:45`); `after_commit(before, after)` -> `auto_pause(before, after)` then `observe_timer()` (`:47`, `pacing.rs:189-269`); `capture_accepted(...)` (`:48`); if pages bound, `page_events(before, after)` before acknowledgement (`:49-55`, `pages.rs:47-63`); `history.acknowledge(after)` (error -> `HostError::Invariant("sim acknowledgement failed")`, `:56-59`); command result combined with acknowledgement via `result.and(acknowledged)` (`:60`); if pages bound: `run_page_pass(PageTrigger::PeerCommand, events)` (`:64-68`); a pass that journaled gets `finish_host_operation(HostOp::Action, after)` (`:70-75`); final `command.and(pass)` (`:77`) so the command's error wins over the pass's.

`capture_accepted` (`crates/crpg-server/src/host/accept.rs:85-264`): `count = after - before`; `count as usize > MAX_NEW_EVENTS_PER_COMMAND_RT` -> `Invariant("command produced too many events")` (`:98-100`); reads the range with `history.read_after(before, MAX_HISTORY_PAGE)` (`:101-107`), verifies length (`:108-110`); `capture_outcome(outcome.as_ref(), &events)` cross-checks returned outcome against the journaled `ActionResolved` (`:111`; `records.rs:68-102`); builds per-peer v1/v2 frames in ascending session order: skips `resync_pending || v3.is_some()` (`:120-124`), adds receipt for the originator (`:127-134`), adds v2 projected events when host protocol is V2 (`:135-143`), health entries (`:144`), turn (`:145`), pushes ops; skips empty; bounds `ops.len() <= MAX_DELIVERY_OPS_PER_COMMAND` (`:155-159`), encodes with `encode_frame` (`:160`), bounds bytes `<= MAX_DELIVERY_BYTES_PER_COMMAND_PEER` (`:161-165`), remembers originator `receipt_ref = (generation, next_ordinal)` (`:166-168`), pushes `LoggedFrame { ordinal: 0, event_seq: Some(session.next_event_seq), bytes }` (`:169-176`), pushes `CapturedView { epoch, health, turn }` (`:177-181`). Then `decide_v3_pages(None, &events, Some((peer, seq)), Some(&involved), false)` (`:185-186`; `replication.rs:792-816`), adds `plan.capture` for delivered plans that have frames (`:187-192`), sorts views by epoch bytes (`:194`), builds `CapturedRecord` (`:195-206`) with `capture_seq = last_capture + 1`, checks `record_len <= MAX_CAPTURE_RECORD_BYTES` (`:207-210`), computes `receipt_template_len` (`:220-227`). Infallible append (`:229-263`): `executions += 1` (`:230`), `last_capture = record.capture_seq` (`:231`), `capture_bytes += len`, `capture_lens.push_back(len)`, `captures.push_back(CaptureEntry::Command(record))` (`:232-234`), `push_frames` for v1/v2 deliveries (`:235-238`), `commit_v3` for every decision (`:239-247`), update originator session `next_new_seq = seq + 1` and `cache_insert` (`:250-262`) with `CacheEntry { seq, bytes: canonical.len() + template, canonical, status: ReceiptV3::Applied, processed_tick, receipt: receipt_ref }` (`:254-261`).

v3/v4 publication inside that path: `decide_v3` (`replication.rs:747-787`) checks the in-flight throttle first (`Gate::Hold` when not `Open`, `:761-765`), suppresses events/receipt for an allowed throttled page (`:766-770`), plans via `plan_page` (`:771-773`; dispatch `:432-445` to `plan_v3_page` `:453-586` or `plan_v4_page` `:592-738`), checks throttle for the page's encoded frame/bytes (`:774-779`), delivers if `room_for` (`:780-782`), else stages a snapshot via `plan_stage` (`:783-786`). `commit_v3` (`replication.rs:820-898`): `Fence` -> `fence(handle)`; `Hold { close }` -> closes throttle if asked, returns `Logged { receipt: None }`; `Restage` -> `commit_v3_stage`; `Deliver` -> `push_frames` logs frames, installs `plan.view`/`plan.facts`/`positions`, updates throttle/clock/host facts (`:852-896`) and returns `Logged { receipt: logged.then_some((generation, first)) }`. `publish_v3`/`publish_v3_with` (`:903-919`) publishes host operations (not peer commands). `push_frames` assigns `ordinal = session.next_ordinal`, increments `next_ordinal` and (for deltas) `next_event_seq` with checked counter exhaustion, adds log bytes and pushes the `LoggedFrame` (`frames.rs:86-109`). `pace_session` moves v3 outbox entries into the delivery log while egress caps allow, assigning ordinals (`frames.rs:186-213`).

Delivery API (`crates/crpg-server/src/host/delivery.rs`): `take_delivery` (`:15-24`) calls `try_resync` then `pace` then clones log bytes; `take_delivery_entries` (`:29-49`) returns `DeliveryEntry { ordinal, kind, bytes }` where `kind = Delta` iff `frame.event_seq.is_some()` else `Transfer` (`:39-47`); `acknowledge_delivery(peer, through)` retires entries with `frame.ordinal <= through`, frees bytes, sets `session.delivered = through`, and calls `pace_session` (`:56-85`); `take_samples` drains v4 samples (`:108-123`); `take_move_receipts` drains v4 lane-1 receipts (`lane1.rs:221-236`). `try_resync` stages pending `state_frames` if room else `QueueFull` (`replication.rs:412-425`).

`Host::tick`, `Host::host_action` and `Host::request_mode` are trusted host operations with their own path (`crates/crpg-server/src/host/ops.rs`): `tick` checks `Closed` (`:31-33`), reserves a host record when `is_real_time() || pages.is_some()` (`:36-38`, `:198-209`: `CounterExhausted`/`CaptureFull`), calls `history.tick()` (`:40-42`), runs `complete_host_op(HostOp::Tick, before)` (`:45`; `:219-230` runs page pass then `finish_host_operation`), then `project_tick_samples()` (`:46`; samples replaced not appended, `lane1.rs:522-542`, `frames.rs:218-273`). `host_action` -> `run_host_action` (`:61-87`): `Closed`, `reserve_host_record`, `validate_action` -> `HostError::Combat`, `history.perform_action` -> `Combat`/`Invariant`, `complete_host_op(HostOp::Action, before)`. `request_mode` (`:95-112`): `Closed`, `history.request_mode` -> `Combat`/`Invariant`, `complete_host_op(HostOp::Action, before)`. `complete_host_op` (`:219-230`) runs `run_page_pass_range(trigger, before)` then `finish_host_operation(op, before)` (`:235-252`); zero-event operations publish v3 state and return without a record (`:244-248`); nonzero build `HostRecord` (`read_host_record` `:282-300`, `build_host_record` `records.rs:41-66`), then `finish_host_op` (`:308-332`) publishes v3, appends `CaptureEntry::Host(record)` with `capture_seq` and bounds, then acknowledges the sim (`:327-331`). `host_move` (`movement.rs:156-181`) checks `Closed`, `reserve_host_record`, `validate_action(EndTurn)`, `host_route` (`:184-201`), `validate_move`, `perform_move`, `complete_host_op(Action, before)`. `advance` (`pacing.rs:98-137`) checks `Closed`/`TimeRegression`, records time, runs `decide_move_window()` (`:106`), `approach_step()` (`:109`), timer expiry when running (`:110-114`), returns paused report without ticking when paused (`:115-121`), else `self.tick()?` (`:122`), then if `crpg_sim::engagement_due(world)` (`:126`) either `request_mode_op(TurnBased)` or latches `engaged = true` (`:127-130`).

### 3.5 Lane-1 path (v4 movement control, not an operation under A1.9)

`ingest_move` signature (`crates/crpg-server/src/host/lane1.rs:23-48`):

```rust
pub fn ingest_move(
    &mut self,
    peer: PeerHandle,
    bytes: &[u8],
    now_ms: u64,
) -> Result<MoveAdmission, HostError>
```

Check order and refusals (`lane1.rs:43-213`): `Closed` -> `Err(Closed)` (`:49-51`); `check_time` -> `TimeRegression` (`:52`); records `last_now_ms` (`:53`); no session -> `Ok(Refused { seq: None, code: Unauthenticated })` (`:55-60`); consumes shared `intent_frames` and `intent_bytes` (`:62-69`) -> `Refused { None, RateLimited }`; `bytes.len() > MAX_INTENT_FRAME_BYTES` -> `Refused { None, FrameTooLarge }` (`:70-75`); ingress caps -> `Refused { None, QueueFull }` (`:76-86`); not v4 session -> `Refused { None, UnsupportedVersion }` (`:87-93`); `movement_v4::decode_intent(bytes)` error -> `Refused { None, move_codec_code(error) }` (`:94-102`, `frames.rs:32-34`); canonical encode failure -> `HostError::Invariant("lane-1 intent failed to encode")` (`:104-105`); epoch mismatch -> `Refused { Some(seq), SessionExpired }` (`:107-112`); duplicate lookup (`move_duplicate_kind` `:240-250`): identical -> `move_duplicate` (`:115-118`, `:256-297`: if pending slot or queued receipt or no room -> `Duplicate { resent: false }`; if cached receipt fits and is `Rejected`, consumes failure buckets (`try_consume_failure`, ignoring result), pushes receipt and adds bytes -> `Duplicate { resent: true }`); differing bytes -> `self.fence(peer)` + `Refused { Some(seq), SeqConflict }` (`:119-123`); seq order (`:125-144`): `lane.next_seq > SEQ_LAST` -> `SeqExhausted`, `seq > next_seq` -> `SeqGap`, `seq < next_seq` -> `StaleSeq`; lane-1 bucket `lane.bucket.consume(now_ms, 1)` false -> `Refused { Some(seq), RateLimited }` (`:145-155`); `lane.unreceipted() + 1 > POLICY_MOVE_IN_FLIGHT` or `!room_for(session, 1, MAX_MOVE_RECEIPT_BYTES)` -> `Refused { Some(seq), QueueFull }` (`:156-168`); actor resolution `resolve_move_actor(world, session, intent.actor)` (`:169-173`; `resolve.rs:104-121`: `v3` view area match, `present && action_actor`, `control`), `None` -> consumes seq, pushes a slot with `actor: None`, `decided: Some((MoveVerdict::Rejected(NotAuthorized), tick))`, adds `MAX_MOVE_RECEIPT_BYTES` to egress, calls `release_move_receipts(peer)`, returns `MoveAdmission::Rejected { seq, code: NotAuthorized }` (`:177-198`); `Some(actor)` -> consumes seq, pushes pending slot, adds 60 egress bytes, returns `MoveAdmission::Admitted { seq }` (`:199-212`). Steps 1–8 consume no sequence and queue no receipt (`lane1.rs:41-42`; `ingest_move` docs `:23-42`).

Decision occurs only in `Host::advance` via `decide_move_window()` (`lane1.rs:299-339`): collects undecided slots `(order, handle, seq)`, sorts, builds `winners: BTreeMap<EntityId, u64>` keeping the last order per actor (`:303-324`), decides each slot with `winner` flag (`:325-335`), then releases receipts for touched sessions (`:336-338`). `decide_move_slot` (`:352-380`) calls `decide_move_outcome(actor, seq, body, order, tick)` if winner, else `MoveVerdict::Superseded` (`:367-371`). `decide_move_outcome` (`lane1.rs:388-458`): first `head_held = world.combat().is_some_and(|c| c.mode == EncounterMode::TurnBased && c.active.is_some())`; if `head_held && world.combatants().get(actor).is_some()` -> `Rejected(WrongMode)` (`:398-404`); `MoveBody::MoveTo { destination }`: `destination = destination.raw().map(Fx16_16::from_raw)`; `plan_route(nav, world, actor, destination, RouteTag(seq))` Err -> `Rejected(IllegalAction)` (`:406-417`); `history.set_route(actor, route)` Ok -> `Accepted { start_tick: tick + 1 }`, and removes approach if `order >= entry.moves_from` (`:418-433`); `Err(HistoryError::Move(MoveError::TurnBased { .. }))` -> `Rejected(WrongMode)` (`:434-436`); `Err(_)` -> `Rejected(IllegalAction)` (`:437`); `MoveBody::Halt`: `history.clear_route(actor)` Ok -> `Accepted { start_tick: tick + 1 }` and removes approach if `order >= moves_from` (`:440-455`); `Err(_)` -> `Rejected(IllegalAction)` (`:456`). `release_move_receipts` (`:465-516`) emits `MoveDown::Receipt(MoveReceipt { epoch, seq, actor: actor_net, processed_tick, outcome })` for each decided front slot in order, pops it, sets `processed_seq = seq`, pushes `(seq, bytes)` to `receipts`, inserts cache entry, spends failure buckets for `Rejected` (`:505-514`), and adjusts `egress_bytes` replacing the 60-byte slot reservation with the receipt length (`:508`, `:515`). Receipts are drained by `take_move_receipts` (`:221-236`).

## 4. Refusals today

### 4.1 Host refusal/error types (verbatim)

`HostError` (`crates/crpg-server/src/host.rs:583-656`) verbatim; `Display` is `<VariantName> at host/admission` (`host.rs:658-689`):

```rust
/// Every trusted host API failure. `Display` is `<VariantName> at
/// host/admission`; there is no source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// The host was shut down.
    Closed,
    /// `now_ms` was earlier than the last accepted `now_ms`.
    TimeRegression,
    /// The handle is not currently bound.
    UnknownPeer,
    /// [`MAX_PEERS`] bindings already exist.
    ServerBusy,
    /// Delivery room for a trusted op (bind/grant state) is exhausted.
    QueueFull,
    /// The control grant exceeds its bound.
    InvalidControl,
    /// A grant vector exceeds its bound or holds duplicates.
    InvalidGrants,
    /// `from_history` was given a non-empty sim journal.
    PendingHistory,
    /// A monotonic counter reached its reserved sentinel.
    CounterExhausted,
    /// A capture page limit outside `1..=MAX_CAPTURE_PAGE`.
    InvalidPageLimit {
        /// The rejected limit.
        limit: usize,
    },
    /// A capture read below the acknowledgement watermark.
    StaleCaptureCursor {
        /// The requested cursor.
        requested: u64,
        /// The watermark.
        acknowledged: u64,
    },
    /// A capture read/ack past the last issued capture.
    FutureCaptureCursor {
        /// The requested cursor.
        requested: u64,
        /// The last issued capture sequence.
        last: u64,
    },
    /// A delivery ack past the last issued delivery sequence.
    FutureDeliveryCursor {
        /// The requested cursor.
        requested: u64,
        /// The last issued delivery sequence.
        last: u64,
    },
    /// An internal invariant failed (unreachable by construction).
    Invariant(&'static str),
    /// The capture journal has no room for a host record; the trusted
    /// consumer must `acknowledge_captures` first.
    CaptureFull,
    /// The sim refused a host operation; nothing changed.
    Combat(CombatError),
    /// `HostSettings.turn_timer_ms` is `Some(0)`.
    InvalidSettings,
    /// The call needs a session bound with `bind_v3_peer`.
    NotV3Peer,
    /// `bind_area_bounds` could not bake the bounds.
    NavBake(crpg_nav::BakeError),
    /// No navigation mesh is bound to this host.
    NoNavMesh,
    /// Navigation found no route.
    NoPath(crpg_nav::NavError),
    /// The sim refused a movement operation; nothing changed.
    Move(MoveError),
    /// The call needs a session bound with `bind_v4_peer`.
    NotV4Peer,
    /// The session cannot be held through a grace (G-2, G-3).
    NotResumable,
    /// A frame's connection fence is not the session's current one (G-1).
    SessionFenced,
}
```

`IngestDisposition` (`crates/crpg-server/src/host.rs:399-410`) verbatim:

```rust
/// The byte-level outcome of [`Host::ingest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestDisposition {
    /// Staged for the next [`Host::pump`].
    Staged,
    /// Ingress-level refusal: nothing staged, no sequence consumed, empty
    /// reply.
    Refused {
        /// The fail-closed wire status.
        status: ReceiptStatus,
    },
}
```

`AdmissionResult` (`crates/crpg-server/src/host.rs:412-425`) and `PumpSummary` (`crates/crpg-server/src/host.rs:427-447`) verbatim:

```rust
/// One [`Host::pump`] or [`Host::shutdown`] per-command result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmissionResult {
    /// The submitting binding.
    pub peer: PeerHandle,
    /// The decoded command sequence, when decoding got that far.
    pub seq: Option<u64>,
    /// The terminal or retryable status.
    pub status: ReceiptStatus,
    /// Answered from the retry cache without re-execution.
    pub cached: bool,
    /// The command stayed staged (head-of-line `QueueFull`).
    pub retained_in_ingress: bool,
}

/// What one [`Host::pump`] did.
///
/// `admitted == applied + rejected` (commands removed from the staged
/// queue); `backpressured` is 0 or 1 (head-of-line stop; the command stays
/// staged); `dropped_replies` counts failure-budget drops (terminal outcome
/// retained, empty reply).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PumpSummary {
    /// Commands removed from the staged queue.
    pub admitted: usize,
    /// Removed commands whose status is `Applied` (cached retries included).
    pub applied: usize,
    /// Removed commands whose status is `Rejected`.
    pub rejected: usize,
    /// 1 when the pump stopped at a retained head, else 0.
    pub backpressured: usize,
    /// Rejection receipts dropped by the failure-response budgets.
    pub dropped_replies: usize,
    /// One result per removed command, plus the retained head (if any).
    pub results: Vec<AdmissionResult>,
}
```

`MoveAdmission` (`crates/crpg-server/src/host.rs:549-581`) verbatim:

```rust
/// What [`Host::ingest_move`] did with one lane-1 frame (D-1, D-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveAdmission {
    /// Admitted: the sequence is consumed; the receipt follows the next
    /// decision window.
    Admitted {
        /// The consumed lane-1 sequence.
        seq: u64,
    },
    /// Admitted and refused at once (HM-2 step 9): the sequence is consumed
    /// and a `Rejected(code)` receipt is queued.
    Rejected {
        /// The consumed lane-1 sequence.
        seq: u64,
        /// The receipt's refusal code.
        code: CodeV3,
    },
    /// Identical bytes of an intent already admitted: nothing new is decided;
    /// `resent` is true when its released receipt was queued again.
    Duplicate {
        /// The repeated lane-1 sequence.
        seq: u64,
        /// Whether the cached receipt was queued again (D-4).
        resent: bool,
    },
    /// Refused before admission: no sequence consumed, no receipt.
    Refused {
        /// The frame's sequence, when decoding got that far.
        seq: Option<u64>,
        /// The refusal code.
        code: CodeV3,
    },
}
```

`TransferDisposition` / `TransferRefusal` (`crates/crpg-server/src/host.rs:324-352`) verbatim:

```rust
/// The outcome of [`Host::ingest_transfer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransferDisposition {
    /// `Published` for the in-flight transfer: it is retired.
    Published,
    /// `Resync`: a fresh snapshot transfer was staged.
    Resynced,
    /// `Published` for an issued transfer that is no longer in flight.
    Stale,
    /// Refused; nothing changed (rate tokens aside, S§9.2).
    Refused(TransferRefusal),
}

/// Why [`Host::ingest_transfer`] refused a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransferRefusal {
    /// The handle is not bound.
    Unbound,
    /// The session was bound with `bind_peer` (no transfer channel).
    NotSnapshotPeer,
    /// The session's intent rate budget is spent.
    RateLimited,
    /// `crpg_net::codec_transfer::decode_up` failed.
    Malformed,
    /// The frame's epoch is not the session's.
    WrongEpoch,
    /// The frame names a transfer id this session never issued.
    UnknownTransfer,
}
```

`ResumeAnswer` (`crates/crpg-server/src/host.rs:375-397`) verbatim:

```rust
/// What `Host::resume_peer` decided. Never carries a proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResumeAnswer {
    /// `peer` is live again; `accepted` is the `0x31` result to send.
    Accepted {
        /// The resumed handle.
        peer: PeerHandle,
        /// The `0x31` result to send.
        accepted: ResumeAccepted,
    },
    /// Refused; nothing changed but the recorded time and the sweep (G-6).
    Rejected(ResumeRejected),
}

impl ResumeAnswer {
    /// `ResumeResult::Accepted(accepted)` or `ResumeResult::Rejected(r)`.
    pub fn result(&self) -> ResumeResult {
        match self {
            Self::Accepted { accepted, .. } => ResumeResult::Accepted(accepted.clone()),
            Self::Rejected(rejected) => ResumeResult::Rejected(*rejected),
        }
    }
}
```

Adapter errors (`crates/crpg-server/src/quic.rs`): `QuicHostError` (`:783-807`) verbatim — `HostClosed, HostInUse, TimeRegression, Poisoned, InvalidCredential, DuplicateCredential, InvitationLimit, UnknownInvitation, UnknownConnection, Host(HostError)`; `Display` `<VariantName> at host/quic` (`:809-825`). `Rejection` (`:304-383`) has `Hello { conn, code: CloseCode }`, `Resume { conn, code: CloseCode }`, `Ingest { conn, peer, frame, len, code: RejectionCode }`, `Transfer { conn, peer, frame, len, refusal: TransferRefusal }`, `Admission { peer, seq: Option<u64>, code: RejectionCode, cached: bool }`, `Frame { conn, peer, error: HostError }`, `Move { conn, peer, frame, len, seq: Option<u64>, code: CodeV3 }` (`:306-383`); `Display` formats are at `:385-468`. `HelloOutcome` (`:646-666`) is `Accepted { invitation, peer } | Refused { code: CloseCode } | Lost { reason }`; `ResumeOutcome` (`:709-731`) is `Accepted { invitation, peer, granted } | Refused { code } | Lost { reason }`; `FenceCause` (`:679-698`) is `Disconnected | Revoked | Narrowed | Superseded | EpochClosed | SlowConsumer | Resumed`.

### 4.2 Protocol refusal/status types in `crpg-net` (verbatim)

v1/v2 `ReceiptStatus` (`crates/crpg-net/src/protocol.rs:372-383`) and `RejectionCode` (`crates/crpg-net/src/protocol.rs:385-435`) verbatim:

```rust
/// Terminal outcome of one finalized command.
///
/// `Applied` covers accepted attacks including legal failed attacks, and
/// accepted `EndTurn`. Duplicates return the original terminal receipt; they
/// never re-execute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptStatus {
    /// The command finalized successfully (tag [`RECEIPT_TAG_APPLIED`]).
    Applied,
    /// The command finalized as rejected (tag [`RECEIPT_TAG_REJECTED`]).
    Rejected(RejectionCode),
}

/// Frozen v1 rejection codes.
///
/// Wire numeric values are frozen: new codes require a protocol version bump.
/// Codec-level shape failures use [`crate::codec::CodecError`] instead; these
/// codes are host/transport admission and gameplay outcomes carried inside
/// [`DeltaOp::Receipt`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RejectionCode {
    /// Frame exceeded its byte cap before decode.
    FrameTooLarge = 1,
    /// Bounded ingress queue was full.
    QueueFull = 2,
    /// Unknown protocol version.
    UnsupportedVersion = 3,
    /// Wrong lane or direction.
    WrongDirection = 4,
    /// Unknown message tag.
    UnknownMessage = 5,
    /// Truncated or ill-formed frame.
    Malformed = 6,
    /// A wire collection, string, or op bound was exceeded.
    LimitExceeded = 7,
    /// Per-peer rate budget exhausted.
    RateLimited = 8,
    /// Connection not authenticated.
    Unauthenticated = 9,
    /// Session epoch expired or unknown.
    SessionExpired = 10,
    /// Same seq retried with different canonical bytes; closes the epoch.
    SeqConflict = 11,
    /// New seq skipped ahead of the next expected seq; does not advance it.
    SeqGap = 12,
    /// Seq older than the retained cache; never reapplied.
    StaleSeq = 13,
    /// Sequence space exhausted; a new epoch is required.
    SeqExhausted = 14,
    /// Observed tick older than the freshness window.
    StaleTick = 15,
    /// Observed tick ahead of the server tick.
    FutureTick = 16,
    /// Actor/target not resolvable for this client (public code for
    /// missing, hidden, and foreign ids alike).
    NotAuthorized = 17,
    /// Gameplay-illegal at execution time; sim precedence authoritative.
    IllegalAction = 18,
    /// Server refuses a new peer for the proof population bound.
    ServerBusy = 19,
    /// Snapshot reassembly expired (deadline or chunk bound).
    SnapshotExpired = 20,
}
```

`protocol_v2` re-exports these two types unchanged (`crates/crpg-net/src/protocol_v2.rs:49-51`), so v2 adds no refusal code (`:34`).

v3 `RejectionCode` (`crates/crpg-net/src/protocol_v3.rs:522-586`) and `ReceiptStatus` (`:660-667`) verbatim:

```rust
/// v3 rejection codes: the frozen v1 codes `1..=20` plus `21..=30`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RejectionCode {
    /// Frame exceeded its byte cap before decode.
    FrameTooLarge = 1,
    /// Bounded ingress queue was full.
    QueueFull = 2,
    /// Unknown protocol version.
    UnsupportedVersion = 3,
    /// Wrong lane or direction.
    WrongDirection = 4,
    /// Unknown message tag.
    UnknownMessage = 5,
    /// Truncated or ill-formed frame.
    Malformed = 6,
    /// A wire collection, string, or op bound was exceeded.
    LimitExceeded = 7,
    /// Per-peer rate budget exhausted.
    RateLimited = 8,
    /// Connection not authenticated.
    Unauthenticated = 9,
    /// Session epoch expired or unknown.
    SessionExpired = 10,
    /// Same seq retried with different canonical bytes; closes the epoch.
    SeqConflict = 11,
    /// New seq skipped ahead of the next expected seq.
    SeqGap = 12,
    /// Seq older than the retained cache.
    StaleSeq = 13,
    /// Sequence space exhausted; a new epoch is required.
    SeqExhausted = 14,
    /// Observed tick older than the freshness window.
    StaleTick = 15,
    /// Observed tick ahead of the server tick.
    FutureTick = 16,
    /// Actor/target not resolvable for this client.
    NotAuthorized = 17,
    /// Gameplay-illegal at execution time.
    IllegalAction = 18,
    /// Server refuses a new peer for the proof population bound.
    ServerBusy = 19,
    /// Snapshot reassembly expired.
    SnapshotExpired = 20,
    /// The ruleset does not support the requested mode.
    ModeUnsupported = 21,
    /// The command does not apply in the encounter's current mode.
    WrongMode = 22,
    /// A stat could not be evaluated.
    StatEvaluation = 23,
    /// The encounter already ended.
    EncounterTerminal = 24,
    /// The ruleset of the request does not match the encounter's.
    RulesetMismatch = 25,
    /// The placement is already in use.
    PlacementInUse = 26,
    /// The entity is not a creature.
    NotCreature = 27,
    /// The entity already participates in the encounter.
    AlreadyParticipant = 28,
    /// The encounter has no entrants.
    NoEntrants = 29,
    /// The peer has no right to pause or unpause.
    NoPauseRight = 30,
}

/// Terminal outcome of one finalized command (wire 0, or 1 then the code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiptStatus {
    /// The command finalized successfully.
    Applied,
    /// The command finalized as rejected with a v3 code.
    Rejected(RejectionCode),
}
```

`protocol_v4` has no new refusal code: it re-exports `protocol_v3::{EncounterMode, ReceiptStatus, RejectionCode}` (`crates/crpg-net/src/protocol_v4.rs:23-24`).

`crpg_net::codec::CodecError` (`crates/crpg-net/src/codec.rs:50-70`) verbatim; mapped losslessly by `map_codec` (`crates/crpg-server/src/host/frames.rs:19-28`):

```rust
/// Shape failure of the lane-0 v1 wire.
///
/// Host/transport admission and gameplay outcomes use the frozen
/// [`RejectionCode`] inside receipts instead; this enum covers exactly the
/// codec boundary, with first-failure-wins precedence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodecError {
    /// Input (decode) or produced bytes (encode) exceed the frame cap.
    FrameTooLarge,
    /// Version byte differs from [`PROTOCOL_VERSION`].
    UnsupportedVersion,
    /// A lane byte differs from [`LANE_COMBAT`].
    WrongDirection,
    /// A discriminant tag or rejection-code byte is outside the v1 set.
    UnknownMessage,
    /// Truncated or ill-formed data, trailing bytes, zero [`NetId`],
    /// out-of-range `seq`, or unparsable ULID text.
    Malformed,
    /// A string, collection, or op-count bound was exceeded.
    LimitExceeded,
}
```

Lane-1 refusal/status types: `MoveOutcome` (`crates/crpg-net/src/movement_v4.rs:100-112`) verbatim:

```rust
/// The host's verdict on one lane-1 intent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveOutcome {
    /// The route was set; walking starts at `start_tick` (tag 0).
    Accepted {
        /// Server tick at which the actor starts moving.
        start_tick: u64,
    },
    /// A later intent for the same actor replaced this one (tag 1).
    Superseded,
    /// The intent was refused (tag 2), with a v3 code.
    Rejected(RejectionCode),
}
```

`MoveReceipt` (`movement_v4.rs:114-127`) and `MoveDown` (`:152-159`) are the wire carrier (`Receipt(MoveReceipt)`, `Sample(MoveSample)`); `Movement` policy caps are `POLICY_MOVE_INTENTS_PER_SEC = 20`, `POLICY_MOVE_INTENT_BURST = 40`, `POLICY_MOVE_IN_FLIGHT = 8` (`movement_v4.rs:65-72`).

Resume refusal types (`crates/crpg-net/src/protocol_resume.rs`): `ResumeRejection { Denied = 1, Busy = 2 }` (`:197-205`), `ResumeRejected { epoch, reason }` (`:234-241`), `ResumeResult::{Accepted(ResumeAccepted), Rejected(ResumeRejected)}` (`:243-250`); `ResumeRequest` (`:164-175`) has `epoch, fence: ConnectionFence, proof: ResumeProof, claims: Vec<LaneClaim>`; `ResumeDown` (`:278-282`) is `Ticket(ResumeTicket)` or `Answer(ResumeResult)`; the upstream request encoder is `codec_resume::encode_request` (`crates/crpg-net/src/codec_resume.rs:81`).

### 4.3 Admission-step -> refusal code mapping today

| step | source | refusal |
|---|---|---|
| ingress closed / time | `host/admission.rs:52-55` | `HostError::Closed`, `HostError::TimeRegression` (not a receipt) |
| ingress unbound / rate / frame / queue | `host/admission.rs:62-82` | `IngestDisposition::Refused { Rejected(Unauthenticated / RateLimited / FrameTooLarge / QueueFull) }` (`protocol.rs:393-434`) |
| decode (step 1) | `host/admission.rs:263-272`; `frames.rs:19-28` | `Rejected(map_codec(CodecError))` (`FrameTooLarge` 1, `UnsupportedVersion` 3, `WrongDirection` 4, `UnknownMessage` 5, `Malformed` 6, `LimitExceeded` 7); `seq: None` |
| session / epoch (step 2) | `host/admission.rs:275-288` | `Rejected(SessionExpired=10)` |
| cache conflict / seq (step 3) | `host/admission.rs:296-327` | `SeqConflict=11` (+ fence), `SeqExhausted=14`, `SeqGap=12`, `StaleSeq=13`; identical canonical -> cached status |
| freshness (step 4) | `host/admission.rs:329-335` | `FutureTick=16`, `StaleTick=15` |
| resolution (step 5) | `resolve.rs:17-99`; `admission.rs:339-347` | v1/v2: `NotAuthorized=17` for any failure; v3/v4: `NotAuthorized=17` for actor/target/control/grant/RequestMode-right, `NoPauseRight=30` for Pause/Unpause without the matching right; `scope` area mismatch -> `NotAuthorized` |
| action legality (step 6) | `admission.rs:361-389`, `receipts.rs:76-99` | v3/v4 `refusal_code(true, error) = code(error)` (`ModeUnsupported=21`, `WrongMode=22`, `StatEvaluation=23`, `EncounterTerminal=24`, `RulesetMismatch=25`, `PlacementInUse=26`, `NotCreature=27`, `AlreadyParticipant=28`, `NoEntrants=29`, else `IllegalAction=18`); v1/v2 always `IllegalAction=18`; `last_combat_error = Some(error)` only when `error` is `Some` (`admission.rs:646-648`) |
| move legality (step 6) | `admission.rs:401-427` | turn/move `CombatError` via `code(&error)` for v3/v4 or `IllegalAction` for v1/v2; route failure / non-combat move error -> `IllegalAction=18` |
| reservation | `accept.rs:306-340`; `admission.rs:434-435` | `HostError::CounterExhausted` or `Step::Blocked` -> `AdmissionResult { status: Rejected(QueueFull=2), retained_in_ingress: true }` (`admission.rs:118-134`) |
| v3/v4 receipt gate / throttle | `admission.rs:633-640`, `host_v3.rs:106-118` | v3 never blocks: receipt dropped if no room or gate not `Open` (`Gate::Over` closes throttle `:637-639`); reply still terminal in cache |
| v1/v2 egress no room | `admission.rs:641-642` | `Step::Blocked` (head stays staged, `QueueFull=2` at pump) |

`trusted_status`/`trusted_code` (`crates/crpg-server/src/host/receipts.rs:101-143`) projects a v3 receipt onto the v1 public `AdmissionResult` type: v3 code `21..=29` reads `IllegalAction`, `30` (`NoPauseRight`) reads `NotAuthorized` (`:121-131`); `cached_status_v3` returns the exact v3 code (`host/transfer.rs:162-179`). `AdmissionResult` / `PumpSummary` carry `ReceiptStatus` (v1 type), not v3 codes (`host.rs:414-447`).

### 4.4 Two-fault precedence possible today, and tests that pin it

- **Ingress**: closed > time regression > unbound > rate (both frame and byte buckets) > frame cap > ingress room. `host/admission.rs:52-82`; pinned by `crates/crpg-server/tests/host_capture.rs:2145` (`error_precedence_matrix`: unbind `gone` -> Unauthenticated at `:2153-2161`, `ingest(peer, bytes, now-1)` -> TimeRegression at `:2162-2165`, rate before frame cap at `:2197-2202`) and `crates/crpg-server/tests/host_lane1.rs:1647` (`d5_precedence_pairs`: Closed > TimeRegression, regression > unbound handle, spent intent buckets > frame cap, frame cap > full ingress at `:1648-1747`). Additional capacity/rate tests: `crates/crpg-server/tests/audit_gaps.rs:162` (`ingress_per_peer_cap_refuses_and_admits_after_drain`), `crates/crpg-server/tests/host_rate_policy.rs:208` (`lane0_byte_room_refuses_before_frame_room`), `:196` (`lane0_size_cap_precedes_queue_room`).
- **Admission pipeline**: decode > session epoch > cache-first seq checks > freshness > resolution > gameplay legality > reservation. `host/admission.rs:262-435`; pinned by `crates/crpg-server/tests/host_capture.rs:2145` (`error_precedence_matrix`: truncated wrong-epoch -> Malformed at `:2216-2234`; gap with future tick -> SeqGap at `:2223-2229`; future tick with unmapped actor -> FutureTick at `:2238-2243`; out-of-turn / mapped checks `:2256-2278`) and `crates/crpg-server/tests/host_v3_publish.rs:1866` (`d11_intent_precedence`: uncontrolled actor `Pause` -> v1 `NotAuthorized` at `:1878-1884`; controlled actor without right `Pause` -> v3 `NoPauseRight` and v1 `NotAuthorized` at `:1885-1891`; unmapped target -> `NotAuthorized` at `:1892-1898`; future tick with no right -> `FutureTick` at `:1899-1906`; seq gap with unmapped actor -> `SeqGap` and no cache entry at `:1907-1914`). `host_capture.rs:1837` (`sequence_precedence_and_eviction`) pins seq/exhaustion/eviction.
- **Host API parameter pairs** (`HostError` precedence):
  - `bind_v3_peer`: `Closed` > `TimeRegression` > `InvalidControl` > `InvalidGrants` (disclosure then facts) > `ServerBusy`; pinned by `crates/crpg-server/tests/host_v3_session.rs:1236` (`c10_precedence_pairs`, lines `:1247-1320`) and `bindings.rs:161-199`.
  - `set_fact_grants`: `Closed` > `UnknownPeer` > `NotV3Peer` > `InvalidGrants` (`bindings.rs:317-330`); `set_pause_rights` shares first three (`bindings.rs:335-347`); pinned `host_v3_session.rs:1322-1376`.
  - `bind_v4_peer` / `set_position_withheld`: `Closed` > `TimeRegression` > `InvalidControl` > `InvalidGrants` > `ServerBusy` (`bindings.rs:205-250`) and `Closed` > `UnknownPeer` > `NotV4Peer` > `InvalidGrants` (`bindings.rs:261-296`); pinned `crates/crpg-server/tests/host_v4_session.rs:1449` (`b6_errors_and_precedence`: pairs at `:1480-1489`, `:1499-1508`, `:1519-1533`) and `:1883` (`b11_bind_v4_keeps_v3_precedence`, lines `:1946-2029`).
  - `set_grants` / `set_control` / `set_settings` / `begin_grace` / `resume_peer` / `check_frame` precedence are documented and tested by `crates/crpg-server/tests/host_pause.rs:1413` (`precedence_pairs`), `crates/crpg-server/tests/host_reconnect.rs:1381` (`not_resumable_and_precedence`), `crates/crpg-server/tests/host_reconnect_contract.rs:412` (`forged_and_misdirected_requests_are_denied`), and implementation at `host/pacing.rs:34-50` (Closed > TimeRegression > InvalidSettings), `host/reconnect.rs:32-55`, `:70-121`, `:147-348`, `:357-366`.
  - Host action/mode: `host/ops.rs:69-87`, `:95-112`; pinned `crates/crpg-server/tests/host_ops.rs:614` (`host_action_precedence`) and `:694` (`request_mode_precedence`), `host_pause.rs:419` (`settings_defaults_and_validation`), `host_pause.rs:1413`.
  - Movement host API: `host/movement.rs:28-76`, `:84-100`, `:102-181`; pinned `crates/crpg-server/tests/host_nav.rs:893` (`a5_move_to_refusals`, plus `a6_halt_and_place`, `a7_host_move_turn_based` in the same suite).
  - Transfer ingest: `host/transfer.rs:24-143`: `Closed` (`:30-32`), `TimeRegression` (`:33`), unbound (`:47-49`), non-snapshot (`:50-54`), rate (`:57-61`), malformed codec (`:64-74`), wrong epoch (`:75-80`), `Published` in-flight/stale/unknown (`:81-98`), `Resync` after > issued unknown (`:99-115`); pinned by `crates/crpg-server/tests/host_transfer.rs:1446` (`ingest_transfer_precedence_and_refusals`: time regression `:1463-1468`, unbound garbage `:1470-1477`, non-snapshot `:1479-1495`, malformed list `:1497-1515`).
  - QUIC hello/resume/admission precedence: `host/quic.rs` handshake path (`:1487-1579`), publish order tests `crates/crpg-server/tests/host_quic_move.rs:906` (`q2_hello_and_invitation_precedence`), `:2068` (`q6_seq_conflict_then_unauthenticated`), `crates/crpg-server/tests/host_quic.rs:1400` (`refusals_map_to_close_codes`), and `host/quic.rs` refusal mapping docs/tests.
- **Lane-1 admission pairs**: `lane1.rs:49-168`: closed > time > unbound > buckets > frame cap > ingress room > version > decode > epoch > duplicate > seq range > move bucket > in-flight/room > actor resolution at step 9. Pinned by `crates/crpg-server/tests/host_lane1.rs:1647` (`d5_precedence_pairs`) and `crates/crpg-server/tests/host_lane1.rs:1162` (`d4_admission_refusals`), `:989` (`d3_decision_refusals`), `:2243` (`d8_rejected_resend_spends_refilled_token`), `:2758` (`d2_canonical_duplicate_and_conflict`); lane-1 decision/retry tests in `host_quic_move.rs:1810` (`q6_refusals_dropped_or_fenced`), `host_quic_move.rs:2022` (`q6_rejected_continues`), `host_quic_move_resume.rs:1102` (`refused_lane1_frames_are_rejections`).

For AT3's three two-fault cases, the current host analog is visible in `host_v3_publish.rs:1866` (`d11_intent_precedence`): uncontrolled actor asking `Pause` reports the control/right fault (`NotAuthorized`) before `NoPauseRight` (`:1878-1891`); an unmapped target reports `NotAuthorized` before gameplay legality (`:1892-1898`); a future tick with an uncontrolled actor reports `FutureTick` before resolution (`:1899-1906`); a seq gap with an unmapped actor reports `SeqGap` before resolution (`:1907-1914`). There is no v5 `Operation` intent or A1.3 step-numbered typed refusal on this base (no `IntentBody` event carries an operation id; `crates/crpg-net/src/protocol_v4.rs:93-122` is the newest intent vocabulary), so the AT3 "unknown id / wrong argument category / rest during encounter / uncontrolled actor" cases cannot be produced by the host today.

## 5. Accepted evidence today

### 5.1 Types (verbatim) and where they are produced

`CapturedOutcome`, `CapturedHealth`, `CapturedTurn`, `CapturedView`, `CapturedRecord`, `HostOp`, `HostRecord`, `CaptureEntry` (`crates/crpg-server/src/capture.rs:74-201`) are verbatim:

```rust
/// The symbolic fields of one returned `ActionOutcome`.
///
/// `roll`, `margin`, and `target_died` are never stored anywhere; `outcome`
/// is T020's symbolic text for the same operation and `damage` is the
/// reported, possibly overkill, flat amount.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedOutcome {
    /// The acting combatant.
    pub actor: EntityId,
    /// The targeted combatant.
    pub target: EntityId,
    /// The ability that was used.
    pub ability: Ulid,
    /// `critical_success`, `success`, `failure`, `critical_failure`, or
    /// `custom:<0..255>` without leading zeros.
    pub outcome: String,
    /// The reported flat damage.
    pub damage: u32,
}

/// One involved entity's permitted health state for one peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedHealth {
    /// The peer's replica id for the entity.
    #[serde(with = "net_id")]
    pub entity: NetId,
    /// Current health.
    pub health: u32,
    /// Maximum health.
    pub max_health: u32,
    /// Terminal flag.
    pub dead: bool,
}

/// Permitted turn state for one peer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedTurn {
    /// The active head when disclosed to the peer, else `None`.
    #[serde(with = "opt_net_id")]
    pub active: Option<NetId>,
    /// The combat round widened from the persisted counter.
    pub round: u64,
}

/// One peer's permitted post-state for one accepted command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedView {
    /// The peer's session epoch.
    pub epoch: [u8; 16],
    /// At most three entries, ascending `NetId`.
    pub health: Vec<CapturedHealth>,
    /// Present only when the peer holds the `turn_state` grant.
    #[serde(deserialize_with = "required_option")]
    pub turn: Option<CapturedTurn>,
}

/// One accepted command's captured evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedRecord {
    /// Monotonic capture number from 1.
    pub capture_seq: u64,
    /// The originating session epoch.
    pub epoch: [u8; 16],
    /// Always `LANE_COMBAT`.
    pub lane: u8,
    /// The originating command sequence.
    pub seq: u64,
    /// Exclusive start of the history range: events are
    /// `(history_start, history_end]`.
    pub history_start: u64,
    /// Inclusive end of the history range.
    pub history_end: u64,
    /// The returned outcome; `None` for an accepted `EndTurn`.
    #[serde(deserialize_with = "required_option")]
    pub outcome: Option<CapturedOutcome>,
    /// The authoritative tick the command finalized at.
    pub processed_tick: u64,
    /// The exact history range, cloned before the sim acknowledgement.
    pub events: Vec<HistoryEnvelope>,
    /// At most eight views, ascending epoch bytes; trusted capture only.
    pub views: Vec<CapturedView>,
}

/// What made a host record (serde `snake_case`: "tick", "action",
/// "turn_timer").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostOp {
    /// `Host::tick` or `Host::advance`'s tick.
    Tick,
    /// `Host::host_action` (T141a).
    Action,
    /// The turn timer's `EndTurn` (T141b).
    TurnTimer,
}

/// One host operation's captured evidence. Field order is the JSON order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostRecord {
    /// Shares the journal's numbering with [`CapturedRecord`].
    pub capture_seq: u64,
    /// What made the record.
    pub op: HostOp,
    /// Exclusive start of the history range: events are
    /// `(history_start, history_end]`, never empty.
    pub history_start: u64,
    /// Inclusive end of the history range.
    pub history_end: u64,
    /// `server_tick()` after the operation.
    pub processed_tick: u64,
    /// The operation's envelopes, `1..=MAX_HOST_RECORD_EVENTS`.
    pub events: Vec<HistoryEnvelope>,
}

/// One capture-journal entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaptureEntry {
    /// An accepted peer command.
    Command(CapturedRecord),
    /// A host operation that journaled at least one event.
    Host(HostRecord),
}
```

`DeliveryKind` / `DeliveryEntry` (`crates/crpg-server/src/host.rs:268-290`) verbatim:

```rust
/// What a delivery entry carries, so an adapter picks the channel without
/// reading bytes (T024 S§4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeliveryKind {
    /// A lane-0 delta frame (the host's `ProtocolSelection`, or v3 in a
    /// session bound with `bind_v3_peer`).
    Delta,
    /// A snapshot-transfer frame (`crpg_net::codec_transfer`, first byte 0x81,
    /// or `0x82` in a v3 session).
    Transfer,
}

/// One unacknowledged delivery entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryEntry {
    /// Position in this session's delivery order, from 1, never reused
    /// within the session (S§6).
    pub ordinal: u64,
    /// Delta or transfer frame.
    pub kind: DeliveryKind,
    /// The encoded frame.
    pub bytes: Vec<u8>,
}
```

`CacheEntry` (private, `crates/crpg-server/src/host.rs:704-718`) holds the retry cache: `seq`, `canonical: Vec<u8>`, `status: ReceiptV3`, `processed_tick: u64`, `receipt: Option<(u64, u64)>` (delivery generation, ordinal), `bytes: usize` (canonical + receipt-only template). `Push_frames` (`frames.rs:86-109`) assigns `ordinal` and `event_seq` and accounts `log_bytes` / host egress bytes.

### 5.2 What is recorded/returned on an accepted command

- **Receipt status**: accepted command returns `ReceiptStatus::Applied` in `AdmissionResult { status, cached: false, retained_in_ingress: false }` (`admission.rs:484`, `:607`, `:651-660`; `PumpSummary.applied` increments at `:109-111`). `receipt_op`/`encode_frame` build the v1/v2 `DeltaOp::Receipt` (`receipts.rs:17-30`; `frames.rs:54-84`); v3/v4 receipt is `ReceiptV3::Applied` in `receipt_op_v3`/`receipt_template_len` (`receipts.rs:145-159`; `accept.rs:270-305`). `receipt_ref = Some((session.generation, session.next_ordinal))` is recorded for the originator (`accept.rs:166-168`) and stored in the cache entry after v3 commit (`accept.rs:241-246`, `:250-262`).
- **Captured record**: `capture_accepted` appends one `CaptureEntry::Command(CapturedRecord)` per accepted command (`accept.rs:195-234`), with `capture_seq = last_capture + 1` (`:196`), `lane: LANE_COMBAT` (`:198`), `seq`, `epoch`, `history_start = before`, `history_end = after`, `outcome`, `processed_tick`, `events`, `views` (`:195-206`). `capture_outcome` derives the outcome text from the journaled `ActionResolved` and cross-checks the returned `ActionOutcome`'s `actor, target, ability, outcome, damage` fields (`records.rs:68-102`); `roll`, `margin`, `target_died` are never stored (`capture.rs:74-78`; `ActionOutcome` fields `crates/crpg-sim/src/combat/definition.rs:945-965`). `involved_entities` is actor, target and incoming active head (`records.rs:15-32`). `views` hold permitted health/turn per peer (`accept.rs:144-181`, `:187-194`; `peer_view.rs:143-181`).
- **v3/v4 accepted evidence**: the page plan `PagePlan` (`host_v3.rs:226-245`) carries projected views, frames `(event_seq, bytes)`, optional clock/host-facts image and `capture: Option<CapturedView>`; `plan_v3_page`/`plan_v4_page` compute the page on clones (`replication.rs:453-586`, `:592-738`); `commit_v3` logs frames and installs views (`replication.rs:852-896`); `capture_accepted` adds a `CapturedView` only for a delivered plan with `plan.capture` Some (`accept.rs:187-192`). `V3Stage` is snapshot staging (`host_v3.rs:196-220`) with outbox bounds `OUTBOX_MAX_ENTRIES = 90`, `OUTBOX_MAX_BYTES = 2_852_148` (`host_v3.rs:37-48`), and v4 `OUTBOX_MAX_ENTRIES_V4 = 94`, `OUTBOX_MAX_BYTES_V4 = 2_880_916` (`host_v4.rs:37-53`). `CapturedView` is only included for a v3/v4 session when frames were pushed (`accept.rs:187-192`).
- **Delivery entries**: v1/v2 accepted frames are pushed by `push_frames` to the session log (`accept.rs:235-238`); v3/v4 pages are logged by `commit_v3` → `push_frames` (`replication.rs:870-873`); `DeliveryEntry` is built by `take_delivery_entries` (`delivery.rs:29-49`), with ordinal, kind, bytes; `acknowledge_delivery` retires entries by ordinal (`delivery.rs:56-85`). Snapshot transfer frames (`Begin`/`Chunk`/`Cancel`) also use `LoggedFrame` with `event_seq: None` (`replication.rs:122-138`; `transfer.rs:45-143`).
- **Host records**: host operations that journal at least one event append `CaptureEntry::Host(HostRecord)` (`ops.rs:308-332`); the `capture_seq` counter is shared with command records (`capture.rs:175-201`). `HostRecord` checks use `MAX_HOST_RECORD_EVENTS` and `MAX_HOST_RECORD_BYTES` (`records.rs:41-66`).
- **What host operations do not produce**: a zero-event host operation makes no record (`ops.rs:244-248`); `request_mode` and `request_mode_op` journal no event (`host/ops.rs:104-112`; sim `history.rs:1100-1114`); `Host::tick` for TB-only/no encounter records nothing (`ops.rs:22-48`; `is_real_time` `:190-197`).
- **Accepted evidence includes the synthetic `CombatAction::Stop`**: for every accepted non-`Action` intent (`Pause`, `Unpause`, `Mode`, and direct `Move`), `evidence = CombatAction::Stop { actor: resolved.actor }` (`admission.rs:486-493`); for the real-time approach branch the action itself is passed (`:483`), and for `Action` the action is passed (`:488-489`). The old `host.rs:2507-2512` cited by ADR-0039 A1.5 is now this code at `host/admission.rs:488-493` (the file was split by F0d-2; `host.rs:53-74` lists the child modules).

### 5.3 Capture bounds (`crates/crpg-server/src/capture.rs`, verbatim constants)

```rust
/// Maximum retained capture records.
pub const MAX_CAPTURE_RECORDS: usize = 4096;
/// Maximum retained capture bytes (compact `serde_json` record lengths).
pub const MAX_CAPTURE_BYTES: usize = 8 * 1024 * 1024;
/// Maximum compact `serde_json` length of one record, retained history and
/// per-peer post-state included; the worst-case shape is measured by test.
pub const MAX_CAPTURE_RECORD_BYTES: usize = 16 * 1024;
/// Maximum records returned by one `Host::read_captures` page.
pub const MAX_CAPTURE_PAGE: usize = 256;
/// Maximum history envelopes one command produces:
/// `ActionResolved` + `Died` + `TurnStarted` | `EncounterEnded`. This is the
/// turn-based worst case; bound checks use
/// [`MAX_NEW_EVENTS_PER_COMMAND_RT`].
pub const MAX_NEW_EVENTS_PER_COMMAND: usize = 3;
/// Maximum history envelopes one peer command journals once an encounter is
/// real-time capable: ActionResolved + Died + ModeChanged + RoundStarted.
pub const MAX_NEW_EVENTS_PER_COMMAND_RT: usize = 4;
/// Maximum envelopes in one host record: one sim journal's worth.
pub const MAX_HOST_RECORD_EVENTS: usize = crpg_sim::MAX_HISTORY_EVENTS;
/// Maximum compact `serde_json` length of one host record: one sim journal's
/// canonical bytes plus 64 KiB for brackets, commas and the record's fields.
pub const MAX_HOST_RECORD_BYTES: usize = crpg_sim::MAX_HISTORY_BYTES + 65_536;
const _: () = assert!(
    MAX_HOST_RECORD_BYTES >= crpg_sim::MAX_HISTORY_BYTES + 2 * crpg_sim::MAX_HISTORY_EVENTS + 1_024
);
/// Maximum delivery ops per command per peer: receipt + events + state ops.
pub const MAX_DELIVERY_OPS_PER_COMMAND: usize = 8;
/// Maximum encoded delivery frame bytes per command per peer; the
/// worst-case frame is measured by test.
pub const MAX_DELIVERY_BYTES_PER_COMMAND_PEER: usize = 2048;

/// Maximum health entries in one [`CapturedView`]: actor, target, and the
/// incoming active head (T022 §4/§7).
pub(crate) const MAX_VIEW_HEALTH: usize = 3;
/// Maximum views in one record: one per bound peer.
pub(crate) const MAX_RECORD_VIEWS: usize = 8;
/// Maximum outcome text bytes (the T020/T021 string bound).
pub(crate) const MAX_OUTCOME_BYTES: usize = 256;
```

Line citations: `MAX_CAPTURE_RECORDS` `capture.rs:36`; `MAX_CAPTURE_BYTES` `:38`; `MAX_CAPTURE_RECORD_BYTES` `:41`; `MAX_CAPTURE_PAGE` `:43`; `MAX_NEW_EVENTS_PER_COMMAND` `:48`; `MAX_NEW_EVENTS_PER_COMMAND_RT` `:51`; `MAX_HOST_RECORD_EVENTS` `:53`; `MAX_HOST_RECORD_BYTES` `:56`; `MAX_DELIVERY_OPS_PER_COMMAND` `:61`; `MAX_DELIVERY_BYTES_PER_COMMAND_PEER` `:64`; `MAX_VIEW_HEALTH` `:68`; `MAX_RECORD_VIEWS` `:70`; `MAX_OUTCOME_BYTES` `:72`. Compiled test pins in `capture.rs:484-490`: `MAX_NEW_EVENTS_PER_COMMAND == 3`, `MAX_NEW_EVENTS_PER_COMMAND_RT == 4`, `MAX_HOST_RECORD_EVENTS == 4096`, `MAX_HOST_RECORD_BYTES == 1_114_112`.

Retained host state fields: `captures: VecDeque<CaptureEntry>`, `capture_lens: VecDeque<usize>`, `capture_bytes`, `capture_acknowledged`, `last_capture` (`host.rs:986-990`); `reserve_host_record` checks `last_capture >= u64::MAX - 1 -> CounterExhausted`, `captures.len() + 1 > MAX_CAPTURE_RECORDS || capture_bytes + MAX_HOST_RECORD_BYTES > MAX_CAPTURE_BYTES -> CaptureFull` (`ops.rs:198-209`). `accepted_room` reserves one command record (or two when pages bound: `MAX_CAPTURE_RECORD_BYTES + MAX_HOST_RECORD_BYTES`) (`accept.rs:307-325`), checks `history.pending_len() + MAX_NEW_EVENTS_PER_COMMAND_RT > MAX_HISTORY_EVENTS` (`:323`), and per-v1/v2-session egress room (`:326-339`). Read/ack errors `HostError::InvalidPageLimit`, `StaleCaptureCursor`, `FutureCaptureCursor` at `accept.rs:416-430`; ack through last capture at `:445-466` (`FutureCaptureCursor` past `last_capture`); `capture_acknowledged` / `last_capture` getters `:469-476`.

## 6. Calls from `crpg-server` into `crpg-sim` that change authoritative state

All production call sites below are the only direct `HistoryWorld` mutation calls found in `crates/crpg-server/src` (excluding test modules). `HistoryWorld::commit` itself is private to `crpg-sim` (`crates/crpg-sim/src/history.rs:1214`); the server never calls a free `perform_action`/`perform_move` directly.

`crpg-sim` signatures (`crates/crpg-sim/src/history.rs`) verbatim line refs:

```rust
pub fn bind_nav(&mut self, revision: NavRevision) -> Result<Vec<(EntityId, RouteTag)>, HistoryError> // :515
pub fn place(&mut self, entity: EntityId, position: [crpg_core::Fx16_16; 3]) -> Result<(), HistoryError> // :528
pub fn set_route(&mut self, entity: EntityId, route: MoveRoute) -> Result<Option<RouteTag>, HistoryError> // :541
pub fn clear_route(&mut self, entity: EntityId) -> Result<Option<RouteTag>, HistoryError> // :556
pub fn perform_move(&mut self, actor: EntityId, route: &MoveRoute) -> Result<MoveOutcome, HistoryError> // :569
pub fn run_script<R>(&mut self, script: impl FnOnce(&mut World) -> R) -> Result<R, HistoryError> // :748
pub fn tick(&mut self) -> Result<(), HistoryError> // :873
pub fn tick_with_movement(&mut self) -> Result<Vec<MovementFact>, HistoryError> // :881
pub fn start_encounter(&mut self, spec: &EncounterSpec<'_>) -> Result<(), HistoryError> // :929
pub fn start_encounter_in_mode(&mut self, spec: &EncounterSpec<'_>, mode: EncounterMode) -> Result<(), HistoryError> // :936
pub fn start_encounter_with_members(&mut self, spec: &EncounterSpec<'_>, mode: EncounterMode, members: &[Entrant]) -> Result<(), HistoryError> // :969
pub fn join_encounter(&mut self, joiner: &Entrant) -> Result<(), HistoryError> // :1001
pub fn leave_encounter(&mut self, entity: EntityId) -> Result<(), HistoryError> // :1027
pub fn perform_action(&mut self, action: &CombatAction) -> Result<Option<ActionOutcome>, HistoryError> // :1056
pub fn end_encounter(&mut self) -> Result<EncounterSummary, HistoryError> // :1083
pub fn request_mode(&mut self, mode: EncounterMode) -> Result<(), HistoryError> // :1105
pub fn acknowledge(&mut self, through: u64) -> Result<(), HistoryError> // :1189
```

Mobile call sites (file:line, enclosing function):

| call site | function | sim call |
|---|---|---|
| `crates/crpg-server/src/host/admission.rs:456` | `Host::admit` approach branch | `self.history.perform_action(&CombatAction::Stop { actor })` |
| `crates/crpg-server/src/host/admission.rs:495` | `Host::admit` `Intent::Action` | `self.history.perform_action(&action)` |
| `crates/crpg-server/src/host/admission.rs:516` | `Host::admit` `Intent::Mode` | `self.history.request_mode(mode)` |
| `crates/crpg-server/src/host/admission.rs:537` | `Host::admit` `Intent::Move` | `self.history.perform_move(resolved.actor, &route)` |
| `crates/crpg-server/src/host/ops.rs:41` | `Host::tick` | `self.history.tick()` |
| `crates/crpg-server/src/host/ops.rs:80` | `Host::run_host_action` | `self.history.perform_action(action)` |
| `crates/crpg-server/src/host/ops.rs:106` | `Host::request_mode_op` | `self.history.request_mode(mode)` |
| `crates/crpg-server/src/host/movement.rs:35` | `Host::bind_nav_mesh` | `self.history.bind_nav(revision)` |
| `crates/crpg-server/src/host/movement.rs:49` | `Host::bind_nav_mesh` | `self.history.place(entity, position)` (off-mesh movers) |
| `crates/crpg-server/src/host/movement.rs:95` | `Host::place` | `self.history.place(entity, position)` |
| `crates/crpg-server/src/host/movement.rs:120` | `Host::move_to` | `self.history.set_route(actor, route)` |
| `crates/crpg-server/src/host/movement.rs:136` | `Host::halt` | `self.history.clear_route(actor)` |
| `crates/crpg-server/src/host/movement.rs:174` | `Host::host_move` | `self.history.perform_move(actor, &route)` |
| `crates/crpg-server/src/host/lane1.rs:418` | `Host::decide_move_outcome` (`MoveTo`) | `self.history.set_route(actor, route)` |
| `crates/crpg-server/src/host/lane1.rs:440` | `Host::decide_move_outcome` (`Halt`) | `self.history.clear_route(actor)` |
| `crates/crpg-server/src/host/pages.rs:100` | `Host::run_page_pass` | `self.history.run_script(\|world\| bound.interpreter.advance(world, &events, bound.limits))` |
| `crates/crpg-server/src/host/accept.rs:58` | `Host::commit_accepted` | `self.history.acknowledge(after)` |
| `crates/crpg-server/src/host/ops.rs:329` | `Host::finish_host_op` | `self.history.acknowledge(after)` |

No production call exists in `crates/crpg-server/src` to `start_encounter*`, `join_encounter`, `leave_encounter`, `end_encounter`, `spawn`, `despawn`, `register_creature`, `set_continuation`, `open_dialogue`, `set_dialogue_node`, `close_dialogue`, `set_quest_state`, `remove_quest`, `tick_with_movement`, or free `crpg_sim::perform_action`/`perform_move`/`request_mode` (the only appearances are `HistoryWorld` methods above or test modules; `run_script` reaches script-state mutation only through the `crpg_script::Interpreter::advance` closure at `host/pages.rs:100`). Constructors/load: `Host::new` calls `HistoryWorld::new(seed)` (`crates/crpg-server/src/host.rs:1024-1026`); `Host::from_history` accepts a caller-built `HistoryWorld` and rejects non-empty journal with `PendingHistory` (`host.rs:1031-1040`); `checkpoint::load_checkpoint` deserializes `HistoryWorld` via `HistoryWorld::deserialize` (`checkpoint.rs:594-597`).

Read-only `crpg-sim` calls in the path (no state mutation): `validate_action` (`host/admission.rs:361,408,586`; `host/movement.rs:165`; `host/ops.rs:78`; `host/approach.rs:277`; `host/resolve.rs:173`; `crpg-sim` def `crates/crpg-sim/src/combat/plan.rs:252`), `validate_move` (`host/admission.rs:418`; `host/movement.rs:168`; def `crates/crpg-sim/src/movement.rs:859`), `plan_route` uses `snap`/`World::movers` (`nav.rs:102-132`; sim `snap` at `crates/crpg-sim/src/movement.rs:384`), `legal_actions` (`host/read.rs:49,107`; def `crates/crpg-sim/src/combat/plan.rs:496`), `history_hash` (`host.rs:1131-1133`), `HistoryWorld::read_after` (`host/accept.rs:103-106`, `host/ops.rs:268-269`; def `history.rs:1149`), `last_sequence`/`pending_len`/`world` (`host.rs:1120-1122`, `host.rs:1036`, `host/ops.rs:39`, etc.), `world.tick().get()` (`host.rs:1121`; `checkpoint.rs:208`), and sim free predicates `fight_is_live` (`host/ops.rs:137,173`; `host/ai.rs:145`; `host/approach.rs:41,244`; `host/read.rs:82`; def `crates/crpg-sim/src/combat/definition.rs:204`), `engagement_due` (`host/pacing.rs:126`; def `combat/definition.rs:464`), `opposed` (`host/resolve.rs:174`; def `combat/definition.rs:193`).

## 7. Controls that stay closed (A1.9) as they appear in each protocol version

A1.9 (`docs/adr/0039-crpg-range-and-scope.md:730-736`) lists `Pause`, `Unpause`, `RequestMode`, `DeclareMove` on its own lane with rate caps, admission, resume and acknowledgement as host/session policy, not operations. Current code map:

- **Version selection / admission (join)**: transport handshake ALPNs `crpg-lane0/1`, `crpg-lane0/2`, `crpg-lane0/3` (`crates/crpg-net-quic/src/handshake.rs:13-25`; hello/welcome wire version rules `:259-384`); host binding is `Host::bind_peer` (v1), `Host::bind_snapshot_peer` (v2 `/2`, also `/3` framing path `quic.rs:1498-1550`), `Host::bind_v3_peer` (v3 direct host API, `host/bindings.rs:161-199`), `Host::bind_v4_peer` (v4 `/3`, `host/bindings.rs:205-250`; called at `quic.rs:1523-1529`). Invitations/credentials are registered host-side (`QuicHost::register_invitation` `quic.rs:2485`, `register_v4_invitation` `:2530`); a hello decision is `HelloDecision`/`HelloOutcome` (`quic.rs:637-666`). Join/leave are not `IntentBody` variants in any version (`protocol.rs:269-279`, `protocol_v3.rs:705-727`, `protocol_v4.rs:95-122`); `HistoryEvent::Joined`/`Left` are journal events, not controls (`crates/crpg-sim/src/history.rs:1013-1016`, `:1040-1041`).
- **Leave / disconnect**: `Host::unbind_peer` (`host/bindings.rs:357-374`), `Host::shutdown` (`host/ops.rs:340-365`), `QuicHost::disconnect` (`quic.rs:2700`), connection close -> `Host::unbind_peer` (`quic.rs:1196-1204`, `:1389`, `:2357`, `:2446`, `:2583`). No wire `Leave` intent; `Left` is a journal/published event (`protocol_v3.rs:71-73` tag 18; `protocol_v4.rs:153-165` wraps v3 tags).
- **Acknowledge**: client `observed_tick` is advisory only in v1/v2/v3/v4 intent headers (`protocol.rs:249-257`; `protocol_v3.rs:688-701`; `protocol_v4.rs:78-91`); host-side delivery acknowledgement is the trusted `Host::acknowledge_delivery(peer, through)` (`host/delivery.rs:51-85`), capture ack `Host::acknowledge_captures` (`host/accept.rs:441-466`), and QUIC adapter `QuicHost::acknowledge_captures` (`quic.rs:2776`) / `HostCall::AcknowledgeDelivery` (`quic.rs:541-547`). v1/v2 wire has no client ack message; v2/v3 snapshot transfer uses upstream `TransferUp::Published`/`Resync` (`protocol_transfer.rs:251-270`) and `Host::ingest_transfer` (`host/transfer.rs:24-143`). v3/v4 resume has advisory `LaneClaim` (`protocol_resume.rs:141-149`, `ResumeRequest.claims` `:164-175`).
- **Pause / Unpause**: v1/v2 have no Pause/Unpause bodies (`protocol.rs:269-279`); v3 and v4 have `IntentBody::{Pause, Unpause}` (`protocol_v3.rs:718-721`, tags 3/4 at `:48-51`; `protocol_v4.rs:106-110`, same tags) and require `PauseRights::{pause, unpause}` (`protocol_v3.rs:258-263`; host check `resolve.rs:86-88` -> `NoPauseRight`; host facts `HostFacts` carries rights/auto_pause/timer `protocol_v3.rs:267-275`). Operator controls are trusted host methods `Host::pause` (`host/pacing.rs:60-71`), `Host::unpause` (`:75-86`), `Host::set_settings` (`:33-51`), with wire `PauseReason`/`AutoPauseTrigger` (`protocol_v3.rs:154-217`) and adapter pass-throughs `QuicHost::pause`/`unpause` (`quic.rs:2754`, `:2766`). `Host::set_pause_rights` (`host/bindings.rs:335-347`) is trusted.
- **Mode request**: v1/v2 cannot encode `RequestMode` (`protocol.rs:269-279`); v3/v4 `IntentBody::RequestMode { mode }` (tag 5, `protocol_v3.rs:722-726`, `:51-53`; `protocol_v4.rs:111-115`) requires `v3.rights.pause` (`resolve.rs:89-90` -> `NotAuthorized`), calls `HistoryWorld::request_mode` (`admission.rs:516`); trusted operator path `Host::request_mode` (`host/ops.rs:95-112`) and `advance` engagement request (`host/pacing.rs:126-130`); adapter `QuicHost::drive_ai`/`advance` (`quic.rs:2721-2752`).
- **DeclareMove / movement lane**: v1/v2/v3 have no `DeclareMove` in their `IntentBody` (`protocol.rs:269-279`; `protocol_v3.rs:705-727`); v4 lane 0 has `IntentBody::DeclareMove { destination }` (tag 6, `protocol_v4.rs:116-121`, `:29-30`, codec `codec_v4.rs:192-212`), handled by `resolve_v3:94-96` and the `Intent::Move` checks (`admission.rs:401-427`). v4 lane 1 is a separate stream/frame with first byte `0xA1` (`movement_v4.rs:203-254`; ALPN `/3` and lane-1 stream in `crpg-net-quic/src/handshake.rs:19-25`, `:92-130`) and `MoveIntent`/`MoveBody` only (`movement_v4.rs:74-98`); its host caps are policy constants `POLICY_MOVE_INTENTS_PER_SEC = 20`, `POLICY_MOVE_INTENT_BURST = 40`, `POLICY_MOVE_IN_FLIGHT = 8` (`movement_v4.rs:65-72`), enforced in `Host::ingest_move` (`lane1.rs:62-168`) and `decide_move_window` (`:303-339`); `Host::move_to`/`halt`/`host_move` are trusted embedding calls (`host/movement.rs:102-181`).
- **Reconnect / resume**: v1/v2 have no resume wire; v1 explicitly says session reattachment is unsupported (`protocol.rs:202-205`), and v2 reuses the v1 types (`protocol_v2.rs:49-51`). v3/v4 snapshot sessions can be placed in grace (`Host::begin_grace`, `host/reconnect.rs:70-121`), get a ticket (`Host::issue_resume_ticket`, `:32-55`), and resume (`Host::resume_peer`, `:147-348`; fence check `Host::check_frame`, `:357-366`); resume wire constants `0x91` / `LANE_SESSION = 3` / tags `0x30,0x31,0x32,0x40` (`protocol_resume.rs:18-30`), `ResumeDown` (`:278-282`), `SessionFence` (`crates/crpg-net/src/resume.rs:74-161`); adapter traces `HostCall::{IssueResumeTicket, CheckFrame, BeginGrace, ResumePeer}` (`quic.rs:548-581`), `Lane1Call::BindV4Peer` (`quic.rs:586-625`), resumable start `QuicHost::start_resumable` (`quic.rs:980`), `QuicHost::is_resumable` (`:989`), resumed fence cause `FenceCause::Resumed` (`:697`).
- **Ping / keepalive**: no CRPG protocol Ping/Pong message exists in v1–v4 (`protocol.rs:269-279`, `protocol_v3.rs:705-727`, `protocol_v4.rs:95-122`, `movement_v4.rs:74-98`); transport QUIC keep-alive is configured by `ServerLimits.keep_alive_ms` / `ClientLimits.keep_alive_ms` (`crates/crpg-net-quic/src/limits.rs:52-58`, `:178-210`; `tls.rs:62-77`) and ping frames are observed only through quinn stats (`crates/crpg-net-quic/src/close.rs:175-176`). v3/v4 `Clock`/`HostFacts` delta ops (`protocol_v3.rs:74-77`, `DeltaOp::Clock` `:885-890`, `HostFacts` `:890`) and `POLICY_CLOCK_HEARTBEAT_TICKS = 100` (`protocol_v3.rs:82-87`) are server-to-client host facts, not a peer ping control; v3/v4 heartbeat emission is `publish_v3_with`/`heartbeat_for` (`replication.rs:903-925`).
- **Admission/session controls in host API**: `Host::bind_peer`/`bind_snapshot_peer`/`bind_v3_peer`/`bind_v4_peer` (`host/bindings.rs:29-250`), `set_grants` (`:393-492`), `set_control` (`:496-512`), `set_fact_grants` (`:317-330`), `set_pause_rights` (`:335-347`), `session_wire` (`:301-310`), `unbind_peer` (`:361-374`); all are trusted host methods, never reachable as `IntentBody` variants.

## 8. Tests that must stay identical (AT1 host half)

All under `crates/crpg-server/tests/`; no standalone `.golden` files exist under `crates/crpg-server` (checked by glob; only `tests/fixtures/three_combatants.json` is a fixture). Exact-byte / exact-hash tests that stand in for host goldens and refusal suites:

- **`host_capture.rs`**: parameterized `both_versions!` tests (`:62` macro definition): `valid_action_applied_through_bytes` (`:813`), `rejected_action_leaves_state_identical` (`:885`), `unknown_version_refused_at_ingress` (`:941`), `hidden_fields_absent_from_snapshots_and_replies` (`:1209`), `two_peers_share_lane_sequences_safely` (`:1275`), `capture_before_second_mutation` (`:1403`), `lost_reply_duplicate_delivery_executes_once` (`:1474`), `narrowing_grants_resynchronize_without_leak` (`:1565`), `capacity_boundary_no_partial_commit` (`:1724`), `sequence_precedence_and_eviction` (`:1901`), `checkpoint_continuation_equivalence` (`:2105`), `old_epoch_refused_after_restart` (`:2143`), `error_precedence_matrix` (`:2394`), `shutdown_and_pending_ingress` (`:2487`); plus `construction_and_binding_validation`, `checkpoint_rejects_invalid_input`, `checkpoint_rejects_history_gap_between_capture_records` (`python` top-level list; exact `assert_eq!(encode..., bytes)`/`frames[0].bytes` at `:719`, `:777`; authority hash asserts at `:608`, `:2009`, `:2103`, `:2463`).
- **`host_quic.rs`** (`#[path = "support/quic_host_rig.rs"] mod rig;` at `:21`; `both_versions!` macro `:47`): `quic_malicious_frames_rejected_without_mutation` (`:390`), `quic_filtered_replica_converges_per_peer` (`:536`), `quic_desync_oracle_fails_on_drop_and_corruption` (`:600`), `quic_lost_receipt_retry_executes_once` (`:672`), `quic_admitted_schedule_matches_in_memory` (`:1109`), `admission_binds_invitation_and_hands_off_epoch` (`:1397`), `fencing_closes_with_session_fenced` (`:1773`), `graceful_shutdown_orders_refuse_checkpoint_close` (`:2428`); plus `start_and_pump_validate_host_and_clock`, `invitation_registration_validates_and_redacts`, `refusals_map_to_close_codes` (`:1400`), `superseding_connection_fences_previous`, `ingest_queue_full_holds_frame_and_resumes`, `terminal_ingest_refusals_dropped_not_held` (`:2060`), `slow_consumer_fenced_after_stall_timeout`, `peer_close_drains_then_unbinds`, `drop_closes_with_shutdown_code`; exact hashes at `:252`, `:373`, `:482`, `:653`, `:670`, `:1127`, `:1137`, `:1158`, `:2417`; golden bytes via `lockstep_bytes` (`:874`).
- **`host_quic_move.rs`** (`quic_host_rig` at `:18`): `q1_v4_binds_over_movement_endpoint`, `q2_hello_and_invitation_precedence` (`:906`), `q3_move_round_trip`, `q4_trace_replays`, `q5_queue_full_is_held_and_retried`, `q5_nothing_after_the_held_frame`, `q5_held_frame_stops_the_drain`, `q5_drain_bound_is_per_connection`, `q6_refusals_dropped_or_fenced` (`:1810`), `q6_stale_then_valid_same_pump`, `q6_duplicate_continues`, `q6_rejected_continues` (`:2022`), `q6_seq_conflict_then_unauthenticated` (`:2068`), `q7_lanes_drain_independently`, `q8_departed_peer_and_retirement`, `q8_held_frame_delays_retirement`, `q8_retiring_discards_lane1_frames`, `q9_shutdown_flushes_receipts`, `q9_undelivered_receipts_counted`, `q10_legacy_sessions_unchanged`, `q11_advance_pass_through`, `q12_rate_limited_moves_are_dropped_not_held`; exact hash/before asserts `:1379`, `:2742`, `:2748`.
- **`host_quic_move_resume.rs`** (`quic_host_rig` at `:14`): `a_movement_hello_gets_a_ticket`, `movement_silent_loss_then_resume`, `live_movement_resume_fences_the_old_connection`, `refused_lane1_frames_are_rejections` (`:1102`), `a_held_lane1_retry_is_not_fence_checked`.
- **`host_quic_resume.rs`** (`quic_host_rig` at `:14`): `ticket_follows_the_welcome`, `silent_loss_then_resume`, `live_resume_fences_the_old_connection`, `refusals_hang_up_with_a_code` (`:838`), `what_ends_a_grace`, `start_is_unchanged`, `v1_silent_loss_never_begins_a_grace`, `a_resumed_binding_graces_again_on_silent_loss`, `a_fresh_hello_supersedes_a_resumed_binding`, `control_change_ends_a_grace`, `grants_change_ends_a_grace_before_a_hello`; exact ticket bytes at `:489`.
- **`host_quic_transfer.rs`** (`quic_host_rig` at `:15`; `both_versions!` `:49`): `v2_upstream_transfer_frames_are_traced_in_order`, `v2_resync_after_client_expiry_restores_the_replica`, `v2_acknowledges_by_ordinal`, `v2_held_lane0_frame_blocks_transfer_frames_behind_it`, `v2_shutdown_flushes_transfer_entries_by_channel_and_ordinal`, `v2_retiring_connection_drains_transfer_frames`, `v2_departed_peer_acknowledges_through_the_last_ordinal`; parameterized `v2_hello_binds_a_snapshot_session` (`:725`), `v2_narrowing_is_seamless` (`:956`), `v2_schedule_replays_in_memory` (`:1751`); exact hash `:1734`.
- **`dedicated_smoke.rs`** (`quic_host_rig` at `:15`): `dedicated_server_two_clients_fight_to_identical_state`, `dedicated_server_two_clients_move_to_identical_positions`; refusal-line helpers `assert_reject_line` (`:413`), `assert_move_reject_line` (`:1065`).
- **`host_transfer.rs`** (`both_versions!` `:49`): `snapshot_session_binds_like_a_lane0_session`, `acknowledgement_is_by_ordinal`, `ingest_transfer_precedence_and_refusals` (`:1446`), `both_versions!` tests `narrowing_stages_a_transfer_without_reset` (`:1147`), `body_holds_only_granted_facts` (`:1299`), `cancel_precedes_every_superseding_transfer` (`:1439`), `resync_clears_and_restarts_from_the_cursor` (`:1751`), `cleared_receipt_recovers_by_retry` (`:1821`), `later_deltas_follow_the_begin_and_cut_over` (`:1906`), `widening_during_a_transfer_stays_incremental` (`:2004`), `independent_replica_oracle_over_a_scripted_fight` (`:2331`); exact bytes `:886`, `:1065`, `:1354`, `:1362`, `:1393`, `:1404`, `:1695`, `:2201`.
- **`host_reconnect.rs`** (`both_versions!` `:42`): `ticket_binds_the_proof`, `the_boundary_is_exact`, `forged_and_misdirected_requests`, `frozen_during_grace`, `live_resume_moves_the_fence`, `racing_resumes_never_share_a_grant`, `v3_resume_keeps_its_views`, `the_world_continues`, `budgets_are_not_refilled`, `graces_hold_seats`, `not_resumable_and_precedence` (`:1381`), `restart_unbind_and_shutdown_drop_graces`, `v3_binds_sweep_expired_graces_and_count_held_ones`, `v4_binds_sweep_expired_graces_and_count_held_ones`, `grace_purges_only_its_own_commands`, `grace_keeps_other_peers_commands_in_order`, `grace_and_resume_record_the_callers_time`, `grace_deadline_saturates_at_the_ceiling`, `only_the_exact_proof_resumes`, `live_v3_resume_keeps_its_views`, `live_resume_retires_old_ordinals`; exact snapshot bytes `:767`, `:1125`, `:1154`; hash `:1278`.
- **`host_reconnect_contract.rs`**: `the_boundary_is_exact`, `forged_and_misdirected_requests_are_denied` (`:412`), `live_resume_moves_the_fence`, `racing_resumes_never_share_a_grant`; exact bytes `:516`, `:573`.
- **`host_reconnect_v4.rs`**: `v1_v4_sessions_take_a_ticket_and_a_grace`, `v2_unanswered_moves_are_unadmitted`, `v3_released_receipts_are_dropped_and_served_from_the_cache`, `v4_a_live_v4_resume_restages_and_reanchors`, `v5_the_world_moves_while_a_v4_session_is_graced`, `v6_v4_graces_expire_and_never_reach_a_checkpoint`, `v7_the_move_bucket_is_unchanged_by_grace_and_resume`, `v8_the_withheld_set_is_unchanged_by_grace_and_resume`; hash `:906`.
- **`host_lane1.rs`**: `d1_move_to_accepted_and_walks`, `d2_supersede_and_order`, `d3_decision_refusals` (`:989`), `d4_admission_refusals` (`:1162`), `d4_frame_cap_boundary`, `d4_shared_byte_bucket_spends`, `d5_precedence_pairs` (`:1647`), `d6_ingress_room_frames_and_bytes`, `d6_aggregates`, `d6_accepted_receipts_spare_failure_budget`, `d8_rejected_resend_spends_refilled_token` (`:2243`), `d5_v3_queue_full_before_version`, `d7_no_double_spend`, `d8_resend`, `d2_canonical_duplicate_and_conflict` (`:2758`), `d9_lifecycle_and_errors`, `d10_receipts_share_egress`, `d11_receipt_queue_bound`, `d12_actor_resolution`, `d4_move_bucket_refill_needs_a_full_period`, `d11_resent_receipt_is_appended_behind_the_queue`, `tick_never_decides_lane1`, `non_combatant_mover_accepted_in_turn_based`, `samples_dropped_when_lane1_fills_egress`, `finished_turn_based_fight_frees_lane1`; hash `:395`, `:539`, `:552`, `:2876`.
- **`host_v3_publish.rs`**: `d1_tb_command_page`, `d8_capture_views`, `d8_a_session_with_no_frame_adds_no_view`, `d2_setters_and_revocation`, `d3_rt_tick_pages`, `d4_v3_intents`, `d4_tb_codes`, `d6_event_grants`, `d7_overflow_restages`, `d15_rejected_receipt_without_room` (`:1623`), `d9_mode_changed_page`, `d10_timer_host_facts`, `d11_intent_precedence` (`:1866`), `d12_auto_pause_reaches_the_page`, `d_capture_full_blocks_an_accepted_v3_intent_and_decodes_its_seq`, `d_rejected_v3_receipts_obey_the_failure_budget`, `d_pause_and_unpause_rights_are_separate`, `d_actor_and_target_flags_are_required`, `d_player_pause_freezes_and_unpause_resumes_the_timer`, `d_pause_while_paused_keeps_the_reason`, `d_retry_before_the_receipt_is_acknowledged_adds_no_frame`, `d_receipts_carry_the_server_tick`; exact pages `:1961-1976`, hash `:366`.
- **`host_v3_session.rs`**: `c1_bind_v3_first_delivery`, `c2_bind_withheld`, `c2_order_fact_follows_control`, `c3_read_api`, `c4_narrowing_restages`, `c5_transfer_up`, `c6_errors_and_bounds`, `c7_rt_encounter_facts`, `c7_pending_mode_is_a_fact`, `c8_revoke_after_disclosure`, `c10_precedence_pairs` (`:1236`), `c1_unsorted_fact_grants_behave_sorted`, `c10_control_over_disclosure_grants`, `c1_staging_after_ticks_carries_the_tick`; hash `:221`.
- **`host_v3_timing.rs`**: `e1_heartbeat_tb`, `e1_paused_host_sends_no_heartbeat`, `e2_heartbeat_rt`, `e3_throttle_folds`, `e3_control_published_session_gets_every_page`, `e4_throttle_budget`, `throttled_rejected_receipt_is_recovered_by_the_retry` (`:786`), `throttled_accepted_receipt_and_events_are_dropped`, `throttle_is_per_session`, `first_delivery_and_published_session_are_unthrottled`; hash `:265`.
- **`host_v4_move.rs`**: `c1_declare_move_page`, `c2_declare_move_refusals` (`:839`), `c3_declare_move_retry`, `c4_samples_walk`, `c5_refresh_and_revoke`, `c6_queue_and_errors`, `c7_samples_reach_the_replica`, `samples_respect_the_withheld_list`; hash `:327`, `:466`, `:828`.
- **`host_v4_session.rs`**: `b1_bind_v4_first_delivery`, `b2_v4_wraps_v3`, `b3_withhold_after_disclosure`, `b4_presence_narrowing_reanchors`, `b5_moved_follows_the_position_grant`, `b6_errors_and_precedence` (`:1449`), `b9_older_bytes_unchanged_beside_v4` (`:1584`, exact bytes asserts `:901`, `:914`, `:954`, `:1565`, `:1569`), `b10_moving_flag_route_vs_stopped`, `b11_bind_v4_keeps_v3_precedence` (`:1883`), `b12_withheld_list_is_sorted_and_unique`, `b13_withheld_publishes_to_that_session_alone`, `b14_stage_while_in_flight_cancels_first`, `b15_many_positions_span_frames`, `b16_v4_stage_counters_and_bound`, `b17_heartbeat_clock_at_exactly_the_interval_and_host_facts_on_rights_change`, `b18_v4_capture_view_present_and_absent_with_frames`, `b19_v3_retry_with_different_control_body_is_seq_conflict`; hash `:303`, `:676`.
- **`host_ops.rs`**: `host_action_and_operator_mode`, `host_action_returns_the_outcome_and_records_its_events`, `host_action_precedence` (`:614`), `request_mode_precedence` (`:694`), `request_mode_applies_at_the_next_boundary`, `host_action_is_not_a_command`, `host_action_records_replay_in_the_checkpoint`, `awaiting_orders_and_terminal_tick`, `awaiting_orders_branches`, `awaiting_orders_needs_two_alive`, `closed_host_request_mode_changes_nothing`, `request_mode_with_a_full_journal`; hash `:330`, `:535`, `:558`, `:688`, `:838`, `:1082`.
- **`host_records.rs`** / **`host_records_contract.rs`**: `rt_tick_is_recorded`, `host_operation_sends_v2_sessions_nothing`, `turn_based_hosts_write_v1`, `four_event_command`, `checkpoint_v2_refusals` (`:858`), `checkpoint_lists_must_ascend`, `empty_host_record_list_loads`, `history_ranges_contiguous`, `capture_full`, `journal_entry_count_bound`; contract tests `constants_and_serde_names`, `s1_*`, `s2_turn_based_hosts_write_version_one_byte_for_byte`, `s2_turn_based_hosts_write_version_one_byte_for_byte`, `s3_command_event_bound_is_four`, `s4_checkpoint_v2_single_edit_refusals` (`:1093`), `s4_every_known_op_loads_and_every_bad_op_is_refused` (`:1247`), `s6_capture_full_refuses_an_rt_tick_without_room` (`:1505`), `crafted_journal_bytes_at_the_limit_and_one_past` (`:1765`), `s6e_command_record_bytes_count_toward_the_journal_bound` (`:1953`), `s6b_host_record_bytes_at_the_limit_and_one_past` (`:2032`), `s6b_empty_range_and_width_mismatch_are_refused_on_their_own` (`:2050`).
- **`host_save.rs`** (`both_versions!` `:65`): `payload_layout_matches_hand_built_bytes` (`:805`), `engine_version_is_valid_and_recorded`, `file_bytes_equal_encoded_envelope` (`:852`), `identity_validation`, `payload_cap_boundaries`, `header_refusals` (`:997`), `identity_refusals` (`:1098`), `envelope_refusals_pass_through` (`:1139`), `checkpoint_refusals_pass_through` (`:1218`), `save_refusals_leave_files_untouched` (`:1259`), `error_display_strings_are_pinned`; exact bytes `:861-867`, hash `:575`, `:599`, `:774-796`, `:823`, `:845`, `:918`, `:1092-1094`, `:1134-1148`, `:1248`, `:1292`.
- **`host_legal.rs`**, **`host_nav.rs`**, **`host_pause.rs`**, **`host_pages.rs`**, **`host_pages_contract.rs`**, **`host_ai.rs`**, **`host_ai_contract.rs`**, **`host_approach_tb.rs`**, **`host_approach_rt.rs`**, **`host_engage.rs`**, **`host_rt_fight.rs`**: refusal/precedence tests named above plus `host_legal.rs:373` (`l5b_grant_refusal_drops_target_options`), `host_legal.rs:349`: whole query fails nothing moved; `host_nav.rs:893` (`a5_move_to_refusals`); `host_pause.rs:1413` (`precedence_pairs`); `host_pages.rs:863` (`faults_and_the_cap_are_reported_not_retried`), `host_pages_contract.rs:1201` (`faults_are_reported_not_retried`), `:1269`, `:1316`; `host_ai.rs:1075`, `host_ai_contract.rs:1013` (`h8_refusal_is_a_step`), `:1537` (`d8_rt_refusal_does_not_stop_the_call`); `host_approach_tb.rs:897` (`at4_refusals_stay_todays`); hashes listed in `host_legal.rs:349,511`, `host_nav.rs:277,498,1289,1318,1336`, `host_pause.rs:360,482,590,622,1201`, `host_pages.rs:674-776,1013`, `host_pages_contract.rs:1031-1546,1854,1957`, `host_ai.rs:364,469,671,1250-1275`, `host_ai_contract.rs:426-430,653,1118-1299`, `host_approach_tb.rs:479,654,1145`, `host_approach_rt.rs:489,632,1803,1819`, `host_engage.rs:258`, `host_rt_fight.rs:334,823`.
- **`host_rate_policy.rs`**: `lane0_frames_refill_at_40_per_second`, `lane0_bytes_refill_at_64_kib_per_second`, `lane0_byte_room_refuses_before_frame_room` (`:208`), `lane0_size_cap_precedes_queue_room` (`:196`).
- **`run_loop.rs` / `run_loop_contract.rs` / `run_loop_v4.rs` / `run_dedicated.rs` / `run_intake_observer.rs` / `run_runner.rs`**: refusal/hold/byte tests `run_loop.rs:539` (`attach_precedence`), `:737` (`refusals_are_counted_and_dropped`), `run_loop_contract.rs:452` (`attach_precedence_and_stats_default`), `:696` (`refusals_counted_and_dropped`), `run_loop_v4.rs` (`lane1_rejected_continues_not_hold`, `lane1_*`, `samples_drop_and_v1_peers_skip_lane1`, `receipts_waits_for_an_empty_backlog`, exact first-byte asserts `:244`, `:584`), `run_dedicated.rs` (`fa_2_a_refused_flush_changes_nothing` `:604`, `fa_5_unpause_returns_the_host_error`, etc.), `run_intake_observer.rs` (`refused_hello_is_one_rejection` `:110`, `bad_frame_is_one_admission_rejection` `:167`, `rate_limited_frame_is_one_ingest_rejection` `:239`, `queue_full_is_not_a_rejection` `:418`), `run_runner.rs` (hash twins `:320`, `:548`).
- **`server_binary.rs` / `server_binary_movement.rs`**: `quest_progress_refuses_the_start` (`:488`), `load_refusal_spends_one_incarnation` (`:736`), `register_refusal` (`:1026`), `every_rejection_is_a_line_with_the_loop_time` (`:1386`, helpers `:1371`); `a_refused_move_is_a_reject_line` (`:558`), `combat_entry_with_one_of_facts_or_rights_is_refused` (`:656`), `unknown_keys_in_the_new_invitation_types_are_refused` (`:685`), `invitation_mapping_pause_allowed_unpause_denied` (`:996`), `invitation_mapping_pause_denied_unpause_allowed` (`:1017`), `assert_refused` helper (`:426`).
- **`audit_gaps.rs`**: `checkpoint_rejects_capture_seq_gap` (`:123`), `ingress_per_peer_cap_refuses_and_admits_after_drain` (`:162`).

Host unit test modules under `crates/crpg-server/src/host/tests/` (all included by `host/tests/mod.rs:1-71`) also run with `cargo test -p crpg-server`; they contain no combined `host_capture`-style goldens but exercise the split production code: g00 basics, g01 session defence, g02 read API, g03 host records, g04 event pages, g05 v3 outbox, g06 v3 survivors, g07 v3 codes fencing (`t141` codes/timeout/fencing), g08 v3 review survivors, g09 throttle, g10 throttle survivors, g11 move gaps, g12 plan v4 stage, g13 plan v4 survivors, g14 samples egress, g15 move survivors, g16 grace A, g17 grace B, g18 move round survivors, g19 lane1 reset (`host/tests/mod.rs:1-71`; file sizes in §1). `host.rs` ends with `#[cfg(test)] mod tests;` at `host.rs:1219-1220`; `run_source_rules.rs` guards the children (`host_production_children_import_explicitly`, etc., `crates/crpg-server/tests/run_source_rules.rs`).

**How `tests/support/` and `support/quic_host_rig.rs` are used**: `crates/crpg-server/tests/support/` contains exactly one file, `quic_host_rig.rs` (glob result). Tests include it as a module with `#[path = "support/quic_host_rig.rs"] mod rig;` at `host_quic.rs:21-22`, `host_quic_move.rs:18`, `host_quic_move_resume.rs:14`, `host_quic_resume.rs:14`, `host_quic_transfer.rs:15`, `dedicated_smoke.rs:15-16`, `run_dedicated.rs:12`, `run_intake_observer.rs:9`, `server_binary.rs:11`, and `server_binary_movement.rs:13` (no `tests/support/mod.rs` exists; `tests/support/` is not a Cargo module). The rig's own header describes its role (`quic_host_rig.rs:1-12`: loopback builders on `127.0.0.1:0`, `QuicHost` starter, synthetic `TestClock`, deadline guards with hard 30 s deadline, test client, copied fixture loader, grant builders, intent encoders, `decode_frame`, `Replica`/`expected_state`, stall `drive`/`StallMirror` and `UdpRelay`); concrete exports include `SERVER_A_CERT`/`SERVER_A_KEY`/`SERVER_A_PIN_HEX` (`:48-54`), `DEADLINE` (`:57`), `INCARNATION = 7` (`:59`), `CLOCK_START = 1000` (`:61`), `cred_bytes` (`:578`), `Frame::frame_bytes` (`:740`), `connect_refused` (`:813`), and fixture inclusion (`:44`). The rig is test-only support (`#![allow(dead_code)]` line 1) and is not a production dependency (no `[dev-dependencies]` in the crate contract).

## 9. Risks (one line each, with source)

- **Reordering v1/v2 checks into one entry can change refusal codes and consume a sequence**: `resolve_action` maps every resolution failure to `NotAuthorized` (`host/resolve.rs:17-46`) while `resolve_v3` distinguishes `NoPauseRight` vs `NotAuthorized` and checks control/right at fixed points (`host/resolve.rs:66-90`); `admit` runs decode > session > cache/seq > freshness > resolve > gameplay (`host/admission.rs:262-427`), and `host_capture::error_precedence_matrix` / `host_v3_publish::d11_intent_precedence` pin the current winners.
- **A unified entry that decodes before ingress or before cache lookup can change held/refused bytes**: ingress checks and stages raw bytes without decoding (`host/admission.rs:46-91`), and `pump` exposes `AdmissionResult` only after `admit` (`:96-137`); `quic.rs` and `run_loop` tests pin exact rejection placement (`quic.rs:1809-2029`, `run_loop.rs:737`).
- **Canonical re-encoding changes cache bytes and `SeqConflict`**: `canonical` falls back to raw bytes when a frame cannot re-encode (`host/admission.rs:203-247`), the cache stores `canonical.len() + template` (`accept.rs:254-261`; `admission.rs:797-827`), and retries compare canonical bytes (`admission.rs:296-305`); routing a v3/v4 body through a single v5 operation encoder could alter those bytes/hashes.
- **Changing the order of `validate_action` / `perform_action` can change `last_combat_error` and the journaled outcome**: `admit` calls `validate_action` (`admission.rs:361`) and then `perform_action` re-validates internally (`crates/crpg-sim/src/history.rs:1056-1076`); only `reject` sets `last_combat_error` when an error is carried (`admission.rs:646-648`), and `host_action` deliberately never touches it (`host/ops.rs:61-87`).
- **Moving execution before `accepted_room` or before `reject` breaks reservation and capture bounds**: reservation is check-only before any sim call (`admission.rs:434-435`; `accept.rs:306-340`) and `commit_accepted` only runs after success; `accepted_room` returns `CounterExhausted`/`Blocked` (`accept.rs:307-325`) and capture records are bounded to `MAX_CAPTURE_RECORDS`/`MAX_CAPTURE_BYTES`/`MAX_CAPTURE_RECORD_BYTES` (`capture.rs:36-51`; `accept.rs:207-210`; `ops.rs:198-209`). Adding a v5 `Operation` evidence record to v1–v4 paths would change capture counts/bytes and checkpoint bytes.
- **Changing auto-pause/timer placement or adding a failible step before `after_commit` changes pause and capture order**: `commit_accepted` runs `after_commit` first (`accept.rs:45-48`; `pacing.rs:189-269`), `capture_accepted` reads the range before sim acknowledgement (`accept.rs:49-59`; `accept.rs:86-264`), and `finish_host_op` appends before acknowledging (`ops.rs:308-332`).
- **A single entry over `Intent::Action` and non-actions can change capture evidence**: non-actions deliberately use the synthetic `CombatAction::Stop` as `evidence` (`admission.rs:486-493`), while the real-time approach branch passes the action and `outcome: None` (`admission.rs:441-484`) and then `capture_outcome` requires the returned outcome to match the journaled `ActionResolved` (`records.rs:68-102`); `capture_accepted` also bounds count by `MAX_NEW_EVENTS_PER_COMMAND_RT = 4` (`capture.rs:48-51`; `accept.rs:98-110`). ADR-0039 A1.5 retires this synthetic `Stop` only in a reviewed contract, not by current code.
- **Moving v3/v4 publication into a common entry changes frames, event sequences, throttle and bytes**: v3/v4 pages are cut by `codec_v3::frame_spans`/`codec_v4::frame_spans` with one `event_seq` per frame (`replication.rs:546-563`, `:698-715`), throttle holds or closes pages (`replication.rs:747-787`; `host_v3.rs:106-145`), and `commit_v3` returns the originator receipt ref only when frames were logged (`replication.rs:852-896`); `host_v3_session`/`host_v3_publish`/`host_v4_session` pin current bytes and pages.
- **Changing lane-1 admission/decision order can change sequences, order and receipts**: lane-1 `ingest_move` checks in fixed order and consumes no sequence before step 9 (`lane1.rs:43-213`), `next_move_order` increments at admission (`lane1.rs:175-176`) and controls `moves_from` approach ending (`lane1.rs:422-449`), and decisions happen only in `advance` (`pacing.rs:106`; `lane1.rs:303-339`) with `start_tick = tick + 1` (`lane1.rs:430-433`, `:452-454`); all are pinned by `host_lane1::d5_precedence_pairs` and `host_approach_rt::ar5b`/`ar9`.
- **Route tag changes alter hashed `Moved` bytes/history**: `HOST_ROUTE_TAG = RouteTag(0)` (`host.rs:96-105`), lane-0 `DeclareMove` uses `RouteTag(frame.seq)` (`admission.rs:415`), lane-1 `MoveTo` uses `RouteTag(seq)` (`lane1.rs:413`), and sim `perform_move` journals `Moved` points (`crates/crpg-sim/src/history.rs:569-589`); routing movement through a different path/tag changes `history_hash` and golden bytes (`host_v4_session::b9_older_bytes_unchanged_beside_v4`; `host_lane1::d1_move_to_accepted_and_walks`).
- **Homegrown data structures / floating point**: `crates/crpg-server/src/host.rs:28` imports `BTreeMap`/`VecDeque`; `host_v4.rs:22`, `host/replication.rs:28` use `BTreeMap`/`BTreeSet`; positions are `Fx16_16` fixed-point (`host.rs:31-32`; `host_v4.rs:210-223`). Introducing a `HashMap`/`HashSet` or `f32`/`f64` into a new operation registry or path would violate the crate contract (AGENTS.md non-negotiables; `host_v4.rs:200-226` uses `to_raw` integer conversion) and change determinism.
- **A new v5 operation result/evidence shape can alter `AdmissionResult`/`PumpSummary`/`QuicHostReport` bytes and traces**: current return types carry the frozen v1 `ReceiptStatus` (`host.rs:414-447`; `receipts.rs:101-143`), `trusted_status` projects v3 codes down (`receipts.rs:137-143`), and QUIC traces group calls and lane-1 calls by index (`quic.rs:629-635`, `:116-188`); changing these surfaces changes `server_binary`/`run_*` golden lines (`server_binary.rs:1386`; `run_loop.rs:737`).
- **Page passes and host records ride in exactly two tails; a new commit path can lose or duplicate them**: `complete_host_op` runs `run_page_pass_range` then `finish_host_operation` (`ops.rs:219-252`), `commit_accepted` runs `page_events` before acknowledgement and `run_page_pass(PeerCommand, ...)` after (`accept.rs:49-77`), `run_page_pass` skips when no events and not tick+due (`pages.rs:93-100`), and `finish_host_op` publishes before appending/acknowledging (`ops.rs:308-332`); `pages.rs`/`commit_accepted` tests pin record counts and page runs (`host_pages_contract.rs`).
- **Pairwise precedence is pinned in many tests; unifying checks without keeping the pairwise winners changes refusal suites**: bind/set/grant/resume pairs (`host_v3_session.rs:1236`; `host_v4_session.rs:1449`; `host_reconnect.rs:1381`), ops/settings pairs (`host_ops.rs:614,694`; `host_pause.rs:1413`), transfer (`host_transfer.rs:1446`), lane-1 (`host_lane1.rs:1647`), ingress (`host_capture.rs:2145`).
- **Checkpoint bytes depend on record kinds/version and capture sequence**: `capture.rs:176-201`, `ops.rs:317-331`, `host/accept.rs:230-234`; `host_records_contract.rs::s2_turn_based_hosts_write_version_one_byte_for_byte` and `host_save.rs::payload_layout_matches_hand_built_bytes` pin current bytes; adding host operation or `Operation` records changes checkpoint version/bytes unless gated by the existing absence rules (`capture.rs:1-16`; `host.rs:1028-1040`).

## Agent log

- 2026-12-23 (UTC) · opencode-go/deepseek-v4.1-flash + T195-facts · Wrote the F0e host operation-entry fact pack from base `4de181c` with file:line evidence for intents, paths, refusals, evidence, sim calls, closed controls, tests and risks; no code changed.
