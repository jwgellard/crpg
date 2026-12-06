# ADR-0039: Product scope and the full-stack CRPG range — tiers, the three-layer test, the game creator, and the range table

Date: 2026-12-06 (UTC)
Status: **Proposed** (H-accept pending). Filed by T170 (architect). Until
the user accepts it, no new M6 contract is approved (`tasks/DECISIONS-D85.md`
Q3 (a)). The open questions are at the end of this file. Amended before
acceptance, on 2026-12-06, with section A (foundations first), and revised
the same day (revision 2) for the section A review, R3 and R5; the
"Revision 2" note under Supersession and corrections maps each review
finding to the text that answers it.

Numbering: ADR-0030 is reserved for T024q and ADR-0037 for the lane-1 QUIC
mapping (ADR-0038's numbering note); 0039 is the next free number.

## Context

D85 (`tasks/DECISIONS-D85.md`, all decided by the user on 2026-12-06) turns
the project's goal into a scope question:

- **Q1.** The product is "an engine to deliver any CRPG". "Any CRPG" is not
  narrowed in advance; T169 lists candidates and the user sets the boundary.
- **Q2.** The editor edits the whole game: "the ruleset, the campaign, what
  the player sees, everything", including "custom game components like UI".
- **Principle.** "This project doesn't have to provide everything, but should
  provide the tools to build anything." Three layers: common CRPG systems as
  editable data; a small, well-defined extension route for anything else;
  never a promise that the editor does everything without code. This is the
  guard against spec §3.1's universal-metamodel trap.
- **Q3 (a).** M4 and the approved M6 parts continue; no new M6 contract until
  this ADR is accepted; T172 audits the approved ones once it lands.
- **Q4.** The boundary by family: roguelikes in; stat-driven first-person in,
  aim-driven edge; turn-based squad and sandbox games in, real-time sandboxes
  edge; gamebooks in; action RPGs, JRPGs, Souls games and MMOs outside. For
  roguelikes "T170 must show procedural maps, permadeath and runs, and item
  interactions as data or a supported hook".
- **Q5.** "Any CRPG" is the ceiling, not the target. Tier 1: the Neverwinter
  Nights / Baldur's Gate tradition with any ruleset, full support as editable
  data in the editor, first. Tier 2: the other Q4 "in" families, checked only
  so that no tier-1 choice blocks them. Tier 3: Q4's edge families, through
  the extension route only.

The evidence is the T169 fact pack, `docs/research/T169/README.md` (here
**FP**; "FP 6" is its Part 2 system 6, and `S7` is source key S7 of
`R19b-deep.md`). The fact pack places 29 games in tier 1, 18 of them by its
own Reading R1 ("and kin"), 30 in tier 2 and 10 in tier 3.

### What is true today (checked on `task/T170` at `53cf475`)

D85's background quotes ADR-0029's Context of 2026-10-21. Part of it has
since been closed, so the starting point is corrected here:

- **Closed since ADR-0029.** Typed and derived stats, actor-stat, constant
  and opposed defences, bonus stats, damage dice per outcome, rolled
  initiative, effects on stats with tag grants (T136b,
  `docs/architecture/crpg-data.md` "Kernel-range surface"; executed by T137,
  `docs/architecture/crpg-sim.md:170–272`); the two-mode time model, pause,
  mode switching and engagement (ADR-0029 T1–T16, P1–P9, Amendments 1–2;
  T138, T141, T157, T165); persistent creature records outside fights
  (T139, `crpg-sim.md:386`); free movement and range (ADR-0036; T036, T037,
  T148, T149); the ruleset UI document with generated defaults (T142,
  `crates/crpg-data/src/ui.rs`).
- **Half closed** (R3 C5, C6; R1 F1, F4).
  - Sides from factions (Amendment 1): the sim makes a faction id a side
    (`crates/crpg-sim/src/combat.rs:323–325`), but `Faction.relations` is
    unread, every faction opposes every other, and the embedded bridge picks
    the player's side from display text (`crpg-godot/src/core/authority.rs:442–447`).
  - Event pages with quest moves (T053, T167c, T168) run on the embedded
    host only. The dedicated server never binds pages (R1 F1).
- **Still narrow.**
  - Only `Int` stats execute, and only inside an encounter
    (`crpg-sim.md:191`); a creature record holds base values only.
  - Tags are carried but nothing reads them (`crpg-sim.md:254`).
  - Effects last whole rounds only (`crates/crpg-data/src/combat.rs:360–361`);
    there is no permanent or while-equipped effect.
  - Damage always lands on the health stat.
  - `OnRest` pools are accepted and never refilled (ADR-0029 Context
    "Refresh"; `crates/crpg-sim/src/combat.rs:1456`); there is no rest.
  - There is no character creation, progression, reaction or equipment
    model. `Creature.inventory` is a list of item ids
    (`crates/crpg-data/src/document.rs:141`) that no sim, server, net or
    client code reads; `Item` is stats, tags and a model (`:151–173`).
    `crpg-script` reads item and prop tags only to match event subjects
    (`crpg-script/src/campaign.rs:66–67`; R3 C9).
  - Placement overrides (`/stats/<k>`, `/faction`, `/inventory`, `/model`)
    are validated and editable, and never applied: the sim reads a
    placement's id, prefab and position only (R3 F1).
  - `Campaign.entry` is never read: the embedded host opens the first
    encounter in document order (`crpg-godot/src/core/mod.rs:941–943`; R3 F2).
  - `crpgc validate` accepts what host start refuses: 9 of 11 triggers, 5 of
    8 node kinds, unknown action ids and a death page with no subject pass
    validation and refuse the whole campaign at open (R3 F3).
  - Campaign variables are declared (`document.rs:81`, `:491`) but have no
    run-time store anywhere.
  - Dialogue conditions are opaque strings (`document.rs:250`, `:265`); the
    dialogue engine T054 is open.
  - The event-page vocabulary has two built-ins, `quest.set` and `quest.is`;
    every other action is a trusted Rust extra the host binds
    (`docs/architecture/crpg-script.md` "Event pages (T053)"). An extra's
    whole effect vocabulary is `PageEffect::SetQuestState`, the one variant
    (`crpg-script/src/pages.rs:32–40`; R3 C7). Two of 11 triggers (`Death`,
    `QuestStateChange`) and three of 8 node kinds (`Action`, `Check`,
    `Wait`) execute.
  - `KernelHook` has nine variants and nothing dispatches them
    (`crates/crpg-rules/src/hooks.rs:26`; ADR-0029 K3(c)). Lua is T055 (M8).
  - The party is the union of the bound sessions' control lists, a host fact,
    not world state (`docs/architecture/crpg-server.md:271`).
  - `crpg.ui/1` has no consumer outside `crpg-data`, and no editor operation
    can address it: it has no `id` and is not an indexed kind (R3 F5). The
    client draws a fixed demo HUD (`apps/client/scripts/CombatHud.gd`, T051)
    in four fixed scenes (`apps/client/scenes/`). The GDScript surface
    exposes no pools other than movement, no stats, effects, tags or
    timeline, although the wire carries them (R3 O12).
  - Odds preview (ADR-0029 U9) has a sim function
    (`crpg-sim/src/preview/mod.rs:305`) and no host, wire or HUD consumer
    (R3 F12).
  - Movement is free, in metres. The grid layer is a seam, not a feature
    (ADR-0036 S1–S5).
- **Extension today.** Native plugins are deferred (E023, D07). Spec §12.1
  allows no client code from content. ADR-0029 U2/U4 make the player UI
  closed data. ADR-0038 P3 ranks "the user's own game" after module authors
  and agents. Spec §22 lists 33 postponements as exclusions.

### The architecture review of 2026-12-06 (added before acceptance)

An external architecture report was checked against the code in
[`docs/reviews/architecture-2026-12/00-external-review-evaluation.md`](../reviews/architecture-2026-12/00-external-review-evaluation.md)
(here **R0**). Two passes followed:
[R1](../reviews/architecture-2026-12/R1-host-parity.md) (is single player the
same server as multiplayer?) and
[R2](../reviews/architecture-2026-12/R2-extension-trace.md) (what must change
to add a mechanic?). Three findings are critical and were not covered by this
ADR as filed:
- every player verb is a closed `CombatAction` / `IntentBody` / host
  `Intent` variant, so each new mechanic needs edits in seven crates and a
  new protocol version (R0 2.2, 3.5; R2 F1, F6);
- no owner exists for campaign-wide state; quests sit in the area `World`
  and variables have no run-time store (R0 3.1; R2 F2);
- the embedded host builds the game from the campaign and the dedicated host
  does not, so event pages and quests never run on a dedicated server (R0
  3.6; R1 F1, F2).

The user decided on 2026-12-06 ("Foundations first",
`docs/reviews/architecture-2026-12/README.md`, "User decisions") that the
answers go into this ADR as section A, and that their contracts come before
any T171 contract. The same decision asks the user to confirm the bootstrap
crate's placement at acceptance (open question 11).

Revision 2 answers three later passes in the same folder:
[the section A review](../reviews/architecture-2026-12/ADR-0039-A-review.md)
(findings F-01 to F-28, cited "F-nn"),
[R3](../reviews/architecture-2026-12/R3-data-family-coverage.md) (does every
`crpg-data` family pass L1? cited "R3 Fn", "R3 Cn", "R3 On") and
[R5](../reviews/architecture-2026-12/R5-code-structure.md) (is the code shaped
for change? its split rows S0a, S0b, S1 and F0d-1, F0d-2 are adopted).

## Decision

Items are normative and numbered so a contract can cite them and a test or
a review can prove them. Prefixes: G goal and tiers, L the three-layer test,
X the extension route, GC the game-creator persona, UA the player-UI
amendment, GD tier-2 guards, SP spec changes, A the foundations, RT the
range table.

### G. Goal and tiers

G1. **Goal.** The engine lets a game creator build any CRPG in a Q4 "in"
family. The order of the work is set by tier 1 only.

G2. **Tier membership** is the fact pack's game list, as amended by the
answers to open questions 1 and 2. Until they are answered, the four games
of open question 1 are **held**. A held game sets no tier-1 requirement and
is checked as tier 2.

G3. **Tier-1 requirement.** A design is a tier-1 requirement when any one of
these holds:
- FP names a Q5-named tier-1 game for it (tier mark `1`);
- FP names only a game placed in tier 1 by Reading R1 that is not held (`1†`);
- an accepted ADR, the spec's MVP or Greenhollow scope (§17.2–17.4), or
  D85's T171 list names it for a tier-1 ruleset family or game (`1A`).
  FP Reading R7 says that a missing tier-1 flag is not evidence that no
  tier-1 game uses a design.

A design whose only tier-1 source is a held game is marked `1?` and treated
as tier 2 until open question 1 is answered.

G4. **Tier 2** is checked only for blocking. Where a tier-1 contract could
block a tier-2 design, this ADR names a guard (GD). The contract that owns
the seam carries the guard as one of its items. That item is proven by a
test where the seam is code, and by T172's review otherwise.

G5. **Tier 3** is checked only for "could the extension route carry it".
No engine contract is written for a tier-3 design, other than the route
points X1–X5.

G6. **Outside** families (FP game list, Q4) are not a goal. No item here
may be justified by them.

### L. The three-layer test (the Principle)

L1. **Layer 1, editable data.** A design is *supported* when every layer it
touches holds:
- a `crpg-data` family describes it;
- the authoritative server executes it (sim, script, host);
- the client presents it from replicated facts and the ruleset UI document;
- the editor reaches it through ADR-0038's operations (C) and `crpgc` forms
  (W).

A data family whose run time, presentation or editing is missing is a gap,
not support. "The authoritative server" means both hostings (A3): a family
the embedded host runs and the dedicated host does not is a gap. The fourth
bullet's `crpgc` forms are unmet for every family until T059d (`crpgc
apply`) and T103f (the `on` operation) merge; RT2 scores the Ed column at
the operation layer and says so (R3 C8).

L2. **Layer 2, the extension route,** is exactly X1–X5 below. A design not
covered by layer 1 must be buildable through them by a game creator who does
not edit engine crates.

L3. **Layer 3, no promise.** The editor does not promise to build every
design without code. A design marked H in the range table needs layer-2 code
(script, host or client package). The editor's part in such a design is to
declare, place, parameterise and validate the code (X5), never to author it.

L4. **Rules run on the server.** Every game-rule operation is a command the
authoritative server validates and applies. This covers character creation,
level-up, equip, rest and reaction choice. The client only presents choices
from replicated facts, in single player as in multiplayer (AGENTS.md
authority rule). Test: a creation or level-up command that breaks the
ruleset's constraints is refused with a typed error and changes nothing.

L5. **Common systems are families, not a metamodel.** Each new family is
the smallest data shape two different rulesets need (spec §3.3's discipline).
None adds a `crpg-rules` concept, except the kernel gaps named in
ADR-0029 K3. Test: each T171 family is exercised by two rulesets of
different shape (open question 8).

### X. The extension route (layer 2)

X1. **Server script (portable, sandboxed).** Event pages (T053) are data,
and they run now. Lua handlers come with T055: on kernel hooks, and as page
actions and checks with declared signatures (`ActionSignatureStore`). They
are T1 content (spec §12.1): they ship in the campaign or ruleset package,
run only on the authoritative server under the D17 budgets, and run alike
on Windows and Linux.

X2. **Custom state lives in the World.** A custom system keeps its state only
in ruleset-declared stats on creatures and items, tags, campaign variables
(at run time, F4) and faction values. A script keeps no state of its own
between calls (`crpg-script.md` "Page atomicity"), so state is saved, hashed
and replayed with everything else. "The World" here means the authoritative
state in A2's scopes: campaign variables are campaign scope, never a field of
an area `World` (A2.3), and A2.7 rules out a second custom store for tier 1.

X3. **Trusted host bindings (Rust).** A game creator's Rust actions, checks
and hook handlers are bound by the host. Today this is a seam, not yet a
route: the `PageVocabulary` extras (T029b, T168 Reading 17) can add checks
and actions, but an extra can only return `PageEffect::SetQuestState`
(R3 C7). It becomes a route when a page action can call an operation (A1.7,
F0i) and a game creator can register operations (A1.2, F13). They are T0 code: compiled
into the game creator's own server build, for both targets (ADR-0012).
Dynamic loading stays deferred (E023, D07). How the game creator's crate
relates to the workspace is open question 5.

X4. **Client presentation package.** The game's own client content (Godot
scenes, GDScript, themes, widgets) registers custom screen and section kinds
and draws replicated facts and events. It is installed with the game. It is
never received from a server, and it is never authority. It reads only
replicated facts and sends only ordinary intents. Spec §12.1's rule ("never
let clients download and run campaign scripts") is unchanged; X4 is
installed code, like T0. This point exists only if open question 4 is
answered (b) or (c).

X5. **Declared surfaces.** Every X1, X3 and X4 component declares a data
surface in its package: its action, check or operation signature, its custom
trigger ids, or its parameter schema. The editor builds forms from that
declaration (ADR-0038 I4, E2(c)). Validation checks every use of the
component against it. Today no package slot exists: the signature-bundle
reader (`crpg-data/src/action_signatures.rs:740`) has no campaign path, and
`Trigger::Custom` has no declaration (R3 F14, O6). F13 adds one document
family, `crpg.actions/1`, in the package, carrying action, check and
operation signatures and custom trigger ids. An X3 host build writes it, so
`crpgc validate` and the editor read X3's surface without linking the game
creator's crate. Until F13, `Trigger::Custom` is refused at validation (F0q). Replicated facts
reach X4 only through the per-field grants (T027b, T140c). A plugin API for
the editor itself stays postponed (spec §22 #25).

### GC. The game creator (amends ADR-0038 P3)

GC1. **P3 becomes "Game creator (equal)".** A game creator builds a whole
game: the rules, the campaign, the player UI and presentation, and custom
components. They know CRPGs and may write some script. They need not know
Rust (X3 serves those who do), the crate layout, the protocol or the file
layout. They work in the editor and through `crpgc`.

GC2. **Equality.** No decision favours P1 or P2 over P3, or the reverse.
ADR-0038 P4 and R1 cover P3's capabilities: every capability is a C operation
and a `crpgc` form first. That includes creating the new families and placing
X5 components.

GC3. **Success.** A game creator builds a tier-1 slice in the editor. The
slice has:
- a ruleset that is neither PF2e nor `minimal-d6`;
- character creation and progression to level 3;
- inventory and equipment, a rest, a reaction and a shop;
- two areas with travel between them, and a companion.

They write code only where the range table says H. They play the slice in
single player and in two-player co-op. Measurement is open question 10.

GC4. **Never required of a game creator:** editing an engine crate, forking
the client or the server, or hand-writing JSON for anything layer 1 covers.

### UA. Player UI (amends ADR-0029 U2, U4, U10; only if open question 4 is (b))

UA1. `crpg.ui` gains one open kind, `custom`, for screens and for sections.
It names a component id and gives parameters. The parameters are data,
validated against the component's declared parameter schema (X5). The
document still holds no expressions and no scripts (U2 is kept for every
engine kind).

UA2. **Layout.** A screen may name a region from a closed set the contract
pins. There are still no coordinates.

UA3. **Fallback.** A client without the named component draws the generated
default (U5) for that screen or section and reports it once. The server
still never reads the document (U1).

UA4. **Editing.** Custom components appear in the editor with forms built from
their parameter schema. They are placed with the same C operations as engine
kinds (ADR-0038 I4, R2). The editor never edits a component's code (L3).

UA5. U8 is fulfilled by T171: `level_up` and `character_creation` bind to the
progression and creation families when those land.

### GD. Guards for tier 2 (carried by the named contracts)

GD1. **Creation steps are additive** (T171 data). The step kinds are a
closed vocabulary that grows at the current tag (D32c). `roll` (a
server-drawn value) and `choose` with grants are reserved names. Test: an
unknown step kind fails at read time with a positioned error naming the
kind. Unblocks FP 1 rolled stats and lifepath.

GD2. **Run-time areas** (T172 over T062, T063 and T068; F11). No contract may
assume that every area the World holds exists in the package. A server may
create an area at run time from a seed. The package hash covers authored
content, and the World covers generated areas. Unblocks FP 10 procedural
maps (Q4).

GD3. **Progression is optional and event-driven** (T171). With no progression
data there is no progression, which is today's behaviour. A grant can be
applied by an action as well as by a level threshold. Unblocks FP 2
skill-by-use, trainers, and no-XP games.

GD4. **Roster beyond the active party** (F10). The roster may hold members
who are not in the active party. The party size limit applies to the active
party. Unblocks FP 3 mercenary squads.

GD5. **Reaction triggers are additive** (T171). The first kinds are leaving
reach and being targeted. "After being attacked" is reserved. Unblocks FP 6
counters.

GD6. **Spatial facts reach rules only as projected tags** (T171 sim, F16).
Examples are "higher than target" and "in light". No rule reads a position
(ADR-0029 K4's pattern). Unblocks FP 5 elevation and FP 11 vision.

GD7. **Damage routing** (T171). An outcome's damage names its target pool or
stat, in an ordered list, with health as the default. Per-zone armour,
armour before health, and endurance before health are then data. Unblocks
FP 6 hit locations and FP 7 armour buffers.

GD8. **Save policy is a host and campaign setting** (F10 or T039's host
policy): normal, or one slot that is removed when the party dies. Nothing in
tier 1 assumes reloading on death. The game-over condition is data. Unblocks
FP 7 permadeath and Q4's "runs".

GD9. **Item instances carry their own stats** (T171) beside the prefab's. An
instance with no changes stores nothing extra. Unblocks durability, charges
and generated items (FP 8, FP 9).

GD10. **A campaign clock** (T171 rest; F17 travel). Rest and travel advance
a campaign-scope counter in game-time units: the campaign clock (A2.1).
Schedules, calendars and survival read it later.
Unblocks FP 10 time of day and FP 11 travel time and needs.

GD11. **No overhead-view assumption** (T172 over T050c and T068). No sim or
protocol fact assumes an overhead camera. Unblocks FP 5 step grids and FP 14
first-person views.

GD12. **Clock, scheduler and action economy stay separate** (T171, and every
contract that adds a cost or a timing rule; R0 3.2). The contract names
which of the three it changes: the campaign clock (A2.1, GD10), the
encounter timeline and its advance policy (ADR-0029), or the action economy
(pools and costs). A rule that reads two of them says so. Unblocks FP 4
action-point and simultaneous-turn games. Proof: review (T172 and each
contract review).

### SP. Spec and ADR changes (the manager applies them after acceptance)

Of spec §22's 33 postponements, only #2 blocks a tier-1 game. Two more need
words changed: #3's "dynamic pricing" would block one tier-1 design (9.2),
and #5 would block a tier-2 family that Q4 puts in (roguelikes). Every other
item is only "later".

SP1. **§3.4.** Character creation is a wizard *in data* that the client
presents and the server validates (L4). Progression is a T171 family.
Encumbrance is a derived stat over carried items. "No balance validation"
is unchanged.

SP2. **§22 #2** ("any second ruleset beyond the two throwaway test rulesets,
before Phase 11"): amended. Before M11, T171's families need T109 reshaped
into a data-only third ruleset and `srd-lite` levels (T078); see open
question 8.

SP3. **§22 #3**: a crafting system and an economy simulation stay postponed
as engine systems. Shop prices modified by stats or variables are data
(T077). Crafting is buildable as a hook over inventory actions.

SP4. **§22 #5** (procedural generation): reclassified as tier 2, through the
extension route. Guard GD2 applies from now on.

SP5. **§22 #25 and #26** apply to the editor's own extension and layout. The
game's player UI and custom components are in scope (Q2) through X4, X5 and
UA1–UA5.

SP6. **Unchanged, not blocking tier 1:** §22 #1, #4 (a creation step choosing
among authored models fits "a handful of meshes"), #6–#24, #27–#30, #31 (DM
sessions stay T085, M10) and #32–#33.

SP7. **§12.1** gains one sentence: a game's own client package (X4) is
installed code, like T0, and is never content a server sends.

SP8. **ADR-0029 K5** (out of scope: class, level, progression, character
generation, encumbrance, economy, reactions): amended. All of these except
the economy become surface families (T171). The kernel is unchanged except
for K3. The K6 rows marked OOS for levels and reactions follow.

SP9. **ADR-0038 P3** is replaced by GC1–GC4.
- I2 gains explorer groups for the new families.
- C5 gains recipes for them.
- K3's template copy covers them.

SP10. **§2.4** (the `Campaign` object): the spec gives it a message queue
for cross-area effects and "one `World` per loaded area". A2.3 makes the
`Campaign` the owner of the area worlds and of campaign-scope state, and
defers the message queue until several areas are loaded at once (F11). The
§2.4 text is amended to say so (F-25).

T172 checks the approved contracts against these items.

### A. Foundations (decided before any T171 contract)

These items answer the three critical review findings (Context, "The
architecture review of 2026-12-06"). Without them each T171 family would add
closed enum variants, protocol tags, host branches and fields on the area
`World` (R2 verdict, points 1 and 2). File references in section A are those
the reviews cite, at `b2c1e44` (R0–R2) and `d19d1a0` (R3, R5 and the section
A review).

Naming: `A0`–`A3` and `A1.1`, `A2.3` and so on (no dot after the letter) are
these items. `A.1`–`A.10` (with a dot) stay the range-table rows.

A0. **Order and review rule.**
- (a) The F0 contracts (Follow-on contracts) are approved before any T171
  contract (F2–F5). Each T171 contract cites the A items it builds on.
- (b) A contract may not carry a game rule by adding a `CombatAction`
  variant, a protocol intent tag, a host `Intent` variant or a field on an
  area `World` outside A2's scopes. It adds an operation id (A1) and state in
  a named scope (A2).
- Proof: review. T172 and every contract review check (b). AT20 is (b)'s
  automated partner for the host `Intent` and the v5 intent body.

#### A1. One authoritative operation path

A1.1 **Operation.** Every game-rule command, whoever issues it, is one
`Operation` value:
- a namespaced id, `<namespace>.<name>`: each part 1–32 bytes of ASCII
  lower-case letters, digits and `_`, starting with a letter; one dot; at
  most 64 bytes in all;
- an actor `EntityId` and an optional target `EntityId`, as header fields,
  because `DataValue` has no entity category (`crpg-data/src/types.rs`);
- typed arguments, checked against the id's declared `ActionSignature` by
  `ActionSignatureStore::validate_call`
  (`crpg-data/src/action_signatures.rs:605`): exact categories, no coercion.

The types live in `crpg-sim` (R2 S1). `Operation` replaces the closed trio
`CombatAction` (`crpg-sim/src/combat.rs:1069`), `IntentBody`
(`crpg-net/src/protocol_v4.rs:97`) and the host `Intent`
(`crpg-server/src/host.rs:904`) as the extension point. Test (AT18): an id
with a space, with no dot, with an upper-case letter, or of 65 bytes is
refused before lookup with `BadOperationId`.

A1.2 **One registry.** The host builds one operation registry at start and
never changes it. It holds the engine's built-ins, the game's declared
signatures (A3.1) and the X1 and X3 registrations. Construction fails closed,
as `ActionBindings::new` does (`crpg-script/src/bindings.rs:323–380`), with
one typed error per fault:
- a duplicate id;
- a handler without a signature, or a signature without a handler;
- a game registration in an engine namespace.

Engine namespaces: `combat`, `rest`, `item`, `check`, `var`, `quest`,
`party`, `area`, `create`, `level`. A game creator's ids use the package's
own namespace. Test (AT19): each of the four faults refuses construction
with its own error variant.

A1.3 **One place.** The host validates and applies every operation in one
function: a player intent, an AI decision, a page action (A1.7) and an X3
call alike. The checks run in this order:
1. the id is known;
2. the arguments match the signature;
3. authority: the peer controls the actor, or the caller is the server's own
   page pass or AI;
4. the handler's precondition;
5. the handler runs on a staged clone;
6. the declared-change check (A1.4);
7. commit, with the journal;
8. publication.

A failure at steps 1–7 returns one typed refusal that names the first step
that failed, and the authority hash (A2.5) is unchanged. Publication (step 8)
runs after commit; a publication fault is a host fault under the existing
host fault policy, not a refusal. Offered operations (A1.10) are advisory:
an operation is legal only if A1.3 accepts it when it arrives. Test (AT3):
an unknown id, a wrong argument category, a rest during an encounter and an
actor the peer does not control are each refused with their step's code, and
the hash is unchanged; and three two-fault cases report the earlier step: an
unknown id with an uncontrolled actor reports step 1, a wrong argument
category with an uncontrolled actor reports step 2, and an uncontrolled actor
asking to rest in an encounter reports step 3.

A1.4 **Declared changes.** Each handler declares, by scope (A2.1), the
stores it may change. A staged change outside that set is refused
(`NotAllowedChange`), and nothing commits. For operations this replaces the
blanket `World::script_only_change` guard (`crpg-sim/src/world.rs:1452–1481`).
A page's guard is extended, not kept as it is: see A1.7. Test (AT4): a
handler that writes an undeclared store is refused and commits nothing.

A1.5 **Combat moves first, behaviour-preserving.**
- The three `CombatAction` variants become the built-ins
  `combat.use_ability`, `combat.end_turn` and `combat.stop`. They call
  today's validation and `perform_action_tracked` unchanged and journal
  today's events.
- `CombatAction` stays as the sim's combat value and as `crpg-ai`'s output,
  with an adapter into `Operation`. `crpg-ai` and `crpgc play` do not move
  (R2 F12).
- v1–v4 sessions keep their tags, their refusal codes and their refusal
  precedence; the host maps them onto A1.3 only after their own checks, so a
  doubly-bad v4 intent gets today's code. A1.3's order binds v5 operations
  (F-21).
- Host evidence becomes one `Accepted` value (combat, operation or control).
  This retires the synthetic `Stop` that stands in for pause, mode and move
  (`host.rs:2507–2512`; R2 F7).

Test (AT1): every existing replay and hash golden passes byte-identical with
every combat action entered as an operation, and the existing host and QUIC
refusal suites pass unchanged. A golden that moves is a defect in the
migration, never a re-baseline.

A1.6 **Rest is the second user.** `rest.take`, with a `RestId` argument,
refreshes the actor's `OnRest` pools on its creature record through the
existing `RefreshEvent::Rest` (`crpg-rules/src/resource.rs`). It is refused
during an encounter. It needs no new `CombatAction` variant, no new host
`Intent` variant and no protocol tag beyond v5's one operation intent
(A1.10).

A non-combat operation journals one additive `HistoryEvent::Operation`, with
a lazy wrapper upgrade as v2 and v3 have (`crpg-sim/src/history.rs:1261–1272`).
Its payload is bounded and closed, as ADR-0017 requires of the journal
(core-closed vocabulary, bounded retained storage, hand-written visitors):
the operation id, the actor, the optional target and the arguments in their
canonical encoding, already checked against the signature and bounded by
the call bound (`action_signatures.rs:37–49`). It never carries an open
`DataValue` tree beyond that bound, or handler output; replay re-runs the
handler. Rest kinds, recovery and clock cost stay with F2 and F3 (GD10).
Test (AT2a, sim): a spent `OnRest` pool is full after `rest.take`, and a
`match` on `CombatAction` with no wildcard still has three arms. AT2b runs
the same over a v5 session.

A1.7 **Pages and scripts call operations.** A page action may invoke an
operation (`PageEffect::Operation` in `crpg-script`). It enters A1.3 with
server authority, so a page and a player using the same id run the same
handler and the same checks. Page atomicity (`docs/architecture/crpg-script.md`
"Page atomicity") is kept:
- a page's operations run A1.3 steps 1–6 against the page's staged state
  (the staged area `World` and the staged campaign state, A2.3), in page
  order, each seeing the previous one's staged result;
- the page commits once, steps 7 and 8, at slice end; a refusal at any step
  of any of its operations drops the whole staged slice, as a page fault
  does today;
- the page's commit guard is the union of script state and the declared
  change sets (A1.4) of the operations the page called. A staged change
  outside that union is `NotAllowedChange`.

Lua handlers (X1, T055) and X3 code register operations in the same
registry. `quest.set` and `quest.is` keep working unchanged. Test (AT5): a
page `rest.take` and a player `rest.take` from the same state give the same
authority hash. Test (AT5b): a page whose second operation is refused
applies neither its first nor its second; a page-called operation that
stages a change outside its declared set is `NotAllowedChange` and nothing
commits.

A1.8 **Rules evaluation outside an encounter** (R2 S4; rows A.1, A.3). One
function builds the rules view of an entity (base and derived stats,
modifiers from every source, tags), for a combatant or a creature record.
Combat's own action plan uses it, as a pure refactor. A check outside an
encounter resolves through `crpg-rules`' `resolve` on a stream the caller
names (`check.roll`), never on `combat.roll`. Operations and page checks read
stats only through this view. Test (AT6): the combat goldens are unchanged;
a record's derived `Int` stat evaluates outside any encounter; a
`check.roll` leaves the `combat.roll` stream state unchanged.

A1.9 **What stays closed.** Transport and session controls are not
operations: `Pause`, `Unpause` and `RequestMode` (ADR-0029's P and T items),
`DeclareMove` on its own lane with its rate caps (ADR-0036, T037), and
admission, resume and acknowledgement. They are host and session policy, not
game rules. A new control of this kind is a protocol decision with its own
ADR. Test (AT20): a `match` with no wildcard over the host `Intent` and over
the v5 intent body lists exactly these controls and one operation variant.

A1.10 **One new protocol version, and what it does not cover.** v1–v4 stay
frozen (`crpg-net/src/protocol_v4.rs:3–14`). v5 is added once and carries:
- an `Operation` intent: id, optional target, bounded typed arguments. The
  contract sets the wire bound, below the 65,536-byte call bound;
- an operation result, and refusal codes from a fixed set that names the
  A1.3 step, with the handler's namespaced reason id as data;
- **the offered operations per seat:** the ids and targets this seat may
  submit now (R1 F6). The embedded client reads them from its link like a
  remote client, not from `Host` in process
  (`crpg-godot/src/core/authority/v4.rs:251–316`). This supersedes ADR-0033's
  "no options message now" for v5. Offers are advisory (A1.3);
- **declared facts:** campaign and area variables whose declaration is
  flagged for replication (F0p adds the flag), each behind a per-seat grant
  (A2.7). Entity state reaches the client as today's stat and tag facts;
- **the presentation tables** of A3.1 (names, sides, abilities per entity;
  R1 F7; R2 S6), each a typed, bounded struct, not a map;
- **an odds preview** (ADR-0029 U9; R3 F12): a read-only request naming an
  operation and its target, and an answer with the sim's preview
  (`crpg-sim/src/preview/mod.rs:305`), sent only when the ruleset enables
  preview. A preview is never journaled and changes no state.

**Disclosure** (F-07 b). The presentation tables, the offered targets and the
preview answer are limited to entities in the seat's disclosure set (T027b,
T140c). A creature the seat cannot see appears in none of them. So v5's
contract and its host half are H-filter as well as S-set.

**What still needs a version.** A new verb never needs a new tag or version:
it is an operation id and a signature. A new *family of replicated state*
does, when it fits neither declared variables nor stat and tag facts. One is
expected: item instances, inventory and equipment (GD9; F2, F3), which add
one version (v6) with F5. The ADR does not promise more than that; a later
contract that needs another state family says so and is H-filter.

Test (AT2b): A1.6's test runs on a v5 session. Test (AT8): a remote v5
client and the embedded client receive equal offered operations for the
same seat and state. Test (AT27): a hidden creature's name, side and target
offer do not appear in the seat's bytes, and an operation offered one tick
ago and illegal now is refused, not applied. Test (AT28): an operation
registered only in the test's registry and a test-declared replicated
campaign variable reach a seat over v5 with no change in `crpg-net`.
Test (AT32): a v5 preview answer equals the sim preview for the same state
and journals nothing.

#### A2. State scopes

A2.1 **Four scopes.** Every piece of authoritative state belongs to exactly
one scope:

| Scope | Owns | Saved | Hashed | Lifetime |
|---|---|---|---|---|
| Campaign | quest progress; campaign variables; faction standing; the party roster (GD4); the campaign clock (GD10) | yes | yes | the whole game, across every area |
| Area | one area's entities, transforms, creature records, movers, continuations, open dialogues; area variables | yes | yes | from the area's first load; kept while unloaded (A2.4) |
| Encounter | `CombatState` and combatants | yes, with its area | yes | encounter start to end |
| Session | page binding, kept page runs, approaches, turn timer, grants and seats, AI pacing (`host.rs:1021–1045`) | no | no | one host lifetime |

Session state never decides a rule outcome that must survive a restore; such
state belongs to another scope. Seats (which seat controls which roster
member) are session scope. The roster itself is campaign scope, and it is
keyed by each member's placement id (the authored identity of the record),
never by `EntityId`, because travel mints a new `EntityId` (A2.4).

A2.2 **Variables by declared scope.** In `VariableScope`
(`crpg-data/src/types.rs:233–242`), `Campaign` is campaign scope and `Area`
is area scope. `World` and `Graph` declarations stay valid content: they are
accepted today (`crpg-data/src/validation.rs:2224`; tests
`crpg-data/tests/validation.rs:680`, `introspection.rs:508,525`,
`round_trip.rs:87–89`), and refusing them would break released content
(spec risk 13; D32c). They have no run-time store and this ADR gives them no
meaning beyond their declarations' own documentation. So:
- a *declaration* with scope `World` or `Graph` is a `not_executed` warning
  (F0q);
- a *use* of such a variable (a `var.set` or `var.is` call, a page
  reference or an operation argument naming it) is an error at
  `crpgc validate` and at `compile` (A3.8);
- a contract that gives `World` or `Graph` a store amends this item.

The declared type is checked where the `VarDecl` table is (A3.1, and at run
time by `var.set`'s handler, F4), not by the sim's store, which never
resolves authored ids (`crpg-sim/src/continuation.rs:11–12`). Test (AT12b):
`crpgc validate` refuses a page that sets a `Graph` or `World` variable, at
its position, and accepts the bare declaration with a warning. Test (AT21):
a `var.set` that writes an `Int` to a `Bool` variable is refused at step 4
and commits nothing.

A2.3 **The owner is the spec's `Campaign` object.** Campaign scope lives in
one `Campaign` value in `crpg-sim`. Spec §2.4 names it ("cross-area effects
go through a message queue on the `Campaign` object"), and `World`'s own
documentation says it does not exist yet (SP10 amends §2.4).
- It holds the campaign-scope state and the host's area `HistoryWorld`s,
  each with its own journal. The host holds one `Campaign` where it now
  holds one `HistoryWorld` (`host.rs:1000`).
- Campaign state is never a field of an area `World`.
- **Journal.** A campaign-scope change made by an operation is journaled by
  that operation's `HistoryEvent::Operation` (A1.6), in the journal of the
  actor's area, in the same commit as the area changes. A change a page
  makes (today a quest move) is journaled as today: replay re-derives page
  results from the area's events, and today's quest moves commit no event
  (`history.rs:722–740`). There is no campaign journal and no cross-area
  sequence (`area.rs`, `transfer_history_entity`'s documentation).
- **Capture.** Capture records keep their per-journal `history_start` and
  `history_end` (`capture.rs:146–150`). While the host holds one loaded
  area (F0f), the capture stream is today's. F11, which loads a second area,
  names how a travel changes the capture stream before it may land.
- **Atomicity.** A refused or failed commit changes neither the area nor the
  campaign. Test (AT26): an operation that stages a change to an area store
  and to a campaign variable, and then fails the declared-change check,
  leaves both byte-identical.
- The first step may hold exactly one loaded area. Several loaded at once
  come with F11.

A2.4 **Survives unload, reload and travel.** Travel is an operation,
`area.travel`, over `transfer_history_entity` (`crpg-sim/src/area.rs:219`).
Campaign state does not move on travel, because no area holds it. An
unloaded area's state is kept in the `Campaign` and in the save, and a
reload restores it (an opened chest stays open). The transfer preflight
still refuses a holder of a continuation or an open dialogue.

`transfer_entity` allocates a new destination `EntityId` (`area.rs:196–205`;
ADR-0020). So `area.travel` returns the new id in its result; the roster
does not change, because it is keyed by placement id (A2.1); and the host
re-keys the traveller's control, disclosure and fact grants and its offered
operations in the same commit as the transfer.

Tests: AT9a (sim): a two-area campaign sets a campaign variable (and, from
F0c-2d, a quest state) in area A, travels to B, unloads A, checkpoints and
loads; both read back in B, and A's state is back when A reloads; the
authority hash differs from a run without the set and is equal across two
runs. AT9b (host, one loaded area): save and load with the campaign section
keep the variable and quest. AT9c (host travel, F11): a controlled entity
travels and the same seat still controls it, under its new `EntityId`.

A2.5 **Absence-compatible, saved and hashed.**
- The save gains a campaign section, absent when campaign state is empty.
- `Host::authority_hash` covers the campaign state and every area. When
  campaign state is empty and one area is held, it is byte-identical to
  today's `history_hash` of that area (`host.rs:1158`).
- So no golden, save or hash moves for a campaign that uses no
  campaign-scope state.
- **The quest move** (F-01). Quest progress moves out of `World.quests` into
  campaign scope. It is not a one-crate change. Its readers today:
  `crpg-script` (`pages.rs:185`, `interpreter.rs:1143`, `:1171`; the page
  slice stages a clone of the area `World`), `crpg-server`
  (`Host::quest_state`, `host.rs:1192–1193`; `host/pages.rs`;
  `HistoryWorld::run_script`, `history.rs:748–790`; `script_only_change`,
  `world.rs:1452–1481`), `crpg-godot` tests (`core/tests/pages.rs:194–197`,
  `:257`; `authority/v4/tests/pages.rs:33`), and the sim tests that pin
  `World`'s JSON key set including `quests` (`crpg-sim/tests/continuation.rs:123`,
  `:132`; `continuation_contract.rs`). The move therefore runs as one task
  per crate, in this order, with the workspace building after each:
  1. F0c-2a (`crpg-sim`): `Campaign` gains the campaign-level quest API and
     one staged-state type (staged area `World` plus staged campaign state)
     that a page slice uses. Storage does not move yet: the API reads and
     writes the held area's store, so nothing changes in behaviour or bytes.
     No `#[deprecated]` attribute is used (it would fail `-D warnings` in
     the readers); the old accessors are documented as transitional.
  2. F0c-2b (`crpg-script`): the interpreter and `PageContext` read and
     stage through the staged-state type.
  3. F0f (`crpg-server`): the host holds the `Campaign` and reads quests
     through its API.
  4. F0c-2c (`crpg-godot`): the tests read through the host's API.
  5. F0c-2d (`crpg-sim`): the storage moves into campaign state; the
     transitional accessors on `World` go; `WorldRepr` reads a legacy
     `quests` key and `Campaign::restore` relocates it into campaign state,
     so an old save loads with its quests; the shape pins in
     `continuation*.rs` are rewritten to the new key set.
