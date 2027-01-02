# F3 records fact pack (T171b-facts-a)

- Base commit: `0511a0ce4e1eb097ef49795a98ae3af423d2ae06` (2026-12-28 15:06:53 +0800, D109: T171a3 approved; nested reactions must stay possible)
- Date: 2026-12-28
- `wc -l` of every file under `crates/crpg-sim/src/`:
  - 259 area.rs
  - 689 campaign.rs
  - 347 campaign/tests.rs
  - 349 combat/convert.rs
  - 1110 combat/definition.rs
  - 319 combat/entry.rs
  - 308 combat/error.rs
  - 171 combat/mod.rs
  - 547 combat/plan.rs
  - 372 combat/resolve.rs
  - 597 combat/rounds.rs
  - 268 combat/rules_view.rs
  - 1186 combat/start.rs
  - 791 combat/tests.rs
  - 260 combat/view.rs
  - 103 continuation.rs
  - 243 creature.rs
  - 46 event.rs
  - 49 hash.rs
  - 267 history.rs
  - 266 history/apply.rs
  - 1318 history/de.rs
  - 241 history/event.rs
  - 92 history/journal.rs
  - 1316 history/tests.rs
  - 904 history/world.rs
  - 86 lib.rs
  - 1015 movement.rs
  - 240 operation/builtins.rs
  - 274 operation/context.rs
  - 195 operation/mod.rs
  - 296 operation/registry.rs
  - 398 operation/tests.rs
  - 464 preview/count.rs
  - 775 preview/dist.rs
  - 471 preview/mod.rs
  - 113 store.rs
  - 96 tick.rs
  - 131 timeline.rs
  - 31 transform.rs
  - 1648 world.rs
  - 204 world/tests.rs
  - 18855 total
- Searches: `grep` and `sed` over `docs/adr/0039-crpg-range-and-scope.md`, `tasks/T171a1.md`, `tasks/T171a2.md`, `tasks/T171a3.md`, `crates/crpg-sim`, `crates/crpg-data`, `crates/crpg-game`, `crates/crpg-server`, `docs/architecture`; no atlas graph query returned content used here (direct grep used for every claim).

## What is asked

Row F3, verbatim (`docs/adr/0039-crpg-range-and-scope.md:1825`):

```
| F3 | **T171b**: run time for F2: stats, derived stats and effects outside fights on creature records; item instances, inventory and equipment state; creation commit, level-up and equip as operations (A1, L4); rest kinds on `rest.take` and the campaign clock (A1.6, A2.1, GD10, GD12); the reaction window in both modes; damage routing; tag conditions read through the rules view (A1.8) | C, S | `crpg-sim` | A.1, A.2, A.4, A.5, and the Sim cells of F2's rows | F2, F0a, F0b, F0c-1 |
```

L4 (`docs/adr/0039-crpg-range-and-scope.md:285–290`):

```
L4. **Rules run on the server.** Every game-rule operation is a command the
authoritative server validates and applies. This covers character creation,
level-up, equip, rest and reaction choice. The client only presents choices
from replicated facts, in single player as in multiplayer (AGENTS.md
authority rule). Test: a creation or level-up command that breaks the
ruleset's constraints is refused with a typed error and changes nothing.
```

A1.6 (`docs/adr/0039-crpg-range-and-scope.md:679–695`):

```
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
```

A1.8 (`docs/adr/0039-crpg-range-and-scope.md:722–730`):

```
A1.8 **Rules evaluation outside an encounter** (R2 S4; rows A.1, A.3). One
function builds the rules view of an entity (base and derived stats,
modifiers from every source, tags), for a combatant or a creature record.
Combat's own action plan uses it, as a pure refactor. A check outside an
encounter resolves through `crpg-rules`' `resolve` on a stream the caller
names (`check.roll`), never on `combat.roll`. Operations and page checks read
stats only through this view. Test (AT6): the combat goldens are unchanged;
a record's derived `Int` stat evaluates outside any encounter; a
`check.roll` leaves the `combat.roll` stream state unchanged.
```

A2.1 (`docs/adr/0039-crpg-range-and-scope.md:785–793`):

```
A2.1 **Four scopes.** Every piece of authoritative state belongs to exactly
one scope:

| Scope | Owns | Saved | Hashed | Lifetime |
|---|---|---|---|---|
| Campaign | quest progress; campaign variables; faction standing; the party roster (GD4); the campaign clock (GD10); kept one-shot check outcomes (G7) | yes | yes | the whole game, across every area |
| Area | one area's entities, transforms, creature records, movers, continuations, open dialogues; area variables | yes | yes | from the area's first load; kept while unloaded (A2.4) |
| Encounter | `CombatState` and combatants | yes, with its area | yes | encounter start to end |
| Session | page binding, kept page runs, approaches, turn timer, grants and seats, AI pacing (`host.rs:1021–1045`) | no | no | one host lifetime |
```

GD3 (`docs/adr/0039-crpg-range-and-scope.md:447–451`):

```
GD3. **Progression is optional and event-driven** (T171). With no progression
data there is no progression, which is today's behaviour. A grant can be
applied by an action as well as by a level threshold. Unblocks FP 2
skill-by-use, trainers, and no-XP games.
```

GD10 (`docs/adr/0039-crpg-range-and-scope.md:478–480`):

```
GD10. **A campaign clock** (T171 rest; F17 travel). Rest and travel advance
a campaign-scope counter in game-time units: the campaign clock (A2.1).
Schedules, calendars and survival read it later.
```

GD12 (`docs/adr/0039-crpg-range-and-scope.md:487–493`):

```
GD12. **Clock, scheduler and action economy stay separate** (T171, and every
contract that adds a cost or a timing rule; R0 3.2). The contract names
which of the three it changes: the campaign clock (A2.1, GD10), the
encounter timeline and its advance policy (ADR-0029), or the action economy
(pools and costs). A rule that reads two of them says so. Unblocks FP 4
action-point and simultaneous-turn games. Proof: review (T172 and each
contract review).
```

Acceptance rows naming F3: not found. `grep -n '^| AT' docs/adr/0039-crpg-range-and-scope.md | grep F3` returns no line; the `AT` table's contract column names `F0a`, `F0b`, `F0c-1`, `F0f`, `F0h`, etc., never F3 (`docs/adr/0039-crpg-range-and-scope.md:1936–1975`). The F0b rows that bind F3's operations are AT1 (`:1936`), AT2a (`:1937`), AT4 (`:1940`), AT7 (`:1944`), AT18 (`:1959`), AT19 (`:1960`), AT33 (`:1974`); the F0a row is AT6 (`:1943`); the F0c-1 rows are AT9a (`:1946`), AT10 (`:1949`), AT11 (`:1950`), AT26 (`:1967`).

`tasks/T171a1.md` "Seam for T171a2" (`:607–612`), verbatim:

```
## Seam for T171a2
T171a2 may use, unchanged:
- **Conditions:** `ConditionWire`, `CompareWire`, `MAX_CONDITION_NODES`, `MAX_CONDITION_DEPTH`, `ConditionWire::shape`/`stats`, and `pub(crate) check_condition(c, what, false)` for prerequisites; stat names it can check against a ruleset it checks as B-15 (3) does (S8's form with its own `what`). The subject is the candidate creature.
- **Effect lifetime:** `EffectLifetimeWire` and `Effect.lifetime`. A grant of an effect uses `permanent` or `until_rest`; T171a2 adds its grant pointers to B-20's M2 sites, so `misplaced_effect` stays the one rule.
- **Starting equipment:** a creation package or pre-made gives items as the pair `inventory: Vec<Ulid>`, `equipped: Option<Vec<Ulid>>` with B-8's multiset rule and K1/K2's messages (its own `what` if it is not a `Creature`).
- Not designed here and assumed of T171a2: grants name effects and abilities by id; levels and classes need no field added to the structs above.
```

`tasks/T171a1.md` "Run-time meaning" (`:359–365`), verbatim:

