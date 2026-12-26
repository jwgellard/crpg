# T216 draft contract — `create ruleset` without `from` (`crpg-edit`)

> Draft by opencode-go/mimo-v2.6-pro (T216-draft, slot 4) at base `mgr/session-149-batch`.
> A Claude architect turns this into the real contract. Claims about current code cite
> `file:line`. Uncertainties are flagged inline and collected under **Open questions**.

## Task

Extend the `ruleset` `create` recipe (`crates/crpg-edit/src/intent/recipes.rs:1497`) so
`from` is optional: without `from` it writes a **minimal valid ruleset** — the smallest
document set that loads and passes `validate` with no diagnostic — so an author can
start a new game system without cloning one. Basis: `tasks/BACKLOG.md:516` (T216,
F1-01); `docs/reviews/F1-m6-contract-audit.md:167` ("no blank/new ruleset recipe"; the
author "must start by cloning an existing ruleset or hand-write JSON"); T103 B-K9
(`tasks/T103.md:910-918`) and Reading 16 (`tasks/T103.md:254-266`, user-decided 2026-12-02:
`from` copies rules already in the campaign; the engine's rule library stays with T110).
One crate: `crpg-edit`. GC3 (`docs/adr/0039-crpg-range-and-scope.md:382-398`) wants a game
on a ruleset "neither PF2e nor `minimal-d6`" — a blank recipe is step 0; SP9 (`:536-539`)
routes new recipes to C5.

## Parts

One part, `crpg-edit`: the no-`from` branch of `compile_ruleset` plus tests. `crpg-data`
is cited as *authority* (what "valid" means), not edited.

## Readings

- `docs/reviews/F1-m6-contract-audit.md:167` (F1-01), `:94`, `:134`, `:265`;
  `docs/adr/0039-crpg-range-and-scope.md:536-539` (SP9), `:382-398` (GC3).
- `tasks/T103.md:910-918` (B-K9), `:254-266` (Reading 16), `:695-704` (B-ID), `:1505-1517`.
- `crates/crpg-edit/src/intent/recipes.rs`: `ruleset` recipe `:1497-1680`; `compile_plain`
  `:708-825` (build-from-defaults shape: `outcome-table` `:779-795`, `effect` `:796-814`);
  `takes` `:532-550`; `compile_create` `:580-627`; `pick_slug` `:632-679`; `draw` `:160-181`;
  `the_one` `:335-361`; `free_key` `:297-306`; `Stager::finish` `:481-510`; `edit_error`
  `:112-123`; `handle_reused` `:126-134`. `crates/crpg-edit/AGENTS.md` (invariants 6/8/11,
  the `create`-recipe trap, the new-kind rule).
- The ruleset document is **not** in `types.rs` (`grep Ruleset crates/crpg-data/src/types.rs`
  → no match): it is `crates/crpg-data/src/combat.rs:370`, tag `crpg.ruleset/2` at
  `crates/crpg-data/src/document.rs:560-562`; companions `Ability` `combat.rs:649-705`,
  `OutcomeTable` `combat.rs:741-757`. Validation authority: `validate_combat_local`
  `combat.rs:1612-1688` (ruleset `:1617-1688`, ability `:1690-1753`),
  `validate_ruleset_kernel` `:1440-1552`, `validate_ruleset_movement` `:1386-1437`, semantic
  `walk_combat` `crates/crpg-data/src/validation.rs:717-948`, codes `:190-194`.
- Smallest ruleset (searched `glob **/rulesets/*.json`; no `content/` directory exists):
  `crates/crpg-data/tests/fixtures/migration_v1/campaign/rulesets/migrated.json` (548 bytes:
  2 stats `hp`+`pow`, 1 attribute, 1 pool, 1 ability, `version` `0.1.0`). Library
  `rulesets/minimal-d6/{ruleset,strike,roll_under}.json` (`ruleset.json:21` is `crpg.ruleset/1`,
  matching Reading 16); current shape `campaigns/fixtures/combat_srd/rulesets/srd-lite.json:31`.
  Form: `tasks/T185.md:41-815` headings, shortened.

## Interface

`create` keeps its member list (`recipes.rs:547`): `kind`, `as`, `slug`, `name`, `from`,
`set`, W1 order. `from` becomes optional. No new member, opcode or plan-codec change
(`from` is already optional in `crates/crpg-edit/src/plan.rs:596`).

| | with `from` (unchanged, B-K9) | without `from` (T216) |
|---|---|---|
| accepts | `as`, `slug`, `name`, `from`, `set` | `as`, `slug`, `name`, `set` |
| refuses | missing `from` — **deleted**; unresolvable `from` `unknown_ref`; wrong-kind `from` `wrong_ref_kind`; `from` not a ruleset document `bad_value` (`recipes.rs:1510-1521`) | nothing new: same `unknown_kind`/`unknown_field`/`bad_value`/`handle_reused`/`ids_exhausted` |
| writes | source ruleset + listed abilities, tables, effects (`recipes.rs:1531-1678`) | exactly three documents (B1–B4) |
| ids (B-ID) | `[ruleset]`, then per copied ability, table, effect (`tasks/T103.md:700-703`) | `[ruleset, pool, ability, table]` (B6) |
| handle | `as` binds the ruleset only (`recipes.rs:679`) | same |

Any other member (`rules`, `parent`, `with`, `text`, …) is `unknown_field` at
`/ops/<i>/<member>` in both modes (`recipes.rs:595-608`).

## Behaviour

1. **B1 — the minimal set is three documents.** Without `from`, `create ruleset` creates
   `rulesets/<slug>.json` (`crpg.ruleset/2`), `abilities/<ability slug>.json`
   (`crpg.ability/2`), `outcome_tables/<table slug>.json` (`crpg.outcome-table/1`), each
   at its current tag with `_note` absent (`recipes.rs:4`). No effect document. Why
   three: `ruleset.abilities` is nonempty at read time (`crates/crpg-data/src/combat.rs:1665-1667`),
   each listed id must resolve to an `Ability` or `validate` reports `dangling_reference`,
   and the ability must carry a resolving `outcome_table` id (`combat.rs:668`). `effect`
   is optional (`combat.rs:678-681`) and is not created.
2. **B2 — exact ruleset bytes.** Input `create ruleset as r slug my-rules name "My Rules"`
   with `fresh(100)`; ids are `id(n) = Ulid::from_u128(n)`
   (`crates/crpg-edit/tests/support/mod.rs:95-97`). `rulesets/my-rules.json` is exactly
   (canonical JSON: 2 spaces, sorted keys, one LF):

```json
{
  "abilities": [
    "00000000000000000000000036"
  ],
  "attributes": [
    "attribute"
  ],
  "health_stat": "health",
  "id": "00000000000000000000000034",
  "name": "ruleset.my-rules",
  "package": "my-rules",
  "pools": [
    {
      "id": "00000000000000000000000035",
      "max": 1,
      "refresh": {
        "type": "on_turn_start"
      }
    }
  ],
  "schema": "crpg.ruleset/2",
  "slug": "my-rules",
  "stats": [
    {
      "kind": "int",
      "name": "health"
    },
    {
      "kind": "int",
      "name": "attribute"
    }
  ],
  "version": "0.1.0"
}
```

   Member by member: `id` = first drawn id (B6), caller-supplied (`crpg-edit/AGENTS.md`
   invariant 8). `slug` = `pick_slug` as today (`recipes.rs:632-679`). `name` = locale key
   `ruleset.<slug>` (`free_key`, `recipes.rs:297-306`), text `name` else the slug (`display`,
   `recipes.rs:682-684`). `package` = the slug parsed as `PackageId` (`recipes.rs:1522-1529`),
   as B-K9 does; unparseable is `bad_value` at `/slug`. `version` = `0.1.0`, every fixture's
   choice (`rulesets/minimal-d6/ruleset.json:41`, `migrated.json:31`, `srd-lite.json:55`; Q7).
   `stats` = exactly two `int` declarations, health first (smallest fixture's order,
   `migrated.json:21-30`); neutrality: both names restate the required schema concepts
   (`health_stat` `combat.rs:390`, `attributes` `:392`) rather than any game's vocabulary —
   no d20, no "hp", no might/guile/resolve — and two is the minimum (`stats` nonempty
   `combat.rs:1621`, `attributes` nonempty/declared/non-health `:1636-1652`, `health_stat` a
   non-derived `int` `:1484-1492`; Q1). `health_stat` = `health` (`combat.rs:1633-1635`).
   `attributes` = `["attribute"]` (unique, `int`: `combat.rs:1636-1652`, `:1493-1499`).
   `pools` = one template `{id, max: 1, refresh: {type: on_turn_start}}` (nonempty, unique
   ids `combat.rs:1653-1660`; `max: 1` so `1 <= cost <= pools[0].max`
   `crates/crpg-data/src/validation.rs:907-930`; `on_turn_start` is `migrated.json:8` and
   presumes no real time — absent `round_ticks` is turn-based only `combat.rs:399-401`; Q6).
   `abilities` = the companion ability's id (B3). Optional members (`round_ticks`,
   `initiative`, `creature_persistence`, `late_join`, `effects_on_exit`, `movement`, `preview`)
   absent — optional-missing and neutral (`combat.rs:399-419`), leaving the movement and
   real-time rules vacuous (`combat.rs:1390-1391`, `:1674-1676`).
