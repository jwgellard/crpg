# T203-draft-a — draft contract for F0g protocol v5 (`crpg-net`; ADR-0039 A1.10)

Status: **draft** (blind draft A, for the Claude architect; base `c80c7482`).
Sources: `docs/reviews/F0g-protocol-v5-facts.md`, ADR-0039 A0, A1.2, A1.3, A1.5, A1.9, A1.10, A2.7, A3.1, AT20, AT27, AT28, AT32, and the files cited below at this base.

Notation. `u(n)` = `Ulid::from_u128(n)`; `net(n)` = `NetId::new(n).unwrap()`; `Z16` = `[0; 16]`; `P(x, y, z)` = `Point::new([x, y, z]).unwrap()`. `ek(i)` is the `i`th key of an `EntityKey` pool made as in `tests/v3_fact_view.rs:48–66` (`area: u(10)`). "bytes(x)" is `codec_v5::encode_*` output. Postcard primitives: raw `u8`/`bool`, LEB128 unsigned varint, zigzag `i32`/`i64`; as in v4 (`codec_v4.rs:49–145`). "Equal bytes" means byte-for-byte equality.

## Task

Add protocol v5 to `crpg-net` only (ADR-0039 row F0g, `:1819`; A1.10 `:740–781`): the lane-0 `Operation` intent (id, optional target, bounded typed arguments, apply or preview), the operation result and step-naming refusal codes, offered operations per seat, declared facts, the two presentation tables, and the odds-preview answer, all bounded and disclosure-filtered. v1–v4 stay frozen; v5 is added once, explicitly selected by first byte 5, with no negotiation or downgrade. No `World`, sim, server, data, game, golden or capture byte moves. Every host action (v5 sessions, grants, legal offers, preview computation, retry cache, AT2b/AT8/AT27/AT28/AT32) is F0h and appears only under Manager edits.

## Parts

One crate (`crpg-net`); five serial implementer runs, each leaving the workspace green and each with its own two-keys contract suite.

| Part | Scope | Proves | Files (new unless noted) |
|---|---|---|---|
| **T203a** `protocol_v5` + `codec_v5` core | version 5; intent header; controls tags 3..=6 re-declared; `Operation` tag 7 (`OperationMode`, `OperationCall`, `WireValue`); delta wrapper `DeltaOp::V4` tags 0..=22 + `OperationResult` tag 23; `OperationRefusalCode`, `ReasonId`; `frame_spans`; bounds | G-1..G-4, A-1..A-8; AT20 net half; W-12/W-13 V5 rows | `src/protocol_v5.rs`, `src/codec_v5.rs`, `src/codec_v4.rs` (two tokens), `src/lib.rs`, `tests/v5_wire.rs`, `tests/v5_wire_contract.rs`, `tests/malicious_client.rs`, `tests/hostile_delta.rs`, `tests/hostile_delta_ops.rs` |
| **T203b** offers | `DeltaOp::Offers` tag 24, `OfferPage`, `Offer`; `offers_v5::{OffersView, OfferRow, OfferCall, OfferError}`; paging and visibility filter | B-1..B-5 | `src/protocol_v5.rs`, `src/codec_v5.rs`, new `src/offers_v5.rs`, `src/lib.rs`, `tests/v5_offers.rs`, `tests/v5_offers_contract.rs`, `tests/hostile_delta_ops.rs` |
| **T203c** declared facts | `DeltaOp::DeclaredFacts` tag 25, `DeclaredFact`, `DeclaredScope`; `facts_v5::{DeclaredFactsView, DeclaredFactRow, DeclaredFactError}` | C-1..C-5 | `src/protocol_v5.rs`, `src/codec_v5.rs`, new `src/facts_v5.rs`, `src/lib.rs`, `tests/v5_facts.rs`, `tests/v5_facts_contract.rs`, `tests/hostile_delta_ops.rs` |
| **T203d** presentation | `DeltaOp::Presentation` tag 26, `DeltaOp::AbilityPresentation` tag 27, `EntityPresentation`, `AbilityPresentation`; `presentation_v5::{PresentationView, PresentationRow, AbilityRow, PresentationError}` | D-1..D-5 | `src/protocol_v5.rs`, `src/codec_v5.rs`, new `src/presentation_v5.rs`, `src/lib.rs`, `tests/v5_presentation.rs`, `tests/v5_presentation_contract.rs`, `tests/hostile_delta_ops.rs` |
| **T203e** odds preview answer | `DeltaOp::PreviewAnswer` tag 28, `PreviewAnswer`, `PreviewOutcome`, `ActionPreviewWire`, `OutcomeOddsWire`, `OutcomeWire`, `PreviewCountWire`, `PreviewRefusal`, `PreviewPartWire`; checks and caps; no new module | E-1..E-4 | `src/protocol_v5.rs`, `src/codec_v5.rs`, `src/lib.rs`, `tests/v5_preview.rs`, `tests/v5_preview_contract.rs`, `tests/hostile_delta_ops.rs` |

Each part also edits `docs/architecture/crpg-net.md` and `crates/crpg-net/AGENTS.md` with its signed entries. No part edits another crate or adds a dependency, `HashMap`, `f32`/`f64`, or `unsafe`.

## Readings

Decisions this draft makes; each is a proposal for the architect to adjudicate.