```
### Run-time meaning (normative for F3; not built here)
1. A tag-only condition lowers to `ConditionExpr`; any other condition is evaluated over the rules view of its subject: `has_tag` by `has_tag`, `stat` by `int` compared to `value`. A stat the view cannot read makes the condition false.
2. `item_totals`: the record's base value of `stat` is the floor of the saturating sum of the instances' effective `item_stat` (absent is 0) over carried items (`carried`, equipped included) or equipped items, recomputed when either set changes.
3. `permanent` ends only when something removes it (a rest's `removes`, or the bearer's death); `while_equipped` is attached with its item instance as source and detached at unequip; `until_rest` ends at the bearer's next completed `rest.take`.
4. Equip: the prefab has `equip` and the actor carries an unequipped instance; the slot is `slot` if given (it must be in `fits`), else the first of `fits`, in the item's order, that the ruleset declares and has room; every `takes` slot must be declared and have room; `requires` holds. Then the effects attach and the abilities are granted. `Creature.equipped` uses the same rule in authored order when the record is made; an effective `equipped` (after placement overrides) that is not inside the effective `inventory`, or an item that fits no free slot, is F3's typed refusal. Unequip reverses it.
5. Item costs: `Prefab` takes instances of that prefab, `Tag` of any prefab with the tag, in inventory order. Without `charge`, `amount` instances are destroyed; with it, one instance's `charge` stat drops by `amount` whole units and must not go below 0. Anything short refuses before any change.
6. `rest.take` on a ruleset with `rests`: an undeclared `rest` is refused; `requires` must hold; every cost must be payable, else refused with nothing changed. Then pay the costs, advance the campaign clock by `seconds`, end every `until_rest` effect of the actor, and deliver the kind and then its `includes` (breadth first, authored order, each kind once): per delivered kind, its `removes`, then its `on_rest` pools, then its `recovers` in order (full fills a pool or health to its maximum; other amounts add, pools capped at `max`, health at the record's maximum), then its `grants`. Included kinds' `seconds`, costs and `requires` are not applied. With no `rests`, today's behaviour, and the clock does not move.
```

`tasks/T171a2.md` "Seam for F3" (`:847–875`), verbatim:

```
## Seam for F3
- **GM and owner access (D108).** `is_server_only` refuses the *player* channel. Authorised people (server owner, GM) reach `level.award` and `level.grant` through the separate privileged control protocol (T085, spec `docs/CRPG_ENGINE_SPEC.md:770`), whose host side checks the permission and then enters the operation entry with `OperationAuthority::Server`. F3 builds none of it and must not add a permission flag to a player seat.
- **One lookup (D108).** Run-time code finds an option, choice, progression or pre-made by id through one lookup on the compiled definition, never by reading the ruleset document at the use site, and stored answers name ids only, so that campaign additions can join that lookup later.
F3 (`crpg-sim`) must **store** on each creature record, in its save section (adding them
moves the campaign hash: F3's reviewed re-baseline): `created: bool`; `name: Option<String>`;
levels taken per progression, as `(progression id, count)` in first-entry order; options
taken, as ids in application order, repeats kept; granted abilities (one list shared with
T171a1's equip grants); attached `permanent` and `until_rest` effects (T171a1's); each pool's
raised maximum. XP and every granted stat stay in the record's stat vectors
(`crates/crpg-sim/src/creature.rs:49–66`). F3 must **execute** the four operations of
Reading 12 by Run-time meaning items 1–7 and add `OperationRegistry::is_server_only`
(Reading 12), through the staged apply, so a refusal changes
nothing (L4). Refusal ids proposed for F3's contract (`HandlerRefusal::Rule`), with `{ns}`
`create` or `level`: `{ns}.in_encounter`, `{ns}.no_record`, `create.no_creation`,
`create.already_created`, `create.premade_unknown`, `create.premade_with_answers`,
`create.premade_stats`, `create.name`, `level.no_progression`, `level.not_xp_gated`,
`level.below_threshold`, `level.not_xp_stat`, `level.amount`, `level.unknown_option`,
`level.requires`, `level.taken`; and for answers `{ns}.choice_repeated`,
`{ns}.choice_unanswered`, `{ns}.answer_unused`, `{ns}.answer_kind`,
`{ns}.option_not_offered`, `{ns}.answer_count`, `{ns}.points_stat`, `{ns}.over_budget`,
`{ns}.progression_exhausted`. One rule F3 must write once for both parts: how a granted
ability gates its use, since T171a1 grants abilities on equip and does not say (below).

**What T171a1's seam lacked** (not edited there): (1) B-8's multiset rule is a rule, not a
function, so part a writes G7 itself; (2) no rule says what a granted ability changes (Run-time
meaning item 1 leaves it to F3, once); (3) M3, a rounds effect at a grant site, is a new case of
`misplaced_effect` beyond the seam's M2 sites. Everything else was used unchanged:
`ConditionWire`, `check_condition`, `EffectLifetimeWire`, the `inventory`/`equipped` pair.
```

`tasks/T171a2.md` "Run-time meaning" (`:409–446`), verbatim:

```
### Run-time meaning (normative for F3; not built here)
1. **Grants** apply in order to the actor's record: `stat` `add` (saturating `i32`) or `set`
   on the base value; on the health stat, maximum and current health change together
   (current not below 0); `tag` adds it if absent; `ability` joins the record's granted
   abilities (the same list T171a1's equip abilities join); `effect` attaches with its
   lifetime (T171a1 meaning 3); `items` adds the instances in order, then equips `equipped`
   by T171a1 meaning 4; `pool` raises that pool's maximum and current by `amount`
   (saturating); `choice` answers it (item 2); `advance` takes the progression's next level
   (item 4).
2. **A choice** reads `answers[choice id]`; a choice reached twice in one call is refused.
   `options`: the offered options are the list (its order) or the options holding the tag
   (`options` order) whose `requires` holds on the record now and that are `repeatable` or
   not yet taken; the answer is distinct offered ids, exactly `min(count, offered)` of them;
   each answered option, in answer order, applies its grants and is recorded as taken.
   `points`: each key is a stat of the choice with points ≤ its `max`; spent is
   Σ over stats of Σ_{k<points} `costs[min(k, len−1)]` (saturating `u64`); `budget` is
   evaluated on the record before any of these points (an `int`); spent must be ≤ budget
   (a negative budget admits only zero points); then each stat gains its points, in the
   choice's stat order.
3. **`create.commit`**: a record for the actor, no encounter held, its ruleset has
   `creation`, and it is not yet created. With `premade`: it names a pre-made of the
   ruleset and `answers` is absent; the record is reseeded from that creature (stats, tags,
   inventory, equipped) as a registration under the record's ruleset would read it, keeping
   its entity and placement; then the steps run with the pre-made's answers. Without: the
   steps run with `answers` (absent is `{}`). Steps run in order (`choose` is item 2,
   `grant` item 1). Every answer key must be used. Then the record is marked created and
   keeps `name` (1..=64 UTF-8 bytes). Any refusal changes nothing (L4, staged apply).
4. **`level.up`**: a record, no encounter; `progression` declared and XP-gated; it has a
   next level; the record's `xp_stat` value ≥ that level's threshold. Its grants apply with
   `answers`; the progression's levels taken rise by one; every answer key must be used. An
   `advance` grant takes the next level of any progression, ignoring thresholds, and is
   refused when the table is exhausted.
5. **`level.award`**: a record, no encounter; `stat` is the `xp_stat` of a progression of
   the record's ruleset; `amount` is 1..=`i32::MAX`; the stat rises by it (saturating).
6. **`level.grant`**: a record, no encounter; `option` declared; its `requires` holds; it is repeatable or not yet
   taken; its grants apply with `answers`; it is recorded as taken.
7. With no `creation`, `create.commit` is refused; with no `progressions`, `level.*` are
   refused; nothing else changes (GD3).
```

## The creature record today

No type named `CreatureRecord` exists: `grep -rn "CreatureRecord" crates --include=*.rs` returns no line. The record type is `CreatureState`.

`crates/crpg-sim/src/creature.rs:24–33` (verbatim):

```rust
/// One suspended effect attachment: the rounds it had left when its holder
/// left an encounter (T139 D9).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuspendedEffect {
    /// The effect identity.
    pub effect: Ulid,
    /// Rounds left; at least one.
    pub remaining_rounds: u32,
}
```

`crates/crpg-sim/src/creature.rs:35–43` (verbatim):

