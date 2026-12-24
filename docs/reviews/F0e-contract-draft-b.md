# T195-draft-b — F0e "host: one operation entry" (blind draft contract, `crpg-server`)

Status: **draft** for the architect's comparison with a second independent draft; not
approved. No code changed by this document's task.

Base: `8f393c9225d7c85edec59d845500fb61bfa20531` (`mgr/session-130-batch`, merge of
T182c-tests-keys). Written from ADR-0039 row F0e
(`docs/adr/0039-crpg-range-and-scope.md:1806`), decisions A1.3 (`:614-637`), A1.5
(`:655-675`), A1.9 (`:730-736`), acceptance rows AT1 (`:1931`), AT3 (`:1934`) and
AT20 (`:1956`), the fact pack `docs/reviews/F0e-host-operation-entry-facts.md`
(every line of it re-checked at HEAD where relied on; the host source at HEAD
differs from the fact pack's `4de181c` only in `src/host/peer_view.rs`, but the
*test* files moved under F0d-3 and every test line number below is re-derived),
T182 (`tasks/T182.md`, approved D90) and T193 (`tasks/T193.md`, form only).

**Written against the post-T182 layout.** T182a–c are on this base
(`crates/crpg-sim/src/operation/`, `crates/crpg-sim/src/history/apply.rs`).
T182d and T182e are not; their contract text is the source for `CombatAction::
to_operation`, `OperationRegistry::builtins`, `COMBAT_*`/`REST_TAKE`
(`tasks/T182.md:767-1029`). If T182d–e are not merged, stop. Paths without a
crate prefix are under `crates/crpg-server/`.

Notation: `step()` is `OperationRefusal::step()` (`crates/crpg-sim/src/operation/
mod.rs:126-135`). `op(id, actor, target, args)` builds a `crpg_sim::Operation`
and `u(n)` is `Ulid::from_u128(n)` (T182's notation, `tasks/T182.md:16-28`).
"Nothing committed" means `authority_hash()` (`src/host.rs:1131`)
and the capture journal are unchanged. Citations are `file:line` at `8f393c92`.

## Task

Give the host one authoritative operation entry (ADR-0039 A1.3): one function that
validates and applies an `Operation` in the A1.3 order — the registry's id and
argument checks, the host's authority step, the sim's staged apply, and publication
through the host's existing two tails. v1–v4 intents are mapped onto it *after their
own checks* (A1.5), so a doubly-bad v4 intent keeps today's code and precedence.
Host evidence becomes one `Accepted` value — combat, operation or control —
retiring the synthetic `CombatAction::Stop` (`src/host/admission.rs:488-493`).
Refusals are typed and name the first failing step, with two-fault precedence
(AT3). The host `Intent` lists exactly A1.9's controls and one operation variant
(AT20, host half).

## Parts

| Part | Crate | Scope | Proves |
|---|---|---|---|
| T195a | `crpg-server` | `Accepted` evidence (A1.5): the type, `ControlKind`, `involved_entities(&Accepted)`, both tails take `&Accepted`, the synthetic `Stop` retires | AT1 (host goldens byte-identical) |
| T195b | `crpg-server` | the one operation entry (A1.3): the registry on `Host`, `OperationOrigin`, `OperationOutcome`, `OperationRejection`, `Host::apply_operation`, `run_host_action`/turn-timer through it | AT3 (all four single-fault cases and the three two-fault cases) |
| T195c | `crpg-server` | the v1–v4 mapping (A1.5): `Intent::Operation`, `Resolved.combat`, `admit`'s arm through the entry with today's codes, refusal-mapping parity | AT1 (refusal suites), AT20 (host half) |

There is **no `crpg-net` part**: v1–v4 are frozen (`crates/crpg-net/src/
protocol_v4.rs:3-14`) and the v5 intent body half of AT20 is F0g's.

Order: T195a, T195b, T195c; one commit each, one batch. Implementer: the Claude
`implementer` (S-set). Each part's `tests/<name>_contract.rs` is written by a
second model from that part's Tests section alone, through the public API (AT20's
match is the one in-crate exception, T195c Tests); a Claude reviewer reviews each
part, one fix round.

## Readings

Decisions this contract makes; each is approved with it.

1. **What F0e owns.** A1.3 steps 3 and 8 around the sim's steps 1–2 and 4–7
   (`HistoryWorld::apply_operation`, `crates/crpg-sim/src/history/apply.rs:26-58`;
   its doc at `:25` says "Steps 3 (authority) and 8 (publication) are the host's").
   A1.5's mapping and `Accepted` evidence. A1.9's closure, proved by AT20. The
   registry's *use* (A1.2's "built at start and never changed") is F0l's to
   populate; F0e supplies the one host field and its one-shot seam.
2. **The entry's order** is 1–2 (`OperationRegistry::admit`,
   `crates/crpg-sim/src/operation/registry.rs:151`), 3 (authority), the host's
   room check, 4–7 (`apply_operation`, which re-runs 1–2 on the same input with
   the same answer — T182 Reading 2), then 8 (the tail). `closed` is host policy
   before step 1, as it is for every trusted call (`src/host/ops.rs:74-76`).
3. **Reservation sits after step 3 and before the sim call**, because
   `HistoryWorld::apply_operation` bundles steps 4–7 and step 7 is the only live
   mutation. `accepted_room` (`src/host/accept.rs:307-340`) and
   `reserve_host_record` (`src/host/ops.rs:199-209`) are check-only, so a refusal
   after the check still leaves nothing behind. This preserves "determine,
   reserve, then commit" (`crates/crpg-server/AGENTS.md` invariant 2).
4. **The v1–v4 path keeps today's checks first** (A1.5): decode, epoch, cache/seq,
   freshness, resolution and the gameplay classification all still run in `admit`
   (`src/host/admission.rs:250-611`) exactly where they run today, and a refusal
   there never reaches the entry. The classification (`validate_action` at
   `:361`) is kept *before* the entry for two reasons: it drives the real-time
   approach and turn-approach rewrites (`:356-396`), and moving it behind the
   entry's room check would change today's precedence (a terminal refusal never
   reaches `accepted_room` at `:434`). The entry's step 4 re-validates on equal
   state and gives the same answer (T182d Reading 10; `crates/crpg-sim/src/`
   `combat/plan.rs:252` is the one legality source).
5. **`Intent` becomes `Operation` + four controls, and `Resolved` keeps the
   `CombatAction`.** `CombatAction::to_operation`'s inverse is crate-private
   (`tasks/T182.md:775-784`, Reading 11) and `crpg-server` has no `crpg-data`
   edge (`crates/crpg-server/AGENTS.md`, "Allowed dependencies"), so the host
   cannot rebuild a `CombatAction` from an `Operation`: `Operation.args` values
   are `crpg_data::DataValue` and that type offers no accessors
   (`crates/crpg-data/src/types.rs:163-186`). The resolution result therefore
   carries `combat: Option<CombatAction>` beside the vocabulary, which the
   classification and the approach bookkeeping keep reading.