- Rewriting those shape pins is a consequence of the move that F0c-2d's
  contract names and authorises; it is not weakening a test.
- **Goldens.** No stored golden or fixture contains `"quests"` today (the
  review's search of `campaigns/` and `crates/*/tests`). F0c-2d's contract
  lists every golden and every shape pin that moves; the golden list may be
  empty. Any golden that does move is reviewed (H-golden). This is the only
  golden move A2 allows.

Test (AT10): a campaign with no quest, variable, standing, roster or clock
keeps every golden, save and authority hash byte-identical.

A2.6 **No silent scope.** A new authoritative field cannot compile until it
has a scope. Tests destructure `World` and the campaign state with no
wildcard in `script_only_change`, in the transfer preflight and in the scope
table, so an unclassified field fails the build (R2 F8). Test: AT11.

A2.7 **No separate custom-state store for tier 1** (R2 S3).
- Custom state is typed variables: a `VarDecl` in campaign or area scope,
  named `<package>.<name>`, with `List` and `Map` values inside the existing
  depth and size bounds (`action_signatures.rs:37–49`). A declaration may be
  flagged for replication (A1.10).
- Entity state stays stats, tags and item-instance stats (GD9).
- This narrows R0's finding 2.1, which proposed a namespaced custom-state
  store for X3 systems. It does not dispute the risk.
- Reopened, by an amendment here, when a tier-1 contract names per-entity
  state that stats, tags, item-instance stats and variables cannot hold (a
  per-creature spellbook or journal is the expected case). The answer then is
  a typed, declared, saved and hashed store, never an untyped map.

#### A3. One game bootstrap

A3.1 **One game definition.** A new crate, working name `crpg-game`
(placement confirmed at acceptance, open question 11), compiles an in-memory
document set and the extensions' declared signatures (X5) into one immutable
`GameDefinition`. It holds:
- the identity: campaign id, version, and the **authoritative-content
  digest** (below);
- the validated campaign and the variable declarations (A2.2);
- the **compiled page set**: the validated input from which
  `crpg-script/src/campaign.rs` `campaign_interpreter` builds an interpreter
  (A3.4 says how a host gets one);
- the **entry**: `Campaign.entry` (world, area, spawn placement), which
  `start` reads (A3.4; R3 F2);
- the encounter specs and creature records built from placements (today
  `SpecParts` in `crpg-godot` and `CombatAdapter` in `crpg-cli`; ADR-0033's
  unnumbered hoist), **with placement overrides applied** (R3 F1): a
  creature placement's `/stats/<k>` and `/faction` overrides change that
  placement's stats and faction wherever the definition turns the placement
  into a combatant or a record. `/inventory`, `/model` and item and prop
  overrides have no run-time reader yet; they stay valid content and are
  `not_executed` warnings (F0q) until F2/F3 and the client's model loading
  read them;
- the faction relation table and the hostility predicate derived from it
  (A3.6);
- the **seat plan** (A3.5), from the campaign's `players` field (F0p);
- area bounds per area (the host bakes nav from them at `attach`; the
  definition holds no navmesh);
- the operation signature table (A1.2) and the presentation tables a client
  is sent (names, sides, abilities; A1.10).

**The digest** (F-14). It covers the authoritative content: every document
kind except `crpg.locale/1`, `crpg.assets-lock/1`, `crpg.ui/1` and
`crpg.campaign-lock/1`, which no server reads. It is computed over a
canonical framing (sorted source path, length, bytes) with
`crpg_data::asset_digest` (`crpg-data/src/package.rs:242`), giving a
`crpg_data::Digest`; `crpg-game` needs no `blake3` edge of its own. A
presentation field inside an authoritative document (a creature's `model`)
still moves the digest; the split is by document kind, not by field.

`compile` is pure and deterministic: equal input gives an equal definition
and digest. It does no I/O. Test (AT13): two compiles of one document set
are equal; a one-byte change in an authoritative document changes the
digest; a change to a locale file does not. Test (AT29): a placed creature
with a `/stats/health` override fights with the override, and one with a
`/faction` override is on that faction's side; a `/model` override compiles
with a `not_executed` warning.

A3.2 **Where it lives: below `crpg-server`.**
- `crpg-game`'s `ALLOWED` row is exactly `{crpg-core, crpg-data,
  crpg-rules, crpg-sim, crpg-script}` (F-27). Not `crpg-nav`: the
  definition carries area bounds, and the host, which already depends on
  `crpg-nav`, bakes at `attach`. Putting a baked navmesh in the definition
  later amends this row. It depends on no other workspace crate: not
  `crpg-ai`, `crpg-net`, `crpg-net-quic`, `crpg-persist`, `crpg-server`,
  `crpg-edit`, `crpg-godot` or `crpg-testkit`.
- `crpg-server`, `crpg-cli` and `crpg-godot` depend on it. Their rows
  already allow it; the manifest edges need H-dep (Compatibility).
- **Tests** (F-28). `crpg-testkit` depends on `crpg-server`, which will
  depend on `crpg-game`, so `crpg-game` may not dev-depend on testkit.
  `crpg-game`'s own tests use its own fixtures; its cross-layer tests live in
  `crpg-testkit`, as the sim's do.
- **I/O-free.** It joins `IO_FREE_CRATES` in `tools/lint/deps.py:81`. That
  check reads direct edges only, so F0j-1 also adds `crpg-script` (which has
  no I/O dependency today) to the set, making the property hold across
  `crpg-game`'s whole row. The directory walker is `crpg-persist`'s (A3.3).
- **Determinism rules.** It carries `crpg-sim`'s rules (no `HashMap` or
  `HashSet`, no `f64`, `f32` for spatial values only), because what it
  builds feeds the authoritative simulation. Adding it to the two lists is
  not enough (F-06): `tools/lint/determinism.py:275` hard-codes
  `elif crate_name == "crpg-sim"` for the `no-f64` rule, so a crate added to
  `CRATES` alone silently gets no `no-f64`. F0j-1 changes the lint code to a
  named tuple, `NO_F64_CRATES = ("crpg-sim", "crpg-game")`, tested by
  membership, and adds a self-test to `tools/lint/test_determinism.py`
  proving that an `f64` in `crpg-game` fails. The same rule holds for any
  later crate: a crate joins a lint scope by joining a named list, and every
  list a branch reads by name is converted the same way when touched.
- **Root rules.** F0j-1 edits the root `AGENTS.md` lines that name crates:
  the `HashMap`/`HashSet` ban line and the `f64` sentence of the float ban
  line ("`f64` is banned in `crpg-sim` as well") gain `crpg-game`, with an
  agent-log entry.
- F0j-1 also writes `docs/architecture/crpg-game.md` and
  `crates/crpg-game/AGENTS.md` (spec §15.6).

**Why below the server.** R1 recommended P1, a `game` module in
`crpg-server` with a new `crpg-server -> crpg-data` edge. It offered P2, a
crate above the server that builds `Host`s, which forces the dedicated
binary out into a new bin crate. Both put content compilation in or over
the host crate. Then `crpgc validate` must link the server and its QUIC
stack to run the same compile; the server parses campaign documents,
reversing T168's "`crpg-server` keeps no `crpg-data` edge"
(`tasks/T168.md:1042–1043`); and the compile can only be tested through a
host. A crate below the server gives one compile that the CLI, both hosts
and tests call with no host and no transport. The server receives a finished
definition and keeps no campaign parser, and the dedicated binary stays in
`crpg-server`. The cost is that `Host` construction stays in `crpg-server`
(A3.4). So the definition states seats in authored ids, and the server turns
them into its own grant types.

A3.3 **One walker, payload-neutral** (F-04). One campaign-directory walker in
`crpg-persist` reads a directory into the document set, and keeps that
crate's first invariant ("payload-neutral ... no workspace path dependency",
`crates/crpg-persist/AGENTS.md`): it adds **no** `crpg-persist -> crpg-data`
edge.
- Shape: the walker is generic over a classifier the caller passes,
  `FnMut(&str) -> Result<Option<K>, E>` from a logical relative path to a
  key (or "not a document"), and returns `BTreeMap<K, Vec<u8>>` or
  `WalkError<E>`, its own error type: `Io { op, logical }` for file-system
  refusals, `Classify(E)` for the classifier's.
- It keeps today's walk: sorted depth-first pre-order by encoded bytes; the
  first failure in that order wins, file-system and classifier faults
  alike; a link at an unclassified path is ignored
  (`crpg-godot/src/core/authority.rs:272`, `crpg-cli/src/main.rs:1135`).
- Callers pass `crpg-game`'s re-export of `crpg_data::campaign_document_path`
  as the classifier, so `crpg-server` gets no `crpg-data` edge either. Each
  embedding maps `WalkError` to its own codes (the bridge's `CampaignIo` and
  `CampaignInvalid`).
- The fake file system and the shared-refusal test
  (`crpg-godot/src/core/authority/tests.rs:389`) move to `crpg-persist` with a
  test classifier; `crpg-testkit` runs the same cases with the real
  classifier. Both private walkers are deleted (F0m-1, F0n).
- F0k is the contract that approves the new public items, as the crate's
  `AGENTS.md` requires, and extends `docs/architecture/crpg-persist.md`.

Test (AT22): every case of the moved refusal test passes in `crpg-persist`
and in `crpg-testkit`; no walker remains in `crpg-godot` or `crpg-cli`.

A3.4 **Start and attach.** `crpg-server` builds a host from a definition in
two ways and no other:
- `start`: a fresh host at the definition's entry (R3 F2). The host loads
  `entry.area`, places the seat plan's members (A3.5) and uses
  `entry.spawn`'s transform as the spawn point. Encounters start by their
  `engage` triggers or a page. To keep today's opening, an encounter in the
  entry area whose `engage` is absent starts at `start`; if there are
  several, the first in document order starts, and validation warns
  (`several_start_encounters`, F0q). "The first encounter in the campaign"
  (`crpg-godot/src/core/authority.rs:691`) is retired. F0l's contract lists
  any shipped campaign whose opening changes and any golden that moves
  (H-golden);
- `attach`: on a fresh or a restored host, binds the page interpreter, the
  area bounds and nav, the settings preset (A3.7) and the operation
  registry (A1.2).

`attach` is required after every restore: `Host::restore` leaves pages
unbound (`host.rs:1100–1125`), and T168 assigned the rebind to the embedding
(`tasks/T168.md:243–247`). A host whose definition has pages refuses
operations until it is attached; it never drops pages silently.

**The interpreter** (F-13). `crpg_script::Interpreter` is not `Clone`
(`interpreter.rs:285`) and `Host::bind_event_pages` takes it by value
(`host.rs:1165–1169`). So the definition does not lend one interpreter:
`attach` asks the definition for a fresh one, built by one `crpg-game`
function from the compiled page set and the host's X3 extras. The build is
deterministic and parses or validates no document; every fault it could
raise was raised by `compile`. `bind_event_pages` keeps its signature. "No
host compiles pages" means no host parses or validates content.

**The digest in the save** (F-14). The save identity header is a fixed
layout (`crpg-server/src/save.rs:50–60`, `HOST_SAVE_FIXED_BYTES = 22`), so
the digest is a header change: a new header form that carries the digest,
with today's form still read. `attach` refuses a definition whose digest
differs from the save's (R1 F2). A save with no digest (written before F0l)
is accepted, reported once, and stamped with the attaching definition's
digest on its next write.

Tests: AT15 (save, restore, attach and continue gives the same authority
hash as an uninterrupted run; the same restore without `attach` refuses its
first operation; `attach` with an edited authoritative document is refused,
with an edited locale file accepted; a save with no digest attaches and is
stamped). AT30: two campaigns differing only in `entry` start in different
areas.

A3.5 **Seats from content** (F-02). The seat plan has a data source:
- **Data.** F0p adds an optional `players` list to the campaign document,
  additive at `crpg.campaign/1` (D32c): each entry is a player slot with a
  slug id and the placement ids it controls. `validate` checks that each id
  names a creature placement and that no placement is in two slots.
- **Default when absent** (every campaign today): one slot controlling the
  start encounter's participants on the side of its first participant in
  document order, which is the embedded host's default today
  (`crpg-godot/src/core/mod.rs:995–1030`) without its display-text side
  choice. Validation warns `implicit_seat_plan`.
- **Grants.** After `start`, the server derives the control, disclosure and
  fact grants from the seat plan. No host reads hand-typed runtime
  `EntityId` files (`crpg-server/src/main.rs:181–195`; R1 F3). The
  dedicated binary takes a campaign directory, and either starts fresh or
  loads a save and attaches.
- **One precedence rule with the roster** (A2.1, GD4). The seat plan is the
  authored *initial* party: at `start` the campaign roster is initialised
  from it, keyed by placement id. From then on the roster is the only truth
  for who is in the party; seats map slots to roster members, and the seat
  plan is not read again. Until F10 adds the roster, the seat plan is read
  at `start` and at `attach` and is the party.

Test (AT23): two seat plans over one campaign give two different grant
sets; a campaign with no `players` gets today's grants; no host reads a
runtime id file.

A3.6 **Hostility from faction relations** (F-12). Sides and hostility come
from the authored `Faction.relations` (`crpg-data/src/document.rs:382–395`)
in the definition, and from campaign-scope standing (A2.1) once a contract
makes standing change. They never come from display text
(`crpg-godot/src/core/authority.rs:442–447`) or an operator file
(`main.rs:307–325`). The rule:
- a combatant's side is its faction, or itself alone when it has none
  (`Side`, `crpg-sim/src/combat.rs:244–249`, unchanged);
- faction A regards faction B as hostile when A has no relation to B
  (**absent means hostile**, which is today's behaviour) or A's relation to B
  has `disposition < 0`. The threshold is an engine constant, 0; a ruleset
  field for it would be an additive amendment;
- two combatants are opposed when either regards the other's side as
  hostile; the same side is never opposed. The relation is therefore
  symmetric even when the authored dispositions are not;
- `crpg-sim`'s `opposed` (`combat.rs:339–347`, today `side_a != side_b`) and
  `crpg-ai`'s `Sides::hostile` (`crpg-ai/src/sides.rs:79`) read one pairwise
  predicate, carried in by the encounter spec from the definition (F0r).
  The AI no longer needs a partition.

Test (AT14): a campaign with no relations behaves byte-identically to today
(every golden); setting one relation to `disposition >= 0` in both
directions stops two factions opposing in the sim and in the AI; two
factions with the same display name are two sides.

A3.7 **One AI driver and one settings rule.**
- One server-side AI driver (the decision call, the pacer and the gate;
  today `ServerAiHook` and `AiPacer` in
  `crpg-godot/src/core/authority/v4.rs:119–239`) lives in `crpg-server`.
  Both hostings install it with the same pacing rule.
- The bridge's own NPC rule leaves `crpg-godot` (R1 F4).
- The settings preset (`single_player` or `multiplayer`, `host.rs:513`,
  `:524`) follows the host kind and the definition. `attach` re-applies it,
  so a restore keeps it (R1 F5).
- `crpgc play` stays a sim demo, and its docs say so (R1 F9).

Test (AT24): an embedded single-player host saved, restored and attached
still has the `single_player` preset; the embedded and the dedicated
hosting pace one real-time AI turn identically under one manual clock.

A3.8 **Validation is the same compile** (F-03; R3 F3, F4). The command is
`crpgc validate` (`crpg-cli/src/main.rs:265`); there is no `crpgc check`,
and none is added.
- **The executable set is data.** `crpg-data` declares, beside
  `page_actions` (`crpg-data/src/ir.rs:279`), which triggers and node kinds
  execute (today `Death`, `QuestStateChange`; `Action`, `Check`, `Wait`) and
  the declared action and check ids. A `crpg-script` test pins the set
  against what the interpreter accepts, so it cannot drift. When F0i lets
  pages call operations, F0i extends the set and the pin.
- **`crpg_data::validate` reads it.** It reports `unsupported_trigger`,
  `unsupported_node`, `unknown_action`, `missing_subject` (a death page with
  no subject) and `mixed_area_encounter` (participants in two areas, which
  the sim refuses at start, `combat.rs:1179`) as positioned errors. These
  are campaigns the host already refuses at open, so no runnable content is
  invalidated.
- **What runs but is ignored is a warning.** One table in `crpg-data`, of
  `(pointer pattern, status, owner row)`, drives a `not_executed` warning
  class for surfaces that are valid and that no run time reads: placement
  overrides other than `/stats/<k>` and `/faction`, dialogue (until F8),
  `World` and `Graph` variable declarations, non-`Int` stat kinds,
  `OnRest` pools (until F0b), `Effect.grants` and tags as rule input,
  `Creature.inventory`, `Item.stats`, placed items and props,
  `Area.neighbours`, `ambience`, `Placement.rotation` and `scale`, asset
  keys, standalone `crpg.graph/1`, `QuestState.on_enter` and `terminal`,
  more than one locale, and `Ruleset.preview` (until F0h). Warnings never
  fail the exit code, so existing campaigns keep passing. When the task
  that wires a surface merges, the manager schedules the one-line
  `crpg-data` change that deletes its row; the wiring task, in another
  crate, never makes it.
- **`compile` adds what needs the whole definition.** `crpgc validate` runs
  A3.1's compile (F0n) with the declared signatures the host uses (built-ins
  and, from F13, `crpg.actions/1`). It refuses an unknown operation id, a
  use of a `World` or `Graph` variable (A2.2), a seat plan that names a
  non-creature placement, and an override `compile` cannot apply.
- The host adds only handler binding, which fails closed (A1.2).
- **The editor** reads the data-side diagnostics directly: they are in
  `crpg_data::validate`, which `crpg-edit` already links. The
  compile-side ones reach it through `crpgc validate` (ADR-0038 W), because
  `crpg-edit` cannot link `crpg-game` (its row is core, data and rules).

Tests: AT12a (`crpg_data::validate` refuses each of the five data-side
cases at its position, warns `not_executed` for a placement `/model`
override and a `Graph` declaration, and the `crpg-script` pin test passes);
AT12b (`crpgc validate` refuses an unknown operation id and a page that sets
a `Graph` variable at their positions); AT12c (host start refuses the
AT12a and AT12b campaigns with the same codes).

A3.9 **Host parity** (`game_parity`, R1 §4.3).
- Fixture: one campaign with a death page, a quest and two factions,
  compiled to one definition.
- Host E runs on `LocalHost`, host D on `QuicHosting` over loopback. Each is
  built through `start`, with the same injected manual clock, the same
  seat plan and the same scripted command sequence.
- Both end with the same `Host::authority_hash`, quest state and kept page
  runs.
- Controls that must fail: D restored without `attach`; D with a different
  AI pacer in real time; a changed faction relation.
- A `crpg-godot` test opens the embedding with the manual clock and compares
  its hash with a stored value for the same fixture and seed. That value is
  a per-target golden (ADR-0012: each target generates its own and they are
  never compared across targets), reviewed as H-golden. The `crpg-godot`
  half runs on the targets where that crate builds its tests (F-24).

### RT. The range table

RT1. **Columns.**
- K: `crpg-rules`.
- D: the `crpg-data` schemas.
- Sim: `crpg-sim`, and the authoritative host and AI (`crpg-server`,
  `crpg-ai`).
- Scr: `crpg-script` (event pages, dialogue, Lua).
- Cli: the protocol facts and the Godot client.
- Ed: `crpg-edit`, `crpgc` and the Godot editor, under ADR-0038.
- X: the extension route.

RT2. **Cells.**
- **S**: this layer already does what the design needs (evidence given).
- **G**: a gap the engine closes (a follow-on owns it).
- **H**: a game-creator hook; layer-2 code carries this layer's part (X1–X5).
- **—**: the layer has no part in the design.
- **=**: the row duplicates the row it names and is not counted.

In Ed, S means that the data exists and ADR-0038's generic operation layer
reaches it (T058 merged; T103, including T103f's `on`, and T059, including
T059d's `crpgc apply`, approved). That is the operation half of L1's fourth
bullet only; the `crpgc` forms half is unmet in every row until T059d and
T103f merge (R3 C8). When D is G, Ed is G. In Sim, S is scored for the
embedded host: until F0l lands, every Sim S that needs campaign data is
conditional on A3, because the dedicated host loads none (R3 F19; R1 F1);
AT16 is what makes those cells hold on both hostings. In X, H means
that an X point carries the design, built or not; build order is in the
follow-ons. A G in X would mean that no route point can carry the design,
and there are none.

RT3. **Tier marks.** `1`, `1†`, `1A`, `1?`, `2` and `3`, as in G3–G5.
Tier-2 rows note whether a tier-1 choice blocks them, and which guard keeps
the seam open. Tier-3 rows fill only the layers the route uses.

RT4. **Short evidence keys** used in the table:
- [surf] T136b surface (`crpg-data.md` "Kernel-range surface").
- [t137] T137 execution (`crpg-sim.md:170–272`).
- [eff] round-only effects (`combat.rs:360–361`).
- [rest] `OnRest` never delivered.
- [rec] T139 records.
- [inv] unread inventory list (`document.rs:141`).
- [var] variables with no run time.
- [dlg] opaque dialogue conditions.
- [pages] two built-in page ids.
- [hooks] no hook dispatch.
- [time] ADR-0029 §2–§3 and its amendments.
- [move] ADR-0036.
- [ui] `crpg.ui/1` with no consumer.
- [hud] the T051 demo HUD.
- [cli] four fixed client scenes.
- [mp] host sessions, invitations and control lists (`crpg-server.md`).
- [plan Txxx] a `docs/IMPLEMENTATION_PLAN.md` row.

#### FP 1. Character creation

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 1.1 | Rolled stats | 2 | S | G | G | — | G | G | — | Akalabeth (S2), Wizardry. Dice exist; no creation family ([ui] U8). Not blocked: GD1 |
| 1.2 | Point-buy budget | 1 | S | G | G | — | G | G | — | Fallout (S17), BG3. The budget is an expression over allocated stats; server-validated (L4) |
| 1.3 | Race, class, background packages | 1 | S | G | G | — | G | G | — | Pillars (S10), NWN (S15). Packages grant stats, tags, abilities, effects through existing primitives |
| 1.4 | Origin / pre-made characters | 1 | — | G | G | — | G | G | — | DOS2 (S23), Dragon Age†. Pre-mades are authored creatures; offering them is creation data |
| 1.5 | Lifepath questionnaire | 2 | S | G | G | — | G | G | — | Ultima IV (S27; R3 game), Mount & Blade (edge). Choice steps with grants. Not blocked: GD1 |
| 1.6 | Classless start | 1† | S | G | G | — | G | G | — | Underrail† (S31). Class is an option set, never an engine concept; no class options must validate |
| 1.7 | Aptitude as a second build axis | 1† | S | S | G | — | G | S | — | Arcanum† (S29). A derived `Int` stat [surf]; evaluated only inside fights [t137] (A.1) |
| 1.8 | Party member created for a fee | 1 | — | G | G | G | G | G | — | Pillars (S10). Creation callable mid-game by an action; the fee is a page action on an item or variable |
| 1.9 | Face and body from parts | 3 | — | — | — | — | H | — | H | Kingdom Come (S13). X4 composes parts from chosen ids; spec §22 #4 |

#### FP 2. Progression

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 2.1 | XP and levels | 1 | S | G | G | G | G | G | — | Fallout (S17), BG3 (S24). Spec §3.4's `(level, grants[])` table is absent; `level_up` reserved ([ui] U8); no award action [pages] |
| 2.2 | Quest-only XP | 1 | — | G | G | G | — | G | — | Pillars (S10). XP sources are authored awards; kill XP is a ruleset option, not built in |
| 2.3 | Skill-by-use | 2 | S | G | G | H | — | G | H | Morrowind (S22). `HookMutation::SetBaseStat` exists; needs AfterRoll dispatch [hooks]. Not blocked: GD3, F14 |
| 2.4 | No XP and no levels | 2 | — | S | S | — | S | S | — | Dungeon Master (S28). Today's behaviour. Not blocked: GD3 keeps progression optional |
| 2.5 | Perks and passive-skill trees | 1 | S | G | G | — | G | G | — | Fallout (S17), DOS2. Needs permanent effects [eff] and choices with prerequisites |
| 2.6 | Multiclassing | 1 | S | G | G | — | G | G | — | BG3 (S24), Kingmaker (S11). Progression per option set, several at once |
| 2.7 | Trainers and faction gates | 2 | — | G | G | G | G | G | — | Morrowind (S22). An action grants; the gate is a check. Not blocked |
| 2.8 | Separate discovery XP | 1† | — | G | G | G | — | G | — | Underrail† (table only). A second XP stat awarded by action, as 2.2 |

#### FP 3. Party

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 3.1 | Solo | 2 | — | S | S | — | S | S | — | Morrowind, Kingdom Come. A party of one. Not blocked: nothing assumes more |
| 3.2 | Created fixed party (3 to 6) | 1 | — | G | G | — | G | G | — | ToEE, BG1–2, Pillars, both Pathfinders (table sizes). Several creations plus a roster with a size limit; party is host control lists today [mp] (A.7) |
| 3.3 | Recruited companions | 1 | — | G | G | G | G | G | — | BG (S20), Pillars (S10). Recruit and dismiss operations; the roster in campaign scope, keyed by placement id (A2.1, A3.5, F10) |
| 3.4 | AI-only companions | 1 | — | G | G | — | S | G | — | Fallout (S17). The host AI drives AI-controlled combatants (ADR-0029 T15); out of fights it is party AI ([plan T083]) and AI profiles ([plan T081]) |
| 3.5 | Mercenary squad | 2 | — | G | G | — | G | G | — | Battle Brothers (S9), JA2. Not blocked: GD4 |
| 3.6 | Army command | 3 | — | — | H | — | H | — | H | Mount & Blade (S16). X1/X3 plus X4 |
| 3.7 | Split control in co-op | 1 | — | — | S | — | S | — | — | DOS2 (R19a, V12 confirmed). Per-session control lists [mp]; client `controlled()` (T050a) |
| 3.8 | Companions leave over faction standing | 1? | — | S | G | G | — | S | — | New Vegas (S12), held. Variables and pages |
| 3.9 | Party slots bought with gold | 1 | — | G | G | G | — | G | — | Pillars (S10). The active-party limit is campaign-scope state (A2.1) an operation can raise |
| 3.10 | Legacy heroes between campaigns | 2 | — | — | — | — | — | — | H | Wildermyth (table only). Export and import of a character by hook. Not blocked |

#### FP 4. Time and combat mode

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 4.1 | Turn-based with action points | 1 | S | S | S | — | G | S | — | Fallout (S17), DOS2 (S23). [time], T135 pools, T148 movement cost; `Adventure.tscn`. Cli: the GDScript surface shows the movement pool only (`client_v4.rs:515–540`), as 6.3 (R3 C4) |
| 4.2 | Real-time with pause | 1 | S | S | S | — | S | S | — | BG (S20), Pillars (S10). ADR-0029 T1–T16, P1–P9, Amendment 2; `AdventureRt.tscn` (T165b) |
| 4.3 | Pure real-time, aim-driven | 3 | — | S | S | — | H | — | H | Kingdom Come, Mount & Blade. The RT mode exists; aim-driven hits need X3 host and X4 client (Q4 edge) |
| 4.4 | Mode switching, both modes in one game | 1 | — | S | S | — | S | S | — | Kingmaker (S11), Deadfire† (table). ADR-0029 T9–T10, S3; `Adventure.gd:100` `request_mode` |
| 4.5 | Individual initiative | 1 | S | S | S | — | G | S | — | BG3; Battle Brothers (S7). Rolled initiative (T137b); timeline facts are on the wire (T140) but the GDScript surface has no timeline accessor (`shell.rs:132–409`; R3 C4, O12; F0o) |
| 4.6 | Paused precision aiming (VATS) | 1? | S | G | G | — | G | G | — | New Vegas (S12), held. Hit locations (6.8) plus a targeting screen |
| 4.7 | Auto-pause rules | 1 | — | — | S | — | G | — | — | Pillars (S10). Host triggers (ADR-0029 P6, T141b); no client options screen |
| 4.8 | Queued orders in real time | 1† | — | G | G | — | G | G | — | KOTOR† (table only). A standing order is one order (ADR-0029 T8); a queue is a gap |
| 4.9 | Combat-less dialogue play | 2 | — | S | S | G | G | G | — | Disco Elysium (S6). Dialogue only (12.1). Not blocked |

#### FP 5. Space

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 5.1 | Square grid | 1 | — | G | G | — | G | G | — | ToEE, Shadowrun† (uncited). ADR-0036 S1–S5 keeps the seam; the grid task is deferred (S5) |
| 5.2 | Hex grid | 1 | — | G | G | — | G | G | — | Fallout (S17). As 5.1; hex orientation is S5's |
| 5.3 | Free movement | 1 | — | S | S | — | S | G | — | BG3, Pillars (S10). [move]; T036, T037, T050a; nav bake in the editor is [plan T064] |
| 5.4 | First-person step grid | 2 | — | G | G | — | G | G | — | Wizardry (S19), Grimrock. Grid seam plus a client camera. Not blocked: S1–S4, GD11 |
| 5.5 | Abstract zones | 2 | — | S | G | — | G | S | — | Disco, Sorcery! Areas with bounds and neighbours (`document.rs:87–110`); `neighbours` is read by nobody and `bounds` only by the embedded bridge (R3 C3; A3.1 moves bounds into the definition). Not blocked |
| 5.6 | World map with travel | 1 | — | G | G | G | G | G | — | Fallout (S17). Areas link only as `neighbours` (`document.rs:104`); no map, travel time or travel event |
| 5.7 | Elevation layers | 2 | — | G | G | — | — | G | — | Battle Brothers (S7). Positions and nav polygons are 3D (ADR-0036); not blocked: GD6 |
| 5.8 | Hex, elevation, fog and zone of control together | 2 | — | G | G | — | G | G | — | Battle Brothers (S7). Composite of 5.2, 5.7, 11.4, 6.5. Not blocked: GD6 |

#### FP 6. Resolution and action economy

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 6.1 | Single-die checks | 1 | S | S | S | — | S | S | — | BG3 (S24). ADR-0029 K6 d20; rolls stay off the wire (ADR-0019; T140), the log shows outcomes |
| 6.2 | Percentile chance to hit | 1 | S | G | G | — | S | G | — | Fallout (S17). Roll-under skill works; "skill minus target defence" needs a target stat in the roll (ADR-0029 K6; `DefenseWire` adds actor-side stats only, `combat.rs:233–255`) |
| 6.3 | Action points | 1 | S | S | S | — | G | S | — | Fallout (S17). Pools and costs work; the HUD shows no pool [hud] (A.8) |
| 6.4 | Initiative order | 1 | = | = | = | = | = | = | = | = 4.5 |
| 6.5 | Reactions and interrupts | 1 | G | G | G | — | G | G | — | BG3 (S24). ADR-0029 K5 left them for hook dispatch, K3(c); Battle Brothers' zone attack (S7) has the same shape |
| 6.6 | Counters | 2 | G | G | G | — | G | G | — | Battle Brothers "Riposte" (S7). Not blocked: GD5 |
| 6.7 | Morale checks | 2 | S | G | G | H | G | G | H | Battle Brothers (S7). Pages on damage and death plus effects; event coverage (ADR-0038 R4(e)). Not blocked |
| 6.8 | Hit locations | 2 | S | G | G | — | G | G | — | Battle Brothers (S7). Not blocked: GD7 |
| 6.9 | Rune-sequence casting | 2 | — | — | — | — | H | — | H | Dungeon Master (S28). X4 input that ends in an ordinary ability choice. Not blocked |
| 6.10 | Faithful d20 adaptation | 1 | S | G | G | H | G | G | H | ToEE, BG, BG3, KOTOR† (table only). Kernel covers d20 (ADR-0029 K2); T171 families; per-feat special cases by X1/X3 |
| 6.11 | Dice-pool rulesets | 1A | G | G | G | — | — | G | — | Q5 "any ruleset"; ADR-0029 K6 dice-pool family (Shadowrun is the tabletop system of Shadowrun†, not stated in FP). K3(a), T134 deferred to M11 (open question 7) |
| 6.12 | Spellcrafting | 1† | — | — | G | H | H | — | H | Tyranny† (table only). Composing an ability from parts by hook and a custom screen |

#### FP 7. Health, injury and death

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 7.1 | Single HP pool | 1 | S | S | S | — | S | S | — | Fallout (S17), BG (S20). Health stat [surf]; HUD health [hud] |
| 7.2 | Split endurance and health | 1 | S | G | G | — | G | G | — | Pillars (S10). Damage always lands on health; a knocked-out state is absent. GD7 |
| 7.3 | Per-limb health | 3 | — | — | H | — | H | — | H | Kenshi (S14). Pools per limb by hook; GD7 keeps the seam |
| 7.4 | Crippled limbs | 1? | — | G | G | — | G | G | — | New Vegas (S12), held. Effects plus hit locations |
| 7.5 | Permadeath | 2 | — | G | G | — | — | G | — | Battle Brothers (S8), Wizardry (S19), ADOM. `crpg-persist` has no slot policy. Not blocked: GD8 |
| 7.6 | Resurrection or respawn | 1† | — | G | G | G | — | G | — | Planescape† (S21). A revive action on a dead record [rec]; an immortal hero is a page on death |
| 7.7 | Armour as a separate buffer | 2 | — | G | G | — | G | G | — | Battle Brothers (S7). Not blocked: GD7 |
| 7.8 | Corruption as a doom clock | 2 | S | S | G | G | G | S | — | ADOM (R19a, V12 confirmed). A stat changed by actions outside fights (A.1). Not blocked |

#### FP 8. Inventory and equipment

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 8.1 | Equipment slots | 1A | S | G | G | G | G | G | — | D85 T171 list; spec §17.3 "equipping one weapon"; ADR-0029 U4 `inventory`; Kingdom Come's 16 slots (S13) is tier 3. [inv] |
| 8.2 | Weight and encumbrance | 1 | S | G | G | — | G | G | — | BG (S20); New Vegas ammo weight is held. A derived stat over carried items' stats: expressions cannot read items |
| 8.3 | Durability and repair | 3 | — | — | H | H | H | — | H | Kingdom Come (S13). GD9 instance stats plus hooks |
| 8.4 | Containers and shared stash | 1 | — | G | G | G | G | G | — | Pillars (S10). Containers are [plan T076] (M8); the stash is a roster-level container |
| 8.5 | Per-zone armour, layered clothing | 2 | — | G | G | — | G | G | — | Battle Brothers (S7); Kingdom Come is tier 3. Not blocked: GD7, slots that take several items by layer |
| 8.6 | Grid inventory | 3 | — | — | H | — | H | — | H | Deus Ex (edge); Diablo is outside. Item size stats, X4 grid, X1/X3 fit check |
| 8.7 | Items that grant abilities (weapons) | 1A | S | G | G | — | G | G | — | Spec §17.2 item 3 and §17.3: the attack comes from the one weapon |
| 8.8 | Item use, consume, combine | 2 | S | G | G | H | G | G | H | Q4 roguelikes' "item interactions". Use and consume are data (item as ability cost, T171); combining is a hook. Not blocked |

#### FP 9. Items, economy, crafting and trade

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 9.1 | Fixed shops | 1A | — | G | G | G | G | G | — | Spec §17.4 (shop with three items); [plan T077]. New Vegas' skill-gated discount is held; it is a check |
| 9.2 | Reputation-driven prices | 1 | S | G | G | — | G | G | — | Pillars (S10). Price modifiers from a stat or variable through the modifier pipeline; SP3 |
| 9.3 | Crafting | 1 | — | — | G | H | G | — | H | DOS2 (R19a, V12 confirmed); New Vegas held. Recipes by page or hook over inventory actions; open question 3 |
| 9.4 | Repair as an economy sink | 3 | — | — | H | H | — | — | H | Kingdom Come (S13) |
| 9.5 | Generated items | 2 | — | G | G | H | — | G | H | Caves of Qud (table only); Diablo is outside. Not blocked: GD9 |
| 9.6 | Contracts and payroll | 2 | — | — | G | H | G | — | H | JA2 (table only). Variables plus pages or hooks. Not blocked |

#### FP 10. World structure

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 10.1 | Linear chapters | 1 | — | S | G | G | G | S | — | BG (S20), Planescape† (S21). Quests run on the embedded host (T052, T053); chapter gates need variables [var] and a travel action [pages]; `Campaign.entry` is unread (R3 F2; A3.4); journal [plan T057] |
| 10.2 | Hubs | 1† | — | S | S | G | G | S | — | Planescape† (S21). Areas and `transfer_entity` (T027a, `crpg-sim.md:344`); no travel action; the client has no area change [cli] |
| 10.3 | Overland map | 1 | = | = | = | = | = | = | = | = 5.6 |
| 10.4 | Open world | 2 | — | S | G | — | G | G | — | Morrowind (S22); New Vegas held; Kenshi edge. Many linked areas; `neighbours` unread (R3 C3); seamless streaming stays §22 #13. Not blocked |
| 10.5 | Procedural maps | 2 | — | G | G | H | G | G | H | Akalabeth (S2), Battle Brothers (S8), ADOM. A generator by X1/X3 writes area data at run time; the nav bake exists (`crpg-nav.md`). Not blocked: GD2 |
| 10.6 | Procedural history | 2 | — | — | G | H | — | — | H | Caves of Qud (S30). Variables plus a generator hook. Not blocked |
| 10.7 | Fixed dungeons | 2 | — | S | G | — | G | S | — | Wizardry (S19). Authored areas; bounds read only by the embedded bridge (R3 C3; A3.1); the client draws areas from data later (A.9). Not blocked |
| 10.8 | Time of day and schedules | 2 | — | G | G | — | G | G | — | Ultima VII (table only); Kingdom Come is tier 3. [plan T082]. Not blocked: GD10 |
| 10.9 | World reacting to named deaths | 3 | — | — | — | H | — | — | H | Kenshi (S14). Death pages plus variables |
| 10.10 | Persistent world state | 1? | — | S | S | — | — | — | — | Wasteland† (R19a, V12 confirmed), held. The whole host checkpoint is the save (`crpg-persist.md`) |

#### FP 11. Exploration and survival

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 11.1 | Food, water, sleep (opt-in) | 1? | S | S | G | H | G | S | H | New Vegas (S12), held; Akalabeth (S2) is tier 2. Pools or stats plus the clock (GD10) |
| 11.2 | Fatigue | 2 | S | S | S | — | G | S | — | Battle Brothers (S9). A pool spent by actions; not displayed (A.8). Not blocked |
| 11.3 | Encumbrance | 1 | = | = | = | = | = | = | = | = 8.2 |
| 11.4 | Vision, light, fog of war | 1† | — | G | G | — | G | G | — | Solasta† (table only); Battle Brothers (S7). The per-viewer filter is by area presence (T027b, T140c), not sight. GD6; open question 3 |
| 11.5 | Traps and secrets | 1 | S | G | G | G | G | G | — | Pillars (S10). [plan T076]; detection and disarm are checks outside fights (A.3) |
| 11.6 | Travel time | 2 | — | G | G | G | G | G | — | Mount & Blade (S16), Battle Brothers (S8). Part of 5.6's family. Not blocked: GD10 |
| 11.7 | Environmental interaction | 1 | — | S | G | H | G | S | H | DOS2 (R19a, V12 confirmed). Props with tags exist (T167b, T167d); OnMove and effect triggers [hooks]; combination rules by hook (open question 3) |

#### FP 12. Narrative

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 12.1 | Branching dialogue | 1A | — | S | S | G | G | G | — | Spec §17.2 items 4, 8; Disco (S6) is tier 2. Documents and T052 state exist; engine [plan T054], UI [plan T057], editor [plan T066] (ADR-0038 R3) |
| 12.2 | Quests as a data layer | 1A | — | S | S | S | G | G | — | Spec §17.2 item 5. T167c, T052, T053, T168; journal [plan T057]; editor [plan T067] |
| 12.3 | Skill checks in dialogue | 1 | S | G | G | G | G | G | — | Pillars' background gates dialogue (S10); New Vegas held; Disco tier 2. [dlg]; ADR-0038 E3; stat reads outside fights (A.1) |
| 12.4 | Reputation and factions | 1 | S | S | G | G | G | S | — | Pillars (S10); New Vegas held. Factions hold dispositions only (`document.rs:382`), unread (ADR-0029 S1); reputation is variables (F4) |
| 12.5 | Reputation by region | 2 | — | S | G | G | G | S | — | Darklands (S26; R3 game). Variables per region. Not blocked |
| 12.6 | Companion approval | 1 | — | S | G | G | G | S | — | DOS2 (R19a, V12 confirmed); New Vegas held. Variables plus a page trigger on dialogue choices (event coverage) |
| 12.7 | Journals and quest logs | 1A | — | S | S | — | G | — | — | Spec §17.2 item 8; New Vegas held. [plan T057] |
| 12.8 | Endings and epilogues | 1 | — | S | G | G | G | S | — | Pillars (S10). An end-game action and an epilogue sequence chosen by variables |
| 12.9 | Micro-reactivity | 2 | — | S | G | G | G | S | — | Disco (S6). Variables and many checks under D17 budgets. Not blocked |
| 12.10 | Non-repeatable checks, radical asymmetry | 2 | — | S | G | G | G | S | — | Disco (S6). A check's result kept in a variable. Not blocked |
| 12.11 | Karma and virtue tracking | 1 | — | S | G | G | G | S | — | Fallout 2 (table only); Ultima IV is tier 2. Variables |
| 12.12 | Build-gated consequences | 1? | = | = | = | = | = | = | = | The Age of Decadence (table only), held. = 12.3 |

#### FP 13. Non-combat systems

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 13.1 | Stealth | 1 | S | G | G | H | G | G | H | Pillars' scouting mode (S10). Detection by hook on OnMove [hooks]; hidden creatures must be filtered by the server (T140c), which is engine work. Open question 3 |
| 13.2 | Lockpicking and pickpocketing | 1 | S | G | G | G | G | G | — | Pillars' Mechanics opens containers (S10). [plan T076] locks with a check outside fights (A.3); Kingdom Come's minigames are tier 3 (X4) |
| 13.3 | Crime and law | 3 | — | — | — | H | — | — | H | Kingdom Come (S13). Pages, variables, factions |
| 13.4 | Stronghold | 1 | — | S | G | H | H | S | H | Pillars (S10). Variables plus pages or hooks plus an X4 screen. Open questions 3 and 4 |
| 13.5 | Kingdom management | 1 | — | S | G | H | H | S | H | Kingmaker (S11). As 13.4; "a full kingdom turn with advisors, projects, events" |
| 13.6 | Alchemy and crafting minigames | 3 | — | — | — | — | H | — | H | Kingdom Come (S13). X4 |
| 13.7 | Hacking | 1† | — | — | G | H | H | — | H | Shadowrun† (table only). A mini-encounter by hook and an X4 screen |

#### FP 14. Presentation and UI

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 14.1 | Isometric party view | 1 | — | G | — | — | G | G | — | Pillars (S10), BG (S20). Camera control is [plan T050] (T050c, later); there are no camera presets in data |
| 14.2 | First-person view | 2 | — | G | — | — | G | G | — | Morrowind (S22); Kingdom Come is tier 3. Not blocked: GD11 |
| 14.3 | Portraits and character sheet | 1 | — | G | — | — | G | G | — | BG (S20). `character_sheet` exists (U4) but has no client consumer [ui]; the portrait reference waits for T057 (ADR-0038 D3) |
| 14.4 | Journal, map and stats in one device | 1? | — | — | — | — | H | — | H | New Vegas' Pip-Boy (S12), held. An X4 screen |
| 14.5 | Text-first presentation | 2 | — | S | S | G | G | G | — | Disco (S6), Sorcery! (table); Wasteland† (R19a) held. Dialogue (12.1). Not blocked |
| 14.6 | Dual tile and ASCII display | 2 | — | — | — | — | H | — | H | ADOM (R19a, V12 confirmed). X4. Not blocked |
| 14.7 | Accessibility and pacing options | 1 | — | — | S | — | G | — | — | Pillars (S10); New Vegas' toggle is held. Host auto-pause toggles (P6); no client options screen |

#### FP 15. Multiplayer and modding

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| 15.1 | Co-op campaign | 1 | — | — | S | — | S | — | — | BG3, DOS2 (S23; BG3 "four players" is `not-found` in V12). One server, sessions, invitations, QUIC [mp]; M4 exit |
| 15.2 | Default campaign, multiplayer, custom content | 1 | — | S | G | — | G | — | — | NWN (S15). Campaigns and both host kinds exist, but the dedicated host runs no campaign data and neither reads `Campaign.entry` (R1 F1; R3 F2; A3); there is no menu that picks a campaign and a mode [cli] |
| 15.3 | DM-run sessions | 1 | — | — | G | — | G | — | — | NWN (R19a, V12 confirmed). [plan T085] (M10); spec §22 #31 |
| 15.4 | Module toolset | 1 | — | S | — | — | — | G | — | NWN (S15). M6 under ADR-0038, widened by GC1–GC4 |
| 15.5 | What authors can change | 1 | = | = | = | = | = | = | = | NWN (S15). This whole table |
| 15.6 | Modding ecosystems and sharing | 1 | — | G | — | — | — | G | — | NWN (R19a, V12 confirmed). [plan T093], [plan T094], T107 (M12) |
| 15.7 | The editor as a shipped game mode | 1 | — | — | — | — | — | G | — | NWN (S15). M6 and Play from the editor ([plan T068]) |

#### Rows from accepted ADRs, the spec and D85 (not separate FP designs)

These are foundations that many FP rows above depend on. Their tier comes
from the rows that need them.

| # | Design | Tier | K | D | Sim | Scr | Cli | Ed | X | Evidence and note |
|---|---|---|---|---|---|---|---|---|---|---|
| A.1 | Stats and derived stats outside fights | 1A | S | S | G | — | G | S | — | Rows 1.7, 7.8, 12.3. Derived `Int` stats execute only in encounters [t137]; records hold base values [rec] |
| A.2 | Rests and per-rest pools | 1A | S | G | G | G | G | G | — | ADR-0029 K6 d20 "spell slots per rest"; row 6.10. [rest] |
| A.3 | Abilities and checks outside fights | 1A | S | G | G | G | G | G | — | Rows 11.5, 13.2 (Pillars, S10). Abilities resolve only inside an encounter (ADR-0029 Context; [t137]) |
| A.4 | Conditions that read tags | 1A | S | G | G | — | G | G | — | ADR-0029 K6 d20 "conditions"; row 6.10. Tags are projected and unread (`crpg-sim.md:254`); no `crpg-data` shape carries a condition (`combat.rs:317–335`), although `crpg-rules` has `ConditionExpr` (R3 C1; F2) |
| A.5 | Permanent and while-equipped effects | 1A | S | G | G | — | G | G | — | Rows 2.5, 8.1; spec §3.2 durations. [eff] |
| A.6 | Campaign variables at run time | 1A | — | S | G | G | G | S | — | Rows 10.1, 12.4, 12.6, 12.8, 12.11. [var] |
| A.7 | Party roster in campaign scope | 1A | — | G | G | G | G | G | — | Rows 3.2, 3.3, 3.9. A host fact today (`crpg-server.md:271`); A2.1, A3.5; [plan T086] is M10 |
| A.8 | Ruleset player UI in the client | 1A | — | S | — | — | G | G | — | ADR-0029 U5's "any ruleset displays" guarantee. [ui], [hud]. Ed: no operation can address a UI document (no `id`, not an indexed kind, no recipe; R3 C2, F5; F22) |
| A.9 | Areas drawn from data | 1A | — | S | — | — | G | G | — | Spec §17.2 items 1, 6. [cli]; [plan T062], [plan T063], [plan T068]; the game opens on an encounter, not on `Campaign.entry` (R3 F2; A3.4) |
| A.10 | Odds preview before an action | 1A | S | S | G | — | G | S | — | ADR-0029 U9. `Ruleset.preview`, `UiAbility.show_odds`; the sim function exists (`crpg-sim/src/preview/mod.rs:305`); no host handler, wire or HUD (R3 F12; A1.10, F0g, F0h, F9) |

RT5. **Counts** (cells S, G, H by tier; `=` rows and `—` cells not counted;
computed by script from the tables above; recomputed in revision 2 after
the R3 row corrections and the new row A.10: tier 1 moves from 79 rows,
108 S and 228 G, and tier 2 from 39 S and 104 G):

| Tier | Rows | S | G | H |
|---|---|---|---|---|
| 1 (`1`, `1†`, `1A`) | 80 | 105 | 236 | 20 |
| Held (`1?`) | 6 | 8 | 12 | 4 |
| 2 | 37 | 36 | 107 | 19 |
| 3 | 10 | 2 | 0 | 26 |

RT6. **Findings.**
(a) No tier-1 design needs a `crpg-rules` concept beyond ADR-0029 K3. The
gaps are K3(a) dice pools (6.11, open question 7) and K3(c) hook
vocabulary, which reactions (6.5) and the hook-route rows need.
(b) The tier-1 gaps sit in the surface, the run time outside fights, the
client and the editor. That is ADR-0029 K1's prediction carried to the whole
stack.
(c) No tier-2 design is blocked if GD1–GD12 hold.
(d) Every tier-3 design has a carrier in X1–X5. Fourteen client cells (all
tiers) are H and need X4, which does not exist until open question 4 is
answered.
(e) Seven rows rest only on held games (open question 1).
(f) R3 shows that several S cells were S for the embedded host and the
operation layer only (RT2). Data that validates and is silently ignored
(placement overrides, `Campaign.entry`, unexecutable triggers and nodes) is
the largest class of hidden gap; A3.1, A3.4 and A3.8 close or flag it.

## Authority and affected surface

- Decided by: the user, at H-accept (pending). D85 Q1, Q2, the Principle,
  Q4 and Q5 are already the user's; this ADR applies them.
- Authoritative contracts: the follow-ons below. This ADR fixes scope and
  order, not APIs.
- Owning crates: none directly. Follow-ons touch `crpg-rules` (T134 only),
  `crpg-data`, `crpg-sim`, `crpg-script`, `crpg-net`, `crpg-server`,
  `crpg-ai`, `crpg-nav`, `crpg-edit`, `crpg-cli`, `crpg-godot`,
  `apps/client`, `rulesets/` and docs. Section A adds `crpg-persist` (the
  walker, with no new workspace edge), `crpg-ai` (the hostility predicate,
  F0r), `tools/lint` and the root `AGENTS.md` (F0j-1), and the new crate
  `crpg-game` (A3.2).

## Compatibility, hash and dependency impact

- Persisted and serialized shapes: none change here. Every T171 part that
  changes a schema, the `World`, tick order or the protocol is S-set or
  H-filter in its own contract. Absence-compatibility (ADR-0013, ADR-0020,
  D32c) is the default: a campaign that uses no new family keeps its bytes.
  Section A decides these S-set shapes for its follow-ons: one additive
  `HistoryEvent::Operation` with a lazy wrapper upgrade and a bounded payload
  (A1.6); protocol v5, also H-filter (A1.10), with one later version (v6)
  expected for item state; a campaign save section that is absent when empty
  (A2.5); `World` without `quests`, with the legacy key relocated on read
  (A2.5, F0c-2d); a save identity header form that carries the content
  digest, with today's form still read (A3.4); and two additive
  `crpg-data` fields at the current tags, `Campaign.players` and the
  replication flag on a variable declaration (F0p).
- Replay, `state_hash`, goldens: unchanged by this ADR. New goldens come per
  target with their contracts (ADR-0012), reviewed (H-golden). A1.5 moves no
  golden, and A3.6 (absent relation means hostile) moves none. A2.5 allows
  one move, the quest move: F0c-2d lists every golden and every shape pin
  that moves, and the golden list may be empty. A3.4's `start` lists any
  shipped campaign whose opening changes. A3.9's `crpg-godot` value is a new
  per-target golden.
- Dependency graph: this ADR decides one new workspace crate, `crpg-game`,
  below `crpg-server` (A3.2). Every new manifest edge section A needs is
  listed here as **one H-dep ask** (F-04), each legal under today's
  `ALLOWED` rows once `crpg-game` has its row:
  - `crpg-game` -> `crpg-core`, `crpg-data`, `crpg-rules`, `crpg-sim`,
    `crpg-script` (F0j-1);
  - `crpg-server` -> `crpg-game` (F0l);
  - `crpg-cli` -> `crpg-game` and `crpg-cli` -> `crpg-persist` (F0n);
    `crpg-cli` needs no `crpg-script` edge, because the compile is
    `crpg-game`'s;
  - `crpg-godot` -> `crpg-game` and `crpg-godot` -> `crpg-persist` (F0m-1);
  - `crpg-testkit` -> `crpg-game` and `crpg-testkit` -> `crpg-persist`, as
    dev or normal edges for the cross-layer tests (F0j-1, F0k).

  Not needed, and not asked: `crpg-persist` -> `crpg-data` (A3.3 keeps the
  walker payload-neutral); `crpg-server` -> `crpg-data` (A3.2); `crpg-game`
  -> `crpg-nav` (A3.2); a `blake3` edge in `crpg-game` (A3.1 reuses
  `crpg_data::asset_digest`). `crpg-ai` -> `crpg-sim` already exists, so
  F0r adds no edge. Open question 5 names the only other possible new edges
  (a game creator's crate against `crpg-server`, `crpg-script` and now
  `crpg-game`). Open question 11 asks the user to confirm the crate, its
  placement and this list. No external dependency is decided. T055 brings `mlua`,
  approved for M8 by D27e (`tasks/DECISIONS-2026-10-04.md`, ADR-0005);
  open question 6 (b) would use it before M8.
- Platform (ADR-0012): X1 and X3 run on Windows and Linux headless. An X3
  build is per target. X4 is the Windows GUI client only. Nothing here
  needs Godot on Linux.

## Alternatives considered

- **Every design as data** (a universal model): rejected by the Principle's
  third layer and spec §3.1; open question 3 keeps the line explicit.
- **All Q4 families weighted equally**: rejected by Q5.
- **Let PF2e (M11) shape creation, progression and equipment**: rejected by
  spec §3.3; T171 brings them before M11 with two other rulesets.
- **Closed data-only player UI for good** (ADR-0029 U2/U4 as they stand):
  rejected by Q2. It stays the default and the fallback (UA3).
- **Client code sent by servers**: rejected by spec §12.1. X4 is installed,
  never sent.
- **Native plugins now**: rejected. E023 is deferred, and only `crpg-godot`
  may use `unsafe`. X3's compiled-in bindings give a game creator native
  code without a loader.
- **Lua as the only route**: kept as the portable route (X1), but not the
  only one. Host-side performance and trusted rules need X3 (open
  question 5).
- **One ADR per system**: rejected. D85 asks for one scope decision, and the
  families share foundations (A.1–A.10).
- **A separate foundations ADR**: rejected by the user's "Foundations first"
  decision; A1–A3 are folded in here.
- **A protocol tag and enum variant per mechanic** (today's pattern; v4 alone
  is 3,634 lines in ten files, R2 §1): rejected by A1.
- **Campaign state as a field of the area `World`** (R2 S2): simplest for
  hashing and saving, but it puts the state in one area, fails once two
  areas are loaded at once (co-op players in different areas), and departs
  from spec §2.4's `Campaign` object. Rejected by A2.3.
- **A general subsystem lifecycle, or an untyped custom-state store** (R0
  2.1): narrowed to A2.7.
- **The bootstrap in `crpg-server` (R1 P1) or in a crate above it (R1
  P2)**: rejected by A3.2; the user confirms (open question 11).
- **A `crpg-persist -> crpg-data` edge so the walker returns `SourcePath`
  keys** (the section A review's first form of F-04): rejected by A3.3. It
  breaks `crpg-persist`'s first invariant; a classifier passed by the caller
  keeps the same walk order and refusals with no edge.
- **One shared interpreter behind an `Arc`**: rejected by A3.4. It changes
  `Host::bind_event_pages`, which `crpg-godot` tests call, and X3 extras need
  not be shareable; a deterministic per-host build from the compiled page set
  changes no server signature.
- **Refusing `World` and `Graph` variable declarations** (revision 1 of
  A2.2): rejected. They are valid released content; A2.2 refuses their use
  and warns on the declaration.
- **The quest move in one task**: rejected by A2.5. It breaks four crates; a
  transitional API keeps the workspace building after each one-crate task.

## Consequences

- Easier: every later contract can cite one tier, one row and one layer. T172
  has a checklist. "Any ruleset" gains a concrete test (GC3, L5).
- Harder: T171 is large and mostly S-set. It queues behind serialized work
  and delays the M6 GUI contracts it feeds (open question 9). X4 adds a
  client API to keep stable.
- Harder (section A): T171's contracts wait for the F0 contracts (A0), and
  the `crpg-server` and `crpg-sim` shares of F0 each run in series, behind
  R5's move-only splits. In exchange, each later
  mechanic is an operation id, a signature and state in a named scope, not a
  change across seven crates and a protocol version.
- Easier (section A): a campaign runs the same on the embedded and the
  dedicated host, and `crpgc validate` refuses what a host would refuse and
  warns about what a host would ignore.
- Left open on purpose: the tier-2 and tier-3 families' own data; seamless
  open worlds (§22 #13); dynamic native loading (E023); an editor plugin API
  (§22 #25).

## Follow-on contracts

In order, tier 1 first. The "Depends on" column decides what can run in
parallel. IDs other than T171, T172 and existing plan rows are the manager's
to assign. "Kind" is the plan's (A architecture, C contract, G content,
audit).

The F0 rows are section A's; the S rows are R5's move-only splits that the F0
rows need first. By A0 their contracts come before any T171 contract
(F2–F5). Every row is one task in one crate; a row naming two crates is one
task per crate, in the order named.

**Order rules.**
- Rows on the same crate run in the order listed. The derived chains are:
  `crpg-server` S0a, F0x, F0d-1, F0d-2, F0d-3, F0e, F0l, F0f, F0h;
  `crpg-sim` S0b, S1, F0a, F0b, F0r, F0c-1, F0c-2a, F0c-2d; `crpg-script`
  F0q, F0c-2b, F0i; `crpg-data` F0p, F0q; `crpg-godot` F0m-1, F0m-2, F0c-2c,
  F0m-3, F0o.
- Exception: S0a, S0b and F0x are small and touch files no neighbour in
  their chain touches; each may run beside the next row of its crate when
  the manager confirms no file overlap.
- The `crpg-server` splits (S0a, F0d-1, F0d-2, F0d-3) have no goal need of
  their own (F-26). They are first in the server chain because every later
  server row edits the same files (R5 F1, about 70 % fewer tokens per
  host task). They run in parallel with every `crpg-sim`, `crpg-data`,
  `crpg-script`, `crpg-persist`, `crpg-game` and `crpg-net` row; nothing
  but file conflicts waits on them.
- Every split row (S0a, S0b, S1, F0d-1, F0d-2, F0d-3) is behaviour- and
  golden-preserving and follows R5's "Move-only review recipe" (R5 §6): no
  file under a `goldens` directory in the diff; the leaf names of
  `cargo test -p <crate> -- --list` equal before and after; a sorted-lines
  comparison of moved code; `cargo check --workspace --all-targets` with no
  edit outside the crate and `docs/`. A split task makes no mechanic change.
- R5's other rows (S1b, S2–S9, F0d-3a/3b) are not adopted here. The manager
  may add S2 (the `history.rs` split, before F0b) and S5 (the `quic.rs`
  split, before F0h) as move-only rows under the same recipe without
  amending this ADR.

| # | Contract | Kind | Crate(s) | Unblocks (rows) | Depends on |
|---|---|---|---|---|---|
| S0a | **Server fence walks the source tree** (R5 F3): `tests/run_source_rules.rs` reads every file under `src/` by a directory walk, as `crpg-godot/tests/source_rules.rs` does, instead of its eleven named files, so `host/ai.rs` and every file a split adds are scanned; a control proves the walk finds more than the old list. Tests only | C | `crpg-server` (tests) | — (makes F0d-1/F0d-2 safe) | Acceptance |
| S0b | **Sim content scans walk directories** (R5 F3): the ruleset-content scans in `tests/combat.rs:1544` and `tests/combat_multi.rs:1261` and the T8 guard in `src/history/tests.rs:1046` read directories, not single files, keeping their counts. Tests only | C | `crpg-sim` (tests) | — (makes S1 safe) | Acceptance |
| F0x | **Interim dedicated-server guard** (R1.2; F-18): until F0l, the dedicated binary's start line reports `pages=unbound`, and it refuses to start, with a typed exit, from a save whose world holds any quest progress, unless the operator passes `--unbound-pages`. Removed by F0l. AT31 | C | `crpg-server` | 15.2 (no silent drop) | Acceptance |
| F0d-1 | **Host split, part 1** (R5 §1.2): move `host.rs`'s inline tests to `host/tests/` and move the free functions and `PeerView` out (about 6,900 lines moved) | C | `crpg-server` | — (eases every server row) | S0a |
| F0d-2 | **Host split, part 2**: the `impl Host` sections into child files by area (admission, command handling, replication, capture, runner; R5 table 1.2), `pub(super)` never `pub(crate)`; a file map in `docs/architecture/crpg-server.md`; the nine stale "unit test in `src/host.rs`" doc comments listed and fixed | C | `crpg-server` | — | F0d-1 |
| F0d-3 | **Shared server test support** (R5 F10, its row F0d-4): one `tests/support` module for `eid`, `full_grants`, the history builders and the tb3/rt3 value fixtures that 24–34 test files copy today, so F0e and later rows edit fixtures once. Tests only | C | `crpg-server` (tests) | — | F0d-1 |
| S1 | **Sim combat split** (R5 F2, §1.3): `combat.rs` (5,612 lines) into `combat/` children (`definition`, `error`, `convert`, `start`, `entry`, `view`, `plan`, `resolve`, `rounds`, `tests`); types with private fields stay in `combat/mod.rs`; public paths unchanged through the `lib.rs` re-exports; the `#[path]` include and the `lib.rs:17` comment updated; a file map | C | `crpg-sim` | — (F0a, F0b and F0c-1 all edit this file) | S0b |
| F0a | **Rules view of a record** (A1.8): the view function, extracted from the combat plan with no behaviour change; the check roll on a named stream. AT6 | C | `crpg-sim` | A.1, A.3 | S1 |
| F0b | **Operation path in the sim** (A1.1–A1.6): `Operation` and its id grammar, the registry and its construction faults, staged apply with declared changes, `HistoryEvent::Operation` with its bounded payload, the combat built-ins and adapter, `rest.take`. AT1 (sim goldens), AT2a, AT4, AT7, AT18, AT19 | C, S | `crpg-sim` | A.2; every T171 verb | F0a |
| F0r | **Hostility predicate** (A3.6): sim step: `opposed` reads a pairwise predicate carried by the encounter spec, default every pair of different sides hostile; then `crpg-ai` step: `Sides::hostile` reads the same predicate. AT14 (sim and AI halves) | C | `crpg-sim`, then `crpg-ai` | 12.4; A3.6 | F0b (crate order) |
| F0c-1 | **The `Campaign` object, additive** (A2.1, A2.3, A2.4, A2.6): `Campaign` holding the area `HistoryWorld`s and campaign state (the campaign-variable store first; quests stay in `World`); staged campaign state committed with the area; `Campaign::restore`; the `area.travel` built-in returning the new `EntityId`; unloaded areas kept; scope exhaustiveness tests. AT9a (variable half), AT10 (sim), AT11, AT26 | C, S | `crpg-sim` | A.6, A.7, 10.1, 10.2 | F0b |
| F0c-2a | **Quest move, step 1** (A2.5): the campaign-level quest API and the staged-state type a page slice uses; storage unchanged, no behaviour or byte change | C | `crpg-sim` | — | F0c-1 |
| F0p | **Section A data fields** (A3.5, A1.10): `Campaign.players` (player slots and the placement ids each controls), and a replication flag on a variable declaration, both optional and additive at the current tags (D32c); `validate` checks the seat plan's ids; `implicit_seat_plan` warning. AT23 (data half) | C, S | `crpg-data` | 3.2, 15.1; A3.5 | Acceptance |
| F0q | **Executable set and `not_executed`** (A3.8; R3 F3, F4, F6, F11, F15–F17): data step: the executable set beside `page_actions`; the five positioned errors; the `not_executed` table and warning class; `several_start_encounters`. Then `crpg-script` step: the pin test of the set against the interpreter. AT12a | C | `crpg-data`, then `crpg-script` | 15.4; every Ed cell's diagnostics | Acceptance (script step: the data step) |
| F0c-2b | **Quest move, step 2**: the interpreter and `PageContext` read and stage through the staged-state type | C | `crpg-script` | — | F0c-2a |
| F0i | **Page bridge** (A1.7): `PageEffect::Operation`; a page's operations run steps 1–6 on the page's staged state and commit once; the extended page guard; the executable set and its pin extended. AT5b (script half) | C | `crpg-script` | 1.8, 2.2; X3 | F0b, F0c-2b |
| F0k | **Campaign-directory walker** (A3.3): payload-neutral, generic over the caller's classifier, its own `WalkError`; the fake file system and the refusal test moved in; `docs/architecture/crpg-persist.md` and the crate's `AGENTS.md` list the new public items. AT22 (persist half) | C | `crpg-persist` | — (through F0l, F0m-1, F0n) | Acceptance |
| F0j-1 | **The `crpg-game` crate** (A3.1, A3.2, A3.6's table, A3.8's compile without operations): `GameDefinition` and `compile` (identity and authoritative-content digest, compiled page set, entry, specs and records with overrides applied, relation table, seat plan, bounds, presentation tables); the `ALLOWED` row; `IO_FREE_CRATES` gains `crpg-game` and `crpg-script`; `determinism.py`'s `NO_F64_CRATES` tuple and self-test; the root `AGENTS.md` ban lines; `docs/architecture/crpg-game.md`, `crates/crpg-game/AGENTS.md`; cross-layer tests in `crpg-testkit` (no testkit edge from `crpg-game`). AT13, AT17, AT29 | A (H-dep), then C | `crpg-game` (new), `tools/lint`, root `AGENTS.md` (one new-crate task, as T152 was) | — (through F0l, F0n) | F0p, F0q (data step) |
| F0j-2 | **Operations in the definition** (A1.2, A3.8): the operation signature table (built-ins from F0b plus declared signatures); unknown operation ids and uses of `World`/`Graph` variables refused by `compile`; the per-host interpreter build (A3.4) | C | `crpg-game` | — | F0j-1, F0b |
| F0e | **Host: one operation entry** (A1.3, A1.5, A1.9): v1–v4 intents mapped onto it after their own checks; `Accepted` evidence; typed refusals by step, with two-fault precedence. AT1 (host goldens and refusal suites), AT3, AT20 (host half) | C, S | `crpg-server` | L4 | F0b, F0d-2, F0d-3 |
| F0l | **Host bootstrap** (A3.4, A3.5, A3.7, A3.9): `start` at `Campaign.entry` and `attach` (interpreter build, bounds and nav, preset, the operation registry); grants from the seat plan; the one AI driver moved in; the digest in a new save header form; the dedicated binary on a campaign directory, with `serve` lifted into the library; F0x removed; `game_parity`. AT12c, AT14 (host half), AT15, AT16 (server half), AT23, AT24 (server half), AT30 | C, S | `crpg-server` | 15.1, 15.2 | F0e, F0j-2, F0k, F0r |
| F0m-1 | **Godot embedding on the definition** (A3.3, A3.4, A3.7): its walker, `SpecParts`, `NpcHook`, `first_encounter` and the display-text side rule go; the single-player preset; `Walk.gd` on the server AI; the embedding half of `game_parity` (a per-target golden). AT16 (embedding half), AT22 (no private walker) | C | `crpg-godot` | 15.2 | F0l, F0k |
| F0m-2 | **Godot single-player save and load through `attach`** (R1 F10). AT24 (embedding half) | C | `crpg-godot` | 15.2 | F0m-1 |
| F0n | **`crpgc validate` and `play` on the definition** (A3.8, A2.2): `validate` also runs `compile`; the CLI's walker and `CombatAdapter` spec copy are deleted; `play` documented as a sim demo. AT12b, AT22 (no private walker) | C | `crpg-cli` | 15.4 | F0j-2, F0k |
| F0f | **Host holds the `Campaign`** (A2.3–A2.5, A1.7): save section, authority-hash composition, quests read through the campaign API (quest move, step 3); the page pass stages campaign state and routes `PageEffect::Operation` through A1.3 with one commit per page. AT5, AT5b (host half), AT9b, AT10 (host) | C, S | `crpg-server` | A.6, A.7 | F0l, F0c-2b, F0i |
| F0c-2c | **Quest move, step 4**: the `crpg-godot` tests read quest state through the host's campaign API | C | `crpg-godot` (tests) | — | F0f |
| F0c-2d | **Quest move, step 5**: storage moves into campaign state; the transitional `World` accessors go; the legacy `quests` key relocated on read by `Campaign::restore`; the `continuation*.rs` shape pins rewritten (authorised, A2.5); the list of moved goldens and pins. AT9a (quest half) | C, S | `crpg-sim` | 10.1 | F0c-2c |
| F0g | **Protocol v5** (A1.10): operation intent and result, refusal steps, offered operations per seat, declared facts, presentation tables, odds preview; disclosure-bounded. AT20 (net half) | C, S, H-filter | `crpg-net` | Cli cells of every T171 row | F0b, F0c-1, F0j-1 (table fields) |
| F0h | **Host v5 sessions**: offered operations, declared facts, presentation tables and preview answers to every seat, embedded and remote alike, each limited to the seat's disclosure set. AT2b, AT8, AT27, AT28, AT32 | C, S, H-filter | `crpg-server` | 15.1, 15.2, A.10 | F0f, F0g |
| F0m-3 | **Godot reads offers from its link** (R1 F6): the in-process option reads go; offers come over v5 like a remote client's. AT8 (embedding half) | C | `crpg-godot` | 15.2 | F0h; F0c-2c (crate order) |
| F0o | **Bridge: generic verbs and columns** (R2 S6; R3 O12): one `send_operation` and GDScript accessors for pools, stats, effects, tags and the timeline from replicated facts, so a new mechanic needs no new `#[func]` | C | `crpg-godot` | A.8, 4.1, 4.5, 6.3; Cli cells of F2's rows | F0h, F0m-3 |
| F1 | **T172**: audit T103, T059, T061, T110 and T168, and the M6 plan rows, against SP9, GD2, GD11, GD12, L4, X5, UA4 and A0–A3. The questions: are recipes, explorer groups and forms ready for the new families? do the generic forms handle expressions and tables? does T110's template copy cover the families? does T168 feed the new events? do T062, T063 and T068 draw areas from data? which `create` recipes and `crpgc new` kinds are missing (ruleset without `from`, ability, effect, encounter, faction, world, area, ui, graph, campaign, triggers; R3 O4, F7)? do M6 forms show the `not_executed` warnings (dialogue above all; R3 F6)? | audit | docs only | New M6 contracts (D85 Q3) | Acceptance |
| F2 | **T171a**: data families: creation (steps, budgets, packages, pre-mades); progression (tables, XP stats, grants, choices, prerequisites, several at once); equipment (ruleset slots, item slot tags, while-equipped effects, item-granted abilities, item as ability cost, item stats in expressions); rests (kinds, refresh, recovery, clock cost); reactions (triggers, reaction pool); damage routing; permanent effects; target stats in a roll; conditions (a data shape for tag and stat conditions, read through the rules view; R3 C1, F10); the operation signatures for creation commit, level-up, equip and rest (A1.1); GD1, GD3, GD5, GD7, GD9, GD12. May split per family | C, S | `crpg-data` | 1.2–1.8, 2.1–2.6, 2.8, 6.2, 6.5, 7.2, 8.1, 8.2, 8.7, A.2, A.4, A.5 | F1, F0b, F0q (crate order); open question 8 |
| F3 | **T171b**: run time for F2: stats, derived stats and effects outside fights on creature records; item instances, inventory and equipment state; creation commit, level-up and equip as operations (A1, L4); rest kinds on `rest.take` and the campaign clock (A1.6, A2.1, GD10, GD12); the reaction window in both modes; damage routing; tag conditions read through the rules view (A1.8) | C, S | `crpg-sim` | A.1, A.2, A.4, A.5, and the Sim cells of F2's rows | F2, F0a, F0b, F0c-1 |
| F4 | **Variables at run time**: sim step: the area-variable store, `var.set` and `var.is` as operations with the declared-type check (A2.2, AT21); script step: the same as page actions (A1.7); replicated as v5 declared facts (F0g) | C, S | `crpg-sim`, then `crpg-script` | A.6, 3.8, 10.1, 12.4–12.11 | F0c-1, F0g, F0i, F0p |
| F5 | **T171c–e**: page vocabulary and triggers (award XP, give and take item, rest, level-up, equip, stat and roll checks, party add and remove); facts (H-filter) and operation ids, with no new intent tag (A0, A1.10); the item-state version v6 (A1.10); host handling through A1.3, including AI reactions | C | `crpg-script`; `crpg-net`; `crpg-server` | Scr, Cli and Sim cells of F2's rows; 1.8, 2.2 | F3, F4, F0e, F0h, F0i |
| F6 | **T171f**: exercise every F2 family with two rulesets of different shape | G | `rulesets/` | L5, GC3; SP2 | F3, F5; open question 8 |
| F7 | **Abilities and checks outside fights** through the same resolution and RNG stream | C, S | `crpg-sim`, then `crpg-server` | A.3, 11.5, 13.2, 12.3 | F3, F0a, F0e |
| F8 | **T054 re-scoped**: typed dialogue conditions (E3) including stat, tag, variable and roll checks | C | `crpg-data` (E3), then `crpg-script` | 12.1, 12.3, 12.6 | F4, F7 |
| F9 | **Client: ruleset UI consumer** and the four screens: sheet, inventory, level-up, creation; the odds-preview display (A.10) | C | `crpg-godot` / `apps/client` | A.8, A.10, 6.3, 14.3, Cli cells of F2's rows | F5, F0o |
| F22 | **The ruleset UI document in the editor** (R3 F5, C2): an addressing rule (for example `ui:<ruleset>`), a `create ui` recipe; then `crpgc new ui` | C | `crpg-edit`, then `crpg-cli` | A.8 (Ed) | F1 |
| F10 | **Party roster and companions** ([plan T086] pulled forward from M10): the roster in campaign scope, keyed by placement id and initialised from the seat plan (A2.1, A3.5); recruit and dismiss as operations (A1); active-party limit, GD4, GD8; party AI ([plan T083]) after | C, S | `crpg-sim`, then `crpg-server` | A.7, 3.2, 3.3, 3.9, 3.4 | F3, F0c-1, F0f |
| F11 | **Travel between areas end to end, and areas drawn from data**: `area.travel` on the host with controls, grants and offers re-keyed in the same commit (A2.4), the capture stream across travel (A2.3), a second loaded area, a page action, the client changing area, area bounds from the definition (A3.1); GD2. AT9c | C | `crpg-server`; `crpg-script`; `crpg-godot` | 10.1, 10.2, A.9 | F4; T068; F0f, F0l |
| F12 | **Containers, locks, traps ([plan T076]) and shops ([plan T077])**, re-scoped onto F2's inventory | C, S | `crpg-data`, then `crpg-sim` | 8.4, 9.1, 9.2, 11.5, 13.2 | F3, F7 |
| F13 | **Host extension API (X3)**: data step: the `crpg.actions/1` package document (action, check and operation signatures, custom trigger ids; X5); server step: a game creator registers operations (A1.2), page vocabulary, checks and hook handlers, passed to the one bootstrap (A3.4), and the build writes `crpg.actions/1` for `crpgc validate` (A3.8). AT25 | C | `crpg-data`, then `crpg-server` | Every tier-1 H cell before Lua | Open question 5; F0b, F0j-2, F0l |
| F14 | **Page triggers from kernel hooks** (K3(c)): OnMove, OnApplyEffect, OnRemoveEffect, OnActionDeclared, AfterRoll | C | `crpg-rules` vocabulary, then `crpg-sim`, then `crpg-script` | 6.5 (with F3), 11.7, 13.1, 6.7, 2.3 | F3 |
| F15 | **Lua sandbox (X1)**, [plan T055] | C | `crpg-script` | H cells in every tier | F14; open question 6 |
| F16 | **Grid layer** (ADR-0036 S5): square and hex measure, snap, cell routes | A, then C | `crpg-data`, `crpg-sim`, `crpg-nav`, `crpg-godot` | 5.1, 5.2; 5.4 later | F1 |
| F17 | **World map and travel**: map, routes, travel time on the clock, a travel event for random encounters | C | `crpg-data`, then `crpg-sim` / `crpg-server`, then `crpg-godot` | 5.6, 10.3; 11.6 later | F3, F11 |
| F18 | **Custom player UI**: amend ADR-0029 by UA1–UA5, then `crpg.ui/2` and the X4 client package API | A, then C | `crpg-data`, `crpg-godot` | 13.4, 13.5, 13.7, 6.12, 14.4, tier-3 Cli cells | F9, F22; open question 4 |
| F19 | **Sight-based visibility**: a hidden-creature fact and the server filter | C, S / H-filter | `crpg-sim`, `crpg-net`, `crpg-server` | 11.4, 13.1 | F14; open question 3 |
| F20 | **Dice-pool success counting**, T134 (K3(a)) | C | `crpg-rules` | 6.11 | Open question 7 |
| F21 | **Game-creator guide**: X1–X5, the range table, recipes per family | G | docs | GC1–GC4 | F13 |

The manager also applies SP1–SP10 and moves the plan rows (T054, T076, T077,
T083, T086, T109, T078) to the order above, after acceptance. The F0 and S
rows get task ids at the same time.

## Open questions for the user

Each question says what it is, why it matters and what each option changes.

1. **Where do four uncertain "kin" games go?** The fact pack put Fallout:
   New Vegas, Wasteland (1988), Geneforge and The Age of Decadence in tier 1
   because Q5 says "and kin". Tier 1 is what the engine builds first, as
   editable data. Seven rows rest only on these games: companions leaving
   over faction standing, VATS-style aimed shots, crippled limbs, persistent
   world state, survival needs, the Pip-Boy device and build-gated
   consequences. So do the skill-gated shop discount and New Vegas' part of
   several other rows.
   - (a) **Recommended:** New Vegas goes to tier 3 (edge). Its combat is
     real-time and aimed in first person, which Q4 makes edge. Wasteland,
     Geneforge and The Age of Decadence stay in tier 1. They are top-down,
     turn-based Fallout-like or party games, and they add no requirement the
     named games do not already set. Effect: the seven rows drop out of
     tier 1. Survival and crippled limbs become tier-2 checks.
   - (b) All four go to tier 2. Effect: the same seven rows drop out, and so
     does the Wasteland text-paragraph style.
   - (c) All four stay in tier 1. Effect: survival needs, crippled limbs,
     aimed shots and a Pip-Boy screen become first-wave work.
2. **Six games Q4 does not mention, and Disco Elysium.** Akalabeth,
   Ultima IV, Darklands, Ultima VII, Realms of Arkania and Betrayal at
   Krondor were placed in tier 2 from the reports. Disco Elysium was placed
   in tier 2 because it is solo and dialogue-led.
   - (a) **Recommended:** keep all seven in tier 2. Effect: nothing new is
     built for them first; guards GD1, GD10 and GD11 keep their designs
     possible.
   - (b) Move Disco Elysium to tier 1. Effect: its dialogue-skill system
     (24 skills, one-shot red checks) becomes first-wave data. Row 12.3
     already covers most of the shape.
   - (c) Move some of the six to edge. Effect: only their rows' "not
     blocked" checks disappear.
3. **Which tier-1 designs are engine data, and which are hooks?** "Data"
   means the engine provides it, editable without code. "Hook" means the
   engine gives the attachment points and a game creator writes a little
   script, host code or client screen. The table proposes these tier-1
   designs as hooks (they appear in one named game and are that game's
   signature): crafting (9.3, DOS2), environmental surfaces (11.7, DOS2),
   stealth detection (13.1, Pillars, though hiding from other players stays
   engine work, F19), stronghold (13.4, Pillars), kingdom management (13.5,
   Kingmaker), hacking (13.7), spellcrafting (6.12) and per-feat special
   cases (6.10). It proposes these as data although only one named game
   shows them: hex grid (Fallout), square grid (ToEE), world map (Fallout),
   endurance and health (Pillars), quest-only XP (Pillars), vision and light
   (Solasta†).
   - (a) **Recommended:** accept both lists as proposed.
   - (b) Move named items from hooks to data. Effect: more data families
     before the editor, each one a schema and a run-time task.
   - (c) Only T171's D85 list is data; everything else is a hook. Effect:
     grids and the world map need host code from every Fallout-like or
     ToEE-like game creator.
4. **Custom player UI: how open?** Today the ruleset's UI document can only
   arrange the engine's own screens and panels (ADR-0029 U2/U4). Q2 asks the
   editor to define "what the player sees" and "custom game components like
   UI".
   - (a) Keep it closed; the engine adds kinds over time. Effect: a
     kingdom-management screen waits for the engine; no code runs in the
     client.
   - (b) **Recommended:** UA1–UA5. The engine's screens stay data. A game
     may add a `custom` screen or panel that names a component from its own
     installed client package (X4), with parameters as data and a fallback
     to the default. Effect: ADR-0029 U2, U4 and U10 are amended, and a
     client API must be kept stable. Spec §12.1 holds, because the code is
     installed, never sent by a server.
   - (c) Free client modding with no declared API. Effect: no fallback, no
     editor forms, and a player who joins a server with a different client
     sees broken screens.
   - Section A: under A1.10 an X4 screen sends operations, so a custom
     screen needs no new protocol tag. The options are unchanged.
5. **How does a game creator add Rust code?** Some hooks are faster and
   safer as compiled Rust in the game's own server (X3) than as Lua.
   - (a) **Recommended:** a documented host-builder API in `crpg-server`
     (F13). The game creator's crate lives outside this workspace and
     depends on the engine crates. No `deps.py` row is added, and E023's
     dynamic loading stays deferred. Effect: the game creator builds their
     own server and client binaries for each target.
   - (b) Game crates inside this workspace under a `games/` folder, each
     with a `deps.py` row. Effect: new dependency edges for every game, and
     the engine repository carries games.
   - (c) No Rust route; Lua only. Effect: every hook waits for T055, and
     heavy hooks run under script budgets.
   - Section A: under (a) the game creator's crate registers operations
     (A1.2) and hands them to the one bootstrap (A3.4), so it depends on
     `crpg-game` as well as `crpg-server`, and its build writes the
     `crpg.actions/1` document that `crpgc validate` reads (X5, F13).
6. **When does Lua (T055) arrive?** Lua is the portable, sandboxed way for
   anyone to write hooks. It ships inside a campaign and runs on Windows and
   Linux servers alike.
   - (a) Keep it in M8. Effect: tier-1 hook designs need X3 Rust until then.
   - (b) **Recommended:** right after T171's run-time parts and F14. Effect:
     game creators can write hooks without building the engine. T055 is one
     crate with an accepted spike (ADR-0005). D27e approved `mlua` for M8, so
     (b) also asks you to allow it earlier.
   - Section A: Lua handlers register operations in the same registry as
     X3 (A1.7). The timing choice is unchanged.
7. **Dice-pool rulesets (T134).** Systems like Shadowrun or World of
   Darkness count how many dice come up high. The kernel can only add dice
   (ADR-0029 K3(a)). You deferred this to M11 on 2026-11-30. Q5 makes "any
   ruleset" the founding requirement, and Shadowrun: Dragonfall is a tier-1
   kin game, though the fact pack does not state its rules.
   - (a) Keep T134 in M11. Effect: a dice-pool game cannot be built until
     then.
   - (b) **Recommended:** implement T134 with T171, using a small dice-pool
     test ruleset as its first consumer (ADR-0029 K3's rule). Effect: one
     small `crpg-rules` change, outside the S-set, ahead of M11.
8. **Which rulesets exercise T171's families?** Spec §3.3 says that two
   different rulesets stop one of them shaping the engine.
   - (a) T109 reshaped as one non-PF2e ruleset. Effect: one shape per
     family, and the risk that it fits only that ruleset.
   - (b) **Recommended:** two. `srd-lite` gains levels, classes, spell slots
     per rest and reactions (T078 pulled forward). T109 becomes a classless
     ruleset with percentile skills, action points, point-buy and perks.
     Effect: every family gets two shapes, and SP2 amends §22 #2.
9. **T171 or the editor first?** New M6 contracts wait for this ADR.
   - (a) **Recommended:** after T172's audit, the M6 GUI contracts
     (T060–T068) go ahead in parallel with T171. They are generic forms over
     schemas, and the new families appear in them as they land. Effect:
     neither waits, but T061's forms must handle the new shapes (F1 checks
     this).
   - (b) T171's data and run-time parts first, then M6. Effect: the editor
     arrives later but sees every family from the start.
   - (c) M6 first, T171 after M7. Effect: the editor is built around today's
     narrow data, which D85 Q3 warned against.
   - Section A: T171 now also waits for the F0 contracts (A0). Under (a) the
     M6 GUI contracts can run beside F0 as well.
10. **A game-creator usability gate.** ADR-0038 has H-author, where a module
    author builds the MVP. GC3 describes a game creator building a tier-1
    slice.
    - (a) **Recommended:** add an H-creator gate after F5 and F9, with the
      GC3 slice built by you or a volunteer, and an agent run of the same
      brief beside it (ADR-0038 P5: agents screen, people accept). Effect:
      one more human session.
    - (b) No new gate; H-author covers it. Effect: the game-creator persona
      has no acceptance test.
11. **Confirm three foundation placements (A2.3, A3.2, A3.1).** You decided
    "foundations first" and asked to confirm where the game bootstrap lives
    when you accept this ADR. Three choices in section A are structural:
    they decide which crate owns what, and they are costly to move later.
    - **(i) Where campaign-wide state lives.** Quest progress, campaign
      variables, the party roster and the campaign clock must outlive any one
      area. The engine's `World` today holds one area's state.
      - (a) **Recommended:** a `Campaign` object in `crpg-sim` that holds the
        area worlds and the campaign state (A2.3; the spec's own §2.4 name).
        Effect: works when two players are in two different areas; the
        quest move touches four crates in five small tasks (A2.5).
      - (b) A campaign field on the area `World` (R2 S2). Effect: cheaper
        now; the state sits in one area and must be carried on every travel,
        and two loaded areas need a redesign later.
    - **(ii) Where the game bootstrap lives**, the code that turns a
      campaign folder into a ready game for both hosts.
      - (a) **Recommended:** a new crate `crpg-game` below `crpg-server`
        (A3.2). Effect: one compile shared by the CLI, both hosts and tests,
        with no server or network code. It needs these rule changes, all
        made by F0j-1: a new `ALLOWED` row in `tools/lint/deps.py`;
        `crpg-game` and `crpg-script` in `IO_FREE_CRATES`; `crpg-game` in
        `determinism.py`'s crate list and a new named `NO_F64_CRATES` tuple
        replacing the hard-coded `crpg-sim` check, with a self-test; the root
        `AGENTS.md` ban lines naming `crpg-game`; and the manifest edges
        listed under Compatibility (one H-dep approval).
      - (b) A `game` module inside `crpg-server` (R1 P1). Effect: no new
        crate, but the server gains a `crpg-data` edge, reversing T168's "no
        `crpg-data` edge in the server", and `crpgc validate` must link the
        server and its network stack to run the same compile.
      - (c) A crate above `crpg-server` that builds hosts (R1 P2). Effect:
        the dedicated server binary must move out of `crpg-server` into a
        new binary crate.
    - **(iii) How the content digest is computed.** A save records which
      content it was made with, so a changed campaign cannot silently load an
      old save.
      - (a) **Recommended:** reuse `crpg-data`'s existing digest function
        (`asset_digest`, `crpg-data/src/package.rs:242`) over a canonical
        framing of the authoritative documents (A3.1). Effect: no new
        dependency edge.
      - (b) A direct `blake3` edge in `crpg-game` (`blake3` is already in the
        workspace lock). Effect: a streaming hasher, one more H-dep item.
    - Also decided in section A, and easy to reverse at acceptance if you
      disagree: a faction with no stated relation to another is hostile, and
      a stated disposition below 0 is hostile (A3.6; this keeps every fight
      as it is today); a save made before the digest existed is accepted and
      stamped rather than refused (A3.4); the dedicated server refuses to
      start from a save with quest progress until it can run event pages,
      unless told otherwise (F0x).

## Acceptance and evidence

Not yet run. The user accepts or amends this ADR (H-accept). Then evidence
comes in five places:
- T172's audit report;
- each follow-on contract mapping its items to G, L, X, GD and UA items;
- the GC3 slice (open question 10);
- the range table re-scored after F3, F9 and M7, each G turning S with its
  evidence;
- the section A proving tests below, each owned by the row named. Every
  numbered A item has a test that fails without it, or is listed under the
  table as review-only.

| # | Test | Proves | Row |
|---|---|---|---|
| AT1 | Every existing replay and hash golden passes byte-identical with every combat action entered as an operation; the existing host and QUIC refusal suites pass unchanged | A1.5 | F0b (sim), F0e (host) |
| AT2a | A spent `OnRest` pool is full after `rest.take`; a `match` on `CombatAction` with no wildcard has three arms | A1.6 | F0b |
| AT2b | The same over a v5 session; no new host `Intent` variant | A1.6, A1.10 | F0h |
| AT3 | Unknown id, wrong argument category, rest in an encounter and an uncontrolled actor are each refused at their step, hash unchanged; three two-fault cases report the earlier step | A1.3, L4 | F0e |
| AT4 | A handler that writes an undeclared store is refused and commits nothing | A1.4 | F0b |
| AT5 | A page `rest.take` and a player `rest.take` from one state give one authority hash | A1.7 | F0f |
| AT5b | A page whose second operation is refused applies neither; a page-called operation outside its declared set is `NotAllowedChange` | A1.7 | F0i (script), F0f (host) |
| AT6 | A record's derived stat evaluates outside an encounter; `check.roll` leaves `combat.roll` untouched; combat goldens unchanged | A1.8 | F0a |
| AT7 | An encounter whose combatants have no transform resolves operations. A regression guard: it proves R0 3.3 and very likely passes today (F-23), not A1.1 | R0 3.3 | F0b |
| AT8 | A remote v5 client and the embedded client receive equal offered operations for one seat and state | A1.10 | F0h, F0m-3 |
| AT9a | A campaign variable (and, from F0c-2d, a quest state) set in area A survives travel to B, unload of A, checkpoint and load of the `Campaign`; A's state returns on reload; hash differs from the control and repeats across runs | A2.4 | F0c-1, F0c-2d |
| AT9b | Host save and load with the campaign section, one loaded area, keep the variable and the quest | A2.3, A2.5 | F0f |
| AT9c | A controlled entity travels on the host and the same seat still controls it under its new `EntityId` | A2.4 | F11 |
| AT10 | A campaign with no campaign-scope state keeps every golden, save and authority hash byte-identical | A2.5 | F0c-1, F0f |
| AT11 | An unclassified `World` or campaign field fails to build | A2.6 | F0c-1 |
| AT12a | `crpg_data::validate` refuses an unsupported trigger, an unsupported node, an unknown action id, a death page with no subject and a two-area encounter, each at its position; warns `not_executed` for a placement `/model` override and a `Graph` declaration; the `crpg-script` pin test passes | A3.8, A2.2 | F0q |
| AT12b | `crpgc validate` refuses an unknown operation id and a page that sets a `Graph` variable, at their positions | A3.8, A2.2 | F0n |
| AT12c | Host start refuses the AT12a and AT12b campaigns with the same codes | A3.8 | F0l |
| AT13 | Two compiles of one document set are equal; a one-byte change in an authoritative document moves the digest; a locale change does not | A3.1 | F0j-1 |
| AT14 | No relations: byte-identical to today; one relation pair set to `disposition >= 0` stops two factions opposing in the sim and the AI; same-named factions stay two sides | A3.6 | F0r, F0l |
| AT15 | Save, restore, attach and continue equals an uninterrupted run; without `attach` the first operation is refused; `attach` with an edited authoritative document is refused and with an edited locale accepted; a save with no digest attaches and is stamped | A3.4 | F0l |
| AT16 | `game_parity`: embedded and dedicated hostings end with one authority hash, quest state and page runs; the three controls fail; the `crpg-godot` half matches its per-target golden (H-golden) | A3.9 | F0l, F0m-1 |
| AT17 | `deps.py` self-tests fail when `crpg-game` names a crate outside its row or an I/O crate; a `determinism.py` self-test fails on an `f64` in `crpg-game` | A3.2 | F0j-1 |
| AT18 | An operation id with a space, with no dot, with an upper-case letter, or of 65 bytes is refused before lookup | A1.1 | F0b |
| AT19 | Each registry construction fault (duplicate id, handler without signature, signature without handler, game id in an engine namespace) refuses with its own error | A1.2 | F0b |
| AT20 | A `match` with no wildcard over the host `Intent` and the v5 intent body lists exactly A1.9's controls and one operation variant | A1.9, A0(b) | F0e, F0g |
| AT21 | A `var.set` writing an `Int` to a `Bool` variable is refused and commits nothing | A2.2 | F4 |
| AT22 | The walker's refusal cases pass in `crpg-persist` (test classifier) and in `crpg-testkit` (real classifier); no walker remains in `crpg-godot` or `crpg-cli` | A3.3 | F0k, F0m-1, F0n |
| AT23 | Two seat plans over one campaign give two different grant sets; no `players` gives today's grants; no host reads a runtime id file | A3.5 | F0p, F0l |
| AT24 | A single-player host saved, restored and attached keeps its preset; both hostings pace one real-time AI turn identically under one manual clock | A3.7 | F0l, F0m-2 |
| AT25 | A test crate registers an operation through the host builder; it runs over v5 with no engine edit; its `crpg.actions/1` lets `crpgc validate` accept a page that calls it | X3, X5 | F13 |
| AT26 | An operation that stages an area change and a campaign-variable change and then fails the declared-change check leaves both byte-identical | A2.3 | F0c-1 |
| AT27 | A hidden creature's name, side and target offer are absent from the seat's bytes; an operation offered a tick ago and illegal now is refused | A1.10 | F0h |
| AT28 | An operation registered only in the test registry and a test-declared replicated campaign variable reach a seat over v5 with no `crpg-net` change | A1.10 | F0h |
| AT29 | A placed creature with a `/stats/health` override fights with it; a `/faction` override changes its side; a `/model` override compiles with a `not_executed` warning | A3.1 | F0j-1 |
| AT30 | Two campaigns differing only in `entry` start in different areas | A3.4 | F0l |
| AT31 | Before F0l, the dedicated binary refuses a save with quest progress and reports `pages=unbound`; with `--unbound-pages` it starts | F0x (R1.2) | F0x |
| AT32 | A v5 preview answer equals the sim preview for the same state and journals nothing | A1.10 | F0h |

Items proven by review only: A0(a) and GD12 (T172 and each contract
review); A2.7 (a contract that adds a store amends A2.7).

## Supersession and corrections

None at filing. Once accepted, this ADR amends ADR-0029 K5 and U2, U4, U8
and U10 (UA1–UA5 if open question 4 is (b)), and ADR-0038 P3, I2, C5 and K3
(SP9). Each of those ADRs carries a forward pointer.

Section A, added before acceptance (2026-12-06), from R0, R1 and R2
(`docs/reviews/architecture-2026-12/`):
- Within this ADR: X2's "the World" is read as A2's scopes; GD10's counter
  is the campaign clock; F4 holds variables in campaign and area scope, not
  as World state; F2–F5, F7, F9, F10, F11 and F13 depend on F0 rows.
- R0 finding 2.1's custom-state store is narrowed by A2.7. R0 3.2 is
  adopted as GD12 (revision 2). R0 2.3 (a `custom` document kind) is
  deferred: medium priority after A1 and A2, and not needed by tier 1. R0's
  other remedies (2.2, 2.4, 3.1, 3.3, 3.5, 3.6, 3.7 and the §6 proofs) are
  adopted as A1–A3, the S and F0d rows and the AT tests.
- R2 S2's placement of campaign state as a field of the area `World` is not
  adopted; A2.3 uses spec §2.4's `Campaign` object. R2 S1, S3, S4 and S6 are
  adopted as A1, A2.7, A1.8 and A1.10.
- R1's recommended P1 is not adopted; A3.2 places the bootstrap below the
  server (open question 11). R1's step list B0–B9 maps onto F0d-1, F0d-2
  and F0j-1 to F0o; R1.2's interim guard is F0x.
- R3 (revision 2): its three highs are A3.1 (overrides), A3.4 (entry) and
  A3.8 with F0q (validation); its contradictions C1–C9 are corrected in the
  Context lists, X3, X5, L1, RT2 and rows 4.1, 4.5, 5.5, 10.4, 10.7, A.4 and
  A.8 (C10 and C11 need no change); its O5 and F12 are row A.10 and v5's
  preview; F5 is F22; F13 is F0o.
- R5 (revision 2): S0a, S0b, S1, F0d-1, F0d-2 and its F0d-4 (here F0d-3)
  are adopted as rows; the rest stay R5's recommendations (Follow-on
  contracts, "Order rules").
- Spec §2.4's message queue on the `Campaign` object is deferred (SP10).
- Once accepted, ADR-0033 needs a forward pointer: A1.10 supersedes its "no
  options message now" for v5, and A3.1 does its unnumbered spec-assembly
  hoist. T168's "a restored host is unbound; the embedding rebinds" is met by
  A3.4's `attach`. Spec §2.4's `Campaign` object is realised by A2.3, with
  the change SP10 states.

### Revision 2 (2026-12-06): where each review finding is addressed

Findings of `docs/reviews/architecture-2026-12/ADR-0039-A-review.md`:
- F-01 quest move: A2.5 ("The quest move", five ordered one-crate steps,
  shape pins authorised, goldens listed, may be empty); rows F0c-1, F0c-2a–d,
  F0f; F0i and F0f depend on the move's script step; Compatibility.
- F-02 seat plan source: A3.5 (`Campaign.players`, default, precedence with
  the roster); row F0p; AT23.
- F-03 R3's three highs: A3.1 (overrides applied; entry held), A3.4 (`start`
  reads `Campaign.entry`), A3.8 (executable set in `crpg-data`, pin test,
  `crpgc validate` named, no `crpgc check`); rows F0q, F0n; rows 10.1, 15.2,
  A.9; AT12a–c, AT29, AT30.
