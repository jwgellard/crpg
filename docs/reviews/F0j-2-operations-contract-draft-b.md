# T194 — operations in the definition (ADR-0039 row F0j-2) — blind draft B

Status: **draft** (T194-draft-b; blind, written without sight of any other
draft). Kind C. One crate per part; two parts in `crpg-game` land as one
batch. Not approved: a Claude architect adjudicates this against the other
draft and writes the real contract.

Written by opencode-go/mimo-v2.6-pro from ADR-0039 A1.2 (`docs/adr/
0039-crpg-range-and-scope.md:591–605`), A1.7 (`:699–720`), A2.2 (`:801–823`),
A3.4 (`:1102–1138`), A3.8 (`:1231–1285`), row F0j-2 (`:1809`), AT12b (`:1951`)
and AT5b (`:1941`), the fact pack `docs/reviews/F0j-2-operations-facts.md`
(every fact used here was re-checked at `1f3e5b1f`, where only that pack
differs from its base `a0802f2e`), and the code at `1f3e5b1f`. Paths without a
crate prefix are under the part's crate.

Notation: `u(n)` is `Ulid::from_u128(n)`. Fixture **pages** is
`crates/crpg-game/tests/fixtures/pages`, **basic** is
`crates/crpg-game/tests/fixtures/basic`; `ok(f)` is `compile(&f,
crpg_game::ENGINE_VERSION).unwrap()`. `edit`, `put` and `bytes_edit` are
`crates/crpg-game/tests/support/mod.rs:74–107`'s helpers, as in T193. In
**pages** the two graphs of `areas/start/triggers.json` are graph 0
(`0000000000000000000000P000`, nodes `…P001` then `…P002`, both `quest.set`)
and graph 1 (`…P100`, node `…P101`, `quest.set`).

## Task

