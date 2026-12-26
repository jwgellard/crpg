# CRPG Atlas — Research Findings and Agent Handoff

**Purpose:** Build a local, interactive architecture explorer for `https://github.com/jwgellard/crpg` that helps a non-Rust project owner understand how the engine is assembled, how gameplay flows through it, what is implemented, and where changes would have effects.

**Decision:** This is ready for a *phased agent handoff*, but not as an instruction to build every proposed feature at once. Start with a short tool-evaluation spike and a deliberately constrained MVP. Do not invent a custom Rust semantic analyser or a universal UML modeller as the first task.

**Research cut-off:** 26 December 2026. Repository-specific observations below were checked against the public `master` branch during this research. The analyzer must always record the exact commit it indexed.

---

## 1. Product definition

CRPG Atlas is not primarily a UML generator. It is a **source-grounded, multi-view architecture explorer**.

The primary user is the engine owner, who wants to understand the project without first becoming a Rust developer. Secondary users are coding agents and developers who need to answer implementation and change-impact questions.

The product should answer questions such as:

- What are the major parts of the engine, and what depends on what?
- What actually happens when a player attacks an enemy?
- How do ruleset data, simulation, server, persistence and Godot presentation connect?
- Where are character stats, combat, quests, navigation and saving implemented?
- Which tests exercise a particular system?
- Which ADRs explain why a subsystem is designed this way?
- What would likely be affected by changing a particular module or type?
- What is implemented, partial, planned, documented-only or not verified?

The product must never imply that a relationship exists merely because an LLM generated a plausible explanation.

### Core design principles

1. **Overview first, drill down on demand.** Never open with every symbol in the repository.
2. **Different questions need different views.** Crate dependencies, gameplay sequences, type relationships and lifecycle state machines are distinct visualisations over a shared evidence model.
3. **Evidence on every assertion.** A user must be able to click an edge or statement and inspect source path, line range, documentation, test or ADR supporting it.
4. **Separate fact from interpretation.** Visually distinguish observed source facts, documented design intent, reviewed/manual knowledge and AI-generated inference.
5. **Use AI as an explainer, not as the source of truth.** AI summaries must cite the indexed graph and source references; unsupported claims remain explicitly unverified.
6. **Keep it local and read-only initially.** No cloud upload, repository mutation, or code-editing capability is required for the first release.
7. **Keep one versioned graph model.** All views, search, AI answers and future integrations consume the same generated data.

---

## 2. What the research says worked

### 2.1 CodeSee Codebase Maps and Function Maps

CodeSee's Codebase Maps provide automatically generated interactive repository maps, folder/file hierarchy, dependency links, filtering/hiding and annotations. Its documentation describes maps as a way to support onboarding, code diving, planning and review maps for pull requests.

The product-design account for Function Maps is particularly useful:

- It explicitly says that indiscriminately showing functions overwhelms users.
- It found that users think in terms of a few important pieces of business logic or architectural cruxes, not every helper and routing function.
- The successful interaction was to begin with a code snippet and progressively add related symbols, forming a focused path/tree.
- It moved beyond direct function calls to include class/type relationships and implementation hierarchies.
- It supported manually created links because static call relationships are not the whole architecture.
- It added annotations and a publish/share model; the article says the canvas-heavy notes design did not ship, so do not copy every prototype idea.
- The author reports that Function Maps became the main selling point, while language and editor coverage became important product demands. CodeSee was acquired by GitKraken in February 2024; this is not evidence of product failure.

**CRPG Atlas implications:** start from a user question or important feature, reveal only the relevant path, support non-code conceptual relationships and annotations, and keep source code visible beside the map. Avoid the “all functions on a canvas” approach.

Sources:
- CodeSee overview: https://docs.codesee.io/docs/getting-started
- CodeSee onboarding: https://docs.codesee.io/docs/codebase-onboarding-overview
- CodeSee maps guide: https://github.com/Codesee-io/docs-maps/blob/main/docs/guide.md
- Function Maps design and lessons: https://fifthrevision.com/projects/function-maps.html
- Function Maps VS Code extension: https://github.com/Codesee-io/vscode-functions

### 2.2 SciTools Understand