- F-04 persist edge: A3.3 (payload-neutral walker, caller's classifier, own
  `WalkError`, no `crpg-persist -> crpg-data` edge); Compatibility (every new
  manifest edge as one H-dep ask); Alternatives.
- F-05 page atomicity: A1.7 (steps 1–6 on the staged page, one commit, the
  extended guard), A1.4; AT5b.
- F-06 determinism lint: A3.2 ("Determinism rules": `NO_F64_CRATES` tuple,
  self-test, how later crates join; "Root rules"); row F0j-1; AT17.
- F-07 A1.10 overclaim and disclosure: A1.10 (declared facts; "What still
  needs a version", v6 for item state; "Disclosure"; advisory offers; odds
  preview), A1.3; rows F0g, F0h (H-filter), A.10, F5, F9; AT27, AT28, AT32.
- F-08 campaign journal: A2.3 ("Journal", "Capture", "Atomicity"), A1.6
  (bounded `HistoryEvent::Operation` payload); AT26.
- F-09 travel mints an id: A2.1 (roster keyed by placement id), A2.4 (new id
  returned, grants re-keyed); row F11; AT9c.
- F-10 AT ownership: AT2a/2b, AT5/5b, AT9a–c, AT12a–c split by owner row.
- F-11 `World`/`Graph` scopes: A2.2 (refuse at use, warn on declaration, no
  new meaning for `World`); Alternatives.