3. **B3 — exact ability bytes.** `abilities/my-rules-ability.json` is exactly:

```json
{
  "allow_self_target": false,
  "attribute": "attribute",
  "cost": 1,
  "damage": [
    {
      "amount": 0,
      "outcome": {
        "type": "success"
      }
    }
  ],
  "defense": {
    "type": "actor_attribute"
  },
  "dice": "1d1",
  "ends_turn": true,
  "extra_costs": [],
  "id": "00000000000000000000000036",
  "name": "ability.my-rules-ability",
  "outcome_table": "00000000000000000000000037",
  "requires_target": true,
  "schema": "crpg.ability/2",
  "slug": "my-rules-ability"
}
```

   Required members only; optional ones (`_note`, `effect`, `natural_die`, `recovery_ticks`,
   `repeats_in_real_time`, `bonus_stats`, `range`) absent. `dice` `1d1` parses (`count "d"
   sides`, sides `1..=1_000_000`, `crates/crpg-rules/src/dice.rs:275-328`) and rolls a
   constant — no die shape; data only checks 1..=128 bytes (`combat.rs:1694-1697`); fixtures'
   `2d6` (`rulesets/minimal-d6/strike.json:19`) presumes a d6 (Q2). `attribute` `attribute`
   ∈ `attributes` (`validation.rs:769-785` `unknown_stat`; nonempty `combat.rs:1698`).
   `damage` one entry `{amount: 0, outcome: success}` — nonempty, unique outcomes
   (`combat.rs:1701-1716`); zero is the neutral damage (Q5). `defense` `{"type":
   actor_attribute}` and `ends_turn` `true` are exactly the `crpg.ability/1 -> 2` migration
   defaults (`crates/crpg-data/AGENTS.md` T017a: `extra_costs: []`, `ends_turn: true`,
   `effect: None`, `defense: ActorAttribute`, `natural_die: None`), so a blank ability has a
   migrated one's shape (Q5). `cost: 1`, `extra_costs: []` — must spend something
   (`combat.rs:1722-1726`) within `pools[0].max` (`validation.rs:907-930`).
   `requires_target: true`, `allow_self_target: false` — `strike.json:23`, `:3` parity,
   already runnable through `crpg-sim`/`crpg-game` (Q5).