6. **`Accepted` has three kinds** (A1.5's "combat, operation or control").
   `Combat` carries the `Operation` and the sim's `Option<ActionOutcome>`;
   `involved_entities` over it returns exactly today's sets: `{actor, target,
   active}` for `combat.use_ability` and `{actor, active}` for `combat.end_turn`,
   `combat.stop` (`src/host/records.rs:17-32`), so every existing capture record
   and golden is byte-identical. `Control { actor, kind }` reproduces the
   synthetic `Stop`'s `{actor, active}` set. `Accepted` also carries the outcome,
   so `commit_accepted` loses its `outcome` parameter and takes one evidence
   value ("one `Accepted` value", A1.5).
7. **Controls never reach the entry** (A1.9). `Pause`, `Unpause`, `RequestMode`
   and `DeclareMove` keep their host paths (`src/host/admission.rs:516-578`;
   `DeclareMove`'s checks at `:401-427`) and only their evidence changes.
8. **`run_host_action` routes through the entry** (`src/host/ops.rs:69-87`), so a
   player intent and an AI decision use one function (A1.3). Its precedence is
   unchanged: `Closed` (`:74-75`) > `reserve_host_record` (`:77`) >
   `validate_action` refusal (`:78`, now the entry's step 4) > execution, exactly
   `host_ops.rs:546` (`host_action_precedence`). The turn timer
   (`src/host/pacing.rs:282`) and the approach strikes
   (`src/host/admission.rs:587`, `src/host/approach.rs:289`) ride along as today.
9. **The approach machinery's order-clearing `Stop` stays a direct
   `history.perform_action`** (`src/host/admission.rs:456`): routing it through
   the entry would add a zero-event `publish_v3` (`src/host/ops.rs:244-248`) that
   does not happen today and would move `host_approach_rt`'s hashes. T182d routes
   `perform_action` through the combat built-in anyway, so "every combat action
   entered as an operation" (AT1) holds at the sim layer. Open question 6.
10. **Typed refusals.** `OperationRejection` wraps the sim's `OperationRefusal`
    (steps 1, 2, 4–7) and adds the host's step 3 (`Authority`). The handler's
    namespaced reason id rides in `HandlerRefusal::Rule(&'static str)`
    (`crates/crpg-sim/src/operation/mod.rs:66-73`); F0g's wire codes are not
    F0e's to define.
11. **The tails stay the two the host has**: the accepted-command tail
    (`commit_accepted`, `src/host/accept.rs:36-78`) for `Origin::Peer` and the
    host tail (`complete_host_op`, `src/host/ops.rs:219-230`) for `Origin::Host`,
    so page passes keep riding in "the two operation tails and nowhere else"
    (`crates/crpg-server/AGENTS.md`) and a new commit path cannot strand a page
    pass. A refusal runs no tail; the v1–v4 wire rejection tail (`reject` +
    `commit_rejection`, `src/host/admission.rs:618-828`) stays in `admit`, where
    today's codes, `last_combat_error` (`:646-648`) and cache behaviour live.
12. **The registry lives on `Host`**, defaulting to `OperationRegistry::
    builtins()` in `assemble` (`src/host.rs:1042`), installed once by
    `set_registry` (F0l's `attach` will call it). This keeps every constructor
    call site (`Host::new` `src/host.rs:1024-1026`, `Host::from_history`
    `:1031-1040`) and therefore every existing test file unedited — the reason
    AT1's "refusal suites pass unchanged" is achievable literally. Open
    question 1.
13. **Tests can build `DataValue` arguments without a `crpg-data` edge**: a
    `DataValue` is inserted into `Operation.args` through `serde_json::from_str`
    with the type inferred from the map's value type (`DataValue` derives
    `Serialize, Deserialize` with an adjacent `type`/`value` tag,
    `crates/crpg-data/src/types.rs:156-186`), or recycled from
    `CombatAction::to_operation`'s `ability` entry. The recipes are in T195b
    Tests. A test cannot name `SignatureErrorCode`, so step-2 cases assert
    `OperationRefusal::Arguments(_)` and `step() == 2`.
14. **The source guards are extended, not bypassed**: the new child
    `src/host/operations.rs` joins the two required lists of
    `tests/run_source_rules.rs:253-274` and `:293-315`, imports by name (no glob,
    `host_production_children_import_explicitly`, `:290`), widens only to
    `pub(super)`, and `#[cfg(test)] mod tests;` stays the last item of `host.rs`
    (`src/host.rs:1220`, `host_rs_declares_its_tests_last`, `:212`).
15. **`Intent` and `Resolved` lose `Copy`** (`Operation` holds a `String` and a
    `BTreeMap`, `crates/crpg-sim/src/operation/mod.rs:34-43`); both become
    `#[derive(Debug, Clone)]`. `Frame` (`src/host.rs:842-848`) keeps `Copy` — it
    holds the wire body, not the resolved request.

## Shared interface (all parts)

`src/host.rs` gains, cumulative by part (every item documented; `#[warn(
missing_docs)]` is on):

```rust
// T195a ---------------------------------------------------------------

/// What an accepted command was (ADR-0039 A1.5): the one evidence value the
/// accepted tails take, replacing the synthetic `CombatAction::Stop`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accepted {
    /// A combat built-in (`combat.use_ability`, `combat.end_turn`,
    /// `combat.stop`): its call and the sim's returned resolution.
    Combat {
        /// The applied `combat.*` operation.
        operation: Operation,
        /// The returned `ActionOutcome`, `None` for `combat.end_turn`,
        /// `combat.stop` and an ordered real-time approach.
        outcome: Option<crpg_sim::ActionOutcome>,
    },
    /// A handler operation (A1.6, e.g. `rest.take`): one
    /// `HistoryEvent::Operation` journaled, no returned outcome.
    Operation(Operation),
    /// A control (A1.9): no operation ran, no event of its own was journaled.
    Control {
        /// The requesting entity.
        actor: EntityId,
        /// Which control was accepted.
        kind: ControlKind,
    },
}

/// The four A1.9 controls one accepted command can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ControlKind {
    /// `Pause` (v3 tag 3).
    Pause,
    /// `Unpause` (v3 tag 4).
    Unpause,
    /// `RequestMode` (v3 tag 5).
    RequestMode,
    /// `DeclareMove` (v4 tag 6).
    DeclareMove,
}

// T195b ---------------------------------------------------------------

/// What one operation is submitted as (ADR-0039 A1.3): the authority at step
/// 3 and the tail at step 8.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationOrigin {
    /// A peer command: step 3 requires the session to control the actor, and
    /// step 8 runs the accepted-command tail (capture record,
    /// `executions()`, sequence and retry cache, receipt, publication).
    Peer {
        /// The submitting binding.
        peer: PeerHandle,
        /// The command's session generation (its receipt's `epoch`).
        epoch: [u8; 16],
        /// The command's per-lane sequence (its receipt's `seq`).
        seq: u64,
        /// The canonical bytes the retry cache compares and stores
        /// (`Host::canonical`, `src/host/admission.rs:203-247`).
        canonical: Vec<u8>,
    },
    /// The server's own call (page pass, AI, operator, turn timer): step 3
    /// passes, and step 8 runs the host tail (`HostOp::Action` or
    /// `HostOp::TurnTimer`; `HostOp::Tick` is not an operation).
    Host(HostOp),
}

/// What the one operation entry decided (ADR-0039 A1.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationOutcome {
    /// Steps 1–8 passed and the tail ran; `Applied` is the sim's value (T182c).
    Applied(Applied),
    /// Steps 1–7 refused with the first failing step named; no authoritative
    /// change and no tail ran.
    Refused(OperationRejection),
    /// The host had no room for the record; nothing committed and nothing
    /// consumed (the v1–v4 head stays staged).
    NoRoom,
}

/// Why the one operation entry refused; [`step`](Self::step) names the first
/// A1.3 step that failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperationRejection {
    /// Step 3: a peer origin whose session does not control the actor.
    Authority,
    /// Steps 1–2 and 4–7: the registry or the sim refused.
    Sim(OperationRefusal),
}

impl OperationRejection {
    /// The first A1.3 step that failed: 1, 2, 3, 4, 5, 6 or 7.
    pub fn step(&self) -> u8;
}

// T195c --------------------------------------------------------------

// `Intent` (`src/host.rs:875-888`) becomes exactly A1.9's controls plus one
// operation variant, and loses `Copy`:
enum Intent {
    /// One operation (A1.1): a mapped v1–v4 combat verb (A1.5) or, from F0h, a
    /// v5 operation.
    Operation(Operation),
    /// `Pause`: needs the `pause` right.
    Pause,
    /// `Unpause`: needs the `unpause` right.
    Unpause,
    /// `RequestMode`: needs the `pause` right.
    Mode(EncounterMode),
    /// `DeclareMove`: a turn-based move to the raw destination (C-1).
    Move([Fx16_16; 3]),
}

// `Resolved` (`src/host.rs:890-895`) gains the mapped action and loses `Copy`:
struct Resolved {
    actor: EntityId,
    intent: Intent,
    /// The `CombatAction` a mapped `combat.*` operation is (A1.5); `None` for
    /// controls and for operations that are not combat built-ins.
    combat: Option<CombatAction>,
}
```

New `Host` methods (in `src/host/operations.rs`, per the file map rule
"the child module of its area", `crates/crpg-server/AGENTS.md`) and one new
`HostError` variant:

```rust
impl Host {
    /// A1.3's one operation entry: steps 1–2 (the registry), 3 (authority),
    /// 4–7 (`HistoryWorld::apply_operation`) and 8 (publication), with the
    /// host's room check before any live change. Every operation — a player
    /// intent, an AI decision, a page action and an X3 call alike — is
    /// validated and applied here; a refusal at steps 1–7 is typed and
    /// commits nothing.
    pub fn apply_operation(
        &mut self,
        origin: OperationOrigin,
        operation: &Operation,
    ) -> Result<OperationOutcome, HostError>;

    /// Installs the game's operation registry (A1.2: built once and never
    /// changed). Call once at start before any command (F0l's `attach` will);
    /// a second call is `HostError::RegistryLocked`.
    pub fn set_registry(&mut self, registry: OperationRegistry) -> Result<(), HostError>;

    /// The registry every operation is admitted against (read-only).
    pub fn registry(&self) -> &OperationRegistry;
}

// `Host` (`src/host.rs:971-1019`) gains one private field:
//     /// The one operation registry (A1.2); host state, never saved.
//     registry: OperationRegistry,
// `assemble` (`src/host.rs:1042`) initialises it to
// `OperationRegistry::builtins()` (T182d).

// `HostError` (`src/host.rs:583-656`) gains one variant, appended last:
    /// The operation registry was already installed (A1.2).
    RegistryLocked,
```

Changed signatures (all `pub(super)` or private; no existing public signature
changes):

```rust
// src/host/records.rs — the only evidence reader
pub(super) fn involved_entities(world: &World, evidence: &Accepted) -> BTreeSet<EntityId>;

// src/host/accept.rs — the two tails' shared head; `outcome` folds into `evidence`
pub(super) fn commit_accepted(
    &mut self,
    peer: PeerHandle,
    frame: &impl IntentHeader,
    canonical: Vec<u8>,
    evidence: &Accepted,
    before: u64,
) -> Result<(), HostError>;
// `capture_accepted` (`accept.rs:86-265`) takes `evidence: &Accepted` in place
// of `action: &CombatAction` + `outcome: Option<ActionOutcome>`; its
// `capture_outcome(evidence.outcome(), &events)` (`accept.rs:111`) and
// `involved_entities(world, evidence)` (`accept.rs:115`) call sites follow.
```

`src/host/operations.rs` also holds a private header shim, `struct CommandHeader {
epoch: [u8; 16], seq: u64 }` with `impl IntentHeader` (`src/host.rs:852-873`), so
`commit_accepted`'s `&impl IntentHeader` parameter is unchanged.

## Check order and refusals

### The shared lane-0 prefix (before any intent kind)

`Host::ingest` (`src/host/admission.rs:46-91`), in order; the first failure wins
and nothing is staged:

| # | check | refusal | source |
|---|---|---|---|
| 1 | host closed | `Err(HostError::Closed)` (not a receipt) | `admission.rs:52-54` |
| 2 | `check_time(now_ms)` | `Err(HostError::TimeRegression)` | `:55`; `src/host.rs:1210` |
| 3 | session bound | `Refused { Rejected(Unauthenticated) }` | `:62-64` |
| 4 | intent rate budgets (frames and bytes) | `Refused { Rejected(RateLimited) }` | `:67-71` |
| 5 | frame cap | `Refused { Rejected(FrameTooLarge) }` | `:72-74` |
| 6 | ingress caps (per peer and host) | `Refused { Rejected(QueueFull) }` | `:75-82` |
| 7 | staged | `Ok(Staged)` | `:83-90` |

`Host::admit` (`admission.rs:250-611`), shared steps for every lane-0 intent, in
order; the first failure wins and the sim never runs:

| # | check | refusal | source |
|---|---|---|---|
| 1 | decode in the session's codec (v4 `codec_v4`, v3 `codec_v3` + `body.into()`, else host v1/v2 mapped to the v4 body) | `Rejected(map_codec(e))`, `seq: None` (`FrameTooLarge`/`UnsupportedVersion`/`WrongDirection`/`UnknownMessage`/`Malformed`/`LimitExceeded`, `src/host/frames.rs:19-28`) | `:262-272`; `decode` `:160-199` |
| 2 | session exists and `frame.epoch == session.epoch` | `Rejected(SessionExpired)`, `seq: Some(frame.seq)` | `:273-288` |
| 3 | canonical bytes + retry cache, cache-first: identical canonical → `cache_hit` (no re-execution); differing → `fence(peer)` + `SeqConflict`; then `SeqExhausted`, `SeqGap`, `StaleSeq` | `Rejected(SeqConflict=11 / SeqExhausted=14 / SeqGap=12 / StaleSeq=13)` | `:294-327`; `canonical` `:203-247`; `cache_hit` `:665-723` |
| 4 | freshness against `server_tick()` | `Rejected(FutureTick=16)` / `Rejected(StaleTick=15)` | `:328-335` |
| 5 | resolution (mapping, grants, control, rights) — per intent below | per intent below | `:336-347` |
| 6 | gameplay classification — per intent below | per intent below | `:348-427` |
| 7 | reservation, `accepted_room()` | `Step::Blocked` → `AdmissionResult { status: Rejected(QueueFull=2), retained_in_ingress: true }` | `:429-435`; `:118-134`; `src/host/accept.rs:307-340` |

### Per intent: from resolution to the one entry

Codes are the wire codes of `crates/crpg-net/src/protocol.rs:385-435` (v1/v2) and
`crates/crpg-net/src/protocol_v3.rs:522-586` (v3/v4). `code(e)` is
`src/host/receipts.rs:76-89` (the nine named `CombatError`s map to `21..=29`,
everything else `IllegalAction`); `refusal_code(v3, e)` (`receipts.rs:93-99`) is
`code(e)` for v3/v4 and always `IllegalAction` for v1/v2.

| intent (wire) | step 5 resolution | step 6 classification | reaches the entry? | execution | evidence |
|---|---|---|---|---|---|
| v1/v2 `DeclareAction { ability, target }` (tag 0; body map `admission.rs:192-197`) | `resolve_action` (`src/host/resolve.rs:26-38`): actor map + `present && action_actor` + control, then target map + `present && action_target`; any failure → `NotAuthorized=17` (`admission.rs:341`, v1 projection `receipts.rs:103-135`) | `validate_action` (`admission.rs:361`; `crates/crpg-sim/src/combat/plan.rs:252`). v1/v2 has no approach branch (`:373`, `:380-386` need v4): `Err(e)` → terminal `(refusal_code(false, e) = IllegalAction=18, Some(e))` (`:387`) | yes: `combat.use_ability` (`to_operation`) | entry, `Origin::Peer` | `Accepted::Combat { operation, outcome }` |
| v3/v4 `DeclareAction` | `resolve_v3` (`resolve.rs:72-83`): actor in the session's area (`:59-66`) + grants + control (`:67-70`), target in area + `present && action_target` (`:73-77`); else `NotAuthorized=17` | `validate_action`; v4 branches: RT out-of-range twin → approach (`:380-386`, `approachable` `resolve.rs:169-177`); v4 TB walk-up → rewrite to `Intent::Move` + `turn_strike` (`:373-380`, `:391-396`, `turn_approach` `src/host/approach.rs:187`); else terminal `(code(e), Some(e))` (`:387`) | yes: `combat.use_ability`; approach commits its own record (`:441-484`) with `Accepted::Combat { operation, outcome: None }` | entry (or the approach branch) | `Accepted::Combat` |
| v1/v2/v3/v4 `EndTurn` (tag 1) | `resolve_action:39` / `resolve_v3:84` → `combat.end_turn`; failures `NotAuthorized=17` | `validate_action`; `Err` → terminal as above | yes | entry | `Accepted::Combat`, `outcome: None` |
| v3/v4 `Stop` (tag 2; v1/v2 cannot decode it — `crates/crpg-net/src/codec.rs:212-219`) | `resolve_v3:85` → `combat.stop`; `NotAuthorized=17` | `validate_action`; TB `Stop` → `(code(WrongMode)=WrongMode=22, Some)` | yes | entry | `Accepted::Combat`, `outcome: None` |
| v3/v4 `Pause` (tag 3) | `resolve_v3:86-88`: needs `v3.rights.pause`, else `NoPauseRight=30`; uncontrolled actor `NotAuthorized=17` first (`:66-70`) | none | **no** (A1.9) | `set_paused(PauseReason::Player)` when not paused (`admission.rs:567-572`; `src/host/pacing.rs:157-168`) | `Accepted::Control { actor, Pause }` |
| v3/v4 `Unpause` (tag 4) | `resolve_v3:87-88`: needs `v3.rights.unpause`, else `NoPauseRight=30` | none | **no** | `resume_timer()` when paused (`:573-578`; `pacing.rs:171`) | `Accepted::Control { actor, Unpause }` |
| v3/v4 `RequestMode { mode }` (tag 5) | `resolve_v3:89-90`: needs `v3.rights.pause`, else `NotAuthorized=17` | none | **no** | `history.request_mode` (`:516-531`; `crates/crpg-sim/src/history/world.rs:664`): `Err(HistoryError::Combat(e))` → `reject(refusal_code(v3, e), Some(e))`; other `Err` → `Step::Blocked` | `Accepted::Control { actor, RequestMode }` |
| v4 `DeclareMove { destination }` (lane 0, tag 6; v3 cannot decode it — `resolve.rs:152-164`) | `resolve_v3:94-96` (actor checks only); `NotAuthorized=17` | (a) `validate_action(EndTurn { actor })` → `(code(e), Some(e))` (`:408-409`); (b) `plan_route(..., RouteTag(seq))` → `(IllegalAction=18, None)` (`:410-417`); (c) `validate_move` → `Err(MoveError::Combat(e))` → `(code(e), Some(e))`, other `Err` → `(IllegalAction=18, None)` (`:418-422`) | **no** (A1.9) | `history.perform_move(actor, &route)` (`:535-564`; `crates/crpg-sim/src/history/world.rs:127`): `Move(MoveError::Combat(e))` → `reject(code(e), Some(e))`; `Move(_)` → `reject(IllegalAction)`; other `Err` → `Step::Blocked` | `Accepted::Control { actor, DeclareMove }` |

Every accepted intent then runs the commit tail `commit_accepted`
(`src/host/accept.rs:36-78`): `after_commit` (auto-pause + turn timer, step 1 of
the tail, `src/host/pacing.rs:192-269`), the capture record before the sim
acknowledgement (`accept.rs:86-265`; outcome cross-check `src/host/records.rs:
68-102`), page events read, `history.acknowledge(after)` (`accept.rs:56-59`), the
`PeerCommand` page pass, and `finish_host_operation(HostOp::Action, after)` for a
pass that journaled (`accept.rs:64-77`).

### The one entry's order (A1.3, `Host::apply_operation`)

| # | A1.3 step | check | refusal |
|---|---|---|---|
| 0 | — (host policy) | `self.closed` | `Err(HostError::Closed)` |
| 1 | 1 | `registry.admit(op)`: `crpg_data::is_operation_id` first (`crates/crpg-data/src/ir.rs:381-390`), then lookup (`registry.rs:151`) | `Refused(Sim(BadOperationId \| UnknownOperation))`, `step() == 1` |
| 2 | 2 | argument categories, call size, target rule (`registry.rs:151-170`) | `Refused(Sim(Arguments(e) \| CallTooLarge \| Target))`, `step() == 2` |
| 3 | 3 | `Origin::Peer`: the session is bound and `session.control` (`binary_search`) holds `operation.actor`; `Origin::Host`: passes | `Refused(Authority)`, `step() == 3` |
| 4 | — (host policy) | `accepted_room()` (`Origin::Peer`) or `reserve_host_record()` (`Origin::Host`) | `NoRoom` (peer) / `Err(HostError::CaptureFull \| CounterExhausted)` (host) |
| 5 | 4–7 | `history.apply_operation(&self.registry, op)` (`crates/crpg-sim/src/history/apply.rs:26-58`): precondition (4), staged run under the unit budget (5), declared-change check (6), commit (7) | `Refused(Sim(Precondition(r) \| Run(r) \| Budget \| NotAllowedChange { .. } \| Commit(e)))`, `step()` 4, 5, 6 or 7 |
| 6 | 8 | the tail: `Origin::Peer` → `commit_accepted` (capture, cache insert `accept.rs:250-262`, `next_new_seq = seq + 1` `:251`); `Origin::Host` → `complete_host_op` (`ops.rs:219-230`) | publication faults are `Err(HostError)` (host fault policy, `crates/crpg-server/AGENTS.md`), never a refusal |

### AT3's three two-fault cases and the expected winning step

| two faults | checks that fail | winning step | expected |
|---|---|---|---|
| unknown id **and** an uncontrolled actor | step 1 and step 3 | **step 1** (`admit` runs before authority) | `Refused(Sim(UnknownOperation))`, `step() == 1` |
| wrong argument category **and** an uncontrolled actor | step 2 and step 3 | **step 2** | `Refused(Sim(Arguments(_)))`, `step() == 2` |
| an uncontrolled actor asking `rest.take` during an encounter | step 3 and step 4 | **step 3** (authority precedes the handler's precondition) | `Refused(Authority)`, `step() == 3` |

## T195a — `Accepted` evidence (`crpg-server`)

### Interface

The `Accepted` and `ControlKind` types of Shared interface, in `src/host.rs`
beside `Intent`/`Resolved` (`:875-895`). `src/host/records.rs`:

```rust
pub(super) fn involved_entities(world: &World, evidence: &Accepted) -> BTreeSet<EntityId>;
```

`src/host/accept.rs`: `commit_accepted` and `capture_accepted` as in Shared
interface. `src/host/operations.rs` does not exist yet in this part.

### Behaviour

- **A-1 Evidence sets.** `involved_entities` matches `Accepted`: `Combat` with
  `operation.target = Some(t)` → `{operation.actor, t}` ∪ active head;
  `Combat` with `target = None` and `Operation(op)` → `{op.actor}` (plus
  `op.target` when `Some`) ∪ active head; `Control { actor, .. }` → `{actor}` ∪
  active head (`records.rs:28-30` keeps the incoming `combat.active`). This is
  exactly the pre-change sets of `records.rs:17-32` for every case a v1–v4
  command can produce.
- **A-2 The outcome folds into `evidence`.** `capture_accepted` calls
  `capture_outcome(evidence.outcome(), &events)` where `outcome()` is `Some`
  only for `Accepted::Combat { outcome: Some(..) }`; the `(None, None)` path and
  the cross-check are unchanged (`records.rs:68-102`).
- **A-3 Call-site mapping, behaviour-neutral.** `admission.rs:488-493` (the
  synthetic `Stop`) is deleted. The four control arms build
  `Accepted::Control { actor: resolved.actor, kind: … }`; the action arm and the
  real-time approach branch (`:483`) build
  `Accepted::Combat { operation: action.to_operation(), outcome }`; the
  `outcome` local (`:494-579`) is folded into the evidence. The turn-based
  approach's `turn_strike` (`:585-590`) and the approach bookkeeping
  (`:594-606`) are untouched in this part (they still read `Intent::Action`).
- **A-4 No capture byte changes.** `CapturedRecord` (`src/capture.rs:137-160`)
  holds no evidence field; the record JSON, the delivery frames and every bound
  (`capture.rs:36-72`) are unchanged. AT1's host goldens pass byte-identical.

### Tests

`tests/host_evidence.rs` (implementer) and `tests/host_evidence_contract.rs`
(second model). Fixtures: `tests/support/mod.rs` `a()` (`:15`), `b()` (`:19`),
`full_grants()` (`:70`), `tb3_value()` (`:74`), `rt3_value()` (`:85`),
`history_of` (`:130`), `fixture()` (`:139`).

- **E1 `a_control_command_records_actor_and_head_only`** (A-1, AT1). A v3
  session bound on `fixture()` with `full_grants()` and `set_control(&[a()])`
  (`src/host/bindings.rs:496`); submit a v3 `Pause` intent (seq 1) and pump.
  Expected: `Applied`; one capture record with `outcome == None`,
  `history_start == history_end`; `views[0].health` is exactly the requester's
  and the active head's rows in ascending `NetId` — byte-identical to the
  pre-change record (the synthetic `Stop` shape).
- **E2 `a_combat_command_keeps_actor_target_and_head`** (A-1, AT1). A v1
  session on `fixture()`; `DeclareAction { ability: strike, target: b() }` by
  `a()` (the head; `strike` is the fixture's ability ULID,
  `tests/fixtures/three_combatants.json` — the granted set is `u(603..=605)`,
  `tests/support/mod.rs:58-68`). Expected: `Applied`; `outcome` is
  `Some(CapturedOutcome { actor: a(), target: b(), .. })`; `views[0].health`
  is `{a(), b(), active}` in ascending `NetId`.
- **E3 `end_turn_evidence_is_actor_and_head`** (A-1, AT1). `EndTurn` by the
  head. Expected: `Applied`, `outcome == None`, `views[0].health` is
  `{actor, next active head}` — the pre-change `EndTurn { actor }` shape.
- **E4 `declare_move_records_control_evidence`** (A-1, AT1). A v4 session on
  `mv3_value()` (`tests/support/mod.rs:121`) with a bound nav; a `DeclareMove`
  accepted at the route stage. Expected: `Applied`; one `Moved` event in
  `record.events`; `outcome == None`; `views[0].health` is `{actor, active}` —
  the pre-change synthetic-`Stop` shape.
- **E5 `a1_host_goldens_and_refusal_suites_are_byte_identical`** (AT1). No new
  assertions: every existing `crpg-server` suite passes **unedited** (the only
  file edit of this part is `src/host/tests/g03_host_records.rs:207-214`, one
  call shape), and `git diff` shows no golden or fixture byte moved.

### Owns

- src/host.rs
- src/host/accept.rs
- src/host/records.rs
- src/host/admission.rs
- src/host/tests/g03_host_records.rs
- tests/host_evidence.rs
- tests/host_evidence_contract.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## T195b — the one operation entry (`crpg-server`)

### Interface

The `OperationOrigin`, `OperationOutcome`, `OperationRejection` types and the
three `Host` methods of Shared interface. New child `src/host/operations.rs`
(header `//! A1.3's one operation entry (F0e).`, explicit `use` lines only), one
`mod operations;` line in `src/host.rs`'s list (`:53-74`, sorted: after
`movement`, before `ops`), the `registry: OperationRegistry` field on `Host`
(`:971-1019`), and `HostError::RegistryLocked` (`:583-656`).

### Behaviour

- **B-1 The order** is exactly the table above ("The one entry's order"). Steps
  1–2 are `registry.admit` (`crates/crpg-sim/src/operation/registry.rs:151`);
  step 3 is `Origin::Peer` ⇒ `self.sessions.get(&peer)` is `Some` and
  `session.control.binary_search(&operation.actor).is_ok()` (`src/host/grants.rs`
  not involved: grants are disclosure, not authority — open question 10); step
  4–7 is `self.history.apply_operation(&self.registry, operation)`; step 8 is the
  tail.
- **B-2 `Applied` to `Accepted`.** On `Applied::Combat(outcome)` the tail's
  evidence is `Accepted::Combat { operation: operation.clone(), outcome }`; on
  `Applied::Done` it is `Accepted::Operation(operation.clone())`. Combat
  built-ins never return `Applied::Done` (T182d C-5).
- **B-3 `Origin::Peer`'s tail** is `commit_accepted` with a private
  `CommandHeader { epoch, seq }` shim (`IntentHeader`, `src/host.rs:852-873`) and
  the origin's canonical bytes. `before` is `history.last_sequence()` taken
  immediately before `apply_operation`. `Applied(Applied)` means the capture
  record, cache insert and `next_new_seq = seq + 1` happened
  (`src/host/accept.rs:250-262`).
- **B-4 `Origin::Host`'s tail** is `complete_host_op(op, before)`
  (`src/host/ops.rs:219-230`), which runs the page pass and `finish_host_
  operation`; a zero-event operation publishes and records nothing
  (`ops.rs:244-248`), unchanged.
- **B-5 A refusal runs no tail.** `Refused(..)` leaves the sim, the capture
  journal and `authority_hash()` unchanged (the sim's own guarantee,
  `crates/crpg-sim/src/history/apply.rs:23-25`); the wire rejection for a v1–v4
  command is `admit`'s business (T195c).
- **B-6 `run_host_action`** (`src/host/ops.rs:69-87`) becomes: map `action`
  through `CombatAction::to_operation` (T182d), call `apply_operation(
  OperationOrigin::Host(op), …)`, then map the result: `Applied(Applied::Combat(
  outcome))` → `Ok(outcome)`; `Applied(Applied::Done)` → `Err(HostError::
  Invariant("host action produced no combat outcome"))`; `Refused(Sim(
  Precondition(HandlerRefusal::Combat(e)) | Run(HandlerRefusal::Combat(e)) |
  Commit(HistoryError::Combat(e))))` → `Err(HostError::Combat(e))`;
  `Refused(Sim(Commit(_)))` → `Err(HostError::Invariant("history refused a host
  operation"))` (today's `:83` text); `Refused(Sim(NotAllowedChange { .. }))`
  → `Err(HostError::Invariant("combat built-in changed an undeclared store"))`
  (unreachable; T182d C-4 panics in `perform_action`, the host reports — open
  question 7); `Refused(Sim(steps 1–2)) | Refused(Authority) | NoRoom` →
  `Err(HostError::Invariant("host operation failed admission"))` (unreachable:
  `to_operation` of a `CombatAction` always passes 1–2 and a `Server` origin
  passes 3). `HostError::Closed` and `reserve_host_record` keep their order and
  text (`:74-77`), so `host_ops.rs:546` (`host_action_precedence`) is unchanged.
- **B-7 Registry.** `assemble` (`src/host.rs:1042`) sets
  `registry: OperationRegistry::builtins()`; `set_registry` replaces it once and
  then returns `Err(HostError::RegistryLocked)`; `registry()` returns it. The
  registry is never in `World`, the journal, a capture or a checkpoint (T182
  Reading 13).
- **B-8 Nothing else moves.** `tick` (`ops.rs:30-48`), `request_mode`
  (`:95-112`), the movement APIs (`src/host/movement.rs`), lane 1
  (`src/host/lane1.rs`) and the page pass (`src/host/pages.rs`) are unchanged.

### Tests

`tests/host_operation.rs` (implementer) and `tests/host_operation_contract.rs`
(second model), through the public API. Bindings: `bind_v3_peer`
(`src/host/bindings.rs:161`), `set_control` (`:496`). Argument recipes (Reading
13), in a test helper `fn arg(json: &str)` that inserts
`serde_json::from_str::<_>(json)` into `op.args` (the `DataValue` type is
inferred, `crates/crpg-data/src/types.rs:156-186`): an `ObjectRef` for
`rest.take`'s `rest` is `{"type":"object_ref","value":"<canonical ULID text>"}`,
or move the `ability` entry of `CombatAction::UseAbility { .. }.to_operation()`;
a wrong-category value is `{"type":"unsigned","value":7}`.

- **O1 `unknown_id_is_refused_at_step_1`** (AT3). `apply_operation(Peer { peer,
  epoch, seq: 1, canonical: vec![] }, &op("game.nope", a(), None, {}))` on
  `fixture()`. Expected: `Ok(Refused(r))`, `matches!(r, Sim(UnknownOperation))`,
  `r.step() == 1`, `r.to_string() == "UnknownOperation at operation/1"`;
  `authority_hash()` unchanged.
- **O2 `bad_operation_id_is_refused_at_step_1`** (AT3, A1.1). Id `"no_dot"` and
  a 65-byte id. Expected: `Sim(BadOperationId)`, `step() == 1`; hash unchanged.
- **O3 `wrong_argument_category_is_refused_at_step_2`** (AT3). `rest.take` with
  `rest` = `{"type":"unsigned","value":7}`. Expected: `Sim(Arguments(_))`,
  `step() == 2`, `to_string() == "Arguments at operation/2"`; hash unchanged.
- **O4 `rest_in_an_encounter_is_refused_at_step_4`** (AT3). `fixture()` (a live
  turn-based encounter), actor `a()` controlled by the peer; `rest.take` with
  `rest` = an `ObjectRef` of `u(700)`. Expected: `Sim(Precondition(Rule(
  "rest.in_encounter")))`, `step() == 4`; hash unchanged.
- **O5 `uncontrolled_actor_is_refused_at_step_3`** (AT3). A peer whose
  `control` excludes `a()`; `combat.end_turn` for `a()`. Expected:
  `Refused(Authority)`, `step() == 3`, `to_string() == "Authority at
  operation/3"`; hash unchanged.
- **O6 `unknown_id_with_uncontrolled_actor_reports_step_1`** (AT3 two-fault 1).
  O1's operation with O5's peer. Expected: `Sim(UnknownOperation)`, `step() == 1`.
- **O7 `wrong_argument_with_uncontrolled_actor_reports_step_2`** (AT3
  two-fault 2). O3's operation with O5's peer. Expected: `Sim(Arguments(_))`,
  `step() == 2`.
- **O8 `uncontrolled_actor_rest_in_encounter_reports_step_3`** (AT3 two-fault
  3). O4's operation with O5's peer. Expected: `Refused(Authority)`,
  `step() == 3` (the step-4 precondition never runs).
- **O9 `an_operation_applies_through_the_command_tail`** (B-2, B-3). The
  fixture is `rest_value()`, a local helper: `tb3_value()` with the encounter
  released (delete `world.combat`, `world.combatants`, `world.interners` and
  empty `world.timeline`) plus one creature record for entity index 3, built
  exactly as `tests/host_v3_session.rs:1330-1352`
  (`c2_fact_families_and_non_combatants` does it). Submit `rest.take` with
  `rest` = `{"type":"object_ref","value":<u(799) text>}` for `eid(3)` via
  `Origin::Peer` (seq 1). Expected: `Ok(Applied(Done))` (an unmatched rest id
  still succeeds — T182e R-5); one capture record with `outcome == None` and
  one `HistoryEvent::Operation { id: "rest.take", .. }` in `record.events`;
  `executions() == 1` (`src/host.rs:1126`); `authority_hash()` moved. The retry
  cache is `admit`'s step 3, so this test asserts only the accepted path.
- **O10 `a_host_operation_records_a_host_record`** (B-4). The same operation on
  `rest_value()` via `Origin::Host(HostOp::Action)`. Expected:
  `Ok(Applied(Done))`; one `CaptureEntry::Host` record with `op: Action` and
  the `Operation` envelope; `executions()` unmoved (a host op is never a peer
  command, `crates/crpg-server/AGENTS.md`); a zero-event operation (e.g. a
  real-time `combat.stop`, which journals nothing) adds no record
  (`src/host/ops.rs:244-248`).
- **O11 `host_action_keeps_its_surface`** (B-6, AT1). `host_action` on a legal
  `EndTurn` and on an illegal `UseAbility` (out of turn). Expected: identical to
  `host_ops.rs` today — `Ok(Some(_))`/`Ok(None)` for the legal one with its
  `HostOp::Action` record, `Err(HostError::Combat(e))` with `authority_hash()`
  and `last_combat_error()` (`src/host.rs:1176`) unchanged for the refused one.
- **O12 `entry_precedence_matches_host_action_precedence`** (B-6). The pairs
  `host_ops.rs:546` (`host_action_precedence`) pins today: a full capture
  journal beats a combat refusal (`CaptureFull` for both a valid and an invalid
  action, `:565-570`) and a combat refusal returns once room exists (`:574-582`);
  with the journal full and the host shut down everything is `Closed`
  (`:609-619`). The same pairs through `apply_operation(Origin::Host(..), …)`
  give the same results.
- **O13 `apply_operation_on_a_closed_host_is_closed`** (B-1). After `shutdown`
  (`src/host/ops.rs`), any origin: `Err(HostError::Closed)`, nothing consumed.
- **O14 `no_room_is_reported_and_commits_nothing`** (B-1). Fill the capture
  journal as `host_ops.rs:547-563` does (4,096 `EndTurn` commands,
  `MAX_CAPTURE_RECORDS`) or as `host_v3_publish.rs:1922`
  (`d_capture_full_blocks_an_accepted_v3_intent_and_decodes_its_seq`) does, then
  submit `rest.take` via `Origin::Peer`. Expected: `Ok(NoRoom)`;
  `authority_hash()`, `executions()` and `last_capture()` unchanged.
- **O15 `a1_host_goldens_and_refusal_suites_are_byte_identical`** (AT1). No new
  assertions: every existing suite passes; only `tests/run_source_rules.rs`'s
  two required lists (`:253-274`, `:293-315`) and `src/host.rs`'s `mod` list are
  edited in existing files.

### Owns

- src/host.rs
- src/host/operations.rs (new)
- src/host/ops.rs
- src/host/admission.rs
- tests/run_source_rules.rs
- tests/host_operation.rs
- tests/host_operation_contract.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## T195c — the v1–v4 mapping and AT20 (`crpg-server`)

### Interface

The `Intent` and `Resolved` shapes of Shared interface (`src/host.rs:875-895`).
`src/host/resolve.rs`: `resolve_action` (`:17-46`) and `resolve_v3` (`:52-99`)
build `Resolved { actor, intent: Intent::Operation(action.to_operation()),
combat: Some(action) }` for `DeclareAction`/`EndTurn`/`Stop`, and `combat: None`
for the four controls. `src/host/admission.rs`: the changes below.

### Behaviour

- **C-1 Classification reads `Resolved.combat`.** `admission.rs:356-360` becomes
  `if let Some(action) = &resolved.combat` and the body is unchanged
  (`validate_action`, `window`, `turn_approach`, `approachable`, the `turned`
  rewrite at `:391-396`, which sets `intent = Intent::Move(destination)` and
  `turn_strike = Some(action.clone())`). The `DeclareMove` block (`:402-427`)
  is unchanged.
- **C-2 The operation arm goes through the entry.** `admission.rs:494-513`
  becomes: `match self.apply_operation(OperationOrigin::Peer { peer, epoch:
  frame.epoch, seq: frame.seq, canonical: canonical.clone() }, &operation)`:
  - `Ok(Applied(_))` → `removed(seq, ReceiptStatus::Applied, false)` (`:607`);
  - `Ok(NoRoom)` → `Step::Blocked` (unreachable: `accepted_room` at `:434`
    already blocked);
  - `Ok(Refused(Sim(Precondition(HandlerRefusal::Combat(e)) |
    Run(HandlerRefusal::Combat(e)) | Commit(HistoryError::Combat(e)))))` →
    `self.reject(peer, &frame, canonical, refusal_code(v3, &e), Some(e),
    now_ms, false)` — today's code, `last_combat_error` and cache behaviour
    (`:499-510`, `:618-661`);
  - `Ok(Refused(Sim(Commit(_))))` (non-`Combat`) → `Step::Blocked` (today's
    `:512`);
  - `Ok(Refused(Sim(NotAllowedChange { .. })))` → `Err(HostError::Invariant(
    "combat built-in changed an undeclared store"))`;
  - `Ok(Refused(Sim(steps 1–2) | Authority)) | Ok(Refused(Sim(Precondition|
    Run(Rule(_)|Budget))))` → `Err(HostError::Invariant("mapped combat operation
    failed the entry"))` (unreachable: v1–v4 verbs map only to `combat.*`, which
    pass 1–2 and whose refusals are `Combat`; F0h replaces this arm with the v5
    refusal mapping).
- **C-3 Evidence and bookkeeping.** The evidence match (`:488-493`) is gone; the
  entry supplies the evidence (B-2). The approach bookkeeping (`:594-606`)
  becomes `if let (Intent::Operation(_), Some(action)) = (&resolved.intent,
  &resolved.combat)` and keeps its `matches!(action, CombatAction::UseAbility
  { ability, target, .. } …)` body. The approach branch (`:441-484`) keeps
  `commit_accepted(…, &Accepted::Combat { operation: action.to_operation(),
  outcome: None }, before)` and its direct `history.perform_action(&Stop)`
  (`:456`, Reading 9).
- **C-4 Today's precedence is preserved** (A1.5). For every v1–v4 intent the
  checks run in exactly the order of the two tables above: a doubly-bad v4
  intent still reports the earlier wire check (the `d11_intent_precedence` rows
  of `tests/host_v3_publish.rs:1796`), and `refusal_code`/`code`
  (`src/host/receipts.rs:76-99`) are untouched.
- **C-5 AT20's host half.** `Intent` lists exactly `Operation`, `Pause`,
  `Unpause`, `Mode`, `Move` (A1.9's four controls and one operation variant);
  no sixth variant may be added (A0 (b)).

### Tests

`tests/host_operation_mapping.rs` (implementer) and
`tests/host_operation_mapping_contract.rs` (second model), through the public
API; one in-crate unit group `src/host/tests/g20_intent_vocabulary.rs` (AT20).

- **M1 `v1_declare_action_maps_to_combat_use_ability`** (C-2, AT1). The exact
  bytes `tests/host_capture.rs:640`'s `valid_action_applied_through_bytes`
  submits on a v1 session. Expected: `Applied`; capture record, delivery frames
  and `authority_hash()` byte-identical to the pre-change run (the suite itself
  is the golden and passes unedited); the record's `outcome` is the same
  `CapturedOutcome`.
- **M2 `end_turn_and_stop_map_to_the_builtins`** (C-2, AT1). v3 `EndTurn` and
  `Stop` intents. Expected: `Applied`; an RT `Stop` clears the standing order
  exactly as today and journals nothing (`crates/crpg-sim/AGENTS.md`: "`Stop` …
  journal nothing"); captures and hashes unchanged.
- **M3 `each_refusal_keeps_todays_code`** (C-4, AT1). One assertion per refusal
  row: v1 illegal action → `Rejected(IllegalAction=18)`; v3 illegal action →
  `Rejected(code(e))` (e.g. `WrongMode=22` for a TB `Stop`); `Pause` without the
  right → `NoPauseRight=30`; unmapped actor → `NotAuthorized=17`; `SeqGap=12`;
  `FutureTick=16`; a v4 `DeclareMove` failing `plan_route` → `IllegalAction=18`.
  Each expected code equals the pre-change suite's expectation
  (`tests/host_capture.rs:2098` `error_precedence_matrix`,
  `tests/host_v3_publish.rs:1796` `d11_intent_precedence`).
- **M4 `doubly_bad_intents_get_todays_code`** (C-4, A1.5). The two-fault rows of
  `d11_intent_precedence` (`tests/host_v3_publish.rs:1796`): uncontrolled actor
  `Pause` → `NotAuthorized` before `NoPauseRight`; future tick with no right →
  `FutureTick`; seq gap with an unmapped actor → `SeqGap` with no cache entry.
- **M5 `a_combat_refusal_sets_last_combat_error_and_a_host_one_does_not`**
  (C-2). A refused v1 command sets `last_combat_error()`; the same action via
  `host_action` leaves it `None` (the `crates/crpg-server/AGENTS.md` trap).
- **M6 `intent_vocabulary_lists_the_controls_and_one_operation`** (AT20, in
  `src/host/tests/g20_intent_vocabulary.rs`). The function
  `fn intent_kind(intent: &Intent) -> u8` is exactly
  `match intent { Intent::Operation(_) => 1, Intent::Pause => 2,
  Intent::Unpause => 3, Intent::Mode(_) => 4, Intent::Move(_) => 5 }` — **no
  wildcard** — and returns 1..5 for one value of each; a sixth variant or a
  removed one breaks the match at compile time. (The v5 intent body half of
  AT20 is F0g's.)
- **M7 `a1_host_goldens_and_refusal_suites_are_byte_identical`** (AT1). Every
  existing `crpg-server` and `crpg-net` suite passes unedited; no golden,
  fixture or checkpoint byte moved (`git diff --exit-code` over
  `crates/crpg-sim/tests/goldens`, `crates/crpg-testkit/goldens` and the
  checked-in `tests/fixtures/`).

### Owns

- src/host.rs
- src/host/admission.rs
- src/host/resolve.rs
- src/host/operations.rs
- src/host/tests/g20_intent_vocabulary.rs
- tests/host_operation_mapping.rs
- tests/host_operation_mapping_contract.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## Errors

| Value | `Display` | `source()` |
|---|---|---|
| `OperationRejection::Authority` | `Authority at operation/3` | none |
| `OperationRejection::Sim(r)` | `r`'s own text (`<Variant> at operation/<step>`, `crates/crpg-sim/src/operation/mod.rs:154-159`) | `r`'s source |
| `HostError::RegistryLocked` | `RegistryLocked at host/admission` (the existing `HostError` form, `src/host.rs:583-584`, `:658-689`) | none |

No `CombatError`, `HistoryError`, `OperationRefusal`, `RegistryError`,
`RejectionCode`/`CodeV3` variant or text changes; `HostError`'s `Display` gains
exactly one arm. `AdmissionResult`, `PumpSummary` and `IngestDisposition`
(`src/host.rs:399-447`) keep the frozen v1 `ReceiptStatus` and their exact
shapes.

## What must not change

- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, and every checked-in fixture and checkpoint
  byte, byte for byte, after every part (AT1: "a golden that moves is a defect
  in the migration, never a re-baseline").
- Every existing test and test-support file, byte for byte, except exactly
  these allowed edits: (a) `src/host/tests/g03_host_records.rs:207-214`, one
  `commit_accepted` call gaining the `Accepted` shape (T195a); (b)
  `tests/run_source_rules.rs:253-274` and `:293-315`, the two required lists
  gaining `"host/operations.rs"` (T195b). Any other failing or edited existing
  test is a stop-and-report.
- Every existing public signature of `crates/crpg-server` (the additions above
  are additive; `Host::new`/`from_history` are untouched), `CapturedRecord`/
  `HostRecord`/`CaptureEntry` (`src/capture.rs:74-201`) and their caps
  (`capture.rs:36-72`), the checkpoint and save bytes
  (`host_records_contract.rs` s2/s4, `host_save.rs::payload_layout_matches_
  hand_built_bytes`), every refusal code and every pinned precedence pair
  (`host_capture.rs:2098`, `host_v3_publish.rs:1796`, `host_lane1.rs:1551`,
  `host_ops.rs:546,626`, `host_pause.rs:1344`, `host_v3_session.rs:1161`,
  `host_v4_session.rs:1346`, `host_transfer.rs:1391`, `host_approach_tb.rs:795`).
- `crpg-sim`, `crpg-net`, `crpg-data`, `crpg-rules`, `crpg-core`, `crpg-script`,
  `crpg-ai`, `crpg-godot`, `crpg-cli`: no change. No new dependency (the host
  keeps its `crpg-core`/`crpg-sim`/`crpg-net` edge list). No `HashMap`/`HashSet`
  or float in new code (the determinism lint).
- The one-legality-source rule: no host copy of a `validate_action` stage; the
  entry's step 4 is the sim's (`crates/crpg-server/AGENTS.md` invariant 2;
  `crates/crpg-sim/AGENTS.md` invariant 12).
- `#[cfg(test)] mod tests;` stays the last item of `src/host.rs` (`:1220`); new
  `host/` children import by name and widen only to `pub(super)`.

## Definition of done

After every part (the `crates/crpg-server/AGENTS.md` gate), and the named tests
of that part green:

```
cargo fmt --all
cargo clippy -p crpg-server --all-targets --locked -- -D warnings
cargo test -p crpg-server --test host_capture --locked
cargo test -p crpg-server --test host_save --locked
cargo test -p crpg-server --test host_quic --locked
cargo test -p crpg-server --test host_quic_move --locked
cargo test -p crpg-server --test server_binary --locked
cargo test -p crpg-server --locked
cargo build --release --locked -p crpg-server --bin crpg-server
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
```

After T195c also `git diff --name-only <base>`: only the Owns files of the
parts. `<base>` is `8f393c92` or later. Documentation (signed, in the part
named): `docs/architecture/crpg-server.md`'s file map gains the
`host/operations.rs` row (T195b) and an "One operation entry" section (T195b);
`crates/crpg-server/AGENTS.md` gains each part's public names and, under known
traps: the registry is built once and never replaced after `set_registry`
returns `Ok`; every operation enters through `Host::apply_operation` and a new
command path must reach one of the two tails; the synthetic `Stop` is gone —
controls are `Accepted::Control`; a refusal names its step and commits nothing;
the approach's order-clearing `Stop` is the one remaining direct
`perform_action` call and why (byte-identical publication).

## Out of scope

- The v5 wire: the `Operation` intent, its result, its step-naming refusal
  codes and the wire bound (F0g); the AT20 half over the v5 intent body (F0g).
- Host v5 sessions: offered operations, declared facts, presentation tables,
  preview answers, and the v5 decode/resolve arm of `admit` (F0h). F0h's arm
  replaces C-2's unreachable mapping branch and resolves to
  `Intent::Operation`.
- Page-called operations and page atomicity (F0i, F0f): the page pass will
  compose the entry's steps 1–6 against its staged state and commit once; F0e
  keeps those steps separable (B-1's table) but exposes one entry only.
- The registry built from the game definition at `start`/`attach`, seat-plan
  grants and the digest (F0l); only the one-shot `set_registry` seam is here.
- X3 and Lua registration (F13, X1); replay re-running handlers from the
  journal; context methods for variables/items (F3, F4, F8); rest kinds and
  recovery (F2, F3).
- Lane-1 movement (`ingest_move`, `decide_move_window`, receipts): a control
  under A1.9, `src/host/lane1.rs` unchanged. `request_mode`, pause, `move_to`/
  `halt`/`host_move` and the turn timer's *scheduling* stay host policy.
- The `crpg-data` `not_executed` row for `on_rest` pools
  (`crates/crpg-data/src/runnable.rs:203-209`) — its owner changes when
  `rest.take` becomes player-reachable (F0h/F0i), not here.

## Open questions for the architect

Every place I had to choose; options and my pick.

1. **Where the registry lives.** (a) a parameter of `Host::new`/`from_history`
   (strictest "built at start", but edits ~50 call sites across ~30 test files
   and breaks "suites pass unchanged" literally); (b) **my pick**: a `Host`
   field defaulting to `OperationRegistry::builtins()` plus a one-shot
   `set_registry` that F0l's `attach` calls; (c) a per-call parameter like the
   sim's `apply_operation(registry, …)` (no "one registry" enforcement).
2. **`HostError::RegistryLocked` vs a doc-only one-shot rule.** Pick: the typed
   variant (fail-closed, matching `ActionBindings::new`'s style); the
   alternative is a `debug_assert` and a contract sentence.
3. **Public vs `pub(super)` entry.** Pick: public (`Host::apply_operation`), so
   the two-keys contract tests run through the public API as T182's do; the
   alternative is in-crate tests only, which weakens the second-model process.
4. **`Accepted`'s combat payload.** Pick: `Combat { operation, outcome }` (no
   ULID extraction needed). Alternative: `Combat(CombatAction)` with a
   host-side inverse of `to_operation`, **blocked**: `DataValue` has no
   accessors (`crates/crpg-data/src/types.rs:163-186`) and there is no
   `crpg-data` edge; it would also need `CombatVerb::action`, which T182d keeps
   crate-private (`tasks/T182.md:780-784`).
5. **Where the mapped `CombatAction` lives.** Pick: `Resolved.combat` (T195c).
   Alternatives: `Intent::Operation` carries a pair (AT20's arm counts
   variants, not payload — legal but muddier); keep `Intent::Action` and rename
   nothing (fails AT20's "one operation variant"); rebuild per use (blocked as
   in 4).
6. **The approach's order-clearing `Stop`** (`admission.rs:456`). Pick: stays a
   direct `history.perform_action` (byte-identical publication; T182d still
   routes it through the combat built-in). Alternative: route through the entry
   as `Origin::Host(HostOp::Action)`, which adds a zero-event `publish_v3`
   (`ops.rs:244-248`) and risks `host_approach_rt`'s hashes.
7. **Unreachable refusals on the v1–v4 arm.** Pick: `HostError::Invariant` for
   `NotAllowedChange`, steps 1–2, `Authority` and non-`Combat` `Rule`/`Budget`
   refusals; alternative: panic like T182d C-4
   (`"combat built-in changed an undeclared store"`). I pick `Invariant` because
   a host API surfaces errors rather than panicking; the text names the fault.
8. **AT3's "wrong argument category" recipe.** Pick: build the value through
   `serde_json::from_str` into the inferred `DataValue` slot
   (`{"type":"unsigned","value":7}` in `rest.take`'s `rest`) and assert
   `OperationRefusal::Arguments(_)` + `step() == 2` (a `crpg-server` test cannot
   name `SignatureErrorCode`). Alternatives: a `crpg-data` dev-edge (the crate
   contract forbids dev-dependencies), or assert only `MissingArgument`/
   `ExtraArgument` (buildable by recycling `to_operation`'s `ability` value).
9. **AT20's test location.** Pick: in-crate `src/host/tests/g20_intent_
   vocabulary.rs`, because `Intent` is private (`src/host.rs:877`). Alternative:
   make `Intent` public for a test — new public surface with no consumer.
10. **Step 3's exact predicate.** Pick: the peer's `control` list only
    (A1.3 says "controls the actor"; the resolvers already require grants at
    `resolve.rs:19-22` and `:67-70`). Alternative: also require
    `present && action_actor` in the entry (double-checking disclosure, and it
    would make the entry's step 3 disagree with A1.3's wording for a future
    non-wire caller).
11. **Reservation placement.** Pick: after step 3, before the sim call (B-1),
    with `admit`'s existing `accepted_room` at `:434` kept for the controls and
    the terminal-refusal precedence. Alternatives: reservation before step 1 (a
    bad id plus a full journal would report `NoRoom`, violating AT3's step-1
    expectation) or between step 6 and 7 (impossible without splitting
    `HistoryWorld::apply_operation`).
12. **`NoRoom` as an outcome** vs `Err(HostError::QueueFull)`. Pick: `NoRoom`
    (the v1–v4 pipeline must distinguish a retryable `Step::Blocked` from a
    terminal refusal, and `QueueFull` is a `HostError` there today).
13. **Three parts vs two.** Pick: three, one commit each, so each implementer
    run stays reviewable; the alternative merges T195a into T195b.
14. **Should `host_action` route through the entry?** Pick: yes (A1.3 names the
    AI decision; the precedence test O12 pins today's order). Alternative:
    leave `run_host_action` direct — AT1 is satisfied at the sim layer by T182d
    either way, but then "one function" is false for the AI.

## Agent log

- 2026-12-24 (UTC) · opencode-go/mimo-v2.6-pro + T195-draft-b · Wrote the blind F0e draft: one host operation entry over the T182 path, A1.5's `Accepted` evidence retiring the synthetic `Stop`, v1–v4 kept on their own checks with today's codes, in three `crpg-server` parts with AT1/AT3/AT20 tests and open questions wherever I chose.