Understand's dependency model is a strong technical precedent. It represents code entities (files, classes, functions, variables) and references connecting them. Dependencies are then aggregated across levels such as file, class and architecture. Critically, a dependency edge retains the references that caused it, so a user can drill down to the exact code lines.

Its graph product offers dependency, call, butterfly, UML, sequence and control-flow diagrams from one parsed model.

**CRPG Atlas implications:** derive relationships from lower-level evidence and aggregate upward. Never store only an opaque “crate A depends on crate B” edge if you can retain the exact imports/symbol references behind it.

Sources:
- Dependency semantics: https://scitools.dev/help/dependencies/what-are-dependencies.html
- Graph capabilities: https://scitools.com/graphs
- Understand overview: https://scitools.com/understand

### 2.3 GitNexus

GitNexus is the closest modern open-source analogue found in this research. It indexes repositories into a graph of symbols, calls, dependencies and execution flows, and exposes the graph through a CLI, browser UI and coding-agent MCP tools. It uses Tree-sitter parsing, resolution logic, a graph database and Sigma.js for rendering.

Its current README lists Rust among supported languages. More importantly, its language inventory and Rust-specific ingestion-gap document demonstrate disciplined honesty about coverage:

- Rust's smart-pointer handling is deliberately conservative.
- Trait dispatch, qualified pointees, opaque implementations and macro-generated behaviour have boundaries.
- Passing fixtures establish only the tested cases, not language-wide completeness.
- The project distinguishes a wrong-target edge, a visible unresolved gap, an invisible gap, an N/A case and a grammar-unavailable result.

GitNexus also has incremental indexing and freshness checks. Its docs record real operational issues: native database add-on installation, platform/ABI mismatches, memory limits, and cases where a failed non-atomic incremental write can damage the current index. This is a useful reminder that index reliability and recoverability are product features, not implementation details.

**CRPG Atlas implications:** benchmark GitNexus against this repository before writing an extractor. It may provide an immediate useful baseline or reusable design lessons. Do not assume its Rust graph is complete or treat an absent edge as proof that no relationship exists. Retain the tool's uncertainty and coverage reporting.

Sources:
- GitNexus repository: https://github.com/nxpatterns/gitnexus
- Language support matrix: https://github.com/nxpatterns/gitnexus/blob/main/gitnexus/README.md#supported-languages
- Language ingestion inventory: https://github.com/nxpatterns/gitnexus/tree/main/docs/languages
- Rust-specific gaps: https://github.com/nxpatterns/gitnexus/blob/main/docs/languages/rust-ingestion-gaps.md
- Type resolution limitations: https://github.com/nxpatterns/gitnexus/blob/main/type-resolution-system.md

### 2.4 Structurizr and the C4 model

Structurizr uses one architecture model to render multiple views. It is deliberately “models as code” rather than a freehand drawing app. Its documentation also makes the important point that detailed code-level diagrams are generally not the right default; they should be reserved for important or complex components.

**CRPG Atlas implications:** maintain a unified graph, but render different filtered views: system context, crate/container, subsystem/component, and selected code-level detail. Do not force every level into one UML diagram.

Sources:
- Structurizr: https://docs.structurizr.com/
- Why models as code: https://docs.structurizr.com/as-code
- Features and multiple views: https://docs.structurizr.com/features
- C4 model: https://c4model.com/

### 2.5 Sourcetrail — useful precedent, cautionary maintenance lesson

Sourcetrail was an offline, open-source interactive source explorer with search, graph and source views. It is a relevant precedent for symbol navigation and a three-panel exploration experience. Its original repository was archived by the maintainers in December 2021 and its documented language support did not include Rust.

The available evidence confirms the archive, but does **not** establish a definitive reason for discontinuation. Do not repeat unsupported claims that it failed because of funding, business model or architecture. The practical lesson is simply that a custom source explorer creates an ongoing language-indexer and maintenance burden; prefer existing language infrastructure and keep the first scope narrow.

Sources:
- Archived repository: https://github.com/CoatiSoftware/Sourcetrail
- Documentation: https://github.com/CoatiSoftware/Sourcetrail/blob/master/DOCUMENTATION.md

---

## 3. What empirical research says about visualisation

