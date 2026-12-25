# T203 — Protocol v5: operation intent and result, refusal steps, offers, declared facts, presentation tables, odds preview (`crpg-net`; ADR-0039 row F0g)

Status: **draft B, blind** (T203-draft-b). Written for adjudication against a
second independent draft; every claim about current code cites `file:line` at
the fact-pack base `023e1863` (re-checked at this run's base where relied on).
This is a draft contract, not an approved one.

Kind C and S-set (new wire vocabulary, version byte and message set), and
H-filter: the seat-visible projection of offers, declared facts, presentation
tables and preview answers is enforced in `crpg-net` and re-enforced by the
host (ADR-0039 `:764`). One crate: `crpg-net`. Nothing outside it is a part;
every other crate's duty is in "Manager edits".

Sources: the fact pack `docs/reviews/F0g-protocol-v5-facts.md` (base
`023e1863`); ADR-0039 A1.10 (`docs/adr/0039-crpg-range-and-scope.md:740–781`),
A1.1–A1.9 (`:573–738`), A3.1 (`:937–964`) and the F0g row (`:1819`);
`crates/crpg-net/AGENTS.md`; `src/protocol_v4.rs`, `src/codec_v4.rs` and the
v4 suites. This run's base is `c80c7482`; `git diff --stat 023e1863..c80c7482
-- crates docs/adr` is empty, so every `file:line` below is true at both.

Notation. Paths without a crate prefix are under `crates/crpg-net/`. `u(n)` is
`Ulid::from_u128(n)`. "the six errors" is `codec::CodecError`
(`src/codec.rs:56`): `Malformed`, `UnknownMessage`, `LimitExceeded`,
`FrameTooLarge`, `WrongDirection`, `UnsupportedVersion`. New types are named
as they appear in Interface (`UpFrame`, `Call`, `WireValue`, `RefusalCode`,
`OperationStatus`, `TableChunk`, `OfferRow`, `DeclaredFactRow`,
`PresentationTables`, `ActionPreviewWire`). "v4 bytes" means bytes a
`codec_v4` round trip proves equal, by differential against that codec in the
new suites.

## Task

Add protocol v5 to `crpg-net`, once, as `src/protocol_v5.rs` (vocabulary,
bounds) and `src/codec_v5.rs` (bounded `postcard` codec), plus the per-seat
projection (`src/facts_v5.rs`) and the client apply path (`src/replica_v5.rs`,
`src/pool_v5.rs`). v5 is lane-0 first byte 5 and carries, per A1.10: one
`Operation` intent with a bounded generic call; an operation result and a
fixed refusal set naming the A1.3 step with the handler's namespaced reason id
as data; the offered operations per seat; the declared facts of replication-
flagged variables; the presentation tables as typed bounded structs; and the
odds preview request and answer. v1–v4, `0x81`/`0x82`/`0x91` and `0xA1` stay
frozen. A new verb is an operation id and a signature (A1.10 `:766–768`); v5
adds no per-verb tag, and v6 (item state, F5) is not designed here.

## Parts

| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| T203a | `crpg-net` | `protocol_v5.rs`, `codec_v5.rs`; `codec_v4.rs` two visibility tokens; `lib.rs`; AT20's v5 half; `Wire` rows in the three hostile suites | the call, result, refusal and preview wire; every v4 delta byte wrapped identically (W4-style differential); decoder hostility | yes: `tests/v5_wire_contract.rs` |
| T203b | `crpg-net` | `facts_v5.rs` (offers, declared facts, presentation tables, preview disclosure) + the new v5 delta ops and their codecs, extending T203a's files | the H-filter: hidden facts move no byte; withhold, never truncate | yes: `tests/v5_seat_view_contract.rs` |
| T203c | `crpg-net` | `pool_v5.rs` (transliteration of `pool_v4.rs`), `replica_v5.rs` (wraps `ReplicaWorldV4`), the notice handling for results and answers | the client apply path: at-most-once, notices stored nowhere | yes: `tests/v5_replica_contract.rs` |

Three parts, three implementer runs, each ending at `crpg-net`'s Definition of
done with the whole workspace green (AGENTS.md "Definition of done for any
change"). T203b and T203c extend or wrap T203a's files only where named; no
part touches another crate. Sizes, by the v4 precedent
(`tasks/T026p.md:99–125`): T203a about 1,300 new `src` lines and 2,700 test
lines (protocol_v5 ≈ 600, codec_v5 ≈ 700, v5_wire ≈ 1,500, v5_wire_contract
≈ 1,200); T203b about 600 and 1,500; T203c about 1,000 and 1,200 (pool_v5 is
mostly a transliteration).

## Readings

Decisions this draft makes; each is approved with it.

1. **What F0g owns.** Row F0g (`:1819`): the v5 wire and its filters — the
   operation intent and result, the step-naming refusal set, the wire bound
   for a call, offered operations, declared facts, presentation tables and
   the odds preview, disclosure-bounded, plus AT20's v5 half. Not owned: v5
   sessions and their admission (F0h), the bridge and its GDScript accessors
   (F0o), the embedded client's offer reads (F0m-3), item state (v6, F5),
   `var.set`/`var.is` semantics (F4), the `replicated` flag (F0p already
   landed: `crpg-data/src/types.rs:256–266`).
2. **v5 follows v4's shape (the fact pack §4).** One new version module pair
   per family, explicit tags matched as raw `u8`, decode order as contract,
   bounds checked as fields are read, goldens none (T026p1: "Every v4
   expectation is a literal byte or value oracle, or a differential against
   the v3 code"; v5 says the same against v4). The v4 delta vocabulary is
   **wrapped** (`DeltaOp::V4(protocol_v4::DeltaOp)`, tags 0..=22 byte-identical,
   decoded only by `codec_v4::take_op`, exactly as v4 wraps v3
   (`src/protocol_v4.rs:9–14`, `src/codec_v4.rs:352`); `codec_v4.rs` gains
   exactly the two `pub(crate)` tokens `extend_op` and `take_op` (both private
   today, `src/codec_v4.rs:278`, `:347`) that T026p1 put on `codec_v3.rs`
   (`tasks/T026p.md:146–148`). The v5 **intent** vocabulary is re-declared,
   not wrapped (v4's rule, `crates/crpg-net/AGENTS.md` T026p1 entry), and the
   four surviving control bodies keep their v3/v4 tags and bytes: `Pause` 3,
   `Unpause` 4, `RequestMode` 5, `DeclareMove` 6 (`src/protocol_v4.rs:95–122`).
   `DeclareAction` (0), `EndTurn` (1) and `Stop` (2) are retired into
   operations; their tags are never reused and decode `UnknownMessage` in v5.
   `Operation` is tag 7, the first v5 intent tag. The alternative (compact
   tags 0..=4) is Open question 6.
3. **The v5 intent body is exactly A1.9's controls and one operation variant**
   (AT20, `:737–738`). `V5IntentBody` has five variants: `Operation`,
   `Pause`, `Unpause`, `RequestMode { mode }`, `DeclareMove { destination }`.
   A match with no wildcard over it and over the host `Intent`
   (`crpg-server/src/host.rs:879–891`, five variants today) is the AT20 test's
   v5 half; the host half is F0e's `g23_intent_vocabulary.rs`. Nothing else
   may become an intent body: admission, resume and acknowledgement stay
   outside operations (`:732–738`), and so does the preview request (Reading
   7). A new verb is an `Operation` id, never a variant (A0 (b), `:564–569`).
4. **One up-frame shape with a message kind.** `UpFrame` is the v4 intent
   header (`epoch, lane, seq, observed_tick, actor`; `src/protocol_v4.rs:78–91`)
   plus a `kind` byte: `UP_KIND_INTENT = 0` then a `V5IntentBody` tag, or
   `UP_KIND_PREVIEW = 1` then a `PreviewRequest`. The kind byte is *outside*
   the body enum, so AT20's match stays at five arms. Preview requests consume
   a `seq` like any command and pair with their answer by `(epoch, seq)`; the
   alternative lanes/subprotocol designs are Open question 7.
5. **The call bound is 4,096 bytes, not 65,536.** The brief's pair is
   `MAX_ACTION_CALL_BYTES = 65_536` (`crpg-data/src/action_signatures.rs:41`,
   the signature store's structural bound on a canonical call) and
   `MAX_OPERATION_CALL_BYTES = 4_096` (`crpg-sim/src/history.rs:74`, checked by
   `OperationRegistry::admit` at `crpg-sim/src/operation/registry.rs:212`,
   which refuses `CallTooLarge` at step 2, `crpg-sim/src/operation/mod.rs:129`).
   Nothing that ever applies carries a call over 4,096 canonical bytes, so the
   wire bound is **`MAX_OP_CALL_BYTES = 4_096`** on the encoded `Call` body:
   the wire never admits a frame the sim must refuse at step 2 for size, the
   client-to-server worst case stays under one frozen v1 delta frame
   (`MAX_DELTA_FRAME_BYTES = 65_536`, `src/protocol.rs:64`), and 4,096 is
   already the frozen bound for a wire bytes field (`MAX_WIRE_BYTES_FIELD`,
   `src/protocol.rs:83`). Wire bytes are more compact than the canonical call
   text, so a wire-legal call can still canonicalize over 4,096 and be refused
   step 2 `CallTooLarge`; that is the registry's authority (T182a trap "An
   operation event is bounded twice") and is not a decode error. The frame cap
   must hold one maximal call plus the maximal header (≤ 50 bytes: 1 + 16 + 1
   + 10 + 10 + 10 + 1 + 1 varint-max), so v5 adds
   `MAX_INTENT_FRAME_BYTES_V5 = 8_192` beside the frozen
   `MAX_INTENT_FRAME_BYTES = 4_096` (`src/protocol.rs:58`), which stays the
   v1–v4 cap — the T140d pattern of a per-version cap (`MAX_FRAME_OP_BYTES_V3`,
   `src/protocol_v3.rs:96–120`) without raising a frozen pin. Open question 11
   records the alternative (a 4,096 frame with a 4,048 call).
6. **One terminal answer per up frame.** A kind-0 `Operation` frame is
   answered with one `OperationResult` delta op (tag 26) keyed by `(epoch,
   seq)`; every other kind-0 body and every frame-level reject keeps today's
   `Receipt` (the wrapped v3 op, `src/protocol.rs:378–435` codes); a kind-1
   frame is answered with one `PreviewAnswer` (tag 27). An operation is
   applied at most once per `(epoch, seq)`: a duplicate (same epoch, same seq,
   identical canonical re-encoding) returns the retained answer and applies
   nothing twice; the same seq with different canonical bytes is `SeqConflict`
   (frozen `RejectionCode` 11), because the host replay cache compares
   canonical re-encodings (T042/W-12, `crates/crpg-net/AGENTS.md`). v1–v4
   sessions keep their codes and precedence untouched (A1.5 `:664–667`).
7. **The refusal is a new enum, and it reveals only the step.** v4 re-exports
   v3's `RejectionCode` ("no new rejection code without a new version",
   `crates/crpg-net/AGENTS.md` T026p1 entry); v5 *is* a new version, so it gets
   `RefusalCode`, eleven codes whose `step()` names the A1.3 step
   (`docs/adr/0039...:616–627`): 1 id, 2 arguments, 3 authority, 4
   precondition, 5 run/budget, 6 declared change, 7 commit. `OperationRefusal`
   (`crpg-sim/src/operation/mod.rs:122–159`) covers steps 1, 2, 4, 5, 6, 7;
   step 3 has no sim variant and is F0h's encoding of "the peer does not
   control the actor", named **`NotAuthority`**, step `Authority = 3` (the
   fact pack risk `:676`). The only data is the handler's namespaced reason id
   (`HandlerRefusal::Rule(&'static str)`, `mod.rs:93`), ≤ 64 bytes like an
   operation id; a refusal carries no `Store`, `HistoryError`, `CombatError`
   or handler text (Open question 5).
8. **Offers, declared facts and presentation tables are chunked replacement
   state, not events.** Each of the three down ops carries
   `TableChunk { revision: u64, part: u32, parts: u32 }` plus its typed rows:
   a strictly greater `revision` replaces the seat's partial set, and only a
   complete revision (`part == parts - 1`) publishes to the user. An empty
   revision is a real "no options" (a disclosed empty list is distinct from
   withheld, `src/protocol_v3.rs:383–399`). Rows are typed bounded structs,
   never maps (A1.10 `:754–755`). Over-limit families are **withheld, not
   truncated** (`src/facts_v3.rs:345–371` discipline), except where Open
   question 3 lets the architect pick deterministic truncation for offers.
9. **Withheld is absence, never a zero.** A row the seat may not see is
   omitted; `value: None` on an emitted `DeclaredFactRow` means "disclosed,
   currently unset" (the `Some(None)` rule, `crates/crpg-net/AGENTS.md` T140c
   entry). `facts_v5` mints no id, is not `Serialize`, has no restore
   constructor, and reads the current grant on every call so revocation is
   immediate (`positions_v4.rs` discipline, T026p3 entry).
10. **The preview is read-only and unjournaled.** The request names a `Call`
    (operation id, optional target, args), the answer carries the sim's
    `ActionPreview` (`crpg-sim/src/preview/mod.rs:77–101`) in a wire mirror.
    The crate knows no sim type: the host maps `preview_action`
    (`preview/mod.rs:305`) onto the wire shapes. "Sent only when the ruleset
    enables preview" (`:758`) is read as "the odds payload is sent only when
    enabled", and a disabled ruleset answers `Refused(Disabled)` so a client
    is never left waiting (Open question 4).
11. **Disclosure is enforced twice, in the crate and in F0h.** The crate's
    `SeatView` drops every row whose `NetId` is outside the seat's granted set
    before it encodes; the host builds only rows its own filters pass (the
    `facts_v3`/`interest` split, fact pack §5). Neither side alone is
    sufficient: the crate cannot know the grants, the host must not emit a
    byte the crate would drop. The table in Interface §Disclosure lists every
    new field, its filter and the test that fails on a leak.
12. **A hidden target is indistinguishable from a missing one.** AT27
    (`:1968`) covers the offer side. The probe side — a submitted operation
    naming a guessed `NetId` that is hidden but present — must be refused with
    exactly the bytes of a nonexistent target (`Target`, step 2), or the
    refusal channel leaks existence. The crate cannot enforce this (it has no
    disclosure set at decode time); it is F0h's duty with a named test.
    Open question 2 marks the trade-off user-only.

## crpg-net — protocol v5 (F0g)

### Interface

New files `src/protocol_v5.rs`, `src/codec_v5.rs` (T203a), `src/facts_v5.rs`
(T203b), `src/pool_v5.rs`, `src/replica_v5.rs` (T203c). `lib.rs` gains one
`pub mod` line per file plus one doc sentence (the T026p shape,
`tasks/T026p.md:99–104`). `src/codec_v4.rs` changes by exactly two tokens:
`fn extend_op` (`:278`) and `fn take_op` (`:347`) become `pub(crate) fn`.
Nothing else in `src/` moves. Public constants are `pub const` in
`protocol_v5`, asserted equal to their `crpg-data`/`crpg-sim` counterparts by
tests that do not import them (the W11 pattern, `src/protocol_v4.rs:36–41`).

**Version and lanes.**

```rust
pub const PROTOCOL_VERSION: u8 = 5;   // first byte 5
```

v5 is lane-0 only (`LANE_COMBAT = 0`, `src/protocol.rs:34`). Lane 1 stays
`movement_v4` (first byte `0xA1`), lanes 2 and 3 stay `0x81`/`0x82`/`0x91`
(`src/movement_v4.rs:32`, `src/protocol_transfer.rs:19`,
`src/protocol_resume.rs:18`). There is no negotiation, autodetection or
downgrade (fact pack §3): `codec_v5` accepts first byte 5 only and returns
`UnsupportedVersion` for 1, 2, 3, 4, `0x81`, `0x82`, `0x91`, `0xA1`; every
existing codec already refuses byte 5 (`src/codec_v4.rs:228–231`).

**Up frames (client → server).** Layout is the v4 intent layout
(`src/codec_v4.rs:10–11`) plus the kind byte after `actor`:

```
version=5 | epoch[16] | lane=0 | seq | observed_tick | actor | kind | payload
kind 0 (UP_KIND_INTENT):  body_tag u8, then the body
kind 1 (UP_KIND_PREVIEW): request: Call
```

`seq` is `SEQ_FIRST..=SEQ_LAST` (`src/protocol.rs:41`, `:48`), `actor` is a
nonzero `NetId` (`src/protocol.rs:219–233`). Decode order is contract
(`src/codec_v4.rs:21–23` order, extended): frame cap
(`MAX_INTENT_FRAME_BYTES_V5`), empty input, version, epoch, lane (`WrongDirection`
if not 0), `seq` range (`Malformed`), `observed_tick`, nonzero `actor`
(`Malformed`), kind, then payload fields each checked when read, then
trailing-byte reject. Encode checks lane, `seq`, writes the layout, then the
frame cap; it never returns partial bytes.

```rust
pub struct UpFrame {
    pub epoch: [u8; 16],
    pub lane: u8,          // must be LANE_COMBAT
    pub seq: u64,
    pub observed_tick: u64,
    pub actor: NetId,
    pub message: UpMessage,
}
pub enum UpMessage {
    Intent(V5IntentBody),  // kind 0
    Preview(PreviewRequest), // kind 1
}
```

**The v5 intent body (AT20's subject).** Exactly five variants; a `match`
with no wildcard over it is `tests/v5_wire_contract.rs`'s `at20` row.

```rust
pub enum V5IntentBody {
    Operation { call: Call },        // tag 7
    Pause,                           // tag 3, bytes equal v4's (v3's tag 3)
    Unpause,                         // tag 4, bytes equal v4's
    RequestMode { mode: EncounterMode }, // tag 5 + mode byte 0|1, v4's bytes
    DeclareMove { destination: Point },  // tag 6 + point, v4's bytes
}
```

Tags 3..=6 are re-declared, not wrapped, and encode to exactly the v4 body
bytes (`src/codec_v4.rs:200–211`); the differential test W3 asserts byte
equality against `codec_v4::encode_intent` for these four bodies. Tags 0, 1,
2 (`DeclareAction`, `EndTurn`, `Stop`; `src/protocol_v3.rs:43–53`) are retired
and decode `UnknownMessage` in v5; they are never reused. `Point` is v4's
(`src/protocol_v4.rs:45–63`, U3 bound `COORD_LIMIT_RAW`), re-exported from
`protocol_v4`, not re-declared. `EncounterMode` is `protocol_v3`'s
(`src/protocol_v3.rs:128–151`).

**The generic call.** One encoding, used by the `Operation` body, the preview
request and offer rows.

```rust
pub struct Call {
    pub id: String,                 // wire 1..=MAX_WIRE_STRING_BYTES (256)
    pub target: Option<NetId>,
    pub args: Vec<(String, WireValue)>, // 0..=MAX_OPERATION_ARGS, names strictly ascending
}
```

Wire layout of `Call`: `id` (length-prefixed string), `target` flag byte then
the `NetId` varint when set, `args` count varint, then per arg `name` (string)
and one `WireValue`. Enforced, in this order: id length ≤
`MAX_WIRE_STRING_BYTES` (`LimitExceeded`); `NetId` nonzero (`Malformed`);
`args` count ≤ `MAX_OPERATION_ARGS` (`LimitExceeded`, before any arg is
read); each name 1..=`MAX_ARG_NAME_BYTES` (`LimitExceeded`/`Malformed`) and
strictly ascending (`Malformed` on equal or descending — this makes the
encoding of one `Operation` canonical, which the retry cache needs); each
value by its own rows; then the encoded `Call` itself (id through the last
arg) ≤ `MAX_OP_CALL_BYTES` (`LimitExceeded`; an `Operation` body is its tag
plus this call). The A1.1 id grammar
(`<namespace>.<name>`, 1–32 byte parts, ≤ 64 bytes in all; `:575–577`) is
**not** a codec check: an id of 65 bytes or with a space decodes and is
refused at step 1 `BadOperationId` (AT18, `:588–589`), up to the codec's 256
byte allocation bound.

**Typed values.** A closed mirror of `crpg_data::DataValue`
(`crpg-data/src/types.rs:163–186`) with its own tags; no `crpg-data` type is
serialized (the "no sim-enum serialization" trap is read as "no engine-enum
serde": the wire vocabulary is `crpg-net`'s own, and F0h maps it).

```rust
pub enum WireValue {
    Bool(bool),                     // tag 0
    Integer(i64),                   // tag 1, zigzag
    Unsigned(u64),                  // tag 2
    Fixed(i32),                     // tag 3, zigzag raw Fx16_16
    Text(String),                   // tag 4, <= MAX_VALUE_STRING_BYTES
    ObjectRef(Ulid),                // tag 5, canonical ULID text
    List(Vec<WireValue>),           // tag 6, <= MAX_VALUE_ITEMS
    Map(Vec<(String, WireValue)>),  // tag 7, keys strictly ascending, <= MAX_VALUE_ITEMS
}
```

Depth ≤ `MAX_VALUE_DEPTH` (checked before recursing) and nodes ≤
`MAX_VALUE_NODES` (before push), each value checked as it is read. The bounds
equal `crpg-data`'s (`MAX_ACTION_VALUE_DEPTH`, `_NODES`, `_STRING_BYTES`,
`crpg-data/src/action_signatures.rs:45–49`) so the wire is never stricter than
`ActionSignatureStore::validate_call`; the call and frame caps bind the
totals.

**Results and refusals (server → client, as delta ops).**

```rust
pub struct OperationResult { pub epoch: [u8; 16], pub seq: u64, pub tick: u64,
                             pub status: OperationStatus }
pub enum OperationStatus {
    Applied,                                   // tag 0
    Refused { code: RefusalCode, reason: Option<String> }, // tag 1, reason <= 64 bytes
}
```

`RefusalCode` is a fixed `u8` set, decoded by raw tag (the T018a trap: never a
derived serde tag):

| tag | code | `step()` | source |
|---|---|---|---|
| 1 | `BadOperationId` | 1 | `OperationRefusal::BadOperationId` |
| 2 | `UnknownOperation` | 1 | `OperationRefusal::UnknownOperation` |
| 3 | `Arguments` | 2 | `Arguments(_)` (signature mismatch) |
| 4 | `CallTooLarge` | 2 | `CallTooLarge` (`history.rs:74` bound) |
| 5 | `Target` | 2 | `Target` (target rule) |
| 6 | `NotAuthority` | 3 | F0h only: peer does not control the actor |
| 7 | `Precondition` | 4 | `Precondition(HandlerRefusal)` |
| 8 | `Budget` | 5 | `Budget` (unit budget, A1.3 `:639–646`) |
| 9 | `HandlerRun` | 5 | `Run(HandlerRefusal)` |
| 10 | `NotAllowedChange` | 6 | `NotAllowedChange { .. }`, store name not sent |
| 11 | `Commit` | 7 | `Commit(_)`, `HistoryError` name not sent |

`pub const fn step(self) -> u8` is total over the eleven codes and matches
`OperationRefusal::step`'s mapping (`crpg-sim/src/operation/mod.rs:150–159`)
except for code 6, which the sim cannot produce. `reason` is present only for
`HandlerRefusal::Rule(&'static str)` (`mod.rs:93`), is an A1.1-grammar
namespaced id ≤ `MAX_REASON_ID_BYTES`, and is `None` for `Combat`, `Budget`
and every non-handler code. A refusal byte string therefore reveals: the
frame identity, the step, the code and at most one namespaced id — never
world state, entity names, hidden entities, `Store`/`HistoryError`/
`CombatError` text, or handler messages.

**Offers, declared facts, presentation tables.** Three delta ops sharing one
envelope:

```rust
pub struct TableChunk { pub revision: u64, pub part: u32, pub parts: u32 }
// tag 23
pub struct Offers       { pub chunk: TableChunk, pub rows: Vec<OfferRow> }
pub struct OfferRow     { pub actor: NetId, pub call: Call }
// tag 24
pub struct DeclaredFacts{ pub chunk: TableChunk, pub rows: Vec<DeclaredFactRow> }
pub struct DeclaredFactRow { pub scope: DeclaredScope, pub key: String,
                             pub value: Option<WireValue> } // None = disclosed, unset
pub enum DeclaredScope { Campaign /* 0 */, Area /* 1 */ }
// tag 25
pub struct Presentation { pub chunk: TableChunk, pub names: Vec<NameRow>,
                          pub sides: Vec<SideRow>, pub abilities: Vec<AbilityRow> }
pub struct NameRow    { pub entity: NetId, pub text: String }
pub struct SideRow    { pub entity: NetId, pub text: String }
pub struct AbilityRow { pub entity: NetId, pub ability: Ulid, pub text: String }
```

Each row list is ≤ `MAX_TABLE_ROWS_PER_OP`; each table ≤ `MAX_TABLE_OPS` ops
per revision (`part < parts`, `parts >= 1`, `part`/`parts` ≤ the bound).
`Presentation`'s three lists are typed bounded structs "not a map"
(`:754–755`), one row per disclosed entity/side/ability, mirroring
`crpg_game::Presentation` (`crpg-game/src/presentation.rs:82–95`) whose
unbounded maps never reach the wire. `key` is a declared variable name
(`VarDecl.name`, `crpg-data/src/types.rs:247–260`); `scope` selects campaign
or area state (A2.7 `:923–926`); only declarations flagged `replicated`
(`is_replicated`, `types.rs:263–266`) and granted to the seat appear.

**Odds preview.** `PreviewRequest { call: Call }` is the kind-1 payload; the
answer is delta tag 27:

```rust
pub struct PreviewAnswer { pub epoch: [u8; 16], pub seq: u64, pub tick: u64,
                           pub result: Result<ActionPreviewWire, PreviewRefusal> }
pub struct ActionPreviewWire { pub attack_space: CountWire,
                               pub outcomes: Vec<OutcomeOddsWire> }
pub struct OutcomeOddsWire { pub outcome: OutcomeWire, pub count: CountWire,
                             pub natural: CountWire, pub damage_space: CountWire,
                             pub damage: Vec<(u32, CountWire)> }
pub struct CountWire { pub limbs: Vec<u64> }   // LE base-2^64, no trailing zero
pub enum OutcomeWire { CriticalSuccess /*0*/, Success /*1*/, Failure /*2*/,
                       CriticalFailure /*3*/, Custom(u8) /*4*/ }
pub struct PreviewRefusal { pub code: PreviewRefusalCode,
                            pub part: Option<PreviewPartWire>,
                            pub cost: Option<u64>, pub limit: Option<u64> }
pub enum PreviewRefusalCode { NotPreviewable /*1*/, Disabled /*2*/, Refused /*3*/,
                              TooLarge /*4*/, CountTooLarge /*5*/ }
pub enum PreviewPartWire { Actor /*0*/, Opposing /*1*/, Attack /*2*/, Damage /*3*/ }
```

`OutcomeWire` mirrors `crpg_rules::Outcome` (`crpg-rules/src/resolution.rs:37–48`);
on the wire the `Result` is one tag byte: 0 = `ActionPreviewWire`,
1 = `PreviewRefusal`.
`CountWire` mirrors `PreviewCount`'s limb form (`crpg-sim/src/preview/count.rs:15–18`);
the structs mirror `ActionPreview`/`OutcomeOdds`/`PreviewError`/`PreviewPart`
(`crpg-sim/src/preview/mod.rs:77–133`). The crate holds no sim type; the host
maps. The `PreviewPart::Damage { outcome }` field is dropped to
`PreviewPartWire::Damage` (the requesting call already names the row).
The pair is `(epoch, seq)` of the request frame.

**Delta frames (server → client).** The v4 delta layout
(`src/codec_v4.rs:12–13`) with the op vocabulary:

```
version=5 | lane=0 | server_tick | event_seq | op_count | ops
tags 0..=22: exactly v4's bytes, DeltaOp::V4(protocol_v4::DeltaOp)
             (0..=20 v3's via codec_v3, 21 Moved, 22 Position)
tag 23 Offers | 24 DeclaredFacts | 25 Presentation | 26 OperationResult
tag 27 PreviewAnswer | 28..=255 UnknownMessage
```

```rust
pub enum DeltaOp {
    V4(protocol_v4::DeltaOp),   // tags 0..=22
    Offers(Offers),             // 23
    DeclaredFacts(DeclaredFacts), // 24
    Presentation(Presentation), // 25
    OperationResult(OperationResult), // 26
    PreviewAnswer(PreviewAnswer),      // 27
}
```

`DeltaFrame` is v4's shape (`src/protocol_v4.rs:142–151`). Decode order:
frame cap (`MAX_DELTA_FRAME_BYTES`, frozen `src/protocol.rs:64`), empty,
version, lane, `server_tick`, `event_seq`, op count ≤ `MAX_DELTA_OPS` before
any op (grows by push, `src/codec_v4.rs:447`), each tag then its fields, then
trailing bytes. `frame_spans` (T203c) is `codec_v4::frame_spans`
(`src/codec_v4.rs:375–396`) unchanged: it splits at `MAX_DELTA_OPS` ops or
`MAX_FRAME_OP_BYTES_V3` (`src/protocol_v3.rs:96–120`) encoded op bytes, so
every v5 frame also fits `MAX_DELTA_FRAME_BYTES`. A table revision larger
than one frame spans frames; the `TableChunk` envelope reassembles it.

**Limits, and why each.**

| Constant | Value | Why |
|---|---|---|
| `MAX_INTENT_FRAME_BYTES_V5` | 8,192 | one 4,096-byte call + ≤ 50-byte header, the smallest clean power of two above it (Reading 5) |
| `MAX_OP_CALL_BYTES` | 4,096 | `MAX_OPERATION_CALL_BYTES` (`history.rs:74`): the journaled call bound, so the wire never admits what the registry must refuse |
| `MAX_OPERATION_ARGS` | 32 | `MAX_ACTION_PARAMETERS` (`action_signatures.rs:37`): never stricter than `validate_call` |
| `MAX_ARG_NAME_BYTES` | 128 | `MAX_ACTION_ID_BYTES` (`action_signatures.rs:39`): same |
| `MAX_VALUE_STRING_BYTES` | 4,096 | `MAX_ACTION_VALUE_STRING_BYTES` (`:49`): same |
| `MAX_VALUE_DEPTH` | 32 | `MAX_ACTION_VALUE_DEPTH` (`:45`): stack safety, checked before recursion |
| `MAX_VALUE_NODES` | 4,096 | `MAX_ACTION_VALUE_NODES` (`:47`): bounded before push |
| `MAX_VALUE_ITEMS` | 256 | `MAX_WIRE_COLLECTION` (`src/protocol.rs:73`): one wire list carries no more than any frozen list |
| `MAX_REASON_ID_BYTES` | 64 | `MAX_OPERATION_ID_BYTES` (`crpg-data/src/ir.rs:321`): a reason id is namespaced like an operation id |
| `MAX_TABLE_ROWS_PER_OP` | 256 | `MAX_WIRE_COLLECTION`: same list bound in every table op |
| `MAX_TABLE_OPS` | 16 | 16 × 256 = 4,096 rows: holds a full `MAX_LEGAL_ACTIONS` offer set (`crpg-sim/src/combat/definition.rs:25`) and any table the seat can see (≤ `MAX_VISIBLE_ENTITIES` 1,024 rows, `src/protocol.rs:92`) |
| `MAX_PRESENTATION_TEXT_BYTES` | 128 | the `crpg.ui` string bound (`crpg-data/src/ui`: 1..=128 bytes): a label the UI can show fits; over it the encode refuses (`check_presentation`) |
| `MAX_DECLARED_KEY_BYTES` | 256 | `MAX_WIRE_STRING_BYTES` (`src/protocol.rs:80`): `VarDecl.name` has no tighter bound in `crpg-data` |
| `MAX_PREVIEW_ROWS` | 1,024 | above `MAX_OUTCOME_BANDS` 256 (`crpg-rules` limits) plus override rows; over it the answer is `TooLarge`, never truncated |
| `MAX_PREVIEW_DAMAGE_ROWS` | 256 | `MAX_OUTCOME_BANDS`: one damage row per outcome band at most |
| `MAX_COUNT_LIMBS` | 64 | 2^4096; see Open question 9 (check `preview/dist.rs`'s `limbs` cost term) |

Every list, map, string and nested value above has a bound checked before
allocation, in wire order; encode-side `check_*` functions are public and
share the decoder's order (the T140b trap).

**Disclosure (one table).** "Crate" = `facts_v5`'s `SeatView` drops the row
when its key is outside the seat's granted `NetId`/variable set; "F0h" = the
host never builds the row. A leak test fails if a hidden fact moves any byte
of any page (the `hidden_values_never_reach_bytes` pattern).

| New field | Who may see it | Filter | Leak test |
|---|---|---|---|
| `OfferRow.actor` | seat that controls the actor, or sees it | crate `SeatView` actor grant + F0h (control, `read.rs:33–45`) | `hidden_offer_rows_move_no_bytes` |
| `OfferRow.call.id`/`.args` | same | same; args are the seat's own submission | `hidden_offer_rows_move_no_bytes` |
| `OfferRow.call.target` | a target in the seat's disclosure set only | crate `SeatView` + F0h (`legal_body` `resolve.rs:184–210`) | `hidden_target_offer_absent` (AT27) |
| `DeclaredFactRow.key`/`.value` | seat with a per-seat grant on a `replicated` declaration (A2.7) | crate `SeatView` variable grants, default deny | `c6_*`-style `no_grant_viewer_gets_no_declared_fact` |
| `NameRow.entity`/`.text` | disclosed entities only (AT27) | crate `SeatView` presence grant + F0h (`read_world`) | `hidden_name_absent` (AT27) |
| `SideRow.entity`/`.text` | same | same | `hidden_side_absent` (AT27) |
| `AbilityRow.*` | same (a hidden creature's ability list is its build) | same | `hidden_abilities_absent` |
| `OperationResult.*` | the issuing seat only | F0h (per-session answer routing) | `result_reaches_only_the_issuer` |
| `PreviewAnswer` odds | issuing seat; and only for a target whose stats that seat may see (Open question 2, user-only) | F0h (`preview_action` refusal) + crate seat check | `preview_of_hidden_target_refused` |
| `RefusalCode`/`.reason` | the issuing seat only | F0h; reason id is namespaced engine text, never world state | `refusal_carries_no_world_text` |

Anything `crpg-net` cannot enforce alone — the grants themselves, the
hidden-target indistinguishability of Reading 12, per-session result routing,
and the preview target rule — is named F0h's duty here and in Manager edits.

**Decoder hostility.** The hostile rows are exactly three (verified at this
base): `tests/hostile_delta.rs:28/:36` (`Wire`, `WIRES: [Wire; 4]` → 5),
`tests/hostile_delta_ops.rs:36/:44` (same), `tests/malicious_client.rs:46/:58`
(`WIRES: [Wire; 8]` → 9, the v5 intent decoder being server-facing, T042).
`tests/hostile_session.rs:30/:38` (`Subject`, R91/A1) and
`tests/hostile_transfer.rs:33/:41` (`Subject`, T81/T82/B81/B82) enumerate the
frozen subprotocols only and take no v5 row. Each new row gets: truncation at
every field boundary (`Malformed`), over-long lists/strings/counts
(`LimitExceeded`, and never an allocation from an untrusted count), unknown
tags (kind 2.., body 0..2/8.., value 8.., op 28.. → `UnknownMessage`),
non-canonical bytes (non-minimal varints accepted only under
`check_corruption`'s shorter-re-encoding allowance, T042b; out-of-order arg
or map keys are `Malformed`, never sorted), zero `NetId`, zero/over-range
`seq`, and `TableChunk` shape (`part >= parts`, `parts == 0`) as `Malformed`.
W-12 exactness: every decoded v5 value re-encodes to the canonical bytes and
decodes to an equal value (`encode ∘ decode`, `decode ∘ encode` identity
rows), because the host replay cache compares canonical re-encodings.

**What stays byte-identical.** v1–v4 codecs, `movement_v4`, `0x81`/`0x82`/
`0x91`, `facts_v3`, `interest`, `positions_v4`, `projection_*`, `replica*`,
`pool_v3`/`pool_v4`, `sim`, `transport` — untouched except the two
`pub(crate)` tokens in `codec_v4.rs`. All 16 golden files (fact pack §8)
byte-identical, none new: "every v5 expectation is a literal byte or value
oracle, or a differential against the v4 code, inside the new suites". Every
existing test file passes unedited except the three hostile files' `Wire`
rows and their fixture lists (an existing row's expectations never move).

### Behaviour

- **V-1 Version gate.** `codec_v5::{decode_intent, decode_delta}` accept
  first byte 5 only; 1, 2, 3, 4, `0x81`, `0x82`, `0x91`, `0xA1` are
  `UnsupportedVersion`, and v1–v4 codecs refuse byte 5 as they refuse every
  other byte. No negotiation exists or is added.
- **V-2 Up-frame shape and order.** Decode order: frame cap
  (`MAX_INTENT_FRAME_BYTES_V5`, `FrameTooLarge`), empty input, version, epoch,
  lane (`WrongDirection`), `seq` (`Malformed` outside `SEQ_FIRST..=SEQ_LAST`),
  `observed_tick`, nonzero `actor` (`Malformed`), kind, payload, trailing
  bytes. Encode: lane, `seq`, layout, frame cap; no partial bytes on error.
- **V-3 Intent body vocabulary.** Five variants exactly (AT20). Tags 3..=6
  encode byte-identically to v4's `Pause`/`Unpause`/`RequestMode`/`DeclareMove`
  (differential against `codec_v4`); tag 7 is `Operation`; tags 0, 1, 2 and
  8..=255 are `UnknownMessage`.
- **V-4 Call encoding.** Id ≤ 256 bytes at the codec; the A1.1 grammar and the
  64-byte cap are step-1 refusals (`BadOperationId`), never codec errors;
  `target` nonzero; ≤ 32 args with 1..=128-byte strictly ascending names
  (`Malformed` on equal/descending); values per V-6; the encoded `Call` ≤
  `MAX_OP_CALL_BYTES` (`LimitExceeded`).
- **V-5 Call bound is 4,096.** A call one byte over `MAX_OP_CALL_BYTES` is
  `LimitExceeded` at decode and encode; 65,536 (`MAX_ACTION_CALL_BYTES`) is
  never a wire bound. A wire-legal call whose canonical text exceeds
  `MAX_OPERATION_CALL_BYTES` is the registry's step-2 `CallTooLarge`, not a
  codec error.
- **V-6 WireValue.** Tags 0..=7 mirror `DataValue`'s categories exactly;
  depth ≤ 32 checked before recursion, nodes ≤ 4,096 before push, strings
  ≤ 4,096 before the slice, map keys strictly ascending; over is
  `LimitExceeded`, an unparseable ULID or UTF-8 is `Malformed`.
- **V-7 Refusal set.** The eleven `RefusalCode` values above, decoded by raw
  tag; `step()` is total and names the A1.3 step 1, 1, 2, 2, 2, 3, 4, 5, 5,
  6, 7 in tag order; code 6 `NotAuthority` is step `Authority = 3`; `reason`
  is a namespaced id ≤ 64 bytes or withheld; nothing else is in the bytes.
- **V-8 One terminal answer per frame.** `Operation` bodies answer with
  `OperationResult { epoch, seq, tick }`; other kind-0 bodies and frame
  rejects answer with the frozen `Receipt`/`RejectionCode`; kind-1 answers
  with `PreviewAnswer { epoch, seq, tick }`. No frame is left unanswered and
  none is answered twice with different verdicts.
- **V-9 At-most-once and canonical retry.** Applying is per `(epoch, seq)`;
  an identical retry (same canonical re-encoding) returns the retained answer
  and applies nothing; a same-`seq` frame with different canonical bytes is
  `SeqConflict`; `encode ∘ decode = id` and `decode ∘ encode = id` hold for
  every v5 value (W-12 exactness).
- **V-10 Delta frame.** Tags 0..=22 are exactly v4's bytes (differential
  against `codec_v4::{extend_op, take_op}`); tags 23..=27 are v5's; 28..=255
  are `UnknownMessage`; the frozen caps `MAX_DELTA_OPS`, `MAX_FRAME_OP_BYTES_V3`
  and `MAX_DELTA_FRAME_BYTES` bind v5 frames and `frame_spans` is v4's.
- **V-11 Offers.** `TableChunk` envelope: `parts >= 1`, `part < parts`,
  both ≤ `MAX_TABLE_OPS`; rows ≤ `MAX_TABLE_ROWS_PER_OP`; a strictly greater
  `revision` replaces the partial set; only `part == parts - 1` publishes;
  a complete empty revision is "no options", distinct from no op at all;
  an over-limit row count is encode-refused, never truncated (unless Open
  question 3 picks truncation).
- **V-12 Declared facts.** Rows carry `scope`, `key` ≤ 256 bytes and
  `value: Option<WireValue>`; an absent row is withheld, `value: None` is a
  disclosed unset variable; only `replicated` declarations granted to the
  seat are ever rows.
- **V-13 Presentation tables.** Three typed bounded row lists, never maps;
  text ≤ 128 bytes; one row per disclosed entity/side/ability; the same
  `TableChunk` envelope and bounds as V-11.
- **V-14 Preview.** The request names a `Call`; the answer pairs by
  `(epoch, seq)` and carries `ActionPreviewWire` (≤ 1,024 outcome rows,
  ≤ 256 damage rows per outcome, ≤ 64 limbs per count) or a `PreviewRefusal`;
  nothing in the exchange is journaled or changes state (host duty), and no
  preview is computed when the ruleset disables it (the answer is
  `Refused(Disabled)`).
- **V-15 Seat view (the H-filter).** `facts_v5` resolves every `NetId` and
  variable key through the one seat view per epoch, reads the current grant on
  every call (revocation is immediate), mints no id, is not `Serialize`, has
  no restore constructor, and lets a hidden value move no byte of any page or
  chunk. Over-limit families are withheld, never truncated.
- **V-16 Replica and notices.** `ReplicaWorldV5` applies v4 ops only through
  `ReplicaWorldV4::apply_op`; the three tables are state (replaced per
  revision); `OperationResult` and `PreviewAnswer` are notices: stored
  nowhere, delivered to the bridge; a failed apply leaves the replica equal to
  its pre-call clone; no `ReplicaError` variant is added (T140r2 trap).
- **V-17 Hostility.** Truncation, over-long lists/strings/counts, unknown
  tags at every level, non-canonical varints, out-of-order arg and map keys,
  zero `NetId`, bad `seq`, and malformed `TableChunk` shapes are refused as
  above by all three new `Wire` rows and the v5 fixture set; no hostile
  expectation is relaxed to admit v5.
- **V-18 Byte identity.** v1–v4 codecs, goldens and tests are byte-identical
  except the two `pub(crate)` tokens in `codec_v4.rs` and the three hostile
  `Wire` tables' added rows; the W4-style differential re-proves every v4
  expectation through v5.

### Tests

Files `tests/v5_wire.rs` + `tests/v5_wire_contract.rs` (T203a),
`tests/v5_seat_view.rs` + `tests/v5_seat_view_contract.rs` (T203b),
`tests/v5_replica.rs` + `tests/v5_replica_contract.rs` (T203c); the contract
pair of each part is its two-keys module, written from this Interface and
Behaviour alone through the public API. The leak names in Interface's
disclosure table are per-field assertions inside T19–T21. The three hostile
files gain their `V5` rows and fixtures in T203a. Each test is named for its row; helpers are
literal-byte oracles or differentials against `codec_v4`, never goldens.

- **T1 `v5_version_gate_is_symmetric`** (V-1). Input: `decode_intent`/
  `decode_delta` over `[1]`, `[2]`, `[3]`, `[4]`, `[0x81]`, `[0x82]`, `[0x91]`,
  `[0xA1]`, `[6]`, and a valid frame with byte 5; `codec_v4::decode_*` and
  v1–v3 decoders over the same frames with byte 5. Expected: each foreign
  first byte `UnsupportedVersion`; byte 5 decodes in v5 and is
  `UnsupportedVersion` in v1–v4; `PROTOCOL_VERSION == 5`.
- **T2 `up_frame_decode_order_and_caps`** (V-2). Input: valid `UpFrame`
  bytes; the same truncated at each byte boundary; over `MAX_INTENT_FRAME_BYTES_V5`;
  lane 1; `seq` 0 and `SEQ_LAST + 1`; `actor` 0; kind 2; one trailing byte;
  encode with lane 1, bad `seq`, and a call pushing past the cap. Expected:
  `Ok` round trip; truncations `Malformed`; over-cap `FrameTooLarge`; lane
  `WrongDirection`; `seq`/`actor` `Malformed`; kind 2 `UnknownMessage`;
  trailing `Malformed`; the encode failures are `WrongDirection`, `Malformed`,
  `FrameTooLarge` with no bytes returned.
- **T3 `v5_intent_bodies_match_v4_control_bytes`** (V-3). Input: `Pause`,
  `Unpause`, `RequestMode { TurnBased }`, `DeclareMove { pa() }` encoded by
  `codec_v5` and by `codec_v4` in a v4 frame; then v5 bytes with body tags 0,
  1, 2, 8. Expected: the four body tails are byte-equal to v4's; tags 0, 1,
  2, 8 are `UnknownMessage`; `round_trip` holds for the five bodies.
- **T4 `at20_v5_intent_body_lists_the_controls_and_one_operation`** (V-3).
  Input: the source of `protocol_v5::V5IntentBody` and a `match` with no
  wildcard over it (and the same over `crpg-server`'s `Intent` in F0h's
  half). Expected: exactly five arms — `Operation`, `Pause`, `Unpause`,
  `RequestMode`, `DeclareMove`; a sixth variant fails to compile.
- **T5 `call_encoding_order_and_bounds`** (V-4). Input: calls with a 256-byte
  id (ok, then 257 `LimitExceeded`); a 65-byte id and an id with a space
  (both `Ok` at the codec); `target` 0 (`Malformed`); 32 args (ok) and 33
  (`LimitExceeded`); names `[a, b]` (ok), `[b, a]` and `[a, a]` (`Malformed`);
  an `Operation` body at `MAX_OP_CALL_BYTES` and one byte over
  (`LimitExceeded`). Expected: as labelled; every `Ok` value round-trips to
  identical bytes.
- **T6 `call_bound_is_4096_not_65536`** (V-5). Input: the constants; a
  decoded 4,096-byte call re-encoded through `crpg_data::write_call`-shaped
  canonical text by the test oracle at over 4,096 (the registry path, F0h).
  Expected: `MAX_OP_CALL_BYTES == 4_096 == crpg_sim::MAX_OPERATION_CALL_BYTES`
  (asserted, not imported); the wire refuses at 4,097 bytes; the over-canonical
  case is the registry's `CallTooLarge` (step 2), which the codec never emits.
- **T7 `wire_value_mirror_is_complete`** (V-6). Input: one value of each of
  the eight tags, `DataValue`'s eight categories paired tag-for-tag; a nested
  `List` of depth 32 (ok) and 33 (`LimitExceeded` before recursion); 4,096
  nodes and one more; a 4,096-byte text and one more; `Map` keys ascending
  (ok) and descending (`Malformed`); a bad ULID and invalid UTF-8
  (`Malformed`); tag 8 (`UnknownMessage`). Expected: as labelled; each pair
  `(DataValue, WireValue)` is the host mapping F0h must implement.
- **T8 `refusal_codes_name_the_a13_step`** (V-7). Input: all eleven codes by
  raw tag; each round-tripped; `step()` of each; a `reason` of 64 bytes (ok)
  and 65 (`LimitExceeded` on both codecs); a refusal built from each
  `OperationRefusal`-shaped fixture (host-side mapping fixtures, here as
  plain values). Expected: `step()` is 1, 1, 2, 2, 2, 3, 4, 5, 5, 6, 7 in tag
  order, matching `OperationRefusal::step`'s table minus code 6; the bytes
  contain only epoch/seq/tick, code and the optional id.
- **T9 `refusal_carries_no_world_text`** (V-7). Input: a refusal fixture with
  reason `rest.in_encounter`, one with `None`, and hostile encoders offering
  a `Store` name, a `HistoryError` name, a `CombatError` string and an entity
  name in the reason slot. Expected: the first two round-trip; every other
  text is refused by the encoder (`LimitExceeded`/`Malformed`) and absent
  from the decoded bytes; the decoded reason parses as an A1.1 id or is
  `None`.
- **T10 `one_terminal_answer_per_frame`** (V-8). Input: an `Operation` frame,
  a `Pause` frame, a frame with lane 1 (reject), a kind-1 frame, each sent
  twice; the host double (fixture) answers per Reading 6. Expected: answers
  are `OperationResult`, `Receipt`, `Receipt`, `PreviewAnswer` respectively,
  exactly one per frame, and a repeat returns the retained answer byte-equal
  to the first.
- **T11 `retry_is_at_most_once_and_canonical`** (V-9). Input: a frame encoded,
  decoded, re-encoded; a duplicate of the identical bytes; the same `seq`
  with one byte of body changed. Expected: `encode(decode(b))` is the
  canonical `b` and `decode(encode(v)) == v` for every fixture; the duplicate
  applies once (fixture counter) and returns the retained answer; the changed
  body is `SeqConflict` and applies nothing.
- **T12 `v5_delta_wraps_v4_bytes_identically`** (V-10). Input: the v4 literal
  op table from `tests/v4_wire.rs` (`v3_literal_ops`, `w4` fixtures), each
  wrapped as `DeltaOp::V4` and encoded in a v5 frame, plus `Moved`/`Position`
  fixtures; tags 28..=255. Expected: op bytes equal `codec_v4::extend_op`'s
  for every row (the W4 differential re-run through v5); unknown tags
  `UnknownMessage`; `frame_spans` output equals `codec_v4::frame_spans`'.
- **T13 `table_chunks_replace_by_revision`** (V-11, V-12, V-13). Input: a
  `Offers` revision 1 in parts 0..1, then revision 2 in parts 0..2 (complete),
  then a `parts == 0`, `part == parts`, `part + 1 < parts` shape; 257 rows;
  17 chunks. Expected: revision 1 publishes nothing (incomplete) and is
  replaced by 2; only the last part publishes; the three bad shapes are
  `Malformed`; 257 rows `LimitExceeded`; 17 chunks encode-refused.
- **T14 `an_empty_revision_is_a_disclosed_nothing`** (V-11). Input: `Offers`
  revision 3, one part, zero rows; then no op at all for revision 4. Expected:
  revision 3 decodes to a complete empty set ("no options"), distinct from
  revision 2's set unchanged; a withheld set is absent, never a zero row.
- **T15 `declared_fact_row_distinguishes_unset_from_withheld`** (V-12).
  Input: rows `value: Some(Bool(true))`, `value: None`, and a declaration with
  no grant. Expected: the first two encode (set and disclosed-unset); the
  ungranted one produces no row; `key` over 256 bytes is encode-refused; a
  `Map`/`List` value keeps V-6's bounds inside the row.
- **T16 `presentation_rows_are_typed_structs`** (V-13). Input: `NameRow`,
  `SideRow`, `AbilityRow` fixtures (2 rows each), a 128-byte label (ok) and
  129 (encode `LimitExceeded`), and a fixture offering a `BTreeMap`-shaped
  serialization. Expected: the three lists encode as typed rows; the map
  shape does not exist in the API (compile-level) and the wire bytes have the
  row layout pinned as a literal oracle; over-long labels refused.
- **T17 `preview_request_and_answer_pair_by_seq`** (V-14). Input: a kind-1
  frame `(epoch, seq)` with a `Call`; an `ActionPreviewWire` fixture with two
  outcome rows (one with 3 damage rows), a `CountWire` of 64 limbs and 65; a
  `PreviewRefusal` fixture of each code. Expected: the answer round-trips and
  carries the request's `(epoch, seq)`; 65 limbs `LimitExceeded`
  (`CountTooLarge` is the host's verdict, not the codec's); every refusal code
  round-trips with its `part`/`cost`/`limit` rows; nothing in the exchange
  mutates the fixture state (counter pinned).
- **T18 `preview_counts_match_the_sim_shape`** (V-14). Input: `CountWire`
  limbs `[0]` (non-canonical), `[1, 0]` (trailing zero), `[u64::MAX, 1]`;
  `OutcomeWire::Custom(255)` and `Custom` with 256 variants total. Expected:
  `[0]` and trailing-zero forms are `Malformed` (canonical limbs only);
  `Custom(u8)` round-trips; the mirror equals `PreviewCount`'s limb
  semantics (no trailing zero, LE) as documented in `count.rs:16–18`.
- **T19 `hidden_values_never_move_a_byte`** (V-15). Input: one world-shaped
  fixture (host double) with entities a seat can and cannot see, one hidden
  variable, one ungranted variable; encode the full page twice, once with the
  hidden values changed. Expected: the two encodings are byte-equal
  (`hidden_values_move_no_bytes` pattern); the hidden creature's name, side,
  abilities and target offers are absent; the ungranted variable has no row.
- **T20 `revocation_is_immediate`** (V-15). Input: a granted row encoded,
  the grant revoked, the same page encoded again and a sample-style re-read.
  Expected: the second encoding omits the row; no remembered value reaches a
  later call; a late grant adds the row (`q6`/`q8` patterns of
  `tests/v4_positions.rs`).
- **T21 `overlimit_families_are_withheld_not_truncated`** (V-15). Input:
  257 declared rows for one seat; a presentation with 1,025 name rows.
  Expected: the family is withheld (no partial rows), never truncated; the
  encode-side `check_*` returns `LimitExceeded` so F0h can fall back.
- **T22 `replica_applies_v4_through_v4_and_tables_directly`** (V-16). Input:
  a v5 frame with wrapped v4 ops, one `Offers` revision, one `OperationResult`
  and one `PreviewAnswer`; then a frame whose wrapped op fails to apply.
  Expected: wrapped ops reach `ReplicaWorldV4::apply_op` unchanged (byte
  differential); the two tables replace per revision; the two notices are
  returned to the bridge and stored nowhere; the failing frame leaves the
  replica equal to its pre-call clone; no `ReplicaError` variant is added.
- **T23 `pool_v5_is_a_transliteration`** (V-16). Input: `diff -B
  src/pool_v4.rs src/pool_v5.rs` under the V-1 substitutions (T026p4's rule).
  Expected: the diff prints nothing beyond the named substitutions; the v5
  queue admits a v5 delta page and refuses a v4 first byte.
- **T24 `hostile_v5_rows_cover_the_byte_boundary`** (V-17). Input: the three
  new `Wire::V5` rows run over the shared hostile corpus: truncation at every
  field boundary; op count `MAX_DELTA_OPS + 1` and `u64::MAX`; string length
  `MAX_WIRE_STRING_BYTES + 1` and `u64::MAX`; kind 2, body 0/8, value 8, op
  28; a non-minimal varint in each varint field; reversed arg names; reversed
  map keys; `NetId` 0; `seq` 0; `TableChunk { part: 1, parts: 1 }`. Expected:
  every case is refused (`Malformed`/`LimitExceeded`/`UnknownMessage`/
  `WrongDirection`/`FrameTooLarge`) in wire order; nothing decodes to a value
  that fails re-encoding; no case mutates the driver's state.
- **T25 `v1_to_v4_bytes_are_untouched`** (V-18). Input: `git diff --exit-code
  <base> -- crates/crpg-net/src` minus the named files; the v1–v4 suites; all
  16 golden files. Expected: the diff lists exactly `lib.rs`, `codec_v4.rs`
  (two tokens) and the new files; `codec.rs`, `conformance.rs`, `v3_*`,
  `v4_*` and golden suites pass unedited; the W4 differential (T12) proves
  every wrapped byte equals v4's.

### Owns

- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/facts_v5.rs
- crates/crpg-net/src/pool_v5.rs
- crates/crpg-net/src/replica_v5.rs
- crates/crpg-net/src/codec_v4.rs (exactly the two `pub(crate)` tokens on
  `extend_op` and `take_op`)
- crates/crpg-net/src/lib.rs (one `pub mod` line per new module and one doc
  sentence)
- crates/crpg-net/tests/v5_wire.rs, v5_wire_contract.rs, v5_seat_view.rs,
  v5_seat_view_contract.rs, v5_replica.rs, v5_replica_contract.rs
- crates/crpg-net/tests/hostile_delta.rs, hostile_delta_ops.rs,
  malicious_client.rs (the `Wire::V5` row and its fixtures only)
- crates/crpg-net/AGENTS.md, docs/architecture/crpg-net.md (extending both,
  signed; the §"Protocol v5" section and one trap entry per part)

## Errors

| Value | Text | Notes |
|---|---|---|
| `CodecError::Malformed` | as v1 | truncation, bad varint/UTF-8/ULID, zero `NetId`, bad `seq`, non-ascending arg or map keys, non-canonical `CountWire` limbs, bad `TableChunk` shape |
| `CodecError::UnknownMessage` | as v1 | kind 2.., body tags 0/1/2/8.., `WireValue` 8.., delta 28.., mode 2.. |
| `CodecError::LimitExceeded` | as v1 | frame cap, `MAX_OP_CALL_BYTES`, arg count/name, value depth/nodes/string/items, table rows/chunks, preview rows/limbs, reason id, presentation text |
| `CodecError::FrameTooLarge` | as v1 | `MAX_INTENT_FRAME_BYTES_V5`, `MAX_DELTA_FRAME_BYTES` |
| `CodecError::WrongDirection` | as v1 | lane ≠ `LANE_COMBAT` |
| `CodecError::UnsupportedVersion` | as v1 | every first byte but 5 |
| `RefusalCode` (11 codes) | see Interface | the operation result's step-naming set; no text is on the wire |
| `PreviewRefusalCode` (5 codes) | see Interface | the preview answer's set |
| everything else | unchanged | no `RejectionCode`, `CodecError`, `ReplicaError`, `OperationRefusal` or `SignatureError` variant is added or moved; `RejectionCode` stays v3's re-export (`src/protocol_v4.rs:24`) |

## What must not change

- Every v1–v4 codec, subprotocol and filter byte: `src/codec.rs`,
  `codec_v2.rs`, `codec_v3.rs`, `codec_transfer.rs`, `codec_resume.rs`,
  `movement_v4.rs`, `protocol*.rs`, `facts_v3.rs`, `interest.rs`,
  `positions_v4.rs`, `projection_*.rs`, `pool_v3.rs`, `pool_v4.rs`,
  `replica*.rs`, `outbox_v4.rs`, `reassembly*.rs`, `resume.rs`, `sim.rs`,
  `transfer_v3.rs`, `transport.rs` — unedited except `codec_v4.rs`'s two
  visibility tokens and `lib.rs`'s module/doc lines.
- All 16 golden files under `crates/crpg-testkit/goldens` and
  `crates/crpg-sim/tests/goldens`, byte for byte; no golden is added.
- Every existing test file byte for byte except the three hostile `Wire`
  tables' added rows and their fixture lists. Any other failing or edited
  existing test is a stop-and-report.
- `crpg-contracts`, `rust-toolchain.toml`, every other crate, `tasks/`, ADRs.
- No dependency (`tools/lint/deps.py` `ALLOWED` unchanged; `postcard` and
  `serde` already approved); no `HashMap`/`HashSet`; no `f32`/`f64` (v5
  carries raw `Fx16_16` integers like `Point`); no `unsafe` (the crate root's
  `#![forbid(unsafe_code)]` stands); no `Serialize` on a view type; no
  restore constructor on `SeatView`/`ReplicaWorldV5`; no golden, replay or
  hash change of any kind.

## Dependency edges

None. `crpg-net` keeps its `ALLOWED` row; the two `pub(crate)` widenings in
`codec_v4.rs` are visibility, not edges. `crpg-net` imports no `crpg-sim` or
`crpg-data` type: `WireValue`, `OutcomeWire` and `CountWire` are `crpg-net`'s
own mirrors, and F0h maps them (the "no sim-enum serialization" trap).

## Definition of done

Per part, `<base>` is the part's base commit:
```
cargo fmt --all
cargo clippy -p crpg-net --all-targets -- -D warnings
cargo test -p crpg-net --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
git diff --exit-code <base> -- crates/crpg-testkit/goldens crates/crpg-sim/tests/goldens
```
`git diff --name-only <base>` lists only the Owns files. Documentation
(signed, same commit): `docs/architecture/crpg-net.md` gains a
"§Protocol v5" section (module flow, the up/down layouts, the disclosure
table pointer, the frozen-lanes note); `crates/crpg-net/AGENTS.md` gains one
dated trap entry per part in the T026p style — T203a: "v5 wraps every v4 delta
op and re-declares only the four control bodies at their v4 tags; tags 0..=2
are retired and never reused; a v5 refusal is the new `RefusalCode`, never a
new `RejectionCode`; the call bound is `MAX_OP_CALL_BYTES` 4,096 and the frame
cap `MAX_INTENT_FRAME_BYTES_V5` 8,192"; T203b: "withheld is an absent row and
`value: None` is a disclosed unset; over-limit families are withheld, never
truncated; `SeatView` mints no id and reads the current grant per call";
T203c: "`pool_v5` is a transliteration of `pool_v4` (fix all four pools in one
task); `OperationResult` and `PreviewAnswer` are notices and are stored
nowhere".

## Out of scope

- Any `crpg-server`, `crpg-godot`, `crpg-net-quic`, `crpg-sim`, `crpg-game`
  or `crpg-data` change (F0h, F0m-3, F0o, F9's preview handler).
- v5 sessions, admission, canonicalisation, the retry cache and capture caps
  (F0h); designing F0h; the host `Intent` mapping and its AT20 half (F0e/F0h
  already hold it).
- Item-state v6 (F5), `var.set`/`var.is` semantics (F4), dialogue preview UX
  (G7 (b) consumes the preview; the wire is here).
- An ADR or `tasks/` edit; any new dependency; a golden or replay change.

## Manager edits this contract implies (not made here)

- `crpg-server` (F0h): `bind_v5_peer` beside `bind_v3_peer`/`bind_v4_peer`
  (`src/host/bindings.rs:161`, `:205`) and `session_wire` returning 5
  (`:298–309`); the v5 decode arm in admission with canonical re-encode for
  the retry cache (`src/host/admission.rs:157–253`, whose fallback-to-raw-bytes
  path must not see a v5 body); one terminal answer per frame (Reading 6) and
  the retained-answer cache sized against `MAX_INTENT_FRAME_BYTES_V5` (8,192),
  `MAX_OP_CALL_BYTES` (4,096) and the answer bounds above — this is the
  capture sizing `tasks/T195.md:733` defers "together with the wire limit F0g
  sets"; the `OperationRefusal` → `RefusalCode` mapping of Interface's table
  with `NotAuthority` for step 3 and the reason id taken only from
  `HandlerRefusal::Rule`; the hidden-target indistinguishability of Reading 12
  with its test (AT27's refusal half: "an operation offered one tick ago and
  illegal now is refused, not applied"); the preview handler that calls
  `crpg_sim::preview_action` (`crpg-sim/src/preview/mod.rs:305`) only when
  `Ruleset.preview` enables it (A3.8's `not_executed` row owner, `:1264`) and
  refuses targets outside the seat's disclosure set (Open question 2).
- `crpg-net-quic`: `wire_version_ok` accepts 5 on the session ALPNs
  (`src/handshake.rs:374–381`) and `crpg-server/src/quic.rs:1453–1461` binds
  a v5 peer; `MOVEMENT_WIRE_VERSION` stays 4 (lane 1 is frozen) and the
  const asserts at `handshake.rs:31`, `:199–202` are untouched.
- `crpg-godot` (F0m-3, F0o): the in-process option reads
  (`src/core/authority/v4.rs:251–316`) are replaced by v5 `Offers` reads from
  the link; `send_operation` and the GDScript accessors ride F0o.
- `tasks/BACKLOG.md`: rows T203a–c, kind C and S-set, H-filter, two keys
  each.
- ADR-0039 AT20 (`:1961`) notes that its v5 half is T203a's T4 and its host
  half is F0e's `g23_intent_vocabulary.rs` (already merged).

## Open questions for the architect

1. **(user-only) Declared-fact grants.** Who authors the per-seat grant on a
   replicated variable (A2.7: "each behind a per-seat grant")? Options: (a) a
   per-seat, per-variable grant in the seat plan (default deny; my pick:
   matches every other grant in `facts_v3`/`host.rs:203–260`); (b) one
   campaign-wide "replicated ⇒ all seats" rule (simpler, but a quest flag
   intended for one seat leaks). The choice changes what content authors must
   write and is visible to players, so the user decides.
2. **(user-only) Preview disclosure of a partially hidden target.** The odds
   of an attack reveal the target's defence and durability. Options: (a)
   refuse the preview for a target whose stats the seat may not see — my pick,
   `PreviewRefusal::Refused`; (b) answer anyway (leaks through odds); (c) a
   coarse answer (e.g. band odds only) — needs a new wire shape. Secrecy vs
   UI parity is a user trade-off.
3. **(user-only) Offers over `MAX_TABLE_OPS`.** Withhold the whole revision
   (my pick, V-11) or truncate deterministically with a `more` flag? Truncation
   changes what a player can see on a crowded board; the user picks.
4. **Preview when disabled.** A1.10 says the answer is "sent only when the
   ruleset enables preview" (`:758`). My pick: the odds payload only, with an
   explicit `Refused(Disabled)` answer otherwise, so a client is never left
   waiting; the strict reading (no answer at all) is defensible and simpler.
5. **`Applied` payload.** Should `OperationStatus::Applied` echo the
   `ActionOutcome` (margin, damage, dice trace)? My pick: no — `ActionResolved`
   (v2, wrapped) already carries the disclosed outcome and a second copy is a
   second disclosure surface. If the architect wants the echo, the dice-trace
   mirror needs its own bounds.
6. **Intent body tags.** Keep v4's control tags 3..=6 and give `Operation`
   tag 7 (my pick: the four controls stay byte-identical to v4, and the W3
   differential is trivial), or compact 0..=4 (closed from zero, but the
   control bytes move and every host canonicaliser must follow).
7. **Preview transport.** The kind byte in the lane-0 up frame (my pick:
   keeps one seq space and one retry cache, and keeps AT20's body at five
   variants), a new `LANE_PREVIEW = 4` (own seq space; new lane constant and
   host routing), or a `0xA2`-style subprotocol (own first byte, like `0x91`).
   AT20 forbids a preview *body* variant in any case.
8. **Receiver gate.** Whether the v5 client path needs `pool_v5` as a
   transliteration of `pool_v4` (my pick: the T026p4 rule "never add a V5 arm
   to `DeltaWire`, `GatedDelta` or `ReplicaUpdate`" forces version-shaped
   types, and a transliteration keeps the fix-all-pools rule intact), or the
   host can drive `pool_v4` with table ops routed around it.
9. **`MAX_COUNT_LIMBS` (64).** Check `crpg-sim/src/preview/dist.rs`'s `limbs`
   cost term against `MAX_PREVIEW_COST` (16,777,216) before fixing this: a
   dice space of `1024d1000000` needs ~313 limbs, and if the cost formula can
   produce that under budget the bound must rise or the answer is
   `CountTooLarge` more often than the A1.10 promise ("an answer with the
   sim's preview") allows. I could not establish the formula from the files
   this draft was allowed to read.
10. **Ability table shape.** A3.1 says "names, sides, abilities per entity"
    (`:754`) while `Presentation::abilities` is a global label map
    (`crpg-game/src/presentation.rs:95`). My pick: per-entity rows (my V-13),
    so a hidden creature's ability list is filterable; a global label table is
    smaller but must then be paired with the entity's ability ids from
    elsewhere.
11. **Frame cap pair.** `MAX_INTENT_FRAME_BYTES_V5 = 8_192` with
    `MAX_OP_CALL_BYTES = 4_096` (my pick: a maximal call plus the ≤ 50-byte
    header fits with room, and no v5 frame exceeds a v1 delta frame), or the
    alternative: keep the frozen 4,096 frame cap and set the call bound to
    4,048 (header + call = one frozen cap, but the call bound then matches no
    named constant and `MAX_OPERATION_CALL_BYTES` needs a margin argument).
    Engine-internal; my pick stands unless the host's per-frame accounting
    prefers one cap.

## Agent log

- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T203-draft-b · Wrote the blind F0g v5 contract draft from the fact pack, ADR-0039 A1.1–A1.10 and A3.1, and the v4 protocol/codec at `c80c7482` (byte-identical to `023e1863` for `crates/` and `docs/adr`): three `crpg-net` parts, the wrapped-v4 delta and re-declared control bodies, a 4,096-byte call bound against 65,536, eleven step-naming refusal codes with `NotAuthority` for step 3, chunked offer/declared/presentation tables, the preview pair, the disclosure table and three new hostile `Wire` rows; eleven open questions, three of them user-only.