4. **B4 — exact outcome-table bytes.** `outcome_tables/my-rules-outcome-table.json` is
   exactly the `outcome-table` recipe's default (`recipes.rs:779-795`; B-K8 pinned at
   `tasks/T103.md:905-907`):

```json
{
  "bands": [
    {
      "min_margin": -9223372036854775808,
      "outcome": {
        "type": "success"
      }
    },
    {
      "min_margin": 1,
      "outcome": {
        "type": "failure"
      }
    }
  ],
  "id": "00000000000000000000000037",
  "name": "outcome_table.my-rules-outcome-table",
  "natural_rules": [],
  "schema": "crpg.outcome-table/1",
  "slug": "my-rules-outcome-table"
}
```

5. **B5 — names, keys, texts.** Child slugs `<ruleset slug>-ability` and
   `<ruleset slug>-outcome-table`, made free per kind by `pick_slug`'s `-2`, `-3`, …
   (`recipes.rs:672-677`) — the copy's `<new>-<source>` shape (`recipes.rs:1612`, `:1637`)
   with neutral stand-ins, so two blank rulesets never collide (Q3). Locale writes in key
   order (`Stager::finish`, `recipes.rs:489-492`): `ability.my-rules-ability`,
   `outcome_table.my-rules-outcome-table`, `ruleset.my-rules` (`free_key` words as
   `recipes.rs:1591`, `:1613`, `:1638`). Texts: ruleset's `name` else slug (`display`,
   `recipes.rs:682-684`); each child's its own slug (the copy's no-source fallback
   `recipes.rs:1586-1588`) — the recipe invents no prose (Q8).
