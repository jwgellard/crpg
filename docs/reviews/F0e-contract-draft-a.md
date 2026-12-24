# T195 — Host: one operation entry (ADR-0039 row F0e) — blind draft A

Status: draft for architect comparison (2026-12-24), written blind from
BRIEF.md's inputs at base `8f393c9` (`mgr/session-130-batch`). Decisions
marked "Reading" are choices this draft makes; every choice is repeated in
Open questions for the architect.

**Base caveat.** F0e depends on F0b (T182, approved D90). At this base only
T182a–c are present: `crates/crpg-sim/src/operation/mod.rs:32-62` has
`Operation`/`Applied`, `operation/registry.rs:59-184` has `new`/`admit` but
no `builtins()`, and `history/apply.rs:26-58` returns only `Applied::Done`;
`HistoryWorld::perform_action` is still direct
(`crates/crpg-sim/src/history/world.rs:615-637`). This contract is written
against T182's final text (`tasks/T182.md:767-980`): T182d's
`CombatAction::to_operation`, `OperationRegistry::builtins`,
`Applied::Combat`, `apply_combat`, and T182e's `rest.take`. T195a must stop
if T182d/T182e are not merged.

Notation: `u(n)` is `Ulid::from_u128(n)`. `op(id, actor, target, args)` is an
`Operation` whose `args` are built by `serde_json::from_value` from the tagged
`DataValue` JSON (`crates/crpg-data/src/types.rs:157-186`); `crpg-server` has
no `crpg-data` edge, so tests never name `DataValue`. `strike` = `u(603)` as
in `crates/crpg-server/tests/host_capture.rs:85-95`. `v2_host(rt)` is the
unit-test host over `tests/fixtures/three_combatants.json`
(`crates/crpg-server/src/host/tests/g03_host_records.rs:16-65`). `eid(0..2)`
are `a()/b()/c()` (`crates/crpg-server/tests/support/mod.rs:11-25`).

## Task

Give the host one authoritative operation entry for A1.3 steps 1–8, and route
every v1–v4 combat action and every trusted `host_action` through it without
changing any frozen v1–v4 tag, refusal code, refusal precedence, golden,
capture byte or checkpoint byte. Replace the host's ad-hoc execution evidence
(`action: &CombatAction` plus an optional outcome, with a synthetic
`CombatAction::Stop` for controls at `crates/crpg-server/src/host/admission.rs:486-493`)
with one `Accepted` value (combat, operation or control). Keep A1.9's four
controls closed. Shape the host `Intent` so AT20's no-wildcard host match has
exactly its four controls and one operation variant. Size the capture and
checkpoint bounds for the one additive `HistoryEvent::Operation` event (T182a)
without changing today's combat command caps.

## Parts

| Part | Crate | Scope | Proves |
|---|---|---|---|
| T195a | `crpg-server` | one operation entry, `Accepted` evidence, `host_action` and all current combat execution routed through it, authority/step mapping | AT1 (host), AT3 |
| T195b | `crpg-server` | `Intent::Operation(Operation)`, resolvers map v1–v4 verbs, AT20 host match | AT1 (host), AT20 (host half) |
| T195c | `crpg-server` | operation-event capture/host-record cap sizing, checkpoint acceptance by record class | AT1 (checkpoint/host suites), Operation capture caps |

Order: T195a, T195b, T195c, one commit each, one batch. No `crpg-net` part:
AT20's v5 intent-body half is F0g's (`docs/adr/0039-crpg-range-and-scope.md:1814`, `:1956`).
Each part's `crates/crpg-server/AGENTS.md` and
`docs/architecture/crpg-server.md` edits are signed in the same commit.
T195a/T195b's new tests are unit tests (the entry and `Intent` are private);
T195c's new tests are integration tests over public constants and checkpoint
bytes, so a second model may write `tests/operation_capture_contract.rs`
from its Tests section alone.

## Readings

1. **Host-side scope.** F0e owns the host; the sim already owns steps 1–2 and
   4–7 (`crates/crpg-sim/src/operation/registry.rs:151-184`,
   `crates/crpg-sim/src/history/apply.rs:26-58`) and T182d/E own the built-ins.
   F0e adds only step 3 (authority), the host call order, evidence and mapping
   back to frozen v1–v4 codes. No sim, net, data or game file changes.
2. **One entry, steps 1–7; callers own step 8.** `Host::apply_operation_entry`
   runs `registry.admit` (steps 1–2), host authority (step 3), then
   `HistoryWorld::apply_operation` (steps 4–7). It commits nothing on refusal
   and returns `Accepted` evidence. Publication/capture remains the existing
   caller tail: `commit_accepted_with` for peer commands and
   `complete_host_op` for trusted host operations (`host/accept.rs:36-78`,
   `host/ops.rs:219-252`). This preserves both existing tails' capture,
   publication and acknowledgement order.
3. **v1–v4 own checks stay first (A1.5).** The frozen order today is decode →
   session epoch → canonical/cache/seq → freshness → resolution
   (mapping/grants/control/rights) → gameplay legality → reservation → execute
   → commit (`host/admission.rs:262-435`). F0e leaves every pre-execution step
   in that order. Only the execution of an `Intent::Operation` is the entry;
   the entry re-runs steps 1–3 and 4–7, as A1.3 requires. Thus a doubly-bad
   v4 intent keeps today's winner (e.g. freshness before resolution, control
   before right, sequence before resolution; fact pack §4.4, tests
   `host_v3_publish.rs:1796-1860`, `host_capture.rs:2098`).
4. **`Intent` has one operation variant (AT20 host half).** Today's private
   `Intent` has `Action(CombatAction)` plus `Pause`, `Unpause`, `Mode`,
   `Move` (`host.rs:875-888`). F0e renames the action variant to
   `Operation(Operation)`; `Resolved` keeps an optional `CombatAction` for the
   v1–v4 own checks only (`host.rs:890-895`). The four controls stay exactly
   today's (`Pause`, `Unpause`, `Mode`, `Move`), and `DeclareMove` stays on its
   own lane / control path (A1.9, `docs/adr/0039-crpg-range-and-scope.md:730-736`;
   current `resolve_v3` arms `host/resolve.rs:86-96`).
5. **`Accepted` evidence.** One host-internal value replaces the
   `action: &CombatAction` + `outcome` pair at `host/accept.rs:36-44` and the
   synthetic `Stop` at `host/admission.rs:488-493`. Variants are `Combat`,
   `Operation`, `Control`. `involved_entities` and capture outcome read it
   (`host/records.rs:17-32`, `:68-102`); the capture JSON shapes and bytes do
   not change (`capture.rs:134-201`).
6. **Authority step 3.** A bound peer may run an operation only when its
   session's `control` list contains `operation.actor`
   (`Session.control`, `host.rs:761`, checked today at `host/resolve.rs:23`,
   `:68`). Server authority passes. An unbound/unknown peer is `NotAuthorized`
   at step 3; no session or disclosure lookup runs before steps 1–2.
7. **Frozen v1–v4 refusals are mapped, not redefined.** `OperationRefusal`'s
   combat `Precondition`/`Run` becomes the same reject the old `perform_action`
   error produced: `refusal_code(v3, &error)` with `Some(error)`
   (`host/receipts.rs:76-99`, `host/admission.rs:494-513`); a commit-class
   history error stays retryable `Step::Blocked` as today's `Err(_)` arm
   (`host/admission.rs:511-512`). All other operation refusals for a mapped
   combat built-in are host invariants (a registry/adapter bug), never a new
   wire code.
8. **Trusted host actions enter too.** `Host::host_action` is an AI decision
   under A1.3, so its body maps `action.to_operation()` through the same entry
   with server authority (`host/ops.rs:61-87`). `host_action`'s public
   signature and its `HostError` mapping stay unchanged.
9. **Controls stay closed.** `Pause`, `Unpause`, `RequestMode`, and
   `DeclareMove`/`Intent::Move` do not call the operation entry; their host and
   sim handling stays exactly as today (`host/admission.rs:516-578`,
   `:535-565`, `host/lane1.rs:388-458`). The real-time approach's standing-order
   `Stop` and the v4 `Stop` body are combat operations, so they enter the entry.