Give the definition the call surface A3.8 assigns to `compile`: one call
table (the sim's built-in operations plus every `crpg.actions/1` signature),
compile refusals for an unknown operation id and for a use of a `World` or
`Graph` variable (A2.2), page calls to operations accepted only under
`crpg-script`'s `PAGES_CALL_OPERATIONS` (A3.8), and the one `crpg-game`
function that builds each host's page interpreter from the compiled page set
and the host's X3 extras (A3.4). The definition digest does not move. No
caller is moved onto any of this yet (F0l, F0m-1, F0n do that).

## Parts

| Part | Crate | Scope | Proves |
|---|---|---|---|
| T194a | `crpg-data` | two `DiagnosticCode` variants and their spellings | the two new refusals have a code |
| T194b | `crpg-sim` | `OperationRegistry::target_rule` | built-in target rules are readable, not copied |
| T194c | `crpg-script` | `PageVocabulary::from_declarations`, `operations()`, `is_operation`; handler lookups return `Option` | declared calls validate without handlers and never panic at `advance` |
| T194d | `crpg-game` | `src/operations.rs`: `CallTable` and compile's stage-4 call and variable checks; the C11 re-pin | every refusal of the row |
| T194e | `crpg-game` | the stage-5 vocabulary, `GameDefinition::build_interpreter`, the stage-5 rework | every acceptance and A3.4's build |

Order: T194a, T194b, T194c, then T194d and T194e, one commit each, one batch.
T194d and T194e are one unit: T194d alone refuses every page call to a
declared page action or operation at stage 5 (unchanged behaviour), and
T194e's acceptances complete it, so no campaign is *released* judged by
T194d alone. Each part is reviewed once (Claude reviewer for T194d/e; the
manager's usual routing for the rest). A second model may write each
`tests/*_contract.rs` twin from that part's Tests section alone.

## Readings

Decisions this draft makes; each needs the architect's confirmation.

1. **What F0j-2 owns.** Exactly the row (`docs/adr/0039-crpg-range-and-scope.md:1809`):
   the signature table, the two compile refusals (unknown operation id,
   `World`/`Graph` variable use), the `PAGES_CALL_OPERATIONS` gate and the
   per-host interpreter build. It does **not** run operations, bind handlers,
   move any caller, or touch `crpgc validate` (F0i, F13, F0l, F0n).
2. **The table is one type with a kind per row.** `CallTable` (T194d) holds
   every id a page call may name: the engine's page actions and checks
   (`crpg_data::page_actions()`/`page_checks()`, `quest.set`/`quest.is`,
   `crates/crpg-data/src/ir.rs:260–287`), every `crpg.actions/1` declaration
   (`actions`, `checks` and `operations`, `crates/crpg-data/src/actions.rs:23–37`),
   and every operation — the sim's built-ins plus declared operations. Rows
   carry `CallKind` so a consumer can filter operations for A1.2's registry.
   I read the row's "built-ins from F0b plus declared signatures" as all
   three `crpg.actions/1` lists (open question 1). The engine rows keep
   `quest.set`/`quest.is` callable exactly as today.
3. **How the table is built.** `CallTable::from_loaded(&LoadedCampaign)`
   (crate-private, infallible) merges, in this order and first-wins by id
   (unreachable; every clash is refused earlier — `actions.rs:145–165` and
   `validation.rs:1732–1755`):
   1. the built-ins: `crpg_sim::OperationRegistry::builtins()`
      (`crates/crpg-sim/src/operation/registry.rs:160–164`), one row per id
      of `ids()` with `signature(id)` (`registry.rs:171–179`) and
      `target_rule(id)` (T194b's accessor), kind `Operation`;
   2. every `Document::Actions` in document key order: `actions` → kind
      `PageAction`, `checks` → `PageCheck`, `operations` → `Operation` with
      `target` mapped `None→Forbidden, Optional→Optional, Required→Required`
      from `OperationTarget` (`actions.rs:52–61`) through
      `OperationSignature::action_signature()` (`actions.rs:71–79`).
   `BTreeMap<String, CallRow>`, so every iteration is ascending by id. The
   table is derived data: it changes no input and no hash (Reading 10).
4. **Call classification is by node kind.** An `action` step
   (`NodeBody::Action`, `crates/crpg-data/src/ir.rs:146–149`) may call a
   `PageAction` or an `Operation`; a `check` step (`ir.rs:186–189`) may call
   a `PageCheck` only. `crpg_data::validate_runnable` is deliberately looser
   (an id is "known" if its namespace has a declaring package or is an
   engine namespace, `crates/crpg-data/src/runnable.rs:559–590`); compile's
   check is the strict second gate A3.8 assigns it and re-implements no
   `crpg-data` rule. `crpg-game`'s rule "never re-implement a `crpg-data`
   validation rule" (`crates/crpg-game/AGENTS.md:33–35`) is kept: this is a
   new, stricter whole-definition check, not a copy.
5. **The gate reads the constant once.** `compile` reads
   `crpg_script::PAGES_CALL_OPERATIONS` (`crates/crpg-script/src/pages.rs:30–32`,
   re-exported `crates/crpg-script/src/lib.rs:32–35`) and passes it to the
   check. While it is `false` every page call to an `Operation` row is
   refused at `/graphs/{g}/nodes/{j}/body/call/action_id` with the new code
   `operation_call_not_allowed`; while it is `true` there is no gate finding
   and the call is validated against the row's signature at stage 5 and run
   by F0i's page bridge (A1.7). There is no second flag anywhere.
6. **Unknown and wrong-slot ids reuse `DiagnosticCode::UnknownAction`.**
   `crpg_data` already refuses a call id no namespace provides with
   `UnknownAction` at `{gb}/nodes/{j}/body/call/action_id`
   (`runnable.rs:575–588`, `gb = /graphs/{g}` at `runnable.rs:494–495`).
   Compile's stricter gate refuses the ids that pass `validate_runnable` but
   name no callable of the right kind, with the same code and the same
   pointer shape, so `crpgc validate` shows one vocabulary for "this call id
   is not callable here" (T193 Reading 4's rule: reuse an existing code).
   Only the gate and the variable refusal need new codes (T194a).
7. **A use of a `World`/`Graph` variable is a call argument naming one**
   (A2.2, `docs/adr/0039-crpg-range-and-scope.md:801–814`). At this base the
   only name-carrying surface in a page that survives `validate_runnable`
   is an `ActionCall`'s `args` (`ir.rs:228–236`): `Condition`/`Branch`
   expressions are opaque strings (`ir.rs:133–155`) *and* those node kinds,
   with `Sequence`/`CallScript`/`CallGraph`, are refused as `UnsupportedNode`
   at stage 3 (`runnable.rs:543–558`), so an expression cannot reach
   compile. The check: for every `action`/`check` node of every page, walk
   `call.args` in key order and, depth-first through each value's tree
   (`List` in order, `Map` in key order), every `DataValue::Text` leaf
   (`crates/crpg-data/src/types.rs:163–186`) equal to a declared `World` or
   `Graph` variable's name is one finding (open question 4). The name set is
   every `VarDecl` (`types.rs:244–260`) of `World.variables`
   (`crates/crpg-data/src/document.rs:104–105`), `VariablesDocument.variables`
   (`document.rs:514–515`) and every `EventGraph.locals` (`ir.rs:35–36`);
   a name is unusable when **any** declaration of it is `World` or `Graph`
   (open question 5). One finding per (argument key, name) pair; a repeated
   name under one key is reported once.
8. **Placement in the stages and finding order.** The new checks are
   compile's own stage-4 checks (A3.8 "compile adds what needs the whole
   definition"), appended after `entry_findings` and `override_findings`
   (`crates/crpg-game/src/compile.rs:108–115`, `:200–250`, `:267–374`). They
   must run before stage 5: `campaign_interpreter` with
   `PageVocabulary::builtin()` refuses **every** call id outside
   `quest.set`/`quest.is` (`crates/crpg-script/src/interpreter.rs:591–634`),
   so a check placed after stage 5 could never fire. Within the new
   findings, order is document key order, then graph authored order, then
   node authored order, then per node the call finding (at most one:
   wrong-slot, else unknown) and then the variable findings in argument key
   order. Stage 3 errors still preempt stage 4 and stage 4 still preempts
   stage 5 (T193 B-4, `compile.rs:98–120`); `CompileError` and `Compiled`
   are unchanged.
9. **Why a `crpg-script` part (T194c) is unavoidable.** For "page calls to
   operations accepted only under `PAGES_CALL_OPERATIONS`" to become true
   when F0i flips the constant, stage 5 and the per-host build must
   *validate* a call against the operation's `ActionSignature`, and today
   `PageVocabulary` can only declare an id together with a handler
   (`crates/crpg-script/src/pages.rs:207–239`) while `effect_handler`/
   `check_handler` `expect` one (`pages.rs:250–264`). F0i is one crate
   (`crpg-script`) and must not need a `crpg-game` edit to flip the flag, so
   the seam exists first: declared signatures without handlers, a separate
   operations store, and handler lookups that return `Option` and refuse
   cleanly (`Fault::Handler { error: HandlerError::Refused }`,
   `interpreter.rs:1012–1054`) instead of panicking. F0i's bridge then
   routes on `is_operation` and binds `PageEffect::Operation` (A1.7) with no
   `crpg-game` change. Rejected alternatives (stub handlers in `crpg-game`;
   deriving declarations inside `campaign_interpreter`) are open question 7.
10. **The per-host interpreter build (A3.4).** One `crpg-game` function,
    `GameDefinition::build_interpreter(&self, handlers: HostPageHandlers)`
    (T194e): it takes the compiled page set (`definition.rs:43–74`), the
    definition's `CallTable` and the host's X3 handler maps, and returns
    `Result<Interpreter, InterpreterBuildError>`. It parses and validates
    no document (A3.4, `docs/adr/0039-crpg-range-and-scope.md:1123–1130`);
    its only new fault is a handler naming no declared call (a host bug) and
    its `Pages` arm is unreachable after a successful `compile` because
    compile's stage 5 runs the same build with empty handlers. The caller is
    `crpg-server`'s `attach` (F0l, ADR row `:1811`), replacing
    `crpg_script::campaign_interpreter(&loaded, PageVocabulary::builtin())`
    at `crates/crpg-godot/src/core/mod.rs:932–935`;
    `Host::bind_event_pages` keeps its signature
    (`crates/crpg-server/src/host.rs:1227–1238`). Open question 9 keeps the
    alternative (stage 5 keeps `campaign_interpreter`).
11. **The digest bytes do not change.** `content_digest`
    (`crates/crpg-game/src/digest.rs:17–71`) hashes raw input bytes of the
    included document kinds; F0j-2 adds no document kind, no framing byte
    and no included set. `CONTENT_DIGEST_TAG` and every digest oracle are
    untouched (`crates/crpg-game/tests/compile.rs:139–144`,
    `tests/compile_contract.rs:226–238`). The call table is derived from
    documents already inside the digest (`Document::Actions` is included).
12. **No new dependency edge.** `tools/lint/deps.py:48–74` already gives
    `crpg-game` `crpg-core`, `crpg-data`, `crpg-rules`, `crpg-sim`,
    `crpg-script` (`deps.py:54–55`; the manifest uses four,
    `crates/crpg-game/Cargo.toml:10–18`), `crpg-script` `crpg-sim`
    (`deps.py:53`), and `crpg-sim` `crpg-data` (`deps.py:51`). T194a–e need
    exactly those; `deps.py` and every `Cargo.toml` are unchanged and no
    `Cargo.lock` entry moves. (Nothing here uses `crpg-rules`; the row still
    permits it.)
13. **The one existing test this contract re-pins** is `pages_stage_refuses_after_compile_checks`
    (`crates/crpg-game/tests/compile.rs:561–617`) and its contract twin
    `c11_pages_stage_refuses_after_compile_checks`
    (`tests/compile_contract.rs:634–695`): T193 says F0j-2 "replaces this
    with its operation-table check" (`tasks/T193.md:507–508`). The re-pin is
    specified exactly in T194d and is a consequence of the row, not a
    weakening. Nothing else in any existing test changes.
14. **Flag-on acceptance is tested through a seam.** `PAGES_CALL_OPERATIONS`
    is a `const bool = false` (`pages.rs:32`), so no integration test can
    observe the accepted branch before F0i. The stage-4 check is therefore
    a crate-private `page_findings(..., pages_call_operations: bool)` and its
    unit tests drive both values; the stage-5 half (the vocabulary accepting
    an operation call) is likewise a unit test over `Interpreter::new`.
    F0i's contract adds the end-to-end twin once the constant flips.

## Shared interface

New public items across the parts (each is spelled again in its part):

```rust
// crates/crpg-data/src/validation.rs (T194a)
pub enum DiagnosticCode { /* …, DuplicateRelation, */ OperationCallNotAllowed,
                          UnsupportedVariableScope }
// as_str: "operation_call_not_allowed", "unsupported_variable_scope"

// crates/crpg-sim/src/operation/registry.rs (T194b)
impl OperationRegistry {
    pub fn target_rule(&self, id: &str) -> Option<TargetRule>;
}

// crates/crpg-script/src/pages.rs (T194c)
pub struct PageDeclarations {
    pub actions: Vec<ActionSignature>,
    pub checks: Vec<ActionSignature>,
    pub operations: Vec<ActionSignature>,
}
impl PageVocabulary {
    pub fn from_declarations(
        declarations: PageDeclarations,
        effects: BTreeMap<String, EffectHandler>,
        checks: BTreeMap<String, CheckHandler>,
    ) -> Result<Self, VocabularyError>;
    pub fn operations(&self) -> &ActionSignatureStore;
    pub fn is_operation(&self, action_id: &str) -> bool;
}
pub enum VocabularyError { /* Actions, Checks, */ UndeclaredHandler { id: String } }

// crates/crpg-game/src/operations.rs (T194d)
pub enum CallKind { PageAction, PageCheck, Operation }
pub struct CallRow {
    pub id: String,
    pub kind: CallKind,
    pub signature: ActionSignature,
    pub target: Option<TargetRule>,
}
pub struct CallTable { /* BTreeMap<String, CallRow>, private */ }
impl CallTable {
    pub fn get(&self, id: &str) -> Option<&CallRow>;
    pub fn rows(&self) -> impl Iterator<Item = &CallRow>;
    pub fn operations(&self) -> impl Iterator<Item = &CallRow>;
}

// crates/crpg-game/src/definition.rs (T194e)
pub struct HostPageHandlers {
    pub effects: BTreeMap<String, EffectHandler>,
    pub checks: BTreeMap<String, CheckHandler>,
}
pub enum InterpreterBuildError {
    Vocabulary(VocabularyError),
    Pages(Vec<PageProblem>),
}
impl GameDefinition {
    pub fn calls(&self) -> &CallTable;
    pub fn build_interpreter(
        &self,
        handlers: HostPageHandlers,
    ) -> Result<Interpreter, InterpreterBuildError>;
}
```

Nothing else public is added, removed or re-typed. `crpg_game`'s `src/lib.rs`
gains `mod operations;` and `pub use operations::{CallKind, CallRow, CallTable};`
and `pub use definition::{HostPageHandlers, InterpreterBuildError};`
(`crates/crpg-game/src/lib.rs:16–30` otherwise unchanged).

## T194a — two diagnostic codes (`crpg-data`)

### Interface

`crates/crpg-data/src/validation.rs`: two variants appended after
`DuplicateRelation` (`:154`) and two `as_str` arms appended after
`"duplicate_relation"` (`:157–218`), so every existing `Ord` relation holds
(`crates/crpg-data/tests/ability_range.rs:312` pins one) and serde's derived
spelling keeps agreeing with `as_str`:

```rust
    /// A page calls an operation this engine build does not let pages call.
    OperationCallNotAllowed,
    /// A call names a `World` or `Graph` variable, which has no store.
    UnsupportedVariableScope,
```

No other `crpg-data` item changes; `Diagnostic` (`validation.rs:224–243`),
`Severity` (`:26–33`) and every existing code are untouched.

### Behaviour

- The spelling is `"operation_call_not_allowed"` and
  `"unsupported_variable_scope"` (snake case of the variant, as every other
  row).
- The variants are appended, never inserted: `DiagnosticCode` derives `Ord`
  and a test already pins a neighbouring relation.
- No emitter lives here: `crpg-data` cannot see `crpg-sim`'s operations
  (A3.8, `docs/adr/0039-crpg-range-and-scope.md:1239–1248`); T194d emits.

### Tests (`crates/crpg-data/tests/validation.rs`, appended)

- **N1 `operation_call_not_allowed_is_spelled`**: `as_str()` is
  `"operation_call_not_allowed"` and `serde_json::to_value(code)` is that
  same string (the T149a D-6 pattern, `tests/ability_range_contract.rs:353–372`).
- **N2 `unsupported_variable_scope_is_spelled`**: the same two assertions
  for `"unsupported_variable_scope"`.
- **N3 `the_new_codes_sort_after_every_existing_code`**:
  `DiagnosticCode::DuplicateRelation < DiagnosticCode::OperationCallNotAllowed`
  and
  `DiagnosticCode::OperationCallNotAllowed < DiagnosticCode::UnsupportedVariableScope`.

### Owns

- crates/crpg-data/src/validation.rs
- crates/crpg-data/tests/validation.rs
- crates/crpg-data/AGENTS.md (one signed entry naming the two codes)

## T194b — built-in target rules are readable (`crpg-sim`)

### Interface

`crates/crpg-sim/src/operation/registry.rs`, beside `signature` (`:171–174`):

```rust
    /// The registered entry's target rule (A1.1), or `None` for an id no
    /// entry serves. Read-only; the registry is built once and never changes.
    pub fn target_rule(&self, id: &str) -> Option<TargetRule>;
```

It delegates to the existing private `Entry::target_rule`
(`registry.rs:62–70`) and returns `self.entries.get(id).map(Entry::target_rule)`.
No other item changes; `Entry`, `CombatVerb` and `builtin_table` stay
crate-private (`registry.rs:55–60`; `crates/crpg-sim/src/operation/builtins.rs:41–50,146–183`).

### Behaviour

- `OperationRegistry::builtins().target_rule("combat.use_ability")` is
  `Some(TargetRule::Required)`, `"combat.end_turn"`, `"combat.stop"` and
  `"rest.take"` are `Some(TargetRule::Forbidden)` (`builtins.rs:78–84,176`).
- A registry built with a `HandlerBinding` reports that handler's
  `OperationHandler.target` (`registry.rs:32–42`).
- An id with no entry is `None`. The method is read-only and changes no
  registry behaviour, no `admit` ordering (`registry.rs:181–221`) and no
  golden.

### Tests (`crates/crpg-sim/src/operation/tests.rs`, beside `:57–64`)

- **S1 `builtin_target_rules_are_readable`** (input: `OperationRegistry::builtins()`):
  the four built-ins give exactly the rules above.
- **S2 `a_handler_target_rule_is_readable`** (input: `new(u(7), [mygame.teleport],
  [HandlerBinding { id: "mygame.teleport", handler: OperationHandler { target:
  TargetRule::Optional, … } }])`): `target_rule("mygame.teleport") ==
  Some(Optional)`.
- **S3 `an_unregistered_target_rule_is_none`**: `builtins().target_rule("combat.nope") == None`.

### Owns

- crates/crpg-sim/src/operation/registry.rs
- crates/crpg-sim/src/operation/tests.rs
- crates/crpg-sim/AGENTS.md (one signed entry: the accessor exists so no
  crate copies a built-in target rule)

## T194c — declared calls without handlers (`crpg-script`)

### Interface

`crates/crpg-script/src/pages.rs` (all re-exported from
`crates/crpg-script/src/lib.rs:32–35`):

```rust
/// Declared page calls with their signatures and, where a host binds one,
/// their handler (ADR-0039 A3.8's compile vocabulary; A1.7's operations).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageDeclarations {
    /// Page actions, callable from an action step.
    pub actions: Vec<ActionSignature>,
    /// Page checks, callable from a check step.
    pub checks: Vec<ActionSignature>,
    /// Operations (A1.1), callable from an action step; the page bridge
    /// (A1.7) runs them, never a handler.
    pub operations: Vec<ActionSignature>,
}

impl PageVocabulary {
    /// The engine's built-ins plus `declarations`, with a handler wherever
    /// `effects`/`checks` name one. A declared id with no handler is refused
    /// cleanly at `advance`, never a panic. A handler naming no declaration
    /// is `VocabularyError::UndeclaredHandler`; a duplicate id is the store's
    /// own refusal, as in [`new`](Self::new).
    pub fn from_declarations(
        declarations: PageDeclarations,
        effects: BTreeMap<String, EffectHandler>,
        checks: BTreeMap<String, CheckHandler>,
    ) -> Result<Self, VocabularyError>;

    /// The declared operations, as their own signature store.
    pub fn operations(&self) -> &ActionSignatureStore;

    /// Whether `action_id` is a declared operation (ADR-0039 A1.7).
    pub fn is_operation(&self, action_id: &str) -> bool;
}
```

Changed crate-private items in the same file and
`crates/crpg-script/src/interpreter.rs`:

```rust
// pages.rs
pub(crate) fn effect_handler(&self, action_id: &str) -> Option<EffectHandler>;
pub(crate) fn check_handler(&self, action_id: &str) -> Option<CheckHandler>;
// interpreter.rs:1012–1054 — `None` is Fault::Handler { node, error: HandlerError::Refused }
```

`PageVocabulary::new` (`pages.rs:207–239`) and `builtin()` (`:192–196`) keep
their exact signatures and behaviour: `new` becomes a wrapper that rebuilds
`PageDeclarations` from its bindings and calls `from_declarations` with the
same handler maps. `VocabularyError` (`pages.rs:138–164`) gains
`UndeclaredHandler { id: String }` as its last variant, with a `Display` and
`source()` in the existing style.

### Behaviour

- **C-1 Stores.** The action store is `page_actions()` + `declarations.actions`
  + `declarations.operations`; the check store is `page_checks()` +
  `declarations.checks`; the new `operations` store is
  `declarations.operations` alone. Every store is an
  `ActionSignatureStore::new(Ulid::NIL, …)` (`pages.rs:213–219`), so a
  duplicate id fails closed (`VocabularyError::Actions`/`Checks`) exactly as
  today. `PageVocabulary::actions()` still reports page actions only, so the
  pin in `crates/crpg-script/tests/executable_set.rs:149–160` holds.
- **C-2 Handler maps.** `effects`/`checks` give one handler per declared id;
  an id with none is legal. A handler id in no declaration (and not
  `quest.set`/`quest.is`) is `VocabularyError::UndeclaredHandler`.
- **C-3 Startup validation.** `check_node` (`interpreter.rs:591–612`) sends
  an `action` step's call to `check_call` against `operations()` when
  `is_operation(id)`, else `actions()`; a `check` step's call goes to
  `checks()` as today. `check_call` (`interpreter.rs:615–663`) is unchanged,
  so argument checking is still `validate_call` against the row's own
  signature and the quest rules still touch only `quest.set`/`quest.is`.
- **C-4 `advance` never panics on authored input.** A call to a declared id
  with no handler (an operation before F0i, a page action before F13) faults
  its slice as `Fault::Handler { error: HandlerError::Refused }`, the same
  path a declining handler takes today (`interpreter.rs:1038–1054`). The
  `expect("startup binds every declared action")`/`check` sites
  (`pages.rs:250–264`) go away.
- **C-5** No other behaviour changes: `advance`'s budgets, ordering,
  effects and reports are untouched for every id that has a handler, and
  `PAGES_CALL_OPERATIONS` stays `false` (`pages.rs:32`).

### Tests (`crates/crpg-script/tests/declared_calls.rs`; a second model may
write `declared_calls_contract.rs`)

Notation: `say()` is the signature `mygame.say` with one required `Text`
parameter `text`; `teleport()` is `mygame.teleport` with one required `Text`
parameter `destination`; `death_page(call)` is a one-node page (trigger
`Death { subject: Some(Subject::Any) }`) whose only node is an `action` step
holding `call`; `run(interpreter)` is `advance(&mut World::new(7),
&[death event], Limits::DEFAULT)`.

- **P1 `declarations_without_handlers_validate_at_startup`** (input:
  `from_declarations({actions: [say()], checks: [], operations: [teleport()]}, {}, {})`
  and `Interpreter::new` over `death_page(ActionCall { action_id:
  "mygame.say", args: {text: Text("hi")} })`): `Ok`.
- **P2 `an_operation_call_validates_against_the_operation_store`** (input:
  the same vocabulary; an `action` step calling `mygame.teleport` with
  `destination: Text("x")`): `Ok`, and `vocabulary.is_operation("mygame.teleport")`
  is `true`.
- **P3 `an_unbound_declared_call_faults_cleanly`** (input: P1's interpreter,
  `run`): the slice's fault is `Fault::Handler { error: HandlerError::Refused }`,
  no panic, and the world is unchanged.
- **P4 `an_undeclared_handler_is_refused`** (input: `from_declarations` with
  `effects` holding `"mygame.nope"`): `Err(VocabularyError::UndeclaredHandler
  { id: "mygame.nope" })`.
- **P5 `builtin_is_unchanged`**: `PageVocabulary::builtin()` gives an empty
  `operations()`, `actions()` exactly `page_actions()` and `checks()` exactly
  `page_checks()`, and `PageVocabulary::new(vec![], vec![])` is unchanged for
  every existing caller.
- **P6 `a_check_step_cannot_use_the_operation_store`** (input: a `check`
  step calling `mygame.teleport`): `Interpreter::new` is
  `Err([PageProblem { code: ProblemCode::Call(e), … }])` with
  `e.code == SignatureErrorCode::UnknownAction`, as today
  (`interpreter.rs:609`).

### Owns

- crates/crpg-script/src/pages.rs
- crates/crpg-script/src/interpreter.rs (the `Option` lookups and one arm)
- crates/crpg-script/src/lib.rs (the re-export line)
- crates/crpg-script/tests/declared_calls.rs
- crates/crpg-script/tests/declared_calls_contract.rs
- crates/crpg-script/AGENTS.md, docs/architecture/crpg-script.md (signed)

## T194d — the call table and compile's call checks (`crpg-game`)

### Interface

New file `crates/crpg-game/src/operations.rs` (`#![forbid(unsafe_code)]`
crate rule unchanged; no `HashMap`/`HashSet`, no float):
`CallKind`, `CallRow`, `CallTable` per the Shared interface, plus
crate-private:

```rust
impl CallTable {
    /// The definition's table: built-ins then declarations (Reading 3).
    pub(crate) fn from_loaded(loaded: &LoadedCampaign) -> Self;
}

/// Every declared name that has a `World` or `Graph` declaration (A2.2).
pub(crate) fn unusable_variable_names(loaded: &LoadedCampaign) -> BTreeSet<String>;

/// Compile's stage-4 page checks: call ids and variable uses (Readings 4–8).
pub(crate) fn page_findings(
    loaded: &LoadedCampaign,
    calls: &CallTable,
    unusable: &BTreeSet<String>,
    pages_call_operations: bool,
) -> Vec<Diagnostic>;
```

`crates/crpg-game/src/definition.rs`: `GameDefinition` gains the private
field `calls: CallTable`, one `pub(crate) fn new` parameter after
`presentation`, and `pub fn calls(&self) -> &CallTable;` after
`presentation()` (`definition.rs:92–207`). `src/lib.rs` re-exports the three
public types. `crates/crpg-game/src/compile.rs` builds the table and the
name set before its checks and appends `page_findings(&loaded, &table,
&names, crpg_script::PAGES_CALL_OPERATIONS)` to `checks` after
`override_findings` (`compile.rs:108–115`).

### Behaviour

- **D-1 Classification** (Reading 4): for each `Document::Triggers` graph
  (document key order, then authored order, `runnable.rs:490–495` walks the
  same way) and each node in authored order:
  - `NodeBody::Action` with `call.action_id` a `PageAction` or `Operation`
    row → no call finding (the gate applies to `Operation` rows);
  - `NodeBody::Check` with a `PageCheck` row → no call finding;
  - any other id → one `UnknownAction` finding (D-3).
- **D-2 The gate** (Reading 5): an `action` step whose id is an `Operation`
  row while `pages_call_operations` is `false` gives, at the triggers
  document's path:
  `Diagnostic { pointer: "/graphs/{g}/nodes/{j}/body/call/action_id",
  severity: Error, code: DiagnosticCode::OperationCallNotAllowed,
  message: "page {gid} node {node} calls operation {id:?}, which pages may
  not call in this build", suggested_fix: Some("wait for the page bridge
  (ADR-0039 A1.7), or move the operation out of the page") }` where `gid` and
  `node` are the graph's and node's `Ulid` displays. With the flag `true`
  there is no finding and stage 5 validates the call (T194e).
- **D-3 Unknown and wrong-slot ids** (Reading 6), same file and pointer,
  code `DiagnosticCode::UnknownAction`, `severity: Error`:
  - unknown id (no row of any kind):
    `message: "page {gid} node {node} calls {id:?}, which is no engine or
    declared action, check or operation"`;
  - wrong slot:
    `message: "page {gid} node {node} calls {id:?} from an action step,
    which cannot call it"` / `… from a check step, …` (the step word is
    `action`/`check`, `NodeBody::kind_word`, `ir.rs:344–350`).
  Both carry `suggested_fix: Some("call what the step may: a page action or
  an operation from an action step, a page check from a check step")`.
- **D-4 Variable uses** (Reading 7): one finding per (argument key, name),
  at the triggers document's path:
  `Diagnostic { pointer: "/graphs/{g}/nodes/{j}/body/call/args/{escape_segment(key)}",
  severity: Error, code: DiagnosticCode::UnsupportedVariableScope,
  message: "call argument {key} names {name}, which is a {scope} variable
  and has no store", suggested_fix: Some("declare the variable in campaign
  or area scope, or stop naming it") }` where `{scope}` is `world` or `graph`
  (the serde word of the first `World`/`Graph` declaration of that name in
  document key then authored order) and `escape_segment` is compile's
  (`compile.rs:253–263`).
- **D-5 Order** (Reading 8): the findings come after `entry_findings` and
  `override_findings`, in document key, graph, node order, and per node the
  call finding then the variable findings in argument key order. The checks
  are collected, never fail-fast: a node can give one call finding and
  several variable findings (e.g. a `var.set` call naming a bad variable).
- **D-6 Stage 5 is untouched in this part.** `compile` still runs
  `campaign_interpreter(&loaded, PageVocabulary::builtin())`
  (`compile.rs:117–120`), so every page call to a declared page action or
  check is still refused there until T194e; that is the batch's shape
  (Parts). The digest, `Compiled`, `CompileError` and every success path are
  unchanged (Reading 11).

### Tests (`crates/crpg-game/tests/operations.rs`; a second model may write
`operations_contract.rs`)

Notation: **A** is `put(files, "actions/mygame.json", …)` inserting a
`crpg.actions/1` document with `namespace: "mygame"`, `actions:
[mygame.say { text: Text, required }]`, `checks: [mygame.is_rich]` (no
parameters), `operations: [mygame.teleport { destination: Text, required },
target: "required"]`, `triggers: []`. `call(id, args)` edits node 0 of graph
0 (`…P001`) to an `action` step calling `id` with `args`.

- **T1 `the_call_table_holds_builtins_and_declarations`** (input: pages + A):
  `ok(...).definition.calls()` has exactly nine rows ascending by id:
  `combat.end_turn` (Operation, no parameters, `Some(Forbidden)`),
  `combat.stop` (same), `combat.use_ability` (Operation, `ability` ObjectRef
  required, `Some(Required)`), `mygame.is_rich` (PageCheck, no parameters,
  `None`), `mygame.say` (PageAction, `text` Text required, `None`),
  `mygame.teleport` (Operation, `destination` Text required,
  `Some(Required)`), `quest.is` (PageCheck, `quest`/`state` ObjectRef
  required, `None`), `quest.set` (PageAction, same, `None`), `rest.take`
  (Operation, `rest` ObjectRef required, `Some(Forbidden)`); `operations()`
  yields the five `Operation` rows.
- **T2 `unknown_operation_id_is_refused`** (input: pages with
  `call("combat.nope", …)`): `Err(CompileError::Invalid(d))` and `d`'s last
  element is exactly D-3's unknown-id diagnostic at
  `areas/start/triggers.json` `/graphs/0/nodes/0/body/call/action_id` naming
  `"combat.nope"`; `findings`-free of any `Pages` variant.
- **T3 `undeclared_id_in_a_declared_namespace_is_refused`** (input: pages + A
  with `call("mygame.nope", …)`): the same shape naming `"mygame.nope"`.
- **T4 `a_check_step_cannot_call_an_operation`** (input: pages with node 0's
  body a `check` step calling `combat.use_ability` with `ability` ObjectRef):
  `Err(Invalid(d))`, `d`'s last element is D-3's wrong-slot diagnostic
  (message `… from a check step, which cannot call it`).
- **T5 `page_call_to_an_operation_is_refused_while_the_flag_is_off`**
  (input: pages with `call("rest.take", {"rest": ObjectRef(u(15))})`):
  `Err(Invalid(d))`, `d`'s last element is exactly D-2's gate diagnostic at
  `/graphs/0/nodes/0/body/call/action_id`; and `!crpg_script::PAGES_CALL_OPERATIONS`
  (the gate state is pinned with the refusal).
- **T6 `world_variable_use_is_refused`** (input: pages + A, `worlds/world.json`
  edited to declare `fixture.flag` (scope `world`, type `text`, default
  `{"type":"text","value":""}`), node 0 calling `mygame.say` with
  `{"text": {"type":"text","value":"fixture.flag"}}`): `Err(Invalid(d))`,
  `d`'s last element is exactly D-4's diagnostic at
  `/graphs/0/nodes/0/body/call/args/text` with scope `world`.
- **T7 `graph_variable_use_is_refused`** (input: as T6 but the declaration is
  graph 0's `locals` entry `fixture.local` with scope `graph`, and the
  argument names `fixture.local`): the same expected diagnostic with scope
  `graph`.
- **T8 `var_set_naming_a_graph_variable_is_refused`** (input: as T7 but the
  node calls `var.set` with `{"name": {"type":"text","value":"fixture.local"}}`):
  `Err(Invalid(d))` and `d`'s **last two** elements are, in order, D-3's
  unknown-id diagnostic naming `"var.set"` (no row at this base) and D-4's
  diagnostic at `/graphs/0/nodes/0/body/call/args/name`. This is AT12b's
  "a page that sets a `Graph` variable" shape (`docs/adr/
  0039-crpg-range-and-scope.md:1951`) and shows both positions.
- **T9 `declarations_with_no_page_calls_compile`** (input: pages + A, no call
  edited): `ok(...)`, `findings` equal to plain `ok(pages)`'s, and the nine
  rows of T1 are present.
- **T10 `campaign_and_area_variable_names_are_not_refused`** (input: T6's
  page with `fixture.flag` declared scope `campaign` in
  `variables/campaign_state.json`, and again with scope `area` in
  `worlds/world.json`): each compiles.
- **T11 `quest_set_pages_are_unchanged`** (input: pages, unedited): `ok(...)`
  with no finding whose severity is `Error`, and `calls()` contains
  `quest.set`/`quest.is` as `PageAction`/`PageCheck`.
- **T12 `the_gate_accepts_when_the_flag_is_on`** (unit, `src/operations.rs`,
  synthetic `LoadedCampaign` values — `SourcePath` is `FromStr`
  (`crates/crpg-data/src/types.rs:44–71`) and `LoadedCampaign` has public
  fields (`crates/crpg-data/src/loader.rs:171–177`); no I/O under `src/`):
  `page_findings(&loaded_rest_take_call, &table, &names, false)` is exactly
  `[D-2's gate diagnostic]` and `…, true)` is `[]`. This is the flag-on
  acceptance the constant makes untestable end to end (Reading 14).
- **T13 `findings_come_after_entry_and_override_findings`** (input: T5's
  pages plus T193 C9 (i)'s inconsistent entry): `Err(Invalid(d))` and `d`'s
  last three elements are the `/entry/area` error, the `/entry/spawn` error
  and D-2's gate diagnostic, in that order (this is C11's re-pinned half 2).

### The one re-pin (Reading 13)

`crates/crpg-game/tests/compile.rs::pages_stage_refuses_after_compile_checks`
(`:561–617`) and `tests/compile_contract.rs::c11_pages_stage_refuses_after_compile_checks`
(`:634–695`) keep their names and inputs and take these expectations:
1. case 1 (node 0 of graph 0 calls `combat.use_ability`, arguments unchanged)
   is `Err(CompileError::Invalid(d))` whose **last element** is exactly D-2's
   gate diagnostic at `areas/start/triggers.json`
   `/graphs/0/nodes/0/body/call/action_id` (message and fix as D-2), and the
   `Display` pin moves to the `Invalid` shape
   (`campaign refused: {n} error(s); first: {f}`); no `Pages` variant occurs;
2. case 2 (the same pages plus the inconsistent entry) is `Err(Invalid(d))`
   whose last three elements are `/entry/area`, `/entry/spawn` and the gate
   diagnostic (T13 above), and still no `Pages` variant.

### Owns

- crates/crpg-game/src/lib.rs
- crates/crpg-game/src/compile.rs
- crates/crpg-game/src/definition.rs (the `calls` field and getter)
- crates/crpg-game/src/operations.rs
- crates/crpg-game/tests/operations.rs
- crates/crpg-game/tests/operations_contract.rs
- crates/crpg-game/tests/compile.rs (the C11 re-pin only)
- crates/crpg-game/tests/compile_contract.rs (the c11 re-pin only)
- crates/crpg-game/AGENTS.md, docs/architecture/crpg-game.md (signed)

## T194e — the stage-5 vocabulary and the per-host build (`crpg-game`)

### Interface

`crates/crpg-game/src/operations.rs` (T194d's file) gains one crate-private
builder used by both call sites:

```rust
/// The page vocabulary of one call table with one host's handlers
/// (Readings 9–10).
pub(crate) fn page_vocabulary(
    calls: &CallTable,
    handlers: &HostPageHandlers,
) -> Result<PageVocabulary, VocabularyError>;
```

It maps each `CallRow` into `crpg_script::PageDeclarations` (rows of
`PageAction` and `PageCheck` into `actions`/`checks`, `Operation` rows into
`operations`, each by `signature.clone()`), and the `HostPageHandlers` maps
into `PageVocabulary::from_declarations`'s handler maps (T194c).
`crates/crpg-game/src/definition.rs` gains `HostPageHandlers`,
`InterpreterBuildError` and `GameDefinition::build_interpreter` (Shared
interface). `src/lib.rs` re-exports the two new public types.

`crates/crpg-game/src/compile.rs` stage 5 becomes (replacing
`compile.rs:117–120`):

```rust
    // Stage 5: the page set and this host's interpreter, built only to judge
    // the pages, then dropped (ADR-0039 A3.4's one build).
    let subjects = crpg_script::SubjectIndex::new(campaign_placement_facts(&loaded))
        .map_err(|error| CompileError::Pages(CampaignPagesError::DuplicatePlacement(error)))?;
    let page_set = PageSet::new(collect_pages(&loaded), subjects);
    let interpreter = build_interpreter(&page_set, &calls, HostPageHandlers::default())
        .map_err(|error| match error {
            InterpreterBuildError::Pages(problems) => {
                CompileError::Pages(CampaignPagesError::Pages(problems))
            }
            InterpreterBuildError::Vocabulary(error) => {
                panic!("the call table's rows are valid signatures: {error}")
            }
        })?;
    drop(interpreter);
```

where `collect_pages` is today's stage-6 `Triggers`/`Quest` collection
(`compile.rs:135–158`) moved into one helper returning
`(Vec<EventGraph>, Vec<Quest>)`, and `build_interpreter(&PageSet, &CallTable,
HostPageHandlers)` is the free function `GameDefinition::build_interpreter`
delegates to. `PageSet::new` gains its `quests` parameter as today
(`definition.rs:50–58`), and `compile.rs:159–160`'s
`expect("stage 5 verified the subject facts")` goes away.

### Behaviour

- **E-1 One build.** The free `build_interpreter` builds
  `page_vocabulary(calls, handlers)` and then
  `Interpreter::new(page_set.pages().to_vec(), page_set.quests(),
  page_set.subjects().clone(), vocabulary)`
  (`crates/crpg-script/src/interpreter.rs:675–680`). Compile's stage 5 and
  every host run the same function on the same inputs (handlers aside), so
  "every fault it could raise was raised by `compile`" (A3.4,
  `docs/adr/0039-crpg-range-and-scope.md:1127–1130`) holds by construction.
- **E-2 The build touches no document.** It reads the compiled `PageSet`,
  the `CallTable` and the handler maps only; no parse, no validation, no I/O
  (`crates/crpg-game/AGENTS.md:21–23`'s guard still holds), and it is pure:
  equal inputs give equal `Interpreter` debug output.
- **E-3 Handlers.** A `HostPageHandlers` entry whose id is a declared
  `PageAction`/`PageCheck` row becomes that call's handler; an entry naming
  anything else is `InterpreterBuildError::Vocabulary(VocabularyError::
  UndeclaredHandler)`. An empty map is what every caller passes before F13.
- **E-4 Acceptance completes.** With T194c's seam, stage 5 validates a call
  to a declared page action/check against its `crpg.actions/1` signature and
  a call to an operation against the operation row's signature when the gate
  lets it through (Readings 5, 9). `crpg-script`'s quest rules still judge
  only `quest.set`/`quest.is` (`interpreter.rs:629–661`).
- **E-5 Stage-5 refusals survive.** `check_call` still refuses a call whose
  arguments do not match its signature (`ProblemCode::Call`), and the
  structural problems (`ProblemCode::{DuplicateGraph, MissingStart, …}`,
  `interpreter.rs:318–350`) are unchanged.

### Tests (`crates/crpg-game/tests/interpreter_build.rs`; a second model may
write `interpreter_build_contract.rs`)

- **B1 `a_declared_page_action_call_compiles`** (input: T194d T6's files
  with the argument `{"text": {"type":"text","value":"hello"}}`): `ok(...)`,
  and `calls()` has `mygame.say` as a `PageAction` row.
- **B2 `a_declared_check_call_compiles`** (input: pages + A with graph 1's
  node `…P101` a `check` step calling `mygame.is_rich` with no arguments):
  `ok(...)`.
- **B3 `the_build_matches_compiles_judgement`** (input: `ok(pages)` then
  `build_interpreter(HostPageHandlers::default())`): `Ok`, and two builds
  give equal `format!("{:?}")`; on B1's definition the build is also `Ok`.
- **B4 `an_undeclared_handler_is_refused`** (input: `ok(pages)` with
  `HostPageHandlers { effects: {"mygame.nope": …}, checks: {} }`):
  `Err(InterpreterBuildError::Vocabulary(VocabularyError::UndeclaredHandler
  { id: "mygame.nope" }))`.
- **B5 `the_operation_store_accepts_a_page_operation`** (unit,
  `src/operations.rs`; input: `page_vocabulary(&table, &default)` and
  `Interpreter::new` over an `action` step calling `rest.take` with
  `{"rest": ObjectRef(u(15))}`): `Ok`. Together with T194d T12 this is the
  full flag-on acceptance chain (Reading 14).
- **B6 `bad_arguments_are_still_a_pages_refusal`** (input: pages with node 0
  calling `quest.set` with `state` a `Text` value):
  `Err(CompileError::Pages(CampaignPagesError::Pages(problems)))` with one
  problem whose code is `ProblemCode::Call(e)` and `e.code ==
  SignatureErrorCode::TypeMismatch` (E-5's regression pin).
- **B7 `the_build_and_campaign_interpreter_agree`** (input: `ok(pages)`):
  `build_interpreter(default)` and `crpg_script::campaign_interpreter(&loaded,
  PageVocabulary::builtin())` are both `Ok` with equal `format!("{:?}")`
  (guards the two page-collection paths, `compile.rs:135–158` and
  `crates/crpg-script/src/campaign.rs:91–99`).

### Owns

- crates/crpg-game/src/lib.rs
- crates/crpg-game/src/compile.rs
- crates/crpg-game/src/definition.rs
- crates/crpg-game/src/operations.rs
- crates/crpg-game/tests/interpreter_build.rs
- crates/crpg-game/tests/interpreter_build_contract.rs
- crates/crpg-game/AGENTS.md, docs/architecture/crpg-game.md (signed)

## Errors

| Value | Where | Pointer | `Display` / notes |
|---|---|---|---|
| `DiagnosticCode::UnknownAction` (reused) | `crates/crpg-data/src/validation.rs:139–140` | `/graphs/{g}/nodes/{j}/body/call/action_id` on the `crpg.triggers/1` document | two exact messages, T194d D-3 |
| `DiagnosticCode::OperationCallNotAllowed` (**new**, `operation_call_not_allowed`) | `validation.rs`, after `DuplicateRelation` (`:154`) | same pointer | T194d D-2's message and fix |
| `DiagnosticCode::UnsupportedVariableScope` (**new**, `unsupported_variable_scope`) | `validation.rs`, last variant | `/graphs/{g}/nodes/{j}/body/call/args/{escape_segment(key)}` | T194d D-4's message and fix |
| `VocabularyError::UndeclaredHandler { id }` (**new**) | `crates/crpg-script/src/pages.rs:138–164` | none (startup) | renders the variant name and id in the existing style |
| `InterpreterBuildError::{Vocabulary, Pages}` (**new**) | `crates/crpg-game/src/definition.rs` | none | `Vocabulary` delegates to `VocabularyError`; `Pages` renders as `CampaignPagesError::Pages` does (`crates/crpg-script/src/campaign.rs:115–131`) |

`CompileError`, `Compiled`, `CampaignPagesError`, `RegistryError`,
`SignatureError`, `PageProblem`/`ProblemCode` and every message they render
are unchanged. All three compile refusals ride `CompileError::Invalid`'s
findings (T193 B-4's shape, `tasks/T193.md:484–486`).

## What must not change

- Every file outside the parts' Owns lists; in particular `crpg-contracts`,
  `rust-toolchain.toml`, `tools/lint/*`, every `Cargo.toml`, `Cargo.lock`,
  `campaigns/`, `rulesets/`, every schema.
- The content digest: tag, framing, included document set, and every digest
  oracle and golden under `crates/crpg-sim/tests/goldens` and
  `crates/crpg-testkit/goldens` (Reading 11).
- `CompileError`, `Compiled`, `GameDefinition`'s and `PageSet`'s existing
  getters and immutability (`crates/crpg-game/src/definition.rs:76–122`;
  `crates/crpg-game/AGENTS.md:36–38,62–63`), and `Compiled.findings`' order.
- Every existing test byte for byte, except the C11/c11 re-pin of Reading 13
  (its names and inputs are kept). Any other failing existing test is a
  stop-and-report.
- `crpg_data::validate` and `validate_runnable`, their codes, pointers and
  the `not_executed` table (`crates/crpg-data/src/runnable.rs:74–315`): the
  `World`/`Graph` declaration rows keep warning (A3.8's manager-scheduled
  deletions stay the manager's), and no `crpg-data` rule is copied into
  `crpg-game`.
- `PAGES_CALL_OPERATIONS` is `false` (`crates/crpg-script/src/pages.rs:32`);
  flipping it is F0i's alone.
- `crpg-data`'s `DiagnosticCode` ordering for every existing pair, and
  `crpg-script`'s `PageVocabulary::new`/`builtin`/`actions`/`checks`
  behaviour and signatures.

## Definition of done

Per part, on the pinned toolchain (Windows/MSVC primary, Linux/GNU
supported), from that crate's `AGENTS.md`:

```
cargo fmt --all
cargo clippy -p <crate> --all-targets -- -D warnings
cargo test -p <crate>
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

with `<crate>` = `crpg-data`, `crpg-sim`, `crpg-script`, `crpg-game`
(T194d and T194e each run the `crpg-game` set). `git diff --check`, and
after the batch `git diff --name-only <base>` lists only Owns files. The
lint self-tests are part of the gate on purpose (root `AGENTS.md`). Every
doc edit is signed in the file it touches.

## Out of scope

- Running operations from pages: `PageEffect::Operation`, the extended page
  guard, the A1.3 step 1–6 run and `PAGES_CALL_OPERATIONS = true` (F0i,
  AT5b's script half); the host's page pass and one commit (F0f).
- The operation registry at `attach`, grants, the save digest and
  `Host::bind_event_pages` callers (F0l); the bridge (F0m-1); `crpgc
  validate`/`play` (F0n, AT12b/AT12c there).
- X3 registrations and host-builder APIs (F13); Lua handlers and X1
  operations (F15/T055); `var.set`/`var.is` themselves and their signatures
  (F4); any expression compiler for `Condition`/`Branch` `expr`
  (`crates/crpg-data/src/ir.rs:133–155`).
- `MAX_ACTION_SIGNATURES` as a *table* bound: the registry refuses an
  oversized set at `attach` (`crates/crpg-sim/src/operation/registry.rs:100–102`);
  compile does not.
- Any `not_executed` row deletion (`crates/crpg-data/src/runnable.rs:131–193`).

## Open questions for the architect

1. **What the table holds.** The row says "the operation signature table
   (built-ins from F0b plus declared signatures)". Option A (mine): every
   `crpg.actions/1` list (`actions`, `checks`, `operations`) plus the
   built-ins plus the engine's `quest.set`/`quest.is`, one `CallKind` per
   row (Reading 2); `CallTable::operations()` is A1.2's input. Option B:
   operations only (built-ins + `operations`), with the page declarations
   held separately for classification and the vocabulary. A is one source
   and makes a declared page action usable by the vocabulary; B is a
   narrower reading of "operation signature table" and needs a second
   collection that must not drift.
2. **Codes.** Mine: reuse `UnknownAction` for the unknown/wrong-slot id
   (one vocabulary with `validate_runnable`, `crates/crpg-data/src/runnable.rs:575–588`)
   and add exactly two codes for the gate and the variable scope.
   Alternatives: three new codes (`unknown_operation` as well) — clearer
   names, more `crpg-data` churn and two codes for one symptom; or reuse
   `invalid_action_call` (`crates/crpg-data/src/validation.rs:127–128`) for
   the gate — no new code but its documented meaning is "a malformed
   `quest.set`/`quest.is` call".
3. **Wrong-slot calls** (a `check` step calling an operation or page action,
   an `action` step calling a check). Mine: refused at compile with
   `UnknownAction` and a slot-precise message (D-3). Alternative: leave them
   to stage 5, where `check_call` refuses with
   `ProblemCode::Call(SignatureErrorCode::UnknownAction)`
   (`crates/crpg-script/src/interpreter.rs:608–609`) — today's behaviour but
   not "at its position" as AT12b words it.
4. **What a variable "use" is** (A2.2 lists "a `var.set` or `var.is` call, a
   page reference or an operation argument naming it"). Mine (Reading 7):
   any call argument whose value tree holds a `Text` leaf equal to a
   declared `World`/`Graph` name, in `action` and `check` steps — it
   subsumes the two argument carriers and is the only rule testable at this
   base. Alternatives: only `var.set`/`var.is` calls and *operation*
   arguments (then the tests' input must be a `var.set` call, which also
   carries the unknown-id finding at this base, or a declared operation,
   which carries the gate finding while the flag is false); or also scanning
   `Condition`/`Branch` `expr` text, which cannot work today (those node
   kinds are refused at stage 3, `runnable.rs:543–558`, and no parser
   exists) and would need an expression grammar no row owns yet. If the
   architect knows what "a page reference" means precisely, say so.
5. **Name set.** Mine: a use is refused when *any* declaration of that name
   is `World`/`Graph` (fail closed; the message names the first such
   declaration in document key then authored order). Alternative: the first
   declaration of the name in `GameDefinition::variables()` order wins
   (`crates/crpg-game/src/compile.rs:141–146`) — but that set omits
   `EventGraph.locals`, so a graph-local `World` name would be missed
   (fact-pack risk §9).
6. **Which graphs are walked.** Mine: `Document::Triggers` pages only,
   mirroring `validate_runnable` (`runnable.rs:489–593`) and `PageSet`.
   Alternative: every `EventGraph` including standalone `crpg.graph/1`
   (never runs today; row 30's `not_executed` warning is its only finding).
7. **Where the vocabulary seam lives.** Mine (T194c): `crpg-script` grows
   declaration-without-handler support, an operations store and `Option`
   handler lookups, so F0i flips the constant in its own crate and F13 binds
   handlers later without touching `crpg-game`. Alternative A: `crpg-game`
   binds refuse-stub handlers — rejected: F0i cannot then tell an operation
   id from a page action at `advance`. Alternative B: `crpg-script`'s
   `campaign_interpreter` derives the declarations from the `LoadedCampaign`
   itself — rejected: a second implementation of "which ids are operations",
   disagreeing with the table the definition carries.
8. **Target rules.** Mine: `CallRow.target: Option<TargetRule>` with T194b's
   `crpg-sim` accessor for the built-ins and a documented 1:1 map
   `None→Forbidden, Optional→Optional, Required→Required` for declared rows.
   Alternatives: a hard-coded built-in map in `crpg-game` (rejected: two
   tables can drift — fact-pack risks §9.1–2), or store `OperationTarget`
   and map at the host (rejected: the host's `OperationHandler.target` is
   `TargetRule`, `crates/crpg-sim/src/operation/registry.rs:32–42`, so the
   mapping would exist in every caller).
9. **One build or two.** Mine (E-1): compile's stage 5 runs the same
   `build_interpreter` the hosts run (empty handlers), which requires moving
   the page-set collection ahead of stage 5. Alternative: stage 5 keeps
   `campaign_interpreter(&loaded, page_vocabulary(...))`
   (`crates/crpg-script/src/campaign.rs:84–102`) and `build_interpreter` is
   a second call path over the same inputs — no restructure, but A3.4's
   "every fault it could raise was raised by `compile`" is argued instead of
   constructed.
10. **`build_interpreter`'s failure shape.** Mine: `Result<Interpreter,
    InterpreterBuildError>` with `Vocabulary` and `Pages` arms, `Pages`
    documented unreachable after `compile`. Alternative: return
    `Interpreter` and `expect` (the crate already does this post-stage,
    `compile.rs:159–160`) — less API, a panic path on a host bug.
11. **The C11 re-pin.** Mine: re-pin as Reading 13 says (the gate finding
    replaces the `Pages` refusal for a page call to an operation). The only
    alternative that keeps C11 literally green is placing the new checks
    after stage 5 — impossible, since stage 5 refuses every non-vocabulary
    id first (`interpreter.rs:615–628`).
12. **Flag-on acceptance coverage.** Mine: a crate-private
    `page_findings(…, pages_call_operations: bool)` seam with unit tests for
    both values (T12, B5). Alternative: no test until F0i flips the constant
    and its contract adds the end-to-end twin; weaker now, simpler API.
13. **Engine page rows.** Mine: `quest.set`/`quest.is` are `CallTable` rows
    (`PageAction`/`PageCheck`) built from `crpg_data::page_actions()`/
    `page_checks()` (`crates/crpg-data/src/ir.rs:277–287`). Alternative: the
    classifier special-cases the two ids and the table holds only
    `crpg.actions/1` and built-in rows.
14. **The name.** I call the type `CallTable` because it also carries page
    actions and checks (open question 1); if the architect reads the row as
    operations only, `OperationTable` with the same rows minus the page
    kinds is the rename.

## Agent log

- 2026-12-24 (UTC) · opencode-go/mimo-v2.6-pro + T194-draft-b · Wrote the blind F0j-2 contract draft: the call table built from the sim registry and `crpg.actions/1`, compile's unknown-id, gate and variable refusals with two new codes, the `crpg-script` declarations seam and the per-host interpreter build, in five one-crate parts with no new dependency edge and no digest change.