```rust
/// One record-holding creature entering an encounter: a start member or a
/// joiner (T139 D4). Its stats, pools, effects and tags come from its record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrant {
    /// A live entity holding a record.
    pub entity: EntityId,
    /// The base initiative key, standing in for an authored participant's.
    pub initiative: i32,
}
```

`crates/crpg-sim/src/creature.rs:45–66` (verbatim):

```rust
/// One creature's persistent state while it is outside every encounter
/// (T139 D1). Keyed by entity in [`World::creatures`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CreatureState {
    pub(crate) placement: Ulid,
    pub(crate) ruleset: Ulid,
    pub(crate) attributes: Vec<(String, i32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) fixed: Vec<(String, Fx16_16)>,
    pub(crate) health: u32,
    pub(crate) max_health: u32,
    pub(crate) pools: Vec<ResourcePool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) suspended: Vec<SuspendedEffect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tags: Vec<String>,
    /// The creature's faction, copied from its document; skipped when absent
    /// (T157a S-A1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) faction: Option<Ulid>,
}
```

`crates/crpg-sim/src/creature.rs:125–136` (verbatim):

```rust
/// Resolved references one registration consumes (T139).
#[derive(Debug)]
pub struct CreatureSpec<'a> {
    /// The ruleset the creature is instantiated under.
    pub ruleset: &'a AuthoredRuleset,
    /// The placed-creature document.
    pub placement: &'a AuthoredPlacement,
    /// The area owning the placement.
    pub area: Ulid,
    /// The placement's prefab.
    pub creature: &'a AuthoredCreature,
}
```

Accessors `CreatureState::{placement, ruleset, attributes, fixed, health, max_health, dead, pools, suspended, tags, faction}` are at `crates/crpg-sim/src/creature.rs:68–123`; constants `SuspendedEffect`/`Entrant`/`CreatureSpec` are re-exported at `crates/crpg-sim/src/lib.rs:59`.

Who creates, reads, changes and removes a record:

- Creates: `register_creature` at `crates/crpg-sim/src/creature.rs:156–243` (checks `:161–202`, builds pools `:208–221`, `world.spawn` `:222`, inserts `CreatureState` `:223–237`, move mirror `:238–241`); `HistoryWorld::register_creature` stages it and journals one `Spawned` at `crates/crpg-sim/src/history/world.rs:411–427`; `HistoryWorld::spawn_with_creature` inserts one at `crates/crpg-sim/src/history/world.rs:430–445`.
- Creates on exit: `exit_record` at `crates/crpg-sim/src/combat/entry.rs:76–122`; inserted by `leave_encounter_tracked` at `crates/crpg-sim/src/combat/entry.rs:313–317` and by encounter release at `crates/crpg-sim/src/combat/rounds.rs:582–593`.
- Copies on travel: `transfer_history_entity`/`transfer_entity` read `source.creatures().get(entity).cloned()` and insert at destination, `crates/crpg-sim/src/area.rs:147` (preflight read), `:191`, `:205`, `:235`.
- Reads: `World::creatures` at `crates/crpg-sim/src/world.rs:1248–1250`; `record_view` at `crates/crpg-sim/src/combat/rules_view.rs:80–82`; start entry selection by placement at `crates/crpg-sim/src/combat/start.rs:242–246`; member checks `:832–834`; joiner `crates/crpg-sim/src/combat/entry.rs:165–168`; `ViewSource::record` `crates/crpg-sim/src/combat/view.rs:139–146`; transfer `area.rs:191,235`; `start::check_entry`/`check_ruleset`/`check_stats_and_tags` `start.rs:1134–1186`.
- Changes: `World::creatures_mut` is crate-private `crates/crpg-sim/src/world.rs:1253–1255`; `OperationContext::refresh_record_pools` mutates record pool balances at `crates/crpg-sim/src/operation/context.rs:243–259`; start removes a record when its holder enters a combatant (`crates/crpg-sim/src/combat/start.rs:944–952`, `:1014–1019`; `crates/crpg-sim/src/combat/entry.rs:236–240`); `leave_encounter_tracked` and release write a new record back (`entry.rs:315–317`, `rounds.rs:591–593`).
- Removes: `World::despawn_tracked` calls `self.creatures.remove(id)` at `crates/crpg-sim/src/world.rs:1088`; start/join remove on entry as above.

Serialised form and hash inputs:

