# Draft contract b — F0c-2b "Quest move, step 2": the staged script entry (`crpg-script`)

Blind draft for the Claude architect; second of two independent drafts, written
without sight of the other. Base `b3bfa162`. Every claim about current code is
cited `file:line` at that base; `crates/` is byte-identical to the fact pack's
base `038dcbd5` (`git diff --stat 038dcbd5 b3bfa162 -- crates` is empty), so the
pack `docs/reviews/F0c-2b-F0i-script-facts.md` was re-checked line by line where
relied on and its citations confirmed. T185 (F0c-2a, `crpg-sim`) is not landed at
this base (`grep StagedState crates/crpg-sim/src` finds nothing) but is being
implemented now, so this draft treats its Shared interface
(`tasks/T185.md:281–374`) as existing and builds on it. Where I am unsure, the
uncertainty is named in "Open questions for the architect" and nowhere hidden.

## Task
Give `crpg-script` step 2 of the quest move (ADR-0039 A2.5 item 2,
`docs/adr/0039-crpg-range-and-scope.md:896–897`; row F0c-2b `:1805`): the
interpreter and `PageContext` read and stage through `crpg_sim::StagedState`
instead of `&mut World`. `Interpreter::advance(&mut World, …)` survives only as
a transitional adapter over the new staged entry, because `crpg-server`'s page
pass calls it until F0f (`crates/crpg-server/src/host/pages.rs:98–100`). No
behaviour, trace, hash or save byte changes: every slice keeps its exact
keep/drop rule, refusal order and report, and the quest and continuation state
moves to the `StagedState` methods T185 defines (`tasks/T185.md:307–334`) with
no observable difference. This task edits `crpg-script` (source, its own tests,
its two doc files) and nothing else.

## Parts
| Part | Crate | Scope | Proves | Two keys |
|---|---|---|---|---|
| F0c-2b | `crpg-script` | `Interpreter::advance_staged`; `advance` as a pinned adapter body; `PageContext` over `&'a StagedState` plus `quest_state`; the four interpreter mutators and `is_quest` staged; tests migrated; the two doc files | adapter ≡ staged entry (S1), the moved rows' assertions unchanged (S2–S5 keepers), no golden or hash byte moves | yes: `tests/interpreter_contract.rs` |

One part, one implementer run: one new public method, one pinned adapter body,
one changed constructor parameter (crate-private), one new `PageContext` method,
five changed private signatures, one changed handler line, a mechanical test
migration and two doc files. No other crate builds against a changed signature
(Reading 3), so there is no companion part.

Routing (`docs/AGENT_TEAM_PLAN.md` §4.2): row F0c-2b is kind **C**, not S-set
(`docs/adr/0039-crpg-range-and-scope.md:1805`), so an O1 implementer and, since
`crpg-script`'s suites are already written as implementer/contract pairs
(`tests/interpreter.rs` / `tests/interpreter_contract.rs`,
`tests/campaign_pages.rs` / `tests/campaign_pages_contract.rs`), a two-keys
module from a model of another family for the five S-rows below.

## Readings
Decisions this draft makes; each is approved with the contract.

1. **What F0c-2b owns.** Row F0c-2b (`:1805`) and T185's manager edit for it
   (`tasks/T185.md:784–790`): the staged entry, the transitional adapter, the
   `PageContext` migration, the interpreter's staging calls and this crate's own
   tests. Not owned: the adapter's deletion (Reading 6), F0f's page pass
   (`crpg-server`), F0i-1's operation seam (`crpg-sim`), F0i-2's
   `PageEffect::Operation`, `bindings.rs` (T029b's slice runs on `World` and is
   untouched; `crates/crpg-script/AGENTS.md` "Known traps"), F0c-2d's storage
   move.