6. **B6 — ids and handles.** `draw(ctx, fresh, 4)` (`recipes.rs:160-181`) in first-use
   order: ruleset id, pool-template id (first used inside the ruleset document), ability
   id, table id — extending B-ID's `ruleset [ruleset]` (`tasks/T103.md:700-703`) as
   `effect [effect, modifier]` draws its inline child (`tasks/T103.md:700`,
   `recipes.rs:732`; Q4). No other id invented or copied. Too few ids: `ids_exhausted`
   at `/ops/<i>` (`recipes.rs:170-177`). `as` binds the ruleset id only
   (`handles_of(create, id, &[])`, `recipes.rs:679`); children have slugs, no handles
   (Reading 17, `tasks/T103.md:267-271`). A clashing caller id is refused by the shared
   structural check (`crates/crpg-data/src/loader.rs:405`; `error.rs:54`, `:136-137`) as
   `edit` at `/ops/<i>` (`recipes.rs:112-123`) — as for every recipe today (Q9).
7. **B7 — `set`.** `set` entries run last, against the ruleset object only (`finish` ->
   `apply_sets`, `recipes.rs:481-510`, `:458-478`), failure pointer rewritten to
   `/ops/<i>/set/<escape(key)>…` (`recipes.rs:513-515`). The children are unreachable
   from `set`; a later `create ability` edits them (it copies the ruleset's first listed
   ability — the one just created).
8. **B8 — "valid" means these rules, met by the three documents.**
   - Read time, ruleset (`crates/crpg-data/src/combat.rs:1617-1688`): slug/name `:1618`; stats nonempty `:1621`; stat names nonempty/unique `:1624-1632`; health_stat declared `:1633`; attributes nonempty/declared/non-health/unique `:1636-1652`; pools nonempty/unique/nonzero OnTick `:1653-1664`; abilities nonempty/unique `:1665-1673`; round_ticks nonzero `:1674-1676`; kernel `:1677` (health_stat non-derived `int` `:1484-1492`, attributes `int` `:1493-1499`, derived rules vacuous `:1500-1532`); movement vacuous `:1678` (`:1390-1391`); preview vacuous `:1679-1687`.
   - Read time, ability (`combat.rs:1690-1753`): slug/name `:1691`; dice bytes `:1694-1697`; attribute nonempty `:1698`; damage nonempty/unique `:1701-1716`; extra amounts ≥ 1 `:1717-1721`; spend nonzero `:1722-1726`; defense stat nonempty `:1727-1733`; recovery_ticks `:1734-1736`; bonus_stats `:1737-1743`.
   - Read time, table (`combat.rs` OutcomeTable arm, T016a): bands nonempty, first `i64::MIN`, strictly increasing, naturals bounded — B4 satisfies all.
   - Semantic (`crates/crpg-data/src/validation.rs:717-948`): `abilities` ids and the ability's `outcome_table` resolve (generic references; `x-ref-kinds` `combat.rs:397`, `:667`); `attribute` ∈ `attributes` `validation.rs:769-785`; `defense` actor-attribute, no stat check `:786-815`; no bonus stats `:816-847`; no effect `:848-873`; no real-time warning `:874-893`; no range warning `:894-906`; cost nonzero and within `pools[0].max` `:907-930`; `extra_costs` empty `:931-948`. Net: zero diagnostics, warnings included.
   - **Companions: one ability and one table required; effect not required.**
9. **B9 — to run.** `validate_runnable` (`crates/crpg-data/src/runnable.rs:450`) adds no
   ruleset obligation: its error is campaign-level (`missing_seat_plan` `:464-474` —
   needs `players` or an entry-area encounter) and its `crpg.ruleset` rows are warnings
   (`runnable.rs:195-210`). `crpg-game`'s `compile` (`crates/crpg-game/src/compile.rs:85-118`)
   refuses on any `Error` from `validate` + `validate_runnable` (`:100-107`), then on
   entry/override/page checks (`:109-118`) naming no ruleset member. The three-document
   set is exactly what the ruleset needs; making the *campaign* runnable is unchanged
   work (encounter, creatures, entry). No member added for runnability.