The evidence is encouraging but task-dependent. These studies do not prove that any graph UI automatically improves comprehension.

- A controlled experiment on execution-trace visualisation (Extravis) found a 22% reduction in time and a 43% increase in correctness for the experiment group on its program-comprehension tasks. Source: Cornelissen, Zaidman & van Deursen, *A Controlled Experiment for Program Comprehension through Trace Visualization*, IEEE TSE (2011): https://research.tudelft.nl/en/publications/a-controlled-experiment-for-program-comprehension-through-trace-v/
- A 2022 controlled experiment on DynaCity reported that professional developers completed the studied comprehension tasks 11.7% more correctly and used 5.83% less of the allotted time than with its comparison visualisation. It also found that visual encoding choices (colouring nodes as well as edges) helped root-cause analysis. Source: https://cris.fau.de/publications/277227816/
- A CodeCity controlled experiment involved 41 participants across four locations in three countries and reported statistically significant improvements in task correctness and completion time for its studied program-comprehension tasks. Source: https://2011.icse-conferences.org/content/software-systems-cities-controlled-experiment.html
- A study of architecture-diagram graphical elements reported a 63% effectiveness gain from changing the visual encoding configuration in its studied setting. This supports treating visual grammar as a design decision, not decoration. Source: https://doi.org/10.1007/S10664-008-9069-5

**Design conclusion:** visualisation is most promising when it answers a concrete task: trace a behaviour, find a dependency, identify the owner of a behaviour, or understand a change. Use purposeful views, grouping, filtering, highlighting and source-level drill-down. Do not rely on a pretty global graph as the main product.

---

## 4. Rust-specific extraction strategy

This is the most important engineering decision. Rust's syntax, macros, generics, traits, feature flags, conditional compilation and build scripts make simplistic text parsing insufficient for accurate semantic claims.

### Recommended extraction stack

**A. Cargo metadata — authoritative workspace/package layer**

Use `cargo metadata --format-version 1` to obtain workspace members and resolved package dependencies. Pin the format version. It is stable and intended for machine-readable tooling.

**B. cargo-modules / cargo-arc — fast structure baseline**

- `cargo-modules` can display crate module trees, intra-crate dependencies and orphan modules.
- `cargo-arc` draws the Cargo workspace as a collapsible crate/module tree with `use` dependencies and can check architecture rules.

Use these tools in the spike to see what they already provide. Do not assume their outputs constitute a complete semantic call graph.

**C. rust-analyzer — semantic navigation layer**

Use rust-analyzer through its Language Server Protocol (LSP) where practical. Its semantic model resolves syntax into modules, functions, types and references; its documented features include find-all-references, go-to-definition, go-to-implementation and workspace-symbol search.

Prefer querying the LSP as an external process over depending on rust-analyzer's internal crates as a library. Its internals are not a stable public analysis SDK. Capture the analyzer version, workspace/configuration and diagnostics for every indexing run.

**D. Tree-sitter — fast syntax/fallback layer**

Tree-sitter is useful for incremental syntax parsing and can power fast structural indexing, but syntax alone does not resolve Rust trait dispatch, macro expansions or full type relationships. Use it for fallback structural facts, not to label uncertain call edges as exact.

**E. rustdoc JSON — not the MVP foundation**

Rustdoc JSON output remains experimental/nightly-gated in the official rustdoc book. It can be evaluated as an optional enrichment source, but it should not be a required input to a stable, repeatable first release.

**F. Metrics — optional diagnostic, not architecture**

Mozilla's `rust-code-analysis` provides syntax-tree-based code metrics. It can later identify complexity hotspots, but metrics do not explain architecture and should not be used to infer runtime relationships.

Sources:
- Cargo metadata: https://doc.rust-lang.org/cargo/commands/cargo-metadata.html
- cargo-modules: https://github.com/regexident/cargo-modules
- cargo-arc: https://github.com/seflue/cargo-arc
- rust-analyzer architecture: https://rust-analyzer.github.io/book/contributing/architecture.html
- rust-analyzer features: https://rust-analyzer.github.io/book/features.html
- Tree-sitter Rust grammar: https://github.com/tree-sitter/tree-sitter-rust
- rustdoc unstable JSON output: https://doc.rust-lang.org/nightly/rustdoc/unstable-features.html
- rust-code-analysis: https://github.com/mozilla/rust-code-analysis