10. **Caps are per class.** Existing `MAX_CAPTURE_RECORD_BYTES` (16 KiB),
    `MAX_NEW_EVENTS_PER_COMMAND_RT` (4), `MAX_HOST_RECORD_BYTES` (1,114,112)
    are pinned by existing tests (`capture.rs:41-72`, `host_records_contract.rs:432-437`)
    and stay unchanged. New operation-command caps cover one
    `HistoryEvent::Operation` whose canonical call can be up to
    `MAX_OPERATION_CALL_BYTES = 4_096` (`crates/crpg-sim/src/history.rs:74`)
    plus worst-case JSON escaping; checkpoint accepts an operation record under
    the operation caps and a non-operation record only under today's caps.
11. **No public API break.** Existing public items, fields, variants, error
    texts and signatures are unchanged. Only three additive public constants
    are added in `capture.rs` (T195c); everything else new is `pub(super)` or
    private. No dependency edge changes; `crpg-server` already depends on
    `crpg-sim` (`crates/crpg-server/AGENTS.md` Allowed dependencies).

## Shared interface (all parts)

No existing public item changes. New public items only in T195c
(`crates/crpg-server/src/capture.rs`, module `capture`):

```rust
/// Worst-case compact JSON bytes of one `HistoryEvent::Operation`: the
/// bounded call after six-byte JSON escaping, plus the bounded id, actor,
/// target, envelope and keys.
pub const MAX_OPERATION_EVENT_BYTES: usize =
    6 * crpg_sim::MAX_OPERATION_CALL_BYTES + 1_024;

/// Maximum envelopes one operation command journals: one `Operation` plus
/// the legacy-event worst case a command can still journal.
pub const MAX_NEW_EVENTS_PER_COMMAND_OPERATION: usize =
    MAX_NEW_EVENTS_PER_COMMAND_RT + 1;

/// Maximum compact JSON length of one operation command's capture record:
/// today's command-record worst case plus one worst-case `Operation` event.
pub const MAX_OPERATION_CAPTURE_RECORD_BYTES: usize =
    MAX_CAPTURE_RECORD_BYTES + MAX_OPERATION_EVENT_BYTES;
```

Exact values: `MAX_OPERATION_EVENT_BYTES == 25_600`,
`MAX_NEW_EVENTS_PER_COMMAND_OPERATION == 5`,
`MAX_OPERATION_CAPTURE_RECORD_BYTES == 41_984`.

Internal interface (all `pub(super)` in `crates/crpg-server/src/host/operation.rs`,
new in T195a unless noted):

```rust
/// Which authority an operation reaches the host entry with (A1.3 step 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OperationAuthority {
    /// A bound peer: its control grant must contain the operation's actor.
    Peer(PeerHandle),
    /// Server authority: an AI decision, a page pass or an X3 caller.
    Server,
}

/// Why the host entry or a mapped v1–v4 combat action was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum HostOperationRefusal {
    /// A1.3 step 3: the peer is not bound or does not control the actor.
    NotAuthorized,
    /// The sim refused at step 1, 2, 4, 5, 6 or 7.
    Operation(OperationRefusal),
}

impl HostOperationRefusal {
    /// The A1.3 step that refused: 1, 2, 3, 4, 5, 6 or 7.
    pub(super) fn step(&self) -> u8;
}

/// One accepted command's evidence (A1.5): combat, operation or control.
#[derive(Debug, Clone)]
pub(super) enum Accepted {
    /// A combat built-in and its returned outcome.
    Combat {
        actor: EntityId,
        target: Option<EntityId>,
        outcome: Option<crpg_sim::ActionOutcome>,
    },
    /// A non-combat operation and its actor/target.
    Operation {
        actor: EntityId,
        target: Option<EntityId>,
    },
    /// A closed host control (A1.9).
    Control {
        actor: EntityId,
    },
}

impl Accepted {
    /// `Combat` from a combat action and its outcome; UseAbility keeps its
    /// target, EndTurn/Stop have none.
    pub(super) fn from_combat(
        action: &CombatAction,
        outcome: Option<crpg_sim::ActionOutcome>,
    ) -> Self;
    /// The returned outcome, only for `Combat`.
    pub(super) fn outcome(&self) -> Option<&crpg_sim::ActionOutcome>;
    /// The actor to include in captured views.
    pub(super) fn actor(&self) -> EntityId;
    /// The target to include in captured views, if any.
    pub(super) fn target(&self) -> Option<EntityId>;
    /// Whether this is a non-combat operation (`Operation`).
    pub(super) fn is_operation(&self) -> bool;
}

impl Host {
    /// A1.3 steps 1–7 for one operation: `admit` (steps 1–2), step 3
    /// authority, then `HistoryWorld::apply_operation` (steps 4–7). A
    /// refusal commits nothing. The caller owns capture/ack/publication.
    pub(super) fn apply_operation_entry(
        &mut self,
        authority: OperationAuthority,
        operation: &Operation,
    ) -> Result<Accepted, HostOperationRefusal>;
}
```

T195a other changed internal signatures:

```rust
// crates/crpg-server/src/host.rs
struct Host {
    // ... existing fields ...
    /// The one registry (A1.2), built once with the engine built-ins in
    /// F0e (`OperationRegistry::builtins()`); F0l supplies the game ones.
    registry: crpg_sim::OperationRegistry,
}

// crates/crpg-server/src/host/records.rs
pub(super) fn involved_entities(world: &World, accepted: &Accepted)
    -> BTreeSet<EntityId>;

// crates/crpg-server/src/host/accept.rs
pub(super) fn commit_accepted_with(
    &mut self,
    peer: PeerHandle,
    frame: &impl IntentHeader,
    canonical: Vec<u8>,
    accepted: Accepted,
    before: u64,
) -> Result<(), HostError>;

// Test-compatibility wrapper for the existing call at g03_host_records.rs:207;
// present only in test builds so no production dead code exists.
#[cfg(test)]
pub(super) fn commit_accepted(
    &mut self,
    peer: PeerHandle,
    frame: &impl IntentHeader,
    canonical: Vec<u8>,
    action: &CombatAction,
    outcome: Option<crpg_sim::ActionOutcome>,
    before: u64,
) -> Result<(), HostError>;
```

T195b changed private shapes (`crates/crpg-server/src/host.rs`):

```rust
#[derive(Debug, Clone)]
enum Intent {
    /// One operation (A1.1); a v1–v4 combat action is mapped here by
    /// `CombatAction::to_operation`.
    Operation(Operation),
    Pause,
    Unpause,
    Mode(EncounterMode),
    Move([Fx16_16; 3]),
}

#[derive(Debug, Clone)]
struct Resolved {
    actor: EntityId,
    intent: Intent,
    /// v1–v4 combat action form of `Intent::Operation`, used only for the
    /// version's own legality and approach checks; `None` for controls.
    combat: Option<CombatAction>,
}
```

`resolve_action(session: &Session, frame: &Frame) -> Option<Resolved>` and
`resolve_v3(world: &World, session: &Session, v3: &V3Session, frame: &Frame)
-> Result<Resolved, CodeV3>` keep their signatures and refusal meanings
(`host/resolve.rs:17`, `:52`). `Intent` and `Resolved` lose `Copy`; `Frame`
stays `Copy`.

## T195a — the operation entry, `Accepted` evidence and execution (`crpg-server`)

### Interface

The shared interface above for T195a: `src/host/operation.rs` with
`OperationAuthority`, `HostOperationRefusal`, `Accepted`,
`Host::apply_operation_entry`; `Host.registry`; `involved_entities`;
`commit_accepted_with` and the `#[cfg(test)] commit_accepted` wrapper.

`src/host/operation.rs` imports explicitly (no globs; it is a production child
of `host/` scanned by `host_production_children_import_explicitly`,
`crates/crpg-server/tests/run_source_rules.rs:290-330`) and begins `//! …`.
`host.rs` adds `mod operation;` among the child modules (`host.rs:53-74`), and
keeps `#[cfg(test)] mod tests;` last (`host.rs:1219-1220`).

