//! Shared fixtures and builders for the `crpg-script` interpreter tests.
//!
//! Everything here is public and documented so the two-keys contract writer
//! can use it unchanged (see `BRIEF.md`): the fixture constants, ULID/entity
//! helpers, page/quest builders, the subject index, the interpreter builder
//! and a minimal two-combatant encounter fixture for `from_sim`.
//!
//! The page fixtures follow the T053b contract's fixture block: placements
//! `P`/`P2`, quests `Q`/`Q2`/`Q3`, pages `G1`, `G2`, … with nodes `N1`,
//! `N2`, …; `died(p)` is `Died { entity: e(9), placement: p }`.

use std::collections::BTreeMap;

use crpg_core::{EntityId, Fx16_16, Ulid};
use crpg_data::{
    Ability, ActionCall, Creature, DataValue, Edge, Effect, Encounter, EventGraph, Node, NodeBody,
    OutcomeTable, Placement, Port, Quest, Ruleset, Subject, Trigger, QUEST_IS, QUEST_SET,
};
use crpg_script::{Interpreter, PageVocabulary, PlacementFacts, ScriptEvent, SubjectIndex};
use crpg_sim::{
    register_creature, start_encounter, CampaignState, CreatureSpec, EncounterSpec,
    PlacementAndArea, StagedState, World,
};
use serde_json::json;

// ---------------------------------------------------------------------------
// Fixture constants (T053b fixture block)
// ---------------------------------------------------------------------------

/// Placement `P`: prefab `u(21)`, tags `["boss"]`.
pub const P: u128 = 11;
/// Placement `P2`: prefab `u(22)`, tags `["wolfpack"]`.
pub const P2: u128 = 12;
/// The prefab behind `P`.
pub const PREFAB_BOSS: u128 = 21;
/// The prefab behind `P2`.
pub const PREFAB_WOLF: u128 = 22;
/// Quest `Q`: entry `S1`, states `S1` (move to `S2`), `S2`, `S3`.
pub const Q: u128 = 7;
/// Quest `Q`'s entry state.
pub const S1: u128 = 5;
/// Quest `Q`'s second state.
pub const S2: u128 = 6;
/// Quest `Q`'s third state (no move into it).
pub const S3: u128 = 8;
/// Quest `Q2`: entry `S4`, no moves.
pub const Q2: u128 = 9;
/// Quest `Q2`'s only state.
pub const S4: u128 = 10;
/// Quest `Q3`: entry `S5`, states `S5`/`S6` with moves both ways.
pub const Q3: u128 = 30;
/// Quest `Q3`'s entry state.
pub const S5: u128 = 31;
/// Quest `Q3`'s second state.
pub const S6: u128 = 32;

// ---------------------------------------------------------------------------
// Identity helpers
// ---------------------------------------------------------------------------

/// `Ulid::from_u128(n)`.
pub fn uid(value: u128) -> Ulid {
    Ulid::from_u128(value)
}

/// The `EntityId` with `index` and generation 1 (`e(i)` in the contract).
pub fn eid(index: u32) -> EntityId {
    serde_json::from_value(json!({ "index": index, "generation": 1 })).expect("a valid entity id")
}

/// `Died { entity: e(9), placement: u(p) }`.
pub fn died(placement: u128) -> ScriptEvent {
    ScriptEvent::Died {
        entity: eid(9),
        placement: uid(placement),
    }
}

// ---------------------------------------------------------------------------
// Call, node, edge and page builders
// ---------------------------------------------------------------------------

/// A `quest.set` call with `ObjectRef` args `(q, s)`.
pub fn set_call(q: u128, s: u128) -> ActionCall {
    ActionCall {
        action_id: QUEST_SET.to_owned(),
        args: [
            ("quest".to_owned(), DataValue::ObjectRef(uid(q))),
            ("state".to_owned(), DataValue::ObjectRef(uid(s))),
        ]
        .into_iter()
        .collect(),
    }
}

/// A `quest.is` call with `ObjectRef` args `(q, s)`.
pub fn is_call(q: u128, s: u128) -> ActionCall {
    ActionCall {
        action_id: QUEST_IS.to_owned(),
        args: [
            ("quest".to_owned(), DataValue::ObjectRef(uid(q))),
            ("state".to_owned(), DataValue::ObjectRef(uid(s))),
        ]
        .into_iter()
        .collect(),
    }
}