10. **B10 — the campaign is untouched.** The manifest has no ruleset reference at all
    (`crates/crpg-data/src/document.rs:17-45`): the new ruleset is **only added**, no
    reference rewritten. Consequence to pin (existing `the_one`, `recipes.rs:335-361`):
    with two rulesets, every recipe taking no `rules` (`pick_ruleset`,
    `recipes.rs:698-704`) refuses `ambiguous_ref` at `/ops/<i>/rules`.
11. **B11 — `from` unchanged.** With `from` present the copy path (`recipes.rs:1510-1679`)
    runs exactly as B-K9 (`tasks/T103.md:910-918`), id order included. The deleted
    refusal is only "missing `from`" (`recipes.rs:1510-1512`, `needs` `:933-940`).
12. **B12 — receipt and undo.** One `apply_ops` = one `apply_batch` = one undo entry
    (`crpg-edit/AGENTS.md` invariant 11); undo/redo restore `canonical_files()` byte for
    byte (invariant 3); any refusal stages nothing (invariant 1). Receipts carry only
    `crpg_data::validate` findings (invariant 7) — for the minimal set: none.

## Tests

`crates/crpg-edit/tests/intent_recipes.rs` unless named; fixture stage `combat_basic`
(`:168-169`), `fresh(100)`. Each fails if its behaviour is wrong.

- `ruleset_without_from_writes_the_minimal_set` (B1–B4) — `create ruleset as r slug my-rules name "My Rules"` (no `from`) → exactly `["abilities/my-rules-ability.json", "outcome_tables/my-rules-outcome-table.json", "rulesets/my-rules.json"]`, each document equal to the B2/B3/B4 bytes member for member at tags `crpg.ruleset/2`, `crpg.ability/2`, `crpg.outcome-table/1`.
- `ruleset_without_from_default_names` (B5) — `create ruleset` alone → slug `ruleset`, keys `ruleset.ruleset`/`ability.ruleset-ability`/`outcome_table.ruleset-outcome-table`, texts = the slugs, locale writes in key order.
- `ruleset_without_from_ids_and_handle` (B6) — `fresh(100)`: `r` → `id(100)`, pool `id(101)`, ability `id(102)`, table `id(103)`, no other id anywhere; `fresh(3)` → `OpCode::IdsExhausted` at `/ops/0`.
- `ruleset_without_from_set_applies_to_the_ruleset` (B7) — `create ruleset slug my-rules set {"/version": "0.2.0"}` → `version` `0.2.0`; a bad `set` reports at `/ops/0/set/~1version`.
- `ruleset_without_from_is_validate_clean` (B8) — after apply `receipt.receipt.diagnostics` empty and `validate` empty; remove the ability file in a copy → `dangling_reference` at `rulesets/my-rules.json/abilities/0`.
- `ruleset_without_from_needs_the_companion_set` (B8) — the set minus the table → `dangling_reference` at `abilities/my-rules-ability.json/outcome_table`; the ruleset file alone still *reads* (local invariants only).
- `ruleset_second_makes_the_one_ruleset_ambiguous` (B10) — after a from-less create on the ruleset fixture, `create encounter … with [placement:hero-spawn]` (no `rules`) → `OpCode::AmbiguousRef` at `/ops/0/rules`, `the campaign has 2 rulesets` (`recipes.rs:353-359`).
- `ruleset_from_still_copies` (B11) — existing block `:932-980` kept unchanged as the regression.
- `ruleset_without_from_is_one_undo_entry` (B12; `tests/command_sequences.rs` or the history suite) — apply, `undo` → `canonical_files()` equals the before map; `redo` → the after map; `undo_depth()` +1.
- `ruleset_arguments_side_by_side` (Interface table) — `kind=ruleset rules @x` → `unknown_field` `/ops/0/rules`; `as` twice → `handle_reused` `/ops/0/as`; `slug "My Rules"` or taken slug → `bad_value` `/ops/0/slug`; unresolvable `from` → `unknown_ref` `/ops/0/from`; `from creature:hero` → `wrong_ref_kind` `/ops/0/from`.
- `ruleset_clashing_id_is_refused` (B6/Q9) — `fresh` yielding `id(18)` (fixture ruleset id) → `OpCode::Edit` at `/ops/0`, message containing `duplicate id`.