2. **One staged entry, one pinned adapter (point 1 of the brief).** The staged
   entry is `Interpreter::advance_staged(&self, staged: &mut StagedState,
   events: &[ScriptEvent], limits: Limits) -> AdvanceReport` — the name and the
   whole shape are today's `advance` (`crates/crpg-script/src/interpreter.rs:
   765–770`) with `&mut World` replaced by `&mut StagedState`. The adapter
   **keeps the name `advance` and its exact signature** (`:765–770`), because
   `crpg-server/src/host/pages.rs:100` and `crpg-game/tests/interpreter_build.rs
   :29` call it and must keep building unchanged (brief, inputs 4). Its body is
   pinned verbatim (Interface): `StagedState::new(world.clone(),
   CampaignState::new())`, one `advance_staged` call, `into_parts()`, one
   assign-back of the world half, and nothing else — no check, no branch, no
   report rewrite. Identity is then proved two ways: by construction (the body
   is given, not merely tested) and behaviourally by S1, which runs both
   entries on twin fixtures over every slice class and asserts equal
   `AdvanceReport` (it derives `PartialEq`, `crates/crpg-script/src/interpreter.rs
   :395,408,438,454`) and byte-identical worlds through the crate's `snapshot`
   (bytes + `state_hash`, `tests/interpreter.rs:30–39`). The adapter discards
   the staged `CampaignState` half (`.into_parts().0`); that is precisely why it
   must be deleted before F0c-2d (Reading 6).
3. **No other crate must change for F0c-2b (point 2).** The complete set of
   `Interpreter::advance` callers outside this crate is one line:
   `crates/crpg-game/tests/interpreter_build.rs:29` (its `run` helper,
   `:27–31`). `crpg-server`'s production call is `src/host/pages.rs:100`;
   `crpg-testkit` and `crpg-godot` never call `advance` (`crpg-godot` names
   `crpg_script::Interpreter` only as the field type at
   `crates/crpg-godot/src/core/mod.rs:176` and binds pages at `:640`, `:752`;
   `crpg-testkit`'s `advance` calls are `Host::advance`, e.g.
   `crates/crpg-testkit/tests/host_movement.rs:481`). All four keep building and
   behaving unchanged through the retained adapter. But the adapter's deletion
   (Reading 6) cannot compile `crpg-game`'s tests until that one line has moved
   onto `advance_staged`, and **one task = one crate**, so the move is a
   `crpg-game` edit of its own: it is named in Manager edits (my pick: F0j-2's
   `crpg-game` step, which already owns the per-host interpreter build,
   `:1810`), and it is a stated dependency of the deletion step.
4. **Which tests move, which stay (point 3).** Every `crpg-script` test that
   calls `advance` or reads a `World` quest accessor moves onto `StagedState`:
   `tests/interpreter.rs` (every `advance` call site — 68 of them, e.g. `:237`,
   `:1464`; fixture writes `world.set_quest_state` at `:234` and ~30
   more; reads `world.quests()`/`world.quest_state` at `:255`, `:548` and ~25
   more), `tests/interpreter_contract.rs` (`world_with_quests` `:64–70`,
   `advance_now` `:72–79`, reads at `:207` and ~25 more),
   `tests/campaign_pages.rs` (`:115`, `:205`, `:213`) and
   `tests/campaign_pages_contract.rs` (`:212`, `:261`, `:268`, `:327`, `:338`,
   `:385–386`). The move is mechanical: the test builds
   `StagedState::new(world, CampaignState::new())`, stages fixture quest writes
   through `set_quest_state`, calls `advance_staged`, and reads assertions
   through `staged.world()` (non-quest reads and `snapshot`) and
   `staged.quests()` / `staged.quest_state()`. **No assertion is weakened**: the
   events, limits, report assertions, fault fields and `snapshot` comparisons
   are copied unchanged; only the value under test gains a `CampaignState::new()`
   half that no test writes, so `snapshot(staged.world())` is today's
   `snapshot(world)` exactly (T185 Q-2 pins the delegation of each staging
   method to the `World` method of the same name, `tasks/T185.md:505–508`).
   **Stays on the adapter**: exactly the new S1 equivalence rows (they are the
   adapter's own contract, and nothing else may exercise it),
   `tests/executable_set.rs` (it calls no `advance` and no quest accessor; its
   pins at `:149–163` are untouched), `tests/action_bindings.rs` and
   `tests/audit_gaps.rs` (the `bindings` slice; `ActionBindings::dispatch` keeps
   `&mut World`, `crates/crpg-script/src/bindings.rs:409–415`), and
   `tests/support/mod.rs` (it builds fixtures and definitions only — no
   `advance`, no quest accessor; verified by grep). Outside `crpg-script`,
   `crpg-game/tests/interpreter_build.rs` stays on the adapter **unchanged** at
   this task (Reading 3).
5. **A slice is kept or dropped whole; errors and their order are unchanged
   (point 4).** The per-slice value becomes a whole `StagedState` clone of the
   base (today `world.clone()`, `crates/crpg-script/src/interpreter.rs:870`
   fresh, `:933` resumed). Kept: `Completed` (`:874–876`) and `Suspended`
   (`:878–885`, `:942–957`) assign the slice's staged value back **whole**
   (`*base = slice`), exactly today's `*world = staged`. Dropped: `Faulted`
   (`:887–889`, `:958–966`) drops the slice's staged value entirely — its quest
   writes, holder records and its `Spawned`/`Despawned` all vanish — and
   returns empty held events. Kept *outside* the slice, on the base, exactly as
   today on the live world: the stale-continuation despawns (`:900–908`,
   `:915–923`), the faulted resume's holder despawn (`:958–966`), and the
   `wait` with no `Port::Next` edge's clone-despawn-assign (`:926–931`). Error
   order is untouched: the dispatch and unit budgets (`:986–1009`) before the
   handler (`:1012–1053`), `MAX_PAGE_EFFECTS` (`:1056–1063`) before the
   per-effect unit charge (`:1065–1076`), and `apply_effect`'s own order
   (`:1143–1171`): read `from`; unknown quest → `QuestMoveRefused`; state not a
   state of the quest → `QuestMoveRefused`; `from == Some(state)` → `Ok(None)`
   with no write and no event; `!rule.allows_move(from, state)` →
   `QuestMoveRefused`; else `set_quest_state` and `QuestEntered`. The `expect`
   "a resumed holder holds a continuation" (`:1109`) stays, on
   `StagedState::set_continuation`'s `Result` (T185, `tasks/T185.md:327–331`).
   Each check keeps its position and its `Fault` fields
   (`{node, quest, from, to}` at `:455–491`).
6. **The step that deletes the adapter: F0c-2b2 (point 5).** Name:
   **F0c-2b2 — "Quest move, step 2b: the transitional `advance` adapter
   goes"**, a `crpg-script` row placed in ADR-0039 immediately after F0f
   (`:1816`) and before F0c-2c (`:1817`), depending on F0f and on the
   `crpg-game` test move (Reading 3), with F0c-2d (`:1818`) gaining it as a
   dependency. Position rationale (T185's manager edit, `tasks/T185.md:784–790`):
   after F0f the host's page pass no longer calls `advance`
   (`crpg-server/src/host/pages.rs:100` becomes F0f's `Campaign::run_script` +
   `advance_staged`), and before F0c-2d because the adapter builds
   `CampaignState::new()` and keeps only the world half, so after F0c-2d moves
   quest writes into campaign state (`tasks/T185.md:801–806`) it would drop
   every page quest write. **It owns** exactly: `crates/crpg-script/src/
   interpreter.rs` (delete `advance`, drop the transitional note from
   `advance_staged`'s doc), `crates/crpg-script/tests/interpreter.rs` and
   `tests/interpreter_contract.rs` (delete the S1 rows — they are the only
   remaining callers of the adapter; every other assertion already runs on the
   staged entry, so deleting them weakens nothing),
   `crates/crpg-script/AGENTS.md` and `docs/architecture/crpg-script.md` (drop
   the transitional notes, signed entries). Nothing else: `crpg-server` is
   clean after F0f, `crpg-game` after its own move, and `crpg-testkit` and
   `crpg-godot` never named `advance` (Reading 3).
7. **The interpreter needs nothing `StagedState` does not offer (point 6).**
   Audit of every `World` access in `crates/crpg-script/src/interpreter.rs`
   (the fact pack's list, §3.4, re-checked): reads — `due_continuations`
   (`:785`), `continuations().get` (`:900`), `combatants`/`creatures` inside
   `ScriptEvent::from_sim` (`:194`, `:199`) — all go through
   `StagedState::world() -> &World` (`tasks/T185.md:311`); staging —
   `quest_state` (`:1143`), `set_quest_state` (`:1171`), `spawn_continuation`
   (`:1112`), `set_continuation` (`:1101`), `despawn` (`:901`, `:916`, `:929`,
   `:938`, `:959`) — all are `StagedState` methods (`tasks/T185.md:314–333`);
   per-slice clone and whole-value assign-back need only `Clone` and ordinary
   assignment through the `&mut StagedState` the entry already holds (T185
   derives `Clone`, `tasks/T185.md:300`). `into_parts` serves the adapter and
   tests (`:313`). So **no `crpg-sim` change is asked for**, and none is
   designed here. Two things `StagedState` deliberately lacks are noted and
   accepted: no `world_mut`/`campaign_mut`/`campaign()` (T185 `:170–173`) — the
   interpreter neither needs nor gets them; and no campaign *read*, which makes
   the campaign half of a slice's keep/drop unobservable at this task (Reading
   10).
8. **`PageContext`'s surface (the "accessors" half of point 1).** It holds
   `&'a StagedState` and keeps `world() -> &'a World` (T185's stated shape,
   `tasks/T185.md:376–377`), and gains exactly one accessor,
   `quest_state(&self, quest: Ulid) -> Option<Ulid>`, whose named consumer is
   the built-in `is_quest` (`crates/crpg-script/src/pages.rs:186–190`, whose
   `:189` becomes `Ok(context.quest_state(quest) == Some(state))`). The
   constructor becomes `pub(crate) fn new(staged: &'a StagedState) -> Self`
   (today `pages.rs:62–64`), keeping the forge-proof rule of the module doc
   (`:59–61`). `world()`'s signature is unchanged (`:55–57`), so
   `EffectHandler`/`CheckHandler` (`:69–70`, `:74`) are unchanged and every
   host extra in `crpg-game`/`crpg-godot` keeps compiling. No `quests()`
   accessor: no named consumer exists (Open question 4).
9. **Documentation, including the stale line (point 7).** The docs list
   (below, Definition of done) includes the fix of
   `crates/crpg-script/AGENTS.md:146`, which claims "`PAGES_CALL_OPERATIONS` is
   `false` and nothing reads it yet" while `crpg-game`'s compile reads it
   (`crates/crpg-game/src/compile.rs:12`, `:114`); the corrected text is in the
   Interface. The same file's Public-surface paragraph and T053b trap section
   gain the staged entry and the transitional adapter, and
   `docs/architecture/crpg-script.md` gains the paragraph. Each doc file gets
   its own signed Agent-log entry in the same commit.
10. **What is unobservable here and who tests it.** Because nothing writes
    campaign state in `crpg-script` (the quest writes still land in the
    `World` half until F0c-2d, `tasks/T185.md:49–50`), a slice that wrongly
    dropped or rebuilt the campaign half of its `StagedState` clone is
    indistinguishable from a correct one at this task. It becomes observable at
    F0c-2d, when quest writes move into campaign state. This draft therefore
    pins the keep/drop of the world half with real assertions (S2) and asks
    F0c-2d's contract to carry the campaign-half twin (as T185 Q10 does for the
    campaign batch, `tasks/T185.md:628–646`). No test-only production hook and
    no `campaign()` accessor are added (T185 rejected both, `:170–173`,
    `:270`).

