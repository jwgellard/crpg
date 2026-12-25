# F0g protocol v5 facts

## 1. Header

- Base commit: `023e18632b7ff3d4814d76ac8d986d73c47b7592` (`git rev-parse HEAD`)
- Date: 2026-12-25 (UTC)
- `wc -l` of every file under `crates/crpg-net/src/`:

```
   454 crates/crpg-net/src/codec.rs
   270 crates/crpg-net/src/codec_resume.rs
   548 crates/crpg-net/src/codec_transfer.rs
   628 crates/crpg-net/src/codec_v2.rs
  1136 crates/crpg-net/src/codec_v3.rs
   461 crates/crpg-net/src/codec_v4.rs
   507 crates/crpg-net/src/facts_v3.rs
   900 crates/crpg-net/src/interest.rs
    72 crates/crpg-net/src/lib.rs
   467 crates/crpg-net/src/movement_v4.rs
   136 crates/crpg-net/src/outbox_v4.rs
   789 crates/crpg-net/src/pool_v3.rs
   752 crates/crpg-net/src/pool_v4.rs
   265 crates/crpg-net/src/positions_v4.rs
   219 crates/crpg-net/src/projection_v2.rs
   117 crates/crpg-net/src/projection_v3.rs
    71 crates/crpg-net/src/projection_v4.rs
   473 crates/crpg-net/src/protocol.rs
   317 crates/crpg-net/src/protocol_resume.rs
   312 crates/crpg-net/src/protocol_transfer.rs
   120 crates/crpg-net/src/protocol_v2.rs
   953 crates/crpg-net/src/protocol_v3.rs
   206 crates/crpg-net/src/protocol_v4.rs
  1106 crates/crpg-net/src/reassembly.rs
   227 crates/crpg-net/src/reassembly_v3.rs
  1063 crates/crpg-net/src/replica.rs
   389 crates/crpg-net/src/replica_v3.rs
   216 crates/crpg-net/src/replica_v4.rs
   202 crates/crpg-net/src/resume.rs
   638 crates/crpg-net/src/sim.rs
   720 crates/crpg-net/src/transfer_v3.rs
    23 crates/crpg-net/src/transport.rs
 14757 total
```

## 2. What the ADR asks

Source: `docs/adr/0039-crpg-range-and-scope.md` at `023e1863`.

**F0g and its neighbours, verbatim:**

- `:1819` `| F0g | **Protocol v5** (A1.10): operation intent and result, refusal steps, offered operations per seat, declared facts, presentation tables, odds preview; disclosure-bounded. AT20 (net half) | C, S, H-filter | `crpg-net` | Cli cells of every T171 row | F0b, F0c-1, F0j-1 (table fields) |`
- `:1820` `| F0h | **Host v5 sessions**: offered operations, declared facts, presentation tables and preview answers to every seat, embedded and remote alike, each limited to the seat's disclosure set. AT2b, AT8, AT27, AT28, AT32 | C, S, H-filter | `crpg-server` | 15.1, 15.2, A.10 | F0f, F0g |`
- `:1821` `| F0m-3 | **Godot reads offers from its link** (R1 F6): the in-process option reads go; offers come over v5 like a remote client's. AT8 (embedding half) | C | `crpg-godot` | 15.2 | F0h; F0c-2c (crate order) |`
- `:1822` `| F0o | **Bridge: generic verbs and columns** (R2 S6; R3 O12): one `send_operation` and GDScript accessors for pools, stats, effects, tags and the timeline from replicated facts, so a new mechanic needs no new `#[func]` | C | `crpg-godot` | A.8, 4.1, 4.5, 6.3; Cli cells of F2's rows | F0h, F0m-3 |`
- `:1828` `| F4 | **Variables at run time**: sim step: the area-variable store, `var.set` and `var.is` as operations with the declared-type check (A2.2, AT21); script step: the same as page actions (A1.7); replicated as v5 declared facts (F0g) | C, S | `crpg-sim`, then `crpg-script` | A.6, 3.8, 10.1, 12.4–12.11 | F0c-1, F0g, F0i, F0p |`
- `:1829` `| F5 | **T171c–e**: page vocabulary and triggers (award XP, give and take item, rest, level-up, equip, stat and roll checks, party add and remove); facts (H-filter) and operation ids, with no new intent tag (A0, A1.10); the item-state version v6 (A1.10); host handling through A1.3, including AI reactions | C | `crpg-script`; `crpg-net`; `crpg-server` | Scr, Cli and Sim cells of F2's rows; 1.8, 2.2 | F3, F4, F0e, F0h, F0i |`
- `:1577` row A.10: `| A.10 | Odds preview before an action | 1A | S | S | G | — | G | S | — | ADR-0029 U9. `Ruleset.preview`, `UiAbility.show_odds`; the sim function exists (`crpg-sim/src/preview/mod.rs:305`); no host handler, wire or HUD (R3 F12; A1.10, F0g, F0h, F9) |`

**A1.10, the governing decision, verbatim `:740–781`:**

```
740: A1.10 **One new protocol version, and what it does not cover.** v1–v4 stay
741: frozen (`crpg-net/src/protocol_v4.rs:3–14`). v5 is added once and carries:
742: - an `Operation` intent: id, optional target, bounded typed arguments. The
743:   contract sets the wire bound, below the 65,536-byte call bound;
744: - an operation result, and refusal codes from a fixed set that names the
745:   A1.3 step, with the handler's namespaced reason id as data;
746: - **the offered operations per seat:** the ids and targets this seat may
747:   submit now (R1 F6). The embedded client reads them from its link like a
748:   remote client, not from `Host` in process
749:   (`crpg-godot/src/core/authority/v4.rs:251–316`). This supersedes ADR-0033's
750:   "no options message now" for v5. Offers are advisory (A1.3);
751: - **declared facts:** campaign and area variables whose declaration is
752:   flagged for replication (F0p adds the flag), each behind a per-seat grant
753:   (A2.7). Entity state reaches the client as today's stat and tag facts;
754: - **the presentation tables** of A3.1 (names, sides, abilities per entity;
755:   R1 F7; R2 S6), each a typed, bounded struct, not a map;
756: - **an odds preview** (ADR-0029 U9; R3 F12): a read-only request naming an
757:   operation and its target, and an answer with the sim's preview
758:   (`crpg-sim/src/preview/mod.rs:305`), sent only when the ruleset enables
759:   preview. A preview is never journaled and changes no state.
760: 
761: **Disclosure** (F-07 b). The presentation tables, the offered targets and the
762: preview answer are limited to entities in the seat's disclosure set (T027b,
763: T140c). A creature the seat cannot see appears in none of them. So v5's
764: contract and its host half are H-filter as well as S-set.
765: 
766: **What still needs a version.** A new verb never needs a new tag or version:
767: it is an operation id and a signature. A new *family of replicated state*
768: does, when it fits neither declared variables nor stat and tag facts. One is
769: expected: item instances, inventory and equipment (GD9; F2, F3), which add
770: one version (v6) with F5. The ADR does not promise more than that; a later
771: contract that needs another state family says so and is H-filter.
772: 
773: Test (AT2b): A1.6's test runs on a v5 session. Test (AT8): a remote v5
774: client and the embedded client receive equal offered operations for the
775: same seat and state. Test (AT27): a hidden creature's name, side and target
776: offer do not appear in the seat's bytes, and an operation offered one tick
777: ago and illegal now is refused, not applied. Test (AT28): an operation
778: registered only in the test's registry and a test-declared replicated
779: campaign variable reach a seat over v5 with no change in `crpg-net`.
780: Test (AT32): a v5 preview answer equals the sim preview for the same state
781: and journals nothing.
```

**Other decisions that name v5 or v5's shapes:**

- A0(b) `:564–569`: `A0. (b) A contract may not carry a game rule by adding a CombatAction variant, a protocol intent tag, a host Intent variant or a field on an area World outside A2's scopes.` ... `:568–569` `Proof: review. T172 and every contract review check (b). AT20 is (b)'s automated partner for the host Intent and the v5 intent body.`
- A1.1 `:584–589`: "`Operation` replaces the closed trio `CombatAction` (`crpg-sim/src/combat.rs:1069`), `IntentBody` (`crpg-net/src/protocol_v4.rs:97`) and the host `Intent` (`crpg-server/src/host.rs:904`) as the extension point."
- A1.5 `:664–667`: "v1–v4 sessions keep their tags, their refusal codes and their refusal precedence; the host maps them onto A1.3 only after their own checks, so a doubly-bad v4 intent gets today's code. A1.3's order binds v5 operations (F-21)."
- A1.6 `:679–684`: "`rest.take`, with a `RestId` argument, ... It needs no new `CombatAction` variant, no new host `Intent` variant and no protocol tag beyond v5's one operation intent (A1.10)."
- A1.9 `:732–738`: "`Pause`, `Unpause` and `RequestMode` ..., `DeclareMove` on its own lane ..., and admission, resume and acknowledgement" stay outside operations; `:737–738` "Test (AT20): a `match` with no wildcard over the host `Intent` and over the v5 intent body lists exactly these controls and one operation variant."
- A2.7 `:923–926`: "A declaration may be flagged for replication (A1.10)."
- A3.1 `:963–964`: "the operation signature table (A1.2) and the presentation tables a client is sent (names, sides, abilities; A1.10)."
- A3.8 `:1264`: `Ruleset.preview (until F0h)` in the `not_executed` table.
- G7(b) `:225–227`: "the option's odds reach the seat through A1.10's preview of `dialogue.choose`".
- Compatibility `:1632–1633`: "protocol v5, also H-filter (A1.10), with one later version (v6) expected for item state".
- Order rules `:1759`, `:1762`: server chain ends `F0f, F0h`; godot chain `F0c-2c, F0m-3, F0o`.
- Revision notes `:2013–2014`: "its O5 and F12 are row A.10 and v5's preview"; `:2019–2020` "A1.10 supersedes its 'no options message now' for v5"; `:2044–2046` F-07; `:2064–2066` F-16.

**Acceptance rows that name v5:**