- F-12 hostility: A3.6 (absent means hostile, `disposition < 0`, symmetric
  pairwise predicate in sim and AI); row F0r; AT14.
- F-13 interpreter lending: A3.4 ("The interpreter": a per-host build from
  the compiled page set; `bind_event_pages` unchanged); row F0j-2;
  Alternatives.
- F-14 digest: A3.1 ("The digest": authoritative kinds only,
  `crpg_data::asset_digest`, no `blake3` edge), A3.4 (new header form,
  missing-digest rule); AT13, AT15; open question 11 (iii).
- F-15 untested items: AT18–AT32 and the review-only list under the table.
- F-16 F0 dependency edges: Follow-on contracts ("Order rules"; F0j split
  into F0j-1/F0j-2 with F0b; F0n on F0j-2; F0g on F0j-1; F0i on F0c-2b; F0l
  after F0e in the server chain, so no "whichever lands second"; F0m split
  into F0m-1, F0m-2, F0m-3; F0n deletes the CLI walker and spec copy). The
  graph was checked for cycles by script.
- F-17 R3 rows and Context: Context ("Half closed", "Still narrow"), X3, X5,
  L1, RT2, rows 4.1, 4.5, 5.5, 10.4, 10.7, A.4, A.8, new row A.10; RT5
  recomputed; RT6 (f).