- `CreatureState` derives `Serialize`/`Deserialize` with `#[serde(deny_unknown_fields)]` and field skips (`creature.rs:47–66`); `SuspendedEffect` likewise `creature.rs:26–33`.
- `ComponentStore` serialises as a pair list and rejects duplicate ids (`crates/crpg-sim/src/store.rs:98–110`); `World::creatures` is skipped when empty (`world.rs:104–108`), and `WorldRepr` defaults it on decode (`world.rs:150–154`).
- Load coherence checks K1–K12 for creatures are at `crates/crpg-sim/src/world.rs:193–275`: live id `:194`, not a combatant `:201`, positive max `:208`, health ≤ max `:213`, nonempty pools `:220`, unique pool ids `:224–233`, unique stat names `:236–248`, `suspended` strictly ascending by effect `:250–258`, `remaining_rounds != 0` `:259–266`, unique placement `:267–270`, tags ascending distinct `:271–279`, tags ≤ `MAX_TAGS` `:280–282`.
- Hash inputs: `state_hash` is BLAKE3 over `serde_json::to_vec(world)` with no exclusions (`crates/crpg-sim/src/hash.rs:35–48`), so any present record field hashes; `history_hash` is BLAKE3 over the whole wrapper JSON (`crates/crpg-sim/src/history.rs:121–137`, wrapper struct `:103–117`); `campaign_hash` hashes the nonempty `CampaignState` framed then each area wrapper's JSON in key order (`crates/crpg-sim/src/campaign.rs:662–686`); the area wrapper's `world` holds `creatures` inline (`history.rs:103–117`).
- Tests pinning serialisation/shape: `crates/crpg-sim/tests/creature_state.rs:104–109` (empty world serialises byte for byte as before), `:123–199` (T139 shape and skip-when-empty), `:511`, `:777`; `crates/crpg-sim/tests/creature_contract.rs:221–225` (record's last present top-level key is `"tags"` when faction is absent), `:252`, `:680`, `:690`, `:806–814`; `crates/crpg-sim/tests/creature_exit.rs:128–140`, `:849`; `crates/crpg-sim/tests/creature_lifecycle.rs:78–83`, `:336–341` (version-1 wrapper holding a record loads and re-serialises equal); `crates/crpg-sim/tests/creature_entry.rs:40`, `:228–229`; `crates/crpg-sim/tests/creature_join.rs:41`, `:329`, `:405`, `:465`, `:1065`; `crates/crpg-sim/tests/creature_lifecycle.rs:305–320` (refusal leaves bytes identical).
- Goldens: `crates/crpg-sim/tests/goldens/{history_v1,history_v2,history_v3,movement_v1,surface_v1}.{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}.txt` (10 files, `ls crates/crpg-sim/tests/goldens`) and `crates/crpg-testkit/goldens/{combat_basic,replay_basic,srd_lite}_rust-1.98.0_{x86_64-pc-windows-msvc,x86_64-unknown-linux-gnu}_test-default.golden` (6 files, `ls crates/crpg-testkit/goldens`). They pin `state_hash`/`history_hash`/`campaign_hash` sequences, not record bytes directly; `campaign_at10.rs:46–60` and `campaign_contract.rs:192–206` pin that `campaign_hash` of a no-state one-area campaign equals `history_hash`, including the three history golden schedules.

## The rules view (F0a)

- Function: `pub fn record_view(world: &World, entity: EntityId, ruleset: &Ruleset) -> Result<RulesView, RulesViewError>` at `crates/crpg-sim/src/combat/rules_view.rs:72–76`; refuses a combatant `:77–79`, no record `:80–82`, ruleset id or attribute-name mismatch `:83–92`. Inputs: `&World`, `EntityId`, caller's `&Ruleset`. Output: `RulesView` (`:22–29`) with `entity()` `:33–35`, `int(&str) -> Result<i32, RulesViewError>` `:39–57`, `has_tag(&str) -> bool` `:60–64`; `RulesViewError` `:133–159`; `check.roll` stream constant `CHECK_ROLL_STREAM` `:176`; `RecordCheck` `:181–194`; `CheckError` `:198–203`; `roll_check` `:220–268`.
- Internally `record_view` builds a scratch clone of `world.interners()` (`:93`), integer stat definitions `:94–99`, a `ModifierPipeline` with only `COMBAT_BONUS_MOD_TYPE` (`:100–106`), interns `COMBAT_ROLL_TAG` in the scratch interner (`:107`), and calls `entity_view` with `ViewSource::record(record)` and `Folds { roll: true, dc: true }` (`:108–117`). `declared` is health stat + attribute names + derived stat names (`:118–120`).
- Callers: production only `roll_check` at `crates/crpg-sim/src/combat/rules_view.rs:226`; both are re-exported at `crates/crpg-sim/src/lib.rs:47`; `record_view` is called directly only by tests (`crates/crpg-sim/tests/rules_view.rs:179,186,213,222,234,240,247,255,264,275,285,304,321`; `crates/crpg-sim/tests/rules_view_contract.rs:134,161,171,176,190,196,204,211,220,233,243,263,274`); `roll_check` by `tests/rules_view.rs:393,441,460,467,541,542,550` and `tests/rules_view_contract.rs:337,355,395,426,431,446,509,510,519`.
- In a fight: `entity_view` (`crates/crpg-sim/src/combat/view.rs:178–211`) builds the base `StatBlock` from health stat + attributes via `base_block` (`:185`), projects tags from own tags then each active effect's `grants` (`source_tags` `:163–174`), and rebuilds each kept modifier (`rebuild_modifier` `:69–98`) from the effect's `EffectDefinition.modifiers` filtered by `Folds` (`:188–204`); `ViewSource::combatant` (`:115–135`) includes effects attached to the combatant with `expires_round > round` and listed in the definition. `query_int` evaluates base and derived stats through the kernel pipeline (`rules_view.rs:45–56`, `combat/convert.rs`).
- Outside a fight: `ViewSource::record` (`view.rs:139–146`) uses `record.health`, `record.attributes`, `record.tags`, and `effects: Vec::new()` — no active effects, suspended attachments ignored (`view.rs:137–138`); record view has `fixed` stats absent from `ViewSource` (only health, attributes, tags, effects, `view.rs:100–109`). Effects' modifier `condition` is never read: `rebuild_modifier` sets `condition: None` (`view.rs:95`) and `grep -rn "lifetime" crates/crpg-sim/src` returns no line; `grep -rn "condition" crates/crpg-sim/src` finds only `condition: None` at `view.rs:95`, `view.rs:254`, `combat/tests.rs:346,378` and `Precondition` identifiers.
- Tests for the view: `crates/crpg-sim/tests/rules_view.rs` functions `the_plan_builds_through_the_view` `:128`, `a_record_derived_int_evaluates_outside_an_encounter` `:174`, `the_view_reads_current_health_and_own_tags` `:202`, `record_view_refusals` `:230`, `int_refusals` `:282`, `errors_display` `:340`, `a_check_draws_only_check_roll` `:389`, `a_check_leaves_combat_roll_untouched` `:415`, `bonus_stats_add_to_the_roll` `:457`; contract file `crates/crpg-sim/tests/rules_view_contract.rs` `:105–530`.

## Effects

- Authored shapes at base (T171a1): `Effect.lifetime: Option<EffectLifetimeWire>` (`crates/crpg-data/src/combat.rs:366–393`), `EffectLifetimeWire::{Permanent, WhileEquipped, UntilRest}` (`:343–350`), `EffectLifetimeWire::as_str` (`:352`), `EffectModifierWire.condition: Option<ConditionWire>` (`:337`), `Effect.grants` (`:390`).
- Sim runtime definition: `EffectDefinition` (`crates/crpg-sim/src/combat/definition.rs:430–446`) holds `effect`, `aim`, `mod_type`, `policy`, `modifiers`, `duration_rounds: u32` (`:442`), `grants: Vec<String>` (`:445`) — no lifetime or condition field. `EffectModifier` (`:413–428`) has no `condition`.
- Where an attached effect is stored: `Combatant.attached: Vec<AttachedEffect>` (`crates/crpg-sim/src/combat/mod.rs:74`, skipped when empty, getter `:137–139`); `AttachedEffect { effect: Ulid, expires_round: u32 }` (`definition.rs:161–168`). Attachment happens in `attach_effect` (`crates/crpg-sim/src/combat/resolve.rs:341–375`): `expires_round = round.saturating_add(entry.duration_rounds)` (`:354`), find-or-refresh by effect id (`:358–368`), sort by effect id (`:370`). Start rejects any referenced effect with `duration_rounds == 0` as `InvalidEffect` (`crates/crpg-sim/src/combat/start.rs:496–501`, referenced only from abilities' `effect` field `:470–476`); `start.rs:679` maps `duration_rounds` into `EffectDefinition`, `start.rs:652–667` maps modifiers.
- Duration countdown: `duration_rounds` becomes `expires_round` at attach (`resolve.rs:354`) and at entry resume (`entry.rs:47–54`, `expires_round = round + remaining_rounds`); turn-based and real-time round starts increment `round` and drop `attached` entries with `expires_round <= round` (`crates/crpg-sim/src/combat/rounds.rs:73–87`, `:321–339`); the view treats `expires_round <= round` as inactive (`view.rs:121–127`). `OnTick` clock advances the RT `EncounterClock.elapsed` (`definition.rs:58–62`, `rounds.rs:410–430`), unrelated to effect rounds.
- End of encounter: `exit_record` (`crates/crpg-sim/src/combat/entry.rs:76–122`) decides by `Lifecycle.effects_on_exit` (`EffectsOnExit::{Suspend, Strip, StripAtRelease}`, `definition.rs:943–953`; `Lifecycle` `:957–971`); `Suspend` keeps attachments with `expires_round > round` as `SuspendedEffect { effect, remaining_rounds: expires_round - round }` (`entry.rs:91–100`), `Strip` clears (`:102`); `StripAtRelease` keeps on leave (`leave: release=false`, `entry.rs:315`) and strips on release (`rounds.rs:591`, `release=true`). If the encounter respawns and the combatant did not enter from a record, no record is written (`entry.rs:83–85`).
- What `permanent`, `until_rest` and `while_equipped` would meet: `crates/crpg-data/src/ruleset` semantics are in `tasks/T171a1.md:89–96, 359–365`; `not_executed` rows `crpg-sim` does not read are `crates/crpg-data/src/runnable.rs:314–375`; `grep -rn "lifetime" crates/crpg-sim/src` returns no line; `CreatureState` has only `suspended: Vec<SuspendedEffect>` which is round-counted (`creature.rs:58–59`); a suspended effect the definition does not know is dropped on entry (`entry.rs:47–54`); dead records keep their state (`health == 0`, `creature.rs:89–102`); `deliver_clock_advance` (`rounds.rs:291–312`) delivers `OnTick` only. No storage exists in `crpg-sim` for a non-round effect's expiry, item source, or rest/equip removal trigger.

## Items and equipment today

- `grep -rn "inventory\|equipped" crates/crpg-sim/src --include=*.rs` returns no line. `grep -rn "item_costs\|item_totals\|\bslots\b" crates/crpg-sim/src` returns no line. `grep -rn "item" crates/crpg-sim/src` matches only local closure names `item` (`plan.rs:415`, `resolve.rs:362,370`, `rounds.rs:87,339`, `start.rs:579,615,652–667,695,844`) and iterator `items` (`operation/registry.rs:181`), not item data.
- No item, inventory or slot type exists in `crates/crpg-sim/src`; `CreatureState` has no inventory/equipped field (`creature.rs:49–66`); `Combatant` has no item field (`combat/mod.rs:61–93`); `CombatDefinition` has no item/slot field (`creatures` at `definition.rs:1027` is a compile-time spec map of `&AuthoredCreature`, not runtime item state).
- How an authored creature reaches a combatant: `CreatureSpec.creature` is `&AuthoredCreature` (`creature.rs:135`); `register_creature` reads only stats/tags via `read_creature_stats` (`creature.rs:180–185`) and copies `spec.creature.faction` (`:235`); `read_creature_stats` is shared with combat start (`crates/crpg-sim/src/combat/convert.rs` or `start.rs:1134+`; named in `creature.rs:19`). At combat start, `EncounterSpec.creatures: &BTreeMap<Ulid, &AuthoredCreature>` (`definition.rs:1019–1029`, used `:187`) feeds the definition adapter; `start.rs` reads only stats, pools, tags, health, faction from authored creatures via `pending`/`records`.
- "Not found" searches: `grep -rn "Item" crates/crpg-sim/src --include=*.rs` returns no `Item` type reference; `grep -rn "inventory" crates/crpg-sim/src` no hit; `grep -rn "\bequip\b" crates/crpg-sim/src` no hit; `grep -rn "\bslot\b\|slots" crates/crpg-sim/src` hits only `slot` as a local variable/timeline/joiner name and comments (`definition.rs:965`, `entry.rs:264–265`, `combat/tests.rs:43–44`, `history/world.rs:73,483,687,708`, `timeline.rs:102`), never an equipment slot. `crates/crpg-data` has the authored shapes: `ItemEquipWire`/`SlotWire`/`ItemTotalWire`/`ItemCostWire` in `crates/crpg-data/src/equipment.rs:17–160`, `RestKindWire` in `crates/crpg-data/src/rest.rs:17–55`, `ConditionWire` in `crates/crpg-data/src/condition.rs:22–46`; `Creature.inventory`/`equipped` are authored fields (`crates/crpg-data/src/document.rs`/`equipment.rs`, T171a1b), not copied into the sim record.

## Operations

- Registry: `OperationRegistry` (`crates/crpg-sim/src/operation/registry.rs:76–81`), `new(bundle, signatures, handlers)` faults in pinned order `:84–162` (`TooManyOperations` `:104`, `BadOperationId` `:112`, `EngineNamespace` `:117–124`, `DuplicateId` `:130–134`, `HandlerWithoutSignature` `:135–141`, `SignatureWithoutHandler` `:142–146`, `Signature` `:154–155`), `builtins()` `:164–168`, `identity()` `:170–173`, `ids()` `:180–183`, `admit` `:192–194`, `check` steps 1–2 `:198–225` (grammar `:202`, lookup `:205`, `write_call` + `Validation` `:208–211`, `CallTooLarge` `:212–214`, target rule `:215–218`), `RegistryError` `:238–286`, `TargetRule` `:20–28`, `OperationHandler` fields `target/changes/precondition/run` `:32–42`, `Entry::{Combat, Handler, Travel}` `:54–63`.
- `builtins.rs` table `builtin_table()` `crates/crpg-sim/src/operation/builtins.rs:192–240` (5 rows in sorted order: `area.travel` `:199–209`, `combat.end_turn` `:210`, `combat.stop` `:211`, `combat.use_ability` `:212–222`, `rest.take` `:223–238`). `COMBAT_CHANGES` = `Timeline|Rng|Combatants|Combat|Interners` `:51–56`; `CombatVerb::action` `:74–93`; `CombatAction::to_operation` `:110–135`; `travel_destination` `:165–170`; `travel_refusal` `:174–190`; ids `AREA_TRAVEL`/`COMBAT_*`/`REST_TAKE` `crates/crpg-sim/src/operation/mod.rs:39–51`; `MAX_OPERATION_UNITS = 100_000` `:53–54`.
- `rest.take` line by line:
  - signature and table entry: `builtins.rs:223–238` — `rest` `ObjectRef` required (`:225–231`), `Entry::Handler(OperationHandler { target: TargetRule::Forbidden, changes: StoreSet::EMPTY.with(Store::Creatures), precondition: rest_precondition, run: rest_run })` (`:232–237`).
  - step 4 `rest_precondition` (`builtins.rs:138–149`): refuses `world.combat().is_some()` with `Rule("rest.in_encounter")` (`:142–144`), then no record for actor with `Rule("rest.no_record")` (`:145–147`), dead record allowed.
  - step 5 `rest_run` (`builtins.rs:151–161`): reads `args["rest"]` as `ObjectRef` or panics (`:156–158`), calls `context.refresh_record_pools(operation.actor, RefreshEvent::Rest(RestId(*rest)))` (`:159`).
  - context `refresh_record_pools` (`crates/crpg-sim/src/operation/context.rs:237–259`): spends one unit (`:248`), returns `Ok(0)` for no record (`:249–251`), loops record pools in order calling `pool.refresh(event)`, counts changed (`:252–258`).
  - staged apply: `stage_entry` (`crates/crpg-sim/src/history/apply.rs:48–129`) runs precondition on live world (`:84`), clones world and campaign (`:85–86`), context `with_campaign` (`:87–92`), runs handler (`:93`), budget refusal (`:94–96`), `Run` refusal (`:97`), declared-change scan over `Store::ALL` skipping declared (`:98–110`), pushes `HistoryEvent::Operation { id, actor, target, call }` then drained legacy events (`:111–121`). Commit is `HistoryWorld::apply_checked` (`:199–214`) via `commit` (`history/world.rs:819–900`), version upgrade `:876–894`; refusal commits nothing.
  - unit budget: `OperationContext.spend` (`context.rs:261–273`), sticky `exhausted` (`:168–171`), `stage_entry` maps exhausted to `OperationRefusal::Budget` regardless of run result (`apply.rs:94–95`).
  - tests: `crates/crpg-sim/tests/operation_rest.rs` (R4 `rest_is_a_builtin` `:323`), `operation_rest_contract.rs`, `operation/tests.rs:132–232`, `operation_apply.rs`, `operation_event.rs`.
- What one new built-in operation touches:
  - `crates/crpg-sim/src/operation/builtins.rs`: signature row and handler/entry in `builtin_table` (`:192–240`).
  - `crates/crpg-sim/src/operation/mod.rs`: id `pub const` (`:39–51`) and re-export in `crates/crpg-sim/src/lib.rs:75–78` if public.
  - `crates/crpg-sim/src/operation/registry.rs`: `OperationRegistry::builtins()` and every registry's `identity()` move (`:164–173`); `Entry` arm if new kind (`:54–63`).
  - `crates/crpg-sim/src/history/apply.rs`: handler already journals `Operation` (`:113–118`); no event variant for a handler built-in.
  - Pins: `crates/crpg-sim/src/operation/tests.rs:64–79` `the_table_is_ascending_and_complete` lists exactly 5 ids; `:349–353` table len 5; `crates/crpg-sim/tests/operation_combat_contract.rs:471–531` `c5_game_combat_namespace_and_builtins_order` (`builtins.ids().count() == 5`, ids list, oracle signature list, `builtins.identity()` oracle), `:793–821` `c10_builtins_count_toward_the_signature_limit` (ids list, `fit = MAX_ACTION_SIGNATURES - 5`); `crates/crpg-sim/tests/operation_combat.rs:207+` `builtins_are_registered_exactly`; `crates/crpg-sim/tests/operation_registry_contract.rs:576–607` ordered ids/Store list; `crates/crpg-sim/tests/campaign_state.rs:10–30` Store::ALL 16; `crates/crpg-sim/src/operation/tests.rs` `the_travel_row_and_its_refusals` table[0]/len 5.
  - Downstream readers of the builtin set: `crates/crpg-game/src/operations.rs:71` `OperationTable::build` reads `OperationRegistry::builtins()`; test `crates/crpg-game/src/operations.rs:394–401` equality with builtins; `crates/crpg-game/tests/operations.rs:271` unknown-action message names `rest.take`; `crates/crpg-cli/tests/validate_compile.rs:352,439` and contract `:409,476` name `rest.take` in suggested-fix text; `crates/crpg-server` builds registries from the table (`crates/crpg-server/src/host/bootstrap.rs`, `host.rs`); `crates/crpg-sim/tests/operation_golden.rs` and history goldens if the new id journals `Operation` events (version stays 4 for `Operation`).
  - A new handler with a new `Store` would touch `context.rs` `Store`/`Store::ALL`/`scope` (`:16–92`), `world.rs` `store_differs`/`undeclared_change`/`script_only_change`/`transfer_holds` (`:1470–1615`), and `tests/scope_guard.rs`; a new campaign field touches `campaign.rs` destructures (`:53–56`, `:80–100`, `:106–112`, `:405`).

## Campaign state and clock

- `Campaign` holds `state: CampaignState` and `areas: BTreeMap<Option<Ulid>, HistoryWorld>` (`crates/crpg-sim/src/campaign.rs:151–157`); `CampaignState` holds only `variables: BTreeMap<String, DataValue>` with ascending-name `deserialize_with = "ascending_variables"` and empty skip (`campaign.rs:30–44`, visitor `:117–146`); `CampaignError` `:160–171`; `Campaign::{new, restore, insert_area, state, area, area_mut, areas, quests, quest_state, run_script, apply_operation}` `:206–391`; `StagedState` `:443–451`; `CampaignApplied::{Area, Travel}` `:429–435`.
- Where time is kept: `World.tick: Tick` (`crates/crpg-sim/src/world.rs`; `World::tick()` getter `:1218–1220`, `advance_tick()` crate-private `:1230–1232`); `run_systems` advances tick via `tick_tracked` (`crates/crpg-sim/src/tick.rs:23–45`); an encounter's real-time time is `EncounterClock { round_ticks, elapsed }` inside `CombatState.clock: Option<EncounterClock>` (`crates/crpg-sim/src/combat/definition.rs:58–62`, `:973–986`), advanced by `clock_stage` (`rounds.rs:407–430`) and by mode switches (`rounds.rs:173–186`, `:354–363`). No campaign clock exists: `CampaignState` has only `variables` (`campaign.rs:36–44`); `grep -rn "clock\|Clock" crates/crpg-sim/src` finds only `EncounterClock`/`combat.clock`/tick stage comments in `campaign.rs:215` test literal and combat files; `tasks/T171a1.md:155–157` says `campaign.rs:31–39` has none and F3 adds one.
- Operations that move time: `tick` / `tick_with_movement` / `tick_tracked` (`tick.rs:23–46`), `HistoryWorld::tick` (via `history/world.rs`), combat `perform_action` turn advance, RT `clock_stage`; `rest.take` today moves no clock (`builtins.rs:151–161` only refreshes pools); `area.travel` moves no clock (`history/apply.rs:221–246`, `campaign.rs:396–425`).
- Save and restore: `Campaign::restore(state, areas)` refuses empty (`NoArea`) and unordered/duplicate area list (`AreaOrder`) without sorting (`campaign.rs:217–234`); `Campaign` serialises as `CampaignOut { state (skipped when empty), areas: Vec<&HistoryWorld> }` (`campaign.rs:612–646`); decodes via `CampaignIn { state (default empty), areas }` with `deny_unknown_fields`, then `restore` (`campaign.rs:627–653`). `HistoryWorld` serialises `version, world, acknowledged, next_seq, pending` in that order (`history.rs:103–117`); decodes by `WrapperVisitor` with exact key set and duplicate/unknown refusal (`history/de.rs:1048–1138`), accepts versions 1–4 and refuses others with `unknown history version` (`:1139–1144`), version floors for v2/v3/v4 events (`:1146–1180`), then `validate_journal` (`:1196`). `World` decodes via `WorldRepr` with defaults for absent fields (`world.rs:144–166`) then coherence checks (`:167–980`). `Area` travel keeps campaign state with the campaign and moves the record (`campaign.rs:402–405`, `area.rs:174–236`).
- How a new optional field was last added without breaking old saves: `CreatureState.faction: Option<Ulid>` added in commit `8e177874` (T157a) with `#[serde(default, skip_serializing_if = "Option::is_none")]` at the struct's end (`creature.rs:62–65`), copied in `register_creature` (`:235`) and `enter_combatant`/`exit_record` (`entry.rs:42,69,120`), so old saves decode `None`, an absent value writes no key and `creature_contract.rs:221–225` still sees `"tags"` as the last present key. In data, T171a1's D32c pattern is the same: `Option` + `#[serde(default, skip_serializing_if = "Option::is_none")]` appended last, e.g. `Item.equip` and `Creature.equipped` (`crates/crpg-data/src/equipment.rs:17–39,279` in task text; merged code `equipment.rs:17–39`, `document.rs`).

## `not_executed` rows

Rows in `crates/crpg-data/src/runnable.rs` with `owner: "F3"` at base (line, family, pattern, status; test that pins it):

| src line | family | pattern | status | pinning test |
|---|---|---|---|---|
| `runnable.rs:82–88` | `crpg.placements` | `/placements/*/overrides/~1inventory` | `no run time reads a placement's inventory override` | table `tests/runnable.rs:1330–1333` (`table_is_the_contract`, EXPECTED at `:1284`; contract twin `runnable_contract.rs:1066`) — no dedicated firing test found by grep of the status text; `tests/placement_overrides.rs:406` tests the unknown-field diagnostic, not this row |
| `runnable.rs:96–102` | `crpg.placements` | `/placements/*/prefab` (condition RefersTo Item) | `a placed item creates no entity` | `tests/runnable.rs:771–813` `placement_prefab_in_condition` / `stats_row_matches_item_placements_only` (expects message at `:803`); `runnable_contract.rs:662` `stats_row_matches_item_placements_only` (`:693`) |
| `runnable.rs:194–200` | `crpg.ruleset` | `/stats/*/kind` | `no rule reads a stat that is not int` | `tests/runnable.rs:987` `not_executed_conditions` (`:1030` message); `runnable_contract.rs:716` (`:759`) |
| `runnable.rs:215–221` | `crpg.effect` | `/grants` | `no rule reads the tags an effect grants` | table `runnable.rs:1282–1325` (`:1303`), `runnable_contract.rs:1007–1050` (`:1028`); no dedicated firing test found by grep of status text |
| `runnable.rs:222–228` | `crpg.creature` | `/inventory` | `no run time reads a creature's inventory` | table (`runnable.rs:1304`); `tests/compile_manifest.rs:111` (`compile_manifest_is_three_diagnostics_rows` `:277` carries it) — no dedicated firing test found by grep |
| `runnable.rs:229–235` | `crpg.item` | `/stats` | `no run time reads an item's stats` | table (`runnable.rs:1305`); no dedicated firing test found by grep of status text |
| `runnable.rs:313–319` | `crpg.effect` | `/lifetime` | `no run time applies a permanent, while-equipped or until-rest lifetime` | `tests/conditions_lifetime.rs:318–351` `rows_n1_n2` |
| `runnable.rs:320–326` | `crpg.effect` | `/modifiers/*/condition` | `no rule reads a modifier's condition` | `tests/conditions_lifetime.rs:318–351` `rows_n1_n2` |
| `runnable.rs:327–333` | `crpg.item` | `/equip` | `no run time equips an item` | `tests/item_equipment.rs:438–497` `rows_n3_to_n5` |
| `runnable.rs:334–340` | `crpg.creature` | `/equipped` | `no run time equips a creature's starting items` | `tests/item_equipment.rs:438–497` `rows_n3_to_n5` |
| `runnable.rs:341–347` | `crpg.placements` | `/placements/*/overrides/~1equipped` | `no run time reads a placement's equipped override` | `tests/item_equipment.rs:438–497` `rows_n3_to_n5` |
| `runnable.rs:348–354` | `crpg.ruleset` | `/slots` | `no run time uses equipment slots` | `tests/ruleset_equipment.rs:329–397` `rows_n6_to_n8` |
| `runnable.rs:355–361` | `crpg.ruleset` | `/item_totals` | `no run time sums item stats into a stat` | `tests/ruleset_equipment.rs:329–397` `rows_n6_to_n8` |
| `runnable.rs:362–368` | `crpg.ability` | `/item_costs` | `no run time pays an ability's item cost` | `tests/ruleset_equipment.rs:329–397` `rows_n6_to_n8` |
| `runnable.rs:369–375` | `crpg.ruleset` | `/rests` | `no run time reads a declared rest kind` | `tests/rests.rs:572–675` `rest_references_and_row` (row assertion `:637–657`) |

Table length at base is 43 (`NOT_EXECUTED.len() == 43` pinned at `crates/crpg-data/tests/runnable.rs:1330`, `tests/rests.rs:637`; `runnable.rs:1350–1359` `without_row4.len() == 42`; `tests/runnable_contract.rs:1066`). T171a2's approved rows N10–N13 (`/options`, `/choices`, `/progressions`, `/creation`, owner F3) are not in this base: `grep -n "no run time applies a ruleset option's grants\|asks a ruleset choice\|advances a progression\|runs character creation" crates/crpg-data/src/runnable.rs` returns no line; they are specified at `tasks/T171a2.md:528–536` and are appended by T171a2.

## Compatibility

Goldens and golden tests:

- `crates/crpg-sim/tests/goldens/` 10 target-scoped files: `history_v1`, `history_v2`, `history_v3`, `movement_v1`, `surface_v1`, each `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu`; tests `tests/history_golden.rs:184`, `history_v2_golden.rs:186`, `history_v3_golden.rs:170`, `movement_golden.rs:164`, `surface_golden.rs:76`; `tests/operation_golden.rs:51` runs those schedules through operations; `tests/campaign_at10.rs:46–60` and `tests/campaign_contract.rs:192–206` pin `campaign_hash == history_hash` and the golden last hashes.
- `crates/crpg-testkit/goldens/` 6 files: `combat_basic`, `replay_basic`, `srd_lite` per target; tests `crates/crpg-testkit/tests/combat_replay.rs:1015`, `replay_golden.rs:28`, `srd_replay.rs:1123`, negatives `combat_replay.rs:860`, `srd_replay.rs:1060`.
- Any present record field changes `state_hash`/`history_hash`/`campaign_hash`; `tests/campaign_contract.rs:218–291` (AT10/campaign hash), `tests/campaign_state.rs`, `tests/creature_state.rs:104–109`, `tests/creature_contract.rs:221–225`. The history/movement/surface schedules do not themselves register records except where a schedule uses them (search of `tests/support/` for `register_creature` shows the golden schedules are the pinned sources; `campaign_at10.rs` asserts the last hash against the golden).

History version and shape pins:

- `HISTORY_VERSION = 4` (`crates/crpg-sim/src/history.rs:67`); tests pin 4: `src/history/tests.rs:851,854,857,867,877,927,941,945`; `tests/history_join.rs:822`; `tests/history_v2.rs:623`; `tests/history_v2_contract.rs:468`; `tests/history_v3_golden.rs:112`; `tests/movement_turn.rs:1138`; `tests/movement_turn_contract.rs:647`; `tests/operation_apply.rs:144`; `tests/operation_apply_contract.rs:425,774,806,809,821`; `tests/operation_event.rs:273,283,292`; `tests/operation_event_contract.rs:236,246,263`; `tests/operation_rest.rs:190`; `tests/operation_rest_contract.rs:302`; `tests/campaign_ops.rs:180`; `tests/campaign_ops_contract.rs:218`; `tests/campaign_travel.rs:237`; `tests/campaign_travel_contract.rs:230`; `tests/staged_operations.rs:553`; `tests/staged_operations_contract.rs:632`. Unknown-version pins: `tests/history.rs:835–837`; `history_v2.rs:766–769`; `history_v2_contract.rs:526–528`; `movement_turn.rs:798–799`; `movement_turn_contract.rs:736–744`; `operation_event.rs:283–286`; `operation_event_contract.rs:251–254`. A new `HistoryEvent` variant requires a `HistoryEvent` arm, `PayloadVisitor` arm, `is_v5`-style predicate, `HISTORY_VERSION` 5 and every line above, plus its decode-arm validation and `de.rs` bounded visitor (`history/de.rs:889–1044`, `WrapperVisitor` `:1048–1200`).
- Wrapper/World/Campaign wire shape pins: `tests/continuation_contract.rs:90–121` (top-level JSON key list); `tests/continuation.rs:107` (absent state not serialised), `:651–770`; `tests/campaign.rs:217–257` (`wire_shape_round_trips`: `{"areas":[...]}`, `{"state":{...},"areas":[...]}`, state `{}`), `:259–310` `decode_refuses`; `tests/campaign_contract.rs:298–341` (`wire_shape_round_trips_contract`), `:343+` `decode_refuses_contract`; `tests/campaign_state.rs:7–75` (Store::ALL len 16, order, scopes, bit); `src/campaign/tests.rs:33–155` (`store_differs_reads_only_campaign_stores`, `script_only_change_compares_every_campaign_field`, `the_page_tail_classifies_by_declared_store`, `the_campaign_half_admits_declared_variables_only`), `:235+` `script_only_change_visits_every_compared_field_with_its_store`; `tests/scope_guard.rs` (A2.6 destructure guard, see `crates/crpg-sim/AGENTS.md` lines on T184e); `tests/source_walk.rs` (explicit-import guards); `src/history/tests.rs:1046` T8 source guard (`serde_json::to_` count).
- Operation/shape pins: `tests/operation_combat_contract.rs:471–531,793–821`; `tests/operation_combat.rs:207+`; `tests/operation_registry.rs:436–467`; `tests/operation_registry_contract.rs:275–286,576–607`; `src/operation/tests.rs:64–79,349–353`; `tests/operation_apply_contract.rs` and `operation_event_contract.rs`; `crates/crpg-game/tests/operations.rs` and `src/operations.rs:394–401`; `tests/campaign_ops.rs:180–195` and `campaign_ops_contract.rs:218–238` (store sets); `tests/campaign_travel.rs` / `_contract.rs` (travel built-in row/count); `tests/operation_rest.rs`/`_contract.rs`.

Record/load pins: `world.rs:193–282` coherence checks are signed; a new record field must join any check its invariant needs, and old saves decode only if it is `#[serde(default)]` (and absent value skipped to keep hashes). `tests/creature_contract.rs`, `creature_exit.rs`, `creature_lifecycle.rs`, `creature_entry.rs`, `creature_join.rs`, `creature_state.rs` mutate record JSON by field names (`creature_exit.rs:128–140`, `creature_lifecycle.rs:131–140`).

Data-side not_executed counts and schema pins a new field/op would trip: `tests/runnable.rs:1330` (43 rows), `:1350–1359` (42), `tests/runnable_contract.rs:1066`, plus every dedicated row test (`conditions_lifetime.rs:318`, `item_equipment.rs:438`, `ruleset_equipment.rs:329`, `rests.rs:572`); data schema optional-list pins in `tests/schema_drift.rs`, `tests/rt_fields_contract.rs`, `tests/schema_annotations.rs`, `tests/placement_overrides.rs` (as enumerated in `tasks/T171a1.md:560–590`).

## Natural seams for a split

- Record field additions (e.g. created/name/levels/options/granted abilities/permanent effects/raised pools/inventory/equipped): data in `creature.rs` (struct + getters + `register_creature`), entry/exit in `combat/entry.rs` (`enter_combatant`, `exit_record`), start in `combat/start.rs` (`Source::Enter`, member loop), load checks in `world.rs:193–282`, view `combat/view.rs:139–146` if effects/attributes reach stats, `rules_view.rs` if the view surface changes. No `Store` or `HistoryEvent` change is needed for a record field because records hash inside `World.creatures`; only `creature.rs`, `combat/entry.rs`, `combat/start.rs`, `world.rs` and the creature tests/goldens move. A new `World` field (not a record field) instead touches `world.rs` (`World`, `WorldRepr`, `deserialize`, `store_differs` `:1547–1620`, `script_only_change` `:1466–1512`, `transfer_holds` `:1560–1590`), `operation/context.rs` (`Store`, `ALL`, `scope`), `history/apply.rs`, `tests/scope_guard.rs`, `tests/campaign_state.rs`.
- Rules-view changes are confined to `combat/rules_view.rs` + `combat/view.rs` (+ `convert.rs` if stat layout changes); callers are only `roll_check` and tests (`grep -rn "record_view\|roll_check" crates` found no production caller elsewhere). Adding a `condition` evaluation over the view touches `view.rs:69–98` (currently `condition: None` `:95`) and `rules_view.rs:39–64` (`int`, `has_tag`), not combat resolution unless the same view feeds it.
- In-encounter effect lifetime changes touch `combat/definition.rs` (`EffectDefinition`, `AttachedEffect`), `combat/start.rs` (referenced-effect checks `:470–520`, mapping `:652–679`), `combat/resolve.rs` (`attach_effect`), `combat/rounds.rs` (round-start retention `:87,339`), `combat/entry.rs` (`enter_combatant`/`exit_record`), `combat/view.rs` (`ViewSource::combatant`). Outside-fight effects touch `creature.rs` records and `combat/view.rs:139–146` instead.
- Operations (creation, level-up, equip, unequip, rest kinds): `operation/builtins.rs` table+handlers, consts in `operation/mod.rs`, re-exports in `lib.rs`, pins `src/operation/tests.rs:64–79`, `tests/operation_combat_contract.rs:471–531,793–821`, and `crates/crpg-game/src/operations.rs:71`; a handler that writes new state uses `Store` variants or existing stores (`Creatures`, `CampaignVariables`). `OperationRegistry::is_server_only` (required by `tasks/T171a2.md:150–155`) does not exist at base (`grep -rn "is_server_only" crates` returns no line) and would live in `operation/registry.rs` plus server step 3 (`crates/crpg-server/src/host/operation.rs` per task).
- Campaign clock: `campaign.rs` (`CampaignState`, destructures `:53–56` `is_empty`, `:80–100` `store_differs`, `:106–112` `script_only_change`, `:405` travel), `operation/context.rs` (`Store` if a store variant, or `CampaignState` field accessed through `read_campaign`/`stage_campaign`), `campaign_hash` includes it automatically when present (state frame `:674–679`), tests `campaign.rs:217–257`, `campaign_contract.rs:173–341`, `campaign_ops*.rs`, `campaign_travel*.rs`, `campaign_state.rs`, `src/campaign/tests.rs`. A clock mutated by `rest.take` also touches `builtins.rs` `rest_run` (`:151–161`), `rest_precondition`, and handler `changes` (`:234`) to add a campaign store; `apply.rs:98–107` checks it.
- Rest kinds: `builtins.rs` (`rest_precondition`/`rest_run`), `context.rs` (`refresh_record_pools` `:243–259`; needs recovery/effect/clock helpers or `stage_campaign`), `creature.rs` records (until_rest effects), `combat/view.rs` (outside effects), data `rest.rs`/`combat.rs`/`equipment.rs` already at base; operations event stays `HistoryEvent::Operation`.
- Items/equipment: no sim code exists, so new code is placed in `creature.rs`/new module, `operation/builtins.rs`, `combat/view.rs`/`definition.rs` for equipped effects/abilities entering combat, `world.rs` load checks; data shapes are already in `crates/crpg-data/src/{equipment,condition,rest}.rs`; `crpg-game` reads builtins at `src/operations.rs:71`.
- Creation/progression: T171a2 data is not in base (`ls crates/crpg-data/src` shows `condition.rs`, `equipment.rs`, `rest.rs` but no `grant.rs`, `progression.rs`, `creation.rs`); its runtime operations go in `builtins.rs`, record fields in `creature.rs`, server-only flag in `registry.rs` + server host step 3; per `tasks/T171a2.md:158–159` no new `HistoryEvent`.

## Risks and open questions

- Record field defaults: `CreatureState` has `deny_unknown_fields` (`creature.rs:48`) and six present fields with no `default` (`placement`, `ruleset`, `attributes`, `health`, `max_health`, `pools` `:50–57`); a new required field breaks every old save, while a new field must be `#[serde(default, skip_serializing_if = ...)]` like `faction` (`:62–65`) to keep old bytes/hashes — the exact serde shape F3 chooses is unchecked.
- `creature_contract.rs:221–225` asserts the last present serialized key is `"tags"` when `faction` is absent; a new present-by-default field after `tags` breaks it.
- `rules_view.rs:83–92` accepts extra derived stats in the caller's ruleset without mismatch, but compares `record.attributes` names/length exactly; any record base-stat change (e.g. item totals folded into attributes) shifts that check.
- `view.rs:139–146` gives a record no effects and ignores `record.fixed`; `rules_view.rs:39–44` only reads health, attributes and derived — no record-side way to expose `fixed` (`creature.rs:53–54`) or item totals (data `item_totals` names a base `int` stat, `tasks/T171a1.md:129–135`).
- `view.rs:95` hard-codes `condition: None`; `crpg-data`'s `EffectModifierWire.condition` (`combat.rs:337`) is not lowered to kernel `ConditionExpr` anywhere in sim (`grep -rn "condition" crates/crpg-sim/src` finds only `None`s); who evaluates tag-only conditions and at what point is unspecified.
- `start.rs:496–501` rejects any referenced effect with `duration_rounds == 0` as `InvalidEffect`; effects with `lifetime` have `duration_rounds == 0` (`tasks/T171a1.md:88–94`), so an ability referencing one currently fails start until F3 changes this check — and only ability-referenced effects are carried in `CombatDefinition.effects` (`start.rs:470–476`).
- `Combatant` has no `permanent`/`until_rest`/`while_equipped` storage and `entry.rs:47–54` drops suspended effects absent from the definition; how such effects survive an encounter (suspend with no rounds? strip?) is not defined in base code (`definition.rs:943–953`, `entry.rs:91–102`).
- `creature.rs:58–59` `suspended: Vec<SuspendedEffect>` is round-counted and load-checked `remaining_rounds != 0` (`world.rs:259–266`); non-round effects need a new field or encoding and a matching load rule.
- `world.rs:1088` removes the record on despawn, including a dead record; `creature.rs:99–102` keeps `health == 0` dead permanently for write-back (`rounds.rs:591`, `entry.rs:315`); death removal of `permanent` effects (`tasks/T171a1.md:362`) has no current code hook.
- `builtins.rs:232–237` declares `rest.take` changes `Creatures` only; a timed rest updating campaign clock or removing/adding effects needs a wider `StoreSet` or campaign store, and `apply.rs:98–107` refuses undeclared changes (AT4).
- `context.rs:243–259` `refresh_record_pools` mutates `record.pools` directly and ignores pools' maximum changes; `item_totals` recompute (T171a1 meaning 2) and `recovers` (meaning 6) need new context methods that spend units in the same budget (`context.rs:261–273`).
- `campaign.rs:36–44` has no clock and `campaign.rs:53–56,80–100,106–112,405` destructure `CampaignState` with no wildcard (the A2.6 rule); adding a clock fails the build at each until classified, and changes `campaign_hash` whenever non-empty (`campaign.rs:674–679`).
- `campaign.rs:405` `let CampaignState { variables: _ } = &self.state;` names only variables; A2.6 requires each new field classified in `travel` too.
- `HistoryEvent::Operation` journals `call` from the registry identity (`apply.rs:113–118`, registry `write_call` `:208–211`); adding built-ins changes every registry `identity()`, so any pinned call text / oracle (`operation_combat_contract.rs:516–531`) or stored operation call changes even if the handler is unrelated.
- A new built-in id changes `OperationRegistry::builtins()` and every pin listed in Operations (`operation/tests.rs:64–79`, `operation_combat_contract.rs:481,798–821`, `operation_registry_contract.rs:576–607`), and `crpg-game/src/operations.rs:71` plus its compile tests; the base has no helper to add a row without editing those tests.
- `T171a2` and `T171a3` are approved but not merged at this base; base lacks `grant.rs`, `progression.rs`, `creation.rs` (`ls crates/crpg-data/src`), has no `is_server_only` (`grep -rn "is_server_only" crates` no line), and `runnable.rs` has 43 rows not 47 (T171a2 `tasks/T171a2.md:528–536` adds N10–N13).
- `crates/crpg-sim/AGENTS.md` traps: "A new `World` field joins `Store`…", "A new event variant is its enum arm and version predicate…", "A built-in added to `builtin_table` changes `OperationRegistry::builtins()` and every registry's `identity()`" — each is a compile/test failure surface for F3's splits, not code.
- No campaign clock type/field exists anywhere in `crates/crpg-sim/src` (`grep -rn "clock\|Clock"` hits only `EncounterClock` and `combat.clock`), so GD10's "campaign-scope counter" (`docs/adr/0039-crpg-range-and-scope.md:478–480`) has no base shape to extend; `World.tick` is the only per-area time (`tick.rs:23–46`).

## Agent log

- 2026-12-28 (UTC) · opencode-go/deepseek-v4.1-flash + T171b-facts-a · Wrote the F3 records fact pack from the base commit's ADR-0039 text, T171a1/T171a2 contracts and crpg-sim/data/server/game source.