### Behaviour

- **E-1 `apply_operation_entry` order.** First
  `self.registry.admit(operation)`, mapped to
  `HostOperationRefusal::Operation`; its first failure is a step 1 or step 2
  refusal. Then step 3: `Server` passes; `Peer(peer)` passes iff
  `self.sessions.get(&peer)` exists and `session.control.binary_search(&operation.actor).is_ok()`
  (`Session.control`, `host.rs:761`); otherwise return
  `HostOperationRefusal::NotAuthorized` (step 3). Then
  `self.history.apply_operation(&self.registry, operation)`; `Ok(Applied::Combat(outcome))`
  returns `Accepted::Combat { actor: operation.actor, target: operation.target, outcome }`;
  `Ok(Applied::Done)` returns `Accepted::Operation { actor: operation.actor, target: operation.target }`;
  `Err(r)` returns `HostOperationRefusal::Operation(r)` (steps 1, 2, 4, 5, 6
  or 7). `admit` and `apply_operation` both run `registry.check`, so the
  same input gets the same step 1–2 answer twice (T182 Reading 2); the first
  failure wins.
- **E-2 `Host.registry`.** `assemble` (`host.rs:1042-1076`) initializes
  `registry: OperationRegistry::builtins()`. No setter, no field in
  `World`/`HistoryWorld`, no checkpoint field; `Host::new`/`from_history`/
  `restore` signatures stay unchanged. F0l will construct a registry from the
  compiled definition and pass it to a private constructor of its own.
- **E-3 `host_action`.** `run_host_action` (`host/ops.rs:69-87`) keeps
  closed check and `reserve_host_record` first (`:74-77`), then reads
  `before = self.history.last_sequence()`, calls
  `apply_operation_entry(OperationAuthority::Server, &action.to_operation())`,
  and maps refusals: `Precondition(HandlerRefusal::Combat(e))` or
  `Run(HandlerRefusal::Combat(e))` → `HostError::Combat(e)` (today
  `validate_action`/`perform_action` map, `:78-84`); `Commit(_)` →
  `HostError::Invariant("history refused a host operation")` (today's other
  `Err(_)` text, `:83`); any other refusal →
  `HostError::Invariant("operation entry refused a combat action")`. A result
  that is not `Accepted::Combat` is
  `HostError::Invariant("combat operation returned non-combat evidence")`.
  Then `complete_host_op(op, before)` and return the outcome as today.
  `host_action`'s public signature and all existing host-operation tests are
  unchanged.
- **E-4 Combat execution in `Host::admit`.** Replace the two direct
  `history.perform_action` calls (`admission.rs:456` for the real-time
  approach's standing-order `Stop`, `:495` for `Intent::Action`) with
  `apply_operation_entry(OperationAuthority::Peer(peer), &action.to_operation())`
  (and `CombatAction::Stop { actor }.to_operation()` for the approach).
  Keep reservation and every pre-entry check in T195a as today; `Intent`
  still has `Action(CombatAction)` until T195b.
  - `Ok(Accepted::Combat { outcome, .. })`: accepted outcome is `outcome`.
  - `Err(HostOperationRefusal::Operation(OperationRefusal::Precondition(
    HandlerRefusal::Combat(error))))` or the `Run` twin: call `self.reject`
    exactly where today's `HistoryError::Combat(error)` did
    (`admission.rs:458-468`, `:499-509`), with
    `refusal_code(v3, &error)` and `Some(error)` and `block = false` in the
    post-reservation branches. (Today line `:459`/`:500`; `v3 =
    session.v3.is_some()` at `:289`.)
  - `Err(HostOperationRefusal::Operation(OperationRefusal::Commit(_)))`:
    `Ok(Step::Blocked)` where today's `Err(_)` arm did (`:470`, `:512`),
    because T182c's refused apply commits nothing.
  - Any other refusal or a non-`Combat` accepted variant:
    `Err(HostError::Invariant("operation entry refused a combat action"))`
    (unreachable after the own checks; no legacy code exists for it).
- **E-5 `Accepted` replaces ad-hoc evidence.** `capture_accepted` takes
  `accepted: &Accepted`; `involved_entities` inserts `accepted.actor()` and
  `accepted.target()` (when `Some`) then the incoming active head, exactly
  today's set (`records.rs:17-32`); `capture_outcome(accepted.outcome(),
  &events)` is unchanged (`:68-102`). For controls (`Pause`, `Unpause`,
  `Mode`, `Move`) admission builds `Accepted::Control { actor: resolved.actor }`;
  for an accepted operation it passes the entry's `Accepted`. The real-time
  approach branch still commits with the original `UseAbility` evidence:
  `Accepted::Combat { actor, target: Some(target), outcome: None }` (today
  `:483` passes `&action, None`). The v4 turn-based approach rewrites to a
  `Move` and commits `Accepted::Control { actor }`, then runs its existing
  `turn_strike` `host_action` (`:585-590`).
- **E-6 Capture bytes.** `CapturedRecord`, `CapturedView`, `CapturedHealth`,
  `CapturedTurn`, `CapturedOutcome`, `HostRecord`, `CaptureEntry` serde forms
  and field order are unchanged (`capture.rs:79-201`). For every v1–v4
  command the `Accepted` rule produces the same involved set as the old
  `CombatAction`/synthetic-`Stop` rule, so captured JSON bytes, journal
  ranges, versions, hashes and checkpoint bytes are identical.
- **E-7 Test compatibility.** `commit_accepted_with` is the production
  commit entry. The `#[cfg(test)] commit_accepted` wrapper builds
  `Accepted::from_combat(action, outcome)` and delegates, so
  `src/host/tests/g03_host_records.rs:207-214` stays unedited and
  `command_tail_acknowledges_even_when_the_record_fails` still pins the
  four-event bound and acknowledgement.
- **E-8 Unit budget and step refusals.** T182c already guarantees that a
  refused apply commits nothing (`crates/crpg-sim/src/history/apply.rs:26-58`),
  so a step 4/5/6/7 refusal from the entry leaves the host authority hash,
  capture ledger, sequence, cache and `last_combat_error` unchanged; the
  entry itself never writes host state. `last_combat_error` is still written
  only by `reject` when it carries `Some(error)` (`admission.rs:646-648`).

### Tests

File `crates/crpg-server/src/host/tests/g20_operation_entry.rs` (new; add
`mod g20_operation_entry;` after `mod g19_lane1_reset;` at
`src/host/tests/mod.rs:54`), using `use super::*;` and the existing
`v2_host`, `all_actors`, `full_grants`, `eid`, fixture helpers. All are unit
tests because `apply_operation_entry`, `Accepted` and `Host.registry` are
private.

- **A1 `at1_host_goldens_and_refusal_suites_unchanged`** (AT1). No new body:
  input is the existing `crpg-server` test corpus, the `host_capture`,
  `host_quic*`, `host_ops`, `host_lane1`, `host_v3_publish`, `host_pause`,
  `host_approach*`, `host_records*`, `run_*`, `server_binary*` suites and
  `crates/crpg-sim/tests/goldens` + `crates/crpg-testkit/goldens`; expected:
  every existing test passes with every existing test file byte-identical
  except this new module line, and the golden `git diff --exit-code` is empty.