## Shared interface
`crpg_script` gains one public method and one public accessor, changes one
crate-private parameter type, and nothing else; `src/lib.rs` is untouched (its
re-export list at `crates/crpg-script/src/lib.rs:22–35` already names both
types, and its module doc's "against a staged world" at `:11` stays true).

```rust
// crates/crpg-script/src/interpreter.rs
use crpg_sim::{CampaignState, StagedState, World}; // by name, beside today's World

impl Interpreter {
    /// Runs every slice the `events` and due continuations schedule, in
    /// order, until the [`Limits::slices`] cap, against the staged state, and
    /// reports the outcome. Each slice stages on a whole clone of `staged`
    /// that it assigns back whole on completion or a `wait` and drops whole
    /// on a fault (ADR-0039 A2.5, T185).
    pub fn advance_staged(
        &self,
        staged: &mut StagedState,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport;

    /// Transitional (ADR-0039 A2.5): the `&mut World` adapter over
    /// [`advance_staged`](Self::advance_staged), kept for `crpg-server`'s
    /// page pass until F0f and deleted by F0c-2b2, before F0c-2d (its empty
    /// campaign half would drop page quest writes).
    pub fn advance(
        &self,
        world: &mut World,
        events: &[ScriptEvent],
        limits: Limits,
    ) -> AdvanceReport {
        let mut staged = StagedState::new(world.clone(), CampaignState::new());
        let report = self.advance_staged(&mut staged, events, limits);
        *world = staged.into_parts().0;
        report
    }
}
```

Private items, same names, `&mut World` replaced by `&mut StagedState` in
`run_fresh_slice` (`interpreter.rs:863–891`), `run_resume` (`:894–969`),
`execute` (`:973–1131`) and `apply_effect` (`:1135–1175`); `matching` (`:845`)
and `page_index` (`:856`) are unchanged. `advance_staged`'s body is today's
`advance` body (`:765–842`) verbatim except that `world.due_continuations()`
(`:785`) becomes `staged.world().due_continuations()` and every named `World`
call becomes its `StagedState` method (Reading 7's table). `ScriptEvent::from_sim`
keeps `(&SimEvent, &World)` (`:190–193`; `crpg-server` calls it on the live
history world at `crates/crpg-server/src/host/pages.rs:58`).

```rust
// crates/crpg-script/src/pages.rs
use crpg_sim::{StagedState, World};

/// Read-only view of the running slice's staged state. Private fields;
/// only the interpreter constructs it.
#[derive(Debug, Clone, Copy)]
pub struct PageContext<'a> {
    staged: &'a StagedState,
}

impl<'a> PageContext<'a> {
    /// The authoritative staged world as it stood before this invocation,
    /// read-only.
    pub fn world(&self) -> &'a World {
        self.staged.world()
    }

    /// `quest`'s staged state, if set — read through the staged state, so
    /// the accessor survives the quest move (F0c-2d).
    pub fn quest_state(&self, quest: Ulid) -> Option<Ulid> {
        self.staged.quest_state(quest)
    }

    /// Constructs a context around `staged`. Crate-visible only: the
    /// interpreter is the only constructor, so no handler or caller can
    /// forge a context around a state it should not see.
    pub(crate) fn new(staged: &'a StagedState) -> Self {
        Self { staged }
    }
}
```

The one behaviour line this changes is `is_quest` (`pages.rs:186–190`):
`Ok(context.world().quest_state(quest) == Some(state))` becomes
`Ok(context.quest_state(quest) == Some(state))`. `set_quest` (`:175–183`),
`PageVocabulary`, `EffectHandler`, `CheckHandler`, `PageEffect`, `Limits`, the
report types, `Fault`, `ProblemCode` and every `Display` are untouched.

## F0c-2b — the staged interpreter entry and `PageContext` (`crpg-script`)
### Interface
`src/interpreter.rs` (crate has `#![warn(missing_docs)]`,
`crates/crpg-script/src/lib.rs:2`):
- imports gain `crpg_sim::{CampaignState, StagedState}` by name (the
  `crpg-sim` edge exists, `crates/crpg-script/Cargo.toml:11`; both names are
  crate-root re-exports, `crates/crpg-sim/src/lib.rs:41`).
- `advance_staged` is today's `advance` body (`:765–842`) with `staged:
  &mut StagedState` and the per-call reads through `staged.world()`; the three
  helpers' and `apply_effect`'s first parameter become `&mut StagedState` and
  their calls become `staged.world().…` (reads), `staged.quest_state`,
  `staged.set_quest_state`, `staged.spawn_continuation`,
  `staged.set_continuation`, `staged.despawn` — the exact call list of
  Reading 7. Per slice: `let mut slice = staged.clone();` then
  `*staged = slice;` on `Completed`/`Suspended` and `drop(slice)` on
  `Faulted` (the code shape of `:870–889`, `:933–966` with `world` → `staged`
  and the clone/assign whole).
- `advance` is the pinned adapter body of Shared interface, and **nothing
  else**; its doc is the transitional note there. No `#[deprecated]` (A2.5,
  `:894–895`).
`src/pages.rs`:
- `PageContext` and its three methods exactly as in Shared interface; the
  struct doc keeps "only the interpreter constructs it" (`:46–47`).
- `is_quest`'s `:189` as above.
- The doc note on `PAGES_CALL_OPERATIONS` (`:30–32`) is unchanged (`false`).
Documentation (signed, same commit):
- `crates/crpg-script/AGENTS.md:146` becomes "`PAGES_CALL_OPERATIONS` is
  `false`; `crpg-game`'s `compile` reads it (`crates/crpg-game/src/compile.rs:12`,
  `:114`; F0j-2), and `tests/executable_set.rs:163` pins it `false`." The
  "Public surface" paragraph gains `Interpreter::advance_staged` and
  `PageContext::quest_state`, and names `advance` as the transitional adapter
  deleted by F0c-2b2; the T053b section gains one trap: "**The staged entry is
  the real one (F0c-2b).** `advance_staged` runs on T185's `StagedState`; a
  slice clones it whole and assigns it back whole or drops it. `advance` is a
  pinned `&mut World` adapter for `crpg-server` until F0f and goes at F0c-2b2,
  before F0c-2d. Tests stage through `StagedState`; never give the
  interpreter a `&mut World` to mutate directly."