- F-18 dedicated-server guard: row F0x; AT31; open question 11.
- F-19 R0 3.2: GD12; Supersession (R0 3.2 and 2.3 corrected); RT6 (c).
- F-20 step 8: A1.3 (steps 1–7 refuse; publication faults are host faults).
- F-21 v1–v4 precedence: A1.5 (codes and precedence kept); AT1.
- F-22 wording: GD10 ("campaign-scope counter"), A2.1 (no calendar), rows
  3.3, 3.9, A.7.
- F-23 AT7: AT7 reworded as a regression guard proving R0 3.3.
- F-24 AT16 golden: A3.9 (per-target golden, H-golden, targets where
  `crpg-godot` builds tests); AT16.
- F-25 spec and open question: SP10 (§2.4); open question 11.
- F-26 F0d off the critical path: Follow-on contracts ("Order rules", third
  bullet).
- F-27 `crpg-game` row: A3.2 (`{core, data, rules, sim, script}`, no
  `crpg-nav`; the host bakes nav at `attach`).
- F-28 `crpg-game` tests: A3.2 ("Tests"); row F0j-1.

Also absorbed: the review's "R3 findings the ADR should absorb" table (every
row above or under R3 in this section; R3's low items F15–F17 and O7, O9,
O10, O11, O13 are `not_executed` warnings or errors in A3.8 and F0q), and
its "Check by check" point (1) through AT20 for A0(b). R5's rows are listed
under R5 above.

## Agent log

- 2026-12-06 (UTC) · claude-code/opus-5.5 (architect) + T170 · Filed the product-scope ADR as Proposed from D85 and the T169 fact pack, after checking the engine's state at `53cf475`. It gives a tiered range table across seven layers, the three-layer test, the extension route, the game-creator persona, tier-2 guards, an ordered follow-on list and ten open questions, so that T171, T172 and the held M6 contracts have one scope to cite.
- 2026-12-06 (UTC) · claude-code (architect, Opus 5.5) + D86-pre foundations first · Added section A (one operation path, state scopes, one game bootstrap below `crpg-server`), the F0 follow-on rows and the AT proving tests from the architecture reviews R0–R2, because the user decided these come before any T171 contract so that each new mechanic becomes an operation and scoped state rather than new closed variants.
- 2026-12-06 (UTC) · claude-code/opus-5.5 (architect) + T170 revision 2 · Fixed every finding of the section A review (F-01 to F-28), absorbed R3's three highs and its contradictions and folded R5's split rows, so that each F0 contract can be written from this text without a wrong or unbuildable item: the quest move is five one-crate steps, the seat plan has a data field, pages stay atomic, the walker adds no edge, and every A item has a test or is marked review-only.