- **A2 `at3_single_faults_are_refused_at_their_steps`** (AT3). Host
  `v2_host(false)`, peer bound with `ControlGrant { actors: vec![a()] }` and
  `full_grants()`. Each call is
  `host.apply_operation_entry(OperationAuthority::Peer(peer), &operation)`.
  Cases, each expected result and unchanged `authority_hash()`,
  `executions()`, `last_capture()`, `pending_len()`, `last_combat_error()`:
  1. `op("test.unknown", a(), None, {})` → `Operation(UnknownOperation)`,
     `step() == 1`.
  2. `op("rest take", a(), None, {})` → `Operation(BadOperationId)`, step 1.
  3. `op("combat.use_ability", a(), Some(b()), {"ability": {"type":"text","value":"x"}})`
     → `Operation(Arguments(e))`, step 2, where `e.to_string()` is the
     signature's type-mismatch text (wrong category for `ability`).
  4. `op("rest.take", a(), Some(b()), {"rest": object_ref(u(105))})` →
     `Operation(Target)`, step 2 (Forbidden target).
  5. `op("rest.take", a(), None, {"rest": object_ref(u(105))})` → in this
     active TB encounter, `Operation(Precondition(Rule("rest.in_encounter")))`,
     step 4; on `Host::new(0, HostConfig { protocol: V2, incarnation: 1 }, 0)`
     bound with control `[a()]` the same call is
     `Operation(Precondition(Rule("rest.no_record")))`, step 4.
  6. `op("combat.end_turn", c(), None, {})` while the peer controls only
     `[a()]` → `NotAuthorized`, step 3, not a precondition/turn error.
  7. A malformed/valid argument matrix as T182 G1–G3 controls: `test.pong`
     unknown step 1, 64-byte valid unknown id step 1, `rest.take` with
     `Unsigned(7)` as `rest` → `Arguments(e)`, step 2.
  Also assert no accepted operation changed `last_combat_error` on any
  refusal (`None` on the fresh host).
- **A3 `at3_two_fault_cases_report_the_earlier_step`** (AT3). Same host and
  peer. In order:
  1. unknown valid id (`test.unknown`) with uncontrolled actor `c()` →
     `Operation(UnknownOperation)`, step 1 (never `NotAuthorized`).
  2. `combat.use_ability` with `ability` as `Text("x")`, valid target `b()`,
     and uncontrolled actor `c()` → `Operation(Arguments(e))`, step 2 (never
     `NotAuthorized`).
  3. `rest.take` with valid `rest` ObjectRef, no target, uncontrolled actor
     `c()` in the active encounter → `NotAuthorized`, step 3 (never
     `Precondition(Rule("rest.in_encounter"))`).
  For each, hash/ledgers identical before and after.
- **A4 `accepted_evidence_preserves_capture_involvement`** (E-5, E-6). For
  `accepted = Accepted::Combat { actor: a(), target: Some(b()), outcome: None }`,
  `Accepted::Control { actor: a() }`, and
  `Accepted::Operation { actor: a(), target: Some(c()) }`, call
  `involved_entities(fixture.world(), &accepted)`; expected sets are
  `{active_head, a(), b()}`, `{active_head, a()}`, and
  `{active_head, a(), c()}` respectively (with the fixture's active head
  `a()` in TB3). Also assert `Accepted::from_combat(&UseAbility{a,..b}, None).target() == Some(b())`
  and `EndTurn`/`Stop` have `target() == None`.
- **A5 `host_action_enters_the_operation_entry_and_matches_the_history`**
  (E-3, A1.3). Two identical acknowledged TB3 `HistoryWorld` fixtures (from
  `host_fixture_value(false)`, acknowledged as in `v2_host`): host `h` wraps
  one as V2; mirror `m` stays free. Action
  `UseAbility { actor: a(), ability: strike, target: b() }`. Call
  `h.host_action(&action)`; expected: `Ok(Some(action_outcome))` equal to
  `m.perform_action(&action)`, `h.host_action` returns the same
  `ActionOutcome` fields (`actor,target,ability,outcome,damage`), and after
  `m.acknowledge(m.last_sequence())` `h.authority_hash() == history_hash(&m)`;
  `h.host_action(&EndTurn { actor: b() })` returns `Ok(None)` on a fresh pair
  with the same mirror equality; `h.executions() == 0` and
  `h.last_combat_error() == None` throughout.
- **A6 `host_action_refusals_match_the_old_mapping`** (E-3). On a closed host
  `host_action(&action)` is `HostError::Closed` before the entry; on a live
  host with an illegal `EndTurn` by a non-head (`a()` is legal, `b()` is not)
  `host_action` is `HostError::Combat(CombatError::...)` exactly as the sim
  precondition returns, nothing committed (`authority_hash` unchanged, no
  HostRecord appended); a `history.pending_len() == MAX_HISTORY_EVENTS` case
  still maps the commit error to `HostError::Invariant("history refused a host operation")`
  with the acknowledgement policy unchanged.

### Owns

- crates/crpg-server/src/host/operation.rs
- crates/crpg-server/src/host.rs
- crates/crpg-server/src/host/admission.rs
- crates/crpg-server/src/host/accept.rs
- crates/crpg-server/src/host/ops.rs
- crates/crpg-server/src/host/records.rs
- crates/crpg-server/src/host/tests/mod.rs (only add `mod g20_operation_entry;`)
- crates/crpg-server/src/host/tests/g20_operation_entry.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## T195b — `Intent::Operation` and v1–v4 mapping (`crpg-server`)

### Interface

`Intent` and `Resolved` as in the shared interface (T195b). No public items.
`resolve_action` and `resolve_v3` signatures unchanged
(`host/resolve.rs:17`, `:52`); they now construct
`Intent::Operation(action.to_operation())` with `combat: Some(action)` for
every combat arm, and `combat: None` for controls. `Intent` no longer has
`Action(CombatAction)`.

### Behaviour

- **M-1 Resolution mapping.** In `resolve_action`, `DeclareAction` builds
  `CombatAction::UseAbility` then `Intent::Operation(action.to_operation())`,
  `combat: Some(action)`; `EndTurn` likewise with `combat.end_turn`. In
  `resolve_v3`, `DeclareAction`, `EndTurn`, `Stop` map the same way; `Pause`,
  `Unpause`, `Mode` and `Move` keep today's `Intent`/refusal rules exactly
  (`host/resolve.rs:71-97`): Pause/Unpause without their right remain
  `NoPauseRight`; RequestMode without `pause` remains `NotAuthorized`;
  DeclareMove maps `destination.raw()` to `Move([Fx16_16;3])`, `combat: None`.
  Every resolution refusal stays exactly today's (`NotAuthorized` for
  actor/target/control/grant/area mismatch, `NoPauseRight` for Pause/Unpause
  rights; same order: actor map/area → grant present+action_actor → control →
  body arm → target grant).
- **M-2 Legacy checks read `Resolved.combat`.** `Host::admit` keeps the
  pre-entry order and predicates unchanged:
  1. Decode with the session's codec (`admission.rs:160-199`), error
     `map_codec` (step 1 decode refusal, `seq: None`).
  2. No session or epoch mismatch → `SessionExpired` (`:273-288`).
  3. Canonical bytes, cache-first seq checks (`:294-327`): identical cache
     hit returns cached status; differing canonical bytes fence + `SeqConflict`;
     `next_new_seq > SEQ_LAST` → `SeqExhausted`; `seq > next` → `SeqGap`;
     `seq < next` → `StaleSeq`.
  4. Freshness (`:328-335`): `FutureTick`, `StaleTick`.
  5. Resolution (`:336-347`): v1/v2 `resolve_action` (only `NotAuthorized`);
     v3/v4 `resolve_v3` (`NotAuthorized`, `NoPauseRight` as above).
  6. Gameplay legality before the entry, unchanged:
     - `Intent::Operation` with `combat: Some(action)`: run
       `validate_action(world, &action)` (`:356-390`). On `Err(error)` keep
       the v4-only `turn_approach` rewrite (`v4 && turn_based && nav.is_some`
       → `Intent::Move(destination)`, `turn_strike = Some(action)`), then the
       v4 RT approach (`v4 && window && nav.is_some() && approachable` →
       `approach = Some(action)`), else terminal
       `(refusal_code(v3, &error), Some(error))` (`:387`). `v3` means
       `session.v3.is_some()`: v1/v2 always `IllegalAction`; v3/v4
       `code(&error)` (`host/receipts.rs:76-99`).
     - `Intent::Move(destination)` (v4 direct `DeclareMove` or a rewritten
       turn-based approach): `validate_action(EndTurn { actor })` Err →
       `(code(&error), Some(error))`; `plan_route(..., RouteTag(frame.seq))`
       Err → `(IllegalAction, None)`; `validate_move` Err(Combat(error)) →
       `(code(&error), Some(error))`, other Err → `(IllegalAction, None)`; Ok
       keeps `move_route` (`:401-427`).
     - Controls `Pause`/`Unpause`/`Mode` skip legality.
  7. Reservation `accepted_room()` (`:434-435`): `false` → `Step::Blocked`;
     `CounterExhausted`/capture-full errors unchanged.
  8. Execution (`:429-608`), below.
  A v1–v4 frame therefore cannot reach the entry before decode, epoch,
  cache/seq, freshness, resolution, gameplay legality and reservation.