- `:1938` AT2b: "The same over a v5 session; no new host `Intent` variant | A1.6, A1.10 | F0h"
- `:1945` AT8: "A remote v5 client and the embedded client receive equal offered operations for one seat and state | A1.10 | F0h, F0m-3"
- `:1961` AT20: "A `match` with no wildcard over the host `Intent` and the v5 intent body lists exactly A1.9's controls and one operation variant | A1.9, A0(b) | F0e, F0g"
- `:1968` AT27: "A hidden creature's name, side and target offer are absent from the seat's bytes; an operation offered a tick ago and illegal now is refused | A1.10 | F0h"
- `:1969` AT28: "An operation registered only in the test registry and a test-declared replicated campaign variable reach a seat over v5 with no `crpg-net` change | A1.10 | F0h"
- `:1973` AT32: "A v5 preview answer equals the sim preview for the same state and journals nothing | A1.10 | F0h"
- `:1966` AT25: "it runs over v5 with no engine edit".
- `:1962` AT21: "A `var.set` writing an `Int` to a `Bool` variable is refused with the step-4 (precondition) refusal" (declared-type check behind F4's replicated variables).

**Manager edits naming F0g, F0h, v5 or `crpg-net`:**

- `tasks/T183.md:1031–1057` ("Manager edits this contract implies"): no line names F0g, F0h, v5 or `crpg-net` (search `awk 'NR>=1031' tasks/T183.md | grep -nE 'F0g|F0h|v5|crpg-net'`: not found). `crpg-net` appears only at `tasks/T183.md:51` and `:98`, outside the manager-edits section.
- `tasks/T184.md:1485–1531` ("Manager edits"): no line names F0g, F0h, v5 or `crpg-net` (same search: not found). The header's `F0g` mention is `tasks/T184.md:10`; `v5` is `tasks/T184.md:210` ("the v4 intents are closed tags; v5 is F0g"), both outside manager edits.
- `tasks/T194.md:897–941` ("Manager edits"): no line names F0g, F0h, v5 or `crpg-net` (same search: not found).
- `tasks/T195.md` manager edits (`:700–712`):
  - `:704` "- T182's "Manager edits" item that F0e sizes the capture caps for `Operation` events moves to F0h (Decision 2)."
  - `:705–706` "- The `on_rest` `not_executed` row's owner becomes F0h or F0i, whichever first makes `rest.take` reachable."
  - `:733–736` "**Option A**: leave the limits alone now; F0h, the first ... wire limit F0g sets, and tests them against real records. **Option B**..."
  - `:742` agent log: "capture sizing deferred to F0h and two decisions for the user."
  - Non-manager-edits `tasks/T195.md:61–62`: "There is no `crpg-net` part: v1–v4 are frozen and the v5 intent body's half of AT20 is F0g's."; `:685–690` "The v5 wire: the operation intent, its result, step-naming refusal codes, the wire bound, AT20's v5 half (F0g); v5 sessions, offered operations and the v5 `admit` arm (F0h), which resolves its actor before the entry (a `NetId` that maps to no entity cannot form an `Operation`) and maps `OperationRejection` to F0g's codes."; `:733` F0h sizes the capture caps "together with the wire limit F0g sets".
- `tasks/T196.md:1022–1075` ("Manager edits"): no line names F0g, F0h, v5 or `crpg-net` (same search: not found). `crpg-net` appears at `tasks/T196.md:963` only, outside manager edits.

## 3. The protocol today

### Version constants

| Constant | Value | Cite |
|---|---|---|
| `protocol::PROTOCOL_VERSION` | `1` | `crates/crpg-net/src/protocol.rs:25` |
| `protocol_v2::PROTOCOL_VERSION` | `2` | `crates/crpg-net/src/protocol_v2.rs:34` |
| `protocol_v3::PROTOCOL_VERSION` | `3` | `crates/crpg-net/src/protocol_v3.rs:40` |
| `protocol_v4::PROTOCOL_VERSION` | `4` | `crates/crpg-net/src/protocol_v4.rs:27` |
| `movement_v4::MOVEMENT_VERSION` | `0xA1` | `crates/crpg-net/src/movement_v4.rs:32` |
| `protocol_transfer::TRANSFER_VERSION` | `0x81` | `crates/crpg-net/src/protocol_transfer.rs:19` |
| `transfer_v3::TRANSFER_VERSION_V3` | `0x82` | `crates/crpg-net/src/transfer_v3.rs:39` |
| `protocol_resume::RESUME_VERSION` | `0x91` | `crates/crpg-net/src/protocol_resume.rs:18` |
| `crpg_net_quic::MOVEMENT_WIRE_VERSION` | `4` | `crates/crpg-net-quic/src/handshake.rs:25` |

Lane bytes: `LANE_COMBAT = 0` (`protocol.rs:34`), `LANE_MOVEMENT = 1` (`movement_v4.rs:34`), `LANE_SNAPSHOT = 2` (`protocol_transfer.rs:22`), `LANE_SESSION = 3` (`protocol_resume.rs:21`). `crpg-server`'s host-wide selection is only `ProtocolSelection::{V1, V2}` (`crates/crpg-server/src/host.rs:120–147`); v3 and v4 are per-session states added by `bind_v3_peer` (`crates/crpg-server/src/host/bindings.rs:161`) and `bind_v4_peer` (`bindings.rs:205`).

### Negotiation and older/newer peers

- There is no negotiation, autodetection or downgrade: each codec accepts exactly its own first byte and returns `CodecError::UnsupportedVersion` for every other (`protocol.rs:19–25`; `protocol_v2.rs:11–15`; `protocol_v3.rs:4–10`; `protocol_v4.rs:4–7`; `codec_v4.rs:4–8`). Every decoder check: `codec.rs:199–201`, `:426–428`; `codec_v2.rs:282–284`, `:600–602`; `codec_v3.rs:246–248`, `:1108–1110`; `codec_v4.rs:228–230`, `:433–435`; `movement_v4.rs:233–235`, `:323–325`; `codec_transfer.rs:255–257`, `:440–442`; `codec_resume.rs:111–113`, `:213–215`.
- An older codec receiving a newer version (or vice versa) fails at the first byte with `UnsupportedVersion`; on the host this maps to `RejectionCode::UnsupportedVersion` (`crates/crpg-server/src/host/frames.rs:24–34`). Test: `unknown_version_refused_at_ingress` (`crates/crpg-server/tests/host_capture.rs:840`).
- Session decode picks the codec by the bound session: v4 (`codec_v4::decode_intent`), else v3 (`codec_v3::decode_intent`), else host-wide v1/v2 (`crates/crpg-server/src/host/admission.rs:157–200`). `Host::session_wire` returns `4`, `3`, or the host-wide `1`/`2` (`bindings.rs:298–309`). Frame encode switches on `ProtocolSelection` only (`frames.rs:52–80`).
- QUIC hello carries `wire_version: u8` (`crates/crpg-net-quic/src/handshake.rs:262–263`). Version is checked after the credential: `/3` requires `MOVEMENT_WIRE_VERSION` (4), `/1` and `/2` require `host.protocol().as_u8()` (1 or 2), else `HelloOutcome::Refused { code: VersionRefused }` (`crates/crpg-server/src/quic.rs:1434`, `:1453–1461`). The handshake types accept 1 or 2, or 4 on the movement ALPN (`handshake.rs:374–381`); `Welcome.wire_version` "must equal the hello's `wire_version`" (`handshake.rs:329–331`). Version 3 has no QUIC hello path (`handshake.rs:379`, `quic.rs:1453–1458`).
- `crpg-net-quic` pins `MOVEMENT_WIRE_VERSION == protocol_v4::PROTOCOL_VERSION` at compile time (`handshake.rs:31`).

### Message enums, tags verbatim

v1 (`crates/crpg-net/src/protocol.rs`, tags at `:171–196`):

```rust
pub enum IntentBody {                       // :269
    DeclareAction { ability: crpg_core::Ulid, target: NetId }, // tag 0
    EndTurn,                                // tag 1
}
pub enum DeltaOp {                          // :309
    EntityEnter { entity: NetId },          // tag 0
    EntityLeave { entity: NetId },          // tag 1
    Spawned { entity: NetId },              // tag 2
    Despawned { entity: NetId },            // tag 3
    Died { entity: NetId },                 // tag 4
    Health { entity: NetId, health: u32, max_health: u32, dead: bool }, // tag 5
    Turn { active: Option<NetId>, round: u64 }, // tag 6
    Receipt { epoch: [u8; 16], lane: u8, seq: u64, processed_tick: u64, status: ReceiptStatus }, // tag 7
}
pub enum ReceiptStatus { Applied /* tag 0 */, Rejected(RejectionCode) /* tag 1 */ } // :378
pub enum RejectionCode { FrameTooLarge = 1, QueueFull = 2, UnsupportedVersion = 3, WrongDirection = 4,
    UnknownMessage = 5, Malformed = 6, LimitExceeded = 7, RateLimited = 8, Unauthenticated = 9,
    SessionExpired = 10, SeqConflict = 11, SeqGap = 12, StaleSeq = 13, SeqExhausted = 14,
    StaleTick = 15, FutureTick = 16, NotAuthorized = 17, IllegalAction = 18, ServerBusy = 19,
    SnapshotExpired = 20 }                  // :393–435
```

v2 (`crates/crpg-net/src/protocol_v2.rs`, re-exports v1 `IntentBody`, `IntentFrame`, `NetId`, `ReceiptStatus`, `RejectionCode`, `SessionEpoch` at `:49–51`; tags at `:37–43`):

```rust
pub enum DeltaOp {                          // :88
    Legacy(crate::protocol::DeltaOp),       // tags 0..7, identical payload bytes
    ActionResolved { actor: NetId, target: NetId, ability: Ulid, outcome: String, damage: u32 }, // tag 8
    TurnStarted { actor: NetId, round: u64 }, // tag 9
    EncounterEnded { encounter: Ulid, round: u64 }, // tag 10
}
```

v3 (`crates/crpg-net/src/protocol_v3.rs`, tags at `:42–77`):

```rust
pub enum IntentBody {                       // :705
    DeclareAction { ability: Ulid, target: NetId }, // tag 0
    EndTurn,                                // tag 1
    Stop,                                   // tag 2
    Pause,                                  // tag 3
    Unpause,                                // tag 4
    RequestMode { mode: EncounterMode },    // tag 5, then mode byte
}
pub enum DeltaOp {                          // :753
    EntityEnter { entity: NetId },          // tag 0
    EntityLeave { entity: NetId },          // tag 1
    Spawned { entity: NetId },              // tag 2
    Despawned { entity: NetId },            // tag 3
    Died { entity: NetId },                 // tag 4
    Health { entity: NetId, health: u32, max_health: u32, dead: bool }, // tag 5
    Turn { active: Option<NetId>, round: u64 }, // tag 6
    Receipt { epoch: [u8; 16], lane: u8, seq: u64, processed_tick: u64, status: ReceiptStatus }, // tag 7
    ActionResolved { actor: NetId, target: NetId, ability: Ulid, outcome: String, damage: u32 }, // tag 8
    TurnStarted { actor: NetId, round: u64 }, // tag 9
    EncounterEnded { encounter: Ulid, round: u64 }, // tag 10
    Encounter(EncounterFacts),              // tag 11
    Timeline { entries: Option<Vec<TimelineEntry>> }, // tag 12
    EntityFacts { entity: NetId, facts: FactSet }, // tag 13
    RoundStarted { round: u64 },            // tag 14
    ModeChanged { mode: EncounterMode, round: u64 }, // tag 15
    OrderEnded { actor: NetId },            // tag 16
    Joined { entity: NetId },               // tag 17
    Left { entity: NetId },                 // tag 18
    Clock { paused: Option<Option<PauseReason>> }, // tag 19
    HostFacts(HostFacts),                   // tag 20
}
pub enum RejectionCode { ... 1..=20 as v1, ModeUnsupported = 21, WrongMode = 22,
    StatEvaluation = 23, EncounterTerminal = 24, RulesetMismatch = 25, PlacementInUse = 26,
    NotCreature = 27, AlreadyParticipant = 28, NoEntrants = 29, NoPauseRight = 30 } // :525–586
pub enum EncounterMode { TurnBased, RealTime } // wire bytes 0, 1 (:128–151)
pub enum AutoPauseTrigger { EncounterStarted, RoundStarted, ModeChanged, OrderEnded, PartyMemberDied } // 0..=4 (:156–191)
pub enum PauseReason { Player, Auto(AutoPauseTrigger), Operator, Restore } // tags 0..=3 (:196–216)
pub enum StatValue { Int(i32), Fixed(i32) } // kinds 0, 1 (:367–371, :110–112)
```

Fact-set structs (`protocol_v3.rs:284–399`): `ClockFact { round_ticks: u32, elapsed: u64 }`, `EncounterFacts { mode: Option<EncounterMode>, pending_mode: Option<Option<EncounterMode>>, clock: Option<Option<ClockFact>> }`, `TimelineEntry { key: i32, entity: NetId }`, `PoolFact { pool: Ulid, current: u32, max: u32 }`, `EffectFact { effect: Ulid, expires_round: u64 }`, `OrderFact { ability: Ulid, target: NetId, repeat: bool }`, `StatFact { name: String, value: StatValue }`, `FactSet { pools: Option<Vec<PoolFact>>, effects: Option<Vec<EffectFact>>, order: Option<Option<OrderFact>>, stats: Option<Vec<StatFact>>, tags: Option<Vec<String>> }`, `HostFacts { rights: PauseRights { pause: bool, unpause: bool }, auto_pause: Option<AutoPauseToggles>, turn_timer_ms: Option<Option<u32>> }` (`:257–276`).

v4 lane 0 (`crates/crpg-net/src/protocol_v4.rs`, tags at `:29–34`):

```rust
pub enum IntentBody {                       // :95
    DeclareAction { ability: crpg_core::Ulid, target: NetId }, // tag 0
    EndTurn,                                // tag 1
    Stop,                                   // tag 2
    Pause,                                  // tag 3
    Unpause,                                // tag 4
    RequestMode { mode: EncounterMode },    // tag 5
    DeclareMove { destination: Point },     // tag 6
}
pub enum DeltaOp {                          // :155
    V3(crate::protocol_v3::DeltaOp),        // tags 0..=20, v3 bytes
    Moved { entity: NetId, points: Vec<Point> }, // tag 21
    Position { entity: NetId, position: Option<PositionFact> }, // tag 22
}
pub struct Point([i32; 3]);                 // :45
pub struct PositionFact { pub point: Point, pub moving: bool } // :67
```

v4 lane 1 (`crates/crpg-net/src/movement_v4.rs`): `MoveBody { MoveTo { destination: Point } /* tag 0 */, Halt /* tag 1 */ }` (`:76–84`), `MoveOutcome { Accepted { start_tick: u64 } /* tag 0 */, Superseded /* tag 1 */, Rejected(RejectionCode) /* tag 2 */ }` (`:101–113`), `MoveDown { Receipt(MoveReceipt) /* kind 0 */, Sample(MoveSample) /* kind 1 */ }` (`:155–162`).

Subprotocol enums: transfer `TransferDown { Begin(BeginTransfer) /* 0x10 */, Chunk(TransferChunk) /* 0x11 */, Cancel { epoch, transfer, reason } /* 0x12 */ }` (`protocol_transfer.rs:25–32`, `:235–249`), `TransferUp { Published { epoch, transfer } /* 0x20 */, Resync { epoch, after, reason } /* 0x21 */ }` (`:253–270`), `CancelReason { Superseded = 1, Aborted = 2 }` (`:183–188`), `ResyncReason { Expired = 1, Invalid = 2, Overflow = 3 }` (`:208–215`); `0x82` reuses these layouts with wider bounds (`transfer_v3.rs:1–20`). Resume tags `0x30` Ticket, `0x31` Accepted, `0x32` Rejected, `0x40` Request (`protocol_resume.rs:27–34`), `ResumeRejection { Denied = 1, Busy = 2 }` (`:200–205`), `ResumeDown { Ticket(ResumeTicket), Answer(ResumeResult) }` (`:278–283`).

### Size limits

- v1 shared maxima (`protocol.rs:58–95`): `MAX_INTENT_FRAME_BYTES = 4096`, `MAX_DELTA_FRAME_BYTES = 65536`, `MAX_DELTA_OPS = 256`, `MAX_WIRE_COLLECTION = 256`, `MAX_WIRE_STRING_BYTES = 256`, `MAX_WIRE_BYTES_FIELD = 4096`, `MAX_SNAPSHOT_BYTES = 1_048_576`, `MAX_VISIBLE_ENTITIES = 1024`, `MAX_SNAPSHOT_CHUNKS = 32`.
- Sequence bounds: `SEQ_FIRST = 1`, `SEQ_LAST = u64::MAX - 1` (`protocol.rs:41`, `:48`). `NetId` zero is invalid (`protocol.rs:219–233`).
- v3 fact bounds (`protocol_v3.rs:96–120`): `MAX_FACT_POOLS = 16`, `MAX_FACT_EFFECTS = 16`, `MAX_FACT_STATS = 32`, `MAX_FACT_TAGS = 8`, `MAX_FACT_NAME_BYTES = 32`, `MAX_TIMELINE_ENTRIES = 1024`, `MAX_CLOCK_ELAPSED = 2_147_483_647`, `MAX_DELTA_HEADER_BYTES_V3 = 24`, `MAX_FRAME_OP_BYTES_V3 = 65512`. `frame_spans` splits at 256 ops or `MAX_FRAME_OP_BYTES_V3` (`codec_v3.rs:1044–1060`).
- v4: `COORD_LIMIT_RAW = 1 << 29` (`protocol_v4.rs:38`), `MAX_MOVED_POINTS = 64` (`:41`), `Moved` needs 2..=64 points and no zero horizontal segment (`:182–200`). Lane-1: `MAX_MOVE_DOWN_BYTES = 1024`, `MAX_SAMPLE_HEADER_BYTES = 24`, `MAX_SAMPLE_ENTRY_BYTES = 26`, `MAX_SAMPLE_ENTRIES = 38` (`movement_v4.rs:50–57`); lane-1 intent cap is `MAX_INTENT_FRAME_BYTES` 4096 (`movement_v4.rs:230`). `frame_spans` v4 mirrors v3 (`codec_v4.rs:371–390`).
- `0x81`/`0x82`: `MAX_SEGMENT_BYTES = 4096`, `MAX_SEGMENTS_PER_CHUNK = 8`, `MAX_CHUNK_BYTES = 32_768`, `MAX_DOWN_FRAME_BYTES = 65536`, `MAX_UP_FRAME_BYTES = 4096`, `MAX_ENCODED_BODY_BYTES = 22_552` (`protocol_transfer.rs:40–50`); v3 `MAX_SNAPSHOT_BYTES_V3 = 4_194_304`, `MAX_SNAPSHOT_CHUNKS_V3 = 128`, `MAX_ENCODED_BODY_BYTES_V3 = 2_847_788` (`transfer_v3.rs:43–52`).
- `0x91`: `MAX_RESUME_FRAME_BYTES = 4096`, `MIN_RESUME_PROOF_BYTES = 16`, `MAX_RESUME_PROOF_BYTES = 128`, `MAX_RESUME_LANES = 4` (`protocol_resume.rs:40–49`).
- Net library bounds: `MAX_PAGE_OPS = 3 * 1024 + 1` (`interest.rs:21`), `MAX_FACT_PAGE_OPS = 1026` (`facts_v3.rs:32`), `MAX_PAGE_OPS_V3` (`facts_v3.rs:36`), `MAX_POSITION_PAGE_OPS = 1024` (`positions_v4.rs:27`), `MAX_PAGE_OPS_V4` (`:32`), `MAX_REPLICA_ENTITIES = 2048` (`replica.rs:20`).

## 4. How the last version was added

### v4 (tasks `tasks/T026p.md` in `crpg-net`, `tasks/T037.md` in `crpg-server`)

Task file: `tasks/T026p.md` (1611 lines), five serial parts, `crpg-net` only (`tasks/T026p.md:71–75`). Commits (`git log --all --grep`): T026p1 `7d5cdad8`/`a2631acd`; T026p2 `8b9bfce4`/`82706aeb`; T026p3 `6f0af08e`/`72751b69`; T026p4 `1c27fc08`/`15dfa24c`; T026p5 `5fb2c2a1`/`04fe11b6`; merge `f856b58d` (PR #94). Host side: `tasks/T037.md`, parts a–e (`:80–84`), commits `d25fc35c`/`0a27174d` (T037b) and T037c `0c5bfb56`/`cf30aec2`.

Files, codecs, goldens, tests (`tasks/T026p.md:97–125`):

- T026p1 (`tasks/T026p.md:99–104`): new `crates/crpg-net/src/protocol_v4.rs`, `crates/crpg-net/src/codec_v4.rs`; `codec_v3.rs` exactly two tokens (`extend_op`, `take_op` become `pub(crate)`, `tasks/T026p.md:146–148`); `lib.rs` two `pub mod` lines + doc sentence; new `tests/v4_wire.rs`, `tests/v4_wire_contract.rs`; `docs/architecture/crpg-net.md`, `crates/crpg-net/AGENTS.md`.
- T026p2 (`tasks/T026p.md:107–109`): new `movement_v4.rs`; `lib.rs` one line; new `tests/v4_movement.rs`, `tests/v4_movement_contract.rs`; docs.
- T026p3 (`tasks/T026p.md:112–114`): new `positions_v4.rs`, `projection_v4.rs`; `lib.rs`; new `tests/v4_positions.rs`; docs.
- T026p4 (`tasks/T026p.md:117–119`): new `pool_v4.rs`; `lib.rs`; new `tests/v4_pool.rs`; docs.
- T026p5 (`tasks/T026p.md:122–124`): new `replica_v4.rs`, `outbox_v4.rs`; `replica_v3.rs` exactly one token (`apply_op` becomes `pub(crate)`, `tasks/T026p.md:149–150`); `lib.rs`; new `tests/v4_replica.rs`; docs.
- Goldens: "none new. Every v4 expectation is a literal byte or value oracle, or a differential against the v3 code, inside the new suites; no golden file is written." (`tasks/T026p.md:131–134`).
- Nothing pinned moves: every existing `crpg-net/src` file except `lib.rs` and the two visibility edits; every existing test file; the six `crpg-testkit/goldens/` files; every `crpg-sim/tests/goldens/` file; every `crpg-server` `authority_hash` assertion (`tasks/T026p.md:130–141`). Existing-test edits: none (`tasks/T026p.md:151`).
- Host side (`tasks/T037.md:88–121`): new private `crates/crpg-server/src/nav.rs`, `host_v4.rs`; `host.rs`, `host_v3.rs`, `lib.rs`; new tests `host_nav.rs`, `host_v4_session.rs`, `host_v4_move.rs`, `host_lane1.rs`; new `crates/crpg-testkit/tests/host_movement.rs`; goldens "none new, none moved" (`tasks/T037.md:94`, `:102`, `:108`, `:114`, `:120`).

### v3 (`tasks/T140.md`, `tasks/T140r.md`, `tasks/T141.md`)

- T140a–e (`tasks/T140.md:111–140`): new `protocol_v3.rs`, `codec_v3.rs` (a); facts added to them + new `projection_v3.rs` (b); new `facts_v3.rs` (c); new `transfer_v3.rs`, edits `facts_v3.rs` (d); new `reassembly_v3.rs` (e); `lib.rs` one or two `pub mod` lines per part; docs. New tests `v3_wire*`, `v3_facts_wire*`, `v3_fact_view*`, `v3_snapshot*`, `v3_reassembly*` (each `.rs` + `_contract.rs`). T140b edits T140a's `v3_wire.rs` / `v3_wire_contract.rs` in exactly EX1–EX5 (`tasks/T140.md:1584–1612`). Goldens: "none new" and "Nothing pinned moves" (`tasks/T140.md:143–155`). Commits: T140a `7b4e0d44`, T140b `431fa88e`, T140c `6e21ba16`, T140d `8bd21464`, T140e `5d8e87ee`; merges `ec4669d7`, `2c221ac2`.
- T140r1/r2 (`tasks/T140r.md:75–86`): new `pool_v3.rs`, `replica_v3.rs`; `lib.rs` one line each; new tests `v3_pool*`, `v3_replica*`; goldens none (`tasks/T140r.md:88–90`); commits `ddf540e9`, `2997311d`; merge `095ed204`.
- T141 (`tasks/T141.md:93–126`): `crpg-server` `capture.rs`, `checkpoint.rs`, `host.rs`, new private `host_v3.rs`, `lib.rs`; tests `host_records*`, `host_ops.rs`, `host_pause.rs`, `host_v3_session.rs`, `host_v3_publish.rs`, `host_v3_timing.rs`; goldens none new or moved (`tasks/T141.md:131–144`); commits `da517bbb`, `865ae781`, `f9a46d31`, `c04f7634`; merge `2c85ec61`.

## 5. Facts and filtering

### Fact kinds and who may see each

| Kind | Wire carrier | Grant / holder | Filter field |
|---|---|---|---|
| presence | `EntityEnter`/`EntityLeave`/`Spawned`/`Despawned` | `FieldMask.presence` per row | `interest.rs:40–48`, `:470–481` |
| health | `Health` (v1/v2/v3) | `FieldMask.health` per row; also `EntityDisclosure.health` server-side | `interest.rs:483–490`; `host.rs:183–184` |
| turn state | `Turn` (v1–v3) | `ViewerContext.turn_granted` | `interest.rs:74–94`, `:492–520` |
| pools | `FactSet.pools: Option<Vec<PoolFact>>` | `FactMask.pools` (`EntityFactGrant.pools`) | `facts_v3.rs:42–43`, `:351`; `host.rs:249` |
| effects | `FactSet.effects: Option<Vec<EffectFact>>` | `FactMask.effects` (`EntityFactGrant.effects`) | `facts_v3.rs:44–45`, `:352–353`; `host.rs:251` |
| standing order | `FactSet.order: Option<Option<OrderFact>>` | `FactMask.order`; host sets it true only when `control` contains the entity (controlling peer only) | `facts_v3.rs:46–47`, `:354–366`; `host_v3.rs:428`, `:447` |
| stats | `FactSet.stats: Option<Vec<StatFact>>` | `FactMask.stats` (`EntityFactGrant.stats`) | `facts_v3.rs:48–49`, `:368`; `host.rs:253` |
| record tags | `FactSet.tags: Option<Vec<String>>` | `FactMask.tags` (`EntityFactGrant.tags`) | `facts_v3.rs:50–51`, `:369`; `host.rs:255` |
| encounter mode | `EncounterFacts.mode` | `EncounterGrants.mode` | `facts_v3.rs:87–88`, `:314` |
| pending mode | `EncounterFacts.pending_mode` | `EncounterGrants.pending_mode` | `facts_v3.rs:89–90`, `:315` |
| round clock | `EncounterFacts.clock` | `EncounterGrants.clock`; invalid clock withheld | `facts_v3.rs:91–92`, `:316–317` |
| timeline | `DeltaOp::Timeline { entries }` | `EncounterGrants.timeline`; hidden entities dropped | `facts_v3.rs:93–94`, `:323–343` |
| pause state | `DeltaOp::Clock { paused }` | paused bool always; reason under `HostGrants.pause_reason` | `facts_v3.rs:403–409` |
| host facts | `DeltaOp::HostFacts(HostFacts)` | rights always; `auto_pause` under `HostGrants.auto_pause`; `turn_timer_ms` under `HostGrants.turn_timer` | `facts_v3.rs:413–419` |
| position | `DeltaOp::Position { entity, position }` and lane-1 samples | `PositionRow.granted` per row, read on every sample call | `positions_v4.rs:36–45`, `:145–201`, `:220–260` |
| `Moved` event | `DeltaOp::Moved { entity, points }` | `EventCandidate::Moved.disclose` | `projection_v4.rs:25–34`, `:56–68` |
| v2/v3 events | `ActionResolved`, `TurnStarted`, `EncounterEnded`, `RoundStarted`, `ModeChanged`, `OrderEnded`, `Joined`, `Left` | `Option` field/`disclose` flag; candidate omitted whole when missing | `projection_v3.rs:6–8`, `:57–105`; `projection_v2.rs` (`EventCandidate`) |

- Every grant type defaults to deny: `FactMask` `Default` (`facts_v3.rs:38–40`), `EncounterGrants` (`:84–86`), `HostGrants` (`:373–378`), `DisclosureGrants` (`host.rs:203–205`), `FactGrants` (`host.rs:258–260`). A missing grant row is all-false (`host_v3.rs:346–364`).
- "Withheld" is `None` / omitted bytes, never zero (`facts_v3.rs:9–10`; `protocol_v3.rs:20–23`). A disclosed empty list is distinct from withheld (`protocol_v3.rs:383–399`). Over-limit families are withheld, not truncated (`facts_v3.rs:345–371`).
- Server-side disclosure facts (`EntityDisclosure`, `host.rs:178–201`): `present`, `health`, `spawn`, `despawn`, `died`, `action_actor`, `action_target`, `action_outcome`, `action_damage`, `turn_start`; `DisclosureGrants` also `abilities`, `encounters`, `turn_round`, `encounter_end`, `turn_state` (`host.rs:205–218`). `EntityFactGrant` carries only pools, effects, stats, tags (`host.rs:245–256`); order is not grantable (`host_v3.rs:428`). `DEFAULT_HOST_GRANTS` sets all three host grants true (`host.rs:226–230`).

### Filter code path (`file:line`)

1. Server builds one viewer's read: `read_world` (`crates/crpg-server/src/host_v3.rs:373–470`) from `DisclosureGrants`, `FactGrants` and `control`, building `EntityFact` (`:404–416`), combatant `FactRow` (`:420–443`), creature `FactRow` (`:446–462`), timeline and encounter (`:463+`).
2. `WorldRead::viewer` and `fact_context` (`host_v3.rs:315–343`).
3. Interest filter: `InterestView::project_delta` (`crates/crpg-net/src/interest.rs:225–332`, visible rows `:460–468`, rendered rows `:470–481`), `project_snapshot` (`:334–396`).
4. Fact filter: `facts_v3::project_page` (`facts_v3.rs:206–302`): checks epochs/bounds/duplicates before mutation (`:212–235`), then encounter image (`:306–319`), timeline image (`:323–343`), visible rows by `view.net_id` (`:243–248`), emission and memory update (`:258–295`). `project_snapshot_v3` (`:441–507`) uses the same `row_image` (`:348–371`).
5. Host facts: `clock_op` / `host_facts_op` (`facts_v3.rs:403–419`).
6. Position filter: `positions_v4::project_page_v4` (`positions_v4.rs:145–201`), `project_samples` (`:220–260`, grant read every call and key never added), `project_snapshot_v4` (`:272–287`, clears memory).
7. Event projection: `projection_v3::project_events` (`projection_v3.rs:57–115`) and `projection_v4::project_events` (`projection_v4.rs:44–74`).
8. Server call sites: `replication.rs:210` (`project_snapshot_v3`), `:228–234` (`clock_op`, `host_facts_op`), `:311` (`project_snapshot_v4`), `:330` (`project_page_v4`), `:340–343` (host ops), `:493` (`project_page`), `:523–543`, `:633` (`project_page_v4`), `:675–695`.

### Tests that prove a hidden fact does not leak

- `crates/crpg-net/tests/v3_fact_view.rs`: `c5_resend_re_emits_only_disclosed_images:734`, `c6_no_grant_viewer_gets_no_fact_op:923`, `c7_hidden_inputs_do_not_move_bytes:984`, `each_row_grant_on_and_off:1128`, `each_encounter_grant_on_and_off:1161`, `c9_overlimit_withheld:1369`, `timeline_drops_hidden_and_foreign_entities:1602`, `c13_host_fact_grants:1810`, `c13_every_grant_combination:1868`, `c13_withheld_host_fields_do_not_move_bytes:1929`, `c15_invalid_clock_is_withheld_never_refused:2109`.
- `crates/crpg-net/tests/v3_fact_view_contract.rs`: `c02_every_grant_combination:712`, `c04_every_mask_renders_only_granted_families:857`, `c04_rows_for_invisible_keys_are_ignored:898`, `c09_overlimit_families_are_withheld_not_truncated:1033`, `c05_resend_skips_withheld_images:1139`, `c06_no_grant_viewer:1197`, `c07_hidden_inputs_do_not_move_bytes:1231`, `c15_invalid_clock_is_withheld_not_refused:1334`, `c13_every_grant_combination:1533`, `c13_withheld_inputs_do_not_move_bytes:1578`, `revoke_timeline_grant_emits_forget_once:1711`, `revoke_pending_mode_and_clock_grants_alone:1778`.
- `crates/crpg-net/tests/v3_snapshot.rs`: `d6_snapshot_withholds_by_grant:2489`.
- `crates/crpg-net/tests/v4_positions.rs`: `q4_revoke_after_disclosure:554`, `q6_late_grant_and_rowless_key:688`, `q6_rows_of_invisible_keys_are_ignored:713`, `q8_resend_with_a_revoked_and_a_late_grant:779`, `q10_no_grant_viewer_sees_no_position:933`, `q10_control_the_same_scene_with_grants_discloses:970`, `q12_hidden_values_move_no_bytes:981`.
- `crates/crpg-net/tests/snapshot_transfer.rs`: `revocation_never_republishes_hidden_facts:4247`, `hidden_values_never_reach_bytes:4355`; `snapshot_transfer_contract.rs`: `revocation_never_republishes_hidden_facts:2598`, `hidden_values_never_reach_bytes:2705`.
- `crates/crpg-net/tests/interest.rs`: `i05_hidden_spawn_consumes_nothing:883`, `i16_hidden_inputs_do_not_move_bytes:1982`; `conformance.rs`: `hidden_lifecycle_never_leaks_and_died_is_not_despawn:1152`.
- `crates/crpg-net/tests/v3_facts_wire.rs`: `constants_and_withheld_predicates_are_pinned:268`.
- Server tests: `crates/crpg-server/tests/host_capture.rs`: `hidden_fields_absent_from_snapshots_and_replies:980`, `narrowing_grants_resynchronize_without_leak:1429`; `host_v3_session.rs`: `c2_bind_withheld:533`, `c8_revoke_after_disclosure:1079`, `c10_control_over_disclosure_grants:1744`; `host_v4_session.rs`: `b3_withhold_after_disclosure:1055`, `b13_withheld_publishes_to_that_session_alone:1993`; `host_v4_move.rs`: `samples_respect_the_withheld_list:1407`; `host_reconnect_v4.rs`: `v8_the_withheld_set_is_unchanged_by_grace_and_resume:948`; `crates/crpg-server/src/host/tests/g13_plan_v4_survivors.rs:178` (`withheld publishes to that session alone`); `crates/crpg-server/tests/host_approach_tb.rs:687` (`a withheld target grant skips only that target`).

## 6. Offers, actions and intents

- **No offer message exists on the wire today.** The v4 delta vocabulary is only `V3`, `Moved`, `Position` (`protocol_v4.rs:155–174`); v3's delta vocabulary has no options/offers op (`protocol_v3.rs:753–891`). Search `grep -rn "Offer\|offer" crates/crpg-net/src` finds only `offer_transfer`/`offer_delta` in the receiver gates (`pool_v3.rs:264`, `:571`; `pool_v4.rs:227`, `:534`), not wire messages.
- **What a player may submit is a server read call, not wire data.** `Host::legal_intents` (`crates/crpg-server/src/host/read.rs:20–66`), `Host::legal_orders` (`read.rs:68–125`), `Host::approach_orders` (`crates/crpg-server/src/host/approach.rs:20`), `Host::approach_intents` (`approach.rs:111`). They call the sim's `legal_actions` (`crates/crpg-sim/src/combat/plan.rs:496`, bounded by `MAX_LEGAL_ACTIONS = 4096`, `crates/crpg-sim/src/combat/definition.rs:25`) and filter each action through `legal_body` (`crates/crpg-server/src/host/resolve.rs:184–210`), which checks target `present && action_target` (`:190–194`).
- **Verbatim types:**
  - `crates/crpg-server/src/host.rs:295–300`:
    ```rust
    pub struct LegalIntent {
        pub actor: NetId,
        pub body: IntentBody, // crpg_net::protocol::IntentBody (v1): DeclareAction | EndTurn
    }
    ```
    `body` is `crpg_net::protocol::IntentBody` (imported `crates/crpg-server/src/host.rs:34–37`), so offers can only describe the two v1 bodies `DeclareAction { ability: Ulid, target: NetId }` and `EndTurn` (`crates/crpg-net/src/protocol.rs:269–279`); `Stop`, `Pause`, `Unpause`, `RequestMode` and `DeclareMove` are never offered.
  - `crates/crpg-server/src/host.rs:879–891` (server-internal intent):
    ```rust
    enum Intent {
        Operation(Operation),
        Pause,
        Unpause,
        Mode(EncounterMode),
        Move([Fx16_16; 3]),
    }
    ```
    `Resolved { actor: EntityId, intent: Intent, combat: Option<CombatAction> }` (`host.rs:895–902`); `Accepted` (`host.rs:929–945`) is `Combat { actor, target, outcome } | Control { actor } | Operation { actor, target }`.
  - `crates/crpg-godot/src/core/client.rs:387–392`:
    ```rust
    pub(crate) struct Offered {
        pub(crate) actor: NetId,
        pub(crate) body: IntentBody, // crpg_net::protocol::IntentBody (v1)
    }
    ```
  - `crates/crpg-godot/src/core/authority/v4.rs:244–251`:
    ```rust
    pub(crate) struct OptionsReply {
        pub(crate) options: Vec<Offered>,
        pub(crate) refused: u64,
    }
    ```
  - Wire intent frame/body (v4): `IntentFrame { epoch, lane, seq, observed_tick, actor, body }` (`protocol_v4.rs:78–91`) and `IntentBody` variants above (`:95–122`), tags `INTENT_TAG_*` 0..=5 in `protocol_v3.rs:43–53` and `INTENT_TAG_DECLARE_MOVE = 6` in `protocol_v4.rs:30`. v1's `IntentFrame`/`IntentBody` are `protocol.rs:245–279`.
- **Where `crpg-server` builds or reads them:** `legal_intents` (`read.rs:20`), `legal_orders` (`read.rs:68`), `approach_orders` (`approach.rs:20`), `approach_intents` (`approach.rs:111`); `resolve_action` matches `IntentBodyV4` (`host/resolve.rs:26–43`), `resolve_v3` matches `IntentBodyV4` exhaustively (`:65–103`), `body_v3` maps v4 to v3 bodies and returns `None` for `DeclareMove` (`:154–166`), `resolve_move_actor` (`:120–145`); admission decodes and canonicalises intents per session codec (`host/admission.rs:157–253`); lane-1 decode is `host/lane1.rs:94`.
- **Where `crpg-godot` builds or reads them:** in-process reads `authority.rs:600–615` (`legal_intents` into `StepReport.options`), `authority/v4.rs:251–274` (`read_options`), `:276–291` (`read_walk` appends `approach_intents`), `:293–316` (`read_orders` appends `legal_orders` and `approach_orders`); `NpcHook` reads `host.legal_intents(self.npc)` (`authority/v4.rs:86–90`). Client side: `Offered` and `option_labels` (`client.rs:700–730`), `Client::step` builds `IntentFrame` with `body: offered.body` (`client.rs:665–690`); `client_v4.rs:255–267` matches `IntentBody` (v1) and converts to `IntentBodyV4`, never offering other variants; `client_v4.rs:290` uses the first option's actor for `DeclareMove`. `SessionView` exposes `option_labels`/`option_targets`/`option_actors` (`client.rs:114–128`), read by GDScript (`apps/client/scripts/AdventureRt.gd:59–60`, `CombatHud.gd:133`) and `submit_option` (`crates/crpg-godot/src/core/mod.rs:534–552`).
- **Offers are advisory:** `Host::legal_intents` documents "Options are advisory and confer no authorization: execution revalidates epoch, sequence and state" (`read.rs:16–19`); `legal_orders` repeats it (`read.rs:66–67`).

## 7. The data that v5 would carry

### `crpg-sim` operation registry: public surface (signatures only)

Re-exported from `crates/crpg-sim/src/lib.rs:73–77`; defined in `crates/crpg-sim/src/operation/`.

```rust
// operation/mod.rs
pub const AREA_TRAVEL: &str = "area.travel";               // :41
pub const COMBAT_USE_ABILITY: &str = "combat.use_ability"; // :44
pub const COMBAT_END_TURN: &str = "combat.end_turn";       // :46
pub const COMBAT_STOP: &str = "combat.stop";               // :48
pub const REST_TAKE: &str = "rest.take";                   // :51
pub const MAX_OPERATION_UNITS: u32 = 100_000;              // :54

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {                                     // :58
    pub id: String,
    pub actor: EntityId,
    pub target: Option<EntityId>,
    pub args: BTreeMap<String, DataValue>,
}
impl Operation { pub fn call(&self) -> ActionCall; }       // :71

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied { Combat(Option<ActionOutcome>), Done }   // :81

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandlerRefusal { Combat(CombatError), Rule(&'static str), Budget } // :90

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationRefusal {                                // :122
    BadOperationId, UnknownOperation, Arguments(SignatureError), CallTooLarge, Target,
    Precondition(HandlerRefusal), Run(HandlerRefusal), Budget,
    NotAllowedChange { store: Store }, Commit(HistoryError),
}
impl OperationRefusal { pub fn step(&self) -> u8; }        // :150 (1,2,4,5,6,7)

// operation/context.rs
pub enum Store { /* 16 variants */ }                       // :17
impl Store { pub const ALL: [Store; 16]; pub const fn scope(self) -> Scope; } // :54,:76
pub enum Scope { /* ... */ }                               // :97
pub struct StoreSet(u32);                                  // :108
impl StoreSet { pub const EMPTY: StoreSet; pub const fn with(self, Store) -> StoreSet;
                pub const fn contains(self, Store) -> bool; } // :114–122
pub struct OperationContext<'w> { /* ... */ }              // :134
impl OperationContext<'_> {                                // :176–226
    pub fn actor(&self) -> EntityId;
    pub fn target(&self) -> Option<EntityId>;
    pub fn units_left(&self) -> u32;
    pub fn read<R>(&mut self, impl FnOnce(&World) -> R) -> Result<R, HandlerRefusal>;
    pub fn stage<R>(&mut self, impl FnOnce(&mut World) -> R) -> Result<R, HandlerRefusal>;
    pub fn read_campaign<R>(&mut self, ..) -> Result<R, HandlerRefusal>;
    pub fn stage_campaign<R>(&mut self, ..) -> Result<R, HandlerRefusal>;
}

// operation/registry.rs
pub enum TargetRule { Forbidden, Required, Optional }      // :21
pub struct OperationHandler {                              // :33
    pub target: TargetRule,
    pub changes: StoreSet,
    pub precondition: fn(&World, &Operation) -> Result<(), HandlerRefusal>,
    pub run: fn(&mut OperationContext<'_>, &Operation) -> Result<(), HandlerRefusal>,
}
pub struct HandlerBinding { pub id: String, pub handler: OperationHandler } // :46
pub struct OperationRegistry { /* private ActionSignatureStore + entries */ } // :78
impl OperationRegistry {                                   // :83–191
    pub fn new(bundle: Ulid, signatures: Vec<ActionSignature>, handlers: Vec<HandlerBinding>)
        -> Result<Self, RegistryError>;
    pub fn builtins() -> Self;
    pub fn identity(&self) -> &ActionBundleIdentity;
    pub fn signature(&self, id: &str) -> Option<&ActionSignature>;
    pub fn ids(&self) -> impl Iterator<Item = &str> + '_;
    pub fn admit(&self, operation: &Operation) -> Result<(), OperationRefusal>;
}
pub enum RegistryError { TooManyOperations, BadOperationId { id: String }, EngineNamespace { id: String },
    DuplicateId { id: String }, HandlerWithoutSignature { id: String },
    SignatureWithoutHandler { id: String }, Signature(SignatureError) } // :240–262
```

Bounds used by the registry: `MAX_ACTION_SIGNATURES = 1024` (`crates/crpg-data/src/action_signatures.rs:35`), `MAX_ACTION_ID_BYTES = 128` (`:39`), `MAX_ACTION_PARAMETERS = 32` (`:37`), `MAX_ACTION_CALL_BYTES = 65_536` (`:41`), `MAX_ACTION_VALUE_DEPTH = 32` (`:46`), `MAX_ACTION_VALUE_NODES = 4096` (`:47`), `MAX_ACTION_VALUE_STRING_BYTES = 4096` (`:49`); `MAX_OPERATION_ID_BYTES = 64` (`crates/crpg-data/src/ir.rs:321`); `MAX_OPERATION_CALL_BYTES = 4_096` (`crates/crpg-sim/src/history.rs:74`), which `OperationRegistry::admit` checks (`registry.rs:214–216`). `HistoryWorld::apply_operation` is at `crates/crpg-sim/src/history/apply.rs:50`; `Campaign::apply_operation` at `crates/crpg-sim/src/campaign.rs:333`.

Preview types (A1.10's odds preview): `preview_action(world: &World, actor: EntityId, ability: Ulid, target: EntityId, rules: &PreviewRules) -> Result<ActionPreview, PreviewError>` (`crates/crpg-sim/src/preview/mod.rs:305–312`); `PreviewScope { Actionable, Planning }` (`:39–43`); `PreviewRules { scope: PreviewScope, max_cost: u64 }` with `from_wire(Option<&crpg_data::PreviewWire>) -> Option<Self>` (`:48–74`); `ActionPreview { attack_space: PreviewCount, outcomes: Vec<OutcomeOdds> }` (`:77–82`); `OutcomeOdds { outcome: Outcome, count: PreviewCount, natural: PreviewCount, damage_space: PreviewCount, damage: Vec<(u32, PreviewCount)> }` (`:88–99`); `PreviewPart` (`:105–117`); `PreviewError { Rejected(CombatError), TooLarge { part, cost, limit } }` (`:121–132`); `PreviewCount` (`crates/crpg-sim/src/preview/count.rs:15`); `MAX_PREVIEW_COST` (`crpg-sim/src/lib.rs:78`).

### `crates/crpg-game/src/operations.rs`: public surface (signatures only)

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationSource {                                  // :19
    Builtin,
    Declared { file: SourcePath, target: crpg_data::OperationTarget },
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationEntry { /* private signature, source */ } // :36
impl OperationEntry {
    pub fn signature(&self) -> &ActionSignature;            // :42
    pub fn source(&self) -> &OperationSource;               // :46
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationTable { /* BTreeMap<String, OperationEntry> */ } // :55
impl OperationTable {
    pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self; // :64
    pub fn get(&self, id: &str) -> Option<&OperationEntry>;  // :103
    pub fn ids(&self) -> impl Iterator<Item = &str> + '_;    // :108
    pub fn declared_signatures(&self) -> Vec<ActionSignature>; // :115
}
pub(crate) fn page_findings(loaded: &LoadedCampaign, operations: &OperationTable,
    pages_call_operations: bool) -> Vec<Diagnostic>;         // :134
```

Table build order: engine built-ins from `crpg_sim::OperationRegistry::builtins()` first, then each `crpg.actions/1` document's `operations` in order, first entry per id wins (`operations.rs:81–101`). `declared_signatures` yields only `Declared` entries, sorted by id (`:113–121`). Exported from `crates/crpg-game/src/lib.rs:29`.

### F0j-1 table fields: `GameDefinition` public surface (signatures only)

```rust
// definition.rs
pub struct GameIdentity { pub campaign: Ulid, pub version: String, pub digest: Digest } // :20
pub struct Entry { pub world: Ulid, pub area: Ulid, pub spawn: Ulid, pub transform: Transform } // :31
pub struct PageSet { /* pages, quests, subjects */ }        // :45
impl PageSet { pub fn pages(&self) -> &[EventGraph]; pub fn quests(&self) -> &[Quest];
               pub fn subjects(&self) -> &SubjectIndex; }   // :62–76

pub struct GameDefinition { /* 12 private fields */ }       // :79
impl GameDefinition {
    pub fn identity(&self) -> &GameIdentity;                // :129
    pub fn campaign(&self) -> &LoadedCampaign;              // :134
    pub fn manifest(&self) -> &Campaign;                    // :139
    pub fn variables(&self) -> &[VarDecl];                  // :144
    pub fn pages(&self) -> &PageSet;                        // :149
    pub fn entry(&self) -> &Entry;                          // :154
    pub fn area_bounds(&self) -> &BTreeMap<Ulid, Bounds>;   // :159
    pub fn placed_creatures(&self) -> &BTreeMap<Ulid, PlacedCreature>; // :164
    pub fn placed_creature(&self, placement: Ulid) -> Option<&PlacedCreature>; // :169
    pub fn creature_spec(&self, placement: Ulid, ruleset: Ulid) -> Option<CreatureSpec<'_>>; // :175
    pub fn spec_tables(&self) -> SpecTables<'_>;            // :194
    pub fn relations(&self) -> &Relations;                  // :199
    pub fn seats(&self) -> &Seats;                          // :204
    pub fn presentation(&self) -> &Presentation;            // :209
    pub fn operations(&self) -> &OperationTable;            // :214
    pub fn build_interpreter(&self, vocabulary: PageVocabulary)
        -> Result<Interpreter, Vec<PageProblem>>;           // :221
}

// presentation.rs
pub struct Presentation { /* strings, combatants, abilities */ } // :13
impl Presentation {
    pub fn text(&self, key: &str) -> String;                // :82
    pub fn combatant(&self, placement: Ulid) -> (String, String); // :87  (name, side)
    pub fn abilities(&self) -> &BTreeMap<Ulid, String>;     // :95
}

// seats.rs
pub const IMPLICIT_SLOT: &str = "player";                   // :11
pub struct Seat { pub slot: String, pub controls: Vec<Ulid> } // :15
pub struct Seats { /* slots, implicit */ }                  // :24
impl Seats { pub fn slots(&self) -> &[Seat]; pub fn implicit_encounter(&self) -> Option<Ulid>; } // :102,:107

// relations.rs
pub use crpg_sim::HOSTILE_BELOW;                            // :8
pub struct Relations { /* Hostility */ }                    // :13
impl Relations { pub fn disposition(&self, from: Ulid, to: Ulid) -> Option<i32>;
                 pub fn regards_hostile(&self, from: Ulid, to: Ulid) -> bool;
                 pub fn opposed(&self, a: Side, b: Side) -> bool;
                 pub fn hostility(&self) -> &Hostility; }   // :35–53

// compile.rs and lib.rs
pub struct Compiled { pub definition: GameDefinition, pub findings: Vec<Diagnostic> } // :25
pub enum CompileError { EngineVersion { text: String }, Load(DataError), Invalid(Vec<Diagnostic>),
                        Pages(CampaignPagesError) }         // :34
pub fn compile(..) -> Result<Compiled, CompileError>;       // :85 (called at :85)
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION"); // lib.rs:32
pub const CONTENT_DIGEST_TAG: &[u8] = b"crpg.content-digest/1\n"; // digest.rs:11
```

`Presentation` is built by `from_loaded` from `crpg.locale/1` strings, `Faction.name` for sides, `Ability.name` for ability labels and placement/creature names (`presentation.rs:19–80`); it has no per-seat field and no bound on sizes (private `BTreeMap`s, `:13–17`). `GameDefinition` is built only by `compile` through `pub(crate) fn new` (`definition.rs:94–127`).

## 8. Tests, goldens, fuzz targets

### Every test in `crpg-net` (36 integration files + 2 unit modules; 778 `#[test]` total)

Counts are `grep -c "#\[test\]"` at `023e1863`. `tests/support/{driver,fixture,hostile}.rs` are helpers with 0 tests.

| File | Tests |
|---|---|
| `tests/audit_gaps.rs` | 1 |
| `tests/codec.rs` (v1) | 28 |
| `tests/conformance.rs` (v1) | 22 |
| `tests/events_v2.rs` (v2) | 6 |
| `tests/hostile_delta.rs` | 13 |
| `tests/hostile_delta_ops.rs` | 11 |
| `tests/hostile_session.rs` | 13 |
| `tests/hostile_transfer.rs` | 13 |
| `tests/interest.rs` (T027b) | 18 |
| `tests/malicious_client.rs` | 14 |
| `tests/reconnect_wire.rs` (resume) | 21 |
| `tests/replica.rs` (v2 replica) | 19 |
| `tests/snapshot_transfer.rs` / `snapshot_transfer_contract.rs` | 31 / 46 |
| `tests/token_bucket_regression.rs` | 3 |
| `tests/transport.rs` | 28 |
| `tests/v3_fact_view.rs` / `_contract.rs` | 32 / 40 |
| `tests/v3_facts_wire.rs` / `_contract.rs` | 44 / 17 |
| `tests/v3_pool.rs` / `_contract.rs` | 27 / 11 |
| `tests/v3_reassembly.rs` / `_contract.rs` | 15 / 10 |
| `tests/v3_replica.rs` / `_contract.rs` | 10 / 17 |
| `tests/v3_snapshot.rs` / `_contract.rs` | 33 / 29 |
| `tests/v3_wire.rs` / `_contract.rs` | 13 / 14 |
| `tests/v4_movement.rs` / `_contract.rs` | 20 / 55 |
| `tests/v4_pool.rs` | 13 |
| `tests/v4_positions.rs` | 26 |
| `tests/v4_replica.rs` | 17 |
| `tests/v4_wire.rs` / `_contract.rs` | 14 / 11 |
| unit `src/interest.rs` / `src/replica.rs` | 6 / 17 |

Wire-version rejection tests (must be extended for v5): `codec.rs:317` (`unknown_version_rejected`), `conformance.rs:937`, `events_v2.rs:203–231`, `v3_wire.rs:161` (`a1_v3_version_gate`), `v3_wire_contract.rs:152`, `v3_snapshot.rs:541` (`d2_version_refusals`), `v3_snapshot_contract.rs:794`, `v3_pool.rs:788` (`p6_version_and_wire_refusals`), `v3_pool_contract.rs:698`, `v4_movement.rs:923` (`other_codecs_refuse_movement_version`), `reconnect_wire.rs:291–292`, `:348`. Hostile suites enumerate `Wire` variants: `hostile_delta.rs:28,36` (`V1..V4`), `hostile_delta_ops.rs:36,44` (`V1..V4`), `malicious_client.rs:46,58` (8 wires), `hostile_session.rs`, `hostile_transfer.rs`.

### Fuzz targets

Not found. `find . -path ./target -prune -o -iname "*fuzz*" -print` returned no path; no `fuzz/` directory exists in the workspace.

### Goldens

16 golden files exist, none named for a protocol version and none containing "protocol", "wire" or "version" (`grep -rln "protocol|wire|version" crates/crpg-testkit/goldens crates/crpg-sim/tests/goldens` returned nothing):
- `crates/crpg-testkit/goldens/`: `combat_basic_*`, `replay_basic_*`, `srd_lite_*` for `rust-1.98.0_x86_64-pc-windows-msvc_test-default` and `..._x86_64-unknown-linux-gnu_test-default` (6 files; lines are hashes, e.g. `combat_basic...golden:1–8`).
- `crates/crpg-sim/tests/goldens/`: `history_v1`, `history_v2`, `history_v3`, `movement_v1`, `surface_v1`, each for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` (10 files).

### Elsewhere: tests pinning wire bytes or the version

- `crpg-net-quic`: `src/handshake.rs:31`, `:199–202` (compile-time asserts equating wire limits); `tests/quic.rs:72` (`frame_and_handshake_bytes_are_exact`), `:711` (`malformed_hello_refused_with_exact_codes`); `tests/channel.rs:515` (`channel_wire_constants_and_header_bytes`), `:779` (`v2_wire_bytes_are_exact`), `:1821` (`resume_opening_wire_bytes_are_exact`); `tests/hostile_welcome.rs:537` (`movement_welcome_needs_version_4`); `tests/movement.rs:381` (`m3_movement_hello_and_welcome`).
- `crpg-server`: `tests/host_capture.rs:640` (`valid_action_applied_through_bytes`), `:840` (`unknown_version_refused_at_ingress`), `:980` (`hidden_fields_absent_from_snapshots_and_replies`); `tests/audit_gaps.rs:63` (`end_turn(version: u8, ...)`); `tests/host_legal.rs:130` (`intent_bytes`), `:140`; `tests/host_lane1.rs:195–206` (literal lane-1 bytes); `tests/host_quic_move.rs:656` (`declare_strike_bytes`), `:672` (`end_turn_bytes`); `tests/host_quic.rs:874` (`lockstep_bytes`); `tests/host_v4_session.rs`, `tests/host_v4_move.rs`, `tests/host_reconnect_v4.rs`; `src/host/tests/g02..g24` (host unit suites, `g21_operation_entry.rs:414` and `g22_operation_entry_contract.rs:552` pin `host.history.version() == 4`); `src/host/frames.rs:24–34` (codec→code map).
- `crpg-godot`: `src/core/client/tests.rs:562` (decodes v1 intent bytes); `src/core/tests.rs:414`, `:427`, `:1284`, `:1290` (decode v2 deltas); `src/core/client_v4/tests.rs:556`, `:586`, `:968`, `:985` (decode v4 intents); `src/core/tests/hostile.rs`; `src/core/client.rs:12` (`encode_intent` from `codec_v2`), `src/core/client_v4.rs:14` (`codec_v4`), `src/core/authority/v4.rs:14` (`codec_v2::encode_intent`).
- `crpg-testkit`: `tests/support/headless.rs:41` imports `protocol_v4::PROTOCOL_VERSION as V4`; `tests/host_movement.rs`, `tests/desync.rs`, `tests/headless_harness.rs`, `tests/host_malicious.rs` use v4 wire; `tests/support/headless.rs` builds v4 frames.
- `crpg-cli`: `src/main.rs:1911` and `:3163` refer to the replay-format version, not the wire protocol (search `PROTOCOL_VERSION` in `crates/crpg-cli/src`: not found).

## 9. Callers

Crates outside `crpg-net` that match a protocol enum exhaustively or name a version constant:

- **`crpg-server`**
  - `src/host/resolve.rs:156–165` `body_v3`: exhaustive match on `protocol_v4::IntentBody` (7 arms, no wildcard).
  - `src/host/resolve.rs:68–99` `resolve_v3`: match on `IntentBodyV4` covering all 7 arms (guards included); `:26–41` `resolve_action` has `_ => return None`.
  - `src/host/receipts.rs:104–136` `trusted_code`: exhaustive match on `protocol_v3::RejectionCode` (all 30 variants); `:139–143` exhaustive on `ReceiptStatus` v3.
  - `src/host/frames.rs:24–34` `map_codec`: exhaustive `CodecError`; `:52–80` `encode_frame`: exhaustive `ProtocolSelection`.
  - `src/host/admission.rs:158–200` `decode`: names v4, v3, and host-wide `ProtocolSelection::{V1,V2}` (`:185–186`); `:193–197` matches v1 `IntentBody`; `:227–231` matches `IntentBodyV4` with `_` fallback; `:241–246` exhaustive `ProtocolSelection`.
  - `src/host/lane1.rs:405` matches `MoveBody` (2 arms, exhaustive); `:94` uses `movement_v4::decode_intent`.
  - `src/host/ops.rs:222` matches `HostOp` (host-local, not a protocol enum), so not a protocol-enum caller.
  - `src/host.rs:120–147` names versions 1 and 2 (`ProtocolSelection`); `:879–891` host `Intent` enum; `:1189–1191` `protocol()` accessor.
  - `src/host/bindings.rs:161`, `:205`, `:298–309`: `bind_v3_peer`, `bind_v4_peer`, `session_wire` returning `1|2|3|4`.
  - `src/quic.rs:1453–1461`: names wire version 4 (`MOVEMENT_WIRE_VERSION`) and `host.protocol()` (1 or 2); `:1523` binds v4 peer.
  - `src/checkpoint.rs:50`, `:204`: `ProtocolSelection::from_u8` (1 or 2 only) on checkpoint protocol field.
  - `src/host/tests/g23_intent_vocabulary.rs:33–39`: `match intent` with no wildcard over the 5 host `Intent` variants (AT20 host half); `g24_intent_vocabulary_contract.rs` companion.
  - `src/host/tests/g05_v3_outbox.rs:615–616`, `g11_move_gaps.rs:103`, `g13_plan_v4_survivors.rs:195`, `g21_operation_entry.rs:414`, `g22_operation_entry_contract.rs:552` name `codec_v4`/`codec_v3` and version 4.
- **`crpg-net-quic`**
  - `src/handshake.rs:25` `MOVEMENT_WIRE_VERSION = 4`; `:31` const assert against `protocol_v4::PROTOCOL_VERSION`; `:262–263` `Hello.wire_version` doc names 1 and 2; `:374–381` `wire_version_ok` names `protocol::PROTOCOL_VERSION` (1), `protocol_v2::PROTOCOL_VERSION` (2), or `MOVEMENT_WIRE_VERSION` (4); `:199–202` const asserts against limits.
  - `tests/quic.rs:49` helper `hello_frame(wire_version, ..)`; `tests/movement.rs` and `tests/support/movement_rig.rs` use version 4; `tests/hostile_welcome.rs:537` `movement_welcome_needs_version_4`.
- **`crpg-godot`**
  - `src/core/client.rs:480–538` matches `protocol_v2::DeltaOp` with wildcard; `:524–527` matches `ReceiptStatus` (2 arms); `:706–729` matches v1 `IntentBody` exhaustively (2 arms).
  - `src/core/client_v4.rs:255–267` matches v1 `IntentBody` exhaustively (2 arms) and converts to `IntentBodyV4`; `:15` imports `MOVEMENT_VERSION`; `:424+` matches v4 `DeltaOp` with wildcard.
  - `src/core/authority.rs:39` matches `IntentBody::DeclareAction`; `src/core/authority/v4.rs:14` uses `codec_v2::encode_intent`; `:251–316` reads options in process.
  - `src/core/client.rs:12` imports `crpg_net::codec_v2`; `src/core/client_v4.rs:14` imports `crpg_net::codec_v4`.
- **`crpg-testkit`**
  - `tests/support/headless.rs:41` imports `protocol_v4::PROTOCOL_VERSION as V4`; `:10–46` imports `codec_v4`, `movement_v4`, `protocol_v3`, `protocol_v4`, `transfer_v3`.
  - `tests/desync.rs`, `tests/headless_harness.rs`, `tests/host_malicious.rs`, `tests/host_movement.rs` use the v4 headless harness.
- **`crpg-cli`**: no `PROTOCOL_VERSION` or protocol module reference in `crates/crpg-cli/src` (search returned none); its `UnsupportedVersion` at `src/main.rs:3163` is `ReplayError`, not wire.
- **`crpg-net-quic`** also pins `protocol_transfer::MAX_DOWN_FRAME_BYTES == protocol::MAX_DELTA_FRAME_BYTES` etc. (`handshake.rs:199–202`).

## 10. Risks

- No negotiation or downgrade exists; a v5 codec must reject every other first byte with `UnsupportedVersion`, as v1–v4 do (`crates/crpg-net/src/protocol_v4.rs:4–7`, `crates/crpg-net/src/codec_v4.rs:4–8`).
- v4 wraps every v3 delta op rather than re-declaring it and re-declares intent bodies 0..=5 byte-for-byte; v5 must follow the same discipline or state otherwise (`crates/crpg-net/src/protocol_v4.rs:9–14`, `crates/crpg-net/AGENTS.md:193–206`).
- `RejectionCode` in v4 is v3's re-export with no new code, and the trap forbids a new code without a new version; v5's step-naming refusal set is a new enum, not the re-export (`crates/crpg-net/src/protocol_v4.rs:13–14`, `:24`; `crates/crpg-net/AGENTS.md:204–206`).
- The ADR's "65,536-byte call bound" is `MAX_ACTION_CALL_BYTES = 65_536` in `crpg-data`, while the sim's journaled call bound is `MAX_OPERATION_CALL_BYTES = 4_096`, enforced by `OperationRegistry::admit` (`crates/crpg-data/src/action_signatures.rs:41`; `crates/crpg-sim/src/history.rs:74`; `crates/crpg-sim/src/operation/registry.rs:214–216`) — the v5 wire bound must satisfy the smaller one or a different constant must be chosen by the contract.
- `OperationRefusal::step` only reports steps 1, 2, 4, 5, 6, 7; step 3 (authority) has no sim variant, so a wire refusal set naming the A1.3 step needs a host-side encoding for step 3 (`crates/crpg-sim/src/operation/mod.rs:148–159`).
- The host's `ProtocolSelection` is only `V1`/`V2`; v3 and v4 are per-session states with separate `bind_v3_peer`/`bind_v4_peer`, and `session_wire` returns 1..4 — v5 needs a new bind path and arm (`crates/crpg-server/src/host.rs:120–147`; `crates/crpg-server/src/host/bindings.rs:161`, `:205`, `:298–309`).
- The QUIC hello accepts only wire versions 1 or 2 on `/1` and `/2`, or 4 on `/3`; there is no QUIC path for version 3 and none for 5 (`crates/crpg-net-quic/src/handshake.rs:25`, `:374–381`; `crates/crpg-server/src/quic.rs:1453–1461`).
- The server's `LegalIntent.body` is v1 `IntentBody` (`DeclareAction`/`EndTurn`), so today's offers cannot express an operation, a control, or a non-v1 target; the Godot side consumes the same two variants (`crates/crpg-server/src/host.rs:295–300`; `crates/crpg-godot/src/core/client.rs:387–392`; `crates/crpg-godot/src/core/client_v4.rs:261–267`).
- No options/offers message exists on any wire today; the embedded client reads options in process (`crates/crpg-godot/src/core/authority.rs:600–606`; `crates/crpg-godot/src/core/authority/v4.rs:251–316`), which F0m-3 must replace.
- The host decodes only v1–v4 intents and its canonical re-encode falls back to raw bytes for an unmapped body; a v5 decode path must be added before any operation intent can be canonicalised for the retry cache (`crates/crpg-server/src/host/admission.rs:157–253`).
- `crpg-net` hostile suites pin a fixed `Wire` list (`V1..V4`, `[Wire; 4]`; 8 wires in `malicious_client`), and the crate contract requires a new `Wire` row for a new server-facing decoder (`crates/crpg-net/tests/hostile_delta.rs:28–36`; `crates/crpg-net/tests/hostile_delta_ops.rs:36–44`; `crates/crpg-net/tests/malicious_client.rs:46–58`; `crates/crpg-net/AGENTS.md:258–266`).
- `protocol.rs:21–22` says "Only version 1 exists" and `lib.rs:3` says "Lane-0 combat protocol v1", stale against the four versions present (`crates/crpg-net/src/protocol.rs:19–25`; `crates/crpg-net/src/lib.rs:3`; `crates/crpg-net/src/protocol_v4.rs:27`).
- `FactView` and `PositionView` are deliberately not `Serialize` and have no restore constructor; a v5 declared-fact filter that reused them must keep that (`crates/crpg-net/src/facts_v3.rs:157–159`; `crates/crpg-net/src/positions_v4.rs:52–56`).
- `Presentation` is three unbounded `BTreeMap`s built once from locale/factions/abilities, while A1.10 requires each table as a typed, bounded struct, not a map (`crates/crpg-game/src/presentation.rs:13–17`; `docs/adr/0039-crpg-range-and-scope.md:754–755`).
- `EntityFactGrant` has four flags (pools/effects/stats/tags); order is disclosed to the controlling peer by `control` membership, not a grant (`crates/crpg-server/src/host.rs:245–256`; `crates/crpg-server/src/host_v3.rs:428`).
- `Host::legal_intents` returns an empty list unless the session controls the active head and holds `present && action_actor`; an offer list built from it silently omits anything else (`crates/crpg-server/src/host/read.rs:33–45`).
- `GameDefinition` and `OperationTable` expose signatures and presentation getters only; no state or v5 wire type exists in `crpg-game`, and `crpg-game` has no `crpg-net` edge (`crates/crpg-game/src/definition.rs:129–221`; `crates/crpg-game/src/operations.rs:103–121`; `docs/adr/0039-crpg-range-and-scope.md:1010–1011`).
- `crates/crpg-net` has no fuzz target and no `fuzz/` directory (`find . -path ./target -prune -o -iname "*fuzz*" -print` returned nothing).
- `MAX_LEGAL_ACTIONS` is 4,096 (`crates/crpg-sim/src/combat/definition.rs:25`), while every wire page is capped at `MAX_DELTA_OPS = 256` (`crates/crpg-net/src/protocol.rs:70`), so an offer page cannot carry all legal intents in one delta frame without chunking.

## Agent log

- 2026-12-25 (UTC) · deepseek-v4.1-flash + T203-facts · Wrote the F0g fact pack from ADR-0039, the task files and the code at `023e1863` so the v5 contract is written from current, cited facts.