/// The `set(q, s)` action body.
pub fn set(q: u128, s: u128) -> NodeBody {
    NodeBody::Action {
        call: set_call(q, s),
    }
}

/// The `is(q, s)` check body.
pub fn is(q: u128, s: u128) -> NodeBody {
    NodeBody::Check {
        call: is_call(q, s),
    }
}

/// A `wait { ticks }` body.
pub fn wait(ticks: u64) -> NodeBody {
    NodeBody::Wait { ticks }
}

/// An identified node.
pub fn node(id: u128, body: NodeBody) -> Node {
    Node { id: uid(id), body }
}

/// An edge from `from` on `port` to `to`.
pub fn edge(from: u128, port: Port, to: u128) -> Edge {
    Edge {
        from: uid(from),
        port,
        to: uid(to),
    }
}

/// A page with `Death { subject: Placement P }` and `start` the first node.
pub fn page(id: u128, nodes: Vec<Node>, edges: Vec<Edge>) -> EventGraph {
    page_with_trigger(
        id,
        Trigger::Death {
            subject: Some(Subject::Placement { target: uid(P) }),
        },
        nodes,
        edges,
    )
}

/// A page with an explicit trigger and `start` the first node.
pub fn page_with_trigger(
    id: u128,
    entry: Trigger,
    nodes: Vec<Node>,
    edges: Vec<Edge>,
) -> EventGraph {
    EventGraph {
        id: uid(id),
        slug: format!("page-{id}"),
        name: format!("fixture.page-{id}"),
        note: None,
        entry,
        start: nodes.first().expect("a page has a first node").id,
        nodes,
        edges,
        locals: Vec::new(),
    }
}

// ---------------------------------------------------------------------------
// Quests and subjects
// ---------------------------------------------------------------------------

/// Builds a `Quest` with `entry` and states `(id, [transition targets])`.
pub fn quest(id: u128, entry: u128, states: &[(u128, &[u128])]) -> Quest {
    let states: Vec<_> = states
        .iter()
        .map(|(state_id, targets)| {
            json!({
                "id": uid(*state_id),
                "name": "fixture.quest-state",
                "terminal": false,
                "on_enter": [],
                "transitions": targets.iter().map(|target| json!({"target": uid(*target)})).collect::<Vec<_>>(),
            })
        })
        .collect();
    serde_json::from_value(json!({
        "id": uid(id),
        "slug": "fixture-quest",
        "name": "fixture.quest",
        "entry": uid(entry),
        "states": states,
    }))
    .expect("the fixture quest is valid")
}

/// Quest `Q`: entry `S1`; `S1` moves to `S2`, `S2` and `S3` have no moves.
pub fn quest_q() -> Quest {
    quest(Q, S1, &[(S1, &[S2]), (S2, &[]), (S3, &[])])
}

/// Quest `Q2`: entry `S4`, no moves.
pub fn quest_q2() -> Quest {
    quest(Q2, S4, &[(S4, &[])])
}

/// Quest `Q3`: entry `S5`; `S5` moves to `S6` and back.
pub fn quest_q3() -> Quest {
    quest(Q3, S5, &[(S5, &[S6]), (S6, &[S5])])
}

/// The fixture subject index: `P` (prefab `u(21)`, `boss`), `P2` (prefab
/// `u(22)`, `wolfpack`).
pub fn subject_index() -> SubjectIndex {
    SubjectIndex::new(vec![
        PlacementFacts {
            placement: uid(P),
            prefab: uid(PREFAB_BOSS),
            tags: vec!["boss".to_owned()],
        },
        PlacementFacts {
            placement: uid(P2),
            prefab: uid(PREFAB_WOLF),
            tags: vec!["wolfpack".to_owned()],
        },
    ])
    .expect("the fixture subject index is valid")
}

/// The default quest list: `Q`, `Q2`, `Q3`.
pub fn quests() -> Vec<Quest> {
    vec![quest_q(), quest_q2(), quest_q3()]
}

/// Builds an `Interpreter` from `pages` and `quests` with the fixture subject
/// index and the built-in vocabulary.
pub fn interpreter(pages: Vec<EventGraph>, quests: Vec<Quest>) -> Interpreter {
    Interpreter::new(pages, &quests, subject_index(), PageVocabulary::builtin())
        .expect("the fixture pages are valid")
}