- **M-3 Execution.**
  - `Intent::Operation(operation)` — execute by
    `apply_operation_entry(OperationAuthority::Peer(peer), &operation)`.
    `Ok(accepted)` uses that `Accepted`; refusals map exactly as E-4.
  - `Intent::Pause` — if `paused.is_none()` set `PauseReason::Player`; no
    sim call; `Accepted::Control { actor: resolved.actor }` (`:567-572`).
  - `Intent::Unpause` — if `paused.take().is_some()` `resume_timer()`; no
    sim call; `Accepted::Control { actor }` (`:573-578`).
  - `Intent::Mode(mode)` — `history.request_mode(mode)` unchanged:
    `Ok(())` → `Accepted::Control { actor }`; `Err(Combat(error))` reject
    with `refusal_code(v3, &error)` and `Some(error)`; other Err →
    `Step::Blocked` (`:516-531`).
  - `Intent::Move(_)` — `history.perform_move(resolved.actor, &route)`
    unchanged: `Ok(_)` → `Accepted::Control { actor }`; combat move error
    reject `code(&error)` + `Some(error)`; non-combat move error reject
    `IllegalAction` + `None`; other Err `Step::Blocked` (`:535-565`).
  - Real-time approach branch (`:441-485`): if standing order, the
    `Stop` executes through `apply_operation_entry(Peer(peer), &Stop.to_operation())`
    with the same error reactions (`Combat` precondition/run → reject with
    `refusal_code(v3,&error)` + `Some(error)`; other history/commit error →
    `Step::Blocked`; other refusal → invariant); then insert `Approach` and
    commit with the original `UseAbility` `Accepted::Combat { actor, target:
    Some(target), outcome: None }`. The post-commit approach update
    (`:591-606`) reads the original `CombatAction` from `Resolved.combat` when
    `intent` was an `Operation` (same ability/target compare); a rewritten
    turn-based `Move` has no such post action and keeps its `turn_strike`
    `host_action` after commit exactly as `:585-590`.
- **M-4 Controls never enter.** `Pause`, `Unpause`, `Mode` and `Move` never
  call `apply_operation_entry`; `DeclareMove` on lane 1 still goes through
  `host/lane1.rs:388-458` (`set_route`/`clear_route`), untouched. The
  `Mode`/`Move`/`Pause`/`Unpause` host evidence is `Accepted::Control`.
- **M-5 AT20 host shape.** `Intent` has exactly the five variants
  `Operation(Operation)`, `Pause`, `Unpause`, `Mode(EncounterMode)`,
  `Move([Fx16_16;3])`; no wildcard match is required at any site. `Intent`
  is not `Copy`; `Resolved` is not `Copy`; `Frame` stays `Copy`.

### Tests

Add to `crates/crpg-server/src/host/tests/g20_operation_entry.rs`:

- **B1 `at1_v1_v4_refusal_suites_and_goldens_unchanged`** (AT1). Input: all
  existing v1/v2/v3/v4 host tests and suites named in A1, including
  `host_v3_publish::d11_intent_precedence` (`:1796-1860`),
  `host_capture::error_precedence_matrix` (`:2098`),
  `host_v3_publish::d4_v3_intents` (`:1035`),
  `host_v3_publish::d4_tb_codes` (`:1287`), `host_ops` (`:546`, `:626`),
  `host_lane1::d5_precedence_pairs` (`:1551`) and the v4 approach suites;
  expected: pass with those files byte-identical and golden diff empty.
- **B2 `at20_host_intent_lists_the_controls_and_one_operation`** (AT20
  host half). Define outside the test or inside:
  ```rust
  fn arm(intent: Intent) -> u8 {
      match intent {
          Intent::Operation(_) => 0,
          Intent::Pause => 1,
          Intent::Unpause => 2,
          Intent::Mode(_) => 3,
          Intent::Move(_) => 4,
      }
  }
  ```
  No `_` arm. Input each variant: `Intent::Operation(CombatAction::EndTurn
  { actor: a() }.to_operation())`, `Pause`, `Unpause`, `Mode(EncounterMode::RealTime)`,
  `Move([Fx16_16::from_raw(0); 3])`; expected arms `0,1,2,3,4`, exactly four
  controls plus one operation variant (a new variant breaks compilation until
  deliberately handled).