- `docs/architecture/crpg-script.md`: one paragraph "**The staged entry
  (F0c-2b)**" in the interpreter section (the entry, the per-slice whole, the
  adapter and its deletion step, `PageContext`'s staged reads).
### Behaviour
- **B-1 One behaviour through two entries.** `advance(w, e, l)` and
  `advance_staged(&mut StagedState::new(w.clone(), CampaignState::new()), e, l)`
  (world half taken by `into_parts`) return equal `AdvanceReport`s and leave
  byte-identical worlds (`snapshot`), for every slice class of S1. The
  adapter's body is the pinned body and contains exactly one
  `advance_staged(` call.
- **B-2 A slice keeps or drops its staged whole.** `Completed` and `Suspended`
  publish the slice's `StagedState` clone whole; `Faulted` drops it whole (its
  quest writes and holder changes vanish, `held` is empty) and, for a resumed
  slice, despawns the holder on the base; stale continuations and the
  `wait`-with-no-`Next` path behave exactly as `interpreter.rs:900–931` does
  today. Report fields (`slices`, `raised`, `skipped_firings`,
  `deferred_resumes`) and their order are today's (`:772–841`).
- **B-3 Quest moves stage through `StagedState`.** `apply_effect`'s checks and
  their order are unchanged (Reading 5), reading `staged.quest_state` and
  writing `staged.set_quest_state`; each refusal keeps its `Fault::QuestMoveRefused`
  `{node, quest, from, to}` and a successful move still raises
  `ScriptEvent::QuestEntered { quest, state }`.