## Owns

One crate, `crpg-edit`: `crates/crpg-edit/src/intent/recipes.rs` (the `compile_ruleset`
no-`from` branch and helpers; `takes` at `:547` **not** changed — `from` stays
accepted); `crates/crpg-edit/tests/intent_recipes.rs` (the changed expectation below +
new tests) and `tests/command_sequences.rs` (or the history suite) for the undo test;
`crates/crpg-edit/AGENTS.md` and `docs/architecture/crpg-edit.md` extended (never
rewritten) with one signed entry each.

**Existing expectation that changes — exactly one:**
- `crates/crpg-edit/tests/intent_recipes.rs:982-986` — today `create ruleset` without
  `from` is refused `BadValue`, `/ops/0/from`, `create needs from`. New expectation: the
  operation **succeeds**; the refusal case moves to a kind that still requires its
  member (e.g. `create ability` with no usable `rules`), and `:987-991` (non-ruleset
  `from`) is kept as is. Nothing weakened: the same assertion style pins the success
  path (`ruleset_without_from_writes_the_minimal_set`).
Unchanged and confirmed: `plan_codec.rs:547-548`, `intent_recipes.rs:932-980`, `:1228-1340`.

## Errors

| condition | code | pointer | source |
|---|---|---|---|
| missing `from` | ~~`bad_value`~~ **deleted** | `/ops/<i>/from` | `recipes.rs:1510-1512` |
| `from` unresolvable | `unknown_ref` | `/ops/<i>/from` | `recipes.rs:1513`, `:184-195` |
| `from` wrong kind | `wrong_ref_kind` | `/ops/<i>/from` | `recipes.rs:1513`, `:198-214` |
| `from` resolves, not a ruleset document | `bad_value` | `/ops/<i>/from` | `recipes.rs:1514-1521` |
| slug not a short name / taken | `bad_value` | `/ops/<i>/slug` | `recipes.rs:646-665` |
| slug not a package name | `bad_value` | `/ops/<i>/slug` | `recipes.rs:1522-1529` |
| unknown kind | `unknown_kind` | `/ops/<i>/kind` | `recipes.rs:585-593` |
| member not in `takes` | `unknown_field` | `/ops/<i>/<member>` | `recipes.rs:595-608` |
| `as` reused / not a short name | `handle_reused` / `bad_value` | `/ops/<i>/as` | `recipes.rs:126-157` |
| too few new ids | `ids_exhausted` | `/ops/<i>` | `recipes.rs:160-181` |
| clashing new id (Q9) | `edit` | `/ops/<i>` | `recipes.rs:112-123`, `crates/crpg-data/src/loader.rs:405` |
| `set` failure | `edit` or the `set` code | `/ops/<i>/set/<key>…` | `recipes.rs:458-478`, `:513-515` |
| >1024 commands | `too_large` | `/ops/<i>` | `recipes.rs:494-505` |

## What must not change

- The `from` copy path and outputs byte for byte (B-K9; `intent_recipes.rs:932-980`,
  `:1228-1340`).
- `takes` (`recipes.rs:547`), `KINDS`/`KIND_HINT` (`:45`, `:50`): no new member or kind.
- Plan codec and plan schema (`plan.rs:596`; `crates/crpg-cli/schemas/plan.schema.json:162-165`:
  `op_create` requires only `op` + `kind`).
- `crpg-data` untouched; recipes write current tags (`crates/crpg-data/src/document.rs:560-568`)
  and never migrate (Reading 16, `tasks/T103.md:262-266`).
- Caller-supplied ids only (invariant 8); no clock, no RNG; no existing test weakened.

## Definition of done

Pinned toolchain, default features, normal test profile, Windows/MSVC and Linux/GNU
(root `AGENTS.md` gates plus the crate's):

```text
cargo fmt --all
cargo clippy -p crpg-edit --all-targets -- -D warnings
cargo test -p crpg-edit
python tools/lint/deps.py
python tools/lint/determinism.py
python -m unittest discover -s tools/lint -p "test_*.py"
```

plus the focused `crates/crpg-edit/AGENTS.md` verification block (`--locked` suites).
Each of B1–B12 has a named test above that fails if the code is wrong.

## Out of scope

Code in any other crate; any `tasks/`, ADR or `crates/crpg-cli` edit; T110's "hand in
other rule sets" (Reading 16 kept it out); a `crpgc new ruleset` scaffold (T059c `new`
kinds unchanged, `crates/crpg-cli/src/main.rs:167-174`); GUI work; migration of
anything; new `create` members.