- **B3 `v1_v2_bodies_resolve_to_the_combat_operations`** (M-1). On
  `v2_host(false)` with peer `all_actors`/`full_grants`, build `Frame`s for
  the old v2 body vocabulary and call `resolve_action(&host.sessions[&peer], &frame)`:
  `DeclareAction { ability: strike, target: net(1) }` → `Some(Resolved {
  actor: a(), intent: Intent::Operation(op), combat: Some(UseAbility {
  actor: a(), ability: strike, target: b() }) })` with `op ==
  CombatAction::UseAbility{...}.to_operation()` (`op.id == "combat.use_ability"`,
  `op.actor == a()`, `op.target == Some(b())`); `EndTurn` → `Intent::Operation(
  op)` with `op.id == "combat.end_turn"`, `op.actor == a()`, `op.target ==
  None`, `combat: Some(EndTurn)`; an unmapped target or missing grant/control
  → `None` (today's `NotAuthorized`).
- **B4 `v3_v4_bodies_resolve_to_operations_or_controls`** (M-1, M-5). On a
  v4-bound fixture session and a v3 session (`bind_v3_peer`/`bind_v4_peer`
  helpers as in `host_v3_publish`/`host_v4_session`), construct `Frame`s for
  all six/seven bodies and call `resolve_v3`. Expected: `DeclareAction`,
  `EndTurn`, `Stop` → `Intent::Operation` with ids
  `combat.use_ability` / `combat.end_turn` / `combat.stop`, actor/target as
  the old `CombatAction`, `combat: Some(...)`; `Pause` with `pause` right →
  `Intent::Pause, combat: None`; `Unpause` with `unpause` right →
  `Intent::Unpause`; `RequestMode { mode: RealTime }` with `pause` right →
  `Intent::Mode(EncounterMode::RealTime)`; `DeclareMove { destination }` in v4
  → `Intent::Move(destination.raw().map(Fx16_16::from_raw))`; without rights,
  Pause/Unpause → `NoPauseRight`, RequestMode → `NotAuthorized`; unmapped
  actor/target/control/area → `NotAuthorized`.
- **B5 `v4_approach_paths_keep_their_moves_and_strikes`** (M-3). On the
  existing RT/TB approach fixtures (`host_approach_rt`, `host_approach_tb`):
  an RT `OutOfRange` strike with standing order enters the operation entry
  for the internal `Stop`, clears the order, inserts the approach and commits
  a `Command` record whose outcome is `None`; the same strike without nav or
  not `approachable` still rejects with today's code and
  `last_combat_error == Some(OutOfRange)`. On TB with nav, the same strike
  commits one `Move` command record (outcome `None`) then one `HostOp::Action`
  host record for the strike; `history_hash` and refusal codes equal the
  existing approach tests.
- **B6 `v1_v4_double_fault_precedence_is_unchanged`** (M-2). Targeted public
  cases with existing bind helpers, expected same as today and in the same
  order:
  - v4 future observed tick + unmapped actor ⇒ `FutureTick` (freshness before
    resolution; cf. `host_v3_publish.rs:1796-1840`);
  - v4 `DeclareMove` with no nav / route failure ⇒ `IllegalAction` after
    `validate_action(EndTurn)` (turn error if out-of-turn ⇒ exact `code`);
  - v1/v2 illegal action (e.g. out-of-turn `EndTurn`) ⇒ `IllegalAction`,
    `last_combat_error` the sim error;
  - v3 `Stop` in turn-based ⇒ exact `WrongMode` code via `cached_status_v3`;
  - v3 uncontrolled `Pause` ⇒ `NotAuthorized` before `NoPauseRight`;
    controlled `Pause` without right ⇒ `NoPauseRight`;
  - duplicate seq with different canonical bytes ⇒ `SeqConflict` + fence;
    gap with unmapped actor ⇒ `SeqGap` no cache entry;
  - a cache hit never calls the entry and returns cached status/`executions`
    unchanged.
- **B7 `v1_v4_combat_actions_journal_exactly_today`** (M-3, AT1). For equal
  initial fixtures and a legal `UseAbility`/`EndTurn`/`Stop` on v2, v3 and v4
  sessions, ingest/pump gives equal `authority_hash`, equal `CapturedRecord`
  JSON (outcome/events/views unchanged versus a direct sim oracle), zero
  `HistoryEvent::Operation` envelopes in the journal, and equal history
  version as today (no version 4 just because a combat action entered the
  entry; combat built-ins journal no Operation, T182 Reading 8). The v4
  `Stop` in RT is accepted; in TB it refuses with `WrongMode` exactly as
  `host_v3_publish::d4_tb_codes`.

### Owns

- crates/crpg-server/src/host.rs
- crates/crpg-server/src/host/resolve.rs
- crates/crpg-server/src/host/admission.rs
- crates/crpg-server/src/host/tests/g20_operation_entry.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## T195c — `Operation` capture/host-record sizing and checkpoint (`crpg-server`)

### Interface

The three new public constants in `capture.rs` from Shared interface, with
exact values pinned. No other public item. Existing constants unchanged:
`MAX_CAPTURE_RECORD_BYTES == 16_384` (`capture.rs:41`),
`MAX_NEW_EVENTS_PER_COMMAND_RT == 4` (`:51`),
`MAX_HOST_RECORD_BYTES == 1_114_112` (`:56`),
`MAX_HOST_RECORD_EVENTS == 4_096` (`:53`).

Internal changes:
- `checkpoint::CapturesVisitor::visit_seq`
  (`crates/crpg-server/src/checkpoint.rs:626-650`) per-record early bound
  uses `MAX_OPERATION_CAPTURE_RECORD_BYTES` (the larger class bound) so an
  operation record can pass deserialization; the per-class check below
  enforces the exact bound.
- `checkpoint::check_command_record` (`:324-370`) classifies a record by
  `record.events.iter().any(|e| matches!(e.payload, HistoryEvent::Operation { .. }))`:
  max events `MAX_NEW_EVENTS_PER_COMMAND_OPERATION` if true else
  `MAX_NEW_EVENTS_PER_COMMAND_RT`; record byte bound
  `MAX_OPERATION_CAPTURE_RECORD_BYTES` if true else `MAX_CAPTURE_RECORD_BYTES`
  (`record_len(record)` from `capture.rs:222-226`). Error stays
  `CheckpointError::Malformed`. Total journal bounds still
  `MAX_CAPTURE_RECORDS`/`MAX_CAPTURE_BYTES` (`checkpoint.rs:307`).
- `host::accept::capture_accepted` (`host/accept.rs:86-265`) uses the same
  class limits for its event-count check (`:98-100`) and record byte bound
  (`:208-210`): `accepted.is_operation()` selects
  `MAX_NEW_EVENTS_PER_COMMAND_OPERATION` /
  `MAX_OPERATION_CAPTURE_RECORD_BYTES`; all other evidence keeps
  `MAX_NEW_EVENTS_PER_COMMAND_RT` / `MAX_CAPTURE_RECORD_BYTES`. The existing
  combat/control reservation `accepted_room` (`:307-340`) is unchanged; no
  peer operation command exists in F0e, so its reservation is F0h's (see
  Open question 12).

### Behaviour

- **C-1 Caps.** `MAX_OPERATION_EVENT_BYTES = 6 * 4096 + 1024 = 25_600`:
  serde_json's worst per-byte escaping of a `call` bounded by
  `crpg_sim::MAX_OPERATION_CALL_BYTES` (control bytes become `\u00XX`, 6 bytes)
  plus 1,024 for the bounded id (64 ASCII bytes, `tasks/T182.md:204-218`),
  actor/target `EntityId`s, event tag/keys and envelope. `MAX_OPERATION_CAPTURE_RECORD_BYTES
  = 16_384 + 25_600 = 41_984`. `MAX_NEW_EVENTS_PER_COMMAND_OPERATION = 5`:
  one `Operation` plus the four legacy envelopes a command can currently
  journal (`MAX_NEW_EVENTS_PER_COMMAND_RT`).