/// A staged state holding `world` with an empty campaign state.
pub fn stage(world: World) -> StagedState {
    StagedState::new(world, CampaignState::new())
}

/// Replaces a staged state through the public surface only.
pub fn restage(
    s: &mut StagedState,
    change: impl FnOnce(&mut World, &mut CampaignState),
) {
    let placeholder = StagedState::new(World::new(0), CampaignState::new());
    let (mut world, mut state) = std::mem::replace(s, placeholder).into_parts();
    change(&mut world, &mut state);
    *s = StagedState::new(world, state);
}

/// The campaign half of a staged state.
pub fn camp(s: &StagedState) -> CampaignState {
    s.clone().into_parts().1
}

// ---------------------------------------------------------------------------
// Two-combatant encounter fixture (P18)
// ---------------------------------------------------------------------------

const ATTACK: u128 = 103;
const JAB: u128 = 201;

fn fx_raw(value: i32) -> i32 {
    Fx16_16::from_int(value).to_raw()
}

fn ability_doc(id: u128, ends_turn: bool) -> Ability {
    serde_json::from_value(json!({
        "id": uid(id),
        "slug": format!("probe-ability-{id}"),
        "name": format!("probe.ability-{id}"),
        "dice": "2d6",
        "attribute": "alpha",
        "outcome_table": uid(104),
        "damage": [
            {"outcome": {"type": "success"}, "amount": 2},
            {"outcome": {"type": "failure"}, "amount": 0}
        ],
        "cost": 1,
        "extra_costs": [],
        "ends_turn": ends_turn,
        "defense": {"type": "actor_attribute"},
        "requires_target": true,
        "allow_self_target": false
    }))
    .expect("the fixture ability is valid")
}

fn placement_doc(id: u128, prefab: u128) -> Placement {
    serde_json::from_value(json!({
        "id": uid(id),
        "slug": format!("probe-placement-{id}"),
        "name": format!("probe.placement-{id}"),
        "prefab": uid(prefab),
        "transform": {
            "position": [0, 0, 0],
            "rotation": [0, 0, 0],
            "scale": [65536, 65536, 65536]
        },
        "overrides": {}
    }))
    .expect("the fixture placement is valid")
}

fn creature_doc(id: u128, health: i32) -> Creature {
    serde_json::from_value(json!({
        "id": uid(id),
        "slug": format!("probe-creature-{id}"),
        "name": format!("probe.creature-{id}"),
        "stats": {
            "alpha": fx_raw(100),
            "beta": fx_raw(6),
            "gamma": fx_raw(1),
            "health": fx_raw(health)
        },
        "tags": [],
        "faction": null,
        "inventory": []
    }))
    .expect("the fixture creature is valid")
}

/// The authored documents for a two-combatant encounter: combatant `a` at
/// placement `u(111)`, combatant `b` at `u(112)`.
#[derive(Debug)]
pub struct CombatFixture {
    encounter: Encounter,
    ruleset: Ruleset,
    abilities: BTreeMap<Ulid, Ability>,
    tables: BTreeMap<Ulid, OutcomeTable>,
    placements: BTreeMap<Ulid, (Placement, Ulid)>,
    creatures: BTreeMap<Ulid, Creature>,
}