- **B-4 `PageContext` reads the staged state.** `world()` is the staged `&World`
  at the invocation; `quest_state(q)` equals `staged.quest_state(q)` at that
  point in the slice (after earlier effects of the same slice); the constructor
  stays `pub(crate)` and handlers keep their `&PageContext` signatures (no
  `&mut` reachable).
- **B-5 Continuations stage through `StagedState`.** `due_continuations` is
  read once at entry (`staged.world()`); a fresh `wait` spawns through
  `staged.spawn_continuation`, a resumed `wait` writes through
  `staged.set_continuation` (the `expect` at `:1109` stays); holder despawns
  (stale, faulted, completed-resume) go through `staged.despawn`; a holder made
  or made due during a call is not resumed in it (`:785`, `:786–787`).
### Tests
Files `tests/interpreter.rs` (implementer) and `tests/interpreter_contract.rs`
(two keys, the same rows through the public API only). Each S-row is a named
function in both; the twin keeps the file's `bNN_` prefix with the same stem.
Every existing row named in Reading 4 moves with its assertions unchanged.

- **S1 `the_adapter_and_the_staged_entry_agree`** (B-1). Input: one
  interpreter over pages/quests Q (entry S1, states S1–S3, move S2→S1 allowed)
  and Q2, a fixture world `w0 = World::new(7)` (tick zero,
  `crates/crpg-sim/src/world.rs:981–992`) with placements P and P2, and eight
  arms, each run twice — `interp.advance(&mut w, &events, limits)` on
  `w = w0.clone()` and `interp.advance_staged(&mut StagedState::new(w0.clone(),
  CampaignState::new()), &events, limits)` — (i) one completing slice setting
  Q→S1; (ii) a `wait(3)` slice suspending; (iii) a refused move faulting;
  (iv) a stale holder; (v) two pages matching one death whose first slice's
  `QuestEntered` fires a `QuestStateChange` page in the same call; (vi) a due
  holder resumed to completion and a second resumed into a fault; (vii) a
  no-op call with `&[]`; (viii) `Limits::lowered(1, …)` dispatch and unit
  budget faults. Expected: the two reports `==` in every arm;
  `snapshot(&w) == snapshot(&staged.into_parts().0)` in every arm; and each
  report equals the outcome the migrated rows pin for that class (S2–S5).
- **S2 `a_slice_keeps_or_drops_its_staged_whole`** (B-2). Input: page 100 with
  node 101 `set(Q, S1)` and node 102 `set(Q2, S9)` (S9 is not a state of Q2),
  run fresh on `died(P)`; the control page with 102 `set(Q2, S4)`; and a
  resumed holder whose first node sets Q→S1 and whose second node's move is
  refused. Expected: the refused fresh slice reports
  `Faulted(QuestMoveRefused { node: 102, quest: Q2, from: None, to: S9 })` with
  `staged.quests() == []`, `raised == []` and no holder in
  `staged.world().continuations()`; the control reports
  `staged.quests() == [qp(Q, S1), qp(Q2, S4)]` and
  `raised == [QuestEntered { quest: Q, state: S1 }, QuestEntered { quest: Q2,
  state: S4 }]`; the resumed fault ends its holder (absent afterwards) and
  leaves `staged.quests() == []`. This is the migrated
  `a_refused_move_discards_the_whole_slice` (`tests/interpreter.rs:637`),
  `a_handlers_effects_apply_in_order` (`:2241`), `b7_a_refused_move_discards_the_whole_slice`
  (`tests/interpreter_contract.rs:1528`) and `a_faulted_resume_ends_its_continuation`
  (`tests/interpreter.rs:1131`) with their assertions unchanged, plus the
  whole-value framing (the campaign half rides the same keep/drop; unobservable
  now, Reading 10).
- **S3 `quest_moves_stage_through_the_staged_state`** (B-3). Input: one page
  per arm on a staged state whose `set_quest_state(Q, S2)` fixture write ran
  first: (a) `set(Q, S1)`; (b) `set(Q, S99)` (unknown quest); (c) `set(Q, S9)`
  (not a state of Q); (d) `set(Q, S2)` when Q is already at S2; (e)
  `set(Q, S4)` with the rule refusing S2→S4. Expected: (a) completes with
  `staged.quest_state(Q) == Some(S1)` and `raised == [QuestEntered{Q,S1}]`;
  (b) `QuestMoveRefused { node, quest: Q, from: Some(S2), to: S99 }`;
  (c) `QuestMoveRefused { … from: Some(S2), to: S9 }`; (d) completes with no
  write and `raised == []`; (e) `QuestMoveRefused { … from: Some(S2), to: S4 }`.
  The order of the five arms is the order of `apply_effect`
  (`crates/crpg-script/src/interpreter.rs:1143–1171`). The migrated rows
  `unknown_quest_and_stale_state_effects_are_refused` (`tests/interpreter.rs:885`)
  and `a_refused_move_out_of_a_state_reports_that_state` (`:2281`) carry the
  same pins through pages.