### Extraction must be evidence-aware

Never infer that a call edge is exact just because the callee name matches. Rust traits, generics, macros, function pointers, closures, feature flags and conditional compilation make that unsafe.

Each relationship must carry an evidence class:

- `observed_exact`: compiler/LSP-resolved symbol reference or direct syntax relationship with exact declaration identity.
- `observed_structural`: e.g. a `use` import, module declaration, field type or Cargo dependency.
- `documented`: explicit link or statement in an architecture document, ADR, task or AGENTS.md.
- `reviewed_manual`: a human-authored relationship, such as “this subsystem owns campaign migration”.
- `inferred`: AI/heuristic suggestion, never silently upgraded to a fact.
- `unknown_or_unresolved`: analysis attempted but could not resolve the relationship.

Absence of an edge must not be represented as “no dependency” unless the relevant extractor's coverage is known to be complete for that construct. Surface coverage, unresolved count, skipped files, unsupported constructs and analyzer diagnostics.

---

## 5. Recommended architecture

### 5.1 Pipeline

```text
Git checkout (pinned commit)
  ├── Cargo metadata / Cargo manifests
  ├── Rust semantic facts (rust-analyzer LSP)
  ├── Rust syntax fallback (Tree-sitter, optional)
  ├── Docs / ADRs / tasks / AGENTS.md / README
  ├── Schemas / rulesets / campaigns / client assets
  └── Tests and CI configuration
          ↓
   Extractors (independent, replaceable)
          ↓
   Normaliser + identity resolver + evidence/provenance
          ↓
   Versioned Architecture Graph (JSON; optionally SQLite search index)
          ↓
   Query/filter layer
          ↓
   Local web UI: multiple views over one graph
```

The analyser and viewer should be separate. The analyser can run as a CLI command and generate a snapshot; the viewer can serve that snapshot locally. This avoids coupling UI rendering to Rust compiler work.

### 5.2 Graph entities

MVP node kinds:

- repository, workspace, crate, module, file
- important public type: struct, enum, trait
- important function/method (not every local/helper initially)
- architecture document, ADR, task, AGENTS.md
- test/test module
- feature/concept (curated or documented)
- workflow/flow (curated walkthrough)

Possible later node kinds:
- schema, ruleset, campaign package, Godot scene/script/resource, executable/binary, CI job, external dependency, runtime trace event.

### 5.3 Relationship kinds

- `contains` / `defines`
- `cargo_depends_on`
- `imports` / `references`
- `calls` (only where target resolution evidence supports it)
- `implements` / `has_type`
- `tested_by`
- `documented_by` / `decided_by`
- `part_of_feature`
- `next_step_in_flow`
- `may_affect` (heuristic only)

An edge must include its direction, provenance, evidence class, source reference(s), extraction method/version and graph revision.

### 5.4 Stable identifiers and freshness

Use stable IDs derived from repository-relative path + fully qualified symbol identity, with a separate revision-specific record. Do not use display names as IDs.

Every generated snapshot must include:
- Git commit SHA and branch/ref
- indexing timestamp
- toolchain / cargo / rust-analyzer / Tree-sitter versions
- relevant Cargo features and target/cfg context
- extractor versions
- files parsed, skipped and failed
- unresolved relationship counts by kind

If a source hash changes, mark its previous explanation/graph evidence stale until reindexed. Never leave stale generated content looking current.

### 5.5 AI explanation layer

AI-generated descriptions should be concise and written for a non-Rust reader. They must cite node/edge IDs and source locations used as evidence. Store the model-generated text separately from extracted facts. Regenerate only when its evidence set changes or a user requests it.

The agent may suggest a missing conceptual relationship, but it must be tagged `inferred` until approved. It must not rewrite ADRs or project documentation automatically.

---

## 6. User experience and visualisation choices

### Required modes