impl CombatFixture {
    /// Builds the fixture's authored documents.
    pub fn new() -> Self {
        let ruleset: Ruleset = serde_json::from_value(json!({
            "id": uid(102),
            "slug": "probe-ruleset",
            "name": "probe.ruleset",
            "package": "probe-pack",
            "version": "0.1.0",
            "stats": [
                {"name": "alpha", "kind": "int"},
                {"name": "beta", "kind": "int"},
                {"name": "gamma", "kind": "int"},
                {"name": "health", "kind": "int"}
            ],
            "health_stat": "health",
            "attributes": ["alpha", "beta", "gamma"],
            "pools": [
                {"id": uid(105), "max": 40, "refresh": {"type": "on_turn_start"}}
            ],
            "abilities": [uid(ATTACK), uid(JAB)]
        }))
        .expect("the fixture ruleset is valid");
        let table: OutcomeTable = serde_json::from_value(json!({
            "id": uid(104),
            "slug": "probe-table",
            "name": "probe.table",
            "bands": [
                {"min_margin": i64::MIN, "outcome": {"type": "success"}},
                {"min_margin": 1, "outcome": {"type": "failure"}}
            ],
            "natural_rules": []
        }))
        .expect("the fixture table is valid");
        let encounter: Encounter = serde_json::from_value(json!({
            "id": uid(101),
            "slug": "probe-encounter",
            "name": "probe.encounter",
            "ruleset": uid(102),
            "participants": [
                {"placement": uid(111), "initiative": 10},
                {"placement": uid(112), "initiative": 9}
            ]
        }))
        .expect("the fixture encounter is valid");
        let mut abilities = BTreeMap::new();
        for ability in [ability_doc(ATTACK, true), ability_doc(JAB, false)] {
            abilities.insert(ability.id, ability);
        }
        let mut tables = BTreeMap::new();
        tables.insert(Ulid::from_u128(104), table);
        let area = Ulid::from_u128(131);
        let mut placements = BTreeMap::new();
        placements.insert(Ulid::from_u128(111), (placement_doc(111, 121), area));
        placements.insert(Ulid::from_u128(112), (placement_doc(112, 122), area));
        let mut creatures = BTreeMap::new();
        creatures.insert(Ulid::from_u128(121), creature_doc(121, 10));
        creatures.insert(Ulid::from_u128(122), creature_doc(122, 6));
        Self {
            encounter,
            ruleset,
            abilities,
            tables,
            placements,
            creatures,
        }
    }

    /// Starts the encounter in `world`, returning `(a, b)` with `a` at
    /// placement `u(111)` and `b` at `u(112)`.
    pub fn started(&self, seed: u64) -> (World, EntityId, EntityId) {
        let abilities: BTreeMap<Ulid, &Ability> =
            self.abilities.iter().map(|(id, doc)| (*id, doc)).collect();
        let tables: BTreeMap<Ulid, &OutcomeTable> =
            self.tables.iter().map(|(id, doc)| (*id, doc)).collect();
        let placements: BTreeMap<Ulid, PlacementAndArea<'_>> = self
            .placements
            .iter()
            .map(|(id, (placement, area))| {
                (
                    *id,
                    PlacementAndArea {
                        placement,
                        area: *area,
                    },
                )
            })
            .collect();
        let creatures: BTreeMap<Ulid, &Creature> =
            self.creatures.iter().map(|(id, doc)| (*id, doc)).collect();
        let effects: BTreeMap<Ulid, &Effect> = BTreeMap::new();
        let spec = EncounterSpec {
            encounter: &self.encounter,
            ruleset: &self.ruleset,
            abilities: &abilities,
            outcome_tables: &tables,
            placements: &placements,
            creatures: &creatures,
            effects: &effects,
            hostility: None,
        };
        let mut world = World::new(seed);
        let before: Vec<EntityId> = world.combatants().iter().map(|(id, _)| id).collect();
        start_encounter(&mut world, &spec).expect("the fixture starts");
        let fresh: Vec<EntityId> = world
            .combatants()
            .iter()
            .map(|(id, _)| id)
            .filter(|id| !before.contains(id))
            .collect();
        assert_eq!(fresh.len(), 2);
        let a = fresh
            .iter()
            .copied()
            .find(|id| world.combatants().get(*id).expect("combatant").initiative() == 10)
            .expect("A");
        let b = fresh
            .iter()
            .copied()
            .find(|id| world.combatants().get(*id).expect("combatant").initiative() == 9)
            .expect("B");
        (world, a, b)
    }

    /// Registers a creature for placement `u(111)` in `world`, returning its
    /// entity.
    pub fn register_111(&self, world: &mut World) -> EntityId {
        let (placement, area) = self
            .placements
            .get(&Ulid::from_u128(111))
            .expect("placement");
        let spec = CreatureSpec {
            ruleset: &self.ruleset,
            placement,
            area: *area,
            creature: self.creatures.get(&Ulid::from_u128(121)).expect("creature"),
        };
        register_creature(world, &spec).expect("registers placement 111")
    }
}

impl Default for CombatFixture {
    fn default() -> Self {
        Self::new()
    }
}