- **S4 `the_page_context_reads_the_staged_state`** (B-4). Input: three runs,
  two pages, quests from the standard fixture (`tests/support/mod.rs:202–216`;
  Q's moves allow S2→S1, Q2's entry is S4, Q3's is S5). Page A: node 101
  `action set(Q, S1)`, node 102 `check is(Q, S1)`, `True` → 103 `set(Q2, S4)`,
  `False` → 104 `set(Q3, S5)`. Page B: node 201 `check tick_zero`, `True` →
  202 `set(Q, S1)`, `False` → 203 `set(Q3, S5)`, where `tick_zero` is a
  trusted extra check bound through `PageVocabulary::new(vec![], vec![…])`
  returning `Ok(context.world().tick() == crpg_core::Tick::ZERO)` (`Tick::ZERO`,
  `crates/crpg-core/tests/time.rs:24`). Run 1: page A on `died(P)` over a
  staged state whose fixture write `set_quest_state(Q, S2)` ran first.
  Run 2: page B on `died(P2)` over a fixture world ticked twice
  (`crpg_sim::tick`, `crates/crpg-sim/src/tick.rs:23`) before staging.
  Run 3: page B on `died(P2)` over a fresh `World::new(7)`. Expected: run 1
  takes the `True` port — node 101's effect is visible to node 102's check
  through `context.quest_state` — so `staged.quests() == [qp(Q, S1), qp(Q2,
  S4)]`, `staged.quest_state(Q3) == None` and `raised == [QuestEntered { Q, S1 },
  QuestEntered { Q2, S4 }]`; run 2 takes the `False` port (the staged tick is
  2, not `Tick::ZERO`; `World::new` starts at tick zero,
  `crates/crpg-sim/src/world.rs:981–992`), so `staged.quests() == [qp(Q3, S5)]`
  and `staged.quest_state(Q) == None`; run 3 takes the `True` port, so
  `staged.quests() == [qp(Q, S1)]`. In every run `world()` answers the staged
  world (it returns the staged tick) and its signature is the unchanged
  `pages.rs:55–57`.
- **S5 `continuations_stage_through_the_staged_state`** (B-5). Input: (i) a
  `wait(3)` page on `died(P)`; (ii) the holder made due and resumed; (iii) a
  holder whose graph is not a page; (iv) a resumed slice whose node faults;
  (v) a `wait` page with no `Port::Next` edge. Expected: (i)
  `Suspended { holder, remaining: 3 }` with the holder's
  `ScriptContinuation { graph, node, remaining: 3 }` in
  `staged.world().continuations()`; (ii) the resume completes and despawns the
  holder on the base; (iii) `Faulted(StaleContinuation { holder })` with the
  holder despawned; (iv) the holder despawned and the slice's earlier effects
  dropped; (v) `Completed` with the holder despawned. These are the migrated
  `stale_continuations_are_removed_and_reported` (`tests/interpreter.rs:1177`),
  `a_faulted_resume_drops_the_events_it_committed_before_the_fault` (`:2305`),
  `a_resumed_wait_with_no_next_edge_completes_and_ends_its_holder` (`:2342`) and
  `a_resumed_slices_events_fire_pages_in_the_same_advance` (`:2169`), plus one
  new assertion per arm that the holder record read afterwards comes from
  `staged.world().continuations()` and the writes went through
  `StagedState`'s three continuation methods.
- **Keepers, unedited.** `tests/executable_set.rs` (all pins,
  `:59–163`), `tests/action_bindings.rs`, `tests/audit_gaps.rs`,
  `tests/support/mod.rs`; outside the crate: `crpg-game`'s Debug pin
  (`crates/crpg-game/tests/interpreter_build.rs:144–147`), every `crpg-server`,
  `crpg-godot` and `crpg-testkit` test, and every golden (DoD's golden gate).
- **Migration checklist (no assertion weakened).** `tests/interpreter.rs`:
  68 `advance` sites → `advance_staged`; `snapshot` keeps taking `&World`
  (`:30–39`) and is called with `staged.world()`; `qp` (`:41`) unchanged;
  fixture writes `world.set_quest_state(...)` become `staged.set_quest_state(...)`
  after the `StagedState` is built; reads `world.quests()`/`world.quest_state`
  become `staged.quests()`/`staged.quest_state`.
  `tests/interpreter_contract.rs`: `world_with_quests` (`:64–70`) returns a
  `StagedState`; `advance_now` (`:72–79`) calls `advance_staged`; ~25 reads
  move likewise. `tests/campaign_pages.rs:115` and
  `tests/campaign_pages_contract.rs:212` use `advance_staged`;
  `:205`, `:213`, `:261`, `:268`, `:327`, `:338`, `:385–386` read through the
  staged state. Every `assert_eq!`, `matches!` and `snapshot` comparison is
  copied verbatim; any test that cannot be migrated without changing an
  assertion is a stop-and-report.
### Owns
- crates/crpg-script/src/interpreter.rs
- crates/crpg-script/src/pages.rs
- crates/crpg-script/tests/interpreter.rs
- crates/crpg-script/tests/interpreter_contract.rs
- crates/crpg-script/tests/campaign_pages.rs
- crates/crpg-script/tests/campaign_pages_contract.rs
- crates/crpg-script/AGENTS.md (including the `:146` fix)
- docs/architecture/crpg-script.md

## Errors
| Value | Text | Notes |
|---|---|---|
| `Fault::{Budget, Handler, EffectLimit, QuestMoveRefused, StaleContinuation}` | unchanged | `crates/crpg-script/src/interpreter.rs:455–491`; `Display`/`source` pins unchanged (`tests/interpreter.rs:1969–2045`, `tests/interpreter_contract.rs:2103`) |
| `HandlerError::{Refused, UnsupportedWait}` | unchanged | `crates/crpg-script/src/bindings.rs:176–194`; unchanged code |
| `ContinuationError::NotContinuation` | `NotContinuation at script/state` | returned by `StagedState::set_continuation` (`tasks/T185.md:327–331`) and consumed by the unchanged `expect` at `interpreter.rs:1109`; not a new reachable error here |
| `VocabularyError`, `PageProblem`, `ProblemCode`, `DuplicatePlacement` | unchanged | `pages.rs:140–164`, `interpreter.rs:306–392` |
| everything else | unchanged | no `HistoryError` is ever named in `crpg-script`; no new type, variant, `Display` or `source` in this task |

## What must not change
- Every behaviour, trace, hash and save byte: every golden under
  `crates/crpg-sim/tests/goldens` and `crates/crpg-testkit/goldens` byte for
  byte (the DoD gate), every `state_hash`, `history_hash`, `campaign_hash`,
  replay and save test, and the `PageRun` reports the host keeps
  (`crates/crpg-server/src/host.rs:547`).
- `Interpreter::advance`'s name and signature (`interpreter.rs:765–770`);
  `PageContext::world()`'s signature (`pages.rs:55–57`);
  `EffectHandler`/`CheckHandler`/`EffectBinding`/`CheckBinding`/`PageEffect`/
  `PageVocabulary`/`VocabularyError` shapes (`pages.rs:34–264`);
  `ScriptEvent::from_sim(&SimEvent, &World)` (`interpreter.rs:190–193`).
- `Limits`, the three `MAX_*` constants, `MAX_PAGE_EFFECTS`,
  `PAGES_CALL_OPERATIONS` (`false`; pinned at `tests/executable_set.rs:163`),
  `PageProblem`/`ProblemCode` (15 variants), the report types and their
  derives (`interpreter.rs:395–494`), `Interpreter`'s hand-written `Debug`
  (`:292–302`, pinned at `crates/crpg-game/tests/interpreter_build.rs:144–147`)
  and its no-`Clone` shape.
- The executable-set pins and vocabulary pins (`tests/executable_set.rs:59–163`),
  the T053b invariants (no queue reads, events before resumes, per-slice
  atomicity; `crates/crpg-script/AGENTS.md`), and `bindings.rs` in full.
- Every existing test's assertions (Reading 4), byte for byte except the
  plumbing named in the migration checklist; any other failing or edited test
  is a stop-and-report.
- `crpg-contracts`, `rust-toolchain.toml`, `tools/lint/*`, every crate but
  `crpg-script`, `tasks/`, `docs/adr/`.
- No dependency; no `HashMap`/`HashSet`; no `f32`/`f64`; no `unsafe`
  (`#![forbid(unsafe_code)]`); no `#[deprecated]`; no `#[allow(dead_code)]`;
  no new `#[derive]` on `PageContext` (it keeps `Debug, Clone, Copy`,
  `pages.rs:48`; no test formats one).

## Dependency edges
None. `crpg-script` already depends on `crpg-sim` (path, `crates/crpg-script/Cargo.toml:11`)
and `crpg-core` (`pages.rs:18`); `StagedState` and `CampaignState` are
`crpg_sim` crate-root names (`crates/crpg-sim/src/lib.rs:41`). `tools/lint/deps.py`
`ALLOWED` is unchanged.

## Definition of done
`<base>` is the task's base commit (at or after `b3bfa162`, and after T185's
merge, since `StagedState` is its type).
```
cargo fmt --all
cargo clippy -p crpg-script --all-targets --locked -- -D warnings
cargo test -p crpg-script --test action_bindings --locked
cargo test -p crpg-script --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo clippy -p crpg-godot --features engine --all-targets --locked -- -D warnings
git diff --exit-code <base> -- crates/crpg-sim/tests/goldens crates/crpg-testkit/goldens
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
git diff --check
```
`git diff --name-only <base>` lists only the Owns files. Documentation
(signed, same commit) is the Interface's list: `crates/crpg-script/AGENTS.md`
(the `:146` fix plus the surface and trap entries) and
`docs/architecture/crpg-script.md` (the staged-entry paragraph), each with its
own `## Agent log` entry.

## Out of scope
- Any `crpg-sim` change: no `StagedState` widening, no `world_mut`,
  `campaign_mut` or `campaign()`, no operation seam (that is F0i-1,
  `tasks/T185.md:205–207`), no guard change.
- The adapter's deletion (F0c-2b2, Reading 6); F0f's page pass; the
  `crpg-game` test move (Manager edits); F0c-2c; F0c-2d's storage move.
- `bindings.rs` and its tests; `PageEffect::Operation` and
  `PAGES_CALL_OPERATIONS = true` (F0i-2); dialogue staging (T054); `var.*` (F4).
- Any `tasks/`, `docs/adr/`, `crpg-server`, `crpg-game`, `crpg-godot`,
  `crpg-testkit` or `tools/` edit; a new dependency; `#[deprecated]`.

## Manager edits this contract implies (not made here)
- `tasks/BACKLOG.md`: one row for the F0c-2b implementation task (T-number
  assigned), one part, kind C, not S-set, two keys.
- ADR-0039 (`docs/adr/0039-crpg-range-and-scope.md`) gains row **F0c-2b2**
  (name to taste, Open question 2) immediately after F0f (`:1816`) and before
  F0c-2c (`:1817`): "**Quest move, step 2b**: the transitional
  `Interpreter::advance(&mut World, …)` adapter and its equivalence rows are
  deleted" | C | `crpg-script` | — | F0f, F0j-2 (`crpg-game` test move); and
  row F0c-2d (`:1818`) gains F0c-2b2 in its dependency cell, so the empty
  campaign half can never coexist with campaign-state quest writes.
- ADR-0039 row F0j-2 (`:1810`, `crpg-game`) gains one clause — "its tests run
  the interpreter through the staged entry (`tests/interpreter_build.rs`'s
  `run` helper onto `advance_staged`)" — and `crpg-script` (F0c-2b) in its
  dependency cell; this is the one outside caller (Reading 3) and one task =
  one crate forbids folding it into F0c-2b2. Alternative: a standalone
  `crpg-game` row between F0f and F0c-2b2 (Open question 3).
- F0f's contract (existing row `:1816`): the page pass calls
  `Campaign::run_script(area, |staged| bound.interpreter.advance_staged(staged,
  &events, bound.limits))` instead of `HistoryWorld::run_script(|world| …)`
  (`crates/crpg-server/src/host/pages.rs:98–100`), so its trace and its
  `HostError::Invariant` mapping (`:115`) are unchanged.
- F0c-2d's contract: add the campaign-half slice test this draft cannot
  observe (Reading 10) — a page slice that stages a quest write and faults
  keeps or drops it with the slice, exactly as S2 pins the world half.

## Decisions for the user
None. The staged entry, the pinned adapter body, `PageContext`'s one accessor
and the deletion step are engine-internal choices with no effect on a player,
an author, a save or a hash (the byte-identity claim is what S1 and the golden
gate prove); the manager can apply the edits above.

## Open questions for the architect
1. **The staged entry's name.** Options: (a) `advance_staged` (my pick; keeps
   `advance`'s story legible as "the adapter over the staged entry", matching
   T185's manager-edit wording `tasks/T185.md:784–790`); (b) `advance_in` or
   `run_staged`; (c) make `advance` itself take `&mut StagedState` and rename
   the adapter `advance_world` — rejected: `crpg-server/src/host/pages.rs:100`
   and `crpg-game/tests/interpreter_build.rs:29` must keep building unchanged.
2. **The deletion step's row name.** Options: (a) **F0c-2b2** (my pick; keeps
   the quest-move family and shows it is the second half of step 2); (b)
   `F0c-2b-2` (matches F0i-1/F0i-2's `-n` style but leaves "F0c-2b" itself
   unnumbered); (c) `F0c-2e` (a new quest-move letter, but it must run *before*
   F0c-2d, which reads badly); (d) a `tasks/` T-row with no ADR row. I could
   not establish which convention you prefer.