- **C-2 Host record.** `MAX_HOST_RECORD_BYTES` stays 1,114,112: a host
  record's events are a bounded slice of the sim journal (`MAX_HISTORY_BYTES
  = 1_048_576`, `MAX_HISTORY_EVENTS = 4096`, `crates/crpg-sim/src/history.rs:58-60`);
  an `Operation` call is inside that canonical byte total, and the existing
  reserve `>= MAX_HISTORY_BYTES + 2 * MAX_HISTORY_EVENTS + 1_024`
  (`capture.rs:57-59`) leaves 65,536 bytes for record brackets/fields. No
  host-record constant or check changes; one `Operation` event-bearing host
  record fits and is tested.
- **C-3 Checkpoint compatibility.** Existing command records (no `Operation`
  event) are validated at exactly today's 4 events and 16,384 bytes; existing
  host records (including any `Operation` event) at 4,096 events and
  1,114,112 bytes. Only a command record containing an `Operation` event gets
  the 5-event/41,984-byte class. Capture record JSON shape does not change
  (no new field or tag), and old checkpoints load with identical bytes.
- **C-4 Capture path.** `capture_accepted` selects the operation bounds when
  `accepted.is_operation()`, so a future accepted peer operation's record
  containing one `Operation` event is accepted while combat/control records
  still hit the old bounds. `Accepted::Operation` never arises from F0e's
  v1–v4 path; this is the cap seam F0h's v5 operation intent uses.

### Tests

New integration files `crates/crpg-server/tests/operation_capture.rs` (and
`operation_capture_contract.rs` from this section alone), using
`tests/support/mod.rs` (e.g. `fixture`, `history_of`, `tb3_value`) and the
checkpoint JSON crafting pattern of `host_records_contract.rs:1578-1671`,
`:1843-1932`.

- **C1 `at1_existing_host_and_quic_refusal_suites_unchanged`** (AT1). No new
  body: all existing `crpg-server` tests and the `host_records_contract`
  constant pins at `:432-437` pass byte-identical; touch no existing test.
- **C2 `operation_caps_are_pinned`** (C-1). Input none; expected
  `MAX_OPERATION_EVENT_BYTES == 25_600`,
  `MAX_NEW_EVENTS_PER_COMMAND_OPERATION == 5`,
  `MAX_OPERATION_CAPTURE_RECORD_BYTES == 41_984`,
  `MAX_CAPTURE_RECORD_BYTES == 16_384`,
  `MAX_NEW_EVENTS_PER_COMMAND_RT == 4`,
  `MAX_HOST_RECORD_BYTES == 1_114_112`,
  `MAX_HOST_RECORD_EVENTS == 4_096`.
- **C3 `operation_command_record_loads_above_the_legacy_bound`** (C-1, C-3).
  Craft a `TB3` version-1 checkpoint with one `CapturedRecord` (`lane=0`,
  `seq=1`, `outcome=None`, no views or eight full views, `history_start=4`,
  `history_end=5`, one `HistoryEnvelope { tick: 0, seq: 5, payload:
  Operation { id: "test.mark", actor: a(), target: None, call: "\u{1}"×4096 } }`,
  and history `next_seq=6, acknowledged=5`). Its compact JSON length is over
  16,384 and <= 41,984. Expected: `load_checkpoint` (new incarnation) is
  `Ok(host)`, `host.read_capture_entries(0, 1)` returns that record equal.
  Also with the same record but `events` length 6 (`Operation` + 5 valid
  legacy `RoundStarted`/`TurnStarted`/`Moved` envelopes numbered 5..=10, with
  history extended to 10) expected `CheckpointError::Malformed` (the 5-event
  class bound). A control without `Operation` at 4 events still loads.
- **C4 `operation_host_record_loads_within_the_unchanged_bound`** (C-2).
  Craft a `TB3` checkpoint with one `HostRecord` (`op: Tick`, `history_start=4`,
  `history_end=5`, one `HistoryEnvelope` with the same worst-case `Operation`
  event call of 4096 control characters); expected compact JSON length
  <= `MAX_HOST_RECORD_BYTES` (1,114,112), `load_checkpoint` is `Ok`, and
  `read_capture_entries(0,1)` returns `CaptureEntry::Host(record)` equal. A
  host record with 4,097 events still `Malformed` (existing bound unchanged).
- **C5 `legacy_command_record_class_stays_at_sixteen_kib`** (C-3).
  Input the public-host `TB3` eight-view command record of
  `host_records_contract.rs:1843-1860` (no `Operation` event); expected
  `record.events.iter().all(|e| !matches!(e.payload, HistoryEvent::Operation { .. }))`,
  its compact length `<= MAX_CAPTURE_RECORD_BYTES == 16_384`, and a checkpoint
  carrying it loads. Then add the max-call `Operation` event of C3 to a copy
  of that record (5 events total, eight views): expected compact length
  `> 16_384` and `<= 41_984`, and the same checkpoint now loads only under the
  operation class (`Ok`); replacing the `Operation` event with a sixth legacy
  event and no `Operation` event is `Malformed`. The pinned legacy constants
  remain as in C2.

### Owns

- crates/crpg-server/src/capture.rs
- crates/crpg-server/src/checkpoint.rs
- crates/crpg-server/src/host/accept.rs
- crates/crpg-server/tests/operation_capture.rs
- crates/crpg-server/tests/operation_capture_contract.rs
- crates/crpg-server/AGENTS.md
- docs/architecture/crpg-server.md

## Errors

No public error type, variant, field or `Display` text changes.
`OperationRefusal` and `HandlerRefusal` are T182's unchanged
(`tasks/T182.md:411-440`). `HostOperationRefusal` and `Accepted` are internal
and need no `Display`/`Error` impl in F0e (F0g's wire mapping will name its
own code).

New `HostError::Invariant(&'static str)` texts used only on unreachable
contract violations (existing texts unchanged):
- `"operation entry refused a combat action"` — a combat operation was
  refused by the entry at a step other than its combat precondition/run or a
  commit-class history error;
- `"combat operation returned non-combat evidence"` — `apply_operation_entry`
  returned `Accepted::Operation`/`Control` for a mapped combat action.
- Existing `"history refused a host operation"` (`host/ops.rs:83`) is reused
  for `OperationRefusal::Commit` in `host_action`.

Refusal-step summary for AT3 (host entry):

| Fault | Result | `step()` |
|---|---|---|
| malformed id / unknown id | `Operation(BadOperationId / UnknownOperation)` | 1 |
| wrong argument category / missing arg / extra arg / call too large / target | `Operation(Arguments / CallTooLarge / Target)` | 2 |
| peer does not control actor, or peer unbound | `NotAuthorized` | 3 |
| handler precondition (e.g. `rest.in_encounter`, `rest.no_record`) | `Operation(Precondition(r))` | 4 |
| handler run refusal / over budget | `Operation(Run(r) / Budget)` | 5 |
| undeclared store change | `Operation(NotAllowedChange { store })` | 6 |
| history commit refusal | `Operation(Commit(e))` | 7 |

## What must not change

- Every crate outside `crpg-server` (no edits to `crpg-sim`, `crpg-net`,
  `crpg-data`, `crpg-rules`, `crpg-game`, `crpg-testkit`, `tools/lint`,
  ADR or `tasks/`).
- Every golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens`, byte for byte; every existing
  `crpg-server` test and test-support file byte for byte, except the one
  `mod g20_operation_entry;` line in `src/host/tests/mod.rs` and the signed
  docs/AGENTS entries. In particular do not edit
  `host_records_contract.rs:432-437`, `capture.rs:484-490`,
  `host/tests/g03_host_records.rs:207-214`, or any refusal/precedence suite.
- Every existing public item, type, field, variant, constant value, method
  signature, `HostError` variant/text and serde schema; `CapturedRecord`,
  `CapturedOutcome`, `CapturedView`, `HostRecord`, `HostOp`, `CaptureEntry`
  shapes and JSON bytes; checkpoint version and all existing checkpoint bytes.
- The v1–v4 frozen tag sets, codecs, decode errors, sequence/cache/freshness
  /resolution precedence, gameplay `refusal_code` mapping, `last_combat_error`
  rules, `executions()` accounting, `authority_hash`, history emission order
  and history version rules. No `HistoryEvent::Operation` may be produced by a
  v1–v4 combat command.
- A1.9 controls remain outside the operation entry: `Pause`, `Unpause`,
  `RequestMode`, `DeclareMove`/lane-1 movement, admission/resume/ack.
- `Host::ingest`, `pump`, `host_action`, `request_mode`, `tick`, `advance`,
  `host_move`, `move_to`, `halt`, retry cache, delivery log, page tails and
  graces/resume behavior, including all `QueueFull`/`Blocked` placement.
- Dependency graph, `Cargo.toml`, `Cargo.lock`, and the crate's
  `#![forbid(unsafe_code)]`/`#![warn(missing_docs)]`; explicit imports in
  production `host/` children (no globs) and `mod tests;` last in `host.rs`.
- Existing `accepted_room` for combat and control commands and the current
  `MAX_CAPTURE_RECORD_BYTES`/`MAX_NEW_EVENTS_PER_COMMAND_RT` reservation;
  operation command reservation is not narrowed or changed here.

## Definition of done

**Host gate**, after every part (T195a, T195b, T195c), from the batch base:

```
cargo fmt --all
cargo clippy -p crpg-server --all-targets --locked -- -D warnings
cargo test -p crpg-server --test host_capture --locked
cargo test -p crpg-server --test host_save --locked
cargo test -p crpg-server --test host_quic --locked
cargo test -p crpg-server --test host_quic_move --locked
cargo test -p crpg-server --test server_binary --locked
cargo test -p crpg-server --locked
cargo check --workspace --all-targets --locked
cargo build --release --locked -p crpg-server --bin crpg-server
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
cargo deny check
git diff --check
```

After T195c also `git diff --name-only <base>`: only Owns files of the three
parts (and no existing test file except the one `mod` line). `<base>` is the
batch base after T182d/T182e and T195 prerequisites. Existing
`crpg-testkit`/workspace tests pass unchanged; run
`cargo test -p crpg-testkit --locked` at T195c as the AT1 cross-crate check.

Documentation (signed, in the part named): T195a adds to owner docs the one
entry, `Accepted`, authority step 3 and refusal mapping; T195b records
`Intent::Operation`/AT20 and the four controls; T195c records the new cap
constants, checkpoint class rule and the fact that operation reservation is
F0h's.

## Out of scope

- Protocol v5 wire intent/result, refusal codes and offered operations
  (F0g), host v5 sessions (F0h), preview/declared facts/presentation (F0h).
- Page-called operations and the page bridge (F0i/F0f); AI policy/routing
  through operations beyond the existing `host_action` mapping; X3/Lua
  registration and custom game operation tables (F0j-2, F13).
- Any `World`/`HistoryWorld`/sim change, new `Store`, new `CombatAction`
  variant, new host `Intent` control or protocol tag; new `HostError` variant.
- Operation command reservation / v5 receipt/capture path beyond T195c's cap
  seam; operation re-play/re-simulation; `rest.take` game semantics.
- Lane-1 movement, engagement/pause/timer/pace changes; `crpg-net` work.

## Open questions for the architect

1. **How does a caller reach the one entry in F0e?** Options: (A) keep
   `apply_operation_entry` `pub(super)` and test AT3 in host unit tests, with
   F0f/F0h/F0l exposing public wrappers when their callers exist; (B) add a
   public `Host::apply_operation(peer/authority, &Operation)` now (needs an
   authority type and commit/receipt story). **Pick A**; avoids guessing the
   v5 receipt/authority API before F0g/F0h and keeps the crate public surface
   unchanged as its AGENTS.md requires for unlisted public items.
2. **Is `Accepted` public?** Options: (A) private `pub(super)` enum with
   actor/target/outcome payloads as drafted; (B) a public three-variant
   evidence type without payloads. **Pick A**; the only evidence consumers are
   internal commit/capture paths today; a public evidence API belongs with its
   first public caller (F0h/F0l).
3. **Host `Intent`'s one operation variant.** Options: (A)
   `Intent::Operation(Operation)` with `Resolved.combat: Option<CombatAction>`
   retained for the v1–v4 own checks; (B) keep `Intent::Action(CombatAction)`
   and map to `Operation` only at execution. **Pick A**; it matches A1.1's
   "Operation replaces the host Intent extension point" and AT20's wording
   "one operation variant". If the architect reads "one operation variant"
   as allowing `Action(CombatAction)`, B is smaller (no `Resolved.combat`).
4. **Peer authority at step 3.** Options: (A) a bound session's `control`
   contains `operation.actor` (literal A1.3 step 3; v1–v4 resolution already
   checked `present && action_actor` before the entry); (B) additionally
   require a live entity and its disclosure grant `present && action_actor`.
   **Pick A**; AT3 names "uncontrolled actor" and step 3 is control, while B
   would duplicate disclosure/legality and could change v1–v4 only if entry
   were called before resolution (it is not).
5. **Unbound peer on a direct entry call.** Options: (A) `NotAuthorized` at
   step 3 (authority lookup fails); (B) `HostError::UnknownPeer`. **Pick A**;
   the entry returns only A1.3 refusals and all existing binding errors stay
   at bind/session stages. Future v5 admission still maps epoch/unknown peer
   at its own earlier step.
6. **Where do the host's own v1–v4 legality checks live?** Options: (A) keep
   `validate_action`/`validate_move`/route checks exactly where they are
   (step 6) and let the entry re-run `apply_operation`'s precondition (T182
   Reading 10 accepts the second validation); (B) drop the host step 6 and
   rely on `apply_operation`'s precondition, translating `Precondition` to
   legacy codes. **Pick A**; B would lose the `Err` needed for the v4
   `approachable`/`turn_approach` branches and could reorder `last_combat_error`
   or approach creation versus reservation, risking AT1.