1. **Overview / C4-style map:** a handful of major system areas (campaign authoring, data/compilation, rules, simulation, server/services, presentation) and real dependency directions. This is curated/aggregated, not a raw all-symbol graph.
2. **Crate explorer:** crate → module → file hierarchy, with collapsible groups and directed dependencies. Clicking a dependency reveals the imports/references behind it.
3. **Feature explorer:** select “combat”, “saving”, “character creation”, “questing”, etc.; show contributing crates/modules/types/tests/docs, with evidence and implementation status.
4. **Gameplay flow explorer:** curated sequence diagrams/flow maps (e.g. campaign load, character creation, move, attack, quest update, save/load). Each step links to actual code and tests.
5. **Type explorer:** selected structs/enums/traits and their fields, implementations, uses and source definitions.
6. **Lifecycle view:** state-machine diagrams for selected processes, once verified (save/restore, combat encounter, campaign loading, script execution).
7. **Change impact:** Git diff or selected symbol → directly dependent nodes, related flows, tests, ADRs and confidence boundaries.

### Main layout

- Left: navigation/search/filter tree.
- Centre: one interactive visualisation.
- Right: plain-English explanation and technical detail tabs.
- Bottom or secondary tab: exact source location / excerpt and evidence list.

Use progressive disclosure: concept first; Rust names and signatures on expansion.

### Graph technology recommendation

Do not choose a renderer based on fashion. Use a one-day spike with actual indexed data.

- **React Flow + ELK** is the initial favourite for curated workflows, sequence-like maps, custom cards, handles and side panels. React Flow is a node editor/diagramming toolkit; ELK provides hierarchical/layered layouts and supports compound graphs. React Flow's own documentation warns that large/complex node graphs require careful memoisation and rendering discipline.
- **Cytoscape.js** is a strong option for arbitrary dependency/network graphs and graph analysis, including compound nodes and selectable subgraphs.
- **Sigma.js + Graphology** is worth evaluating if a high-level overview needs to render very large graphs; Sigma uses WebGL, and its documentation describes performance with hundreds of thousands of nodes and edges. It is less suited to rich workflow cards than React Flow.

**MVP rule:** render only a focused subgraph (selected crate, feature or path), not the full symbol graph. Start with React Flow + ELK unless the spike demonstrates that a network renderer is necessary. Keep graph-query logic separate from the rendering library so the renderer can be changed later.

Sources:
- React Flow: https://reactflow.dev/
- React Flow performance guidance: https://reactflow.dev/learn/advanced-use/performance
- React Flow + ELK example: https://reactflow.dev/examples/layout/elkjs
- ELK layered layout: https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-layered.html
- Cytoscape.js: https://js.cytoscape.org/
- Sigma.js rendering: https://www.sigmajs.org/concepts/rendering/
- Graphology: https://graphology.github.io/

---

## 7. Scope for first release

### In scope

- Local-only read-only browser UI.
- One command to index the checked-out repository and one command to serve the result.
- Workspace/crate dependency map.
- Crate/module/file tree.
- Search for crate, module, file, type, function, doc and ADR.
- Right-hand panel with plain-English summary and evidence/source links.
- ADR and architecture document cross-links.
- Three reviewed end-to-end flows: campaign loading/definition creation, combat/action resolution, persistence save/load. Exact paths and functions must be discovered and verified against code; do not use illustrative assumptions as facts.
- Status labels: verified/implemented, partial, planned, documented-only, unverified. These must be derived from explicit source/test/task metadata or reviewed curation, not inferred from file names.
- Exact Git commit/revision display.
- Export graph as JSON and static SVG/PNG for sharing.

### Out of scope for MVP

- Editing source code or diagrams.
- Live collaboration and user accounts.
- Hosted cloud service.
- Full arbitrary Rust call graph coverage.
- Automatic inference of every runtime workflow.
- Automatic architecture documentation authoring.
- Full Godot scene/script semantic analysis.
- Cross-branch diff visualisation (later phase).
- Runtime profiling/trace collection (later phase).
- Plugin framework or custom graph database before justified by scale.

---

## 8. Required tool-evaluation spike before building

The agent must first run or inspect these tools on the actual CRPG repository, record exact commands, versions, duration, failures and results:

1. `cargo metadata --format-version 1`
2. `cargo modules structure` and `cargo modules dependencies` (if it installs/builds against the pinned toolchain)
3. `cargo arc -o <output.svg>` and `cargo arc check` (where practical)
4. GitNexus `analyze --index-only` on a disposable worktree or copy; inspect its graph and Rust conformance/coverage output. Do not let it modify AGENTS.md or repo-local agent configuration during the benchmark.
5. Start rust-analyzer for the workspace and test representative queries: workspace symbols, definition, references, implementation, modules, trait methods, macro-generated code and cfg/feature-specific code.
6. Compare the outputs for the same known relationships.

Produce a short `docs/architecture-explorer/tool-evaluation.md` with:
- which tool produced which facts;
- missing and false-positive cases;
- install/runtime constraints;
- whether an output can be consumed programmatically;
- recommendation for each extractor;
- exact test repository commit.

Do not spend time building a parser until this spike shows an actual gap that blocks the MVP.

---

## 9. Implementation phases

### Phase 0 — Evaluation and data contract

Deliver: tool-evaluation report, proposed JSON schema, sample graph for one or two crates, source/evidence conventions. No frontend polish.

Exit criteria: The sample accurately represents the real crate structure and dependency directions, and every displayed edge has provenance.

### Phase 1 — Useful architecture browser

Deliver: local web UI, overview, crate/module explorer, search, source/document links, commit marker. No AI requirement.

Exit criteria: The owner can answer “what are the main subsystems and which crates/modules implement them?” without opening Rust files first.

### Phase 2 — Feature and flow explorer

Deliver: three reviewed gameplay/engine flows, right-side explanation, source and tests per step. Use manually reviewed flow definitions initially; automate discovery only where reliable.

Exit criteria: The owner can trace each selected workflow from authored data or client action to authoritative simulation result and persistence/presentation where applicable.

### Phase 3 — Types, status, and AI explanations

Deliver: important type relationships; test/doc/ADR links; explicit status metadata; evidence-grounded AI summaries. Add unresolved coverage indicators.

Exit criteria: Each explanation is traceable to its evidence and stale summaries are detected.

### Phase 4 — Change impact and agent integration

Deliver: diff/symbol impact view, CI snapshot refresh, optional MCP endpoint for agents. This phase must not be a prerequisite for MVP usefulness.

---

## 10. Acceptance tests

### Data correctness

- Every crate and Cargo dependency shown matches `cargo metadata` at the recorded revision.
- Workspace members and external packages are distinguished.
- Crate/module hierarchy matches parsed module declarations; orphan or excluded files are surfaced.
- Every source-level edge includes a source range or an explicit reason why no range is available.
- Ambiguous trait/macro/function-pointer dispatch is marked unresolved or inferred, never fabricated as exact.
- Cargo feature/cfg context is included in graph snapshot metadata.
- Documentation links resolve to current files; removed/moved documents are reported.
- Test links point to actual tests or test modules, not guessed coverage.
- Stale generated graph or summaries are visibly marked.

### User experience

- The default screen contains a small number of readable nodes, not every file or function.
- Selecting a node highlights direct dependencies and dependants without changing the entire graph unpredictably.
- Users can collapse/expand crates and modules.
- A selected edge can be traced to its evidence.
- A selected feature shows related source, docs, tests and flows.
- The user can switch between a plain-English description and technical details.
- Search can find a symbol even when its exact Rust spelling is not known (fuzzy search).
- The UI remains usable on the actual repository with all MVP data loaded.

### Operational

- Indexing is repeatable and records its commit.
- Index generation does not mutate source code, docs or agent configuration.
- Failed indexing does not destroy the last known-good graph snapshot.
- Offline operation works after dependencies are installed.
- Re-indexing changes the snapshot deterministically for unchanged source/tool versions.

---

## 11. Suggested repository placement

Keep this as a standalone developer tool, not a runtime subsystem:

```text
tools/
  crpg-atlas/
    analyzer/
      extractors/
      normalizer/
      schema/
    web/
    fixtures/
    package.json
    README.md

.atlas/                 # generated local index; gitignored by default
  graph.json
  index.sqlite          # only if needed for full-text/query scale

docs/
  architecture-explorer/
    tool-evaluation.md
    data-model.md
    user-guide.md
```