3. **Where the one-line `crpg-game` test move rides.** Options: (a) F0j-2's
   `crpg-game` step plus a dependency edit (my pick; F0j-2 already owns the
   per-host interpreter build and its tests, `:1810`); (b) a standalone
   `crpg-game` row before F0c-2b2; (c) F0f — impossible (F0f is `crpg-server`).
4. **`PageContext::quests()`.** Options: (a) add nothing beyond `quest_state`
   (my pick; T185's surface rule is "exactly what a named consumer needs",
   `tasks/T185.md:160–162`, and `is_quest` is the only one); (b) add
   `quests() -> &[QuestProgress]` now so trusted extras can enumerate quest
   progress after F0c-2d. It is additive either way, so (a) costs nothing later.
5. **The slice's campaign half.** Options: (a) pin the keep/drop of the world
   half here (S2) and give the campaign-half twin to F0c-2d's contract (my
   pick; Reading 10 — nothing writes campaign state in `crpg-script` today);
   (b) add a crate-private test hook — rejected (test-only production code,
   T185 `:270`); (c) add `StagedState::campaign()` — rejected (T185 `:170–173`).
6. **S4's shape.** Options: (a) two pages — one `quest.is` page proving the
   mid-slice quest read, one `tick_zero` page proving `world()` is the staged
   world (my pick, and what S4 now writes); (b) one page proving both reads at
   once. (a) keeps each reading's expected result independent of the other.