7. **`host_action` route.** Options: (A) map `host_action`'s
   `CombatAction` through the host entry with server authority; (B) leave it
   calling `history.perform_action` (which T182d already routes through
   sim's `apply_combat`). **Pick A**; A1.3 names AI decisions and keeps one
   host entry, and outcomes/errors are provably identical.
8. **Real-time approach's standing-order `Stop`.** Options: (A) send it
   through the host entry (peer authority) like every other combat built-in;
   (B) leave `history.perform_action(&Stop)` directly. **Pick A**; A1.5 says
   every combat action enters as an operation, and the error mapping to reject
   /`Blocked` is preserved.
9. **Impossible operation refusals after v1–v4 own checks.** Options: (A)
   return `HostError::Invariant(...)` for any refusal other than combat
   precondition/run or commit-class history (the latter stays `Step::Blocked`);
   (B) translate unknown/argument/target/undeclared into legacy rejection
   codes. **Pick A**; such refusals cannot arise from a valid mapped built-in
   and inventing legacy codes would hide a registry/adapter bug. Text choice
   can be adjusted by review.
10. **Where does the registry live before F0l?** Options: (A) a private
    `Host.registry: OperationRegistry` initialized to `builtins()` in
    `assemble`, no setter; F0l adds a private constructor/attach path for the
    game registry; (B) `Option<OperationRegistry>` with a setter or
    `Host::new` signature change. **Pick A**; A1.2 says built once, never
    changed, and existing constructors/signatures must not move.
11. **Existing `commit_accepted` unit-test call.** Options: (A) add
    `commit_accepted_with(Accepted)` and keep the old six-argument method only
    under `#[cfg(test)]` delegating via `Accepted::from_combat`; (B) edit the
    single call at `host/tests/g03_host_records.rs:207-214` to the new
    signature. **Pick A**; keeps every existing test file byte-identical as
    AT1 requires, at the cost of a tiny test-only wrapper.
12. **Cap sizing shape.** Options: (A) keep existing constants and add the
    three operation-class public constants as drafted (6× call + 1,024, equal
    to 25,600; 5 events; record 41,984), classify checkpoint/capture records
    by presence of `HistoryEvent::Operation`, leave operation command
    reservation to F0h; (B) raise `MAX_CAPTURE_RECORD_BYTES` globally (edits
    the pinned test) or add reservation now (dead code without an operation
    command producer); (C) reserve the full `MAX_HISTORY_BYTES` for any
    operation command (safe for arbitrarily many drained legacy events, but
    makes an operation command reserve ~1 MiB). **Pick A**; B breaks pinned
    existing tests/combat caps, C is far larger than T182's edit calls for
    ("up to `MAX_OPERATION_CALL_BYTES` of call text plus JSON escaping"). If
    the architect wants arbitrary handler-drained legacy events covered now,
    C needs an explicit event bound too.
13. **Event count for an operation command.** Options: (A) 5 (one
    `Operation` + today's 4 legacy worst case); (B) same 4 as combat; (C)
    `MAX_HOST_RECORD_EVENTS` (4,096). **Pick A**; covers T182 P2's
    `Operation + Spawned` and all current built-ins, while keeping capture
    record bytes small; C would need a ~1 MiB capture record bound.
14. **Host-record cap.** Options: (A) leave `MAX_HOST_RECORD_BYTES` =
    1,114,112 and prove one max Operation event plus record overhead fits
    (and is inside `MAX_HISTORY_BYTES` for journal events); (B) add a larger
    operation host-record cap or raise the global one. **Pick A**; the
    existing bound already covers a bounded journal of 4096 events / 1 MiB
    canonical bytes including the 4,096-byte call, and the existing pin test
    stays unchanged.
15. **Checkpoint classification.** Options: (A) detect an `Operation` event
    in `record.events` and apply the operation class; (B) add a serde field
    or tag to `CapturedRecord`. **Pick A**; B changes every capture record's
    bytes and breaks AT1. A malformed record with no events is legacy class;
    an operation record with `Operation` + >4 events is under the 5 cap.
16. **What `Accepted::Operation` means for views.** Options: (A) include
    actor, optional target and the incoming active head exactly like combat
    (same `involved_entities` rule); (B) actor only. **Pick A**;
    target/active-head health views are the same disclosure question for a
    non-combat operation whose handler may touch either; keeps one rule.
17. **Real-time approach evidence variant.** Options: (A) `Accepted::Combat
    { actor, target: Some(target), outcome: None }` for the original
    `UseAbility` (matching today's `&action, None` evidence at
    `admission.rs:483`); (B) `Accepted::Control` or `Operation` for an
    approach that only set host state. **Pick A**; preserves today's capture
    involved set/views byte-identically.
18. **Public vs crate-visible cap constants.** Options: (A) `pub` in
    `capture.rs` (testable by integration tests and consistent with the
    existing public caps); (B) `pub(crate)`. **Pick A**; the existing cap
    constants are public and pinned externally; crpg-server AGENTS.md asks
    for ADR approval for public surface changes, and F0e is that ADR row; if
    the manager prefers no public growth, make them `pub(crate)` and move the
    pin assertions into crate unit tests.

## Agent log

- 2026-12-24 (UTC) · opencode-go/deepseek-v4.1-flash + T195-draft-a · Wrote the blind F0e contract draft: one host operation entry, `Accepted` evidence, v1–v4 mapping and refusal order, AT3/AT20 tests, operation-event cap sizing and open questions.
