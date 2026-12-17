# Evaluation of the external architecture review (2026-12-06)

Source: `crpg_architecture_review_manager.docx` (repo root, untracked), a
management report titled "Architecture review: CRPG engine suitability for
broad, extensible CRPG development". It was written from the GitHub sources
without a build, and it did not see the unmerged `task/T170` branch
(ADR-0039, Proposed). Every claim below was checked against `master` +
`mgr/session-126-batch` at `b2c1e44`, and against ADR-0039 at `c70e4f2`.

Verdicts: **Confirmed** (the evidence holds and the point matters),
**Partly** (the evidence holds, the remedy is too broad or already planned),
**Wrong** (the evidence does not hold), **Done** (already handled).

## Summary

The report is mostly right about the code, and right about the main risk:
the engine's extension seams are closed enums and one area-scoped `World`,
so each new mechanic is engine work. Three findings are confirmed, urgent and
**not covered by ADR-0039**: one general action/operation path (2.2, 3.5),
an owner for campaign-wide state (3.1), and one game bootstrap for both hosts
(3.6). ADR-0039 already covers the report's Phase 0 (scope envelope), the UI
point (3.4) and the grid (3.3).

The most important consequence is sequencing. ADR-0039's F2–F5 (T171a–e)
add creation, progression, equipment, rest, reactions and variables. Written
on today's seams, each family would add more closed `CombatAction`-style
variants, more protocol tags, more `host.rs` branches and more fields on the
area-scoped `World`, which is the pattern the report warns against (§1, "the
pattern to avoid"). **The action and state-scope decisions should be made
before the T171 contracts are written**, as an addition to ADR-0039, not as a
separate phase that stops the work.

The report's remedy is sometimes larger than the goal needs: a full
subsystem/plugin runtime (2.1) and a schema registry for arbitrary document
types (2.3) go beyond D85's tier-1-first rule. Narrower versions are
proposed below.

## Finding by finding

| # | Report finding | Verdict | Evidence checked | Recommendation |
|---|---|---|---|---|
| 2.1 | `World` is a fixed domain model | **Partly** | `crates/crpg-sim/src/world.rs:72–126`: concrete stores for combatants, combat, creatures, movers, continuations, dialogues, quests; `:3` "one loaded area's worth of state". | Agree with the risk, not the full remedy. ADR-0039 X2 confines custom state to stats, tags, variables and faction values, which serves layer 1 and Lua. Add one typed, hashed, saved **custom-state store** keyed by a namespaced id for X3 (trusted Rust) systems, instead of a general subsystem lifecycle. Decide it with 3.1. |
| 2.2 | Combat is the general action model | **Confirmed, critical** | `crpg-sim/src/combat.rs:1069` `CombatAction { UseAbility, EndTurn, Stop }`; `crpg-script/src/bindings.rs:49` every trusted page action returns `Vec<CombatAction>`; `crpg-net/src/protocol_v4.rs:97` intents `DeclareAction{ability,target}`, `EndTurn`, `Stop`, `Pause`, `Unpause`, `RequestMode`, `DeclareMove`. | Before T171b/c: an ADR item for one authoritative **operation** type (namespaced id, typed parameters checked against a declared signature, as `ActionSignatureStore` already does for pages), validated and applied by the host in one place. Combat becomes its first user; rest, equip, level-up, creation commit (ADR-0039 L4) are the next ones, not new enums. Proof: a non-combat operation (rest, or a persuade check) runs with no new `CombatAction` variant and no new protocol tag. |
| 2.3 | Document types are closed | **Partly** | `crpg-data/src/document.rs:505` `enum Document` with versioned tags; `inventory.rs` fixed kinds. | The closed, versioned set is a deliberate strength (D32c, strict validation). Do not replace it. Add one **`custom` document kind**: namespaced type id, data validated against a schema the package declares (ADR-0039 X5 already requires declared parameter schemas), referenceable by id. Medium priority; after 2.2/3.1. |
| 2.4 | Authoring IR exceeds the interpreter | **Confirmed** | `crpg-data/src/ir.rs:76–196`: 11 triggers, 7 node bodies. `crpg-script/src/interpreter.rs:561–611`: only `Death` and `QuestStateChange` execute; `Condition`, `Branch`, `Sequence`, `CallScript`, `CallGraph` are refused. They are refused when the host starts, not by `crpgc check` (no `unsupported_*` code in `crpg-cli`, `crpg-data` or `crpg-edit`). | Cheap and worth doing now: `crpgc check` and the editor report every unexecutable trigger and node as a positioned error (one crate, `crpg-cli` or `crpg-data`). Keep Lua (ADR-0005, D27e) rather than a new VM, but hold T055 to the report's requirements: bounded instructions and memory, structured errors, and no state between calls (ADR-0039 X2), since Lua coroutines cannot be saved. |
| 3.1 | No campaign vs area state owner | **Confirmed, critical** | `world.rs:60–66` holds `continuations`, `dialogues`, `quests` in the area `World`; `:67` the `Campaign` object "does not exist"; ADR-0039 "campaign variables … have no run-time store anywhere"; party is a host fact (`crpg-server.md:271`). ADR-0039 F4 plans variables "as World state", which would deepen the problem. | Decide scopes before F4, F10 (party) and F11 (travel): campaign (quests, variables, factions, party, calendar), area, encounter, session. Proof: a quest state and a variable survive an area unload/reload and travel, and are in the save and the hash. |
| 3.2 | Clock, scheduling and action economy coupled | **Partly** | ADR-0029 chose a two-mode time model on purpose and it covers tier 1. | No re-architecture now. Add a tier-2 guard to ADR-0039 GD: a contract that adds a cost or timing rule names whether it is clock, scheduler or action-economy, so an action-point or simultaneous-turn game is not blocked later. |
| 3.3 | Spatial model is 3D/navmesh | **Partly; evidence wrong** | Positions are `[f32; 3]` (`crpg-sim/src/transform.rs:28`), not fixed-point as the report says. Grid is ADR-0036 S5, ADR-0039 F16. | Keep F16. Add one cheap proving test: an encounter whose combatants have no transform resolves actions (the "abstract encounter" of report §6). |
| 3.4 | UI vocabulary is closed | **Done (pending)** | `crpg-data/src/ui.rs:325` `UiSection`, `:430` `UiScreenKind`. | Already ADR-0039 UA1–UA5 and open question 4. Recommend answer (b). |
| 3.5 | Protocol shaped by current mechanics | **Confirmed** | See 2.2. | Same fix as 2.2: one `Operation { id, params }` intent validated on the server against the loaded definition; the closed tags stay for transport-level controls (pause, mode). |
| 3.6 | Embedded and dedicated hosts boot differently | **Confirmed, critical** | `crpg-godot/src/core/mod.rs:932` builds the page interpreter (`crpg_script::campaign_interpreter`) and binds it (`:640`, `:752`). The dedicated server (`crpg-server/src/main.rs:1–14`) loads a host save and a navmesh; it never compiles the campaign or binds event pages, so quests and event pages do not run on a dedicated server. | Breaks the user's rule that single-player is the same server running in the background. One platform-neutral function in `crpg-server` (or below it) turns a campaign directory into the host's game definition, pages included; Godot and the dedicated binary both call it. Proof: the same campaign and the same command sequence give the same `state_hash` on both hosts. |
| 3.7 | `host.rs` and `combat.rs` too large | **Confirmed** | `crpg-server/src/host.rs` 13,256 lines; `crpg-cli/src/main.rs` 6,288; `crpg-sim/src/combat.rs` 5,612; `crpg-server/src/quic.rs` 4,105. | Also a token cost: every worker that touches the host reads a 13k-line file. Split by responsibility (admission, command handling, replication, capture, runner) as a behaviour-preserving task per crate, done before 2.2's host work. |
| §5 | Persistence temp file | **Confirmed, low** | `crpg-persist/src/file.rs:19` fixed sibling suffix `.crpg-tmp`. | Low: one writer per save today. Fix when the editor and a host can write the same save. |
| §5 | Ingestion size budgets / TOCTOU | **Confirmed, medium-low** | No per-file or total byte budget for campaign files (only `action_signatures.rs:35–49`). | Add budgets before packages come from other people (X4, mods). |
| §5 | Player authentication | **Done** | `crpg-server/src/lib.rs:26` invitation credentials checked in constant time; `main.rs:672`. | Nothing to do beyond confirming peer-to-player binding in the review pass R4 below. |
| §5 | CI `CAMPAIGN_IO` flake | **Done (tracked)** | Handover "Blocked: M4 exit Q3". | Keep as is. |
| §1 Phase 0 | Agree the compatibility envelope | **Done (pending)** | D85, ADR-0039 G1–G6, range table. | Accept ADR-0039 with the additions below. |
| §6 | Proving suite | **Partly covered** | ADR-0039 GC3, L5 cover two rulesets and a tier-1 slice. | Add the missing proofs: host parity (3.6), a non-combat operation (2.2), state across area unload (3.1), an abstract encounter (3.3), unexecutable authoring refused at check time (2.4). |

## Recommended changes to the plan

1. **ADR-0039 additions before acceptance** (or an ADR-0040 that ADR-0039's
   follow-ons depend on): A1 one operation path (2.2, 3.5); A2 state scopes
   and the custom-state store (3.1, 2.1); A3 one game bootstrap (3.6). The
   T171b–e contracts then cite A1–A3 instead of each inventing a seam.
2. **Small tasks that need no new decision**, any time:
   `crpgc check` refuses unexecutable triggers and nodes (2.4); host-parity
   test that fails today (3.6); `host.rs` split (3.7).
3. **Proving tests** from the table above become ADR-0039 acceptance
   evidence (its "Acceptance and evidence" section).
4. **Not adopted:** a general subsystem/plugin lifecycle, a schema registry
   for arbitrary document types, a custom VM instead of Lua, and a stop on
   feature work. Each is larger than tier 1 needs; the narrower forms above
   keep the same doors open.

## Follow-up reviews

The full architecture review programme that this evaluation starts is in
[README.md](README.md).

## Agent log
- 2026-12-06 (UTC) · claude-code (Opus 5.5) + user request (evaluate the external review) · Checked each finding of the external report against the code and ADR-0039 and recorded verdicts, so the plan changes rest on verified evidence rather than on the report alone.