## Manager edits this contract implies (not made here)

- `tasks/T103.md` — B-K9 (`:910-918`) becomes "from optional; without it write the
  minimal set of B1–B5"; Reading 16 (`:254-266`) gains one sentence (blank ruleset now
  possible; the T110 deferral stands); B-ID (`:695-704`) records
  `ruleset [ruleset, pool, ability, table]` for the no-`from` form.
- `tasks/BACKLOG.md:516` — T216 status; F1-01 evidence in
  `docs/reviews/F1-m6-contract-audit.md` at landing (bookkeeping).
- `crates/crpg-cli`: **nothing**, and its tests stay green without any edit. Searches
  at this base: `grep "create ruleset|needs from" crates/crpg-cli` → no help text or
  example names the operation; `plan.schema.json:85-166` → `op_create` already accepts
  `create` without `from`, and `plan_schema_is_exact` pins that unchanged file;
  `main.rs:167-174` → `crpgc new` has no ruleset kind. The only plan surface is
  `crpgc schema plan`, printing the unchanged schema. Not found: any plan example
  under `crates/crpg-cli` (searched `create`, `"op"`).

## Open questions for the architect

Options with my pick; **[user]** = only the user can decide (taste/product).

1. **[user] Stat names.** `health` + `attribute` (my pick: the schema's own vocabulary `combat.rs:390-392`, nothing presumes a game) vs `hp` + `pow` (`migrated.json:12-29`) vs `health` + `might/guile/resolve` (`minimal-d6`) vs abstract `a`/`b`. The kernel forces one health stat and ≥1 attribute; only the spellings are open.
2. **[user] The ability's default `dice`.** `1d1` (my pick: constant, no die shape, parses per `crates/crpg-rules/src/dice.rs:275-328`) vs `2d6` (`strike.json:19`) vs `1d20`. All validate (data checks only length); the pick is about presumption.
3. **Companion slug scheme.** `<ruleset slug>-ability` / `<ruleset slug>-outcome-table` (my pick, B5) vs bare words `ability`/`outcome-table` (`compile_ability` style, `recipes.rs:1455`) vs game words (rejected: not neutral).
4. **Id draw order.** `[ruleset, pool, ability, table]` (my pick, B6 — first-use order, inline child beside its parent as `effect [effect, modifier]`, `tasks/T103.md:700`) vs `[ruleset, ability, table, pool]`. Low stakes; B-ID records the pick.
5. **[user] The ability's "feel" defaults.** `ends_turn: true` + `defense actor_attribute` (my pick: identical to what every migrated v1 ability becomes, `crates/crpg-data/AGENTS.md` T017a) vs `ends_turn: false`; `requires_target: true, allow_self_target: false` (my pick: `strike.json` parity, already runnable) vs `false/false`; one `damage` entry `success 0` (my pick) vs `success 0 / failure 0`.
6. **[user] Pool default.** `max: 1`, `refresh: on_turn_start` (my pick: `migrated.json:5-11`, minimal, turn-based-only) vs `max: 3` or `on_round_start`.
7. **[user] `version` default.** `0.1.0` (my pick: every fixture) vs `0.0.0` vs `1.0.0`.
8. **Child display text.** Child text = child slug (my pick, B5: the copy's no-source fallback `recipes.rs:1586-1588`, invents no prose) vs reusing `name` for all three.
9. **Clashing-id refusal code.** My expectation: `edit` at `/ops/<i>`, message `duplicate id` (B6 test). Traced to the writer's structural check (`crates/crpg-data/src/loader.rs:405`) but not run (no cargo in this slot); the implementer pins the exact `EditError` variant text. Never weaken the check.

## Agent log

- 2026-12-26 (UTC) · opencode-go/mimo-v2.6-pro + T216-draft · Drafted the T216 contract for `create ruleset` without `from` (minimal three-document set with member-by-member bytes, validation and runnability rule citations, arguments and error codes side by side, one changed test expectation) so an architect can turn it into the real contract without re-reading the code.