1. **Scope.** F0g owns the wire vocabulary, codecs, bounds and per-seat filters in `crpg-net`. F0h (`crpg-server`) owns sessions, grants, legal-offer building, preview computation and all world/registry access; F0m-3 (`crpg-godot`) reads offers through its link; F5 may add v6 later. No `crpg-net` API reads a `World` or mints authority (the crate's existing role; `protocol_v4.rs:16–19`). No crate dependency is added: `crpg-net`'s normal deps stay `crpg-core`, `serde`, `postcard` (`Cargo.toml:7–11`); `crpg-data` and `crpg-sim` remain dev-dependencies only (`Cargo.toml:13–22`). A5/AT28 ("no change in `crpg-net`" for a new operation/variable) therefore holds: nothing here names a built-in operation or a declared variable.
2. **Version gate.** `PROTOCOL_VERSION: u8 = 5`; every other first byte (1, 2, 3, 4, `0x81`, `0x82`, `0x91`, `0xA1`, 0, 6..=255) is `CodecError::UnsupportedVersion`; v1–v4 codecs already refuse 5 by their exact-version checks (`protocol_v4.rs:27`, `codec_v4.rs:223–231,428–436`; tested for old versions by `tests/v4_wire.rs:643–748`).
3. **What is wrapped and what is re-declared.** v5's delta vocabulary wraps every v4 delta op (tags 0..=22) in `DeltaOp::V4(protocol_v4::DeltaOp)` and adds tags 23..=28. Tags 0..=22 are decoded only by `codec_v4::take_op` and encoded only by `codec_v4::extend_op`, so byte identity with v4 is by construction (the v4 rule for v3, `crates/crpg-net/AGENTS.md:199–206`); `codec_v4.rs`'s two functions become `pub(crate)` (two tokens, as T026p1 did to `codec_v3.rs:789,929`). The v5 intent body **re-declares, not wraps,** the four A1.9 controls `Pause`, `Unpause`, `RequestMode`, `DeclareMove` at their v4 tags 3..=6 and bytes (same discipline as v4's bodies 0..=5, `protocol_v4.rs:124–136`) and adds one `Operation` variant at tag 7. Tags 0..=2 (old `DeclareAction`, `EndTurn`, `Stop`) and 8..=255 are `UnknownMessage` in v5: those three game verbs are now operations (`combat.use_ability`, `combat.end_turn`, `combat.stop`; `crpg-sim/src/operation/mod.rs:44–48`). AT20 net half: a wildcard-free `match` on `IntentBody` has exactly five arms — `Pause`, `Unpause`, `RequestMode`, `DeclareMove`, `Operation` (`:735–738`; `:1961`).
4. **Operation intent shape.** `Operation` carries `mode: u8` (`0` Apply, `1` Preview; 2..=255 `UnknownMessage`) then `OperationCall { id, target, args }`. `id` is a length-prefixed UTF-8 string of 1..=64 bytes; the codec **does not check the A1.1 id grammar**, because `BadOperationId` is a step-1 refusal the sim/host returns (`crpg-sim/src/operation/registry.rs:198–205`), and only the byte bound is shape. `target` is a postcard `Option<NetId>` (`0`, or `1` then a nonzero varint); `args` is a length-prefixed map (count ≤32, keys 1..=128 UTF-8 bytes, strictly ascending bytewise, values `WireValue`). Actor is the intent header's `actor` (`NetId`), as v4 (`protocol_v4.rs:78–91`).
5. **Typed argument value.** `protocol_v5::WireValue` mirrors `crpg_data::DataValue`'s eight categories (`crpg-data/src/types.rs:163–181`) without a normal `crpg-data` edge: `Bool(bool)`, `Integer(i64)`, `Unsigned(u64)`, `Fixed(i32)` (raw `Fx16_16`), `Text(String)`, `ObjectRef(Ulid)` (length-prefixed canonical 26-byte text, like every v3/v4 ULID; `codec_v4.rs:128–140`), `List(Vec<WireValue>)`, `Map(BTreeMap<String, WireValue>)`. F0h converts losslessly to/from `DataValue` (both use raw `i32` fixed bits; `crpg-core/src/fixed.rs:52–59`). Bounds copy the data call limits (`crpg-data/src/action_signatures.rs:35–49, 458–530`): depth `MAX_VALUE_DEPTH = 32` (root value depth 1), nodes `MAX_VALUE_NODES = 4096` across the whole call (each argument root and each list/map entry counts 1; a map key counts only its byte bound), text/key bytes `MAX_VALUE_STRING_BYTES = 4096`. Bounds are decoded iteratively with depth checked before descent, so a crafted nested tag cannot recurse past 32.
6. **Wire bound: 4,096 bytes frame / 4,047 bytes operation body.** The ADR (`:742–743`) requires a bound below the 65,536-byte call bound (`MAX_ACTION_CALL_BYTES`, `crpg-data/src/action_signatures.rs:41`). The sim refuses a canonical call above `MAX_OPERATION_CALL_BYTES = 4_096` (`crpg-sim/src/history.rs:74`, `crpg-sim/src/operation/registry.rs:212–216`), so the wire bound is **4,096 for the whole intent frame** (same frozen value as v1–v4 `MAX_INTENT_FRAME_BYTES`, `protocol.rs:55–58`; keeping existing frame-cap tests unchanged) and **`MAX_OPERATION_BODY_BYTES = 4_047 = 4_096 − 49`** for the `Operation` body after the body tag, where 49 is the worst-case header/tag: version 1 + epoch 16 + lane 1 + max varint `seq` 10 + max varint `observed_tick` 10 + max varint `actor` 10 + body tag 1. Any operation body over 4,047 is `CodecError::LimitExceeded`; a frame over 4,096 is `FrameTooLarge` first, as in v4 (`codec_v4.rs:223–226`). The wire encoding is postcard, not canonical JSON, so a call can still exceed the sim's 4,096 canonical-JSON bound after decode; that is a legitimate step-2 `CallTooLarge` refusal (A1.3), mapped by F0h. Choosing the sim's 4,096 rather than 65,536 means no accepted frame carries bytes the sim can never journal (A1.6 `HistoryEvent::Operation` retains at most 4,096 bytes; `crpg-sim/src/history.rs:74`), and F0h can size its capture class to the same bound (T195 Decision 2, `tasks/T195.md:733–742`).
7. **Operation result and refusals.** A new `DeltaOp::OperationResult` (tag 23) is the terminal result of an admitted v5 `Operation` intent: `epoch [u8;16]`, `lane u8` (must be 0; echo checked `WrongDirection` as `Receipt` is, `codec_v3.rs:834–850,965–979`), `seq u64` (`SEQ_FIRST..=SEQ_LAST`), `processed_tick u64`, `outcome`: tag 0 `Applied`, tag 1 `Refused` with code u8 1..=11, a reason flag and optional reason. Fixed codes and A1.3 steps:
   | Wire code (byte) | Wire name | `step()` | Source |
   |---|---|---|---|
   | 1 | `BadOperationId` | 1 | `OperationRefusal::BadOperationId` |
   | 2 | `UnknownOperation` | 1 | `OperationRefusal::UnknownOperation` |
   | 3 | `Arguments` | 2 | `OperationRefusal::Arguments(_)` (no `SignatureError` detail) |
   | 4 | `CallTooLarge` | 2 | `OperationRefusal::CallTooLarge` |
   | 5 | `Target` | 2 | `OperationRefusal::Target`, or F0h's unresolvable target |
   | 6 | `Authority` | 3 | F0h only: peer does not control actor, or actor `NetId` maps to no entity (T195 `:685–690`) |
   | 7 | `Precondition` | 4 | `Precondition(HandlerRefusal::Combat(_))` → no reason; `Precondition(Rule(r))` → reason `r` |
   | 8 | `Run` | 5 | `Run(HandlerRefusal::Combat(_))` → no reason; `Run(Rule(r))` → reason `r` |
   | 9 | `Budget` | 5 | `OperationRefusal::Budget` or `Run(HandlerRefusal::Budget)` |
   | 10 | `NotAllowedChange` | 6 | `NotAllowedChange { .. }` (store not carried) |
   | 11 | `Commit` | 7 | `Commit(_)` (history error not carried) |
   Step 3 is named `Authority` on the wire (and `Authority` in F0h's host rejection), matching A1.3's word; it carries no sub-reason and never says whether an actor exists, is controlled elsewhere, or is hidden. `OperationRefusal::step()` already reports 1,2,4,5,6,7 (`crpg-sim/src/operation/mod.rs:148–159`); this enum's `step()` is the same mapping plus 3. `ReasonId` is a length-prefixed string 1..=64 bytes in A1.1's namespaced-id grammar (`<part>.<part>`, parts 1..=32 ASCII `a-z0-9_` starting with a letter; examples `rest.in_encounter`, `campaign.unknown_area`); it is present only for codes 7 and 8 and only from `HandlerRefusal::Rule`. The encoder rejects a reason on another code or a malformed `ReasonId` as `Malformed`; the decoder rejects an invalid reason string as `Malformed` and an over-long one as `LimitExceeded`. **A refusal carries nothing else**: no `CombatError` text/payload (which can name `EntityId`s, stats or Ulids; `crates/crpg-sim/src/combat/error.rs:13–113`), no `SignatureError` pointer, no `Store`, no `HistoryError`, no argument echo, no entity/placement name or side.
8. **Retry and duplicate rules (host policy, stated for the contract).** v5 reuses lane 0's existing stop-and-wait stream and retry cache (`protocol.rs:41–52`; `crates/crpg-net/AGENTS.md:79–89`): a client sends one `Operation`/control/preview intent per `seq`; the host retains the terminal message (existing `Receipt` for controls and for pre-entry/transport refusals; `OperationResult` for an operation that reached A1.3; `PreviewAnswer` for a preview) keyed by `(peer, lane 0, seq)` together with the canonical `codec_v5::encode_intent` bytes. A retry with identical canonical bytes returns the retained terminal message and executes/rolls/journals nothing again, so an operation is applied at most once per `(epoch, lane, seq)`. The same `(epoch, lane, seq)` with different canonical bytes is `SeqConflict`; a non-retained lower seq is `StaleSeq`; a gap is `SeqGap`; exhausted sequence is `SeqExhausted` (existing codes; no new transport code). A preview retry returns the retained `PreviewAnswer`; preview never journals or changes state either way. `OperationResult` has no separate idempotency key; `(epoch, lane, seq)` is the identity, like `Receipt`. All of this is F0h; the net crate provides canonical re-encoding for it (and tests it).
9. **Offers.** A5/AT8/R1 F6 need the client to receive what it may submit, so v5 adds `DeltaOp::Offers` (tag 24) carrying one `OfferPage`; `Offer` is `{ actor: NetId, call: OperationCall }` (id, optional target `NetId`, args — the same call shape as the intent). I read A1.10's "ids and targets" (`:746–748`) as the offered operations including their arguments: `combat.use_ability` needs its `ability` argument (`crpg-sim/src/operation/builtins.rs:33–86`) and `rest.take` its `RestId` (`:36,151–156`), so id+target alone cannot instantiate today's options; this is Open Question 2. Filters (`offers_v5`): an offer row is included only if `granted`, its actor is in the seat's control list and resolves through the seat's `InterestView::net_id` (`interest.rs:207–213`), and its optional target also resolves (`None` or `Some` on a hidden/foreign/retired key drops the whole offer). `MAX_OFFERS = 4,096` equals `MAX_LEGAL_ACTIONS` (`crates/crpg-sim/src/combat/definition.rs:25`); no truncation — over limit is an error/host fault. Pages hold at most `MAX_OFFERS_PER_PAGE = 16` offers and at most `MAX_OFFER_PAGES = 256` pages; 16 is derived from the frame: one offer ≤ `10` (actor varint) + `4,046` (call) = 4,056 bytes; 16 × 4,056 + page header (≤17) = 64,913 ≤ `MAX_FRAME_OP_BYTES_V3 = 65,512` (`protocol_v3.rs:118–120`), so a page always fits a delta frame with its header and `frame_spans` can place it. A generation number (u64, ≥1, incremented by the filter on each changed emission) identifies all pages; `page` is 0-based and `pages` 1..=256 with `page < pages`; an empty list is one page with zero offers. Pages are emitted in order 0..pages; F0h sends them with `frame_spans`.
10. **Declared facts.** `DeltaOp::DeclaredFacts { facts: Option<Vec<DeclaredFact>> }` (tag 25): a complete image of the replicated campaign/area variables this seat is granted (A1.10 `:751–753`; A2.7 `:923–926`). `DeclaredFact { name: String (1..=128 bytes UTF-8), scope: DeclaredScope (0 Campaign, 1 Area), value: WireValue }`; the list is sorted ascending by `(scope, name)` and must be strictly increasing (duplicates/non-ascending are `Malformed`). `None` (flag 0) is withheld/forget; `Some` with zero entries is a disclosed empty set, distinct from withheld (v3 rule, `facts_v3.rs:9–10`; `protocol_v3.rs:387–400`). `MAX_DECLARED_FACTS = 256`: the v1 universal wire collection bound (`protocol.rs:72–73`), keeps a typical complete image inside one op, and, like v3 families, an over-limit (or any value over the value bounds) image is **withheld whole, never truncated** (`facts_v3.rs:345–371`). Per-seat grant: each `DeclaredFactRow` has `granted: bool`; ungranted rows never reach bytes. Name bound 128 matches the data identifier bound (`action_signatures.rs:39`).
11. **Presentation tables.** To keep per-entity disclosure and stay inside frame limits like v3's per-entity `EntityFacts` (`protocol_v3.rs:849–855`), v5 carries one op per row: `DeltaOp::Presentation { entity: NetId, row: Option<EntityPresentation> }` (tag 26; `row: None` withdraws/forgets that entity's presentation) and `DeltaOp::AbilityPresentation { ability: Ulid, name: Option<String> }` (tag 27; `name: None` withdraws the label). Types are typed, bounded structs, not maps (A1.10 `:754–755`; R2 S6): `EntityPresentation { name: String, side: String }` from `Presentation::combatant` (`crates/crpg-game/src/presentation.rs:87–93`) and `AbilityPresentation { ability: Ulid, name: String }` from `Presentation::abilities` (`:95–97`). Each text is ≤ `MAX_PRESENTATION_TEXT_BYTES = 256` UTF-8 bytes, the existing v1 wire string bound (`protocol.rs:75–80`); a longer or ungranted row is withheld (never truncated). A seat has at most `MAX_PRESENTATION_ENTITIES = 1024` entity rows and `MAX_PRESENTATION_ABILITIES = 1024` ability rows, matching `MAX_VISIBLE_ENTITIES` / `MAX_GRANT_IDENTITIES` (`host.rs:90–92`); host input above that is an error. `presentation_v5` resolves entities only through the seat's `InterestView` and requires `granted` (which F0h sets from `EntityDisclosure.present`, `host.rs:178–201`); abilities require their own `granted` (F0h sets it from `DisclosureGrants.abilities`, `host.rs:205–213`). Splitting one row per op is what lets the 1,024-row case travel in several delta frames via `frame_spans` without a paging protocol; a client replica applies rows in frame order (F0m-3). Whether abilities belong per entity or in this global label table is Open Question 3; A3.1's `Presentation` is global.
12. **Odds preview.** To keep AT20's "one operation variant" exact, a preview request is the same `Operation` intent with `mode = 1` (Preview) and the same header/`seq`; it names the operation (`id`, target, arguments). `mode = 0` applies. The answer is `DeltaOp::PreviewAnswer` (tag 28): `epoch [u8;16]`, `request_seq u64` (`SEQ_FIRST..=SEQ_LAST`), and `outcome`: tag 0 `Odds(ActionPreviewWire)` or tag 1 `Refused(PreviewRefusal)`. `ActionPreviewWire` mirrors `ActionPreview` (`crpg-sim/src/preview/mod.rs:77–100`): `attack_space: PreviewCountWire`, `outcomes: Vec<OutcomeOddsWire>` (≤ `MAX_PREVIEW_OUTCOMES = 512` = `MAX_OUTCOME_BANDS + MAX_NATURAL_RULES`, `crpg-data/src/combat.rs:33–35`); each row has `outcome: OutcomeWire` (tags 0..=4 matching `Outcome`: CriticalSuccess, Success, Failure, CriticalFailure, Custom(u8), `crpg-rules/src/resolution.rs:37–48`), `count`, `natural`, `damage_space`, `damage: Vec<(u32, PreviewCountWire)>` (≤ `MAX_PREVIEW_DAMAGE_ENTRIES = 1024`; strictly ascending damage and draws not `"0"`; the sim builds it sorted and nonzero, `preview/mod.rs:264–285`). `PreviewCountWire` is the canonical decimal string (no leading zeros except `"0"`), because sim exposes big `PreviewCount` only as `to_u64`/`to_u128`/`Display` (`preview/count.rs:27–56,208–230`); bound `MAX_PREVIEW_COUNT_DIGITS = 6,145` = digits of the worst `MAX_DIE_SIDES^MAX_DICE_COUNT` (`10^6^1024 = 10^6144`; `crpg-rules/src/lib.rs:66–68`, `crpg-data/src/combat.rs:37`), a conservative cap far above any preview inside `MAX_PREVIEW_COST = 16,777,216` (`combat.rs:501`). `PreviewRefusal`: tags 0 `Disabled` (ruleset preview absent/`never`; F0h maps `PreviewRules::from_wire` `None`, `preview/mod.rs:56–74`), 1 `Rejected` (a sim `PreviewError::Rejected(CombatError)` **collapsed to no detail** — no combat-error payload or text), 2 `TooLarge { part: PreviewPartWire, cost: Option<u64>, limit: u64 }` mirroring `PreviewError::TooLarge` (`preview/mod.rs:105–132`), 3 `Unrepresentable` (sim returned `Odds` but the full answer exceeds these list caps or `MAX_FRAME_OP_BYTES_V3`; the host sends this fixed code instead of changing or truncating the odds). Host sends an answer only when preview is enabled, actor is controlled and target is disclosed/visible; a preview never journals and changes no state (AT32; `preview_action` takes `&World`, `preview/mod.rs:305–312`). Wire `PreviewCountWire` caps/`OutcomeWire`/damage order are checked by `protocol_v5::check_preview` in encode and decode in the same order.
13. **Disclosure principle (H-filter).** Everything omitted is absent bytes, never zero/empty placeholders (v3 rule). Net-owned filters (`offers_v5`, `facts_v5`, `presentation_v5`) enforce every grant/visibility fact they can with the seat's `InterestView` and per-row `granted` flags; anything depending on world, registry, ruleset or definitions is explicitly F0h's duty and is listed in the disclosure table below. The user reviews the table (H-filter; Open Question 1).
14. **Decoder hostility and non-canonical bytes.** Decode order is contract, as v4 (`codec_v4.rs:21–26`): whole-frame cap, version, header fields in order, count bounds before any vector grows (push, never reserve from an untrusted count), each string length before its body, each value cap while read, trailing-byte `Malformed`; encode validates lane/seq/counts then fields then frame cap and returns no partial bytes. Enum tags are explicit `u8` matches (`UnknownMessage` for an unknown tag/mode/code), never serde-derived; `postcard` non-minimal varints are accepted exactly as v1–v4 do (the sole `check_corruption` allowance, `AGENTS.md:268–272`; `tests/support/hostile.rs:205`), canonical re-encoding is always minimal, so a decoded value re-encodes to canonical bytes that decode to the same value. All new server-facing/f client-facing decoders get their `Wire` rows in the hostile suites in the part that adds them (Reading 20; `AGENTS.md:258–272`).
15. **Offers/presentation pending frames.** `frame_spans` in v5 mirrors v4 (`codec_v4.rs:375–396`) over the full v5 `DeltaOp`, using the same 24-byte header bound and `MAX_FRAME_OP_BYTES_V3`.
16. **No byte moves.** Every v1–v4 `src` file is untouched except `codec_v4.rs`'s two visibility tokens (`extend_op`, `take_op` become `pub(crate)` with no behaviour change) and `lib.rs` (`pub mod` lines + doc). Every golden (`crates/crpg-testkit/goldens`, `crates/crpg-sim/tests/goldens`), save, `authority_hash`, replay and CLI golden is untouched; no golden file is added. Existing test edits are limited to the hostile-suite `Wire` rows/fields/fixtures and pinned counts named in each part; every other existing test is byte-identical (a failure is stop-and-report, never weakening).
17. **Documentation.** Each part extends `docs/architecture/crpg-net.md` ("Protocol v5") and `crates/crpg-net/AGENTS.md` (known traps: wrapped v4 ops only via `codec_v4::extend_op`/`take_op`; tags 0..=2 closed; `OperationCall` shape only, step 1/2 in sim; refusal carries only code + `ReasonId`; no new dependency; per-seat filter modules never mint/read authority; `DeclaredFacts`/`Presentation` withheld like v3).

## Shared interface

All new items are in `crpg_net` and re-exported only by module path; no existing public item changes.

```rust
// crates/crpg-net/src/protocol_v5.rs
pub use crate::protocol::{NetId, SessionEpoch};
pub use crate::protocol_v3::EncounterMode;
pub const PROTOCOL_VERSION: u8 = 5;
pub const INTENT_TAG_PAUSE: u8 = 3;        // equal v3/v4 tag and bytes
pub const INTENT_TAG_UNPAUSE: u8 = 4;
pub const INTENT_TAG_REQUEST_MODE: u8 = 5;
pub const INTENT_TAG_DECLARE_MOVE: u8 = 6;
pub const INTENT_TAG_OPERATION: u8 = 7;
pub const DELTA_TAG_OPERATION_RESULT: u8 = 23;
pub const DELTA_TAG_OFFERS: u8 = 24;
pub const DELTA_TAG_DECLARED_FACTS: u8 = 25;
pub const DELTA_TAG_PRESENTATION: u8 = 26;
pub const DELTA_TAG_ABILITY_PRESENTATION: u8 = 27;
pub const DELTA_TAG_PREVIEW_ANSWER: u8 = 28;

pub const MAX_INTENT_HEADER_BYTES: usize = 49;      // worst case, version..body tag
pub const MAX_OPERATION_BODY_BYTES: usize = 4_047;  // 4,096 - 49
pub const MAX_OPERATION_ID_BYTES: usize = 64;
pub const MAX_OPERATION_ARGS: usize = 32;
pub const MAX_OPERATION_ARG_NAME_BYTES: usize = 128;
pub const MAX_VALUE_DEPTH: usize = 32;
pub const MAX_VALUE_NODES: usize = 4_096;
pub const MAX_VALUE_STRING_BYTES: usize = 4_096;
pub const MAX_DECLARED_FACTS: usize = 256;
pub const MAX_DECLARED_FACT_NAME_BYTES: usize = 128;
pub const MAX_OFFERS: usize = 4_096;
pub const MAX_OFFERS_PER_PAGE: usize = 16;
pub const MAX_OFFER_PAGES: usize = 256;
pub const MAX_PRESENTATION_TEXT_BYTES: usize = 256;
pub const MAX_PRESENTATION_ENTITIES: usize = 1_024;
pub const MAX_PRESENTATION_ABILITIES: usize = 1_024;
pub const MAX_PREVIEW_OUTCOMES: usize = 512;
pub const MAX_PREVIEW_DAMAGE_ENTRIES: usize = 1_024;
pub const MAX_PREVIEW_COUNT_DIGITS: usize = 6_145;
pub const MAX_REASON_ID_BYTES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WireValue {
    Bool(bool), Integer(i64), Unsigned(u64), Fixed(i32), Text(String),
    ObjectRef(crpg_core::Ulid), List(Vec<WireValue>),
    Map(std::collections::BTreeMap<String, WireValue>),
} // wire tags 0..=7 in that order
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationMode { Apply /* 0 */, Preview /* 1 */ }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationCall {
    pub id: String,
    pub target: Option<NetId>,
    pub args: std::collections::BTreeMap<String, WireValue>,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationIntent { pub mode: OperationMode, pub call: OperationCall }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntentBody {
    Pause,                                      // tag 3
    Unpause,                                    // tag 4
    RequestMode { mode: EncounterMode },        // tag 5
    DeclareMove { destination: crate::protocol_v4::Point }, // tag 6
    Operation(OperationIntent),                 // tag 7
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IntentFrame { pub epoch: [u8;16], pub lane: u8, pub seq: u64,
    pub observed_tick: u64, pub actor: NetId, pub body: IntentBody }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaFrame { pub lane: u8, pub server_tick: u64, pub event_seq: u64,
    pub ops: Vec<DeltaOp> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeltaOp {
    V4(crate::protocol_v4::DeltaOp),            // tags 0..=22, v4 bytes
    OperationResult(OperationResult),           // tag 23
    Offers(OfferPage),                          // tag 24
    DeclaredFacts { facts: Option<Vec<DeclaredFact>> }, // tag 25
    Presentation { entity: NetId, row: Option<EntityPresentation> }, // tag 26
    AbilityPresentation { ability: crpg_core::Ulid, name: Option<String> }, // tag 27
    PreviewAnswer(PreviewAnswer),               // tag 28
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationRefusalCode { BadOperationId, UnknownOperation, Arguments,
    CallTooLarge, Target, Authority, Precondition, Run, Budget, NotAllowedChange,
    Commit } // wire bytes 1..=11 in this order; impl fn step(self)->u8; as_u8; from_u8
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReasonId(String); // grammar of A1.1 namespaced id, 1..=64 bytes; as_str/new
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationResult { pub epoch: [u8;16], pub lane: u8, pub seq: u64,
    pub processed_tick: u64, pub outcome: OperationOutcome }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationOutcome { Applied, Refused(OperationRefusal) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationRefusal { pub code: OperationRefusalCode, pub reason: Option<ReasonId> }

// per-seat tables (T203b..d); each lives in its own module
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferPage { pub generation: u64, pub page: u16, pub pages: u16,
    pub offers: Vec<Offer> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer { pub actor: NetId, pub call: OperationCall }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredScope { Campaign /* 0 */, Area /* 1 */ }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredFact { pub name: String, pub scope: DeclaredScope, pub value: WireValue }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityPresentation { pub name: String, pub side: String }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewAnswer { pub epoch: [u8;16], pub request_seq: u64,
    pub outcome: PreviewOutcome }
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewOutcome { Odds(ActionPreviewWire), Refused(PreviewRefusal) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionPreviewWire { pub attack_space: PreviewCountWire,
    pub outcomes: Vec<OutcomeOddsWire> }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutcomeOddsWire { pub outcome: OutcomeWire, pub count: PreviewCountWire,
    pub natural: PreviewCountWire, pub damage_space: PreviewCountWire,
    pub damage: Vec<(u32, PreviewCountWire)> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutcomeWire { CriticalSuccess /*0*/, Success /*1*/, Failure /*2*/,
    CriticalFailure /*3*/, Custom(u8) /*4 then u8*/ }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewCountWire(String); // canonical decimal, 1..=6145 ASCII digits
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewRefusal { Disabled, Rejected,
    TooLarge { part: PreviewPartWire, cost: Option<u64>, limit: u64 },
    Unrepresentable } // tags 0..=3
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewPartWire { Actor /*0*/, Opposing /*1*/, Attack /*2*/,
    Damage(OutcomeWire) /*3 then OutcomeWire*/ }
```

Exact wire layouts (after the tag byte unless stated; every `Option` is a postcard bool flag `0`/`1`):

- **Intent frame**: `version(5), epoch[16], lane(0), seq varint, observed_tick varint, actor varint, body tag`, then:
  - tags 3,4: nothing; tag 5: `mode u8` (`EncounterMode::from_u8`, unknown `UnknownMessage`); tag 6: `Point` (3 zigzag `i32`, reused from `codec_v4.rs:152–171`); tag 7: `mode u8` (0/1, else `UnknownMessage`), `id` (varint len 1..=64 + UTF-8 bytes), `target` (Option<NetId>), `args` (varint count ≤32; for each ascending key: varint len 1..=128 + UTF-8, then `WireValue`).
  - `WireValue`: tag u8 0..=7; 0 `bool`; 1 zigzag `i64`; 2 varint `u64`; 3 zigzag `i32`; 4 varint len ≤4096 + UTF-8; 5 ULID text (varint len + canonical 26-byte text, `take_ulid`); 6 list (varint count, entries `WireValue`); 7 map (varint count, each key string ≤4096 bytes then `WireValue`; keys strictly ascending bytewise).
- **Delta frame**: `version(5), lane(0), server_tick varint, event_seq varint, op_count varint (≤256)`, then ops: tag 0..=22 through `codec_v4::take_op`/`extend_op` wrapped `V4`; tag 23 `OperationResult { epoch[16], lane u8 (=0), seq varint, processed_tick varint, outcome tag (0 Applied | 1 Refused + code u8 1..=11 + reason flag + optional ReasonId string) }`; tag 24 `OfferPage { generation varint, page varint(u16), pages varint(u16), count varint (≤16), entries: actor varint + OperationCall identical to the intent body }`; tag 25 `DeclaredFacts { flag; if 1: count varint ≤256 + entries sorted (scope u8 0/1, name varint len 1..=128 + text, value) }`; tag 26 `Presentation { entity varint nonzero, flag; if 1: name string, side string }`; tag 27 `AbilityPresentation { ability ULID text, flag; if 1: name string }`; tag 28 `PreviewAnswer { epoch[16], request_seq varint, outcome tag; 0: attack_space count-string, outcomes varint ≤512 + each (outcome label, count, natural, damage_space, damage count varint ≤1024 + (u32 varint, draws)); 1: refusal tag 0 Disabled | 1 Rejected | 2 TooLarge + part tag + OutcomeWire if Damage + cost flag + u64 + limit | 3 Unrepresentable }`.
- **Strings**: every `EntityPresentation`/`AbilityPresentation` string is varint len ≤256 + UTF-8. `PreviewCountWire` is varint len 1..=6,145 + ASCII bytes, no leading zero unless exactly `"0"`; otherwise `Malformed`, over length `LimitExceeded`. `ReasonId` invalid grammar `Malformed`.

Codec API (`src/codec_v5.rs`): `pub use crate::codec::CodecError;` `pub fn encode_intent(&IntentFrame)->Result<Vec<u8>,CodecError>`, `decode_intent(&[u8])->Result<IntentFrame,CodecError>`, `encode_delta(&DeltaFrame)`, `decode_delta(&[u8])`, `pub fn frame_spans(&[DeltaOp])->Result<Vec<Range<usize>>,CodecError>`, and public check helpers called by encode/decode in one order: `check_call(&OperationCall)`, `check_value(&WireValue)`, `check_refusal(&OperationRefusal)`, `check_preview(&PreviewAnswer)`, `check_offer_page(&OfferPage)`, `check_declared_facts(&Option<Vec<DeclaredFact>>)`. Encode check order (v4's): lane `WrongDirection`, `seq` range `Malformed`, per-item checks (`LimitExceeded`/`Malformed`/`UnknownMessage`), frame cap `FrameTooLarge`; decode order: frame cap, empty `Malformed`, version `UnsupportedVersion`, epoch/lane (`WrongDirection`), seq (`Malformed`), observed_tick/actor, body tag, body (tag 7: mode, id, target, args; body consumed ≤`MAX_OPERATION_BODY_BYTES` else `LimitExceeded`), trailing `Malformed`.

Filter modules (exact public surface; all use `BTreeMap`, no `HashMap`):

```rust
// crates/crpg-net/src/offers_v5.rs (T203b)
pub struct OfferCall { pub id: String, pub target: Option<EntityKey>,
    pub args: BTreeMap<String, WireValue> }
pub struct OfferRow { pub actor: EntityKey, pub call: OfferCall, pub granted: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferError { WrongEpoch, InvalidOffer, TooManyOffers, GenerationExhausted }
pub struct OffersView { /* epoch: SessionEpoch, generation: u64, last: Option<Vec<Offer>> */ }
impl OffersView {
    pub fn new(epoch: SessionEpoch) -> Self;
    pub fn generation(&self) -> u64;
    pub fn project_page(&mut self, epoch: SessionEpoch, view: &InterestView,
        control: &[EntityKey], rows: &[OfferRow], resend: bool)
        -> Result<Vec<DeltaOp>, OfferError>;
}

// crates/crpg-net/src/facts_v5.rs (T203c)
pub struct DeclaredFactRow { pub name: String, pub scope: DeclaredScope,
    pub value: WireValue, pub granted: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeclaredFactError { WrongEpoch, DuplicateFact }
pub struct DeclaredFactsView { /* epoch, last: Option<Vec<DeclaredFact>> */ }
impl DeclaredFactsView {
    pub fn new(epoch: SessionEpoch) -> Self;
    pub fn project_page(&mut self, epoch: SessionEpoch, rows: &[DeclaredFactRow],
        resend: bool) -> Result<Option<DeltaOp>, DeclaredFactError>;
}

// crates/crpg-net/src/presentation_v5.rs (T203d)
pub struct PresentationRow { pub entity: EntityKey, pub name: String,
    pub side: String, pub granted: bool }
pub struct AbilityRow { pub ability: crpg_core::Ulid, pub name: String, pub granted: bool }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentationError { WrongEpoch, DuplicateEntity, DuplicateAbility,
    TooManyEntities, TooManyAbilities }
pub struct PresentationView { /* epoch, entities: BTreeMap<(EntityKey, NetId), EntityPresentation>,
    abilities: BTreeMap<Ulid, String> */ }
impl PresentationView {
    pub fn new(epoch: SessionEpoch) -> Self;
    pub fn project_page(&mut self, epoch: SessionEpoch, view: &InterestView,
        entities: &[PresentationRow], abilities: &[AbilityRow], resend: bool)
        -> Result<Vec<DeltaOp>, PresentationError>;
}
```

## T203a — protocol v5 core (`crpg-net`)
### Interface
- New `src/protocol_v5.rs` with every type/const in Shared interface except `OfferPage`/`Offer` (T203b), `DeclaredFact`/`DeclaredScope` (T203c), `EntityPresentation` (T203d), and `PreviewAnswer`/its types (T203e); `IntentFrame`, `IntentBody`, `DeltaFrame`, `DeltaOp` (with `V4` and `OperationResult` variants after this part), `WireValue`, `OperationMode`, `OperationCall`, `OperationIntent`, `OperationRefusalCode`, `ReasonId`, `OperationResult`, `OperationOutcome`, `OperationRefusal`, `check_value`, `check_call`, `check_refusal`, `OperationRefusalCode::{as_u8,from_u8,step}`.
- New `src/codec_v5.rs` for the intent and delta codecs; `codec_v4.rs:278,347` (`fn extend_op`, `fn take_op`) become `pub(crate)` (no other v4 token); `lib.rs` gains `pub mod protocol_v5; pub mod codec_v5;` and a doc sentence.
- `OperationRefusalCode` discriminants 1..=11 as the table in Reading 7; `step()` = 1,1,2,2,2,3,4,5,5,6,7. `ReasonId` validates A1.1 grammar and ≤64 bytes in `new`/decoding; `from_u8` 1..=11.
- Helpers private in `codec_v5.rs`: postcard `extend`/`take`/`take_varint_len`/`take_bounded_str`/`take_net_id`/`take_seq`/`take_ulid`/`check_ulid_text`/`take_mode` duplicated from `codec_v4.rs:52–146` (never shared mutably, the v2–v4 discipline), plus `take_point` re-export usage from `codec_v4::{extend_point,take_point}`? Those are `pub(crate)` already (`codec_v4.rs:153,162`), use them for `DeclareMove`.

### Behaviour
- **G-1 Version.** `PROTOCOL_VERSION == 5`; both v5 decoders return `UnsupportedVersion` for any first byte other than 5 (after the frame cap); v1–v4 decoders already return `UnsupportedVersion` for byte 5.
- **G-2 AT20 net half.** `IntentBody` has exactly five variants; a wildcard-free match over it lists `Pause`, `Unpause`, `RequestMode`, `DeclareMove`, `Operation`, and `Operation` is the only operation variant. Control tags 3..=6 encode to the v4 bytes with byte 0 changed to 5; tag 7 is `Operation`.
- **G-3 Wrapped deltas.** Every `DeltaOp::V4(op)` encodes to the v4 bytes of `op` preceded by the v5 frame/header and tag; tags 0..=22 are decoded only by `codec_v4::take_op`; tag 23 is `OperationResult`; tags 24..=255 are `UnknownMessage` until later parts.
- **G-4 Canonical identity.** For every valid value, `decode(encode(v)) == Ok(v)` and `encode(decode(bytes))` is the unique canonical encoding; non-minimal varints are accepted on decode and re-encode minimal (v1–v4 behaviour).
- **A-1 Intent shape.** Intent frame header identical to v4 (`protocol_v4.rs:78–91`) with version 5; decode order frame cap, version, epoch, lane (0 else `WrongDirection`), seq range, observed_tick, actor nonzero, body tag, fields, trailing. Unknown tags 0..=2 and 8..=255 are `UnknownMessage`; truncated fields `Malformed`.
- **A-2 Operation body and bound.** `mode` 0/1 else `UnknownMessage`; `id` len 0 -> `Malformed`, >64 -> `LimitExceeded`; target None or nonzero (0 varint `Malformed`); args count >32 `LimitExceeded`; names outside 1..=128 bytes `LimitExceeded`/`Malformed`; names must strictly ascend bytewise (`Malformed` otherwise); value limits checked while reading (depth >32, nodes >4096, string/key >4096 -> `LimitExceeded`); encoded body (mode through args) > `MAX_OPERATION_BODY_BYTES` -> `LimitExceeded`; whole frame ≤4,096 -> else first `FrameTooLarge`.
- **A-3 Values.** `WireValue` tags 0..=7; unknown tag `UnknownMessage`; integer/Fixed/Unsigned/Fixed exact widths; `Text`/key lengths checked before body; `ObjectRef` is a canonical 26-byte ULID text that parses; list/map counts bounded by remaining node budget before allocation (`Vec` grows by push); map keys strictly ascending and unique; total nodes per `OperationCall` ≤4096 counting each argument root and each nested value, not map keys (matching `action_signatures.rs:458–530`); depth root 1.
- **A-4 Result and refusal.** For an `OperationResult`: `lane != 0` -> `WrongDirection` on encode/decode (checked when read before seq? order: epoch, lane, seq, tick, outcome); `seq` outside `SEQ_FIRST..=SEQ_LAST` -> `Malformed`; outcome tag other than 0/1 -> `UnknownMessage`; refusal code 0/12..=255 -> `UnknownMessage`; reason flag true only allowed for codes Precondition(7)/Run(8), else `Malformed`; reason length >64 -> `LimitExceeded`, bad grammar/UTF-8 `Malformed`; a refusal with no reason encodes flag 0 and is valid for every code. No entity/name/Ulid/string field exists in the type beyond `ReasonId`.
- **A-5 Decoder hostility.** Truncation at any prefix -> `Malformed`; one trailing byte -> `Malformed`; unknown body/op tags -> `UnknownMessage`; over-long collection/string/body -> `LimitExceeded` (before allocation); oversize frame 4,097 -> `FrameTooLarge`; frame cap checked before version; over-long PEB varint that overflows -> `Malformed`; 10th-byte high bits -> `Malformed`.
- **A-6 Frame spans.** `frame_spans` runs every op's encode checks in order, then greedy splits at >256 ops or >`MAX_FRAME_OP_BYTES_V3` (65,512) bytes; contiguous ranges cover `0..len`; an op alone over 65,512 is an error from `encode_delta` (`FrameTooLarge`), not silently split; header max 24 bytes (`MAX_DELTA_HEADER_BYTES_V3`, `protocol_v3.rs:116–120`) means every span encodes within 65,536.

### Tests
Files `tests/v5_wire.rs` (implementer) and `tests/v5_wire_contract.rs` (second model, from this contract + Shared interface alone). Every byte oracle is hand-written from the layout (postcard: raw `u8`/`bool`, varint, zigzag), never from the codec; v3/v4 identities are differentials against the frozen codecs.

- **G1 `version_constants_and_gate`** (G-1, A-1). Input: `u = encode_intent(intent(Pause))`; expected `u[0] == 5`, `u == [5] ++ Z16 ++ [0,1,7,1,3]` (22 bytes), `decode_intent(&u) == Ok(frame)`; for `b in [0,1,2,3,4,0x81,0x82,0x91,0xA1,6,255]`, `decode_intent(&[b]) == Err(UnsupportedVersion)` (and same for `decode_delta`); `v1..v4` intent/delta decoders on `u` return `UnsupportedVersion`; `PROTOCOL_VERSION == 5`.
- **G2 `control_bytes_equal_v4`** (G-2). Input: each of `Pause`, `Unpause`, `RequestMode{mode}`, `DeclareMove{P(0,0,0)}`, `DeclareMove{P(65536,0,-131072)}`. Expected: v5 bytes with byte0=5 equal v4 bytes for the same body with byte0=4 (differential against `codec_v4::encode_intent`), and all decode back equal.
- **G3 `at20_intent_body_has_exactly_five_variants`** (G-2; AT20 net half). Input: a `match` with no wildcard over `IntentBody`: `Pause => 0, Unpause => 1, RequestMode{..} => 2, DeclareMove{..} => 3, Operation(_) => 4`; `Operation` appears once. Expected: compiles; every arm reachable; count of operation arms `== 1`.
- **G4 `closed_intent_tags`** (A-1). Input: for t in 0..=255 change the body tag byte at 21 of `intent(Pause)`. Expected: t=3 -> `Accepted(original)`, t=4 -> `Accepted(mutated)` (Unpause same len), t=5,6,7 -> `Malformed` (missing body), t=0,1,2,8..=255 -> `UnknownMessage`.
- **A1 `operation_literals_and_roundtrip`** (A-2, A-3). Input: `call(id "rest.take", target None, args {"rest": ObjectRef u(9)})`; expected body bytes `00` (Apply) ++ `0A` ("rest.take") ++ `00` (no target) ++ `01` (args) ++ `04` ++ `rest` ++ `05` (tag 5) ++ `1A` ++ ULID text of u(9) (26 bytes); exact intent frame with header `[5] ++ Z16 ++ [0,1,7,1] ++ [7]` == pinned literal; `decode_intent` equals frame. Second input `id "combat.use_ability", target Some(net(9)), args {"ability": ObjectRef u(9)}`: expected bytes and roundtrip.
- **A2 `operation_bound_and_call_shape`** (A-2). Input: calls of id lengths 1, 64, 65; args 0, 32, 33; arg name 128,129; target None/Some(net(1)); nested list at depth 32/33; nodes 4096/4097; text/key 4096/4097. Expected: accepted at each bound; 65/33/129/33/4097/4097 -> `LimitExceeded`; id len 0 -> `Malformed`; args unsorted pair `[("b",Bool),("a",Bool)]` -> `Malformed`; duplicate key -> `Malformed`; only id bytes grammar invalid (e.g. `"1bad"`, `"Bad.Id"`, `"no_dot"`, `"a b"`) are **accepted by the codec** and decoded (step 1 is not wire shape).
- **A3 `wire_value_literals`** (A-3). Input: each `WireValue`: `Bool(true)` `[00,01]`; `Integer(-2)` `[01,03]`; `Unsigned(300)` `[02,AC,02]`; `Fixed(-1)` `[03,01]`; `Text("hi")` `[04,02,68,69]`; `ObjectRef(u(1))` `[05,1A,<26 text>]`; `List([Bool(false)])` `[06,01,00,00]`; `Map({"a": Unsigned(1)})` `[07,01,01,61,02,01]`. Expected each list literal encodes/decodes; unknown tag 8 -> `UnknownMessage`; map keys `b,a` -> `Malformed`; `05` with 27-byte string -> `Malformed` (ULID length check still `MAX_WIRE_STRING_BYTES`, 26 canonical parse).
- **A4 `operation_body_maximum`** (A-2). Input: a call padded with a `Text` so its encoded body is exactly 4,047 bytes; one byte more. Expected: 4,047 decodes/encodes; 4,048 encode -> `LimitExceeded`; decode of a 4,096-frame with 4,048 body -> `LimitExceeded`; 4,097 bytes -> `FrameTooLarge` before version; a frame with a smaller header still rejects body 4,048.
- **A5 `operation_result_literals_and_refusals`** (A-4). Input `OperationResult { epoch: Z16, lane: 0, seq: 1, processed_tick: 41, outcome: Applied }` in a delta frame `[5,0,5,1,1, 23, Z16, 0,1,41,0]` (13+? literal pinned); expected exact literal and roundtrip. For each code byte 1..=11: `Refused(OperationRefusal { code, reason: None })` roundtrip and `code.step()` == `[1,1,2,2,2,3,4,5,5,6,7][code-1]`; codes 7,8 with `ReasonId("rest.in_encounter")` encode flag 1 + `0F` + text and roundtrip; reason on another code encode -> `Malformed`, decode -> `Malformed`; code 0/12/255 -> `UnknownMessage`; lane 1 -> `WrongDirection`; seq 0 or `u64::MAX` -> `Malformed`; reason >64 -> `LimitExceeded`; invalid reason `rest`, `Rest.take`, `a.b.c`, 65-byte -> `Malformed`/`LimitExceeded`; assert no bytes of `Refused` contain any entity id/name beyond epoch/lane/seq/tick/outcome (structural: fields are the type's).
- **A6 `delta_wrap_is_byte_identical_to_v4`** (G-3). Input: every v4 `DeltaOp` in `v4_wire.rs`'s fixtures (Health/Receipt/EntityEnter/Moved/Position), plus an empty delta. Expected: v5 frame bytes equal v4 frame bytes with byte0 changed 4→5 (differential), and `decode_delta` yields `DeltaOp::V4(op)` equal; empty delta `[5,0,5,1,0]`. Tags 24..=255 on a valid frame with byte at op tag -> `UnknownMessage` (after part b..e add their tags, each new tag is accepted only from its part; initially 24..=255).
- **A7 `delta_bounds_and_truncation`** (A-5). Input: `frame_spans` over 257 `V4(EntityEnter)` ops; over ops exceeding 65,512 bytes; each prefix of A1's frame and A5's frame; every trailing extra `[0,1,0xFF]`; a `V4` `Moved` with 65 points; a receipt with lane 1. Expected: 257 ops -> 2 spans (`0..256`, `256..257`); all spans encode ≤65,536; truncations/trailing/all-ones map `Malformed`; 65-point `Moved` `LimitExceeded`; receipt lane 1 `WrongDirection`; a 65,537-byte delta `FrameTooLarge` before version.
- **A8 `v5_does_not_touch_v1_to_v4`** (Reading 16; implementer only). Input: `include_str!` of `protocol.rs`, `protocol_v2.rs`, `protocol_v3.rs`, `protocol_v4.rs`, `codec.rs`, `codec_v2.rs`, `codec_v3.rs` plus `codec_v4.rs`. Expected: the first seven files equal base (no edit); `codec_v4.rs` differs only in `fn extend_op`→`pub(crate) fn extend_op` and `fn take_op`→`pub(crate) fn take_op` (diff stat two changed lines, no other text); no golden file under `crates/crpg-testkit/goldens` or `crates/crpg-sim/tests/goldens` changed.
- **Existing suites (edits required by `crpg-net/AGENTS.md:258–272`).**
  - `tests/malicious_client.rs`: `Wire::V5` in the enum and `WIRES: [Wire; 9]`; `first_byte` 5; `lane_at` 17; `lane` 0; `verdict` via `codec_v5::decode_intent/encode_intent`; one fixture `C5` (bytes `[5] ++ EPOCH ++ [0,1,41,7,3]`, `tag_at: 21`, built by `codec_v5::encode_intent` and hand-literal in `pinned`); fixture count 17→18; `tag_expected` arm `"C5"`: t=3 `Orig`, t=4 `Same`, t=0..=2 and 8..=255 `UnknownMessage`, t=5..=7 `Malformed`; tag matrix names add `"C5"`; `zero_ids_and_field_order` adds `"C5"` (seq at 18, actor at 20, tag at 21: seq 0/actor 0 `Malformed`, tag 0xFF `UnknownMessage`, controls accepted); `oversize_is_refused_first` keeps 4,096/4,097 (v5 cap is 4,096); pinned counts become: truncations `525` (+22), trailing `54` (+3), foreign cross `144` (18×8), W-12 `133_875` (+22×255), W-13 inputs `19_456`, accepted ≥ `4_608`. `downstream_frames_sent_up_are_refused` adds a v5 delta frame: `Wire::V5.verdict(&v5_delta) == Refused(Malformed)` or `WrongDirection`? A delta starts `[5,0,5,1,0]`; `decode_intent` reads epoch bytes 1..17, lane at 17 inside tail? expected pinned only if literal; add a case that a v5 `DeltaFrame` with 16-byte epoch-free bytes cannot be an intent; the exact code is computed by the hand oracle (not asserted by encoder). (Design: keep this test if it is unambiguous; otherwise the existing per-wire `foreign_lanes`/`truncation` cover V5.)
  - `tests/hostile_delta.rs`: `Wire::V5`; `WIRES: [Wire; 5]`; `encode_d`/`encode_r` V5 arms wrap `DeltaOp::V4`; fixtures `D5` and `R5` with literals `d_literal(5)`/`r_literal(5)` (byte equality with v4 because v5 wraps tags 0..=22); pinned count 8→10; `op_tag_expected` adds `"D5"` with v5 tags: `0..=4 | 14 | 16 | 17 | 18 => Accepted(mutated)`, `15 => UnknownMessage`, `5..=13 | 19..=23..=28` (current parts: add 23..=28 as later parts land; after T203e all 23..=28 `Malformed`) and `29..=255 => UnknownMessage`; tag matrix names add `"D5"`; seeded epoch list adds `"R5"`; counts become: truncation `200`, trailing `30`, cross `40`, W-12 `200 * 255 = 51_000`, W-13 inputs `9_984`, accepted ≥ `1_280`.
  - `tests/hostile_delta_ops.rs`: `Wire::V5`; `WIRES: [Wire; 5]`; `verdict` via `codec_v5::decode_delta/encode_delta`; after T203e, fixtures named `L5` (OperationResult refused code 6), `O5` (Offers page with one offer), `F5` (DeclaredFacts Some with one fact), `A5` (Presentation Some), `B5` (AbilityPresentation Some), `P5` (PreviewAnswer Odds with one outcome) with hand literals in `pinned`, plus new tests in the file (not a separate file) named for the rows below: `v5_operation_result_fields`, `v5_offer_page_fields`, `v5_declared_facts_fields`, `v5_presentation_fields`, `v5_preview_fields` (each is a `Row` table over its fixture: truncation everywhere `Malformed`; trailing `Malformed`; unknown enum tags `UnknownMessage`; over-count/over-string `LimitExceeded`; zero NetId/seq `Malformed`; same re-encode `Same`); update `fixtures_are_pinned` count and WB10/WB11 totals from the new fixture sum (the contract's literal lengths in shared interface make the sum exact; assert `total * 255 == 87_465 + 255 * sum(new)`? No — replace the literal with the computed sum at implementation time and pin the integer in the contract test). `v4_movement`/`v4_wire`/`v3_*` unchanged.
  - `tests/v4_wire.rs`, `v4_wire_contract.rs`, `v4_movement*`, all v3/v2/v1 suites, goldens: **unedited**. `v5` codecs are the only new decoders; their Wire rows are the three above.

### Owns
- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/codec_v4.rs (two tokens)
- crates/crpg-net/src/lib.rs
- crates/crpg-net/tests/v5_wire.rs
- crates/crpg-net/tests/v5_wire_contract.rs
- crates/crpg-net/tests/malicious_client.rs
- crates/crpg-net/tests/hostile_delta.rs
- crates/crpg-net/tests/hostile_delta_ops.rs
- docs/architecture/crpg-net.md
- crates/crpg-net/AGENTS.md

## T203b — offered operations (`crpg-net`)
### Interface
- `protocol_v5`: `OfferPage { generation: u64, page: u16, pages: u16, offers: Vec<Offer> }`, `Offer { actor: NetId, call: OperationCall }`, `DELTA_TAG_OFFERS=24`, `MAX_OFFERS=4_096`, `MAX_OFFERS_PER_PAGE=16`, `MAX_OFFER_PAGES=256`, `check_offer(&Offer)`, `check_offer_page(&OfferPage)`.
- `codec_v5`: tag 24 arm; `frame_spans` already includes it.
- New `src/offers_v5.rs`: types/signatures in Shared interface + `OfferCall`. `Offer` / `OperationCall` conversion is private.

### Behaviour
- **B-1 Wire shape and limits.** `OfferPage`: generation any u64; `pages` 1..=256 (`0` -> `Malformed`, >256 `LimitExceeded`), `page < pages` (`>=` -> `Malformed`), `offers.len() <= 16` >16 `LimitExceeded`; each `Offer`: actor nonzero, then `OperationCall` with the same checks/bounds as the intent's call (id 1..=64, target Option nonzero, args ≤32 sorted, values bounded) and encoded call ≤`MAX_OPERATION_CALL_BYTES = 4_046` (the intent's `MAX_OPERATION_BODY_BYTES` minus `mode`); page total encoded bytes ≤`MAX_FRAME_OP_BYTES_V3` is guaranteed by 16 × (10 + 4,046) + 17 = 64,913 and checked by the encoder (`FrameTooLarge` if a page alone cannot fit). Empty offers is one page (`pages=1, page=0, count=0`).
- **B-2 Visibility filter.** `OffersView::project_page(epoch, view, control, rows, resend)`: `epoch != self.epoch` or `view.epoch() != epoch` -> `OfferError::WrongEpoch` (unchanged state). For each row in input order: skip `!granted`; require `control.contains(actor)` and `view.net_id(actor)` Some; if `target` Some require `view.net_id(target)` Some; otherwise drop the whole row. Resolve to `Offer { actor: NetId, call: { id, target: Option<NetId>, args } }`. Validate each kept call with `check_call`; any invalid id/arg/target byte bound -> `InvalidOffer` (no state change). If kept > `MAX_OFFERS` -> `TooManyOffers` (no state change).
- **B-3 Pagination and generations.** The filtered ordered list is the new desired list. If equal to `self.last` and `!resend`, return `Ok(vec![])` with **no generation change** (hidden/ungranted rows changing cannot reach bytes). Otherwise bump generation (starting at 1; overflow `GenerationExhausted`) and emit `DeltaOp::Offers(OfferPage)` for pages `0..pages` in order, `pages = max(1, ceil(kept.len()/16))`, chunks of 16 in kept order; store desired as last. A first call with no rows emits one empty page generation 1.
- **B-4 Error atomicity.** Every `Err` leaves `last` and `generation` unchanged.
- **B-5 Disclosure.** Hidden target/actor rows, ungranted rows, and changes to them produce no bytes; a changed granted row changes bytes; `resend` re-emits the same generation? No: `resend` emits the current desired pages with a **new generation** (a fresh complete list) and updates last; test checks. (Open: could reuse generation; pick new generation.)

### Tests
Files `tests/v5_offers.rs` and `tests/v5_offers_contract.rs`. Fixture: `view` from `InterestView::new(epoch())` with two visible keys `ek(1), ek(2)` (NetIds 1,2) and one never-disclosed key `ek(3)` (the test uses `project_delta` with rows for ek1/ek2, so `net_id(ek3)==None`); `control=[ek1]`.
- **B1 `offer_page_literal_and_bounds`** (B-1). Input: `OfferPage { generation:1, page:0, pages:1, offers:[Offer{net(1), call("combat.end_turn", None, {})}] }`; wire bytes pinned in v5_wire-style literal (`tag24, gen1, page0, pages1, count1, actor1, id len 13 "combat.end_turn", target 0, args 0`). Expected roundtrip; pages 0 -> `Malformed`; page==pages -> `Malformed`; pages 257 -> `LimitExceeded`; 17 offers -> `LimitExceeded`; call id 65 -> `LimitExceeded`; unsorted args -> `Malformed`; target 0 -> `Malformed`.
- **B2 `uncontrolled_or_hidden_offer_absent`** (B-2). Input: rows `[row(ek1,"rest.take",None,granted=true), row(ek2,...granted=true), row(ek1,target Some(ek3),true), row(ek1,granted=false), row(ek1,"combat.use_ability",Some(ek2),true)]`. Expected: only rows 1 and 5 become offers with `actor=net(1)`, targets None/Some(net(2)); pages emitted with 2 offers. Hidden target row count 0.
- **B3 `hidden_inputs_move_no_bytes`** (B-5). Input: first projection with rows A; then mutate only `row(ek2)` actor/args/name, add a row targeting `ek3`, change an ungranted row's args, and project again (`resend=false`). Expected: second `Vec<DeltaOp>` is empty and `generation()` unchanged; toggling a visible target's grant true→false then true yields one changed emission each and bytes differ; controlled rows with a renamed visible target key `ek3` never chosen (views).
- **B4 `pages_fit_and_generation`** (B-3). Input: 17 granted offers (distinct ids or targets) -> 2 `Offers` ops pages 0/1 with 16+1, same generation 1, each page encodes in one frame via `frame_spans` (one span per page if alone; total ≤2 frames); next call unchanged -> `Ok(vec![])`, generation still 1; `resend=true` -> 2 pages with generation 2 equal offers; 4,096 offers -> 256 pages pages==256 generation 3? (test with 4096 tiny offers ensures 256 pages and each page ≤16).
- **B5 `offer_errors_are_atomic`** (B-4). Input: WrongEpoch (other_epoch), 4097 granted offers (`TooManyOffers`; build 4097 rows with repeated distinct ids? >MAX_LEGAL=4096; row count 4097), invalid id 65 bytes (`InvalidOffer`), invalid value depth 33 (`InvalidOffer`). Expected: each returns the variant; `generation()` and a subsequent valid projection equal the pre-error test's generation/bytes.

### Owns
- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/offers_v5.rs
- crates/crpg-net/src/lib.rs
- crates/crpg-net/tests/v5_offers.rs
- crates/crpg-net/tests/v5_offers_contract.rs
- crates/crpg-net/tests/hostile_delta_ops.rs
- docs/architecture/crpg-net.md
- crates/crpg-net/AGENTS.md

## T203c — declared facts (`crpg-net`)
### Interface
- `protocol_v5`: `DeclaredScope`, `DeclaredFact`, `DELTA_TAG_DECLARED_FACTS=25`, `MAX_DECLARED_FACTS=256`, `MAX_DECLARED_FACT_NAME_BYTES=128`, `check_declared_facts`.
- `codec_v5`: tag 25 arm.
- New `src/facts_v5.rs`: types/signatures in Shared interface.

### Behaviour
- **C-1 Wire shape.** `DeclaredFacts { facts: Option<Vec<DeclaredFact>> }`: flag 0 -> `None`; flag 1 -> count varint ≤256 (>256 `LimitExceeded`) then entries in ascending `(scope,name)` with strict order (equal or lower `(scope,name)` -> `Malformed`); each name UTF-8 1..=128 bytes (len 0 `Malformed`, >128 `LimitExceeded` before body), scope byte 0/1 else `UnknownMessage`, value `WireValue` with `MAX_VALUE_DEPTH`, `MAX_VALUE_NODES=4096`, `MAX_VALUE_STRING_BYTES=4096` per/value. `None` encodes flag 0 with no count.
- **C-2 Filter.** `DeclaredFactsView::project_page(epoch, rows, resend)`: wrong epoch -> `WrongEpoch`, state unchanged. Keep rows with `granted`; duplicate `(scope,name)` among granted rows -> `DuplicateFact`, state unchanged. Sort by `(scope,name)`. Validate name length 1..=128 and value bounds for each granted row: any violation (or >256 granted rows) makes the desired image `None` (**withheld whole**, never truncated/dropped per row). Otherwise desired `Some(sorted)`. If desired == last and `!resend` return `Ok(None)`; otherwise emit `Ok(Some(DeltaOp::DeclaredFacts { facts: desired.clone() }))`, store `last = desired`. Initial `last = None` (withheld); first call with no granted rows emits `Some(vec![])` (disclosed empty).
- **C-3 Withheld vs empty.** `facts: None` and `facts: Some(vec![])` are distinct on the wire (flag 0 vs flag 1 + count 0); revocation of the last granted variable moves Some([x]) -> Some([]) (disclosed, none) while over-limit/oversize moves anything -> None (withheld/forget).
- **C-4 Hidden no-bytes.** Changing an ungranted row's name/value/scope never changes `desired`, never sets `last`, never emits; `resend` only re-emits currently granted facts.
- **C-5 Host map.** F0h converts each replicated `VarDecl` and current value (`DataValue`) to `DeclaredFactRow`/`WireValue`, sets `granted` from the per-seat declaration grant (never from the replication flag alone; A1.10 `:751–753`), includes Campaign and Area scopes whose `VarDecl.scope` is `Campaign`/`Area` (`crpg-data/src/types.rs:232–242`; `VarDecl.replicated` exists at this base `:247–260` though F0p owns it), and drops `World`/`Graph` (no store, A2.2).

### Tests
Files `tests/v5_facts.rs`, `tests/v5_facts_contract.rs`. `epoch()`, `other_epoch()`.
- **C1 `declared_facts_literals`** (C-1). Input: `None` -> tag 25 + `[00]`; `Some([])` -> tag25 + `[01,00]`; `Some([DeclaredFact{name:"test.flag", scope:Campaign, value:Bool(true)}])` -> pinned literal `[19,01,01,09,...?]` (exact bytes: 25, flag1, count1, scope0, len 9, "test.flag" 9 bytes, tag0, 01) and roundtrip. Expected `decode(encode(v))==Ok(v)`; unsorted two facts (Area before Campaign or b before a) -> `Malformed`; duplicate key -> `Malformed`; name empty -> `Malformed`; name 129 -> `LimitExceeded`; count 257 -> `LimitExceeded`; scope 2 -> `UnknownMessage`; value depth 33 -> `LimitExceeded`.
- **C2 `ungranted_fact_is_absent_and_moves_no_bytes`** (C-2, C-4). Input: rows `[A granted true, B granted false]`; project -> one op with A only; clone, change B value/name, project -> `Ok(None)` (no bytes) and `last` unchanged; toggle A granted false -> emits `Some(vec![])`; change B granted true with valid value -> emits `Some([A? B])` sorted; revoke all -> Some([]) once then None.
- **C3 `over_limit_is_withheld_not_truncated`** (C-2, C-3). Input: 257 granted rows; one granted row with `Text` 4097 bytes; one with depth 33 (`List` nesting), one with nodes 4097. Expected: each yields `Some(DeltaOp::DeclaredFacts { facts: None })` (withheld), not a partial list; then 256 minimal granted rows yields `Some` with all 256 sorted, and 256 values of 16 bytes each fits encode (frame check); 257 -> None.
- **C4 `duplicate_or_wrong_epoch_is_atomic`** (C-2). Input: duplicate `(Campaign,"a")` -> `Err(DuplicateFact)`; `other_epoch()` -> `Err(WrongEpoch)`; before/after `last` bytes equal; subsequent valid call matches control.
- **C5 `resend_and_value_bounds`** (C-2). Input: one granted row `A`; first call Some; second unchanged -> Ok(None); `resend=true` -> Some same bytes; change A value `Unsigned(7)` -> Some differing bytes; a granted row with `Map` key 4097 bytes -> None (withheld); `Text("")` is valid (string len 0 allowed for Text value; only fact name nonempty); max nodes boundary `4096` accepted, `4097` withheld.

### Owns
- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/facts_v5.rs
- crates/crpg-net/src/lib.rs
- crates/crpg-net/tests/v5_facts.rs
- crates/crpg-net/tests/v5_facts_contract.rs
- crates/crpg-net/tests/hostile_delta_ops.rs
- docs/architecture/crpg-net.md
- crates/crpg-net/AGENTS.md

## T203d — presentation tables (`crpg-net`)
### Interface
- `protocol_v5`: `EntityPresentation`, `DELTA_TAG_PRESENTATION=26`, `DELTA_TAG_ABILITY_PRESENTATION=27`, `MAX_PRESENTATION_TEXT_BYTES=256`, `MAX_PRESENTATION_ENTITIES=1_024`, `MAX_PRESENTATION_ABILITIES=1_024`, `check_entity_presentation`, `check_ability_name`.
- `codec_v5`: tag 26 and 27 arms.
- New `src/presentation_v5.rs`: types/signatures in Shared interface.

### Behaviour
- **D-1 Wire shape.** Tag 26: entity nonzero NetId, flag; flag 0 -> `row: None` (withdraw); flag 1 -> name string (len varint 0..=256 + UTF-8) then side string (same; `>256` `LimitExceeded` before body, invalid UTF-8 `Malformed`). Tag 27: ability ULID (text form through `take_ulid`), flag; 0 -> name None; 1 -> name string 0..=256.
- **D-2 Entity filter.** `PresentationView::project_page(epoch, view, entities, abilities, resend)`: wrong epoch -> `WrongEpoch`, no change. Entity rows: granted, `view.net_id(entity)` Some, name/side each ≤256 bytes -> candidate keyed by `(EntityKey, NetId)` with `EntityPresentation { name, side }`; duplicate entity keys -> `DuplicateEntity`; >`MAX_PRESENTATION_ENTITIES` rows -> `TooManyEntities`; over-length text or ungranted/hidden row is **withheld** (omitted; if previously sent, emit `Presentation { entity: old_net, row: None }`). Desired entities sorted by `NetId`; emit changed/new rows (`row: Some`), then withdrawals for remembered `(key, net)` no longer desired, in ascending old `NetId` (deterministic order: withdrawals then row updates? pick: withdrawals ascending NetId, then updates ascending NetId), unless equal to memory and `!resend`. On re-disclosure with a new `NetId`, emit under new NetId and withdraw old.
- **D-3 Ability filter.** Ability rows: granted and name ≤256 bytes -> candidate `ability -> name`; duplicate -> `DuplicateAbility`; >`MAX_PRESENTATION_ABILITIES` -> `TooManyAbilities`; over-length/ungranted omitted (withdraw if previously sent). Emit `AbilityPresentation { ability, name: Some(name) }` for new/changed, `name: None` for removed, ascending by `ability` (`BTreeMap<Ulid,String>` order), unless unchanged and `!resend`. `resend` re-emits every currently disclosed row (and does not emit withdrawals if none).
- **D-4 Host duty.** F0h builds `PresentationRow` from `GameDefinition::presentation()` (`Presentation::combatant`, `presentation.rs:87–93`) only for placements whose current `EntityKey` the seat may see, and `AbilityRow` only for `Presentation::abilities()` entries whose Ulid is in the seat's disclosed ability grants (`host.rs:205–213`); net cannot know placements/abilities beyond input. Hidden creature's name/side never enter bytes because hidden key has no `NetId` or is ungranted; changing a hidden row cannot move bytes (D-5 test).
- **D-5 Withheld text.** Text >256 bytes is not truncated: omitted/withdrawn (per row), never partial. Empty name/side allowed by wire (0 bytes); F0h may withhold empty if desired.

### Tests
Files `tests/v5_presentation.rs`, `tests/v5_presentation_contract.rs`. Fixture `view` with `ek1` (NetId1), `ek2` (NetId2); `ek3` hidden.
- **D1 `presentation_literals_and_bounds`** (D-1). Input: tag26 `Presentation{net(1), Some{name:"A", side:"B"}}` -> `[26,01,01,01,41,01,42]`; `row: None` -> `[26,01,00]`; tag27 `AbilityPresentation{u(9), Some("Hit")}` -> `[27,1A,<26 text of u(9)>,01,03,48,69,74]`; `name: None` -> `[27,...,00]`. Expected roundtrip; entity 0 `Malformed`; text 257 `LimitExceeded`; invalid UTF-8 `Malformed`; unknown ability text parse `Malformed`; unknown tag after T203e only as tag matrix.
- **D2 `hidden_or_ungranted_name_and_side_are_absent`** (D-2, D-4). Input rows: ek1 name "Hero" side "Blue" granted, ek2 granted false name "Secret", ek3 granted true name "Ghost", ek1 variant over-long name 257. Project with ek1 normal, ek2/ek3 as hidden -> ops only for ek1 with `Some`; no bytes contain "Secret"/"Ghost". Then change ek2/ek3 name to "Hidden-2" and project `resend=false` -> `Ok(vec![])` (no bytes); change ek1 name "Hero2" -> one `Presentation` step Some "Hero2". Over-long ek1 -> emits `None` withdrawal, next projection no bytes.
- **D3 `ability_labels_are_granted_and_sorted`** (D-3). Input ability rows `[(u(9),"B",true),(u(8),"A",true),(u(7),"Secret",false)]`; project -> two ops in ascending ability order (u(8) then u(9)), none for u(7); revoke u(9) -> one `AbilityPresentation{u(9), None}`; change u(8) label -> one Some new; unchanged -> empty.
- **D4 `presentation_errors_are_atomic`** (D-2, D-3). Input: wrong epoch; duplicate entity; duplicate ability; 1025 entity rows; 1025 ability rows. Expected variants `WrongEpoch`, `DuplicateEntity`, `DuplicateAbility`, `TooManyEntities`, `TooManyAbilities`; no memory change (repeat valid call same bytes).
- **D5 `presentation_resend_and_new_netid`** (D-2, D-3). Input: first projection ek1 grant; `resend=true` -> same Some op; withdraw ek1 (granted false) -> `Presentation{net(1), None}`; next view after re-entry with ek1 mapped to net(5) (new InterestView epoch? same epoch with a new project? use two `InterestView`s and a fresh `PresentationView` memory keyed old net; construct second view where old key retired and new key appears as `(area, entity)` new EntityKey -> new NetId) -> `Presentation{old_net,None}` then `Presentation{new_net,Some}`; ability resend repeated similarly.

### Owns
- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/presentation_v5.rs
- crates/crpg-net/src/lib.rs
- crates/crpg-net/tests/v5_presentation.rs
- crates/crpg-net/tests/v5_presentation_contract.rs
- crates/crpg-net/tests/hostile_delta_ops.rs
- docs/architecture/crpg-net.md
- crates/crpg-net/AGENTS.md

## T203e — odds preview answer (`crpg-net`)
### Interface
- `protocol_v5`: `PreviewAnswer`, `PreviewOutcome`, `ActionPreviewWire`, `OutcomeOddsWire`, `OutcomeWire`, `PreviewCountWire`, `PreviewRefusal`, `PreviewPartWire`, `DELTA_TAG_PREVIEW_ANSWER=28`, `MAX_PREVIEW_OUTCOMES=512`, `MAX_PREVIEW_DAMAGE_ENTRIES=1_024`, `MAX_PREVIEW_COUNT_DIGITS=6_145`, `check_preview`, `PreviewCountWire::new(&str)`, `PreviewCountWire::as_str`.
- `codec_v5`: tag 28 arm. The preview *request* already exists in T203a as `OperationMode::Preview` on `IntentBody::Operation`; no new intent tag or variant (AT20).
- `OutcomeWire`/`PreviewPartWire` wire tags as outcomes 0..=4 (`Custom(u8)` tag 4 + byte), parts 0..=3 (`Damage` tag 3 + OutcomeWire), refusal tags 0..=3.

### Behaviour
- **E-1 Preview request.** `mode=1` Operation intent is a valid `IntentFrame` and travels the same lane-0 stream; no state/journal effect is a host property; the answer references `epoch` and `request_seq` (matching the intent's `epoch`/`seq`). Mode 0 is apply; mode 2..255 `UnknownMessage`.
- **E-2 Answer shape/caps.** `PreviewAnswer`: epoch[16], request_seq 1..=SEQ_LAST (`0`/`u64::MAX` `Malformed`), outcome tag 0/1 else `UnknownMessage`. `Odds`: `attack_space` count string; outcomes count ≤512 (`>512` `LimitExceeded` before entries); each `OutcomeOddsWire`: outcome label (tag 0..=3 no payload, tag 4 one u8, else `UnknownMessage`), three count strings, damage count ≤1024 (`>1024` `LimitExceeded`); each damage `(u32, count)` in strictly ascending damage (`>= previous` -> `Malformed`) and draws not `"0"` (`"0"` -> `Malformed`); count strings canonical decimal 1..=6,145 bytes: length >6145 `LimitExceeded` before body, bytes not ASCII digits / leading zero with len>1 / empty (`len 0` -> `Malformed`); `"0"` valid for `count`/`natural` (zero outcomes allowed) and `damage_space`, not damage draws.
- **E-3 Refusals.** `Disabled` (tag 0): no payload. `Rejected` (tag 1): no payload (collapses `CombatError`, no leak). `TooLarge` (tag 2): part tag + (if `Damage` an `OutcomeWire`) + cost flag (`0` None/`1` then u64) + limit u64; unknown part tag/label `UnknownMessage`. `Unrepresentable` (tag 3): no payload. Encode checks same order; encode caps `LimitExceeded`, canonical string violations `Malformed`.
- **E-4 Host mapping (AT32, F0h).** F0h calls `preview_action(world, actor, ability, target, rules)` (`crpg-sim/src/preview/mod.rs:305–312`) only when `PreviewRules::from_wire(ruleset.preview)` is `Some` (`:56–74`), actor controlled, target disclosed/visible, and the request names an operation whose preview is defined (today `combat.use_ability`; F8 adds `dialogue.choose` under A1.8); it maps `Ok(ActionPreview)` fields unchanged into `ActionPreviewWire` (big counts via `Display`), `Err(PreviewError::Rejected(_))` to `Refused(Rejected)`, `Err(PreviewError::TooLarge{..})` to `Refused(TooLarge{...})` (part maps Actor/0, Opposing/1, Attack/2, Damage{outcome}/3), disabled to `Refused(Disabled)`, and an `Ok` answer whose encoded op exceeds `MAX_FRAME_OP_BYTES_V3` or list caps to `Refused(Unrepresentable)`. For a matchable preview, the answer's odds equal the sim's `ActionPreview`; the call takes `&World` and draws no world RNG (sim uses its own preview RNG for roll-free resolve only), so no state/journal byte changes (AT32; host test).

### Tests
Files `tests/v5_preview.rs`, `tests/v5_preview_contract.rs`. Notation: `cnt(s) = PreviewCountWire::new(s).unwrap()`; `odds(...)` helper.
- **E1 `preview_request_bytes_and_mode`** (E-1). Input: `intent(Operation{ mode: Preview, call(id "combat.use_ability", target Some(net(9)), args {"ability": ObjectRef(u(9))}) })`; expected mode byte `01` at the pinned offset and roundtrip; mode `02` -> `UnknownMessage`; mode `00` same call roundtrips (Apply). Expected that the tag is still `07` for both (one variant).
- **E2 `preview_answer_literal`** (E-2). Input `PreviewAnswer { epoch: Z16, request_seq: 1, outcome: Odds(ActionPreviewWire { attack_space: cnt("6"), outcomes: vec![OutcomeOddsWire { outcome: Success, count: cnt("2"), natural: cnt("0"), damage_space: cnt("2"), damage: vec![(1, cnt("1")), (3, cnt("1"))] }] }) }`; expected hand literal (epoch16, seq1, outcome tag0, count len1 "6", outcomes count1, label1, count len1 "2", natural len1 "0", damage_space len1 "2", damage count2, [1, len1 "1"], [3, len1 "1"] ) and roundtrip. A second answer with `Custom(7)` outcome and `Refused(TooLarge{part:Damage(Custom(7)),cost:Some(99),limit:16_777_216})` roundtrips; `cost:None` flag 0 roundtrips.
- **E3 `preview_count_and_list_bounds`** (E-2). Inputs: `PreviewCountWire::new("")` -> `Malformed`; `"00"`, `"01"`, `"+1"`, `"1 "`, non-ASCII digit -> `Malformed`; `"0"` and 6,145-digit `"1"+"0"*6144` accepted; 6,146 digits -> `LimitExceeded`; outcomes 512 accepted, 513 `LimitExceeded`; damage count 1,024 accepted, 1,025 `LimitExceeded`; damage equal keys `[(1,"1"),(1,"1")]` -> `Malformed`; descending `[(2,"1"),(1,"1")]` -> `Malformed`; draws `"0"` -> `Malformed`; label tag 5 -> `UnknownMessage`; part `Damage` missing outcome -> `Malformed`.
- **E4 `preview_refusal_tags_are_closed_and_bounded`** (E-3). Input each refusal tag 0..=3, plus tags 4..=255. Expected 0/1/3 accepted roundtrip with no payload/leak; tag2 with each part 0..=3 and cost None/Some; tag 4..=255 `UnknownMessage`; `TooLarge` cost present with no bytes -> `Malformed`; `limit` u64 max accepted; a `Rejected` answer contains no `CombatError` text/fields (structural: zero payload bytes).
- **E5 `preview_answer_limits_never_panic`** (E-2; implementer only). Input: each prefix of E2's literal; trailing `[0,1,0xFF]`; a frame with a 6,145-byte count and 1024 damage entries inside 65,536 bytes; a frame with 65,537 bytes. Expected: prefixes/trailing `Malformed`; valid cap entries decode; 65,537 `FrameTooLarge`; all refused cases are `CodecError` only (no panic). (F0h AT32 host test: `v5_preview_answer_equals_sim_preview_and_journals_nothing` is named in Manager edits.)

### Owns
- crates/crpg-net/src/protocol_v5.rs
- crates/crpg-net/src/codec_v5.rs
- crates/crpg-net/src/lib.rs
- crates/crpg-net/tests/v5_preview.rs
- crates/crpg-net/tests/v5_preview_contract.rs
- crates/crpg-net/tests/hostile_delta_ops.rs
- docs/architecture/crpg-net.md
- crates/crpg-net/AGENTS.md

## Errors

| Value | Meaning |
|---|---|
| `CodecError::{FrameTooLarge, UnsupportedVersion, WrongDirection, UnknownMessage, Malformed, LimitExceeded}` | unchanged six variants/texts (`tests/malicious_client.rs:1579–1604`); no new `CodecError` variant |
| `OfferError::{WrongEpoch, InvalidOffer, TooManyOffers, GenerationExhausted}` | `OffersView::project_page`; no state change on `Err` |
| `DeclaredFactError::{WrongEpoch, DuplicateFact}` | `DeclaredFactsView::project_page`; withholds are not errors |
| `PresentationError::{WrongEpoch, DuplicateEntity, DuplicateAbility, TooManyEntities, TooManyAbilities}` | `PresentationView::project_page`; no state change on `Err` |
| `OperationRefusalCode` 1..=11 | wire refusal; `Display`/`Debug` derived; no `OperationResult` type in `crpg-net` carries a `CombatError`/`HistoryError`/`Store`/`SignatureError` |
| `ReasonId::new`/decode | `Malformed` for bad grammar/UTF-8, `LimitExceeded` for >64 bytes |

## What must not change

- Every file of `protocol.rs`, `protocol_v2.rs`, `protocol_v3.rs`, `protocol_v4.rs`, `codec.rs`, `codec_v2.rs`, `codec_v3.rs` and every existing `src` file except `lib.rs` and the two `pub(crate)` tokens in `codec_v4.rs`; `codec_v4.rs`'s bytes and behaviour are unchanged.
- Every golden under `crates/crpg-testkit/goldens` and `crates/crpg-sim/tests/goldens`, byte for byte; every `state_hash`, `history_hash`, `campaign_hash`, save, replay and CLI golden.
- Every existing test and test-support file, byte for byte, except the listed edits in `tests/malicious_client.rs`, `tests/hostile_delta.rs`, `tests/hostile_delta_ops.rs` (Wire V5 rows, fixtures, field rows and pinned counts). Any other failing or edited existing test is stop-and-report; never relax `check_corruption`, `stable`, W-12 exactness, or any pinned maximum.
- `MAX_INTENT_FRAME_BYTES` (4,096), `MAX_DELTA_FRAME_BYTES` (65,536), `MAX_DELTA_OPS` (256), `MAX_WIRE_COLLECTION`, `MAX_WIRE_STRING_BYTES`, `MAX_VISIBLE_ENTITIES` and all v1–v4 tags/codes (`protocol.rs:58–95`, `protocol_v3.rs:96–120`); no v3/v4 tag moves, no new `RejectionCode` variant (`crates/crpg-net/AGENTS.md:204–206`).
- `Cargo.toml`/`Cargo.lock`; no `HashMap`/`HashSet`, no `f32`/`f64`, no `unsafe`, no new dependency; `crpg-data`/`crpg-sim` stay dev-dependencies of `crpg-net`.
- `tasks/`, `docs/adr/`, `crates/crpg-contracts`, `rust-toolchain.toml`, every crate other than `crpg-net`.

## Dependency edges

None. `tools/lint/deps.py` `ALLOWED` is unchanged (`crpg-net` already lists `crpg-core`, `crpg-data`, `crpg-sim`; normal deps widen nothing).

## Definition of done

`<base>` = `c80c7482` (or the part's base on the branch). After each part:
```
cargo fmt --all
cargo clippy -p crpg-net --all-targets --locked -- -D warnings
cargo test -p crpg-net --locked
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
```
`git diff --name-only <base>` lists only the part's Owns files; `git diff --exit-code <base> -- crates/crpg-testkit/goldens crates/crpg-sim/tests/goldens` is empty. Docs carry signed agent entries (root `AGENTS.md`).

## Out of scope

- Any `crpg-server` host v5 session, grants, offer building, preview computation, retry cache, capture sizing or refusal mapping (F0h); any `crpg-godot` link/client rendering (F0m-3); any `crpg-net-quic` handshake version 5 (its own crate); any new operation, variable flag or data/game change (F0b, F0p, F4, F5, F11).
- Any v6/item family; any new rejection code; any edit to `tasks/`, ADR, another crate's source/tests, or existing v1–v4 wire bytes.
- Serving new operation ids from `crpg-net` (AT28's no-change requirement): no operation id constant is added here.

## Manager edits this contract implies (not made here)

- `tasks/BACKLOG.md`: rows T203a–e, one `crpg-net` batch, kind C, S (protocol version), H-filter, with the five two-keys suites; F0h/F0m-3 remain owners of the host/client half.
- **F0h (`crpg-server`) duties** (the host half of A1.10 and every net-unenforceable disclosure): add v5 session binding (`bind_v5_peer`, `session_wire` 5; `bindings.rs:161,205,298–309`), decode v5 intents (`host/admission.rs:157–200`), map `NetId` actor/target before `Operation`, run A1.3 through the existing entry, map `OperationRejection` to the Reading-7 wire codes (`Authority` step 3), send `OperationResult` vs existing `Receipt` (pre-entry), canonical retry cache using `codec_v5::encode_intent`; build offers through `OffersView`, declared facts through `DeclaredFactsView` from replicated `VarDecl` + per-seat grants, presentation rows through `PresentationView` from `GameDefinition::presentation` + disclosure/ability grants, preview answers via `PreviewRules::from_wire` + `preview_action` (only enabled, controlled actor, disclosed target, `&World`, no journal; AT32), and size capture records for the 4,096-byte wire bound (`tasks/T195.md:733–742`). Add host tests `v5_preview_answer_equals_sim_preview_and_journals_nothing` (AT32), AT27 (`hidden_creature_name_side_target_offer_absent`, refused-not-applied), AT28 (`test_operation_and_replicated_variable_reach_v5`), AT8 (`remote_and_embedded_offers_equal`), AT2b. Also update `host/frames.rs:24–34` exhaustive match if a v5 codec error maps.
- **F0m-3 (`crpg-godot`)**: read offers/declared facts/presentation/preview answers from the link (v5) instead of in-process `Host::legal_intents`/`legal_orders`/`approach_*` (`authority/v4.rs:251–316`, `client.rs:387–392`), equal for embedded and remote (AT8 host half); no `crpg-net` change needed for new operations/variables (AT28).
- **`crpg-net-quic`** (if v5 reaches QUIC before F0m-3's remote path): `Hello.wire_version`/`wire_version_ok` (`handshake.rs:374–381`) and `/3` acceptance (`quic.rs:1453–1461`) must accept 5 on the lane-0 combat ALPN; kept in that crate, not here.
- **F4 (`crpg-sim`/`crpg-script`)**: replicated variables and `var.set`/`var.is` types; F0h maps `DataValue` to `WireValue`. **F5**: v6 item family later. **F0j-1**: `Presentation` stays the source F0h reads.
- ADR-0039 A1.10 note (optional): the wire bound chosen is 4,096 frame / 4,047 body; add a dated note if the architect accepts.

## Decisions for the user

None in the engine/hash sense: no player-visible rule, save, hash or golden moves. **Disclosure is the user's review (H-filter)**: see the table below and Open Question 1; the user decides whether each field may reach a client at all and under which grant.

**Disclosure table (every new field).**

| Field / message | Who may see it | Enforced by | Test that fails if hidden leaks |
|---|---|---|---|
| `IntentFrame` control bodies (`Pause`, `Unpause`, `RequestMode`, `DeclareMove`) | only the sending seat (client→server); server never echoes as offers | host admission / no wire output; codec shape only | `G2`; no server→client field |
| `IntentFrame` `Operation` (`id`, target, args, mode) | only the sending seat; authority checked at A1.3 step 3 | F0h session actor resolution + `enter_operation`; net codec shape/bounds only | `A2` (no target/name sent back), F0h AT3/AT27 |
| `OperationResult.epoch/lane/seq/processed_tick/outcome` | only the requesting seat | F0h routes to that peer; `OperationRefusalCode` fixed | `A5`; F0h AT27 refuses earlier-stale offer |
| `OperationRefusal.reason` (`ReasonId`) | requesting seat; static namespaced rule id only, never entity/name/stat/argument | `protocol_v5::ReasonId` grammar+64; F0h maps `CombatError`/other to no reason and rejects dynamic ids | `A5` (reason grammar; no CombatError/Store/HistoryError fields); F0h AT3 |
| `Offer.actor`, `Offer.call.id/target/args` | only the seat it is built for; actor controlled & resolved, target resolved in seat's `InterestView`, row `granted`; args must be seat-safe | `offers_v5::OffersView` + `InterestView::net_id`; args content F0h duty | `B2`, `B3`; F0h AT27 (target offer absent), AT8 |
| `DeclaredFact.name/scope/value` | seat with per-variable grant and replication flag | `facts_v5::DeclaredFactsView` (`granted`); F0h fills `granted` from grant, maps only replicated Campaign/Area vars | `C2`, `C3`, `C5`; F0h AT28 |
| `Presentation { entity, name, side }` | seat with `present` disclosure for that entity and a resolved `NetId` | `presentation_v5::PresentationView` + `InterestView`; F0h sets grant from `EntityDisclosure.present` and builds only disclosed rows | `D2`; F0h AT27 (name/side absent), `hidden_fields_absent...` |
| `AbilityPresentation { ability, name }` | seat with ability grant (F0h `DisclosureGrants.abilities`) | `presentation_v5::PresentationView` `granted`; F0h fills from `DisclosureGrants.abilities` | `D3`; F0h presentation test |
| `Presentation`/`AbilityPresentation` withdrawal `None` | same seat only | same filter | `D2`, `D3`, `D5` |
| `PreviewAnswer.epoch/request_seq/outcome` | requesting seat, only when ruleset enables preview, actor controlled, target disclosed/visible, operation previewable | F0h computes via `preview_action` & grants; net bounds/types only | `E2` (no identity/name fields); F0h AT32 + hidden-target preview test |
| `PreviewAnswer` odds (`attack_space`, outcomes, counts, damage) | same seat; equals sim preview on the seat's visible state | F0h; net `check_preview` caps/order only | `E2`, `E3`; F0h AT32 |
| `PreviewRefusal::{Disabled,Rejected,TooLarge,Unrepresentable}` | requesting seat; fixed codes only, `Rejected` collapsed (no `CombatError`), `TooLarge` part/cost/limit | net codec/`check_preview`; F0h mapping | `E4`; F0h refusal test |
| Offer/declaration/presentation/preview server-built arguments or values (e.g. `rest` id, variable value) | only if the seat's grants permit the underlying authored state | **F0h duty** (not net): build from the seat's disclosed view; never from hidden entities/variables/ungranted data | F0h AT28/AT32/AT27; no net test can prove host input |

## Open questions for the architect

1. **Disclosure choices above all (user-only, H-filter).** (a) Do offered operations carry `args` (my pick, needed for `combat.use_ability`/`rest.take`), or only `id` + `target` as A1.10's words literally say? (b) Are ability labels gated by `DisclosureGrants.abilities` as a global table (my pick), or per entity, or public? (c) Is `OperationResult` allowed a `ReasonId` at all, and is `Authority` (step 3) allowed as a distinct refusal code or should step 3 collapse into a generic refusal to reduce oracle leaks? (d) May a preview answer expose `TooLarge{cost,limit}` and `Outcome` labels to a seat that is only planning, or should only `Applied`/`Rejected` be sent? **User decides**; my picks are the table.
2. **Offer arguments.** Pick: include the full `OperationCall` args (Reading 9). Alternative: id+target only, which cannot express today's `combat.use_ability` ability or `rest.take` `RestId` without a second client lookup (conflicts AT8's equal offers and R1 F6's option labels). Needs architect confirmation and F0m-3 alignment.
3. **Preview request channel.** Pick: `OperationMode::Preview` inside the one `Operation` variant (keeps AT20's exact five-arm match, reuses lane-0 seq/retry and `OperationCall` grammar). Alternatives: (a) a separate preview subprotocol/version byte with its own lane; (b) a preview message invented outside `IntentBody`; (c) preview mode only for `combat.use_ability` (no generic call). Pick (my pick) also decides: when preview is disabled, answer `Refused(Disabled)` (my pick) or send no answer at all ("sent only when the ruleset enables preview"); and whether an over-cap `Ok` preview becomes `Refused(Unrepresentable)` (my pick) or F0h clamps `PreviewRules.max_cost` to a wire-representable bound (changes AT32's equality premise).
4. **Wire bound shape.** Pick: 4,096-byte whole intent frame (frozen from v1–v4) with 4,047-byte operation body, so all existing frame-cap fences and hostile tests keep their 4,096/4,097 pins. Alternative: a v5-specific frame cap 4,145 (or 4,196) so a full 4,096-byte operation body always fits, at the cost of changing the shared frame-cap tests and F0h capture sizing; or choosing 65,536 (rejected: equals/above sim's 4,096, needlessly carries doomed bytes).
5. **Step 3 name and refusal set.** Pick: fixed 11-code enum with step 3 named `Authority`; alternative name `NotAuthorized` (matches v1–v3 `RejectionCode::NotAuthorized` vocabulary) or one code per step only (loses `Budget` vs `Run` and `CallTooLarge` vs `Arguments` distinctions that `OperationRefusal` has). Also: keep `Commit`/`NotAllowedChange` opaque (my pick) versus exposing a replay-stable coarse `HistoryError` class for retry-sensitive clients.
6. **Operation result payload.** Pick: status only (`Applied`/`Refused`), because sim's generic `Applied::Done` has no result channel and `area.travel`'s new id is observed through replicated presence/entity mapping (A2.4). Alternative: a typed per-operation result payload (e.g. `Applied { travel: Option<EntityId> }`) — would add an open result schema to a closed wire vocabulary and need every future operation contract to extend it.
7. **Declared-fact over-limit and revocation semantics.** Pick: whole family withheld (`None`) on >256 rows or any value over action bounds, per v3's withheld-not-truncated rule; disclosed empty `Some([])` is emitted when the granted set is empty. Alternatives: page the list (like offers); omit only the offending row (leaks a partial set and makes row count observable); or suppress `Some([])`.
8. **Offer page generational rules.** Pick: max 4,096 offers, 16 per page, 256 pages, generation increments on every emission including `resend`, pages emitted 0..pages in order. Alternatives: one op per offer (4,096 ops → 16+ frames, no page metadata); or a single complete list op capped lower (e.g. 256) which would truncate legal actions; and whether `resend` reuses the generation.
9. **Presentation row granularity and caps.** Pick: per-entity `Presentation` + per-ability `AbilityPresentation` ops (so 1,024 rows cross frames without paging), text cap 256, and a separate global ability table. Alternative: one complete `PresentationTable` struct per seat (must then be paged or capped far below `MAX_VISIBLE_ENTITIES`), and per-entity ability lists if A1.10's "abilities per entity" meant a list rather than the label lookup.
10. **Preview wire caps and count encoding.** Pick: decimal `PreviewCountWire` with 6,145-digit bound, outcomes ≤512, damage entries ≤1,024, over-cap answered `Refused(Unrepresentable)`. Alternatives: encode `PreviewCount` as base-2^64 limbs (needs a sim accessor or host `Display` parsing; not exposed at `preview/count.rs` today), or lower `MAX_PREVIEW_DAMAGE_ENTRIES` / pass a wire-limited `max_cost` to `preview_action` so every `Ok` is representable (then the answer is not the sim preview under the ruleset's own `max_cost`, only under a capped one).

## Agent log
- 2026-12-25 (UTC) · opencode-go/deepseek-v4.1-flash + T203-draft-a · Wrote this blind draft of the F0g protocol v5 contract from the fact pack, ADR-0039 A1.10/A1.3/A1.9/A0 and the v4 code at `c80c7482`; it proposes five `crpg-net` parts (wire core, offers, declared facts, presentation, preview), a 4,096-byte wired frame bound with wrapped v4 deltas and re-declared controls, fixed step-naming refusals with 3 = `Authority`, and per-seat disclosure filters, and flags ten open questions for the architect/user.