7. **Adapter hardening.** Options: (a) S1's behavioural arms plus the pinned
   body (my pick); (b) also an `include_str!` source assertion in S1 that the
   adapter body contains exactly one `advance_staged(` call. The crate has no
   source-reading guard today (`crpg-sim`'s `tests/scope_guard.rs` is its own
   pattern), so (b) is a new pattern; I would add it only if you want the body
   pin enforced by a test rather than by this contract.
8. **Panic path (documented, not tested).** If a handler panics, today's
   `advance` leaves `&mut World` with every earlier slice's committed changes
   (`interpreter.rs:875`, `:879`, `:939`, `:946` assign per slice); the pinned
   adapter leaves the caller's `world` untouched (its one assign-back never
   runs). No test pins the panic path (the only `catch_unwind` in the crate is
   `tests/action_bindings.rs:1103`, the bindings slice), and through
   `crpg-server` the difference is invisible because `HistoryWorld::run_script`
   already drops its staged world on unwind (`crates/crpg-server/src/host/pages.rs:98–100`
   wrapping `crates/crpg-sim/src/history/world.rs:312–313`). My pick: document
   it here and test nothing; requiring identical panic semantics
   would need a per-slice `&mut World` assign-back, i.e. keeping a
   world-mutating loop, which defeats the migration.

## Agent log
- 2026-12-25 (UTC) · opencode-go/mimo-v2.6-pro + T190-draft-b · Wrote the blind F0c-2b draft from ADR-0039 A2.5 item 2, T185's Shared interface and manager edit, and the re-checked fact pack at `b3bfa162`: one `crpg-script` part with `advance_staged` as the real entry, `advance` as a pinned `&mut World` adapter proved identical by construction and by S1, `PageContext` over `&'a StagedState` with one new accessor, the mechanical test migration with its keepers, and F0c-2b2 named as the adapter's deletion step with the one `crpg-game` caller it must not break.