The actual placement should be reconciled with existing repository conventions before files are created. Keep `.atlas` out of version control unless the owner explicitly wants a committed snapshot.

---

## 12. Agent execution prompt

You are implementing CRPG Atlas in `jwgellard/crpg`.

**First task: do Phase 0 only.** Do not begin by scaffolding the full application. Inspect the repository's current instructions and architecture. Run the tool-evaluation spike using a clean/disposable worktree where third-party tools might write files. Record the exact repository commit, tool versions and commands. Compare Cargo metadata, cargo-modules, cargo-arc, GitNexus and rust-analyzer for one representative slice of the codebase.

Then propose the smallest versioned graph schema that supports crate, module, file, symbol, document, ADR, task, test and feature nodes; `contains`, `depends_on`, `imports`, `references`, `documented_by`, `decided_by` and `tested_by` relationships; exact source provenance; evidence class; analyzer version; and graph revision.

Create `docs/architecture-explorer/tool-evaluation.md` and a sample graph JSON. Include examples of unresolved/ambiguous relationships. Do not generate AI summaries yet. Do not make any changes to engine crates. Do not add a graph database or large framework without demonstrating need.

Before moving to Phase 1, report:
1. What worked out of the box.
2. What did not work or was inaccurate.
3. The smallest reliable extraction stack.
4. Recommended rendering library based on the measured graph and interactions.
5. The sample graph and its provenance.
6. Remaining risks and an implementation plan for the first useful UI.

The quality bar is a trustworthy small explorer, not an impressive but ungrounded graph.

---

## 13. Research source index

Primary tool and product documentation:

- Cargo metadata: https://doc.rust-lang.org/cargo/commands/cargo-metadata.html
- rust-analyzer architecture: https://rust-analyzer.github.io/book/contributing/architecture.html
- rust-analyzer features: https://rust-analyzer.github.io/book/features.html
- rustdoc unstable features: https://doc.rust-lang.org/nightly/rustdoc/unstable-features.html
- cargo-modules: https://github.com/regexident/cargo-modules
- cargo-arc: https://github.com/seflue/cargo-arc
- GitNexus: https://github.com/nxpatterns/gitnexus
- GitNexus Rust gap inventory: https://github.com/nxpatterns/gitnexus/blob/main/docs/languages/rust-ingestion-gaps.md
- SciTools Understand graph model: https://scitools.dev/help/dependencies/what-are-dependencies.html
- CodeSee maps: https://docs.codesee.io/docs/getting-started
- CodeSee Function Maps product-design account: https://fifthrevision.com/projects/function-maps.html
- Sourcetrail archive: https://github.com/CoatiSoftware/Sourcetrail
- Structurizr: https://docs.structurizr.com/
- React Flow performance: https://reactflow.dev/learn/advanced-use/performance
- ELK layered layout: https://eclipse.dev/elk/reference/algorithms/org-eclipse-elk-layered.html
- Cytoscape.js: https://js.cytoscape.org/
- Sigma.js WebGL renderer: https://www.sigmajs.org/concepts/rendering/
- Graphology: https://graphology.github.io/
- Mozilla rust-code-analysis: https://github.com/mozilla/rust-code-analysis

Empirical research:

- Cornelissen et al. (2011), trace visualization controlled experiment: https://doi.org/10.1109/TSE.2010.47
- DynaCity controlled experiment (2022): https://doi.org/10.1016/j.infsof.2022.106989
- Wettel, Lanza & Robbes (2011), CodeCity controlled experiment: https://doi.org/10.1145/1985793.1985868
- Naab (2008), graphical elements in architecture visualization: https://doi.org/10.1007/S10664-008-9069-5

Repository:

- CRPG engine: https://github.com/jwgellard/crpg
- Current workspace manifest: https://raw.githubusercontent.com/jwgellard/crpg/master/Cargo.toml
- Current README: https://raw.githubusercontent.com/jwgellard/crpg/master/README.md

---

## Agent log

- 2026-12-26 (UTC) · claude-code/opus-5.5 (manager) + T218 · Moved the owner's Atlas research handoff here from the untracked `atlas/` folder, unchanged, at the owner's request, so Phase 0 and later Atlas sessions read it from the repository.
